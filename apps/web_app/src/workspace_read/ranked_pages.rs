//! Read bounded pages of the saved search order, rebuilding only on a first-page request.
use super::{ranking_skills, read_profile};
use crate::request_error::RequestError;
use serde::{Deserialize, Serialize};
use waypoint_domain::Sha256Digest;
use waypoint_store::{
    normalize_job_search,
    ranked_pages::{RankFilter, RankPosition, RankRevision, RankSummary, RankVisibility},
    StoredJob,
};
use waypoint_workspace::{RankOrder, Workspace};

#[derive(Deserialize, Serialize)]
pub(crate) struct Search {
    #[serde(default)]
    query: String,
    #[serde(default)]
    visibility: RankVisibility,
    #[serde(default)]
    review_only: bool,
    cursor: Option<Cursor>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Cursor {
    publication: String,
    view: Sha256Digest,
    after: u64,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum ResultPage {
    Current {
        jobs: Vec<RankSummary>,
        next: Option<Cursor>,
        total: Option<u64>,
    },
    Changed,
}

enum FirstRead {
    Page(ResultPage),
    Build {
        order: u64,
        inputs: Sha256Digest,
        entries: Vec<(StoredJob, RankOrder)>,
    },
}

impl Search {
    pub(super) fn bind(body: &[u8]) -> Result<Self, RequestError> {
        if body.len() > 4096 {
            return Err("Ranked jobs search is too large".into());
        }
        let search: Self =
            serde_json::from_slice(body).map_err(|_| "Invalid ranked jobs search")?;
        if search.query.chars().count() > 512
            || search.cursor.as_ref().is_some_and(|cursor| {
                cursor.after == 0
                    || cursor.after > i64::MAX as u64
                    || cursor.publication.len() != 32
            })
        {
            return Err("Invalid ranked jobs query or page cursor".into());
        }
        Ok(search)
    }

    pub(super) fn read(self, ws: &Workspace) -> Result<ResultPage, RequestError> {
        let query = normalize_job_search(&self.query);
        let filter = RankFilter {
            query: &query,
            visibility: self.visibility,
            review_only: self.review_only,
        };
        let first = ws.read_snapshot(|ws| {
            let revision = ws.rank_revision()?;
            let (inputs, constraints, skills) = effective_inputs(ws)?;
            if revision.published.as_deref() == Some(publish_key(revision.order, &inputs).as_str())
            {
                return Ok(FirstRead::Page(self.page(ws, &revision, &filter)?));
            }
            if self.cursor.is_some() {
                return Ok(FirstRead::Page(ResultPage::Changed));
            }
            let mut entries = Vec::new();
            ws.visit_ranked(&constraints, &skills, crate::now(), |entry| {
                entries.push(entry.into_job_with_order());
            })?;
            Ok::<_, RequestError>(FirstRead::Build {
                order: revision.order,
                inputs,
                entries,
            })
        })?;
        let (order, inputs, mut entries) = match first {
            FirstRead::Page(page) => return Ok(page),
            FirstRead::Build {
                order,
                inputs,
                entries,
            } => (order, inputs, entries),
        };
        entries.sort_unstable_by(|(job, rank), (other, other_rank)| {
            rank.compare(job, *other_rank, other)
        });
        let positions = entries
            .into_iter()
            .map(|(job, rank)| RankPosition {
                search_text: normalize_job_search(&format!(
                    "{} {} {}",
                    job.title, job.employer, job.location
                )),
                id: job.id,
                excluded: matches!(rank, RankOrder::Excluded),
            })
            .collect::<Vec<_>>();
        let key = publish_key(order, &inputs);
        let publication = crate::random_id()?;
        if !ws.publish_rank_positions(order, &key, &publication, &positions, || {
            Ok::<_, RequestError>(effective_inputs(ws)?.0 == inputs)
        })? {
            return Ok(ResultPage::Changed);
        }
        ws.read_snapshot(|ws| {
            let revision = ws.rank_revision()?;
            let (inputs, ..) = effective_inputs(ws)?;
            if revision.published.as_deref() != Some(publish_key(revision.order, &inputs).as_str())
            {
                return Ok(ResultPage::Changed);
            }
            self.page(ws, &revision, &filter)
        })
    }

    fn page(
        &self,
        ws: &Workspace,
        revision: &RankRevision,
        filter: &RankFilter<'_>,
    ) -> Result<ResultPage, RequestError> {
        let publication = revision
            .publication_id
            .as_ref()
            .ok_or("The saved rank order is unavailable")?;
        let view = digest(&(
            revision.membership,
            filter.query,
            self.visibility,
            self.review_only,
        ))?;
        if self
            .cursor
            .as_ref()
            .is_some_and(|cursor| cursor.publication != *publication || cursor.view != view)
        {
            return Ok(ResultPage::Changed);
        }
        let page =
            ws.ranked_position_page(filter, self.cursor.as_ref().map(|cursor| cursor.after))?;
        Ok(ResultPage::Current {
            jobs: page.jobs,
            next: page.next_position.map(|after| Cursor {
                publication: publication.clone(),
                view,
                after,
            }),
            total: page.total,
        })
    }
}

fn digest(value: &impl Serialize) -> Result<Sha256Digest, RequestError> {
    Ok(Sha256Digest::of(
        &serde_json::to_string(value).map_err(|error| error.to_string())?,
    ))
}

fn effective_inputs(
    ws: &Workspace,
) -> Result<
    (
        Sha256Digest,
        waypoint_search::CampaignConstraints,
        Vec<String>,
    ),
    RequestError,
> {
    let skills = ranking_skills(&ws.facts()?);
    let constraints = crate::campaign_constraints(&read_profile(ws)?.profile)?;
    let key = digest(&(&constraints, &skills))?;
    Ok((key, constraints, skills))
}

fn publish_key(order: u64, inputs: &Sha256Digest) -> Sha256Digest {
    // Bump when ranking, search normalization or stored rank semantics change.
    Sha256Digest::of(&format!("ranked-pages-v1:{order}:{}", inputs.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use waypoint_domain::{ApplicationState, JobIdentityId};
    use waypoint_workspace::FactOrigin;

    fn page(ws: &Workspace, body: Value) -> Value {
        serde_json::to_value(
            Search::bind(&serde_json::to_vec(&body).unwrap())
                .unwrap()
                .read(ws)
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn matches_the_actual_ranker_and_expires_only_the_relevant_read() {
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        ws.add_fact("Python", FactOrigin::UserAttested).unwrap();
        ws.save_candidate_profile(r#"{"search_locations":"Zürich"}"#)
            .unwrap();
        for n in 0..55 {
            ws.import_manual_job(
                StoredJob {
                    id: JobIdentityId::new(format!("job-{n:03}")).unwrap(),
                    title: "Operations engineer".into(),
                    employer: if n % 2 == 0 { "First" } else { "Second" }.into(),
                    location: if n % 3 == 0 {
                        "London"
                    } else {
                        "Zu\u{308}rich"
                    }
                    .into(),
                    state: ApplicationState::Discovered,
                    canonical_url: Some(format!("https://example.test/roles/{n}")),
                    content_hash: Some(format!("fixture-content-{n}")),
                    first_seen: None,
                    last_seen: Some(n.to_string()),
                    remote: false,
                    source: "manual".into(),
                    requisition_id: None,
                    posted_at: None,
                },
                (n % 4 == 0).then_some("Python and calibration"),
            )
            .unwrap();
        }
        let other = rusqlite::Connection::open(ws.db_path.as_ref().unwrap()).unwrap();
        other
            .execute(
                "INSERT INTO job_remote_evidence(job_id,content_hash,remote)
             SELECT id,content_hash,0 FROM jobs WHERE location='London'",
                [],
            )
            .unwrap();
        let (_, constraints, skills) = effective_inputs(&ws).unwrap();
        let expected = ws.ranked(&constraints, &skills, crate::now()).unwrap();
        assert!(!expected.excluded.is_empty());
        let first = page(&ws, json!({"visibility":"all"}));
        let cursor = first["next"].clone();
        let second_body = json!({"visibility":"all", "cursor":cursor});
        let second = page(&ws, second_body.clone());
        assert_eq!(first["total"], 55);
        assert_eq!(second["next"], Value::Null);
        assert_eq!(first["jobs"].as_array().unwrap().len(), 50);
        let actual_order = first["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .chain(second["jobs"].as_array().unwrap())
            .map(|row| {
                (
                    row["id"].as_str().unwrap(),
                    row["excluded"].as_bool().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let expected_order = expected
            .strict
            .iter()
            .map(|rank| (rank.job.id.as_str(), false))
            .chain(
                expected
                    .excluded
                    .iter()
                    .map(|rank| (rank.job.id.as_str(), true)),
            )
            .collect::<Vec<_>>();
        assert_eq!(actual_order, expected_order);
        assert_eq!(page(&ws, json!({"query":"ZÜRICH"}))["total"], 36);
        assert_eq!(
            page(&ws, json!({"visibility":"archived","cursor":cursor}))["status"],
            "changed"
        );

        // Personal-name edits, stage changes and timestamps on observations do
        // not force a new order. A filter membership change expires the cursor.
        ws.save_candidate_profile(r#"{"search_locations":"Zürich","first_name":"Avery"}"#)
            .unwrap();
        let changed = &expected.strict[0].job.id;
        ws.set_state(changed, ApplicationState::Shortlisted)
            .unwrap();
        assert_eq!(page(&ws, second_body.clone()), second);
        ws.set_job_visibility(changed, true, 0).unwrap();
        assert_eq!(page(&ws, second_body.clone())["status"], "changed");
        let archived = page(&ws, json!({"visibility":"archived"}));
        assert_eq!(archived["jobs"][0]["id"], changed.as_str());
        let new_first = page(&ws, json!({"visibility":"all"}));
        assert_eq!(new_first["next"]["publication"], cursor["publication"]);
        ws.mark_manual_review(changed, "Review the role", 2)
            .unwrap();
        assert_eq!(
            page(&ws, json!({"visibility":"all","review_only":true}))["total"],
            1
        );
        ws.add_fact("Engineer", FactOrigin::UserAttested).unwrap();
        assert_eq!(
            page(&ws, json!({"visibility":"all","cursor":new_first["next"]}))["status"],
            "changed"
        );
        let rescored = page(&ws, json!({"visibility":"all"}));
        assert_ne!(rescored["next"]["publication"], cursor["publication"]);
    }

    #[cfg(all(windows, feature = "sqlcipher"))]
    #[test]
    fn rank_worker_publishes_to_the_live_encrypted_workspace() {
        let directory = tempfile::tempdir().unwrap();
        let mut owner = Workspace::open_encrypted(directory.path()).unwrap();
        let saved = crate::manual_job::add(
            &mut owner,
            &json!({"url":"https://example.test/role","title":"Evidence engineer","employer":"Fictional employer"}),
            1,
        ).unwrap();
        owner
            .add_fact("engineer", FactOrigin::UserAttested)
            .unwrap();
        let path = owner.db_path.as_ref().unwrap();
        let worker = Workspace::open_workspace_rank_worker(path).unwrap();
        let ranked = page(&worker, json!({}));
        assert_eq!(ranked["jobs"][0]["id"], saved["id"]);
        drop(worker);
        let reader = Workspace::open_workspace_reader_nowait(path).unwrap();
        assert_eq!(page(&reader, json!({})), ranked);
    }
}

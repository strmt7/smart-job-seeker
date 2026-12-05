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
    #[serde(default)]
    observation_only: bool,
    #[serde(default)]
    automatic_fit_only: bool,
    cursor: Option<Cursor>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Cursor {
    publication: String,
    view: Sha256Digest,
    after: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observed_at: Option<i64>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum ResultPage {
    Current {
        jobs: Vec<RankSummary>,
        next: Option<Cursor>,
        total: Option<u64>,
        first: Cursor,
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
    /// Decodes a bounded ranked request. Automatic-fit paging uses one fixed
    /// view of active candidates, independent of the job browser's filters.
    ///
    /// # Errors
    /// Rejects malformed cursors and automatic-fit requests with browse filters.
    pub(super) fn bind(body: &[u8]) -> Result<Self, RequestError> {
        if body.len() > 4096 {
            return Err("Ranked jobs search is too large".into());
        }
        let search: Self =
            serde_json::from_slice(body).map_err(|_| "Invalid ranked jobs search")?;
        if search.query.chars().count() > 512
            || search.cursor.as_ref().is_some_and(|cursor| {
                cursor.after > i64::MAX as u64 || cursor.publication.len() != 32
            })
        {
            return Err("Invalid ranked jobs query or page cursor".into());
        }
        if search.automatic_fit_only
            && (search.visibility != RankVisibility::Active
                || !search.query.is_empty()
                || search.review_only
                || search.observation_only)
        {
            return Err("Automatic assessment candidates use the active rank order".into());
        }
        Ok(search)
    }

    /// Returns the bound ranked workspace page using the current time, returning changed status
    /// for stale cursor or rank context.
    ///
    /// # Errors
    /// Reports workspace read or ranking publication failure.
    pub(super) fn read(self, ws: &Workspace) -> Result<ResultPage, RequestError> {
        self.read_at(ws, crate::now())
    }

    fn read_at(self, ws: &Workspace, now: i64) -> Result<ResultPage, RequestError> {
        let captured = self.cursor.as_ref().and_then(|cursor| cursor.observed_at);
        if self.cursor.is_some() && self.observation_only != captured.is_some() {
            return Ok(ResultPage::Changed);
        }
        if captured.is_some_and(|time| time < 0 || time > now) {
            return Ok(ResultPage::Changed);
        }
        let observed_at = self.observation_only.then_some(captured.unwrap_or(now));
        let query = normalize_job_search(&self.query);
        let filter = RankFilter {
            query: &query,
            visibility: self.visibility,
            review_only: self.review_only,
            automatic_fit_only: self.automatic_fit_only,
            recent_observation: observed_at.map(|time| {
                time.saturating_sub(waypoint_workspace::STALE_AFTER_SECONDS)
                    .max(1)..=time
            }),
        };
        let first = ws.read_snapshot(|ws| {
            let revision = ws.rank_revision()?;
            let (inputs, constraints, skills) = effective_inputs(ws)?;
            if revision.published.as_deref() == Some(publish_key(revision.order, &inputs).as_str())
            {
                return Ok(FirstRead::Page(self.page(
                    ws,
                    &revision,
                    &filter,
                    observed_at,
                )?));
            }
            if self.cursor.is_some() {
                return Ok(FirstRead::Page(ResultPage::Changed));
            }
            let mut entries = Vec::new();
            ws.visit_ranked(&constraints, &skills, now, |entry| {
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
            self.page(ws, &revision, &filter, observed_at)
        })
    }

    fn page(
        &self,
        ws: &Workspace,
        revision: &RankRevision,
        filter: &RankFilter<'_>,
        observed_at: Option<i64>,
    ) -> Result<ResultPage, RequestError> {
        let publication = revision
            .publication_id
            .as_ref()
            .ok_or("The saved rank order is unavailable")?;
        let filters = (
            revision.membership,
            filter.query,
            self.visibility,
            self.review_only,
        );
        let view = match (self.automatic_fit_only, observed_at) {
            (true, _) => digest(&("automatic-fit", filters, revision.fit_membership))?,
            (false, Some(time)) => digest(&(filters, time))?,
            (false, None) => digest(&filters)?,
        };
        if self
            .cursor
            .as_ref()
            .is_some_and(|cursor| cursor.publication != *publication || cursor.view != view)
        {
            return Ok(ResultPage::Changed);
        }
        let after = self
            .cursor
            .as_ref()
            .map(|cursor| cursor.after)
            .filter(|after| *after > 0);
        let page = ws.ranked_position_page(filter, after)?;
        Ok(ResultPage::Current {
            jobs: page.jobs,
            next: page.next_position.map(|after| Cursor {
                publication: publication.clone(),
                view: view.clone(),
                after,
                observed_at,
            }),
            total: page.total,
            first: Cursor {
                publication: publication.clone(),
                view,
                after: 0,
                observed_at,
            },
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

    #[test]
    #[ignore = "creates a fresh fictional workspace for the explicit large-ranking qualification"]
    fn seed_large_ranked_workspace() {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let root = std::path::PathBuf::from(
            std::env::var_os("SMART_JOBSEEKER_RANK_FIXTURE").expect("set the fixture directory"),
        )
        .canonicalize()
        .unwrap();
        assert!(root != target && root.starts_with(&target));
        let path = root.join("jobs.sqlite3");
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        drop(waypoint_store::Store::open(&path).unwrap());
        let mut connection = rusqlite::Connection::open(&path).unwrap();
        let transaction = connection.transaction().unwrap();
        transaction.execute_batch(r#"
            WITH RECURSIVE seq(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM seq WHERE n<119999)
            INSERT INTO jobs(id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,remote,source)
            SELECT printf('fixture-%06d',n),
                   printf('Fictional operations engineer for production calibration and equipment quality %06d',n),
                   printf('Fictional calibration services and manufacturing engineering team %03d',n%400),
                   CASE n%3 WHEN 0 THEN 'London, United Kingdom' ELSE 'Berlin, Germany' END,
                   CASE n%11 WHEN 0 THEN '"shortlisted"' ELSE '"discovered"' END,
                   printf('https://example.invalid/fixture/recruitment/fictitious-manufacturing-facility/operations-engineering-and-control/%06d',n),
                   printf('%064x',n+1),'1796199600',CAST(1796199600+n%23 AS TEXT),n%2,'manual' FROM seq;
            INSERT INTO job_descriptions(job_id,content)
              SELECT id,'Python for calibration evidence, production reporting, and technical drawings.' FROM jobs;
            INSERT INTO job_remote_evidence(job_id,content_hash,remote)
              SELECT id,content_hash,remote FROM jobs;
            INSERT INTO job_visibility(job_id,archived,archive_revision)
              SELECT id,1,1 FROM jobs WHERE CAST(substr(id,9) AS INTEGER)%5=0;
            INSERT INTO job_employer_indexed(job_id) SELECT id FROM jobs;
            INSERT INTO job_duplicate_coverage(job_id,status,candidates) SELECT id,'complete',0 FROM jobs;
            "#).unwrap();
        transaction.commit().unwrap();
        let count: u64 = connection
            .query_row("SELECT count(*) FROM jobs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 120_000);
    }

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
    fn observation_filter_keeps_one_clock_across_pages_and_rechecks_after_refresh() {
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let clock = waypoint_workspace::STALE_AFTER_SECONDS + 100;
        let mut ids = Vec::new();
        for n in 0..60 {
            let added = crate::manual_job::add(
                &mut ws,
                &json!({
                    "url":format!("https://example.test/role/{n}"),
                    "title":format!("Role {n:02}"), "employer":"Fictional employer",
                }),
                10,
            )
            .unwrap();
            ids.push(added["id"].as_str().unwrap().to_owned());
        }
        let other = rusqlite::Connection::open(ws.db_path.as_ref().unwrap()).unwrap();
        for (index, time) in ["100", "259301", "+101", "101garbage", " 101", "259300"]
            .iter()
            .enumerate()
        {
            other
                .execute(
                    "UPDATE jobs SET last_seen=?1 WHERE id=?2",
                    rusqlite::params![time, ids[index]],
                )
                .unwrap();
        }
        other
            .execute("UPDATE jobs SET source='jobicy' WHERE id=?1", [&ids[5]])
            .unwrap();
        other
            .execute(
                "INSERT INTO jobicy_observations(job_id,listing_url,checked_at,status)
            SELECT id,canonical_url,100,'unknown' FROM jobs WHERE id=?1",
                [&ids[5]],
            )
            .unwrap();

        let at = |body: Value, time| {
            serde_json::to_value(
                Search::bind(&serde_json::to_vec(&body).unwrap())
                    .unwrap()
                    .read_at(&ws, time)
                    .unwrap(),
            )
            .unwrap()
        };
        let first = at(json!({"visibility":"all", "observation_only":true}), clock);
        let cursor = first["next"].clone();
        let following = json!({"visibility":"all", "observation_only":true, "cursor":cursor});
        let second = at(following.clone(), clock);
        assert_eq!(second, at(following, clock + 2));
        assert_eq!(
            first,
            at(
                json!({"visibility":"all", "observation_only":true,"cursor":first["first"]}),
                clock + 2
            )
        );
        assert_eq!(first["total"], 58);
        let displayed = first["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .chain(second["jobs"].as_array().unwrap())
            .map(|job| job["id"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert!(!displayed.contains(&ids[0].as_str()) && !displayed.contains(&ids[2].as_str()));
        assert!(ids[3..6]
            .iter()
            .chain(&ids[1..2])
            .all(|id| displayed.contains(&id.as_str())));
        let refreshed = at(
            json!({"visibility":"all", "observation_only":true}),
            clock + 2,
        );
        assert_eq!(refreshed["total"], 59);
        assert_eq!(refreshed["jobs"][0]["id"], ids[0]);
        assert_eq!(refreshed["jobs"][1]["id"], ids[2]);
        assert_ne!(refreshed["next"]["view"], cursor["view"]);
        assert_eq!(refreshed["next"]["publication"], cursor["publication"]);
        assert_eq!(
            at(json!({"visibility":"all", "cursor":cursor}), clock + 2)["status"],
            "changed"
        );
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
        assert_eq!(first["jobs"][0]["can_shortlist"], true);
        assert_eq!(first["jobs"][0]["can_queue_review"], false);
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
        let shortlisted = page(&ws, json!({"visibility":"all"}));
        assert_eq!(shortlisted["jobs"][0]["can_shortlist"], false);
        assert_eq!(shortlisted["jobs"][0]["can_queue_review"], true);
        assert_eq!(page(&ws, second_body.clone()), second);
        ws.set_job_visibility(changed, true, 0).unwrap();
        assert_eq!(page(&ws, second_body.clone())["status"], "changed");
        let archived = page(&ws, json!({"visibility":"archived"}));
        assert_eq!(archived["jobs"][0]["id"], changed.as_str());
        assert_eq!(archived["jobs"][0]["can_shortlist"], false);
        assert_eq!(archived["jobs"][0]["can_queue_review"], false);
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

    #[test]
    fn automatic_fit_pages_follow_rank_order_and_bind_eligibility() {
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        ws.save_candidate_profile(r#"{"search_remote_only":"on"}"#)
            .unwrap();
        let mut ids = Vec::new();
        for index in 0..65 {
            let saved = crate::manual_job::add(
                &mut ws,
                &json!({
                    "url": format!("https://example.test/role/{index}"),
                    "title": format!("Fictional role {index:02}"), "employer": "Fictional employer"
                }),
                10,
            )
            .unwrap();
            ids.push(JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap());
        }
        ws.set_job_visibility(&ids[0], true, 0).unwrap();
        let writer = rusqlite::Connection::open(ws.db_path.as_ref().unwrap()).unwrap();
        writer
            .execute(
                "UPDATE jobs SET source='jobicy' WHERE id=?1",
                [ids[1].as_str()],
            )
            .unwrap();
        writer
            .execute(
                "INSERT INTO jobicy_observations(job_id,listing_url,checked_at,status)
                 SELECT id,canonical_url,100,'unknown' FROM jobs WHERE id=?1",
                [ids[1].as_str()],
            )
            .unwrap();
        writer
            .execute(
                "UPDATE jobs SET content_hash='fictional-remote-evidence' WHERE id=?1",
                [ids[2].as_str()],
            )
            .unwrap();
        writer
            .execute(
                "INSERT INTO job_remote_evidence(job_id,content_hash,remote)
                 SELECT id,content_hash,0 FROM jobs WHERE id=?1",
                [ids[2].as_str()],
            )
            .unwrap();
        ws.set_state(&ids[3], ApplicationState::ExternalAttested)
            .unwrap();
        ws.set_state(&ids[4], ApplicationState::Shortlisted)
            .unwrap();
        ws.set_state(&ids[5], ApplicationState::Shortlisted)
            .unwrap();
        ws.set_state(&ids[5], ApplicationState::Prepared).unwrap();

        let ordinary = page(&ws, json!({}));
        let ordinary_second = page(&ws, json!({"cursor":ordinary["next"]}));
        let expected = ordinary["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .chain(ordinary_second["jobs"].as_array().unwrap())
            .filter(|row| {
                row["excluded"] == false
                    && (row["can_shortlist"] == true || row["can_queue_review"] == true)
            })
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        let fit = page(&ws, json!({"automatic_fit_only":true}));
        let second_request = json!({"automatic_fit_only":true,"cursor":fit["next"]});
        let second = page(&ws, second_request.clone());
        let actual = fit["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .chain(second["jobs"].as_array().unwrap())
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        assert_eq!(fit["total"], 61);
        assert_eq!(actual, expected);
        assert_eq!(second["next"], Value::Null);
        assert_eq!(
            fit["first"]["publication"],
            ordinary["first"]["publication"]
        );
        assert_eq!(
            page(&ws, json!({"cursor":fit["next"]}))["status"],
            "changed"
        );
        assert_eq!(
            page(
                &ws,
                json!({"automatic_fit_only":true,"cursor":ordinary["next"]})
            )["status"],
            "changed"
        );
        assert!(Search::bind(br#"{"automatic_fit_only":true,"visibility":"archived"}"#).is_err());

        ws.set_state(&ids[4], ApplicationState::Prepared).unwrap();
        assert_eq!(page(&ws, second_request.clone())["status"], "current");
        ws.set_state(&ids[5], ApplicationState::Approved).unwrap();
        assert_eq!(page(&ws, second_request)["status"], "changed");
        assert_eq!(
            page(&ws, json!({"cursor":ordinary["next"]}))["status"],
            "current"
        );
        let refreshed = page(&ws, json!({"automatic_fit_only":true}));
        assert_eq!(refreshed["total"], 60);
        assert_eq!(
            refreshed["first"]["publication"],
            fit["first"]["publication"]
        );
        ws.set_state(&ids[5], ApplicationState::Prepared).unwrap();
        assert_eq!(
            page(
                &ws,
                json!({"automatic_fit_only":true,"cursor":refreshed["next"]})
            )["status"],
            "changed"
        );
        assert_eq!(page(&ws, json!({"automatic_fit_only":true}))["total"], 61);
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

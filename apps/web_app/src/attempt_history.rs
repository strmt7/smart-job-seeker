//! Local archive requests and their evidence projections.
use crate::attempt_record::{self, HistoryContext};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

pub(crate) enum Route {
    Listing,
    Review,
    Answers,
    Screenshots,
    Image,
    VisualResult,
}

impl Route {
    pub(crate) fn select(path: &str) -> Option<Self> {
        Some(match path {
            "/api/attempts/list" => Self::Listing,
            "/api/attempts/review-summary" => Self::Review,
            "/api/attempts/answers" => Self::Answers,
            "/api/attempts/screenshots" => Self::Screenshots,
            "/api/attempts/screenshot" => Self::Image,
            "/api/attempts/visual-result" => Self::VisualResult,
            _ => return None,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ReadRequest {
    pub job: JobIdentityId,
    read: Read,
}

#[derive(Serialize, Deserialize)]
enum Read {
    Listing { page: usize },
    Attempt { id: String, part: Part },
}

#[derive(Serialize, Deserialize)]
enum Part {
    Review,
    Answers(u32),
    Screenshots(u32),
    Image(String),
    VisualResult(String),
}

#[derive(Serialize, Deserialize)]
pub(crate) enum ReadResult {
    Listing {
        listing: Value,
        revision: Sha256Digest,
    },
    Attempt {
        value: Value,
        profile_revision: Option<Sha256Digest>,
    },
}

impl ReadRequest {
    pub(crate) fn prepare(ws: &Workspace, route: Route, body: &Value) -> Result<Self, String> {
        let job = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
            .map_err(|error| error.to_string())?;
        ws.job(&job)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        let read = match route {
            Route::Listing => {
                let page = match body.get("page") {
                    None => 0,
                    Some(value) => value
                        .as_u64()
                        .and_then(|number| usize::try_from(number).ok())
                        .ok_or("Invalid application history page")?,
                };
                Read::Listing { page }
            }
            route => {
                let id = body["attempt_id"].as_str().ok_or("missing attempt id")?;
                let part = match route {
                    Route::Review => Part::Review,
                    Route::Answers => Part::Answers(cursor(body, "Invalid answer history cursor")?),
                    Route::Screenshots => {
                        Part::Screenshots(cursor(body, "Invalid screenshot cursor")?)
                    }
                    Route::Image => Part::Image(text(body, "name", "missing screenshot name")?),
                    Route::VisualResult => {
                        Part::VisualResult(text(body, "task_id", "missing visual review id")?)
                    }
                    Route::Listing => unreachable!("listing is a separate request"),
                };
                Read::Attempt {
                    id: id.to_owned(),
                    part,
                }
            }
        };
        Ok(Self { job, read })
    }

    #[cfg(any(test, not(windows)))]
    pub(crate) fn execute(&self, ws: &Workspace) -> Result<ReadResult, String> {
        self.read_at(
            attempt_record::archive_root(ws)?,
            |page| self.read_listing(ws, page),
            || read_profile(ws),
        )
    }

    #[cfg(windows)]
    pub(crate) fn execute_from_disk(&self, database: &Path) -> Result<ReadResult, String> {
        let root = database
            .parent()
            .ok_or("Application record directory is unavailable")?;
        let open = || {
            Workspace::open_archive_reader(database)
                .map_err(|_| "The active workspace could not be opened for reading".to_owned())
        };
        self.read_at(
            root,
            |page| self.read_listing(&open()?, page),
            || read_profile(&open()?),
        )
    }

    fn read_listing(&self, ws: &Workspace, page: usize) -> Result<ReadResult, String> {
        let context = HistoryContext::load(ws, &self.job);
        let revision = context.digest();
        let listing = attempt_record::list_page_with_context(ws, &self.job, page, &context)?;
        Ok(ReadResult::Listing { listing, revision })
    }

    fn read_at(
        &self,
        root: &Path,
        list: impl FnOnce(usize) -> Result<ReadResult, String>,
        read_profile: impl Fn() -> Result<Option<String>, String>,
    ) -> Result<ReadResult, String> {
        let job = &self.job;
        match &self.read {
            Read::Listing { page } => list(*page),
            Read::Attempt { id, part } => {
                let (value, profile_revision) = match part {
                    Part::Answers(after) => {
                        attempt_record::answer_history_at(root, job, id, *after, read_profile)?
                    }
                    Part::Review => (attempt_record::review_summary(root, job, id)?, None),
                    Part::Screenshots(after) => (
                        attempt_record::screenshot_index(root, job, id, *after)?,
                        None,
                    ),
                    Part::Image(name) => {
                        (attempt_record::screenshot_image(root, job, id, name)?, None)
                    }
                    Part::VisualResult(task) => (
                        attempt_record::saved_visual_result(root, job, id, task)?,
                        None,
                    ),
                };
                Ok(ReadResult::Attempt {
                    value,
                    profile_revision,
                })
            }
        }
    }
}

fn read_profile(ws: &Workspace) -> Result<Option<String>, String> {
    ws.candidate_profile()
        .map_err(|_| "Saved profile cannot be read".to_owned())
}

pub(crate) fn check_answer_profile(
    ws: &Workspace,
    observed: Option<Sha256Digest>,
) -> Result<(), String> {
    if let Some(observed) = observed {
        if observed != attempt_record::answer_profile_revision(read_profile(ws)?.as_deref()) {
            return Err("The candidate profile changed. Reload saved answers.".into());
        }
    }
    Ok(())
}

pub(crate) fn finish_listing(
    ws: &Workspace,
    job: &JobIdentityId,
    mut listing: Value,
    revision: Sha256Digest,
) -> Result<Value, String> {
    if HistoryContext::load(ws, job).digest() != revision {
        return Err("The job or candidate record changed. Reload application history.".into());
    }
    let (handoffs, truncated) = ws.email_handoff_history(job)?;
    listing["email_handoffs"] = json!(handoffs
        .into_iter()
        .map(|item| json!({
            "attempt_id":item.id,"state":item.state,"reconciliation":item.reconciliation,
            "created_at":item.created_at
        }))
        .collect::<Vec<_>>());
    listing["email_handoffs_truncated"] = json!(truncated);
    Ok(listing)
}

fn cursor(body: &Value, error: &'static str) -> Result<u32, String> {
    match body.get("after") {
        None | Some(Value::Null) => Ok(0),
        Some(value) => value
            .as_u64()
            .and_then(|number| u32::try_from(number).ok())
            .ok_or_else(|| error.to_owned()),
    }
}

fn text(body: &Value, key: &str, error: &'static str) -> Result<String, String> {
    body[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| error.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deferred_listing_cannot_report_an_old_candidate_revision_as_current() {
        let (_folder, mut ws, job, _) = crate::source_answer::tests::fixture();
        let request =
            ReadRequest::prepare(&ws, Route::Listing, &json!({"id":job.as_str()})).unwrap();
        let readiness = |ws: &Workspace| match request.execute(ws).unwrap() {
            ReadResult::Listing { listing, revision } => (listing, revision),
            ReadResult::Attempt { .. } => panic!("expected a listing"),
        };
        let (listing, revision) = readiness(&ws);
        ws.add_fact(
            "Corrected a fictional role detail.",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        assert!(finish_listing(&ws, &job, listing, revision).is_err());
        let (listing, revision) = readiness(&ws);
        let fresh = finish_listing(&ws, &job, listing, revision).unwrap();
        assert!(fresh["email_handoffs"].is_array());
    }

    #[test]
    fn only_answers_with_profile_context_carry_a_candidate_revision() {
        let (_folder, ws, job, _) = crate::source_answer::tests::fixture();
        let attempt = "answer-revision-fixture";
        let request = ReadRequest::prepare(
            &ws,
            Route::Answers,
            &json!({"id":job.as_str(),"attempt_id":attempt}),
        )
        .unwrap();
        let mut record = attempt_record::AttemptRecord::start(&ws, &job, attempt, 1)
            .unwrap()
            .unwrap();
        record
            .requested_answers(
                &json!({"type":"fields_requested","fields":[{"value":{"text":"Fictional"}}]}),
            )
            .unwrap();
        let revision = || match request.execute(&ws).unwrap() {
            ReadResult::Attempt {
                profile_revision, ..
            } => profile_revision,
            ReadResult::Listing { .. } => panic!("expected an answer snapshot"),
        };
        assert!(revision().is_none());
        record.requested_answers(&json!({"type":"fields_requested","fields":[{"source_career_history":{},"value":{"text":"Fictional"}}]})).unwrap();
        let observed = revision();
        assert!(observed.is_some());
        check_answer_profile(&ws, observed.clone()).unwrap();
        ws.save_candidate_profile(&json!({"career_history":"[]"}).to_string())
            .unwrap();
        assert!(check_answer_profile(&ws, observed).is_err());
        check_answer_profile(&ws, revision()).unwrap();
    }
}

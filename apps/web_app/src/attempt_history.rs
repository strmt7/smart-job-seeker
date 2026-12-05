//! Local archive requests and their evidence projections.
use crate::attempt_record::{self, HistoryContext, HistoryPage, HistoryRebuild};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

pub(crate) enum Route {
    Listing,
    Rebuild,
    Review,
    Answers,
    Screenshots,
    Image,
    VisualResult,
    GmailReview,
    DocumentCandidates,
    DocumentVisual,
    DocumentCheck,
    DocumentCheckedReview,
}

impl Route {
    /// Returns the existing history/archive route for the exact path, or None for unrelated paths.
    pub(crate) fn select(path: &str) -> Option<Self> {
        Some(match path {
            "/api/attempts/list" => Self::Listing,
            "/api/attempts/rebuild-order" => Self::Rebuild,
            "/api/attempts/review-summary" => Self::Review,
            "/api/attempts/answers" => Self::Answers,
            "/api/attempts/screenshots" => Self::Screenshots,
            "/api/attempts/screenshot" => Self::Image,
            "/api/attempts/visual-result" => Self::VisualResult,
            "/api/gmail/review-application" => Self::GmailReview,
            "/api/documents/visual-review-candidates" => Self::DocumentCandidates,
            "/api/documents/visual-review-read" => Self::DocumentVisual,
            "/api/documents/job-check" => Self::DocumentCheck,
            "/api/documents/job-check-review" => Self::DocumentCheckedReview,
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
    Listing {
        page: usize,
        order: Option<Sha256Digest>,
    },
    Rebuild {
        restart: bool,
    },
    Attempt {
        id: String,
        part: Part,
    },
    SavedReview(SavedReview),
}

#[derive(Serialize, Deserialize)]
enum Part {
    Review,
    Answers(u32),
    Screenshots(u32),
    Image(String),
    VisualResult(String),
    DocumentVisual,
}

#[derive(Serialize, Deserialize)]
enum SavedReview {
    Gmail { attempt: String },
    DocumentCandidates { document: String },
    DocumentCheck { document: String },
    DocumentCheckedReview { document: String, attempt: String },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ReviewRevision {
    visual: Option<Sha256Digest>,
    draft: Option<Sha256Digest>,
    gmail: bool,
}

#[derive(Serialize, Deserialize)]
pub(crate) enum ReadResult {
    Listing {
        listing: HistoryPage,
        revision: Sha256Digest,
    },
    Rebuild(Box<HistoryRebuild>),
    Attempt {
        value: Value,
        profile_revision: Option<Sha256Digest>,
    },
    SavedReview {
        value: Value,
        revision: ReviewRevision,
    },
}

impl ReadRequest {
    /// Validates the exact saved job and decoded route-specific history read options. Returns a
    /// prepared read, without reading large archive content.
    ///
    /// # Errors
    /// Rejects unknown job, malformed options or unavailable saved state.
    pub(crate) fn prepare(ws: &Workspace, route: Route, body: &Value) -> Result<Self, String> {
        let job_key = if matches!(
            route,
            Route::DocumentCandidates
                | Route::DocumentVisual
                | Route::DocumentCheck
                | Route::DocumentCheckedReview
        ) {
            "job_id"
        } else {
            "id"
        };
        let job = JobIdentityId::new(body[job_key].as_str().ok_or("missing job id")?)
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
                let order = body
                    .get("history_revision")
                    .map(|revision| {
                        revision
                            .as_str()
                            .and_then(|value| Sha256Digest::new(value).ok())
                            .ok_or("Invalid application history revision")
                    })
                    .transpose()?;
                Read::Listing { page, order }
            }
            Route::Rebuild => {
                let restart = match body.get("restart") {
                    None => false,
                    Some(value) => value.as_bool().ok_or("Invalid history rebuild request")?,
                };
                Read::Rebuild { restart }
            }
            Route::GmailReview => Read::SavedReview(SavedReview::Gmail {
                attempt: text(body, "attempt_id", "missing attempt id")?,
            }),
            Route::DocumentCandidates => Read::SavedReview(SavedReview::DocumentCandidates {
                document: text(body, "document_id", "missing document id")?,
            }),
            Route::DocumentCheck => Read::SavedReview(SavedReview::DocumentCheck {
                document: text(body, "document_id", "missing document id")?,
            }),
            Route::DocumentCheckedReview => Read::SavedReview(SavedReview::DocumentCheckedReview {
                document: text(body, "document_id", "missing document id")?,
                attempt: text(body, "attempt_id", "missing attempt id")?,
            }),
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
                    Route::DocumentVisual => Part::DocumentVisual,
                    _ => unreachable!("requested route has a separate reader"),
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
    /// Executes the prepared read against the supplied workspace and its archive root, returning
    /// the typed result for final publication.
    ///
    /// # Errors
    /// Reports unavailable or invalid saved history/workspace evidence.
    pub(crate) fn execute(&self, ws: &Workspace) -> Result<ReadResult, String> {
        self.read_at(
            attempt_record::archive_root(ws)?,
            || self.read_workspace(ws),
            || read_profile(ws),
        )
    }

    #[cfg(windows)]
    /// Executes the prepared archive read using the existing read-only workspace connection where
    /// needed. Returns its typed result.
    ///
    /// # Errors
    /// Reports unavailable database/archive root or invalid retained evidence.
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
            || self.read_workspace(&open()?),
            || read_profile(&open()?),
        )
    }

    fn read_workspace(&self, ws: &Workspace) -> Result<ReadResult, String> {
        match &self.read {
            Read::Listing { page, order } => {
                let context = HistoryContext::load(ws, &self.job);
                let revision = context.digest();
                let listing = attempt_record::list_page_with_context(
                    ws,
                    &self.job,
                    *page,
                    &context,
                    order.as_ref(),
                )?;
                Ok(ReadResult::Listing { listing, revision })
            }
            Read::SavedReview(review) => review.read(ws, &self.job),
            Read::Rebuild { restart } => {
                let next = attempt_record::prepare_history_rebuild(ws, &self.job, *restart)?;
                Ok(ReadResult::Rebuild(Box::new(next)))
            }
            Read::Attempt { .. } => unreachable!("attempt reads have dedicated readers"),
        }
    }

    fn read_at(
        &self,
        root: &Path,
        read_workspace: impl FnOnce() -> Result<ReadResult, String>,
        read_profile: impl Fn() -> Result<Option<String>, String>,
    ) -> Result<ReadResult, String> {
        let job = &self.job;
        match &self.read {
            Read::Listing { .. } | Read::Rebuild { .. } | Read::SavedReview(_) => read_workspace(),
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
                    Part::DocumentVisual => (
                        attempt_record::document_visual_review_at(root, job, id)?,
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

impl SavedReview {
    fn read(&self, ws: &Workspace, job: &JobIdentityId) -> Result<ReadResult, String> {
        let context = crate::document_context::document_visual_digest(ws, job);
        let mut draft = None;
        let visual;
        let value = match self {
            Self::Gmail { attempt } => {
                let digest = context?;
                let value = attempt_record::read_gmail_review(ws, job, attempt, &digest)?;
                visual = Some(digest);
                value
            }
            Self::DocumentCandidates { document } => {
                let digest = context?;
                let bytes = ws
                    .document_content(document)
                    .map_err(|error| error.to_string())?
                    .ok_or("Document not found")?;
                let candidates = attempt_record::matching_document_reviews(
                    ws,
                    job,
                    &waypoint_domain::sha256_hex(&bytes),
                    digest.as_str(),
                )?;
                visual = Some(digest);
                candidates
            }
            Self::DocumentCheck { document } => {
                visual = context.ok();
                let (value, observed) = crate::document_job_check::inspect_with_context(
                    ws,
                    job,
                    document,
                    visual.as_ref(),
                )?;
                draft = observed;
                value
            }
            Self::DocumentCheckedReview { document, attempt } => {
                visual = context.ok();
                crate::document_job_check::read_review_with_context(
                    ws,
                    job,
                    document,
                    attempt,
                    visual.as_ref(),
                )?
            }
        };
        Ok(ReadResult::SavedReview {
            value,
            revision: ReviewRevision {
                visual,
                draft,
                gmail: matches!(self, Self::Gmail { .. }),
            },
        })
    }
}

/// Rechecks the retained visual and optional draft context revisions before returning the saved
/// review. Gmail review also receives current context/coverage.
///
/// # Errors
/// Rejects missing job, changed review context or unavailable workspace evidence.
pub(crate) fn finish_saved_review(
    ws: &Workspace,
    job: &JobIdentityId,
    value: Value,
    observed: ReviewRevision,
) -> Result<Value, String> {
    let current_job = ws
        .job(job)
        .map_err(|error| error.to_string())?
        .ok_or("Job not found")?;
    if crate::document_context::document_visual_digest(ws, job).ok() != observed.visual
        || observed.draft.is_some_and(|digest| {
            crate::job_candidate_revision(ws, &current_job).ok() != Some(digest)
        })
    {
        return Err("The job or candidate information changed. Reload the saved review.".into());
    }
    if observed.gmail {
        attempt_record::finish_gmail_review(ws, job, value)
    } else {
        Ok(value)
    }
}

fn read_profile(ws: &Workspace) -> Result<Option<String>, String> {
    ws.candidate_profile()
        .map_err(|_| "Saved profile cannot be read".to_owned())
}

/// Rechecks the current profile digest when an observed revision was supplied; otherwise does
/// nothing.
///
/// # Errors
/// Rejects changed or unreadable profile.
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

/// Publishes the prepared history page after checking its current context revision, adding handoff
/// history and attempting the retained ordering cache update.
///
/// # Errors
/// Rejects changed context/order or unavailable workspace state.
pub(crate) fn finish_listing(
    ws: &Workspace,
    job: &JobIdentityId,
    listing: HistoryPage,
    revision: Sha256Digest,
) -> Result<Value, String> {
    if HistoryContext::load(ws, job).digest() != revision {
        return Err("The job or candidate record changed. Reload application history.".into());
    }
    let (handoffs, truncated) = ws.email_handoff_history(job)?;
    let mut value = listing.value;
    if let Some(publication) = listing.snapshot {
        // A contended or full cache must leave the archive readable. A later
        // pinned page can rebuild its order and verify the same revision.
        match ws.save_history_snapshot(job, &publication.order, publication.baseline.as_ref()) {
            Ok(true) => {}
            Ok(false) => return Err(attempt_record::HISTORY_CHANGED.into()),
            Err(error) => {
                value["history_index_cached"] = json!(false);
                if !waypoint_store::is_database_busy(&error) {
                    eprintln!("Application history page order could not be cached: {error}");
                }
            }
        }
    }
    value["email_handoffs"] = json!(handoffs
        .into_iter()
        .map(|item| json!({
            "attempt_id":item.id,"state":item.state,"reconciliation":item.reconciliation,
            "created_at":item.created_at
        }))
        .collect::<Vec<_>>());
    value["email_handoffs_truncated"] = json!(truncated);
    Ok(value)
}

/// Applies the prepared archive batch or rechecks its terminal receipt for `job`.
pub(crate) fn finish_history_rebuild(
    ws: &Workspace,
    job: &JobIdentityId,
    read: HistoryRebuild,
) -> Result<Value, String> {
    match read {
        HistoryRebuild::Refresh => Ok(json!({"status":"refresh"})),
        HistoryRebuild::Retry => Ok(json!({"status":"retry"})),
        HistoryRebuild::Complete(revision) => {
            let current = ws
                .history_snapshot_revision(job)
                .map_err(|error| error.to_string())?;
            if current == Some(revision.clone()) {
                Ok(json!({"status":"complete","history_revision":revision}))
            } else {
                Ok(json!({"status":"retry"}))
            }
        }
        HistoryRebuild::Batch(batch) => match ws
            .apply_history_rebuild(job, &batch)
            .map_err(|error| error.to_string())?
        {
            Some(progress) => match progress.revision {
                Some(revision) => Ok(json!({"status":"complete","history_revision":revision})),
                None => Ok(
                    json!({"status":"rebuilding","scanned":progress.scanned,"total":batch.total,
                        "membership":progress.membership}),
                ),
            },
            None => Ok(json!({"status":"retry"})),
        },
    }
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
    fn pinned_pages_keep_the_order_but_recheck_the_original_records() {
        let (_folder, ws, job, _) = crate::source_answer::tests::fixture();
        let list = |body: Value| {
            let request = ReadRequest::prepare(&ws, Route::Listing, &body)?;
            let ReadResult::Listing { listing, revision } = request.execute(&ws)? else {
                panic!("expected application history")
            };
            finish_listing(&ws, &job, listing, revision)
        };
        let fresh = json!({"id":job});
        let original = attempt_record::AttemptRecord::start(&ws, &job, "first", 10)
            .unwrap()
            .unwrap();
        let before = list(fresh.clone()).unwrap();
        let pinned = json!({"id":job,"page":0,"history_revision":before["history_revision"]});
        assert!(pinned["history_revision"].is_string());
        assert!(list(json!({"id":job,"history_revision":"malformed"})).is_err());
        attempt_record::AttemptRecord::start(&ws, &job, "second", 11)
            .unwrap()
            .unwrap();
        assert_eq!(
            list(pinned.clone()).unwrap()["attempts"],
            before["attempts"]
        );
        let changed = list(fresh.clone()).unwrap();
        assert_eq!(changed["attempts"][0]["attempt_id"], "second");
        assert_ne!(before["history_revision"], changed["history_revision"]);
        assert!(list(pinned)
            .unwrap_err()
            .contains("Refresh application history"));
        let metadata = original.test_directory().join("attempt.json");
        let saved_metadata = std::fs::read(&metadata).unwrap();
        std::fs::remove_file(&metadata).unwrap();
        assert!(
            list(json!({"id":job, "history_revision":changed["history_revision"]}))
                .unwrap_err()
                .contains("Refresh application history")
        );
        let partial = list(fresh.clone()).unwrap();
        assert_eq!(partial["unreadable"], 1);
        assert!(partial["history_revision"].is_string());
        let remaining: Vec<_> = changed["attempts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|record| record["attempt_id"] != "first")
            .collect();
        assert_eq!(partial["attempts"], json!(remaining));
        let partial_pin = json!({"id":job,"history_revision":partial["history_revision"]});
        let reopened = list(partial_pin.clone()).unwrap();
        assert_eq!(reopened["unreadable"], 1);
        assert_eq!(reopened["attempts"], partial["attempts"]);
        std::fs::write(metadata, saved_metadata).unwrap();
        let repaired = list(fresh).unwrap();
        assert_eq!(repaired["unreadable"], 0);
        assert_eq!(repaired["history_revision"], changed["history_revision"]);
        assert!(list(partial_pin)
            .unwrap_err()
            .contains("Refresh application history"));
    }

    #[test]
    fn a_deferred_listing_cannot_report_an_old_candidate_revision_as_current() {
        let (_folder, mut ws, job, _) = crate::source_answer::tests::fixture();
        let request =
            ReadRequest::prepare(&ws, Route::Listing, &json!({"id":job.as_str()})).unwrap();
        let readiness = |ws: &Workspace| match request.execute(ws).unwrap() {
            ReadResult::Listing { listing, revision } => (listing, revision),
            _ => panic!("expected a listing"),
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
    fn a_late_history_scan_cannot_replace_the_newly_published_order() {
        let (_folder, ws, job, _) = crate::source_answer::tests::fixture();
        let request =
            ReadRequest::prepare(&ws, Route::Listing, &json!({"id":job.as_str()})).unwrap();
        let scan = || match request.execute(&ws).unwrap() {
            ReadResult::Listing { listing, revision } => (listing, revision),
            _ => panic!("expected a listing"),
        };
        attempt_record::AttemptRecord::start(&ws, &job, "first", 10)
            .unwrap()
            .unwrap();
        let (older, revision) = scan();
        attempt_record::AttemptRecord::start(&ws, &job, "second", 11)
            .unwrap()
            .unwrap();
        let (newer, new_context) = scan();
        let (same_order, same_context) = scan();
        let current = finish_listing(&ws, &job, newer, new_context).unwrap();
        assert_eq!(current["attempts"][0]["attempt_id"], "second");
        assert_eq!(
            finish_listing(&ws, &job, same_order, same_context).unwrap(),
            current
        );
        let late = finish_listing(&ws, &job, older, revision);
        assert!(late.is_err_and(|error| error.contains("Refresh application history")));
        let pinned = ReadRequest::prepare(
            &ws,
            Route::Listing,
            &json!({"id":job.as_str(), "history_revision":current["history_revision"]}),
        )
        .unwrap();
        let ReadResult::Listing { listing, revision } = pinned.execute(&ws).unwrap() else {
            panic!("expected a pinned listing");
        };
        assert!(listing.snapshot.is_none());
        assert_eq!(
            finish_listing(&ws, &job, listing, revision).unwrap(),
            current
        );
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
            _ => panic!("expected an answer snapshot"),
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

    #[test]
    fn a_deferred_document_review_keeps_its_original_context() {
        let (_folder, ws, job, _) = crate::source_answer::tests::fixture();
        ws.add_document("fixture-pdf", "resume.pdf", b"%PDF-fictional", 1)
            .unwrap();
        let request = ReadRequest::prepare(
            &ws,
            Route::DocumentCandidates,
            &json!({"job_id":job.as_str(),"document_id":"fixture-pdf"}),
        )
        .unwrap();
        let read = || match request.execute(&ws).unwrap() {
            ReadResult::SavedReview { value, revision } => (value, revision),
            _ => panic!("expected saved review evidence"),
        };
        let (value, revision) = read();
        assert!(finish_saved_review(&ws, &job, value, revision).unwrap()["reviews"].is_array());
        let (value, revision) = read();
        ws.save_candidate_profile(
            &json!({"document_instructions":"Corrected fictional detail"}).to_string(),
        )
        .unwrap();
        assert!(finish_saved_review(&ws, &job, value, revision)
            .unwrap_err()
            .contains("changed"));
    }
}

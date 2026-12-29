//! Recover an exact generated document and check the inputs shown for review.
use crate::{draft_task, request_error::RequestError};
use serde_json::{json, Value};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::StoredJob;
use waypoint_workspace::Workspace;

/// Returns the draft digest for the saved `job_id` and document `kind`.
///
/// # Errors
/// Returns an error if the job or its draft inputs cannot be read.
pub(crate) fn draft_context_digest(
    ws: &Workspace,
    job_id: &JobIdentityId,
    kind: &str,
) -> Result<String, String> {
    draft_context_with_revision(ws, job_id, kind).map(|(digest, _)| digest)
}

/// Returns the draft digest and candidate revision for `job_id` and `kind`.
/// Reads the job, description, qualifications, profile and template in one
/// workspace snapshot. A caller that already owns a snapshot can use
/// [`context_for_job`] with its captured job.
///
/// # Errors
/// Returns an error if the job, document kind or a required input is unavailable.
pub(crate) fn draft_context_with_revision(
    ws: &Workspace,
    job_id: &JobIdentityId,
    kind: &str,
) -> Result<(String, Sha256Digest), String> {
    ws.read_snapshot(|ws| {
        let job = ws
            .job(job_id)
            .map_err(|e| e.to_string())?
            .ok_or("Job not found")?;
        Ok(context_for_job(ws, &job, kind)?)
    })
    .map_err(|error: RequestError| error.to_string())
}

/// Returns the draft digest and candidate revision for a saved `job`.
/// Callers that already captured the job can keep all inputs in the same snapshot.
///
/// # Errors
/// Returns an error if the document kind or a required draft input is unavailable.
pub(crate) fn context_for_job(
    ws: &Workspace,
    job: &StoredJob,
    kind: &str,
) -> Result<(String, Sha256Digest), String> {
    let context = read_context(ws, job, kind)?;
    Ok((context.digest, context.revision))
}

struct DraftContext {
    digest: String,
    revision: Sha256Digest,
    template: Option<(String, Vec<u8>)>,
}

fn read_context(ws: &Workspace, job: &StoredJob, kind: &str) -> Result<DraftContext, String> {
    let description = ws.job_description(&job.id).map_err(|e| e.to_string())?;
    let facts_digest = ws.active_facts_digest().map_err(|e| e.to_string())?;
    let stored_profile = ws.candidate_profile().map_err(|e| e.to_string())?;
    let revision = crate::candidate_revision(
        job,
        description.as_deref(),
        &facts_digest,
        stored_profile.as_deref(),
    );
    let profile: Value = match stored_profile {
        Some(value) => serde_json::from_str(&value).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    let template = if let Some(id) = template_id(&profile, kind)? {
        let bytes = ws
            .document_content(id)
            .map_err(|e| e.to_string())?
            .ok_or("Selected template is unavailable")?;
        Some((id.to_owned(), bytes))
    } else {
        None
    };
    let template_hash = template
        .as_ref()
        .map(|(_, bytes)| waypoint_domain::sha256_hex(bytes));
    Ok(DraftContext {
        digest: digest(
            job,
            description.as_deref(),
            &facts_digest,
            &profile,
            template_hash.as_deref(),
            kind,
        ),
        revision,
        template,
    })
}

pub(crate) struct ExportSource {
    pub job: StoredJob,
    pub digest: String,
    pub template: Result<Option<ExportTemplate>, String>,
}

pub(crate) struct ExportTemplate {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Reads the job, context digest and exact selected template using the caller's
/// workspace transaction. The receipt can use the bytes that qualified its digest.
/// A template metadata error is reported separately so the PDF can still be saved.
///
/// # Errors
/// Returns an error when the job or the inputs required for its digest are unavailable.
pub(crate) fn read_export_source(
    ws: &Workspace,
    job: &JobIdentityId,
    kind: &str,
) -> Result<ExportSource, RequestError> {
    let job = ws.job(job)?.ok_or("Job not found")?;
    let context = read_context(ws, &job, kind)?;
    let template = context
        .template
        .map(|(id, bytes)| {
            let info = ws
                .document_info(&id)
                .map_err(|e| e.to_string())?
                .ok_or("Selected template is unavailable")?;
            Ok(ExportTemplate {
                name: info.name,
                bytes,
            })
        })
        .transpose();
    Ok(ExportSource {
        job,
        digest: context.digest,
        template,
    })
}

#[cfg(test)]
pub(crate) fn export_source(
    ws: &Workspace,
    job: &JobIdentityId,
    kind: &str,
) -> Result<ExportSource, RequestError> {
    ws.read_snapshot(|ws| read_export_source(ws, job, kind))
}

/// Returns the saved template ID for the requested `kind` in `profile`.
/// An empty slot returns `None`. An unknown document kind returns an error.
pub(crate) fn template_id<'a>(profile: &'a Value, kind: &str) -> Result<Option<&'a str>, String> {
    let key = match kind {
        "cv" => "cv_template_id",
        "cover_letter" => "cover_template_id",
        _ => return Err("Unknown draft type".into()),
    };
    Ok(profile[key].as_str().filter(|id| !id.is_empty()))
}

/// Computes the stored draft digest from the saved job, complete description,
/// active-facts digest, profile, template hash and document kind. Uses the same
/// fields for generation, review and historical draft readback.
pub(crate) fn digest(
    job: &StoredJob,
    description: Option<&str>,
    facts_digest: &str,
    profile: &Value,
    template_hash: Option<&str>,
    kind: &str,
) -> String {
    let mut context = json!({"job":job,"description":description,"facts_digest":facts_digest,"profile":profile,"template_hash":template_hash,"kind":kind});
    if kind == "cover_letter" {
        context["letter_structure_version"] = json!(2);
    }
    Sha256Digest::of(&context.to_string()).as_str().to_owned()
}

/// Read the sealed result selected by both keys. Its embedded identity must
/// also agree before its document text can reach any reviewer.
fn stored(ws: &Workspace, job: &JobIdentityId, id: &str) -> Result<Option<Value>, RequestError> {
    let Some(bytes) = ws.generated_draft(id, job)? else {
        return Ok(None);
    };
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "Saved draft is invalid")?;
    if value["job_id"].as_str() != Some(job.as_str())
        || value["status"] != "complete"
        || !matches!(value["kind"].as_str(), Some("cv" | "cover_letter"))
    {
        return Err("Saved draft is invalid".into());
    }
    Ok(Some(value))
}

/// Resolves the exact active, cached or stored draft with its save confirmation.
/// A cold read requires the expected job, and a supplied kind applies to all paths.
fn resolve(
    ws: &Workspace,
    id: &str,
    expected: Option<&JobIdentityId>,
    expected_kind: Option<&str>,
) -> Result<draft_task::PolledDraft, RequestError> {
    match draft_task::poll(id, expected, expected_kind) {
        Ok(draft) => Ok(draft),
        Err(error) if error == "Draft task not found" => {
            let job = expected.ok_or_else(|| error.clone())?;
            let result = stored(ws, job, id)?
                .filter(|result| {
                    expected_kind.is_none_or(|kind| result["kind"].as_str() == Some(kind))
                })
                .ok_or(error)?;
            Ok(draft_task::PolledDraft {
                result,
                saved: true,
            })
        }
        Err(error) => Err(error.into()),
    }
}

/// Returns the generated draft data for the exact saved `job` and task `id`.
/// A recent result can come from the task cache. A cold read uses sealed history.
///
/// # Errors
/// Returns an error when the task is unavailable, out of scope or unreadable.
pub(crate) fn load_draft_result(
    ws: &Workspace,
    job: &JobIdentityId,
    id: &str,
) -> Result<Value, String> {
    resolve(ws, id, Some(job), None)
        .map(|source| source.result)
        .map_err(|e| e.to_string())
}

fn selected_job(value: &Value) -> Result<JobIdentityId, RequestError> {
    JobIdentityId::new(value.as_str().ok_or("missing job id")?).map_err(|e| e.to_string().into())
}

fn review(
    ws: &Workspace,
    job: &JobIdentityId,
    kind: &str,
    result: &Value,
    batch: Option<(&Value, &str)>,
) -> Result<(bool, Value), RequestError> {
    ws.read_snapshot(|ws| {
        let eligible = match batch {
            Some((request, task)) => {
                crate::preparation::current_result(ws, request, job, task, kind)?
            }
            None => true,
        };
        let Some(row) = ws.job(job)? else {
            return Ok((false, Value::Null));
        };
        let current = eligible
            && result["digest"].as_str().is_some_and(|expected| {
                context_for_job(ws, &row, kind).is_ok_and(|(actual, _)| actual == expected)
            });
        Ok((
            current,
            json!({"id":row.id,"title":row.title,"employer":row.employer}),
        ))
    })
}

/// Checks progress for the drafting `task_id` in `body`. A supplied `job_id`
/// or `kind` binds lookup to that saved job or document type. A terminal draft
/// is saved and returned with its current review context.
///
/// # Errors
/// Returns an error for an invalid, missing, or mismatched task or review context.
pub(crate) fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let expected = body.get("job_id").map(selected_job).transpose()?;
    let expected_kind = body
        .get("kind")
        .map(|kind| match kind.as_str() {
            Some(kind @ ("cv" | "cover_letter")) => Ok(kind),
            _ => Err("Unknown draft type"),
        })
        .transpose()?;
    let draft_task::PolledDraft { mut result, saved } =
        resolve(ws, id, expected.as_ref(), expected_kind)?;
    if result["status"] == "complete" {
        let job = selected_job(&result["job_id"])?;
        let kind = result["kind"].as_str().ok_or("missing draft type")?;
        let (current, header) = review(ws, &job, kind, &result, None)?;
        let saved = if saved {
            true
        } else {
            let bytes = serde_json::to_vec(&result).map_err(|_| "Could not serialize draft")?;
            let saved = ws
                .save_generated_draft(id, &job, kind, crate::now(), &bytes)
                .is_ok();
            if saved {
                draft_task::mark_saved(id)?;
            }
            saved
        };
        result["saved"] = json!(saved);
        result["current"] = json!(current);
        result["job"] = header;
    }
    Ok(result)
}

/// Returns up to 50 saved draft summaries for the job `id` in `body`.
/// An optional `start` draft ID selects the first entry on a later page. The
/// response includes the next start ID when more entries are available.
///
/// # Errors
/// Returns an error for an invalid job or cursor, a stale page, or a store read failure.
pub(crate) fn list(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = selected_job(&body["id"])?;
    let mut entries = match body.get("start") {
        None | Some(Value::Null) => ws.generated_drafts(&job)?,
        Some(Value::String(id)) if !id.is_empty() && id.len() <= 64 => ws.read_snapshot(|ws| {
            ws.generated_drafts_from(&job, id).map_err(|error| {
                if matches!(
                    error,
                    waypoint_workspace::WorkspaceError::Store(
                        waypoint_store::StoreError::QueryReturnedNoRows
                    )
                ) {
                    RequestError::from(
                        "This draft page is unavailable for the selected job. Reopen saved drafts.",
                    )
                } else {
                    RequestError::from(error)
                }
            })
        })?,
        _ => return Err("Invalid saved draft page".into()),
    };
    let next_start = if entries.len() > 50 {
        entries.pop().map(|(id, _, _)| id)
    } else {
        None
    };
    let drafts = entries
        .into_iter()
        .map(|(id, kind, created_at)| json!({"id":id,"kind":kind,"created_at":created_at}))
        .collect::<Vec<_>>();
    Ok(json!({"drafts":drafts,"next_start":next_start,"truncated":next_start.is_some()}))
}

/// Reads the sealed `draft_id` for job `id` in `body`. Returns the saved result,
/// the job header and whether the current workspace still matches its inputs.
///
/// # Errors
/// Returns an error for an invalid request or a missing or unreadable saved draft.
pub(crate) fn read(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = selected_job(&body["id"])?;
    let id = body["draft_id"].as_str().ok_or("missing draft id")?;
    let value = stored(ws, &job, id)?.ok_or("Saved draft not found")?;
    let kind = value["kind"].as_str().ok_or("Saved draft is invalid")?;
    // A draft selected from the library has the same parent as one opened
    // directly from the batch. The browser cannot relax its freshness rules.
    let parent = ws.preparation_for_draft(id)?.map(Value::String);
    if body
        .get("batch_id")
        .is_some_and(|request| Some(request) != parent.as_ref())
    {
        return Err("This draft does not belong to the selected batch.".into());
    }
    let (current, header) = review(
        ws,
        &job,
        kind,
        &value,
        parent.as_ref().map(|batch| (batch, id)),
    )?;
    Ok(json!({"current":current,"job":header,"result":value}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_owning_job_collects_a_draft_and_context_changes_make_it_historical() {
        let _guard = draft_task::TEST_LOCK.lock().unwrap();
        #[cfg(windows)]
        let directory = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        let mut ws = Workspace::open(directory.path()).unwrap();
        #[cfg(not(windows))]
        let mut ws = Workspace::in_memory().unwrap();
        let row = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.org/draft-role","title":"Fictional editor","employer":"Fictional press"}),
            1,
        )
        .unwrap();
        let job = selected_job(&row["id"]).unwrap();
        let task = "review-completed-document";
        let digest = draft_context_digest(&ws, &job, "cv").unwrap();
        draft_task::set_uncollected_fixture(
            task,
            job.as_str(),
            &digest,
            json!({"kind":"cv","paragraphs":[]}),
        );

        let wrong = json!({"task_id":task, "job_id":"different-role"});
        assert_eq!(
            status(&ws, &wrong).unwrap_err().to_string(),
            "Draft task not found"
        );
        let wrong_kind = json!({"task_id":task,"job_id":job,"kind":"cover_letter"});
        assert_eq!(
            status(&ws, &wrong_kind).unwrap_err().to_string(),
            "Draft task not found"
        );
        assert_eq!(
            draft_task::pending().unwrap(),
            Some((task.to_owned(), job.as_str().to_owned()))
        );
        let request = json!({"task_id":task,"job_id":job,"kind":"cv"});
        let current = status(&ws, &request).unwrap();
        assert_eq!(current["current"], true);
        assert_eq!(
            current["job"],
            json!({"id":job,"title":"Fictional editor","employer":"Fictional press"})
        );
        assert_eq!(
            status(&ws, &wrong).unwrap_err().to_string(),
            "Draft task not found"
        );
        assert_eq!(
            status(&ws, &wrong_kind).unwrap_err().to_string(),
            "Draft task not found"
        );
        assert_eq!(
            status(&ws, &json!({"task_id":task})).unwrap()["job"],
            current["job"]
        );

        ws.save_candidate_profile(r#"{"document_instructions":"Use the revised source"}"#)
            .unwrap();
        let earlier = status(&ws, &request).unwrap();
        assert_eq!(earlier["current"], false);
        assert_eq!(earlier["draft"], current["draft"]);
        let mut unversioned = current;
        unversioned.as_object_mut().unwrap().remove("digest");
        assert!(!review(&ws, &job, "cv", &unversioned, None).unwrap().0);
        #[cfg(windows)]
        {
            draft_task::set_completed_fixture("different-task", json!({}));
            assert_eq!(
                status(&ws, &wrong_kind).unwrap_err().to_string(),
                "Draft task not found"
            );
            assert_eq!(status(&ws, &request).unwrap()["saved"], true);
        }
    }
}

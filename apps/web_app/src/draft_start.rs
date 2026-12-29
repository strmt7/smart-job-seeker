//! Prepare the requested document and hand its bound inputs to the draft worker.

use crate::{
    answer_task, campaign_constraints, draft_history, draft_identity, draft_priority_facts,
    draft_request_id, draft_review, draft_task, fit_semantic_pool, load_draft_result,
    model_preferences, random_id,
    request_error::RequestError,
    workspace_read::{review_queue_status, ReviewQueueStatus},
};
use serde_json::{json, Value};
use waypoint_domain::{ApplicationState, JobIdentityId};
use waypoint_store::{
    preparation::{Batch, DocumentWork},
    StoredJob,
};
use waypoint_workspace::Workspace;

/// Validates the requested saved role and draft kind from `body`, then starts
/// its worker with the current workspace evidence. A batch request rechecks
/// the same job eligibility required by the review queue. An optional
/// `request_id` lets a caller recover its exact task. A template revision
/// uses the explicitly reviewed prior draft.
/// Returns the registered task ID.
///
/// # Errors
/// Returns the failure to select a job, evidence, template or runtime, and
/// rejects a request whose job, template revision or identifier is unavailable.
/// A batch eligibility refusal returns `draft_batch_job_unavailable` before
/// any drafting work is admitted.
pub(crate) fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    if ws.preparation_batch(None)?.is_some() {
        return Err("Finish or stop the document batch before starting another draft.".into());
    }
    start_inner(ws, body, None)
}

pub(crate) fn start_reserved(
    ws: &Workspace,
    body: &Value,
    batch: &Batch,
    doc: &DocumentWork,
) -> Result<Value, RequestError> {
    if body["request_id"] != doc.task
        || body["id"] != doc.job.as_str()
        || body["kind"] != doc.kind
        || body["batch"] != true
    {
        return Err("The document selection changed.".into());
    }
    start_inner(ws, body, Some((batch, doc)))
}

fn start_inner(
    ws: &Workspace,
    body: &Value,
    claim: Option<(&Batch, &DocumentWork)>,
) -> Result<Value, RequestError> {
    let kind = body["kind"].as_str().unwrap_or("cover_letter");
    if !matches!(kind, "cover_letter" | "cv") {
        return Err("Unknown draft type".into());
    }
    let id =
        JobIdentityId::new(body["id"].as_str().ok_or("missing id")?).map_err(|e| e.to_string())?;
    let DraftSource {
        job,
        description,
        profile,
        facts: all_facts,
        facts_digest,
        priority_facts,
        history_sources,
        template,
    } = read_source(ws, &id, kind, body, claim)?;
    let contact_facts = if kind == "cv" {
        draft_history::contact_facts(&profile)
    } else {
        Vec::new()
    };
    let instructions = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(4000)
        .collect::<String>();
    let excerpt = description
        .as_deref()
        .unwrap_or_default()
        .chars()
        .take(8000)
        .collect::<String>();
    let job_info = json!({"title":job.title,"employer":job.employer,"location":job.location,"description":excerpt});
    let selection_listing = format!(
        "Title: {}\nEmployer: {}\nLocation: {}\nDescription: {}",
        job.title, job.employer, job.location, excerpt
    );
    let facts = fit_semantic_pool(&all_facts, &selection_listing);
    let model = model_preferences::ModelSelection::configured(ws)?;
    let task_id = match draft_request_id(&body["request_id"])? {
        Some(id) => id,
        None => random_id()?,
    };
    if ws
        .generated_draft(&task_id, &id)
        .map_err(|e| e.to_string())?
        .is_some()
    {
        return Err("Draft request identifier already exists".into());
    }
    let template_hash = template
        .as_ref()
        .map(|(_, bytes)| waypoint_domain::sha256_hex(bytes));
    let digest = draft_review::digest(
        &job,
        description.as_deref(),
        &facts_digest,
        &profile,
        template_hash.as_deref(),
        kind,
    );
    let reviewed_template = if let Some(text) = body["reviewed_template_text"].as_str() {
        if body["template_reviewed"] != true {
            return Err("Review the transcription before redrafting".into());
        }
        let previous = body["template_draft_id"]
            .as_str()
            .ok_or("Original draft is required")?;
        let cached = load_draft_result(ws, &id, previous)?;
        Some(draft_task::reviewed_template(
            &cached,
            id.as_str(),
            kind,
            &digest,
            text,
        )?)
    } else {
        None
    };
    let template_scan_page = match &body["template_scan_page"] {
        Value::Null => None,
        Value::Number(number)
            if reviewed_template.is_none() || body["retain_reviewed_pages"] == true =>
        {
            let page = number.as_u64().ok_or("Invalid scanned template page")?;
            let previous = body["template_draft_id"]
                .as_str()
                .ok_or("Original draft is required")?;
            let cached = load_draft_result(ws, &id, previous)?;
            Some(draft_task::requested_scanned_template_page(
                &cached,
                id.as_str(),
                kind,
                &digest,
                page,
            )?)
        }
        _ => return Err("Choose one scanned template page or reviewed transcription".into()),
    };
    if body["retain_reviewed_pages"] == true
        && (reviewed_template.is_none() || template_scan_page.is_none())
    {
        return Err("Review the current transcription and choose another scanned page".into());
    }
    let template_style_focus = match &body["template_style_focus"] {
        Value::Null => None,
        Value::String(text)
            if !text.trim().is_empty()
                && answer_task::json_prefix(text, 350).len() == text.len()
                && template.is_some() =>
        {
            Some(text.clone())
        }
        _ => {
            return Err(
                "Choose a short passage from the selected template for style guidance".into(),
            )
        }
    };
    draft_task::start(
        task_id.clone(),
        model,
        draft_task::Inputs {
            job_id: id.as_str().to_owned(),
            digest,
            job: job_info,
            kind: kind.to_owned(),
            facts,
            available_facts: all_facts.len(),
            history_sources,
            contact_facts,
            signature: draft_identity::Signature::from_profile(&profile),
            priority_facts,
            selection_listing,
            instructions,
            template,
            reviewed_template,
            template_style_focus,
            template_scan_page,
        },
    )?;
    Ok(json!({"task_id":task_id}))
}

struct DraftSource {
    job: StoredJob,
    description: Option<String>,
    profile: Value,
    facts: Vec<String>,
    facts_digest: String,
    priority_facts: Vec<String>,
    history_sources: Vec<draft_history::Source>,
    template: Option<(String, Vec<u8>)>,
}

/// Reads the exact `job_id`, candidate evidence and template for `kind` in one
/// SQLite snapshot. `body` supplies the priority IDs and optional batch check.
/// Returns the source used by both the draft inputs and their saved digest.
///
/// # Errors
/// Rejects an unavailable job, incomplete evidence or invalid workspace data.
fn read_source(
    ws: &Workspace,
    job_id: &JobIdentityId,
    kind: &str,
    body: &Value,
    claim: Option<(&Batch, &DocumentWork)>,
) -> Result<DraftSource, RequestError> {
    ws.read_snapshot(|ws| {
        if let Some((batch, doc)) = claim {
            crate::preparation::verify_claim(ws, batch, doc)?;
        }
        let batch = body["batch"] == true;
        let job = ws.job(job_id)?.ok_or_else(|| {
            if batch {
                RequestError::DraftBatchJobUnavailable("Job not found")
            } else {
                "Job not found".into()
            }
        })?;
        if batch {
            let blocked = match review_queue_status(ws, &job)? {
                ReviewQueueStatus::Ready => None,
                ReviewQueueStatus::Archived => {
                    Some("This job was archived before drafting. Restore it to resume.")
                }
                ReviewQueueStatus::Unavailable => {
                    Some("Check the closed or unverified posting before drafting.")
                }
                ReviewQueueStatus::NotShortlisted => Some("Shortlist the job before drafting"),
            };
            if let Some(reason) = blocked {
                return Err(RequestError::DraftBatchJobUnavailable(reason));
            }
            if claim.is_none()
                && ws
                    .preparation_owner(job_id)?
                    .as_ref()
                    .map(|(owner, _)| owner)
                    != Some(job_id)
            {
                return Err(RequestError::DraftBatchJobUnavailable(
                    "Check duplicate listings and prior applications first.",
                ));
            }
        } else if !matches!(
            job.state,
            ApplicationState::Shortlisted | ApplicationState::Prepared
        ) {
            return Err("Shortlist the job before drafting".into());
        }
        let reviewed = ws
            .reviewed_facts_bounded(500, 1000)
            .map_err(|error| error.to_string())?;
        let profile: Value = match ws.candidate_profile().map_err(|error| error.to_string())? {
            Some(text) => serde_json::from_str(&text).map_err(|_| "stored profile is invalid")?,
            None => json!({}),
        };
        campaign_constraints(&profile)?;
        let priority_facts = draft_priority_facts(&reviewed, &body["priority_ids"])?;
        let mut facts = reviewed
            .into_iter()
            .map(|fact| fact.text)
            .collect::<Vec<_>>();
        let history_sources = draft_history::augment(&mut facts, &profile)?;
        if facts.is_empty() {
            return Err(
                "Add reviewed qualifications or checked career history before drafting".into(),
            );
        }
        let template = selected_template(ws, &profile, kind)?;
        let description = ws
            .job_description(job_id)
            .map_err(|error| error.to_string())?;
        let facts_digest = ws
            .active_facts_digest()
            .map_err(|error| error.to_string())?;
        Ok(DraftSource {
            job,
            description,
            profile,
            facts,
            facts_digest,
            priority_facts,
            history_sources,
            template,
        })
    })
}

/// Reads the chosen template name and bytes for `kind` from the caller's workspace snapshot.
/// Returns `None` when the saved `profile` has no template for that kind.
///
/// # Errors
/// Returns an error when the selected template is missing or unreadable.
fn selected_template(
    ws: &Workspace,
    profile: &Value,
    kind: &str,
) -> Result<Option<(String, Vec<u8>)>, RequestError> {
    let Some(id) = draft_review::template_id(profile, kind)? else {
        return Ok(None);
    };
    let metadata = ws
        .document_info(id)
        .map_err(|error| error.to_string())?
        .ok_or("Selected template is unavailable")?;
    let bytes = ws
        .document_content(id)
        .map_err(|error| error.to_string())?
        .ok_or("Selected template is unavailable")?;
    Ok(Some((metadata.name, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_connectors::jobicy_status::Report;
    use waypoint_domain::ObservationStatus;

    #[test]
    fn batch_draft_refuses_closed_or_unverified_postings_before_admission() {
        let mut ws = Workspace::in_memory().unwrap();
        let id = JobIdentityId::new("fictional-jobicy-role").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: id.clone(),
                title: "Fictional calibration role".into(),
                employer: "Fictional lab".into(),
                location: String::new(),
                state: ApplicationState::Shortlisted,
                canonical_url: Some("https://jobicy.com/jobs/17-fictional".into()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: true,
                source: "jobicy".into(),
                requisition_id: None,
                posted_at: None,
            },
            None,
        )
        .unwrap();
        let check = ws.plan_jobicy_check(&id).unwrap();
        let request = json!({"id":id,"kind":"cv","batch":true});
        let send = |ws: &Workspace, body: &Value| {
            let mut response = Vec::new();
            crate::draft_routes::reply(&mut response, ws, "/api/draft/start", body)
                .unwrap()
                .unwrap_err()
                .reply(&mut response);
            let text = String::from_utf8(response).unwrap();
            let (header, body) = text.split_once("\r\n\r\n").unwrap();
            assert!(header.starts_with("HTTP/1.1 400 Bad Request"));
            serde_json::from_str::<Value>(body).unwrap()
        };
        let missing_facts = "Add reviewed qualifications or checked career history before drafting";
        assert_eq!(send(&ws, &request)["error"], missing_facts);
        for (minute, status) in [
            ("00", ObservationStatus::Closed),
            ("01", ObservationStatus::Unknown),
        ] {
            ws.record_jobicy_check(
                &check,
                &Report {
                    checked_at: format!("2026-12-04T16:{minute}:00Z"),
                    statuses: [(17, status)].into(),
                },
            )
            .unwrap();
            let response = send(&ws, &request);
            assert_eq!(response["code"], "draft_batch_job_unavailable");
            assert_eq!(
                response["error"],
                "Check the closed or unverified posting before drafting."
            );
            assert_eq!(
                send(&ws, &json!({"id":id,"kind":"cv"}))["error"],
                missing_facts
            );
        }
    }

    #[test]
    fn captured_draft_inputs_match_the_saved_review_digest() {
        let mut ws = Workspace::in_memory().unwrap();
        let saved = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/role","title":"Fictional calibration role","employer":"Fictional lab","description":"Review calibration records."}),
            1,
        )
        .unwrap();
        let job = JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap();
        ws.set_state(&job, ApplicationState::Shortlisted).unwrap();
        let fact = ws
            .add_fact(
                "Fictional instrument record",
                waypoint_workspace::FactOrigin::UserAttested,
            )
            .unwrap();
        ws.add_document("cv-original", "Modèle.pdf", b"original cv", 1)
            .unwrap();
        ws.add_document("cv-next", "New model.pdf", b"new cv", 2)
            .unwrap();
        ws.save_candidate_profile(
            r#"{"cv_template_id":"cv-original","document_instructions":"Use the original record"}"#,
        )
        .unwrap();
        let source = read_source(&ws, &job, "cv", &json!({"priority_ids":[fact]}), None).unwrap();
        let (_, template) = source.template.as_ref().unwrap();
        let template_hash = waypoint_domain::sha256_hex(template);
        let digest = draft_review::digest(
            &source.job,
            source.description.as_deref(),
            &source.facts_digest,
            &source.profile,
            Some(&template_hash),
            "cv",
        );
        assert_eq!(
            digest,
            draft_review::draft_context_digest(&ws, &job, "cv").unwrap()
        );
        assert_eq!(source.priority_facts, ["Fictional instrument record"]);
        assert_eq!(template, b"original cv");
        ws.save_candidate_profile(
            r#"{"cv_template_id":"cv-next","document_instructions":"Use the newer record"}"#,
        )
        .unwrap();
        assert_ne!(
            digest,
            draft_review::draft_context_digest(&ws, &job, "cv").unwrap()
        );
        assert_eq!(source.profile["cv_template_id"], "cv-original");
        assert_eq!(
            source.description.as_deref(),
            Some("Review calibration records.")
        );
    }

    #[test]
    fn template_read_returns_the_exact_profile_slot_name_and_bytes() {
        let ws = Workspace::in_memory().unwrap();
        ws.add_document("cv-id", "Modèle · 東京.pdf", b"original cv", 1)
            .unwrap();
        ws.add_document("letter-id", "Letter.pdf", b"original letter", 2)
            .unwrap();
        assert_eq!(selected_template(&ws, &json!({}), "cv").unwrap(), None);
        let profile = json!({"cv_template_id":"cv-id","cover_template_id":"letter-id"});
        assert_eq!(
            selected_template(&ws, &profile, "cv").unwrap(),
            Some(("Modèle · 東京.pdf".to_owned(), b"original cv".to_vec()))
        );
        assert_eq!(
            selected_template(&ws, &profile, "cover_letter").unwrap(),
            Some(("Letter.pdf".to_owned(), b"original letter".to_vec()))
        );
        let removed = json!({"cv_template_id":"removed","cover_template_id":"letter-id"});
        assert_eq!(
            selected_template(&ws, &removed, "cv")
                .unwrap_err()
                .to_string(),
            "Selected template is unavailable"
        );
    }
}

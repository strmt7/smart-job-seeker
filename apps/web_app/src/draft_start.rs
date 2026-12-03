//! Prepare the requested document and hand its bound inputs to the draft worker.

use crate::{
    answer_task, draft_context_digest, draft_history, draft_identity, draft_priority_facts,
    draft_request_id, draft_task, fit_candidate_context, fit_semantic_pool, load_draft_result,
    model_preferences, random_id, request_error::RequestError,
};
use serde_json::{json, Value};
use waypoint_domain::{ApplicationState, JobIdentityId};
use waypoint_workspace::Workspace;

/// Validates the requested saved role and draft kind from `body`, then starts
/// its worker with the current workspace evidence. A batch request rechecks
/// the archive state. An optional `request_id` lets a caller recover its exact
/// task. A template revision uses the explicitly reviewed prior draft.
/// Returns the registered task ID.
///
/// # Errors
/// Returns the failure to select a job, evidence, template or runtime, and
/// rejects a request whose job, template revision or identifier is unavailable.
pub(crate) fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let kind = body["kind"].as_str().unwrap_or("cover_letter");
    if !matches!(kind, "cover_letter" | "cv") {
        return Err("Unknown draft type".into());
    }
    let id =
        JobIdentityId::new(body["id"].as_str().ok_or("missing id")?).map_err(|e| e.to_string())?;
    if body["batch"] == true && ws.job_visibility(&id)?.is_some_and(|value| value.archived) {
        return Err("This job was archived before drafting. Restore it to resume.".into());
    }
    let job = ws
        .job(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    if !matches!(
        job.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) {
        return Err("Shortlist the job before drafting".into());
    }
    let (mut all_facts, _) = fit_candidate_context(ws)?;
    let priority_facts = draft_priority_facts(ws, &body["priority_ids"])?;
    let mut contact_facts = Vec::new();
    let profile: Value = match ws.candidate_profile().map_err(|e| e.to_string())? {
        Some(text) => serde_json::from_str(&text).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    let history_sources = draft_history::augment(&mut all_facts, &profile)?;
    if all_facts.is_empty() {
        return Err("Add reviewed qualifications or checked career history before drafting".into());
    }
    if kind == "cv" {
        contact_facts = draft_history::contact_facts(&profile);
    }
    let instructions = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(4000)
        .collect::<String>();
    let template = selected_template(ws, &profile, kind)?;
    let description = ws
        .job_description(&id)
        .map_err(|e| e.to_string())?
        .unwrap_or_default()
        .chars()
        .take(8000)
        .collect::<String>();
    let job_info = json!({"title":job.title,"employer":job.employer,"location":job.location,"description":description});
    let selection_listing = format!(
        "Title: {}\nEmployer: {}\nLocation: {}\nDescription: {}",
        job.title, job.employer, job.location, description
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
    let digest = draft_context_digest(ws, &id, kind)?;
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

/// Reads the chosen template name and bytes for `kind` from one workspace view.
/// Returns `None` when the saved `profile` has no template for that kind.
///
/// # Errors
/// Returns an error when the selected template is missing or unreadable.
fn selected_template(
    ws: &Workspace,
    profile: &Value,
    kind: &str,
) -> Result<Option<(String, Vec<u8>)>, RequestError> {
    let key = if kind == "cv" {
        "cv_template_id"
    } else {
        "cover_template_id"
    };
    let Some(id) = profile[key].as_str().filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    ws.read_snapshot(|ws| {
        let metadata = ws
            .document_info(id)
            .map_err(|error| error.to_string())?
            .ok_or("Selected template is unavailable")?;
        let bytes = ws
            .document_content(id)
            .map_err(|error| error.to_string())?
            .ok_or("Selected template is unavailable")?;
        Ok(Some((metadata.name, bytes)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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

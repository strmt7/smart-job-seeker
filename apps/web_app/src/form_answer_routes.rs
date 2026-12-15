//! Live form answer admission, current evidence and exact draft provenance.
use crate::{
    answer_task, campaign_constraints,
    draft_review::draft_context_digest,
    draft_task,
    fit_input::{
        fit_listing_excerpt, fit_listing_text, fit_reviewed_facts, fit_semantic_pool,
        load_fit_profile,
    },
    form_admission_id, form_destination_current, form_preview, history_answer_source, json_reply,
    model_preferences,
    request_error::{self, RequestError},
    verify_selected_choices, ReviewSession, SavedFormAnswer,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_applications::driver::BrowserDriver;
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Handles one live-answer POST at `path`, returning None for unrelated routes.
/// Preserves task scope, current evidence checks and the reviewed provenance cap.
/// # Errors
/// Rejects expired review, invalid field, mismatched task or unavailable advice.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/answer-start" => start(ws, session, body),
        "/api/form/answer-status" => status(ws, session, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Admits one local answer for the exact current review and field in `body`.
/// Returns its task ID only when the worker accepts it.
/// # Errors
/// Rejects expired review, changed page, ineligible field or unavailable worker.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"].as_str().ok_or("missing field")?;
    let task_id = form_admission_id(
        body,
        answer_task::LIVE_ADMISSION_PREFIX,
        "Invalid answer request ID",
    )?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id)
        .ok_or("Form session expired")?;
    check_answer_page(current)?;
    let input = answer_inputs(ws, current, selector)?;
    let model = model_preferences::for_native(ws)?;
    answer_task::start(
        answer_task::Purpose::LiveForm,
        task_id.clone(),
        model,
        input,
    )?;
    Ok(json!({"task_id":task_id}))
}

/// Collects a scoped task and rechecks current form and evidence before exposing it.
/// A completed text draft may be retained for exact provenance; checkbox advice
/// remains advisory and does not consume a text-draft slot.
/// # Errors
/// Rejects invalid scope, unavailable task or incomplete retained evidence.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let review = body["session_id"]
        .as_str()
        .filter(|id| !id.trim().is_empty());
    let field = body["selector"].as_str().filter(|id| !id.trim().is_empty());
    if id.starts_with(answer_task::LIVE_ADMISSION_PREFIX) && (review.is_none() || field.is_none()) {
        return Err("The answer task needs its review and field".into());
    }
    let mut result = answer_task::poll(id, answer_task::Purpose::LiveForm, review, field)?;
    if result["status"] == "complete" {
        let current = session
            .as_mut()
            .filter(|s| Some(s.id.as_str()) == result["session_id"].as_str());
        let fresh = current.and_then(|s| {
            if check_answer_page(s).is_err() {
                return None;
            }
            result["selector"]
                .as_str()
                .and_then(|selector| answer_inputs(ws, s, selector).ok())
        });
        if fresh.as_ref().map(|input| input.digest.as_str()) != result["digest"].as_str() {
            result = json!({"status":"failed","error":"The form or supporting information changed; inspect and draft again"});
        }
    }
    if result["status"] != "running" {
        result = answer_task::complete(id, result)?;
    }
    if result["status"] == "complete" {
        let current = session
            .as_mut()
            .filter(|s| Some(s.id.as_str()) == result["session_id"].as_str())
            .ok_or("Form session expired")?;
        // Checkbox evidence is advisory and cannot be attached as the
        // provenance of a boolean answer. Do not consume a text-draft
        // slot for it, particularly on forms with many checkboxes.
        let checkbox_advice = result["selector"].as_str().is_some_and(|selector| {
            current.preview.schema.fields.iter().any(|field| {
                field.selector == selector
                    && matches!(
                        field.field_type,
                        waypoint_applications::form_mapping::FormFieldType::Checkbox
                    )
            })
        });
        let available = !checkbox_advice
            && (current.answer_drafts.contains_key(id) || current.answer_drafts.len() < 20);
        if available {
            current.answer_drafts.insert(
                id.to_owned(),
                SavedFormAnswer {
                    selector: result["selector"]
                        .as_str()
                        .ok_or("Missing answer field")?
                        .to_owned(),
                    digest: result["digest"]
                        .as_str()
                        .ok_or("Missing answer digest")?
                        .to_owned(),
                    answer: result["answer"].clone(),
                },
            );
        }
        result["provenance_available"] = json!(available);
    } else if result["status"] == "failed" {
        if let Some(current) = session.as_mut() {
            current.answer_drafts.remove(id);
        }
    }
    Ok(result)
}

/// Reports whether the inspected `field` can receive local answer advice.
/// A field already marked for model/manual review is not eligible here.
pub(crate) fn answer_field_eligible(
    field: &waypoint_applications::form_mapping::FormField,
    model_review: bool,
) -> bool {
    use waypoint_applications::form_mapping::FormFieldType;
    !field.sensitive
        && !model_review
        && field.label.len() <= 1000
        && matches!(
            field.field_type,
            FormFieldType::Text
                | FormFieldType::Number { .. }
                | FormFieldType::TextArea
                | FormFieldType::Checkbox
        )
}

/// Reads the admissible field at `selector` in `session` and returns its
/// bounded advisory prompt inputs. Reads the destination, listing and
/// candidate profile and facts from one `ws` snapshot.
///
/// # Errors
/// Returns an error when the form, field, role or supporting inputs changed.
pub(crate) fn answer_inputs(
    ws: &Workspace,
    session: &ReviewSession,
    selector: &str,
) -> Result<answer_task::Inputs, String> {
    use waypoint_applications::form_mapping::FormFieldType;
    if session.created.elapsed() > session.ttl || session.filled {
        return Err("Inspect the current form again".into());
    }
    let field = session
        .preview
        .schema
        .fields
        .iter()
        .find(|f| f.selector == selector)
        .ok_or("Field is no longer available")?;
    if !answer_field_eligible(
        field,
        session.preview.model_review_selectors.contains(selector),
    ) {
        return Err("This question requires manual handling".into());
    }
    let (job, description, remote, all_facts, profile) = ws.read_snapshot(|ws| {
        let job = ws.job(&session.job_id)?.ok_or("Job not found")?;
        if !matches!(
            job.state,
            ApplicationState::Shortlisted | ApplicationState::Prepared
        ) || !form_destination_current(ws, &job, &session.url, session.listing_binding.as_ref())?
        {
            return Err("Job changed; inspect the form again".into());
        }
        let all_facts = fit_reviewed_facts(ws)?;
        let profile = load_fit_profile(ws)?;
        campaign_constraints(&profile)?;
        if all_facts.is_empty() {
            return Err("Add reviewed qualifications before drafting an answer".into());
        }
        let description = ws.job_description(&session.job_id)?.unwrap_or_default();
        let remote = ws.job_remote_status(&session.job_id)?;
        Ok::<_, request_error::RequestError>((job, description, remote, all_facts, profile))
    })?;
    if Sha256Digest::of(&profile.to_string()) != session.profile_digest {
        return Err("Profile changed; inspect the form again".into());
    }
    let full_listing = fit_listing_text(&job, &description, remote);
    let (listing, _) = fit_listing_excerpt(&full_listing);
    let instructions: String = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(2000)
        .collect();
    let question = if matches!(field.field_type, FormFieldType::Checkbox) {
        format!("Explain whether the candidate's reviewed qualifications support selecting this checkbox. Do not infer experience or recommend an answer without support. Checkbox question and option: {}", field.label)
    } else {
        field.label.clone()
    };
    let facts = fit_semantic_pool(&all_facts, &format!("{question}\n{listing}"));
    let available_facts = all_facts.len();
    let digest = Sha256Digest::of(&json!({"version":"answer-semantic-v1","session":session.id,"schema":session.preview.schema.schema_hash_input(),"selector":selector,"question":question,"listing":listing,"all_facts":all_facts,"facts":facts,"instructions":instructions}).to_string()).as_str().to_owned();
    Ok(answer_task::Inputs {
        numeric_only: matches!(field.field_type, FormFieldType::Number { .. }),
        max_length_utf16: field.max_length_utf16,
        min_length_utf16: field.min_length_utf16,
        session_id: session.id.clone(),
        selector: selector.to_owned(),
        digest,
        question,
        listing,
        facts,
        available_facts,
        instructions,
    })
}

/// Attaches exact current history, form-answer or letter source evidence to
/// the requested `fields` described by `body`, using the active `session`.
/// Edited text must remove its old draft link before it can be filled.
/// # Errors
/// Rejects stale/foreign source, duplicate link or mismatched field/value.
pub(crate) fn attach_answer_provenance(
    ws: &Workspace,
    session: &ReviewSession,
    body: &Value,
    fields: &mut [Value],
) -> Result<(), String> {
    let Some(answers) = body.get("answers").and_then(Value::as_array) else {
        return Ok(());
    };
    if answers
        .iter()
        .any(|answer| answer.get("history_source").is_some())
    {
        let profile: Value = ws
            .candidate_profile()
            .map_err(|error| error.to_string())?
            .map(|raw| serde_json::from_str(&raw))
            .transpose()
            .map_err(|_| "Stored profile is invalid")?
            .unwrap_or(json!({}));
        if Sha256Digest::of(&profile.to_string()) != session.profile_digest {
            return Err("Profile changed; inspect the form again".into());
        }
        history_answer_source::attach(&profile, &session.preview, answers, fields)?;
    }
    let mut used = std::collections::HashSet::new();
    for answer in answers {
        if let Some(value) = answer.get("letter_draft_id") {
            let id = value
                .as_str()
                .filter(|id| !id.is_empty() && id.len() <= 128)
                .ok_or("Invalid cover-letter draft identifier")?;
            if answer.get("draft_id").is_some() || !used.insert(id) {
                return Err(
                    "A draft cannot be linked to multiple answers or combined with another draft"
                        .into(),
                );
            }
            let selector = answer["selector"].as_str().ok_or("Missing answer field")?;
            let text = answer["value"]
                .as_str()
                .ok_or("Invalid cover-letter answer")?;
            let provenance = letter_answer_provenance(ws, &session.job_id, id, text)?;
            let field = fields
                .iter_mut()
                .find(|field| field["selector"].as_str() == Some(selector))
                .ok_or("Linked answer field is missing")?;
            field["source_cover_letter_draft"] = provenance;
            continue;
        }
        let id = match answer.get("draft_id") {
            None => continue,
            Some(Value::String(id)) if !id.is_empty() => id.as_str(),
            _ => return Err("Invalid linked draft identifier".into()),
        };
        if !used.insert(id) {
            return Err("A draft cannot be linked to multiple answers".into());
        }
        let selector = answer["selector"].as_str().ok_or("Missing answer field")?;
        let draft = session
            .answer_drafts
            .get(id)
            .ok_or("The linked answer draft is no longer available; review the answer again")?;
        let fresh = answer_inputs(ws, session, selector)?;
        if draft.selector != selector
            || draft.digest != fresh.digest
            || draft.answer["text"].as_str() != answer["value"].as_str()
        {
            return Err(
                "The linked draft or its supporting information changed; review the answer again"
                    .into(),
            );
        }
        let field = fields
            .iter_mut()
            .find(|field| field["selector"].as_str() == Some(selector))
            .ok_or("Linked answer field is missing")?;
        field["source_draft"] = json!({"task_id":id,"sources":draft.answer["sources"],"selection":draft.answer["selection"],"evidence_check":draft.answer["evidence_check"],"note":"The reviewed answer exactly matched this local draft. Model citations and checks are advisory."});
    }
    Ok(())
}

/// Returns advisory provenance for the saved cover-letter draft `id` of `job`
/// against the reviewed `text` and current draft context.
/// # Errors
/// Rejects missing/malformed draft or unavailable context evidence.
pub(crate) fn letter_answer_provenance(
    ws: &Workspace,
    job: &JobIdentityId,
    id: &str,
    text: &str,
) -> Result<Value, String> {
    let bytes = ws
        .generated_draft(id, job)
        .map_err(|e| e.to_string())?
        .ok_or("The saved cover-letter draft is no longer available")?;
    let cached: Value = serde_json::from_slice(&bytes).map_err(|_| "Saved draft is invalid")?;
    let digest = draft_context_digest(ws, job, "cover_letter")?;
    draft_task::export_provenance(&cached, id, job.as_str(), "cover_letter", &digest, text)
}

/// Re-inspects the active review's page and selected choices without changing
/// them. Returns success only for the same schema, origin and review barriers.
/// # Errors
/// Requires a new inspection when current page or selected values changed.
pub(crate) fn check_answer_page(session: &mut ReviewSession) -> Result<(), String> {
    let live = session
        .driver
        .inspect_current()
        .map_err(|e| e.to_string())?;
    if session.driver.review_binding_changed()
        || !form_preview::same_reviewable_walls(&session.preview, &live.walls)
        || live.schema != session.preview.schema
        || live.origin != session.preview.schema.origin
    {
        return Err("The page changed or needs manual attention; inspect again".into());
    }
    verify_selected_choices(session)?;
    Ok(())
}

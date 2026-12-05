//! Saved evidence and prompt bindings shared by document planning, review and editing.
use crate::{
    answer_task, attempt_record, campaign_constraints, document_read_routes, docx_edit_task,
    draft_history,
    fit_input::{
        fit_inputs, fit_listing_excerpt, fit_listing_text, fit_reviewed_facts, full_job_listing,
        load_fit_profile,
    },
    history_record_choice, request_error, template_plan, template_suggest,
};
use serde_json::{json, Value};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Bounded visual-review prompt, persisted binding, reference date and source coverage.
pub(crate) struct DocumentVisualContext {
    pub(crate) prompt: String,
    pub(crate) digest: String,
    pub(crate) reference_date_utc: String,
    pub(crate) source_coverage: Value,
}

/// Saved inputs shared by the visual prompt and its persisted review binding.
struct DocumentVisualInputs {
    posting: waypoint_store::StoredJob,
    description: String,
    facts_digest: String,
    profile: Value,
}

impl DocumentVisualInputs {
    /// Reads the full evidence for visual review of `job` from `ws`. A caller
    /// collecting more inputs can keep this read in its existing snapshot.
    fn read(ws: &Workspace, job: &JobIdentityId) -> Result<Self, request_error::RequestError> {
        Ok(Self {
            posting: ws.job(job)?.ok_or("Job not found")?,
            description: ws.job_description(job)?.unwrap_or_default(),
            facts_digest: ws.active_facts_digest()?,
            profile: load_fit_profile(ws)?,
        })
    }

    /// Returns the persisted review binding for these inputs on the UTC date
    /// `reference_date_utc`. It includes evidence omitted from the model prompt.
    fn digest(&self, reference_date_utc: &str) -> Sha256Digest {
        Sha256Digest::of(
            &json!({"version":"document-visual-context-v7","reference_date_utc":reference_date_utc,
                "title":self.posting.title,"employer":self.posting.employer,"location":self.posting.location,
                "description":self.description,"facts_digest":self.facts_digest,"profile":self.profile})
            .to_string(),
        )
    }
}

/// Returns the bounded prompt and saved-review binding for `job` using the
/// current host date in UTC.
/// # Errors
/// Rejects unavailable workspace evidence or host UTC date.
pub(crate) fn document_visual_context(
    ws: &Workspace,
    job: &JobIdentityId,
) -> Result<DocumentVisualContext, String> {
    let reference_date_utc = history_record_choice::current_utc_date()
        .ok_or("Host UTC date is unavailable for document review")?;
    document_visual_context_on_date(ws, job, reference_date_utc)
}

/// Captures the inputs for `job` at `reference_date_utc` in one workspace
/// snapshot. Returns the model prompt, review binding and evidence coverage.
/// # Errors
/// Rejects missing job or candidate evidence, invalid constraints or unreadable inputs.
pub(crate) fn document_visual_context_on_date(
    ws: &Workspace,
    job: &JobIdentityId,
    reference_date_utc: String,
) -> Result<DocumentVisualContext, String> {
    let (facts, remote, inputs) = ws.read_snapshot(|ws| {
        let facts = fit_reviewed_facts(ws)?;
        let inputs = DocumentVisualInputs::read(ws, job)?;
        campaign_constraints(&inputs.profile)?;
        let remote = ws.job_remote_status(job)?;
        Ok::<_, request_error::RequestError>((facts, remote, inputs))
    })?;
    let full_listing = fit_listing_text(&inputs.posting, &inputs.description, remote);
    let (listing, _) = fit_listing_excerpt(&full_listing);
    let profile = &inputs.profile;
    let instructions = profile["document_instructions"].as_str().unwrap_or("");
    let digest = inputs.digest(&reference_date_utc).as_str().to_owned();
    let sources = draft_history::review_sources(&facts, profile, &listing)?;
    let source_coverage = json!({"available":sources["available"],"supplied":sources["supplied"],"omitted":sources["omitted"],"checked_history_available":sources["checked_history_available"],"scope":sources["scope"]});
    let posting_excerpt = answer_task::json_prefix(&listing, 2500);
    let instruction_excerpt = answer_task::json_prefix(instructions, 750);
    let prompt=format!("Authoritative reference date from the host clock (UTC): {}. Use this date for temporal comparisons, never a training-time date.\nPosting excerpt (shortened: {}): {}\nCandidate document sources: {}\nDocument instructions (shortened: {}): {}\nOmitted context is unassessed. Do not infer that a claim is false solely because its source is missing from this bounded context.",reference_date_utc,posting_excerpt.len()<listing.len(),posting_excerpt,sources,instruction_excerpt.len()<instructions.len(),instruction_excerpt);
    Ok(DocumentVisualContext {
        prompt,
        digest,
        reference_date_utc,
        source_coverage,
    })
}

/// Returns the current persisted visual review binding for `job`. Callers
/// can use the same workspace snapshot as their other saved-review checks.
/// # Errors
/// Rejects an unavailable host UTC date or unreadable current job context.
pub(crate) fn document_visual_digest(
    ws: &Workspace,
    job: &JobIdentityId,
) -> Result<Sha256Digest, String> {
    let date = history_record_choice::current_utc_date()
        .ok_or("Host UTC date is unavailable for document review")?;
    Ok(DocumentVisualInputs::read(ws, job)?.digest(&date))
}

/// Reads the archived review for `job` and `attempt` and compares it with
/// the supplied PDF `bytes` and current job/candidate context in `ws`.
/// Returns the completed review only when both bindings still match.
/// # Errors
/// Rejects missing, incomplete or superseded review evidence.
pub(crate) fn verified_visual_review(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
    bytes: &[u8],
) -> Result<Value, String> {
    let review = attempt_record::document_visual_review(ws, job, attempt)?;
    let context = document_visual_digest(ws, job)?;
    if review["document_sha256"].as_str() != Some(waypoint_domain::sha256_hex(bytes).as_str())
        || review["context_sha256"].as_str() != Some(context.as_str())
        || review["status"] != "complete"
        || review["report"]["complete"] != true
    {
        return Err("The selected visual review does not match this PDF and current job context; review again".into());
    }
    Ok(review)
}

/// Captures the selected `document_id` and the saved role identified by `job_id`.
/// Returns the source bytes, planning context and digest used to recheck a plan.
/// # Errors
/// Rejects missing or unsupported templates and unreadable saved job context.
pub(crate) fn template_plan_inputs(
    ws: &Workspace,
    document_id: &str,
    job_id: &JobIdentityId,
) -> Result<template_plan::Inputs, String> {
    let (name, source, ()) =
        document_read_routes::read_source(ws, document_id, "Document not found", |name| {
            if matches!(
                name.rsplit_once('.')
                    .map(|(_, ext)| ext.to_ascii_lowercase())
                    .as_deref(),
                Some("docx" | "pdf")
            ) {
                Ok(())
            } else {
                Err("Choose a PDF or DOCX template".into())
            }
        })?;
    let listing = full_job_listing(ws, job_id)?;
    let profile: Value = ws
        .candidate_profile()
        .map_err(|e| e.to_string())?
        .map(|value| serde_json::from_str(&value).map_err(|_| "Stored profile is invalid"))
        .transpose()?
        .unwrap_or_else(|| json!({}));
    let instructions = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let context = docx_edit_task::job_context_digest(ws, job_id.as_str())?;
    let digest = template_plan::input_digest(document_id, &source, &context);
    Ok(template_plan::Inputs {
        document_id: document_id.to_owned(),
        name,
        source,
        job_id: job_id.as_str().to_owned(),
        listing,
        instructions,
        digest,
    })
}

/// Captures the saved template, job context and exact original `before` passage.
/// Returns bounded facts and instructions together with the digests used to
/// match the originating plan and suggestion.
/// # Errors
/// Rejects invalid passages, unsupported documents and unavailable context.
pub(crate) fn template_suggestion_inputs(
    ws: &Workspace,
    document_id: &str,
    job_id: &JobIdentityId,
    before: &str,
) -> Result<template_suggest::Inputs, String> {
    if before.is_empty() || before.len() > 1000 || before.chars().any(char::is_control) {
        return Err("Choose a single-line passage up to 1000 bytes".into());
    }
    let document = ws
        .document_info(document_id)
        .map_err(|e| e.to_string())?
        .ok_or("Document not found")?;
    if !document.name.to_ascii_lowercase().ends_with(".docx")
        && !document.name.to_ascii_lowercase().ends_with(".pdf")
    {
        return Err("Choose a PDF or DOCX template".into());
    }
    let source = ws
        .document_content(document_id)
        .map_err(|e| e.to_string())?
        .ok_or("Document not found")?;
    let (facts, _, _, _) = fit_inputs(ws, job_id)?;
    let listing = full_job_listing(ws, job_id)?;
    let profile: Value = match ws.candidate_profile().map_err(|e| e.to_string())? {
        Some(value) => serde_json::from_str(&value).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    let instructions: String = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(2000)
        .collect();
    let job_context = docx_edit_task::job_context_digest(ws, job_id.as_str())?;
    let plan_digest = template_plan::input_digest(document_id, &source, &job_context);
    let digest=Sha256Digest::of(&json!({"kind":"template_suggestion_v2","document":document_id,"source":waypoint_domain::sha256_hex(&source),"before":before,"job":job_id.as_str(),"listing":listing,"facts":facts,"instructions":instructions,"job_context":job_context}).to_string()).as_str().to_owned();
    Ok(template_suggest::Inputs {
        document_id: document_id.to_owned(),
        document_name: document.name,
        job_id: job_id.as_str().to_owned(),
        digest,
        plan_digest,
        source,
        before: before.to_owned(),
        listing,
        job_excerpt: None,
        facts,
        instructions,
    })
}

/// Validates ordered reviewed `edits` for `document_id` and optional `job_id`
/// against the current stored suggestion context in `ws`.
/// Returns changes for the CPU edit worker in the original order.
/// # Errors
/// Rejects invalid queue size, malformed evidence and changed bindings.
pub(crate) fn validate_template_edit_bindings(
    ws: &Workspace,
    document_id: &str,
    job_id: Option<&str>,
    edits: &[Value],
) -> Result<Vec<docx_edit_task::Edit>, String> {
    if edits.is_empty() || edits.len() > 5 {
        return Err("Queue between one and five changes".into());
    }
    edits
        .iter()
        .map(|edit| {
            let before = edit["before"].as_str().ok_or("Missing original text")?;
            let after = edit["after"].as_str().ok_or("Missing replacement text")?;
            let job_evidence = edit
                .get("job_evidence")
                .map(|value| {
                    serde_json::from_value::<template_plan::BoundJobExcerpt>(value.clone())
                        .map_err(|_| "Invalid job excerpt for this suggestion")
                })
                .transpose()?;
            if let Some(digest) = edit.get("suggestion_digest") {
                let digest = digest
                    .as_str()
                    .filter(|value| value.len() == 64)
                    .ok_or("Invalid suggestion context")?;
                let job = job_id.ok_or("Select the job used for the suggestion")?;
                if edit["suggestion_job_id"].as_str() != Some(job) {
                    return Err("The job for a queued suggestion changed; suggest again".into());
                }
                let job = JobIdentityId::new(job).map_err(|e| e.to_string())?;
                let current = template_suggestion_inputs(ws, document_id, &job, before)?;
                let valid = job_evidence
                    .as_ref()
                    .map_or(current.digest == digest, |evidence| {
                        evidence.binding_sha256 == digest
                            && evidence.matches(&current.listing, &current.digest, after)
                    });
                if !valid {
                    return Err(
                        "The template, job, replacement or evidence changed; suggest again".into(),
                    );
                }
            } else if job_evidence.is_some() {
                return Err("The job excerpt needs its original suggestion identity".into());
            }
            Ok(docx_edit_task::Edit {
                before: before.to_owned(),
                after: after.to_owned(),
                job_evidence,
            })
        })
        .collect()
}

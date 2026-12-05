//! Saved evidence and prompt bindings shared by document planning, review and editing.
use crate::{
    answer_task, attempt_record, campaign_constraints, document_read_routes, docx_edit_task,
    draft_history,
    fit_input::{
        fit_listing_excerpt, fit_listing_text, fit_reviewed_facts, legacy_fit_for_listing,
        load_fit_profile, profile_fit_instructions,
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

/// Saved role fields shared by the full listing and the original job binding.
/// An absent description is distinct from an empty saved description in the
/// persisted binding, though both render as empty listing text.
struct TemplateRoleFields {
    job: waypoint_store::StoredJob,
    description: Option<String>,
    remote: Option<bool>,
}

impl TemplateRoleFields {
    /// Reads each saved role field once from the caller's existing snapshot.
    fn read(ws: &Workspace, job_id: &JobIdentityId) -> Result<Self, String> {
        Ok(Self {
            job: ws
                .job(job_id)
                .map_err(|error| error.to_string())?
                .ok_or("Job not found")?,
            description: ws
                .job_description(job_id)
                .map_err(|error| error.to_string())?,
            remote: ws
                .job_remote_status(job_id)
                .map_err(|error| error.to_string())?,
        })
    }

    /// Formats the full saved listing without repeating any workspace reads.
    fn listing(&self) -> String {
        fit_listing_text(
            &self.job,
            self.description.as_deref().unwrap_or_default(),
            self.remote,
        )
    }
}

/// Common saved role and candidate projection for template planning, advice
/// and edit/archive binding. Keeps the original legacy fit and job digests.
struct TemplateJobContext {
    listing: String,
    facts: Vec<String>,
    document_instructions: String,
    bounded_document_instructions: String,
    digest: String,
}

impl TemplateJobContext {
    /// Captures planning inputs in their original validation order: selected
    /// role, profile, reviewed facts and fit constraints, then profile revision.
    fn for_plan(ws: &Workspace, job_id: &JobIdentityId) -> Result<Self, String> {
        let role = TemplateRoleFields::read(ws, job_id)?;
        let profile: Value = ws
            .candidate_profile()
            .map_err(|error| error.to_string())?
            .map(|value| serde_json::from_str(&value).map_err(|_| "Stored profile is invalid"))
            .transpose()?
            .unwrap_or_else(|| json!({}));
        let facts = fit_reviewed_facts(ws).map_err(|error| error.to_string())?;
        let fit_instructions = profile_fit_instructions(&profile)?
            .chars()
            .take(2000)
            .collect::<String>();
        Self::project(ws, role, profile, &facts, &fit_instructions)
    }

    /// Captures passage advice and edit binding inputs in their original
    /// validation order: reviewed facts, profile and fit constraints, then role.
    fn for_advice(ws: &Workspace, job_id: &JobIdentityId) -> Result<Self, String> {
        let facts = fit_reviewed_facts(ws).map_err(|error| error.to_string())?;
        let profile = load_fit_profile(ws)?;
        let fit_instructions = profile_fit_instructions(&profile)?
            .chars()
            .take(2000)
            .collect::<String>();
        let role = TemplateRoleFields::read(ws, job_id)?;
        Self::project(ws, role, profile, &facts, &fit_instructions)
    }

    /// Returns the full listing, selected facts, document instructions and
    /// persisted job binding from the captured evidence. Reads the revision
    /// once; all subsequent projections are local.
    fn project(
        ws: &Workspace,
        role: TemplateRoleFields,
        profile: Value,
        facts: &[String],
        fit_instructions: &str,
    ) -> Result<Self, String> {
        let listing = role.listing();
        let (facts, _, fit_digest) = legacy_fit_for_listing(&listing, facts, fit_instructions);
        let revision = ws.profile_revision().map_err(|error| error.to_string())?;
        let document_instructions = profile["document_instructions"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let bounded_document_instructions: String =
            document_instructions.chars().take(2000).collect();
        let digest = waypoint_domain::sha256_hex(
            json!({"job":role.job,"description":role.description,"fit":fit_digest,
                "profile_revision":revision,"document_instructions":bounded_document_instructions})
            .to_string()
            .as_bytes(),
        );
        Ok(Self {
            listing,
            facts,
            document_instructions,
            bounded_document_instructions,
            digest,
        })
    }
}

/// Computes the existing saved job binding for reviewed template publication
/// or archive recovery. Production callers own the current read/write snapshot.
/// # Errors
/// Rejects invalid or unavailable job and candidate evidence.
pub(crate) fn job_context_digest(ws: &Workspace, job: &str) -> Result<String, String> {
    let job = JobIdentityId::new(job).map_err(|error| error.to_string())?;
    Ok(TemplateJobContext::for_advice(ws, &job)?.digest)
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
    let (name, source, listing, instructions, context) = ws.read_snapshot(|ws| {
        let (name, source, ()) = document_read_routes::source_in_snapshot(
            ws,
            document_id,
            "Document not found",
            |name| {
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
            },
        )?;
        let context = TemplateJobContext::for_plan(ws, job_id)?;
        Ok::<_, request_error::RequestError>((
            name,
            source,
            context.listing,
            context.document_instructions,
            context.digest,
        ))
    })?;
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

/// Validates a passage before reading any suggestion evidence.
fn validate_suggestion_passage(before: &str) -> Result<(), String> {
    if before.is_empty() || before.len() > 1000 || before.chars().any(char::is_control) {
        return Err("Choose a single-line passage up to 1000 bytes".into());
    }
    Ok(())
}

/// Immutable common evidence for one or several passages from the same
/// source and saved role. Contains only the source digest, not another copy
/// of the document bytes.
struct TemplateSuggestionBasis {
    document_id: String,
    source_sha256: String,
    job_id: String,
    listing: String,
    facts: Vec<String>,
    instructions: String,
    job_context: String,
    plan_digest: String,
}

impl TemplateSuggestionBasis {
    /// Projects suggestion evidence from the caller's already validated source
    /// and current saved role within the existing workspace snapshot.
    /// # Errors
    /// Rejects unreadable job or candidate evidence.
    fn from_source(
        ws: &Workspace,
        document_id: &str,
        source: &[u8],
        job_id: &JobIdentityId,
    ) -> Result<Self, String> {
        let TemplateJobContext {
            listing,
            facts,
            bounded_document_instructions: instructions,
            digest: job_context,
            ..
        } = TemplateJobContext::for_advice(ws, job_id)?;
        let source_sha256 = waypoint_domain::sha256_hex(source);
        let plan_digest =
            template_plan::input_digest_from_sha(document_id, &source_sha256, &job_context);
        Ok(Self {
            document_id: document_id.to_owned(),
            source_sha256,
            job_id: job_id.as_str().to_owned(),
            listing,
            facts,
            instructions,
            job_context,
            plan_digest,
        })
    }

    /// Returns the existing v2 suggestion digest for the exact `before` passage.
    fn digest_for(&self, before: &str) -> String {
        Sha256Digest::of(&json!({"kind":"template_suggestion_v2","document":self.document_id,"source":self.source_sha256,"before":before,"job":self.job_id,"listing":self.listing,"facts":self.facts,"instructions":self.instructions,"job_context":self.job_context}).to_string()).as_str().to_owned()
    }

    /// Transfers the precise saved job binding for reviewed-edit preparation.
    fn into_job_binding(self) -> CapturedTemplateJobBinding {
        CapturedTemplateJobBinding {
            document_id: self.document_id,
            source_sha256: self.source_sha256,
            job_id: self.job_id,
            digest: self.job_context,
        }
    }
}

/// The owned source and common evidence needed to start one passage advice task.
struct TemplateSuggestionContext {
    name: String,
    source: Vec<u8>,
    basis: TemplateSuggestionBasis,
}

impl TemplateSuggestionContext {
    /// Reads the selected document and role from the caller's snapshot.
    /// Returns owned source bytes and common suggestion evidence.
    /// # Errors
    /// Rejects missing or unsupported templates and unreadable saved context.
    fn read(ws: &Workspace, document_id: &str, job_id: &JobIdentityId) -> Result<Self, String> {
        let (name, source, ()) = document_read_routes::source_in_snapshot(
            ws,
            document_id,
            "Document not found",
            |name| {
                let lower = name.to_ascii_lowercase();
                if lower.ends_with(".docx") || lower.ends_with(".pdf") {
                    Ok(())
                } else {
                    Err("Choose a PDF or DOCX template".into())
                }
            },
        )?;
        let basis = TemplateSuggestionBasis::from_source(ws, document_id, &source, job_id)?;
        Ok(Self {
            name,
            source,
            basis,
        })
    }

    /// Consumes the captured source and evidence for the exact `before` passage.
    fn into_inputs(self, before: &str) -> template_suggest::Inputs {
        let digest = self.basis.digest_for(before);
        template_suggest::Inputs {
            document_id: self.basis.document_id,
            document_name: self.name,
            job_id: self.basis.job_id,
            digest,
            plan_digest: self.basis.plan_digest,
            source: self.source,
            before: before.to_owned(),
            listing: self.basis.listing,
            job_excerpt: None,
            facts: self.basis.facts,
            instructions: self.basis.instructions,
        }
    }
}

/// Internal job binding captured while validating linked reviewed changes.
/// It is usable only for the same document, source bytes and saved role.
pub(crate) struct CapturedTemplateJobBinding {
    document_id: String,
    source_sha256: String,
    job_id: String,
    digest: String,
}

impl CapturedTemplateJobBinding {
    /// Returns the original job digest for the same document, source and job.
    /// Rejects a binding from a different reviewed source or role.
    pub(crate) fn into_digest_for(
        self,
        document_id: &str,
        source_sha256: &str,
        job_id: Option<&str>,
    ) -> Result<String, String> {
        if self.document_id != document_id
            || self.source_sha256 != source_sha256
            || Some(self.job_id.as_str()) != job_id
        {
            return Err(
                "The captured template and job context do not match the reviewed edit".into(),
            );
        }
        Ok(self.digest)
    }
}

/// Validated ordered changes and optional job binding captured in one snapshot.
pub(crate) struct ReviewedTemplateEdits {
    pub(crate) edits: Vec<docx_edit_task::Edit>,
    pub(crate) job_binding: Option<CapturedTemplateJobBinding>,
}

/// Captures the saved template, job context and exact original `before` passage
/// in one workspace snapshot. Returns the bounded model inputs and original
/// plan and suggestion digests after the snapshot has closed.
/// # Errors
/// Rejects invalid passages, unsupported documents and unavailable context.
pub(crate) fn template_suggestion_inputs(
    ws: &Workspace,
    document_id: &str,
    job_id: &JobIdentityId,
    before: &str,
) -> Result<template_suggest::Inputs, String> {
    validate_suggestion_passage(before)?;
    let context = ws.read_snapshot(|ws| {
        TemplateSuggestionContext::read(ws, document_id, job_id)
            .map_err(request_error::RequestError::from)
    })?;
    Ok(context.into_inputs(before))
}

/// Validates ordered reviewed `edits` for `document_id` and optional `job_id`
/// against the current stored suggestion context in the caller's workspace
/// snapshot. Uses the already validated source bytes and one common projection
/// for all suggestion-linked changes. Returns the ordered edits and, when
/// captured, the exact job binding for the same preparation snapshot.
/// # Errors
/// Rejects invalid queue size, malformed evidence and changed bindings.
pub(crate) fn validate_template_edit_bindings_in_snapshot(
    ws: &Workspace,
    document_id: &str,
    source: &[u8],
    job_id: Option<&str>,
    edits: &[Value],
) -> Result<ReviewedTemplateEdits, String> {
    validate_template_edit_bindings_using(job_id, edits, |job| {
        TemplateSuggestionBasis::from_source(ws, document_id, source, job)
    })
}

/// Validates the ordered queue using a lazily captured common suggestion context.
/// The reader is invoked at most once, and never for a manual-only queue.
fn validate_template_edit_bindings_using(
    job_id: Option<&str>,
    edits: &[Value],
    mut read_context: impl FnMut(&JobIdentityId) -> Result<TemplateSuggestionBasis, String>,
) -> Result<ReviewedTemplateEdits, String> {
    if edits.is_empty() || edits.len() > 5 {
        return Err("Queue between one and five changes".into());
    }
    let mut common = None;
    let edits = edits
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
                validate_suggestion_passage(before)?;
                let context = common
                    .get_or_insert_with(|| read_context(&job))
                    .as_ref()
                    .map_err(Clone::clone)?;
                let current = context.digest_for(before);
                let valid = job_evidence.as_ref().map_or(current == digest, |evidence| {
                    evidence.binding_sha256 == digest
                        && evidence.matches(&context.listing, &current, after)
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
        .collect::<Result<Vec<_>, String>>()?;
    let job_binding = common
        .and_then(Result::ok)
        .map(TemplateSuggestionBasis::into_job_binding);
    Ok(ReviewedTemplateEdits { edits, job_binding })
}

/// Opens a snapshot for independent fixture callers; production edit admission
/// already owns the snapshot containing source and queue preparation.
#[cfg(test)]
pub(crate) fn validate_template_edit_bindings(
    ws: &Workspace,
    document_id: &str,
    job_id: Option<&str>,
    edits: &[Value],
) -> Result<Vec<docx_edit_task::Edit>, String> {
    Ok(ws.read_snapshot(|ws| {
        validate_template_edit_bindings_using(job_id, edits, |job| {
            Ok(TemplateSuggestionContext::read(ws, document_id, job)?.basis)
        })
        .map(|reviewed| reviewed.edits)
        .map_err(request_error::RequestError::from)
    })?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_workspace::FactOrigin;

    /// Builds deterministic saved evidence without invoking a model.
    fn seed_template_context(ws: &mut Workspace) -> JobIdentityId {
        let description = format!(
            "{} Required: fictional π calibration. {}",
            "a".repeat(2500),
            "b".repeat(14000)
        );
        let added = crate::manual_job::add(
            ws,
            &json!({"url":"https://example.invalid/template-context","title":"Fictional engineer",
                "employer":"Fictional employer","description":description}),
            1,
        )
        .unwrap();
        let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        ws.add_fact("Fictional software experience", FactOrigin::UserAttested)
            .unwrap();
        ws.save_candidate_profile(
            &json!({"document_instructions":"Use concise München phrasing."}).to_string(),
        )
        .unwrap();
        ws.add_document(
            "template",
            "fictional.docx",
            b"fictional template source",
            1,
        )
        .unwrap();
        job
    }

    /// Returns an isolated workspace and deterministic saved role.
    fn template_context_fixture() -> (Workspace, JobIdentityId) {
        let mut ws = Workspace::in_memory().unwrap();
        let job = seed_template_context(&mut ws);
        (ws, job)
    }

    #[test]
    fn exact_template_context_digest_fixture() {
        let (ws, job) = template_context_fixture();
        let plan = template_plan_inputs(&ws, "template", &job).unwrap();
        let suggestion =
            template_suggestion_inputs(&ws, "template", &job, "Built π tools").unwrap();
        let other = template_suggestion_inputs(&ws, "template", &job, "Measured outcomes").unwrap();
        assert_eq!(plan.digest, suggestion.plan_digest);
        assert_eq!(plan.listing, suggestion.listing);
        assert!(plan.listing.contains("Required: fictional π calibration."));
        assert_eq!(suggestion.instructions, "Use concise München phrasing.");
        assert_ne!(suggestion.digest, other.digest);
        assert_eq!(
            plan.digest,
            "e71f04e4aa06bef5ca11a16f44f25c66d1e418245acf6c041137c650d8fccd36"
        );
        assert_eq!(
            suggestion.digest,
            "a5e3c26c3263fae7476a2b68b06fdef3e010022d838faec1a7f43ca2df96a747"
        );
        assert_eq!(
            other.digest,
            "e938b013c80f085dd6f9cef86bf8534fa39b4c3890f27a2d2fb08277426bb132"
        );
    }

    /// Independently reconstructs the previous persisted edit binding from
    /// the original fit helper and individual saved fields.
    fn legacy_job_digest(ws: &Workspace, job: &JobIdentityId) -> String {
        let (_, _, _, fit_digest) = crate::fit_input::fit_inputs(ws, job).unwrap();
        let revision = ws.profile_revision().unwrap();
        let listing = ws.job(job).unwrap().unwrap();
        let description = ws.job_description(job).unwrap();
        let profile: Value = ws
            .candidate_profile()
            .unwrap()
            .map(|value| serde_json::from_str(&value).unwrap())
            .unwrap_or_else(|| json!({}));
        let instructions: String = profile["document_instructions"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(2000)
            .collect();
        waypoint_domain::sha256_hex(
            json!({"job":listing,"description":description,"fit":fit_digest,
                "profile_revision":revision,"document_instructions":instructions})
            .to_string()
            .as_bytes(),
        )
    }

    #[test]
    fn shared_job_context_preserves_absent_description_and_instruction_bounds() {
        let (mut ws, existing) = template_context_fixture();
        let added = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/no-description","title":"Fictional analyst",
                "employer":"Fictional employer","remote":false}),
            2,
        )
        .unwrap();
        let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let instructions = "π".repeat(2100);
        ws.save_candidate_profile(&json!({"document_instructions":instructions,
            "search_remote_only":"on","search_locations":"Athens\nBerlin","instructions":"Use measured facts."}).to_string()).unwrap();
        assert_eq!(ws.job_description(&job).unwrap(), None);
        let absent = job_context_digest(&ws, job.as_str()).unwrap();
        assert_eq!(absent, legacy_job_digest(&ws, &job));
        assert_eq!(
            job_context_digest(&ws, existing.as_str()).unwrap(),
            legacy_job_digest(&ws, &existing)
        );
        let plan = template_plan_inputs(&ws, "template", &job).unwrap();
        let advice = template_suggestion_inputs(&ws, "template", &job, "Original passage").unwrap();
        assert_eq!(plan.instructions, instructions);
        assert_eq!(advice.instructions.chars().count(), 2000);
        assert_eq!(advice.plan_digest, plan.digest);
        assert_eq!(advice.listing, plan.listing);
        ws.replace_reviewed_description(&job, None, "", "2026-12-05T00:00:00Z")
            .unwrap();
        assert_eq!(ws.job_description(&job).unwrap(), Some(String::new()));
        let empty = job_context_digest(&ws, job.as_str()).unwrap();
        assert_eq!(empty, legacy_job_digest(&ws, &job));
        assert_ne!(empty, absent);
        assert_eq!(
            template_plan_inputs(&ws, "template", &job).unwrap().listing,
            plan.listing
        );
    }

    #[test]
    fn shared_job_context_keeps_plan_and_advice_error_precedence() {
        let (ws, job) = template_context_fixture();
        let missing = JobIdentityId::new("missing").unwrap();
        ws.save_candidate_profile("invalid fictional JSON").unwrap();
        assert_eq!(
            template_plan_inputs(&ws, "template", &missing)
                .err()
                .unwrap(),
            "Job not found"
        );
        assert_eq!(
            template_plan_inputs(&ws, "template", &job).err().unwrap(),
            "Stored profile is invalid"
        );
        assert_eq!(
            template_suggestion_inputs(&ws, "template", &missing, "Original")
                .err()
                .unwrap(),
            "stored profile is invalid"
        );
        assert_eq!(
            template_suggestion_inputs(&ws, "missing", &job, "Original")
                .err()
                .unwrap(),
            "Document not found"
        );
        assert_eq!(
            template_suggestion_inputs(&ws, "missing", &job, "")
                .err()
                .unwrap(),
            "Choose a single-line passage up to 1000 bytes"
        );
    }

    #[test]
    fn ordered_reviewed_queue_reads_suggestion_context_once_and_manual_queue_never() {
        let (ws, job) = template_context_fixture();
        let first = template_suggestion_inputs(&ws, "template", &job, "Built π tools").unwrap();
        let second =
            template_suggestion_inputs(&ws, "template", &job, "Measured outcomes").unwrap();
        let edits = [
            json!({"before":"Manual passage","after":"Manual replacement"}),
            json!({"before":first.before,"after":"First replacement","suggestion_digest":first.digest,"suggestion_job_id":job.as_str()}),
            json!({"before":second.before,"after":"Second replacement","suggestion_digest":second.digest,"suggestion_job_id":job.as_str()}),
        ];
        let mut reads = 0;
        let output = ws
            .read_snapshot(|ws| {
                validate_template_edit_bindings_using(Some(job.as_str()), &edits, |job| {
                    reads += 1;
                    TemplateSuggestionContext::read(ws, "template", job)
                        .map(|context| context.basis)
                })
                .map_err(request_error::RequestError::from)
            })
            .unwrap();
        assert_eq!(reads, 1);
        assert_eq!(
            output
                .edits
                .iter()
                .map(|edit| edit.after.as_str())
                .collect::<Vec<_>>(),
            [
                "Manual replacement",
                "First replacement",
                "Second replacement"
            ]
        );
        assert_eq!(
            output
                .job_binding
                .unwrap()
                .into_digest_for(
                    "template",
                    &waypoint_domain::sha256_hex(b"fictional template source"),
                    Some(job.as_str()),
                )
                .unwrap(),
            job_context_digest(&ws, job.as_str()).unwrap(),
        );
        let manual = validate_template_edit_bindings_using(None, &edits[..1], |_| {
            panic!("Manual-only changes must not load suggestion context")
        })
        .unwrap();
        assert_eq!(manual.edits.len(), 1);
        assert!(manual.job_binding.is_none());
        let mut changed = edits.clone();
        changed[2]["before"] = json!("Changed passage");
        assert!(
            validate_template_edit_bindings(&ws, "template", Some(job.as_str()), &changed).is_err()
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn common_template_projection_keeps_its_read_snapshot_across_a_writer() {
        let folder = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(folder.path()).unwrap();
        let job = seed_template_context(&mut ws);
        let writer = rusqlite::Connection::open(folder.path().join("jobs.sqlite3")).unwrap();
        writer.pragma_update(None, "journal_mode", "WAL").unwrap();
        let (original_digest, original_listing) = ws
            .read_snapshot(|ws| {
                let old = TemplateSuggestionContext::read(ws, "template", &job)?.basis;
                let digest = old.digest_for("Built π tools");
                writer
                    .execute(
                        "UPDATE jobs SET title=?1 WHERE id=?2",
                        ["Changed fictional title", job.as_str()],
                    )
                    .unwrap();
                let same = TemplateSuggestionContext::read(ws, "template", &job)?.basis;
                assert_eq!(same.digest_for("Built π tools"), digest);
                assert_eq!(same.listing, old.listing);
                Ok::<_, request_error::RequestError>((digest, old.listing))
            })
            .unwrap();
        let current = template_suggestion_inputs(&ws, "template", &job, "Built π tools").unwrap();
        assert_ne!(current.digest, original_digest);
        assert_ne!(current.listing, original_listing);
        assert!(current.listing.contains("Changed fictional title"));
    }
}

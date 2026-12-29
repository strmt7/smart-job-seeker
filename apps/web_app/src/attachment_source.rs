//! A job-specific PDF stays with its job, even when it came from the document
//! library or its export has fallen outside the bounded history list.
use crate::{
    attempt_record::{self, GeneratedEvidenceIndex, GeneratedEvidenceLookup},
    document_context, docx_edit_task, draft_review, preparation,
    request_error::RequestError,
};
use serde_json::json;
use std::cell::OnceCell;
use waypoint_domain::JobIdentityId;
use waypoint_store::preparation::PdfOrigin;
use waypoint_workspace::Workspace;

const WRONG_JOB: &str = "This PDF belongs to another job. Choose the PDF for this application.";
const STALE: &str = "This PDF is out of date. Review the current draft and save a new PDF.";

/// Validate the ownership and freshness of a library choice in a single snapshot.
/// Call again when consuming the selection. No browser or email operation is authorized here.
pub(crate) fn check(
    ws: &Workspace,
    job: &JobIdentityId,
    document: &str,
) -> Result<Option<PdfOrigin>, RequestError> {
    ws.read_snapshot(|ws| {
        let origin = ws.pdf_origin(document)?;
        match &origin {
            Some(
                PdfOrigin::Reviewed { job: owner, .. } | PdfOrigin::LegacyExport { job: owner },
            ) if owner != job.as_str() => return Err(WRONG_JOB.into()),
            Some(PdfOrigin::Reviewed {
                kind,
                context,
                draft,
                template_task,
                ..
            }) => {
                if let Some(task) = draft {
                    let batch = ws.preparation_for_draft(task)?.ok_or(STALE)?;
                    if !ws
                        .prepared_pdf(task)?
                        .is_some_and(|latest| latest.document == document)
                        || !preparation::current_result(ws, &json!(batch), job, task, kind)?
                    {
                        return Err(STALE.into());
                    }
                }
                let current = if kind == "template" {
                    let task = template_task
                        .as_deref()
                        .ok_or("Missing template edit receipt")?;
                    docx_edit_task::check_edit_origin(ws, task, document, Some(job))?;
                    document_context::job_context_digest(ws, job.as_str())?
                } else {
                    let listing = ws.job(job)?.ok_or("Job not found")?;
                    draft_review::context_for_job(ws, &listing, kind)?.0
                };
                if current != *context {
                    return Err(STALE.into());
                }
            }
            Some(PdfOrigin::TemplateReceipt { task }) => {
                docx_edit_task::check_edit_origin(ws, task, document, None)?;
            }
            Some(PdfOrigin::LegacyExport { .. }) | None => {}
        }
        Ok(origin)
    })
}

/// Reuse the bounded history index only for unindexed documents. Indexed
/// exports require their own completed archive and the same reviewed bytes.
#[derive(Default)]
pub(crate) struct Evidence(OnceCell<Result<GeneratedEvidenceIndex, String>>);

impl Evidence {
    /// Use one instance per job and operation. Unknown uploads keep their manual
    /// evidence checks. Known exports never fall back to an untracked upload.
    pub(crate) fn resolve(
        &self,
        ws: &Workspace,
        job: &JobIdentityId,
        document: &str,
        pdf: &[u8],
    ) -> Result<GeneratedEvidenceLookup, RequestError> {
        let origin = check(ws, job, document)?;
        if let Some(PdfOrigin::Reviewed { digest, .. }) = &origin {
            if waypoint_domain::sha256_hex(pdf) != *digest {
                return Err("The selected PDF changed. Choose it again.".into());
            }
        }
        let expected = match origin {
            Some(PdfOrigin::Reviewed { kind, context, .. }) if kind != "template" => {
                Some((kind, context))
            }
            Some(PdfOrigin::LegacyExport { .. }) => None,
            _ => {
                let found = self
                    .0
                    .get_or_init(|| attempt_record::generated_evidence_index(ws, job))
                    .as_ref()
                    .ok()
                    .and_then(|index| {
                        attempt_record::matching_generated_evidence_in_index(
                            ws, job, document, pdf, index,
                        )
                        .ok()
                    });
                return Ok(found.unwrap_or(GeneratedEvidenceLookup {
                    found: None,
                    incomplete: true,
                }));
            }
        };
        let saved = attempt_record::reviewed_export_evidence(ws, job, document, pdf)?;
        let current = match expected {
            Some((kind, context)) => kind == saved.kind && context == saved.context_sha256,
            None => {
                draft_review::draft_context_digest(ws, job, &saved.kind)? == saved.context_sha256
            }
        };
        if !current {
            return Err(STALE.into());
        }
        Ok(GeneratedEvidenceLookup {
            found: Some(saved),
            incomplete: false,
        })
    }
}

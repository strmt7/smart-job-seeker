//! Build and verify local email drafts before exposing the saved packet.
use crate::attempt_record::{self, AttemptRecord, GmailReview, GmailReviewAttachment};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};
use waypoint_store::documents::DocumentInfo;
use waypoint_workspace::Workspace;

pub(crate) mod archive;

const ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
pub(crate) const DRAFT_BYTES: usize = 15 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(crate) struct Preparation {
    request: DraftRequest,
    attempt: String,
    timestamp: i64,
    revision: Sha256Digest,
}

#[derive(Deserialize, Serialize)]
struct DraftRequest {
    job: JobIdentityId,
    recipient: String,
    subject: String,
    message: String,
    gmail: bool,
    selected: Vec<Selection>,
}

#[derive(Deserialize, Serialize)]
struct Selection {
    document: String,
    visual: Option<String>,
}

struct Binding {
    revision: Sha256Digest,
    sender: Option<String>,
    documents: Vec<DocumentInfo>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Receipt {
    attempt: String,
    revision: Sha256Digest,
    pub mime_sha256: String,
    pub mime_bytes: usize,
    needs: ReviewNeeds,
}

pub(crate) struct SavedDraft {
    pub receipt: Receipt,
    pub mime: Vec<u8>,
}

#[derive(Default, Deserialize, Serialize)]
struct ReviewNeeds {
    visual_findings: bool,
    missing_visual: bool,
    evidence_incomplete: bool,
    evidence_historical: bool,
    evidence_linked: bool,
}

impl ReviewNeeds {
    fn reasons(&self) -> impl Iterator<Item = &'static str> {
        let provenance = if self.evidence_incomplete {
            Some("Email attachment draft evidence lookup was incomplete")
        } else if self.evidence_historical {
            Some("Email attachment draft evidence is from an older context")
        } else {
            None
        };
        [
            self.visual_findings
                .then_some("Email attachment visual review has findings or incomplete checks"),
            self.missing_visual
                .then_some("Email attachment needs visual review"),
            provenance,
        ]
        .into_iter()
        .flatten()
    }
}

impl Receipt {
    /// Returns the combined incomplete, historical and linked evidence status for this draft
    /// review.
    pub(crate) fn evidence_status(&self) -> &'static str {
        match (
            self.needs.evidence_incomplete,
            self.needs.evidence_historical,
            self.needs.evidence_linked,
        ) {
            (true, true, _) => "incomplete-historical",
            (true, false, _) => "incomplete",
            (false, true, _) => "historical",
            (false, false, true) => "linked",
            (false, false, false) => "none",
        }
    }
}

impl DraftRequest {
    fn read(body: &Value, gmail: bool) -> Result<Self, String> {
        let job = JobIdentityId::new(field(body, "id", "missing job id")?)
            .map_err(|error| error.to_string())?;
        let documents = body["documents"].as_array().ok_or("missing documents")?;
        if documents.len() > 5 {
            return Err("Choose at most five PDF files".into());
        }
        let mut selected: Vec<Selection> = Vec::with_capacity(documents.len());
        for value in documents {
            let document = value.as_str().ok_or("invalid document id")?;
            if selected.iter().any(|item| item.document == document) {
                return Err("Duplicate attachment".into());
            }
            selected.push(Selection {
                document: document.to_owned(),
                visual: None,
            });
        }
        let visual_inputs = match body.get("visual_reviews") {
            None | Some(Value::Null) => &[][..],
            Some(Value::Array(items)) if items.len() <= 5 => items.as_slice(),
            _ => return Err("Invalid visual review selections".into()),
        };
        for item in visual_inputs {
            let document = field(item, "document_id", "Missing reviewed document")?;
            let attempt = field(item, "attempt_id", "Missing visual review")?;
            if item["reviewed"].as_bool() != Some(true) {
                return Err("Review visual findings before linking them".into());
            }
            let selection = selected
                .iter_mut()
                .find(|item| item.document == document)
                .ok_or("Visual review refers to an unselected attachment")?;
            if selection.visual.replace(attempt.to_owned()).is_some() {
                return Err("Duplicate visual review selection".into());
            }
        }
        let recipient = field(body, "recipient", "missing recipient")?.trim();
        let subject = field(body, "subject", "missing subject")?;
        let message = field(body, "message", "missing message")?;
        crate::email_draft::validate_message(recipient, subject, message)?;
        Ok(Self {
            job,
            recipient: recipient.to_owned(),
            subject: subject.to_owned(),
            message: message.to_owned(),
            gmail,
            selected,
        })
    }

    fn bind(&self, ws: &Workspace) -> Result<Binding, String> {
        if ws
            .has_duplicate_hold(&self.job)
            .map_err(|error| error.to_string())?
        {
            return Err(
                "Review possible duplicate jobs before preparing an email application".into(),
            );
        }
        let job = ws
            .job(&self.job)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        if !matches!(
            job.state,
            ApplicationState::Shortlisted | ApplicationState::Prepared
        ) {
            return Err("Shortlist the job before creating an email draft".into());
        }
        let context = crate::job_candidate_revision(ws, &job)?;
        let sender = self
            .gmail
            .then(|| crate::application_email::connected_sender(ws))
            .transpose()?;
        let mut documents = Vec::with_capacity(self.selected.len());
        let mut total = 0usize;
        for selection in &self.selected {
            let document = ws
                .document_info(&selection.document)
                .map_err(|error| error.to_string())?
                .ok_or("document not found")?;
            total = total
                .checked_add(document.size)
                .ok_or("Attachments too large")?;
            if total > ATTACHMENT_BYTES {
                return Err("Attachments exceed 10 MiB".into());
            }
            documents.push(document);
        }
        // The selected document IDs refer to immutable workspace rows.
        let documents_in_context: Vec<_> = documents
            .iter()
            .map(|doc| (&doc.id, &doc.name, doc.size, doc.created_at))
            .collect();
        let revision =
            Sha256Digest::of(&json!([context, sender, documents_in_context]).to_string());
        Ok(Binding {
            revision,
            sender,
            documents,
        })
    }
}

impl Preparation {
    /// Parses and binds the requested unsent draft to current workspace evidence, generating a new
    /// attempt identity and timestamp. The Gmail flag chooses the draft format.
    ///
    /// # Errors
    /// Reports invalid inputs, missing or changed source evidence, workspace or ID generation
    /// failure.
    pub(crate) fn admit(ws: &Workspace, body: &Value, gmail: bool) -> Result<Self, String> {
        let request = DraftRequest::read(body, gmail)?;
        let revision = request.bind(ws)?.revision;
        Ok(Self {
            request,
            attempt: crate::random_id()?,
            timestamp: crate::now(),
            revision,
        })
    }

    fn current(&self, ws: &Workspace) -> Result<Binding, String> {
        let binding = self.request.bind(ws)?;
        if binding.revision != self.revision {
            return Err(
                "The job, candidate information or attachments changed. Prepare the draft again."
                    .into(),
            );
        }
        Ok(binding)
    }

    /// Rechecks the admitted draft binding, reads and verifies selected attachments, and preserves
    /// the unsent message and its review evidence. Returns the saved draft receipt.
    ///
    /// # Errors
    /// Reports stale binding, missing or changed documents, review, formatting or archive failure.
    pub(crate) fn save(&self, ws: &Workspace) -> Result<SavedDraft, String> {
        let bound = self.current(ws)?;
        let input = &self.request;
        let mut attachments = Vec::new();
        let mut reviews = Vec::new();
        for (selection, info) in input.selected.iter().zip(&bound.documents) {
            let bytes = ws
                .document_content(&info.id)
                .map_err(|error| error.to_string())?
                .ok_or("document not found")?;
            if bytes.len() != info.size {
                return Err("Attachment contents changed. Choose the attachment again.".into());
            }
            let review = selection
                .visual
                .as_deref()
                .map(|attempt| {
                    crate::document_context::verified_visual_review(ws, &input.job, attempt, &bytes)
                })
                .transpose()?;
            attachments.push((info.name.clone(), bytes));
            reviews.push(review);
        }
        let mime = if let Some(sender) = &bound.sender {
            crate::application_email::PreparedApplicationEmail::prepare(
                sender,
                &input.recipient,
                &input.subject,
                &input.message,
                &attachments,
                &self.attempt,
            )?
            .into_mime()
        } else {
            crate::email_draft::build(
                &input.recipient,
                &input.subject,
                &input.message,
                &attachments,
                &self.attempt,
            )?
        };
        if mime.is_empty() || mime.len() > DRAFT_BYTES {
            return Err("Email draft exceeds the download size limit".into());
        }
        let index = (!attachments.is_empty())
            .then(|| attempt_record::generated_evidence_index(ws, &input.job));
        let mut record =
            AttemptRecord::start_email_draft(ws, &input.job, &self.attempt, self.timestamp)?;
        let mut requirements = ReviewNeeds::default();
        let mut materials = Vec::new();
        for ((selection, (name, bytes)), review) in
            input.selected.iter().zip(&attachments).zip(&reviews)
        {
            let visual = match (selection.visual.as_deref(), review) {
                (Some(attempt), Some(review)) => {
                    let file = record.document_visual_evidence(attempt, review)?;
                    record.event(json!({"type":"document_visual_review_linked","time":self.timestamp,"source_attempt":attempt,"file":file,"document":name,"note":"Advisory review, not proof of correctness."}))?;
                    requirements.visual_findings |= crate::document_visual::needs_followup(review);
                    Some(file)
                }
                _ => {
                    requirements.missing_visual = true;
                    None
                }
            };
            let lookup = index
                .as_ref()
                .and_then(|index| index.as_ref().ok())
                .and_then(|index| {
                    attempt_record::matching_generated_evidence_in_index(
                        ws,
                        &input.job,
                        &selection.document,
                        bytes,
                        index,
                    )
                    .ok()
                })
                .unwrap_or(attempt_record::GeneratedEvidenceLookup {
                    found: None,
                    incomplete: true,
                });
            requirements.evidence_incomplete |= lookup.incomplete;
            if let Some(evidence) = lookup.found {
                let current = crate::draft_context_digest(ws, &input.job, &evidence.kind)
                    .ok()
                    .as_deref()
                    == Some(evidence.context_sha256.as_str());
                requirements.evidence_historical |= !current;
                crate::record_generated_evidence(
                    &mut record,
                    &evidence,
                    crate::GeneratedEvidenceLink {
                        document_id: &selection.document,
                        document_name: name,
                        selector: None,
                        pdf: bytes,
                        context_current: current,
                        lookup_incomplete: lookup.incomplete,
                    },
                )?;
                requirements.evidence_linked = true;
            }
            let stored_name = record.material(name, bytes)?;
            materials.push(archive::Attachment::new(
                GmailReviewAttachment {
                    name: name.clone(),
                    stored_name,
                    visual_review_file: visual,
                },
                bytes,
            ));
        }
        self.save_packet(ws, record, &mime, bound, materials, requirements)
            .map(|receipt| SavedDraft { receipt, mime })
    }

    fn save_packet(
        &self,
        ws: &Workspace,
        mut record: AttemptRecord,
        mime: &[u8],
        bound: Binding,
        materials: Vec<archive::Attachment>,
        needs: ReviewNeeds,
    ) -> Result<Receipt, String> {
        let input = &self.request;
        let Binding { sender, .. } = bound;
        let mime_sha256 = waypoint_domain::sha256_hex(mime);
        if needs.visual_findings {
            record.event(json!({"type":"document_visual_followup_needed","time":self.timestamp,"note":"A linked review contains findings or unavailable checks; inspect the PDF."}))?;
        }
        if needs.missing_visual {
            record.event(json!({"type":"document_visual_review_missing","time":self.timestamp,"note":"At least one email attachment has no linked visual review."}))?;
        }
        if needs.evidence_incomplete || needs.evidence_historical {
            record.event(json!({"type":"document_draft_evidence_review_needed","time":self.timestamp,"lookup_incomplete":needs.evidence_incomplete,"historical":needs.evidence_historical,"note":"Review document provenance and current qualifications manually."}))?;
        }
        record.email_draft(mime)?;
        if let Some(sender) = sender.as_ref() {
            record.gmail_review(&GmailReview {
                job_id: input.job.as_str().to_owned(),
                attempt_id: self.attempt.clone(),
                sender: sender.clone(),
                recipient: input.recipient.clone(),
                subject: input.subject.clone(),
                message: input.message.clone(),
                attachments: materials
                    .iter()
                    .map(|attachment| attachment.review.clone())
                    .collect(),
                mime_sha256: mime_sha256.clone(),
            })?;
        }
        let directory = attempt_record::attempt_directory(ws, &input.job, &self.attempt)?;
        let reference = archive::publish(
            &directory,
            &input.job,
            &self.attempt,
            &self.revision,
            mime,
            &materials,
            sender.is_some(),
        )?;
        self.current(ws)?;
        record.event(json!({"type":"email_draft_created","time":self.timestamp,"sender":sender,"recipient":input.recipient,"subject":input.subject,"attachments":input.selected.len(),"mime_sha256":mime_sha256,"preparation_revision":self.revision,"sent":false}))?;
        let status = if needs.reasons().next().is_some() {
            "manual_review"
        } else {
            "email_draft_saved"
        };
        record.complete_email_draft(status, self.timestamp, &reference)?;
        Ok(Receipt {
            attempt: self.attempt.clone(),
            revision: self.revision.clone(),
            mime_sha256,
            mime_bytes: mime.len(),
            needs,
        })
    }

    /// Checks the saved receipt against the admitted attempt and revision, rechecks current inputs
    /// and persists the receipt's manual-review reasons. Does not send mail.
    ///
    /// # Errors
    /// Reports mismatched or stale evidence or workspace write failure.
    pub(crate) fn acknowledge(&self, ws: &Workspace, receipt: &Receipt) -> Result<(), String> {
        if receipt.attempt != self.attempt || receipt.revision != self.revision {
            return Err("The saved draft receipt does not match the request".into());
        }
        self.current(ws)?;
        for reason in receipt.needs.reasons() {
            ws.mark_manual_review(&self.request.job, reason, crate::now())
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

fn field<'a>(body: &'a Value, key: &str, missing: &'static str) -> Result<&'a str, String> {
    body[key].as_str().ok_or_else(|| missing.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download(ws: &Workspace, job: &JobIdentityId, attempt: &str) -> Result<Vec<u8>, String> {
        let request = crate::http_server::Request {
            method: "POST".into(),
            path: "/api/attempts/email-draft".into(),
            filename: String::new(),
            body: serde_json::to_vec(&json!({"id":job, "attempt_id":attempt})).unwrap(),
        };
        let route = crate::workspace_read::Route::select(&request).unwrap();
        let read = route
            .bind(ws, &request)
            .map_err(|error| error.to_string())?;
        let mut reply = Vec::new();
        read.reply(ws, &mut reply)
            .map_err(|error| error.to_string())?;
        let split = reply
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap();
        assert!(reply[..split].starts_with(b"HTTP/1.1 200 OK"));
        assert!(String::from_utf8_lossy(&reply[..split]).contains("Cache-Control: no-store"));
        Ok(reply.split_off(split + 4))
    }

    #[test]
    fn complete_local_packet_survives_refusal_of_a_stale_download() {
        let (_directory, ws, job, _) = crate::source_answer::tests::fixture();
        let request = json!({"id":job.as_str(),"recipient":"hiring@example.invalid","subject":"Test role","message":"Fictional local draft","documents":[]});
        let preparation = Preparation::admit(&ws, &request, false).unwrap();
        let draft = preparation.save(&ws).unwrap();
        let attempt = attempt_record::attempt_directory(&ws, &job, &preparation.attempt).unwrap();
        let stored = std::fs::read(attempt.join("email-draft.eml")).unwrap();
        assert_eq!(stored, draft.mime);
        preparation.acknowledge(&ws, &draft.receipt).unwrap();

        ws.save_candidate_profile(
            &json!({"instructions":"Corrected fictional profile"}).to_string(),
        )
        .unwrap();
        assert!(preparation
            .acknowledge(&ws, &draft.receipt)
            .unwrap_err()
            .contains("changed"));
        assert_eq!(
            std::fs::read(attempt.join("email-draft.eml")).unwrap(),
            stored
        );
        assert_eq!(download(&ws, &job, &preparation.attempt).unwrap(), stored);
    }

    #[test]
    fn archived_draft_rechecks_mime_material_and_inventory_before_download() {
        let (_directory, ws, job, _) = crate::source_answer::tests::fixture();
        let pdf = include_bytes!("rehearsal-sample.pdf");
        ws.add_document("fixture-email-pdf", "CV vérifié.pdf", pdf, 1)
            .unwrap();
        let request = json!({"id":job,"recipient":"hiring@example.invalid","subject":"Fictional role","message":"Fictional local draft","documents":["fixture-email-pdf"]});
        let preparation = Preparation::admit(&ws, &request, false).unwrap();
        let saved = preparation.save(&ws).unwrap();
        let root = attempt_record::archive_root(&ws).unwrap();
        let id = &preparation.attempt;
        let directory = attempt_record::attempt_directory(&ws, &job, id).unwrap();
        let summary = || attempt_record::review_summary(root, &job, id).unwrap();
        assert_eq!(
            summary()["email_packet"],
            json!({"status":"verified","files":5})
        );
        assert_eq!(download(&ws, &job, id).unwrap(), saved.mime);
        assert!(download(&ws, &JobIdentityId::new("other-job").unwrap(), id).is_err());
        let material = std::fs::read_dir(directory.join("materials"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "pdf"))
            .unwrap();
        for path in [
            directory.join("email-draft.eml"),
            material,
            directory.join("email-packet-manifest.json"),
        ] {
            let original = std::fs::read(&path).unwrap();
            let mut changed = original.clone();
            *changed.last_mut().unwrap() ^= 1;
            std::fs::write(&path, changed).unwrap();
            assert_eq!(summary()["email_packet"]["status"], "unavailable");
            assert!(download(&ws, &job, id).is_err());
            std::fs::write(path, original).unwrap();
        }
        assert_eq!(download(&ws, &job, id).unwrap(), saved.mime);

        let path = directory.join("attempt.json");
        let mut old: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        old.as_object_mut().unwrap().remove("email_packet_manifest");
        std::fs::write(path, serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(summary()["email_packet"]["status"], "legacy");
        assert!(download(&ws, &job, id).is_err());
    }

    #[test]
    fn failed_inventory_publication_leaves_email_draft_incomplete() {
        let (_directory, ws, job, _) = crate::source_answer::tests::fixture();
        let request = json!({"id":job,"recipient":"hiring@example.invalid","subject":"Fictional role","message":"Fictional local draft","documents":[]});
        let preparation = Preparation::admit(&ws, &request, false).unwrap();
        let attempt = &preparation.attempt;
        let root = attempt_record::archive_root(&ws).unwrap();
        let record =
            AttemptRecord::start_email_draft(&ws, &job, attempt, preparation.timestamp).unwrap();
        let directory = attempt_record::attempt_directory(&ws, &job, attempt).unwrap();
        std::fs::create_dir(directory.join("email-packet-manifest.json")).unwrap();
        let mime = b"To: hiring@example.invalid\r\n\r\nFictional packet";
        assert!(preparation
            .save_packet(
                &ws,
                record,
                mime,
                preparation.current(&ws).unwrap(),
                Vec::new(),
                ReviewNeeds::default(),
            )
            .is_err());
        assert_eq!(
            std::fs::read(directory.join("email-draft.eml")).unwrap(),
            mime
        );
        let summary = attempt_record::review_summary(root, &job, attempt).unwrap();
        assert_eq!(summary["email_packet"]["status"], "incomplete");
        assert!(download(&ws, &job, attempt).is_err());
    }

    #[test]
    fn published_inventory_alone_does_not_complete_an_interrupted_draft() {
        let (directory, ws, job, _) = crate::source_answer::tests::fixture();
        let request = json!({"id":job,"recipient":"hiring@example.invalid","subject":"Fictional role","message":"Fictional local draft","documents":[]});
        let preparation = Preparation::admit(&ws, &request, false).unwrap();
        let attempt = &preparation.attempt;
        let mut record =
            AttemptRecord::start_email_draft(&ws, &job, attempt, preparation.timestamp).unwrap();
        let folder = attempt_record::attempt_directory(&ws, &job, attempt).unwrap();
        let mime = b"To: hiring@example.invalid\r\n\r\nFictional interrupted draft";
        record.email_draft(mime).unwrap();
        archive::publish(
            &folder,
            &job,
            attempt,
            &preparation.revision,
            mime,
            &[],
            false,
        )
        .unwrap();
        drop(record);
        drop(ws);

        let reopened = Workspace::open(directory.path()).unwrap();
        let root = attempt_record::archive_root(&reopened).unwrap();
        let summary = attempt_record::review_summary(root, &job, attempt).unwrap();
        assert_eq!(summary["email_packet"]["status"], "incomplete");
        assert!(download(&reopened, &job, attempt).is_err());
        assert_eq!(std::fs::read(folder.join("email-draft.eml")).unwrap(), mime);

        let retry = Preparation::admit(&reopened, &request, false).unwrap();
        let saved = retry.save(&reopened).unwrap();
        assert_ne!(retry.attempt, *attempt);
        assert_eq!(
            download(&reopened, &job, &retry.attempt).unwrap(),
            saved.mime
        );
    }

    #[test]
    fn archived_pdf_must_match_the_attachment_used_to_build_mime() {
        let (_directory, ws, job, _) = crate::source_answer::tests::fixture();
        let request = json!({"id":job,"recipient":"hiring@example.invalid","subject":"Fictional role","message":"Fictional local draft","documents":[]});
        let preparation = Preparation::admit(&ws, &request, false).unwrap();
        let attempt = &preparation.attempt;
        let mut record =
            AttemptRecord::start_email_draft(&ws, &job, attempt, preparation.timestamp).unwrap();
        let expected = b"%PDF-checked bytes";
        let changed = b"%PDF-altered bytes";
        let name = "fictional.pdf";
        let stored_name = record.material(name, changed).unwrap();
        let archive = archive::Attachment::new(
            GmailReviewAttachment {
                name: name.into(),
                stored_name,
                visual_review_file: None,
            },
            expected,
        );
        let mime = crate::email_draft::build(
            "hiring@example.invalid",
            "Fictional role",
            "Fictional local draft",
            &[(name.into(), expected.to_vec())],
            attempt,
        )
        .unwrap();
        let failure = preparation
            .save_packet(
                &ws,
                record,
                &mime,
                preparation.current(&ws).unwrap(),
                vec![archive],
                ReviewNeeds::default(),
            )
            .err()
            .unwrap();
        assert!(failure.contains("differs from the prepared message"));
        let root = attempt_record::archive_root(&ws).unwrap();
        let summary = attempt_record::review_summary(root, &job, attempt).unwrap();
        assert_eq!(summary["email_packet"]["status"], "incomplete");
    }

    #[cfg(unix)]
    #[test]
    fn email_preparation_and_reopen_reject_a_linked_archive_folder() {
        let (_directory, ws, job, _) = crate::source_answer::tests::fixture();
        let external = tempfile::tempdir().unwrap();
        let root = attempt_record::archive_root(&ws).unwrap();
        let archives = root.join("application-records");
        let moved = external.path().join("moved-records");
        std::fs::rename(&archives, &moved).unwrap();
        let before = std::fs::read_dir(&moved).unwrap().count();
        std::os::unix::fs::symlink(&moved, &archives).unwrap();
        let request = json!({"id":job,"recipient":"hiring@example.invalid","subject":"Fictional role","message":"Fictional local draft","documents":[]});
        let preparation = Preparation::admit(&ws, &request, false).unwrap();
        assert!(preparation.save(&ws).is_err());
        assert_eq!(std::fs::read_dir(&moved).unwrap().count(), before);

        std::fs::remove_file(&archives).unwrap();
        std::fs::rename(&moved, &archives).unwrap();
        preparation.save(&ws).unwrap();
        std::fs::rename(&archives, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &archives).unwrap();
        let summary = attempt_record::review_summary(root, &job, &preparation.attempt).unwrap();
        assert_eq!(summary["email_packet"]["status"], "unavailable");
        assert!(download(&ws, &job, &preparation.attempt).is_err());
    }
}

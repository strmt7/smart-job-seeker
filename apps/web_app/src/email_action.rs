//! Verify saved packets and hand their evidence to the workspace's approval gates.
use crate::attempt_record;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::{
    email_handoff::{EmailReviewConsent, ReviewedEmailDigest},
    Workspace,
};

pub(crate) enum Route {
    Approve,
    Rehearse,
}

impl Route {
    /// Returns the existing reviewed approval or offline rehearsal route for the exact path, or
    /// None for unrelated paths.
    pub(crate) fn select(path: &str) -> Option<Self> {
        match path {
            "/api/gmail/approve-application" => Some(Self::Approve),
            "/api/gmail/rehearse-application" => Some(Self::Rehearse),
            _ => None,
        }
    }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct EmailAction {
    job: JobIdentityId,
    attempt: String,
    action: Action,
}

#[derive(Deserialize, Serialize)]
enum Action {
    Approve {
        message: Sha256Digest,
        context: Sha256Digest,
        acknowledge_incomplete_coverage: bool,
    },
    Rehearse {
        approval: String,
    },
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PacketProof {
    job: JobIdentityId,
    attempt: String,
    digest: ReviewedEmailDigest,
    smtp_bytes: Option<usize>,
}

pub(crate) enum Completion {
    Approved(Value),
    Rehearsed(RehearsalRecord),
}

#[derive(Deserialize, Serialize)]
pub(crate) struct RehearsalRecord {
    job: JobIdentityId,
    attempt: String,
    pub id: String,
    timestamp: i64,
    message: Sha256Digest,
    context: Sha256Digest,
    smtp_bytes: usize,
}

pub(crate) enum RecordStatus {
    Saved,
    Failed,
    #[cfg(windows)]
    Unconfirmed,
}

impl EmailAction {
    /// Validates the decoded reviewed email approval or offline rehearsal request against the
    /// saved job/attempt and required consent binding. Does not send.
    ///
    /// # Errors
    /// Rejects missing consent, invalid identity/digest or unavailable saved state.
    pub(crate) fn admit(ws: &Workspace, route: Route, body: &Value) -> Result<Self, String> {
        let action = match route {
            Route::Approve => {
                if body["reviewed"].as_bool() != Some(true) {
                    return Err("Explicit review is required".into());
                }
                Action::Approve {
                    message: read_digest(
                        body,
                        "mime_sha256",
                        "Missing or invalid reviewed message hash",
                    )?,
                    context: read_digest(
                        body,
                        "context_sha256",
                        "Missing or invalid reviewed context hash",
                    )?,
                    acknowledge_incomplete_coverage: body["acknowledge_incomplete_duplicates"]
                        .as_bool()
                        == Some(true),
                }
            }
            Route::Rehearse => {
                let approval = body["approval_id"].as_str().ok_or("missing approval")?;
                if approval.is_empty()
                    || approval.len() > 128
                    || approval.chars().any(char::is_control)
                {
                    return Err("Invalid email approval identity".into());
                }
                Action::Rehearse {
                    approval: approval.to_owned(),
                }
            }
        };
        let job = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
            .map_err(|error| error.to_string())?;
        ws.job(&job)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        let attempt = body["attempt_id"].as_str().ok_or("missing attempt id")?;
        if !valid_hex_id(attempt) {
            return Err("Invalid application record".into());
        }
        Ok(Self {
            job,
            attempt: attempt.to_owned(),
            action,
        })
    }

    /// Verifies the exact retained email review and packet evidence under the supplied archive
    /// root, returning its proof and optional simulated byte count. Does not deliver email.
    ///
    /// # Errors
    /// Rejects unavailable or changed packet evidence.
    pub(crate) fn verify(&self, root: &Path) -> Result<PacketProof, String> {
        let (_, packet) = attempt_record::load_gmail_review_at(root, &self.job, &self.attempt)?;
        let digest = packet.reviewed().digest()?;
        let smtp_bytes = if matches!(self.action, Action::Rehearse { .. }) {
            Some(crate::application_email::rehearse_smtp(&packet)?)
        } else {
            None
        };
        Ok(PacketProof {
            job: self.job.clone(),
            attempt: self.attempt.clone(),
            digest,
            smtp_bytes,
        })
    }

    /// Publishes the reviewed approval or offline rehearsal result after the retained proof and
    /// current workspace checks. Does not send or consume delivery authority in rehearsal.
    ///
    /// # Errors
    /// Rejects changed packet/context, invalid consent or failed workspace admission.
    pub(crate) fn finish(
        &self,
        ws: &mut Workspace,
        proof: PacketProof,
    ) -> Result<Completion, String> {
        if proof.job != self.job || proof.attempt != self.attempt {
            return Err("The saved packet receipt does not match this request".into());
        }
        if !proof
            .digest
            .matches_sender(&crate::application_email::connected_sender(ws)?)
        {
            return Err("The connected Gmail account changed; prepare a new packet".into());
        }
        let id = crate::random_id()?;
        let now = crate::now();
        match &self.action {
            Action::Approve {
                message,
                context,
                acknowledge_incomplete_coverage,
            } => {
                if proof.digest.message_hash() != message || proof.smtp_bytes.is_some() {
                    return Err("The packet or supporting information changed; review again".into());
                }
                if ws
                    .has_duplicate_hold(&self.job)
                    .map_err(|error| error.to_string())?
                {
                    return Err("Review possible duplicate jobs before approving".into());
                }
                ws.approve_verified_email(
                    &self.job,
                    &proof.digest,
                    EmailReviewConsent {
                        approval_id: &id,
                        expected_context: context,
                        now,
                        explicit_user_gesture: true,
                        acknowledge_incomplete_coverage: *acknowledge_incomplete_coverage,
                    },
                )?;
                Ok(Completion::Approved(
                    json!({"approval_id":id,"expires_in_seconds":600,"sent":false}),
                ))
            }
            Action::Rehearse { approval } => {
                let smtp_bytes = proof
                    .smtp_bytes
                    .filter(|bytes| *bytes > 0)
                    .ok_or("The saved rehearsal result is invalid")?;
                let context =
                    ws.rehearse_verified_email(&self.job, approval, &id, &proof.digest, now)?;
                Ok(Completion::Rehearsed(RehearsalRecord {
                    job: self.job.clone(),
                    attempt: self.attempt.clone(),
                    id,
                    timestamp: now,
                    message: proof.digest.message_hash().clone(),
                    context,
                    smtp_bytes,
                }))
            }
        }
    }
}

impl RehearsalRecord {
    /// Preserves the bounded offline rehearsal receipt for this exact job and attempt. The receipt
    /// reports simulated bytes and no send.
    ///
    /// # Errors
    /// Rejects invalid rehearsal identity or failed archive write.
    pub(crate) fn save(&self, root: &Path) -> Result<(), String> {
        if !valid_hex_id(&self.id) {
            return Err("Invalid rehearsal identity".into());
        }
        attempt_record::record_email_file_at(
            root,
            &self.job,
            &self.attempt,
            &format!("email-rehearsal-{}.json", self.id),
            &json!({
                "rehearsal_id":self.id,"recorded_at":self.timestamp,"simulated":true,
                "email_sent":false,"smtp_bytes_simulated":self.smtp_bytes,
                "mime_sha256":self.message,"context_sha256":self.context,
                "note":"Offline SMTP rehearsal using the verified packet and approval context."
            }),
        )
    }

    /// Returns the offline rehearsal result projection with its supplied record status. No email
    /// send or approval consumption is claimed.
    pub(crate) fn reply(&self, status: RecordStatus) -> Value {
        json!({
            "simulated":true,"sent":false,"approval_consumed":false,
            "smtp_bytes_simulated":self.smtp_bytes,"rehearsal_id":self.id,
            "record_saved":matches!(status, RecordStatus::Saved),
            "record_status":match status {
                RecordStatus::Saved => "saved",
                RecordStatus::Failed => "failed",
                #[cfg(windows)]
                RecordStatus::Unconfirmed => "unconfirmed",
            },
        })
    }
}

#[cfg(any(test, not(windows)))]
/// Executes the existing local reviewed approval or offline rehearsal path and reports retained
/// record status. Does not deliver a message.
///
/// # Errors
/// Reports failed admission, saved proof or workspace completion.
pub(crate) fn execute_local(
    ws: &mut Workspace,
    route: Route,
    body: &Value,
) -> Result<Value, String> {
    let action = EmailAction::admit(ws, route, body)?;
    let proof = action.verify(attempt_record::archive_root(ws)?)?;
    match action.finish(ws, proof)? {
        Completion::Approved(value) => Ok(value),
        Completion::Rehearsed(record) => {
            let status = if record.save(attempt_record::archive_root(ws)?).is_ok() {
                RecordStatus::Saved
            } else {
                RecordStatus::Failed
            };
            Ok(record.reply(status))
        }
    }
}

fn read_digest(body: &Value, field: &str, message: &'static str) -> Result<Sha256Digest, String> {
    Sha256Digest::new(body[field].as_str().ok_or(message)?.to_owned())
        .map_err(|_| message.to_owned())
}

fn valid_hex_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

//! Approval-bound orchestration for future application email delivery.
//! There is no network client here and no automatic retry.
use crate::Workspace;
use serde::{Deserialize, Serialize};
use waypoint_domain::{sha256_hex, JobIdentityId, Sha256Digest};
use waypoint_store::email_handoff::{
    EmailHandoffApproval, EmailHandoffOutcome, EmailHandoffReservation,
};

pub struct ReviewedEmail<'a> {
    pub sender: &'a str,
    pub recipient: &'a str,
    pub mime: &'a [u8],
}

pub struct EmailReviewSnapshot {
    pub digest: Sha256Digest,
    pub duplicate_coverage: (u64, u64, u64, u64),
    coverage_revision: i64,
}

/// Digests calculated from the exact verified packet. Serialized values are
/// for the owned archive worker's private response, not for HTTP requests.
#[derive(Deserialize, Serialize)]
pub struct ReviewedEmailDigest {
    message: Sha256Digest,
    sender: Sha256Digest,
    recipient: Sha256Digest,
}

impl ReviewedEmailDigest {
    /// Returns the digest of the exact MIME message bytes.
    pub fn message_hash(&self) -> &Sha256Digest {
        &self.message
    }

    /// Compares the exact supplied sender string with the retained sender digest; no normalization
    /// or mailbox check.
    pub fn matches_sender(&self, sender: &str) -> bool {
        self.sender == Sha256Digest::of(sender)
    }
}

impl ReviewedEmail<'_> {
    /// Returns digests of the exact sender, recipient and MIME bytes. Performs size checks, not
    /// mailbox or message delivery verification.
    /// # Errors
    /// Rejects empty or oversized addresses or MIME, or failed digest construction.
    pub fn digest(&self) -> Result<ReviewedEmailDigest, String> {
        if self.sender.is_empty()
            || self.sender.len() > 254
            || self.recipient.is_empty()
            || self.recipient.len() > 254
            || self.mime.is_empty()
            || self.mime.len() > 15 * 1024 * 1024
        {
            return Err("Email packet is outside permitted limits".into());
        }
        Ok(ReviewedEmailDigest {
            message: Sha256Digest::new(sha256_hex(self.mime)).map_err(|e| e.to_string())?,
            sender: Sha256Digest::of(self.sender),
            recipient: Sha256Digest::of(self.recipient),
        })
    }
}

pub struct EmailReviewConsent<'a> {
    pub approval_id: &'a str,
    pub expected_context: &'a Sha256Digest,
    pub now: i64,
    pub explicit_user_gesture: bool,
    pub acknowledge_incomplete_coverage: bool,
}

impl Workspace {
    /// A conservative snapshot of the job and candidate data used for review.
    /// Any change requires the email to be reviewed and approved again.
    pub fn email_review_context(&self, job: &JobIdentityId) -> Result<Sha256Digest, String> {
        self.email_review_snapshot(job)
            .map(|snapshot| snapshot.digest)
    }

    /// Returns the review digest and duplicate coverage for the saved job, description, candidate
    /// profile and facts. Does not grant approval.
    /// # Errors
    /// Reports missing job or unreadable candidate/job/coverage state.
    pub fn email_review_snapshot(
        &self,
        job: &JobIdentityId,
    ) -> Result<EmailReviewSnapshot, String> {
        let job_data = self
            .job(job)
            .map_err(|e| e.to_string())?
            .ok_or("Job not found")?;
        let description = self.job_description(job).map_err(|e| e.to_string())?;
        let profile = self.candidate_profile().map_err(|e| e.to_string())?;
        let mut facts = self.facts().map_err(|e| e.to_string())?;
        facts.sort_by(|a, b| a.id.cmp(&b.id));
        let facts: Vec<_> = facts.into_iter().map(|fact| serde_json::json!({"id":fact.id,"revision":fact.profile_revision,"text":fact.text,"status":format!("{:?}",fact.status),"source":format!("{:?}",fact.source_kind),"requires_review":fact.requires_review})).collect();
        let coverage = self
            .store
            .duplicate_coverage_snapshot()
            .map_err(|e| e.to_string())?;
        let digest = Sha256Digest::of(&serde_json::json!({"job":job_data,"description":description,"profile":profile,"facts":facts,"duplicate_coverage":coverage.counts,"duplicate_coverage_revision":coverage.revision}).to_string());
        Ok(EmailReviewSnapshot {
            digest,
            duplicate_coverage: coverage.counts,
            coverage_revision: coverage.revision,
        })
    }
    /// The caller must present the exact email and receive a user gesture.
    pub fn approve_reviewed_email(
        &mut self,
        job: &JobIdentityId,
        approval_id: &str,
        email: &ReviewedEmail<'_>,
        now: i64,
        explicit_user_gesture: bool,
        acknowledge_incomplete_coverage: bool,
    ) -> Result<(), String> {
        let digest = email.digest()?;
        let context = self.email_review_snapshot(job)?;
        self.save_email_consent(
            job,
            &digest,
            EmailReviewConsent {
                approval_id,
                expected_context: &context.digest,
                now,
                explicit_user_gesture,
                acknowledge_incomplete_coverage,
            },
            context.coverage_revision,
        )
    }

    /// Accept only a packet digest from the app's owned verifier and a gesture
    /// bound to the context the user reviewed.
    pub fn approve_verified_email(
        &mut self,
        job: &JobIdentityId,
        digest: &ReviewedEmailDigest,
        consent: EmailReviewConsent<'_>,
    ) -> Result<(), String> {
        let context = self.email_review_snapshot(job)?;
        if &context.digest != consent.expected_context {
            return Err("The packet or supporting information changed; review again".into());
        }
        self.save_email_consent(job, digest, consent, context.coverage_revision)
    }

    fn save_email_consent(
        &mut self,
        job: &JobIdentityId,
        digest: &ReviewedEmailDigest,
        consent: EmailReviewConsent<'_>,
        coverage_revision: i64,
    ) -> Result<(), String> {
        self.store.approve_email_handoff_at_revision(
            &EmailHandoffApproval {
                id: consent.approval_id,
                job_id: job,
                message_hash: &digest.message,
                sender_hash: &digest.sender,
                recipient_hash: &digest.recipient,
                context_hash: consent.expected_context,
                created_at: consent.now,
                explicit_user_gesture: consent.explicit_user_gesture,
                acknowledge_incomplete_coverage: consent.acknowledge_incomplete_coverage,
            },
            Some(coverage_revision),
        )
    }

    /// Persist and spend approval before starting a transport worker.
    pub fn reserve_reviewed_email(
        &mut self,
        job: &JobIdentityId,
        approval_id: &str,
        handoff_id: &str,
        email: &ReviewedEmail<'_>,
        now: i64,
    ) -> Result<(), String> {
        let digest = email.digest()?;
        let context = self.email_review_context(job)?;
        self.store.reserve_email_handoff(&EmailHandoffReservation {
            id: handoff_id,
            job_id: job,
            approval_id,
            message_hash: &digest.message,
            sender_hash: &digest.sender,
            recipient_hash: &digest.recipient,
            context_hash: &context,
            created_at: now,
        })
    }

    /// Check the same reservation gates without spending approval or sending.
    pub fn rehearse_reviewed_email(
        &mut self,
        job: &JobIdentityId,
        approval_id: &str,
        rehearsal_id: &str,
        email: &ReviewedEmail<'_>,
        now: i64,
    ) -> Result<(), String> {
        self.rehearse_verified_email(job, approval_id, rehearsal_id, &email.digest()?, now)
            .map(|_| ())
    }

    /// Check a verified packet with the same rolled-back reservation used for rehearsal.
    pub fn rehearse_verified_email(
        &mut self,
        job: &JobIdentityId,
        approval_id: &str,
        rehearsal_id: &str,
        digest: &ReviewedEmailDigest,
        now: i64,
    ) -> Result<Sha256Digest, String> {
        let context = self.email_review_context(job)?;
        self.store
            .rehearse_email_handoff(&EmailHandoffReservation {
                id: rehearsal_id,
                job_id: job,
                approval_id,
                message_hash: &digest.message,
                sender_hash: &digest.sender,
                recipient_hash: &digest.recipient,
                context_hash: &context,
                created_at: now,
            })?;
        Ok(context)
    }

    /// Persist the one observed outcome. Failure leaves the durable reservation
    /// unresolved; it must not cause the transport to be invoked again.
    pub fn finish_reviewed_email(
        &mut self,
        handoff_id: &str,
        outcome: EmailHandoffOutcome,
    ) -> Result<(), String> {
        let finished = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .ok().and_then(|duration| i64::try_from(duration.as_secs()).ok())
            .ok_or("Cannot timestamp email handoff; treat delivery as uncertain and do not retry automatically")?;
        self.store.finish_email_handoff(handoff_id, outcome, finished).map_err(|_| "Email handoff outcome could not be recorded; treat delivery as uncertain and do not retry automatically".to_owned())
    }

    /// Synchronous coordinator for local fixtures and bounded worker callers.
    pub fn handoff_reviewed_email<F>(
        &mut self,
        job: &JobIdentityId,
        approval_id: &str,
        handoff_id: &str,
        email: &ReviewedEmail<'_>,
        now: i64,
        transport: F,
    ) -> Result<EmailHandoffOutcome, String>
    where
        F: FnOnce(&ReviewedEmail<'_>) -> EmailHandoffOutcome,
    {
        self.reserve_reviewed_email(job, approval_id, handoff_id, email, now)?;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| transport(email)))
            .unwrap_or(EmailHandoffOutcome::Uncertain);
        self.finish_reviewed_email(handoff_id, outcome)?;
        Ok(outcome)
    }

    /// Returns up to 100 newest retained handoffs for `job`, with the second value indicating
    /// truncation.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn email_handoff_history(
        &self,
        job: &JobIdentityId,
    ) -> Result<(Vec<waypoint_store::email_handoff::EmailHandoffRecord>, bool), String> {
        self.store
            .email_handoffs_for_job(job)
            .map_err(|e| e.to_string())
    }

    /// Records the explicitly reported mailbox decision for a reserved or uncertain handoff at
    /// `now` Unix seconds. Does not send email or independently verify the report.
    /// # Errors
    /// Rejects missing confirmation, nonpositive time, absent/mismatched handoff or transaction
    /// failure.
    pub fn reconcile_email_handoff(
        &mut self,
        job: &JobIdentityId,
        id: &str,
        decision: waypoint_store::email_handoff::EmailReconciliation,
        now: i64,
        explicit_user_gesture: bool,
    ) -> Result<(), String> {
        self.store
            .reconcile_email_handoff(job, id, decision, now, explicit_user_gesture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use waypoint_domain::ApplicationState;
    #[test]
    fn changing_candidate_facts_invalidates_email_approval() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.test_insert_job("fact-fixture", "Role", "Fixture");
        let job = JobIdentityId::new("fact-fixture").unwrap();
        ws.set_state(&job, ApplicationState::Shortlisted).unwrap();
        ws.index_next_duplicate_job("").unwrap();
        let email = ReviewedEmail {
            sender: "sender@example.invalid",
            recipient: "recipient@example.invalid",
            mime: b"Subject: Fixture\r\n\r\nHi\r\n",
        };
        ws.approve_reviewed_email(&job, "fact-approval", &email, 1, true, false)
            .unwrap();
        ws.add_fact("Fictional qualification", crate::FactOrigin::UserAttested)
            .unwrap();
        assert!(ws
            .handoff_reviewed_email(
                &job,
                "fact-approval",
                "fact-attempt",
                &email,
                2,
                |_| panic!("changed facts must invalidate the approval")
            )
            .is_err());
    }
    #[test]
    fn exact_approval_is_spent_before_one_transport_and_panic_is_uncertain() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.test_insert_job("fixture", "Role", "Fixture");
        let job = JobIdentityId::new("fixture").unwrap();
        ws.set_state(&job, ApplicationState::Shortlisted).unwrap();
        ws.index_next_duplicate_job("").unwrap();
        ws.save_candidate_profile("{\"name\":\"Initial\"}").unwrap();
        let email = ReviewedEmail {
            sender: "sender@example.invalid",
            recipient: "recipient@example.invalid",
            mime: b"Subject: Fixture\r\n\r\nHi\r\n",
        };
        assert!(ws
            .approve_reviewed_email(&job, "approval", &email, 1, false, false)
            .is_err());
        ws.approve_reviewed_email(&job, "approval", &email, 1, true, false)
            .unwrap();
        ws.save_candidate_profile("{\"name\":\"Changed\"}").unwrap();
        assert!(ws
            .handoff_reviewed_email(&job, "approval", "stale", &email, 2, |_| panic!(
                "stale context must not call transport"
            ))
            .is_err());
        ws.save_candidate_profile("{\"name\":\"Initial\"}").unwrap();
        assert!(ws
            .handoff_reviewed_email(&job, "approval", "restored", &email, 2, |_| panic!(
                "old approval must remain invalidated"
            ))
            .is_err());
        ws.approve_reviewed_email(&job, "fresh-approval", &email, 1, true, false)
            .unwrap();
        let changed = ReviewedEmail {
            recipient: "other@example.invalid",
            ..email
        };
        let called = Cell::new(false);
        assert!(ws
            .handoff_reviewed_email(&job, "fresh-approval", "attempt", &changed, 2, |_| {
                called.set(true);
                EmailHandoffOutcome::Accepted
            })
            .is_err());
        assert!(!called.get());
        let outcome = ws
            .handoff_reviewed_email(&job, "fresh-approval", "attempt", &email, 2, |_| {
                called.set(true);
                panic!("simulated transport failure")
            })
            .unwrap();
        assert_eq!(outcome, EmailHandoffOutcome::Uncertain);
        assert!(called.get());
        assert_eq!(
            ws.email_handoff_history(&job).unwrap().0[0].state,
            "uncertain"
        );
        assert!(ws
            .handoff_reviewed_email(&job, "approval", "second", &email, 3, |_| {
                EmailHandoffOutcome::Accepted
            })
            .is_err());
    }
}

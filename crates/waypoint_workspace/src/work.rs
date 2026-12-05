//! The "act on a job" workflow: facts → prepared packet → approval → export,
//! with correction propagation (D1) and one-use grants (D2) wired through
//! persistence.
//!
//! The rules this module enforces, rather than merely describing:
//! - A packet may only be prepared for a job the candidate has shortlisted
//!   (the state machine is walked, never jumped).
//! - A packet is a hash of its *content*, so any change produces a new hash.
//! - Approval requires zero unsupported spans and at least one attested fact:
//!   you cannot approve an empty packet, and you cannot approve a claim that
//!   only the model inferred.
//! - A grant is bound to packet + form schema + destination origin, is
//!   explicit-user-gesture only, and is consumed exactly once — across
//!   restarts, because consumption is persisted.
//! - Correcting a fact invalidates exactly the packets that cited it, expires
//!   exactly the grants bound to those packets, reopens those jobs to
//!   `Prepared`, and never touches anything already submitted.

use std::path::Path;

use waypoint_domain::{
    sha256_hex, ApplicationState, Claim, ClaimId, ClaimStatus, GrantId, GrantOperation, IntentId,
    JobIdentityId, Sha256Digest, SourceKind,
};
use waypoint_materials::export::to_docx_bytes;
use waypoint_materials::tree::{DocNode, DocNodeKind, SemanticDocument};
use waypoint_materials::validation::{validate_claim_support, ValidationOutcome};
use waypoint_store::work::{StoredClaim, StoredGrant, StoredPacket};

use crate::{shortlisting::listing_activity, ListingActivity, Workspace, WorkspaceError};

/// Where a fact came from. Only attested facts can support an approvable
/// packet; model-inferred facts must be confirmed by the candidate first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactOrigin {
    UserAttested,
    ModelInferred,
}

/// A packet as prepared, with its evidence report.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedPacket {
    pub job_id: String,
    pub packet_sha256: String,
    pub body: String,
    pub cited_claims: Vec<String>,
    pub supported_spans: usize,
    /// Human-readable reasons a span is not yet supported.
    pub unsupported: Vec<String>,
    pub profile_revision: u64,
    pub created_at: String,
}

impl PreparedPacket {
    /// Reports whether the prepared evidence contains at least one supported
    /// span and no unsupported span. This is not a current readiness check.
    pub fn is_approvable(&self) -> bool {
        self.unsupported.is_empty() && self.supported_spans > 0
    }
}

pub enum FirstPacket {
    Prepared(PreparedPacket),
    Existing,
    Archived,
    Unavailable,
}

/// The evidence state of a stored packet, recomputed against current facts.
#[derive(Debug, Clone, PartialEq)]
pub struct PacketReadiness {
    pub supported_spans: usize,
    pub unsupported: Vec<String>,
    /// Set when a cited fact changed after the packet was prepared.
    pub invalidated_at: Option<String>,
}

impl PacketReadiness {
    /// Reports whether current evidence has a supported span, no unsupported
    /// spans and no recorded invalidation. It does not create an approval.
    pub fn is_approvable(&self) -> bool {
        self.unsupported.is_empty() && self.supported_spans > 0 && self.invalidated_at.is_none()
    }
}

/// What a fact correction did, in full, so the UI can report it honestly.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CorrectionReport {
    pub claim_id: String,
    pub new_claim_id: String,
    pub new_profile_revision: u64,
    /// Packets that cited the corrected fact and were marked stale.
    pub invalidated_packets: Vec<String>,
    /// Approvals that were expired as a result.
    pub expired_grants: Vec<String>,
    /// Jobs reopened from `Approved` back to `Prepared`.
    pub reopened_to_prepared: Vec<String>,
    /// Already-submitted applications that mention the fact. Listed, never
    /// modified — the employer already has them.
    pub submitted_untouched: Vec<String>,
}

impl Workspace {
    /* --------------------------------- facts -------------------------------- */

    /// Returns active facts, including unreviewed facts, newest revision first.
    /// Superseded facts are excluded; no active facts returns an empty vector.
    /// # Errors
    /// Returns workspace or stored-fact read failures.
    pub fn facts(&self) -> Result<Vec<StoredClaim>, WorkspaceError> {
        Ok(self.store.active_claims()?)
    }

    /// Returns up to `limit` active facts that do not require review, skipping
    /// text over `max_text_bytes` UTF-8 bytes. Newer revisions precede older ones.
    /// # Errors
    /// Returns workspace or stored-fact read failures.
    pub fn reviewed_facts_bounded(
        &self,
        limit: usize,
        max_text_bytes: usize,
    ) -> Result<Vec<StoredClaim>, WorkspaceError> {
        Ok(self.store.reviewed_active_claims(limit, max_text_bytes)?)
    }

    /// Counts active reviewed facts as `(total, oversized)` using
    /// `max_text_bytes` UTF-8 bytes per fact. No facts returns `(0, 0)`.
    /// # Errors
    /// Returns workspace or stored-fact read failures.
    pub fn reviewed_fact_coverage(
        &self,
        max_text_bytes: usize,
    ) -> Result<(usize, usize), WorkspaceError> {
        Ok(self.store.reviewed_claim_coverage(max_text_bytes)?)
    }

    /// Returns the versioned digest of active fact identities, text and review
    /// flags in their stored order, including facts awaiting review.
    /// # Errors
    /// Returns workspace or stored-fact read failures.
    pub fn active_facts_digest(&self) -> Result<String, WorkspaceError> {
        Ok(self.store.active_claims_digest()?)
    }

    /// Returns all facts, including superseded claims, newest revision first.
    /// # Errors
    /// Returns workspace or stored-fact read failures.
    pub fn fact_history(&self) -> Result<Vec<StoredClaim>, WorkspaceError> {
        Ok(self.store.all_claims()?)
    }

    /// Returns the current fact/profile revision recorded by the store.
    /// # Errors
    /// Returns a workspace metadata read failure.
    pub fn profile_revision(&self) -> Result<u64, WorkspaceError> {
        Ok(self.store.profile_revision()?)
    }

    /// Records trimmed candidate `text` with its `origin`, returning the fact ID.
    /// Model-inferred facts require review; the current revision is not advanced.
    /// # Errors
    /// Rejects empty text, duplicate stored identity or workspace write failure.
    pub fn add_fact(&mut self, text: &str, origin: FactOrigin) -> Result<String, WorkspaceError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(WorkspaceError::EmptyFact);
        }
        let revision = self.store.profile_revision()?;
        let fingerprint = &sha256_hex(text.as_bytes())[..12];
        let id = format!("c{revision}-{fingerprint}");
        let (status, source_kind, requires_review) = match origin {
            FactOrigin::UserAttested => (
                ClaimStatus::UserAttested,
                SourceKind::CandidateAttestation,
                false,
            ),
            FactOrigin::ModelInferred => (ClaimStatus::Inferred, SourceKind::Inference, true),
        };
        self.store.insert_claim(&StoredClaim {
            id: id.clone(),
            profile_revision: revision,
            text: text.to_string(),
            status,
            source_kind,
            requires_review,
            supersedes: None,
        })?;
        Ok(id)
    }

    /// Supersedes the active `claim_id` with trimmed `new_text`, advances the
    /// profile revision and propagates invalidation at `now_unix` (Unix seconds).
    /// Returns exact affected packet/grant/job IDs; submitted jobs stay untouched.
    /// # Errors
    /// Rejects unknown or superseded fact, empty correction, or workspace failure.
    pub fn correct_fact(
        &mut self,
        claim_id: &str,
        new_text: &str,
        now_unix: i64,
    ) -> Result<CorrectionReport, WorkspaceError> {
        self.store.atomic_write(|store| {
            Self::correct_fact_inner(store, claim_id, new_text, None, now_unix)
        })
    }

    /// Corrects `claim_id` only when its active text equals `expected_text`,
    /// applying `new_text` and invalidation at `now_unix` in one writer transaction.
    /// Returns the affected identities and new revision.
    /// # Errors
    /// Rejects changed or absent active text, empty correction or workspace failure.
    pub fn correct_fact_if_unchanged(
        &mut self,
        claim_id: &str,
        expected_text: &str,
        new_text: &str,
        now_unix: i64,
    ) -> Result<CorrectionReport, WorkspaceError> {
        self.store.atomic_write(|store| {
            Self::correct_fact_inner(store, claim_id, new_text, Some(expected_text), now_unix)
        })
    }

    fn correct_fact_inner(
        store: &mut waypoint_store::Store,
        claim_id: &str,
        new_text: &str,
        expected_text: Option<&str>,
        now_unix: i64,
    ) -> Result<CorrectionReport, WorkspaceError> {
        let new_text = new_text.trim();
        if new_text.is_empty() {
            return Err(WorkspaceError::EmptyFact);
        }
        let old = store.active_claim(claim_id)?.ok_or_else(|| {
            if expected_text.is_some() {
                WorkspaceError::FactChanged
            } else {
                WorkspaceError::UnknownFact(claim_id.to_string())
            }
        })?;

        if expected_text.is_some_and(|expected| expected != old.text) {
            return Err(WorkspaceError::FactChanged);
        }
        let new_revision = store.bump_profile_revision()?;
        let new_id = format!("c{new_revision}-{}", &sha256_hex(new_text.as_bytes())[..12]);
        store.insert_claim(&StoredClaim {
            id: new_id.clone(),
            profile_revision: new_revision,
            text: new_text.to_string(),
            status: ClaimStatus::UserAttested,
            source_kind: SourceKind::CandidateAttestation,
            requires_review: false,
            supersedes: Some(old.id.clone()),
        })?;

        let mut report = CorrectionReport {
            claim_id: old.id.clone(),
            new_claim_id: new_id,
            new_profile_revision: new_revision,
            ..Default::default()
        };
        let now = now_unix.to_string();

        for packet in store.packets_citing_claim(&old.id)? {
            let job_id = JobIdentityId::new(packet.job_id.clone())?;
            let Some(job) = store.get_job(&job_id)? else {
                continue;
            };
            if is_submitted(job.state) {
                // The employer already has this. Recorded, never rewritten.
                report.submitted_untouched.push(packet.job_id.clone());
                continue;
            }
            if store.invalidate_packet(&packet.job_id, &now)? {
                report.invalidated_packets.push(packet.job_id.clone());
            }
            report.expired_grants.extend(
                store.expire_grants_for_packets(std::slice::from_ref(&packet.packet_sha256))?,
            );
            if job.state == ApplicationState::Approved {
                // The approval is void, so the job returns to Prepared.
                if Self::set_state_in_store(store, &job_id, ApplicationState::Prepared)? {
                    report.reopened_to_prepared.push(packet.job_id.clone());
                }
            }
        }
        Ok(report)
    }

    /* -------------------------------- packets ------------------------------- */

    /// Returns the stored packet for `job_id`, including stale packets, or None
    /// if none was prepared. Does not recompute current evidence readiness.
    /// # Errors
    /// Returns workspace or stored-packet read failures.
    pub fn packet(&self, job_id: &JobIdentityId) -> Result<Option<StoredPacket>, WorkspaceError> {
        Ok(self.store.packet_for_job(job_id)?)
    }

    /// Returns the saved packet for `job_id` and its current evidence readiness
    /// from one read snapshot. An absent packet returns None; readiness is
    /// computed from the captured packet rather than reading it again.
    ///
    /// # Errors
    /// Returns workspace read failures or unreadable stored packet evidence.
    pub fn packet_with_readiness(
        &self,
        job_id: &JobIdentityId,
    ) -> Result<Option<(StoredPacket, PacketReadiness)>, WorkspaceError> {
        self.read_snapshot(|ws| {
            let Some(packet) = ws.store.packet_for_job(job_id)? else {
                return Ok(None);
            };
            let readiness = Self::packet_readiness_for(&ws.store, &packet)?;
            Ok(Some((packet, readiness)))
        })
    }

    /// Returns the most recently inserted grant for `job_id`, even if spent
    /// or expired, or None if no grant exists.
    /// # Errors
    /// Returns workspace read failures.
    pub fn grant(&self, job_id: &JobIdentityId) -> Result<Option<StoredGrant>, WorkspaceError> {
        Ok(self.store.grant_for_job(job_id)?)
    }

    /// Recomputes readiness for the saved packet of `job_id`, or returns None
    /// if no packet exists. Does not modify the original body. Use
    /// [`Self::packet_with_readiness`] for a paired read from one snapshot.
    /// # Errors
    /// Returns workspace or unreadable packet-evidence failures.
    pub fn packet_readiness(
        &self,
        job_id: &JobIdentityId,
    ) -> Result<Option<PacketReadiness>, WorkspaceError> {
        let Some(packet) = self.store.packet_for_job(job_id)? else {
            return Ok(None);
        };
        Self::packet_readiness_for(&self.store, &packet).map(Some)
    }

    /// Recomputes evidence readiness for a captured `packet` using current facts
    /// in `store`. Retains its recorded invalidation time and does not write.
    /// # Errors
    /// Returns malformed document or stored-fact read failures.
    pub(super) fn packet_readiness_for(
        store: &waypoint_store::Store,
        packet: &StoredPacket,
    ) -> Result<PacketReadiness, WorkspaceError> {
        let document: SemanticDocument = serde_json::from_str(&packet.doc_json)
            .map_err(|e| WorkspaceError::Export(format!("stored packet unreadable: {e}")))?;
        let claims = store.active_claims()?;
        let outcomes = validate_claim_support(&document, &domain_claims(&claims));
        let unsupported = outcomes
            .iter()
            .filter_map(|o| match o {
                ValidationOutcome::Unsupported { text, reason, .. } => {
                    Some(format!("{reason}: \"{text}\""))
                }
                ValidationOutcome::LockedUnsupported { text, .. } => {
                    Some(format!("locked wording is unsupported: \"{text}\""))
                }
                ValidationOutcome::Supported { .. } => None,
            })
            .collect();
        let supported_spans = outcomes
            .iter()
            .filter(|o| matches!(o, ValidationOutcome::Supported { .. }))
            .count();
        Ok(PacketReadiness {
            supported_spans,
            unsupported,
            invalidated_at: packet.invalidated_at.clone(),
        })
    }

    /// Builds or replaces the packet for `job_id` using current facts, recording
    /// `now_unix` in Unix seconds, and advances the job to Prepared atomically.
    /// Returns the prepared body and its evidence report.
    /// # Errors
    /// Rejects missing job, stage other than Shortlisted/Prepared or write failure.
    pub fn prepare_packet(
        &mut self,
        job_id: &JobIdentityId,
        now_unix: i64,
    ) -> Result<PreparedPacket, WorkspaceError> {
        self.store
            .atomic_write(|store| Self::prepare_packet_in_store(store, job_id, now_unix))
    }

    /// Creates the first packet for `job_id` at `now_unix` (Unix seconds).
    /// Returns Existing, Archived or Unavailable without replacing a packet or
    /// advancing the role; otherwise returns the prepared body and evidence report.
    /// # Errors
    /// Rejects missing job, unsupported state or workspace failure.
    pub fn prepare_first_packet(
        &mut self,
        job_id: &JobIdentityId,
        now_unix: i64,
    ) -> Result<FirstPacket, WorkspaceError> {
        self.store.atomic_write(|store| {
            if store.packet_for_job(job_id)?.is_some() {
                return Ok(FirstPacket::Existing);
            }
            match listing_activity(store, job_id)? {
                ListingActivity::Archived => Ok(FirstPacket::Archived),
                ListingActivity::Unavailable => Ok(FirstPacket::Unavailable),
                ListingActivity::Active => Self::prepare_packet_in_store(store, job_id, now_unix)
                    .map(FirstPacket::Prepared),
            }
        })
    }

    fn prepare_packet_in_store(
        store: &mut waypoint_store::Store,
        job_id: &JobIdentityId,
        now_unix: i64,
    ) -> Result<PreparedPacket, WorkspaceError> {
        let job = store
            .get_job(job_id)?
            .ok_or_else(|| WorkspaceError::NotFound(job_id.as_str().to_string()))?;
        match job.state {
            ApplicationState::Shortlisted | ApplicationState::Prepared => {}
            other => {
                return Err(WorkspaceError::IllegalTransition {
                    from: other,
                    to: ApplicationState::Prepared,
                })
            }
        }
        let claims = store.active_claims()?;
        let revision = store.profile_revision()?;
        let document = Self::build_document(&job, &claims, revision);
        let outcomes = validate_claim_support(&document, &domain_claims(&claims));
        let unsupported: Vec<String> = outcomes
            .iter()
            .filter_map(|o| match o {
                ValidationOutcome::Unsupported { text, reason, .. } => {
                    Some(format!("{reason}: \"{text}\""))
                }
                ValidationOutcome::LockedUnsupported { text, .. } => {
                    Some(format!("locked wording is unsupported: \"{text}\""))
                }
                ValidationOutcome::Supported { .. } => None,
            })
            .collect();
        let supported_spans = outcomes
            .iter()
            .filter(|o| matches!(o, ValidationOutcome::Supported { .. }))
            .count();

        let body = document.to_plain_text();
        let doc_json =
            serde_json::to_string(&document).map_err(|e| WorkspaceError::Export(e.to_string()))?;
        let cited_claims: Vec<String> = claims
            .iter()
            .filter(|c| {
                // Stored ids are validated on insert; a malformed one simply
                // cannot be cited rather than panicking the pipeline.
                ClaimId::new(c.id.clone())
                    .map(|id| !document.spans_citing(&id).is_empty())
                    .unwrap_or(false)
            })
            .map(|c| c.id.clone())
            .collect();
        let packet_sha256 = packet_hash(&body, &cited_claims, document.profile_revision);
        let created_at = now_unix.to_string();

        let stored = StoredPacket {
            job_id: job_id.as_str().to_string(),
            packet_sha256: packet_sha256.clone(),
            doc_json,
            body: body.clone(),
            cited_claim_ids: cited_claims.clone(),
            profile_revision: document.profile_revision,
            created_at: created_at.clone(),
            invalidated_at: None,
        };
        store.upsert_packet(&stored)?;
        Self::set_state_in_store(store, job_id, ApplicationState::Prepared)?;

        Ok(PreparedPacket {
            job_id: job_id.as_str().to_string(),
            packet_sha256,
            body,
            cited_claims,
            supported_spans,
            unsupported,
            profile_revision: document.profile_revision,
            created_at,
        })
    }

    /// Exports the saved packet for `job_id` as DOCX to `out_path`, creating
    /// parent directories and replacing that file if present. Returns byte count.
    /// # Errors
    /// Returns absent/unreadable packet or filesystem write failure.
    pub fn export_packet(
        &self,
        job_id: &JobIdentityId,
        out_path: &Path,
    ) -> Result<usize, WorkspaceError> {
        let packet = self
            .store
            .packet_for_job(job_id)?
            .ok_or_else(|| WorkspaceError::PacketRequired(job_id.as_str().to_string()))?;
        let document: SemanticDocument = serde_json::from_str(&packet.doc_json)
            .map_err(|e| WorkspaceError::Export(format!("stored packet unreadable: {e}")))?;
        let bytes = to_docx_bytes(&document);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(out_path, &bytes)?;
        Ok(bytes.len())
    }

    /* ------------------------------- approvals ------------------------------ */

    /// Creates a one-use grant for `job_id`, bound to the saved payload,
    /// `destination_origin`, `form_schema` and current evidence. `now_unix`
    /// supplies the nonce timestamp. This library operation assumes an explicit
    /// user gesture; the current web app exposes no approval or submit route.
    /// Returns the stored grant and advances the job to Approved. Grant insertion
    /// and state advancement are separate writes in this library path.
    /// # Errors
    /// Rejects missing or non-prepared job, invalidated or unsupported packet,
    /// or workspace failure.
    pub fn approve_packet(
        &mut self,
        job_id: &JobIdentityId,
        destination_origin: &str,
        form_schema: &Sha256Digest,
        now_unix: i64,
    ) -> Result<StoredGrant, WorkspaceError> {
        let job = self
            .store
            .get_job(job_id)?
            .ok_or_else(|| WorkspaceError::NotFound(job_id.as_str().to_string()))?;
        if job.state != ApplicationState::Prepared {
            return Err(WorkspaceError::IllegalTransition {
                from: job.state,
                to: ApplicationState::Approved,
            });
        }
        let packet = self
            .store
            .packet_for_job(job_id)?
            .ok_or_else(|| WorkspaceError::PacketRequired(job_id.as_str().to_string()))?;
        if packet.invalidated_at.is_some() {
            return Err(WorkspaceError::PacketInvalidated(packet.job_id.clone()));
        }

        // Re-validate against current facts: what was approvable when prepared
        // may not be approvable now.
        let readiness = self
            .packet_readiness(job_id)?
            .ok_or_else(|| WorkspaceError::PacketRequired(job_id.as_str().to_string()))?;
        if !readiness.is_approvable() {
            return Err(WorkspaceError::UnsupportedClaims(
                if readiness.unsupported.is_empty() {
                    vec!["packet cites no attested facts".into()]
                } else {
                    readiness.unsupported
                },
            ));
        }

        let seq = self.store.grant_count_for_job(job_id)? + 1;
        let short = &packet.packet_sha256[..12];
        let grant = StoredGrant {
            id: format!("g-{short}-{seq}"),
            job_id: job_id.as_str().to_string(),
            intent_id: format!("intent-{short}"),
            // The payload and the packet are the same artifact at this stage;
            // a later stage that fills a form binds the rendered payload.
            bound_payload_sha256: packet.packet_sha256.clone(),
            packet_sha256: packet.packet_sha256.clone(),
            form_schema_sha256: form_schema.as_str().to_string(),
            destination_origin: destination_origin.to_string(),
            profile_revision: packet.profile_revision,
            nonce: format!("{now_unix}-{short}"),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        self.store.insert_grant(&grant)?;
        self.set_state(job_id, ApplicationState::Approved)?;
        Ok(grant)
    }

    /// Spend an approval. Refuses if the grant is expired, already consumed, or
    /// not bound to exactly this payload, form schema and origin — and records
    /// the consumption so a restart cannot resurrect it.
    pub fn consume_grant(
        &mut self,
        job_id: &JobIdentityId,
        payload: &Sha256Digest,
        form_schema: &Sha256Digest,
        destination_origin: &str,
    ) -> Result<(), WorkspaceError> {
        self.store.atomic_write(|store| {
            let stored = store.grant_for_job(job_id)?.ok_or_else(|| {
                WorkspaceError::Approval("no approval exists for this job".into())
            })?;
            let mut grant = domain_grant(&stored)?;
            grant
                .authorize(
                    &IntentId::new(stored.intent_id.clone())?,
                    payload,
                    &Sha256Digest::new(stored.packet_sha256.clone())?,
                    form_schema,
                    destination_origin,
                    false,
                )
                .map_err(|e| WorkspaceError::Approval(e.to_string()))?;
            Self::spend_grant(store, &grant.id)
        })
    }

    /// Records consumption of the exact `grant_id` in `store`; called within
    /// the owning transaction after the grant has been checked.
    /// # Errors
    /// Rejects an unavailable/nonpending grant or write failure.
    pub(super) fn spend_grant(
        store: &mut waypoint_store::Store,
        grant_id: &GrantId,
    ) -> Result<(), WorkspaceError> {
        if !store.mark_grant_consumed(grant_id)? {
            return Err(WorkspaceError::Approval(
                "the approval could not be spent because it is no longer pending".into(),
            ));
        }
        Ok(())
    }

    /* -------------------------------- helpers ------------------------------- */

    fn build_document(
        job: &waypoint_store::StoredJob,
        claims: &[StoredClaim],
        profile_revision: u64,
    ) -> SemanticDocument {
        let mut root = DocNode {
            id: "root".into(),
            kind: DocNodeKind::Document,
            text: String::new(),
            claim_ids: vec![],
            locked: false,
            children: vec![],
        };
        root.children.push(DocNode::heading("Professional summary"));
        for c in claims {
            let claim_id = ClaimId::new(c.id.clone()).expect("stored claim ids are valid");
            root.children.push(DocNode {
                id: format!("fact-paragraph-{}", c.id),
                kind: DocNodeKind::Paragraph,
                text: String::new(),
                claim_ids: vec![],
                locked: false,
                children: vec![DocNode::text_span(c.text.clone(), Some(claim_id))],
            });
        }
        root.children.push(DocNode::heading("Target"));
        root.children.push(DocNode::text_span(
            format!("Position: {} at {}.", job.title, job.employer),
            None,
        ));
        SemanticDocument {
            id: format!("packet-{}", job.id.as_str()),
            kind: "cover_letter".into(),
            root,
            profile_revision,
        }
    }
}

fn is_submitted(state: ApplicationState) -> bool {
    matches!(
        state,
        ApplicationState::Submitting
            | ApplicationState::Confirmed
            | ApplicationState::Uncertain
            | ApplicationState::ExternalAttested
            | ApplicationState::Rejected
            | ApplicationState::Interview
            | ApplicationState::Offer
    )
}

/// Content-addressed packet identity: changes whenever the facts, the cited
/// set or the profile revision change.
pub(super) fn packet_hash(body: &str, cited: &[String], profile_revision: u64) -> String {
    let mut material = format!("rev:{profile_revision}\n");
    let mut sorted = cited.to_vec();
    sorted.sort();
    material.push_str(&sorted.join(","));
    material.push('\n');
    material.push_str(body);
    sha256_hex(material.as_bytes())
}

/// Converts stored grant fields into the domain grant used by library checks.
/// # Errors
/// Rejects invalid stored identities or digest values.
pub(super) fn domain_grant(
    stored: &StoredGrant,
) -> Result<waypoint_domain::ApprovalGrant, WorkspaceError> {
    Ok(waypoint_domain::ApprovalGrant {
        id: GrantId::new(stored.id.clone())?,
        intent_id: IntentId::new(stored.intent_id.clone())?,
        bound_payload_sha256: Sha256Digest::new(stored.bound_payload_sha256.clone())?,
        profile_revision: stored.profile_revision,
        packet_sha256: Sha256Digest::new(stored.packet_sha256.clone())?,
        form_schema_sha256: Sha256Digest::new(stored.form_schema_sha256.clone())?,
        destination_origin: stored.destination_origin.clone(),
        operation: GrantOperation::Submit,
        nonce: stored.nonce.clone(),
        explicit_user_gesture: stored.explicit_user_gesture,
        consumed: stored.consumed,
        expired: stored.expired,
    })
}

/// Bridge persisted claims into the domain type used by validation.
fn domain_claims(claims: &[StoredClaim]) -> Vec<Claim> {
    claims
        .iter()
        .filter_map(|c| {
            Some(Claim {
                id: ClaimId::new(c.id.clone()).ok()?,
                profile_revision: c.profile_revision,
                text: c.text.clone(),
                status: c.status,
                evidence_ids: vec![],
                source_kind: c.source_kind,
                requires_review: c.requires_review,
                supersedes: c.supersedes.clone().and_then(|s| ClaimId::new(s).ok()),
            })
        })
        .collect()
}

#[cfg(test)]
mod atomic_correction_tests {
    use super::*;
    #[test]
    fn packet_and_readiness_snapshot_preserves_body_after_fact_correction() {
        let mut ws = Workspace::in_memory().unwrap();
        let job = JobIdentityId::new("fictional-packet-snapshot").unwrap();
        assert!(ws.packet_with_readiness(&job).unwrap().is_none());
        ws.import_job(waypoint_store::StoredJob {
            id: job.clone(),
            title: "Fictional engineer".into(),
            employer: "Fictional company".into(),
            location: String::new(),
            state: ApplicationState::Discovered,
            canonical_url: None,
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "fixture".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let text = "Designed fictional useful systems";
        let fact = ws.add_fact(text, FactOrigin::UserAttested).unwrap();
        ws.shortlist_selection(std::slice::from_ref(&job)).unwrap();
        assert!(matches!(
            ws.prepare_first_packet(&job, 1).unwrap(),
            FirstPacket::Prepared(_)
        ));
        let (packet, readiness) = ws.packet_with_readiness(&job).unwrap().unwrap();
        assert_eq!(readiness, ws.packet_readiness(&job).unwrap().unwrap());
        assert!(readiness.is_approvable());
        assert!(packet.body.contains(text));
        let report = ws
            .correct_fact_if_unchanged(&fact, text, "Corrected fictional experience", 2)
            .unwrap();
        assert_eq!(report.invalidated_packets, vec![job.as_str().to_owned()]);
        let (current, readiness) = ws.packet_with_readiness(&job).unwrap().unwrap();
        assert_eq!(current.body, packet.body);
        assert_eq!(current.profile_revision, packet.profile_revision);
        assert_eq!(readiness, ws.packet_readiness(&job).unwrap().unwrap());
        assert!(readiness.invalidated_at.is_some());
        assert!(!readiness.unsupported.is_empty());
        assert!(!readiness.is_approvable());
    }

    #[test]
    fn corrections_compare_the_active_source_before_any_revision_change() {
        let mut ws = Workspace::in_memory().unwrap();
        let original = ws
            .add_fact("Fictional original skill", FactOrigin::UserAttested)
            .unwrap();
        let before = ws.profile_revision().unwrap();
        let digest = ws.active_facts_digest().unwrap();
        assert!(matches!(
            ws.correct_fact_if_unchanged(&original, "stale source", "Fictional corrected skill", 1),
            Err(WorkspaceError::FactChanged)
        ));
        assert_eq!(ws.profile_revision().unwrap(), before);
        assert_eq!(ws.active_facts_digest().unwrap(), digest);
        let report = ws
            .correct_fact_if_unchanged(
                &original,
                "Fictional original skill",
                "Fictional corrected skill",
                1,
            )
            .unwrap();
        let after = ws.active_facts_digest().unwrap();
        assert_eq!(ws.facts().unwrap()[0].id, report.new_claim_id);
        assert!(ws
            .correct_fact_if_unchanged(
                &original,
                "Fictional original skill",
                "Second correction",
                2
            )
            .is_err());
        assert_eq!(ws.active_facts_digest().unwrap(), after);
        assert_eq!(ws.fact_history().unwrap().len(), 2);
    }
}

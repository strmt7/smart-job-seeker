//! T022 — evidence validation.
//!
//! Truth checks distinguish paraphrase from new claims. A sentence copied
//! from a job ad is not evidence the candidate did it. Numeric achievements,
//! certifications, tools and ownership assertions need candidate evidence or
//! a fresh attestation.

use std::collections::HashMap;
use waypoint_domain::{Claim, ClaimStatus, SourceKind};

use crate::tree::{DocNode, DocNodeKind, SemanticDocument};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationOutcome {
    Supported {
        node_id: String,
        claim: String,
    },
    /// The span asserts something no cited claim supports -> blocked until
    /// the user adds evidence or a new explicit attestation.
    Unsupported {
        node_id: String,
        text: String,
        reason: String,
    },
    /// Locked wording is left alone but reported.
    LockedUnsupported {
        node_id: String,
        text: String,
    },
}

/// Heuristic "new claim" detectors over a text span. Deliberately
/// conservative: prefer false "unsupported" flags for human review over
/// letting invented facts through (MASTER_PLAN §8).
fn looks_like_new_claim(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    // numeric achievements: "increased X by 40%", "led a team of 12"
    if lower.contains(" by ") && text.chars().any(|c| c.is_ascii_digit()) {
        return Some("numeric achievement");
    }
    if lower.contains("certified") || lower.contains("certification") {
        return Some("certification");
    }
    if lower.starts_with("owned ") || lower.contains("sole owner") || lower.contains("i built") {
        return Some("ownership assertion");
    }
    if lower.contains("years of experience") && text.chars().any(|c| c.is_ascii_digit()) {
        return Some("quantified experience");
    }
    None
}

/// Resolves citations with the original first-match policy. Sparse documents
/// pay only for their actual scans; once those scans have covered a full
/// claim slice's worth of work, later lookups reuse one borrowed index.
struct ClaimLookup<'a> {
    claims: &'a [Claim],
    remaining_scan_budget: usize,
    index: Option<HashMap<&'a str, &'a Claim>>,
}

impl<'a> ClaimLookup<'a> {
    /// Starts a lookup over `claims` without allocating an index.
    fn new(claims: &'a [Claim]) -> Self {
        Self {
            claims,
            remaining_scan_budget: claims.len(),
            index: None,
        }
    }

    /// Returns the first claim matching `id`, or None if it is absent.
    /// Records scan work and builds the index only before a later lookup.
    fn get(&mut self, id: &str) -> Option<&'a Claim> {
        if self.claims.is_empty() {
            return None;
        }
        if let Some(index) = &self.index {
            return index.get(id).copied();
        }
        if self.remaining_scan_budget == 0 {
            let mut index = HashMap::with_capacity(self.claims.len());
            for claim in self.claims {
                index.entry(claim.id.as_str()).or_insert(claim);
            }
            let found = index.get(id).copied();
            self.index = Some(index);
            return found;
        }
        let position = self.claims.iter().position(|claim| claim.id.as_str() == id);
        let scanned = position.map_or(self.claims.len(), |offset| offset + 1);
        self.remaining_scan_budget = self.remaining_scan_budget.saturating_sub(scanned);
        position.map(|offset| &self.claims[offset])
    }
}

/// Returns ordered evidence validation outcomes for the document's nonempty
/// text spans against the supplied claims. Each unresolved/unsupported citation
/// is reported; a span with at least one attested, non-inference source also
/// reports support.
/// Does not modify the document or establish new facts. Duplicate input IDs keep
/// the first supplied claim, matching the original ordered lookup semantics.
pub fn validate_claim_support(doc: &SemanticDocument, claims: &[Claim]) -> Vec<ValidationOutcome> {
    let mut lookup = ClaimLookup::new(claims);
    let mut out = vec![];
    fn walk(n: &DocNode, claims: &mut ClaimLookup<'_>, out: &mut Vec<ValidationOutcome>) {
        if n.kind == DocNodeKind::TextSpan && !n.text.trim().is_empty() {
            if n.claim_ids.is_empty() {
                if let Some(reason) = looks_like_new_claim(&n.text) {
                    if n.locked {
                        out.push(ValidationOutcome::LockedUnsupported {
                            node_id: n.id.clone(),
                            text: n.text.clone(),
                        });
                    } else {
                        out.push(ValidationOutcome::Unsupported {
                            node_id: n.id.clone(),
                            text: n.text.clone(),
                            reason: reason.into(),
                        });
                    }
                }
            } else {
                // Positive support is reported once per span, and every
                // problem is reported per cited claim. A citation that no
                // longer resolves is itself a problem: an unknown fact must
                // never read as "supported".
                let mut any_supported = false;
                for cid in &n.claim_ids {
                    match claims.get(cid.as_str()) {
                        None => out.push(ValidationOutcome::Unsupported {
                            node_id: n.id.clone(),
                            text: n.text.clone(),
                            reason: format!("cites claim {} which no longer exists", cid.as_str()),
                        }),
                        Some(c) => {
                            let attested = matches!(
                                c.status,
                                ClaimStatus::UserAttested | ClaimStatus::ExternallySupported
                            );
                            if !attested {
                                out.push(ValidationOutcome::Unsupported {
                                    node_id: n.id.clone(),
                                    text: n.text.clone(),
                                    reason: format!(
                                        "cited claim {} is {:?}",
                                        c.id.as_str(),
                                        c.status
                                    ),
                                });
                            } else if c.source_kind == SourceKind::Inference {
                                out.push(ValidationOutcome::Unsupported {
                                    node_id: n.id.clone(),
                                    text: n.text.clone(),
                                    reason: "cited claim only backed by inference".into(),
                                });
                            } else {
                                any_supported = true;
                            }
                        }
                    }
                }
                if any_supported {
                    out.push(ValidationOutcome::Supported {
                        node_id: n.id.clone(),
                        claim: n
                            .claim_ids
                            .iter()
                            .map(|c| c.as_str())
                            .collect::<Vec<_>>()
                            .join(","),
                    });
                }
            }
        }
        for ch in &n.children {
            walk(ch, claims, out);
        }
    }
    walk(&doc.root, &mut lookup, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::{ClaimId, EvidenceId};

    fn claim(id: &str, status: ClaimStatus, kind: SourceKind) -> Claim {
        Claim {
            id: ClaimId::new(id).unwrap(),
            profile_revision: 1,
            text: "Led deployment of a thing".into(),
            status,
            evidence_ids: if kind == SourceKind::ExternalConfirmation {
                vec![EvidenceId::new("e1").unwrap()]
            } else {
                vec![]
            },
            source_kind: kind,
            requires_review: false,
            supersedes: None,
        }
    }

    fn doc_with_span(text: &str, claim_id: Option<ClaimId>, locked: bool) -> SemanticDocument {
        let span = DocNode::text_span(text, claim_id);
        let mut span = span;
        span.locked = locked;
        SemanticDocument {
            id: "d".into(),
            kind: "cv".into(),
            profile_revision: 1,
            root: DocNode {
                id: "r".into(),
                kind: DocNodeKind::Document,
                text: String::new(),
                claim_ids: vec![],
                locked: false,
                children: vec![span],
            },
        }
    }

    #[test]
    fn numeric_achievement_without_claim_is_flagged() {
        let doc = doc_with_span("Increased revenue by 40%", None, false);
        let out = validate_claim_support(&doc, &[]);
        assert!(matches!(
            out[0],
            ValidationOutcome::Unsupported { ref reason, .. } if reason == "numeric achievement"
        ));
    }

    #[test]
    fn cited_attested_claim_is_reported_as_supported() {
        let c = claim(
            "c1",
            ClaimStatus::UserAttested,
            SourceKind::CandidateAttestation,
        );
        let doc = doc_with_span("Led deployment of a thing", Some(c.id.clone()), false);
        let out = validate_claim_support(&doc, &[c]);
        assert_eq!(out.len(), 1, "support is reported positively: {out:?}");
        assert!(matches!(out[0], ValidationOutcome::Supported { .. }));
    }

    #[test]
    fn a_citation_that_no_longer_resolves_is_unsupported_not_silent() {
        let stale = ClaimId::new("gone").unwrap();
        let doc = doc_with_span("Led deployment of a thing", Some(stale), false);
        let out = validate_claim_support(&doc, &[]);
        assert_eq!(
            out.len(),
            1,
            "a dangling citation must be reported: {out:?}"
        );
        match &out[0] {
            ValidationOutcome::Unsupported { reason, .. } => {
                assert!(reason.contains("no longer exists"), "{reason}")
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }

    #[test]
    fn cited_inferred_claim_is_not_supported() {
        let c = claim("c1", ClaimStatus::Inferred, SourceKind::Inference);
        let doc = doc_with_span("Led deployment of a thing", Some(c.id.clone()), false);
        let out = validate_claim_support(&doc, &[c]);
        assert!(matches!(out[0], ValidationOutcome::Unsupported { .. }));
    }

    #[test]
    fn lookup_indexes_only_after_a_full_scan_budget_and_keeps_first_match() {
        let first = claim("duplicate", ClaimStatus::Inferred, SourceKind::Inference);
        let second = claim(
            "duplicate",
            ClaimStatus::UserAttested,
            SourceKind::CandidateAttestation,
        );
        let claims = [first, second];
        let mut lookup = ClaimLookup::new(&claims);
        assert!(lookup.index.is_none());
        assert_eq!(
            lookup.get("duplicate").unwrap().status,
            ClaimStatus::Inferred
        );
        assert!(lookup.index.is_none());
        assert!(lookup.get("missing").is_none());
        assert!(lookup.index.is_none());
        assert_eq!(
            lookup.get("duplicate").unwrap().status,
            ClaimStatus::Inferred
        );
        assert!(lookup.index.is_some());
        assert!(lookup.get("missing").is_none());
        let mut empty = ClaimLookup::new(&[]);
        assert!(empty.get("missing").is_none());
        assert!(empty.index.is_none());
    }

    #[test]
    fn indexed_lookup_retains_first_duplicate_and_citation_order() {
        let inferred = claim("duplicate", ClaimStatus::Inferred, SourceKind::Inference);
        let attested_duplicate = claim(
            "duplicate",
            ClaimStatus::UserAttested,
            SourceKind::CandidateAttestation,
        );
        let attested = claim(
            "attested",
            ClaimStatus::UserAttested,
            SourceKind::CandidateAttestation,
        );
        let mut doc = doc_with_span("Fictional evidence", Some(inferred.id.clone()), false);
        let span = &mut doc.root.children[0];
        span.claim_ids
            .extend([ClaimId::new("missing").unwrap(), attested.id.clone()]);
        let node_id = span.id.clone();
        let outcomes = validate_claim_support(
            &doc,
            &[
                inferred.clone(),
                attested_duplicate.clone(),
                attested.clone(),
            ],
        );
        assert_eq!(
            outcomes,
            vec![
                ValidationOutcome::Unsupported {
                    node_id: node_id.clone(),
                    text: "Fictional evidence".into(),
                    reason: "cited claim duplicate is Inferred".into()
                },
                ValidationOutcome::Unsupported {
                    node_id: node_id.clone(),
                    text: "Fictional evidence".into(),
                    reason: "cites claim missing which no longer exists".into()
                },
                ValidationOutcome::Supported {
                    node_id: node_id.clone(),
                    claim: "duplicate,missing,attested".into()
                },
            ]
        );
        let reversed = validate_claim_support(&doc, &[attested_duplicate, inferred, attested]);
        assert_eq!(reversed.as_slice(), &outcomes[1..]);
    }

    #[test]
    fn locked_unsupported_wording_is_reported_not_mutated() {
        let doc = doc_with_span("Certified in everything", None, true);
        let out = validate_claim_support(&doc, &[]);
        assert!(matches!(
            out[0],
            ValidationOutcome::LockedUnsupported { .. }
        ));
    }
}

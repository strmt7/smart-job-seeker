//! Find the saved identity for a publisher observation before updating its contents.

use crate::{DiscoveryTarget, WorkspaceError};
use waypoint_connectors::RawPosting;
use waypoint_domain::{
    posting_identity::{
        is_requisition_reference_label, matching_jobicy_listing_id, same_identity_text,
    },
    sha256_hex, JobIdentityId,
};
use waypoint_search::identity_key;
use waypoint_store::{Store, StoredJob};

pub(super) enum ImportIdentity {
    Existing(Box<StoredJob>),
    AdoptGreenhouseManual { job: Box<StoredJob>, posting: u64 },
    New(JobIdentityId),
    UnresolvedJobicy,
    UnresolvedGreenhouse,
    Invalid,
}

/// A board can omit its requisition while continuing to advertise the same role.
pub(super) fn refreshed_requisition(
    saved: &StoredJob,
    posting: &RawPosting,
    employer: &str,
) -> Option<String> {
    if let Some(requisition) = &posting.requisition_id {
        return Some(requisition.clone());
    }
    let posting_id = posting.identity_requisition_id.as_deref()?.trim();
    if saved.source != "greenhouse"
        || posting.source != saved.source
        || posting_id.is_empty()
        || !same_identity_text(&saved.title, &posting.title)
        || !same_identity_text(&saved.employer, employer)
    {
        return None;
    }
    saved
        .requisition_id
        .as_deref()
        .filter(|value| {
            // Older board imports used the public post ID as a requisition.
            let value = value.trim();
            !value.is_empty()
                && !value.eq_ignore_ascii_case(posting_id)
                && !is_requisition_reference_label(&saved.source, value)
        })
        .map(str::to_owned)
}

/// Resolves a publisher observation to an existing, adoptable, new, unresolved or invalid saved
/// identity. Does not import or update the listing.
/// # Errors
/// Reports a stored identity lookup failure.
pub(super) fn resolve(
    store: &Store,
    posting: &RawPosting,
) -> Result<ImportIdentity, WorkspaceError> {
    if posting.source == "jobicy" {
        if let Some(number) = posting
            .requisition_id
            .as_deref()
            .and_then(|id| matching_jobicy_listing_id(&posting.source_url, id))
        {
            return resolve_jobicy(store, number, &posting.source_url);
        }
        return Ok(ImportIdentity::UnresolvedJobicy);
    }

    let key = identity_key(
        &posting.employer_namespace,
        if posting.source == "greenhouse" {
            posting.identity_requisition_id.as_deref()
        } else {
            posting.requisition_id.as_deref()
        },
        &posting.source_url,
    );
    let scoped = source_scoped_id(&posting.source, &key);
    let Ok(primary) = JobIdentityId::new(key) else {
        return Ok(ImportIdentity::Invalid);
    };
    let lever_eu_board = (posting.source == "lever")
        .then(|| posting.employer_namespace.strip_prefix("lever-eu:"))
        .flatten();
    let new_id = match store.get_job(&primary)? {
        Some(job)
            if job.source == posting.source
                && (posting.source != "lever"
                    || lever_eu_board.is_some()
                    || !is_lever_eu_listing(&job, &posting.employer)) =>
        {
            return Ok(ImportIdentity::Existing(Box::new(job)));
        }
        Some(_) => scoped.clone(),
        None => primary,
    };
    if let Some(job) = store.get_job(&scoped)? {
        return Ok(ImportIdentity::Existing(Box::new(job)));
    }

    if posting.source == "greenhouse" {
        if let Some(identity) = resolve_manually_saved_greenhouse(store, posting)? {
            return Ok(identity);
        }
    }

    // Keep the ID of a European listing already stored before the feeds
    // had separate namespaces.
    if let Some(board) = lever_eu_board {
        let key = identity_key(
            board,
            posting.requisition_id.as_deref(),
            &posting.source_url,
        );
        let legacy_scoped = source_scoped_id("lever", &key);
        for legacy in [JobIdentityId::new(key)?, legacy_scoped] {
            if let Some(job) = store
                .get_job(&legacy)?
                .filter(|job| is_lever_eu_listing(job, board))
            {
                return Ok(ImportIdentity::Existing(Box::new(job)));
            }
        }
    }
    Ok(ImportIdentity::New(new_id))
}

fn resolve_manually_saved_greenhouse(
    store: &Store,
    posting: &RawPosting,
) -> Result<Option<ImportIdentity>, WorkspaceError> {
    let Some(posting_id) = posting
        .identity_requisition_id
        .as_deref()
        .and_then(|id| id.parse().ok())
    else {
        return Ok(None);
    };
    let exact_posting = posting.confirmed_greenhouse_posting() == Some(posting_id);
    if let Some(id) = store.greenhouse_manual_posting(&posting.employer_namespace, posting_id)? {
        return Ok(Some(match store.get_job(&id)? {
            Some(job) if job.source == "greenhouse" && exact_posting => {
                ImportIdentity::Existing(Box::new(job))
            }
            _ => ImportIdentity::Invalid,
        }));
    }
    if !exact_posting {
        return Ok(None);
    }
    let path_end = posting
        .source_url
        .find(['?', '#'])
        .unwrap_or(posting.source_url.len());
    let Some(candidates) =
        store.manual_greenhouse_address_candidates(&posting.source_url[..path_end])?
    else {
        return Ok(Some(ImportIdentity::UnresolvedGreenhouse));
    };
    let mut matching = candidates.into_iter().filter(|job| {
        job.canonical_url.as_deref().is_some_and(|url| {
            posting.is_greenhouse_tracking_variant(url)
                && job.id.as_str() == format!("manual-{}", sha256_hex(url.as_bytes()))
        })
    });
    let Some(job) = matching.next() else {
        return Ok(None);
    };
    if matching.next().is_some() {
        return Ok(Some(ImportIdentity::UnresolvedGreenhouse));
    }
    if !same_identity_text(&job.title, &posting.title)
        || posting.employer_from_source && !same_identity_text(&job.employer, &posting.employer)
    {
        return Ok(None);
    }
    Ok(Some(ImportIdentity::AdoptGreenhouseManual {
        job: Box::new(job),
        posting: posting_id,
    }))
}

fn resolve_jobicy(
    store: &Store,
    number: u64,
    address: &str,
) -> Result<ImportIdentity, WorkspaceError> {
    let publisher_key = JobIdentityId::new(format!("jobicy::posting::{number}"))?;
    let mut candidates = store.jobicy_posting_candidates(number)?;
    candidates.retain(|(saved, observed)| {
        let (Some(url), Some(reported)) = (
            saved.canonical_url.as_deref(),
            saved.requisition_id.as_deref(),
        ) else {
            return false;
        };
        if matching_jobicy_listing_id(url, reported) != Some(number) {
            return false;
        }
        if *observed || saved.id == publisher_key {
            return true;
        }
        let legacy = identity_key(&saved.employer, Some(reported), url);
        saved.id.as_str() == legacy || saved.id == source_scoped_id("jobicy", &legacy)
    });
    if candidates.len() > 1 {
        // Prefer an unambiguous exact address among records already using the
        // publisher ID. Keep all histories intact when the address cannot decide.
        candidates.retain(|(saved, _)| saved.canonical_url.as_deref() == Some(address));
        if candidates.len() != 1 {
            return Ok(ImportIdentity::UnresolvedJobicy);
        }
    }
    if let Some((saved, _)) = candidates.pop() {
        return Ok(ImportIdentity::Existing(Box::new(saved)));
    }
    if store.get_job(&publisher_key)?.is_some() {
        return Ok(ImportIdentity::UnresolvedJobicy);
    }
    Ok(ImportIdentity::New(publisher_key))
}

fn is_lever_eu_listing(job: &StoredJob, board: &str) -> bool {
    DiscoveryTarget::for_listing(job)
        .is_some_and(|target| target.source == "lever-eu" && target.board == board)
}

fn source_scoped_id(source: &str, key: &str) -> JobIdentityId {
    let qualified = format!("{}:{source}{key}", source.len());
    JobIdentityId::new(format!(
        "source-scoped::{}",
        sha256_hex(qualified.as_bytes())
    ))
    .expect("nonempty derived identity")
}

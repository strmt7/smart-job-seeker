//! Jobicy's public batch status contract for saved posting IDs.
use crate::ConnectorError;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use waypoint_domain::ObservationStatus;
use waypoint_policy::{Operation, PermissionRegistry};

pub const BATCH_LIMIT: usize = 100;

/// A saved Jobicy listing carries its public posting ID in the URL. The
/// optional requisition field can be user-supplied and is a separate identity.
pub fn listing_id(raw: &str) -> Option<u64> {
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some("jobicy.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let listing = url.path().strip_prefix("/jobs/")?.trim_end_matches('/');
    let (id, slug) = listing.split_once('-')?;
    if id.is_empty()
        || !id.bytes().all(|byte| byte.is_ascii_digit())
        || slug.is_empty()
        || slug.contains('/')
    {
        return None;
    }
    id.parse().ok().filter(|id| *id > 0)
}

pub fn plan(registry: &PermissionRegistry, ids: &BTreeSet<u64>) -> Result<String, ConnectorError> {
    registry
        .check_public_route("jobicy", Operation::Read)
        .map_err(|error| ConnectorError::NotPermitted(error.to_string()))?;
    if !(1..=BATCH_LIMIT).contains(&ids.len()) || ids.contains(&0) {
        return Err(ConnectorError::NotPermitted(
            "invalid Jobicy status batch".into(),
        ));
    }
    let ids = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    Ok(format!("https://jobicy.com/api/jobs/status?ids={ids}"))
}

#[derive(Debug)]
pub struct Report {
    pub checked_at: String,
    pub statuses: BTreeMap<u64, ObservationStatus>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    success: bool,
    status_code: u16,
    count: usize,
    checked_at: String,
    jobs: Vec<Posting>,
}

#[derive(Deserialize)]
struct Posting {
    id: u64,
    status: Status,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Active,
    Closed,
    Unknown,
}

pub fn parse(body: &[u8], requested: &BTreeSet<u64>) -> Result<Report, ConnectorError> {
    let response: Envelope = serde_json::from_slice(body)
        .map_err(|error| ConnectorError::Parse(format!("Jobicy status response: {error}")))?;
    if !response.success
        || response.status_code != 200
        || response.count != requested.len()
        || response.jobs.len() != requested.len()
        || response.checked_at.len() > 40
        || !response.checked_at.contains('T')
        || !(response.checked_at.ends_with('Z') || response.checked_at.ends_with("+00:00"))
    {
        return Err(ConnectorError::Parse(
            "incomplete Jobicy status response".into(),
        ));
    }
    let statuses: BTreeMap<_, _> = response
        .jobs
        .into_iter()
        .map(|posting| {
            let status = match posting.status {
                Status::Active => ObservationStatus::Open,
                Status::Closed => ObservationStatus::Closed,
                Status::Unknown => ObservationStatus::Unknown,
            };
            (posting.id, status)
        })
        .collect();
    if !statuses.keys().eq(requested) {
        return Err(ConnectorError::Parse(
            "Jobicy returned a different set of posting IDs".into(),
        ));
    }
    Ok(Report {
        checked_at: response.checked_at,
        statuses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_response_for_the_exact_public_ids_is_observation_evidence() {
        let ids = BTreeSet::from([33, 134, 510]);
        let sample = serde_json::json!({"success":true,"statusCode":200,"count":3,
        "checkedAt":"2026-12-02T07:50:29+00:00","jobs":[
            {"id":134,"status":"closed"},{"id":33,"status":"unknown"},{"id":510,"status":"active"}
        ]});
        let report = parse(&serde_json::to_vec(&sample).unwrap(), &ids).unwrap();
        assert_eq!(
            report.statuses,
            BTreeMap::from([
                (33, ObservationStatus::Unknown),
                (134, ObservationStatus::Closed),
                (510, ObservationStatus::Open)
            ])
        );
        for (index, replacement) in [
            (0, serde_json::json!({"id":33,"status":"closed"})),
            (1, serde_json::json!({"id":35,"status":"unknown"})),
            (2, serde_json::json!({"id":510,"status":"retired"})),
        ] {
            let mut altered = sample.clone();
            altered["jobs"][index] = replacement;
            assert!(parse(&serde_json::to_vec(&altered).unwrap(), &ids).is_err());
        }
        let mut partial = sample;
        partial["jobs"].as_array_mut().unwrap().pop();
        assert!(parse(&serde_json::to_vec(&partial).unwrap(), &ids).is_err());
    }
}

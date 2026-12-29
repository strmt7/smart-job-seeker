use serde_json::{json, Value};
use waypoint_domain::Sha256Digest;
use waypoint_store::StoredJob;
use waypoint_workspace::{Workspace, WorkspaceError};

/// The saved listing associated with a browser check or form review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedListingBinding {
    pub(crate) listing_url: String,
    pub(crate) source: String,
    pub(crate) source_route: bool,
    revision: Sha256Digest,
}

impl SavedListingBinding {
    /// Captures the saved listing URL, source, route mode and revision of the supplied job and
    /// optional description.
    ///
    /// # Errors
    /// Reports a missing canonical listing URL.
    pub(crate) fn capture(
        job: &StoredJob,
        description: Option<&str>,
        source_route: bool,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            listing_url: job.canonical_url.clone().ok_or("Job has no URL")?,
            source: job.source.clone(),
            source_route,
            revision: listing_revision(job, description),
        })
    }

    #[cfg(test)]
    pub(crate) fn matches(&self, job: &StoredJob, description: Option<&str>) -> bool {
        self.revision == listing_revision(job, description)
    }

    /// Borrows the captured listing revision digest.
    pub(crate) fn revision(&self) -> &Sha256Digest {
        &self.revision
    }

    /// Checks whether the supplied destination and current workspace listing still match this
    /// captured route mode and revision.
    ///
    /// # Errors
    /// Reports workspace read failure.
    pub(crate) fn matches_destination(
        &self,
        workspace: &Workspace,
        job: &StoredJob,
        checked_url: &str,
    ) -> Result<bool, WorkspaceError> {
        matches_checked_destination(
            workspace,
            job,
            checked_url,
            self.source_route,
            &self.revision,
        )
    }
}

/// Bind a dated observation to the exact saved revision and the starting URL.
/// The destination can change independently of the listing text.
pub(crate) fn check_key(revision: &Sha256Digest, destination: &str) -> Sha256Digest {
    Sha256Digest::of(&json!([revision.as_str(), destination]).to_string())
}

/// Return only historical signals for the selected job. A changed destination
/// or listing retains the date but hides all old control and contact evidence.
/// # Errors
/// Reports workspace reads and invalid stored observations.
pub(crate) fn check_history(
    ws: &Workspace,
    job: &StoredJob,
    description: Option<&str>,
) -> Result<Vec<Value>, WorkspaceError> {
    let checks = ws.link_checks(&job.id)?;
    if checks.is_empty() {
        return Ok(Vec::new());
    }
    let revision = listing_revision(job, description);
    checks
        .into_iter()
        .map(|saved| {
            let destination = if saved.source_route {
                ws.job_application_route(&job.id)?
            } else {
                job.canonical_url.clone()
            };
            let matches = destination.is_some_and(|url| {
                Some(check_key(&revision, &url).as_str()) == saved.binding.as_deref()
            });
            Ok(json!({
                "source_route":saved.source_route, "checked_at":saved.check.checked_at,
                "matches_saved":matches, "finding":matches.then_some(saved.check.finding),
            }))
        })
        .collect()
}

/// Only fields already available in the dashboard. The independent description
/// is verified against the complete binding before reuse of a checked contact.
pub(crate) fn display_identity(job: &StoredJob) -> Value {
    json!({
        "id": job.id, "source": job.source, "canonical_url": job.canonical_url,
        "requisition_id": job.requisition_id, "title": job.title, "employer": job.employer,
        "location": job.location, "remote": job.remote, "posted_at": job.posted_at,
        "content_hash": job.content_hash,
    })
}

/// Checks the destination against the current source route or canonical listing URL, then compares
/// the stored listing and description revision. Returns false for mismatches.
///
/// # Errors
/// Reports workspace route or description read failure.
pub(crate) fn matches_checked_destination(
    workspace: &Workspace,
    job: &StoredJob,
    checked_url: &str,
    source_route: bool,
    revision: &Sha256Digest,
) -> Result<bool, WorkspaceError> {
    let destination_matches = if source_route {
        workspace.job_application_route(&job.id)?.as_deref() == Some(checked_url)
    } else {
        job.canonical_url.as_deref() == Some(checked_url)
    };
    if !destination_matches {
        return Ok(false);
    }
    let description = workspace.job_description(&job.id)?;
    Ok(listing_revision(job, description.as_deref()) == *revision)
}

pub(crate) fn listing_revision(job: &StoredJob, description: Option<&str>) -> Sha256Digest {
    let listing = json!({"identity":display_identity(job),"description":description});
    Sha256Digest::of(&listing.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
    };
    use waypoint_workspace::{DiscoveryTarget, StaticFetcher};

    #[test]
    fn checked_contact_preflight_requires_the_same_description_and_destination() {
        let mut ws = Workspace::in_memory().unwrap();
        let listing = "https://jobs.ashbyhq.com/ashby/fixture";
        let route = "https://jobs.ashbyhq.com/ashby/fixture/application";
        let body = json!({"jobs":[{
            "id":"fixture","title":"Fictional engineer","jobUrl":listing,"applyUrl":route
        }]})
        .to_string();
        let fetcher = StaticFetcher::default().route(
            "https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true",
            &body,
        );
        assert_eq!(
            ws.discover(&[DiscoveryTarget::new("ashby", "ashby")], &fetcher, 100)
                .inserted,
            1
        );
        let job = ws.jobs().unwrap().remove(0);
        let description = ws.job_description(&job.id).unwrap();
        let check = SavedListingBinding::capture(&job, description.as_deref(), true).unwrap();
        let identity = display_identity(&job);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let verify = |workspace: &mut Workspace,
                      destination: &str,
                      source: bool,
                      revision: &Sha256Digest| {
            let body = json!({
                "id":job.id,"checked_url":destination,"source_application":source,
                "listing_revision":revision.as_str()
            })
            .to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client, "POST /api/application-check/contact-current HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            crate::serve(&mut server, workspace, &mut None, "fixture-token", port).unwrap();
            drop(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 200"));
            let payload: Value =
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
            payload["current"].as_bool().unwrap()
        };
        assert!(verify(&mut ws, route, true, check.revision()));
        assert!(!verify(&mut ws, listing, true, check.revision()));
        assert!(!verify(&mut ws, route, false, check.revision()));
        assert!(verify(&mut ws, listing, false, check.revision()));

        assert_eq!(
            ws.replace_reviewed_description(
                &job.id,
                description.as_deref(),
                "Fictional revised description",
                "101",
            )
            .unwrap(),
            waypoint_store::ReviewedDescriptionResult::Updated
        );
        let job = ws.job(&job.id).unwrap().unwrap();
        assert_eq!(display_identity(&job), identity);
        assert!(!verify(&mut ws, route, true, check.revision()));
        assert!(!verify(&mut ws, listing, false, check.revision()));
        let updated =
            SavedListingBinding::capture(&job, Some("Fictional revised description"), true)
                .unwrap();
        assert!(verify(&mut ws, route, true, updated.revision()));
    }
}

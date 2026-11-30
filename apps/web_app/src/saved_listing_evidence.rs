use crate::{candidate_selection, candidate_task, manual_job};
use serde_json::{json, Value};
use waypoint_store::StoredJob;
use waypoint_workspace::Workspace;

pub(crate) fn load(
    workspace: &Workspace,
    job: &StoredJob,
    description: Option<&str>,
) -> Result<Value, String> {
    let mut captures = Vec::with_capacity(3);
    for metadata in [
        workspace.job_source_only(&job.id),
        workspace.job_capture_metadata(&job.id),
        workspace.job_capture_followup_metadata(&job.id),
    ] {
        if let Some(bytes) = metadata.map_err(|error| error.to_string())? {
            let capture: Value =
                serde_json::from_slice(&bytes).map_err(|_| "Saved listing metadata is invalid")?;
            captures.push(capture);
        }
    }
    project(&captures, job, description)
}

fn captured_at(capture: &Value) -> Option<i64> {
    capture["captured_at"]
        .as_i64()
        .filter(|time| *time > 0 && *time <= 253_402_300_799)
}

fn matches_url(address: &Value, current: Option<&str>) -> Option<bool> {
    address
        .as_str()
        .filter(|url| !url.is_empty())
        .zip(current.filter(|url| !url.is_empty()))
        .map(|(source, current)| source == current)
}

fn posting_conflicts(posting: &Value, job: &StoredJob) -> bool {
    let Some((title, employer)) = posting["title"].as_str().zip(posting["employer"].as_str())
    else {
        return false;
    };
    let saved_requisition = job.requisition_id.as_deref().filter(|id| !id.is_empty());
    let observed_requisition = posting["requisition_id"]
        .as_str()
        .filter(|id| !id.is_empty());
    manual_job::check_shared_url_identity(job, title, employer).is_err()
        || saved_requisition
            .zip(observed_requisition)
            .is_some_and(|(saved, observed)| saved != observed)
}

fn project(
    captures: &[Value],
    job: &StoredJob,
    description: Option<&str>,
) -> Result<Value, String> {
    let current_url = job.canonical_url.as_deref();
    let mut selected = 0;
    let mut latest_structured_time = None;
    let mut latest_current_time = None;
    for (index, capture) in captures.iter().enumerate() {
        if matches_url(&capture["source_url"], current_url) != Some(true) {
            continue;
        }
        let Some(time) = captured_at(capture) else {
            continue;
        };
        latest_current_time = latest_current_time.max(Some(time));
        if capture["structured_source_status"] == "captured"
            && latest_structured_time.is_none_or(|latest| time > latest)
        {
            selected = index;
            latest_structured_time = Some(time);
        }
    }
    // Keep the first receipt on ties and when no dated structured capture
    // belongs to the current address. A newer conflict still supersedes it.
    let capture = captures.get(selected).unwrap_or(&Value::Null);
    let time = captured_at(capture);
    let later_current_capture_at =
        latest_current_time.filter(|latest| time.is_some_and(|time| *latest > time));
    let mut evidence = candidate_task::captured_posting_evidence(capture)?.unwrap_or(Value::Null);
    if posting_conflicts(&evidence, job) {
        evidence = json!({"posting_source_review":"identity_conflict"});
    }

    let mut search_context = candidate_selection::search_context(&capture["search_context"])?;
    let mut search_context_url = &capture["requested_url"];
    let mut search_context_status = capture["search_context_status"]
        .as_str()
        .filter(|status| *status == "omitted_size_limit");
    if search_context.is_none() {
        for (index, other) in captures.iter().enumerate() {
            if index == selected {
                continue;
            }
            if let Some(context) = candidate_selection::search_context(&other["search_context"])? {
                search_context = Some(context);
                search_context_url = &other["requested_url"];
                search_context_status = None;
                break;
            }
        }
    }
    let current = json!({
        "title": job.title, "employer": job.employer, "location": job.location,
        "description": description, "requisition_id": job.requisition_id, "remote": job.remote
    });
    let email_links = candidate_task::listing_email_contacts(
        candidate_task::captured_email_links(capture),
        description,
    );
    Ok(json!({
        "salary_evidence": evidence["salary_evidence"],
        "posting_date_evidence": evidence["posting_date_evidence"],
        "valid_through_evidence": evidence["valid_through_evidence"],
        "posting_source_review": evidence["posting_source_review"],
        "captured_at": time,
        "matches_current_url": matches_url(&capture["source_url"], current_url),
        "later_current_capture_at": later_current_capture_at,
        "extraction_provenance": candidate_task::extraction_provenance(capture, &current),
        "email_links": email_links,
        "search_context": search_context,
        "search_context_status": search_context_status,
        "search_context_matches_url": search_context
            .as_ref()
            .and_then(|_| matches_url(search_context_url, current_url)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::{ApplicationState, JobIdentityId};

    const CURRENT: &str = "https://example.test/role?req=203";

    fn saved_job() -> StoredJob {
        StoredJob {
            id: JobIdentityId::new("fixture-job").unwrap(),
            title: "Fictional Engineer".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Discovered,
            canonical_url: Some(CURRENT.into()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "fixture".into(),
            requisition_id: Some("203".into()),
            posted_at: None,
        }
    }

    fn observed(time: i64, url: &str, declared: &str, requisition: &str, salary: i64) -> Value {
        let posting = json!({
            "@type":"JobPosting","title":"Fictional Engineer","hiringOrganization":{"name":"Example"},
            "url":declared,"identifier":{"value":requisition},"datePosted":"2026-10-01","validThrough":"2026-11-30",
            "baseSalary":{"currency":"EUR","value":{"minValue":salary}}
        });
        json!({
            "source_url":url,"requested_url":url,"captured_at":time,"structured_source_status":"captured",
            "structured_source_scripts":[posting.to_string()]
        })
    }

    #[test]
    fn selects_latest_dated_structured_capture_of_current_address() {
        let alternate = "https://example.test/older-role";
        let mut historical = observed(400, alternate, alternate, "203", 60_000);
        historical["requested_url"] = json!("https://example.test/search-result");
        historical["search_context"] = json!({
            "engines":["fixture"],"published_date":"","alternative_published_dates":[],
            "engines_limited":false,"dates_limited":false
        });
        let first = observed(200, CURRENT, CURRENT, "203", 70_000);
        let followup = observed(300, CURRENT, CURRENT, "203", 80_000);
        let tied = observed(300, CURRENT, CURRENT, "203", 85_000);
        let undated = observed(0, CURRENT, CURRENT, "203", 90_000);
        let result = project(
            &[historical, first, followup, tied, undated],
            &saved_job(),
            None,
        )
        .unwrap();
        assert_eq!(result["salary_evidence"]["value"]["minValue"], 80_000);
        assert_eq!(result["captured_at"], 300);
        assert_eq!(result["matches_current_url"], true);
        assert!(result["later_current_capture_at"].is_null());
        assert_eq!(result["search_context"]["engines"], json!(["fixture"]));
        assert_eq!(result["search_context_matches_url"], false);
    }

    #[test]
    fn marks_retained_earlier_values_when_a_later_capture_has_no_scripts() {
        let first = observed(200, CURRENT, CURRENT, "203", 60_000);
        let latest = json!({"source_url":CURRENT,"captured_at":300,"structured_source_status":"unavailable"});
        let result = project(&[first, latest], &saved_job(), None).unwrap();
        assert_eq!(result["salary_evidence"]["value"]["minValue"], 60_000);
        assert_eq!(result["captured_at"], 200);
        assert_eq!(result["later_current_capture_at"], 300);
    }

    #[test]
    fn later_role_conflict_supersedes_earlier_salary_and_dates() {
        let first = observed(200, CURRENT, CURRENT, "203", 60_000);
        for (latest, reason) in [
            (
                observed(300, CURRENT, "https://example.test/other", "203", 70_000),
                "url_unverified",
            ),
            (
                observed(300, CURRENT, CURRENT, "204", 70_000),
                "identity_conflict",
            ),
        ] {
            let result = project(&[first.clone(), latest], &saved_job(), None).unwrap();
            assert_eq!(result["posting_source_review"], reason);
            assert_eq!(result["captured_at"], 300);
            assert!(result["salary_evidence"].is_null());
            assert!(result["posting_date_evidence"].is_null());
            assert!(result["valid_through_evidence"].is_null());
        }
    }
}

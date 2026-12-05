use crate::{candidate_selection, candidate_task, manual_job, request_error::RequestError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cmp::Reverse;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::{StoreError, StoredJob};
use waypoint_workspace::{Workspace, WorkspaceError};

#[derive(Deserialize)]
struct DisplayedListing<'a> {
    title: &'a str,
    employer: &'a str,
    source: &'a str,
    canonical_url: Option<&'a str>,
    content_hash: Option<&'a str>,
}

impl DisplayedListing<'_> {
    fn matches(&self, job: &StoredJob) -> bool {
        self.title == job.title
            && self.employer == job.employer
            && self.source == job.source
            && self.canonical_url == job.canonical_url.as_deref()
            && self.content_hash == job.content_hash.as_deref()
    }
}

/// Reads the selected listing and its evidence from one workspace snapshot.
/// `body` identifies the saved job and can bind the fields displayed to the user.
/// The result identifies an unreadable capture while retaining independent pay evidence.
///
/// # Errors
/// Returns a request error for a changed listing, invalid selection or workspace failure.
pub(crate) fn read(workspace: &Workspace, body: &Value) -> Result<Value, RequestError> {
    workspace.read_snapshot(|ws| {
        let job = selected(ws, body, false)?;
        let description = ws.job_description(&job.id)?;
        load(ws, &job, description.as_deref())
    })
}

/// Returns the selected saved job after checking the optional displayed listing identity. Requires
/// that identity when the flag is set.
///
/// # Errors
/// Reports invalid or missing identity, listing changes or workspace failure.
pub(crate) fn selected(
    workspace: &Workspace,
    body: &Value,
    require_displayed: bool,
) -> Result<StoredJob, RequestError> {
    let id = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
        .map_err(|e| e.to_string())?;
    let displayed = body
        .get("expected_listing")
        .map(DisplayedListing::deserialize)
        .transpose()
        .map_err(|_| "Invalid displayed listing")?;
    if require_displayed && displayed.is_none() {
        return Err("The displayed listing is required for this check".into());
    }
    let job = workspace.job(&id)?.ok_or("Job not found")?;
    if displayed.as_ref().is_some_and(|view| !view.matches(&job)) {
        return Err(RequestError::ListingChanged);
    }
    Ok(job)
}

/// Returns saved listing capture evidence and board-specific salary or compensation observations
/// for the supplied job and description. Unreadable capture projection retains an explicit status.
///
/// # Errors
/// Reports workspace evidence read failure.
pub(crate) fn load(
    workspace: &Workspace,
    job: &StoredJob,
    description: Option<&str>,
) -> Result<Value, RequestError> {
    let mut result = load_captures(workspace, job)?
        .and_then(|captures| project(&captures, job, description).ok())
        .unwrap_or_else(|| json!({"listing_capture_status":"unreadable"}));
    result["board_salary"] = json!(workspace.published_salary(&job.id)?);
    if job.source == "ashby" {
        result["board_compensation"] = json!(workspace.published_compensation(&job.id)?);
    }
    if waypoint_workspace::greenhouse_pay::supported(job) {
        result["greenhouse_pay_supported"] = true.into();
        result["greenhouse_pay"] = json!(workspace.greenhouse_pay(&job.id)?);
    }
    Ok(result)
}

/// Returns `None` if the capture evidence for `job` contains an unreadable record.
/// An empty vector means no capture is saved. Workspace read failures propagate.
fn load_captures(
    workspace: &Workspace,
    job: &StoredJob,
) -> Result<Option<Vec<Value>>, RequestError> {
    let mut captures = Vec::with_capacity(3);
    let mut readable = true;
    for metadata in [
        workspace.job_source_only(&job.id),
        workspace.job_capture_metadata(&job.id),
        workspace.job_capture_followup_metadata(&job.id),
    ] {
        match metadata {
            Ok(None) => {}
            Ok(Some(bytes)) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(capture) if capture.is_object() => captures.push(capture),
                _ => readable = false,
            },
            Err(WorkspaceError::Store(
                StoreError::ToSqlConversionFailure(_) | StoreError::InvalidColumnType(..),
            )) => readable = false,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(readable.then_some(captures))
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

fn newest_current_capture<'a>(
    captures: &'a [Value],
    current: Option<&str>,
    eligible: impl Fn(&Value) -> bool,
) -> Option<(usize, &'a Value)> {
    captures
        .iter()
        .enumerate()
        .filter(|(_, capture)| {
            matches_url(&capture["source_url"], current) == Some(true) && eligible(capture)
        })
        .max_by_key(|(index, capture)| (captured_at(capture), Reverse(*index)))
}

fn is_structured(capture: &Value) -> bool {
    capture["structured_source_status"] == "captured"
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

fn checked_posting(capture: &Value, job: &StoredJob) -> Result<Value, String> {
    let evidence = candidate_task::captured_posting_evidence(capture)?.unwrap_or(Value::Null);
    if posting_conflicts(&evidence, job) {
        return Ok(json!({"posting_source_review":"identity_conflict"}));
    }
    Ok(evidence)
}

fn listing_values(job: &StoredJob, description: Option<&str>) -> Value {
    json!({
        "title": job.title, "employer": job.employer, "location": job.location,
        "description": description, "requisition_id": job.requisition_id, "remote": job.remote
    })
}

/// Returns optional captured contact inventory and the digest of its current page capture for the
/// supplied saved listing context. Does not verify recipient purpose.
///
/// # Errors
/// Reports unavailable captures or invalid saved posting evidence.
pub(crate) fn load_contacts(
    workspace: &Workspace,
    job: &StoredJob,
    description: Option<&str>,
) -> Result<(Option<Value>, Option<Sha256Digest>), String> {
    let captures =
        load_captures(workspace, job)?.ok_or("The saved listing capture could not be read")?;
    let current_url = job.canonical_url.as_deref();
    let page = newest_current_capture(&captures, current_url, |_| true).map(|(_, page)| page);
    let posting = newest_current_capture(&captures, current_url, is_structured)
        .map(|(_, capture)| checked_posting(capture, job))
        .transpose()?;
    let contacts = contact_inventory(
        &captures,
        page,
        posting.as_ref(),
        &listing_values(job, description),
        description,
    );
    let source = page.map(|capture| Sha256Digest::of(&capture.to_string()));
    Ok((contacts, source))
}

fn contact_inventory(
    captures: &[Value],
    page: Option<&Value>,
    current_posting: Option<&Value>,
    listing: &Value,
    description: Option<&str>,
) -> Option<Value> {
    let review = current_posting
        .and_then(|posting| posting["posting_source_review"].as_str())
        .or_else(|| {
            (page.is_none()
                && captures.iter().any(|capture| {
                    capture["email_links"]["contacts"]
                        .as_array()
                        .is_some_and(|contacts| !contacts.is_empty())
                }))
            .then_some("historical")
        });
    let captured = page
        .filter(|_| review.is_none())
        .and_then(candidate_task::captured_email_links)
        .or_else(|| {
            (page.is_some() || review.is_some())
                .then(|| json!({"status":"unavailable","contacts":[]}))
        });
    let mut contacts = candidate_task::listing_email_contacts(captured, description)?;
    contacts["page_capture_review"] = json!(review);
    if let Some(page) = page {
        contacts["page_capture_at"] = json!(captured_at(page));
        contacts["page_capture_matches_url"] = json!(true);
        contacts["page_capture_matches_current_listing"] =
            candidate_task::extraction_provenance(page, listing)
                .map(|source| source["matches_current_listing"].clone())
                .unwrap_or(Value::Null);
    }
    Some(contacts)
}

fn project(
    captures: &[Value],
    job: &StoredJob,
    description: Option<&str>,
) -> Result<Value, String> {
    let current_url = job.canonical_url.as_deref();
    let page = newest_current_capture(captures, current_url, |_| true).map(|(_, page)| page);
    let structured = newest_current_capture(captures, current_url, is_structured);
    // Keep the first retained receipt as historical structured evidence when
    // none belongs to the current address.
    let (selected, capture) = structured.unwrap_or((0, captures.first().unwrap_or(&Value::Null)));
    let time = captured_at(capture);
    let latest_page_time = page.and_then(captured_at);
    let later_current_capture_at =
        latest_page_time.filter(|latest| time.is_some_and(|time| *latest > time));
    let evidence = checked_posting(capture, job)?;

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
    let current = listing_values(job, description);
    let provenance_capture = newest_current_capture(captures, current_url, |item| {
        item["extraction_provenance"].is_object()
    })
    .map_or(capture, |(_, provenance)| provenance);
    let provenance = candidate_task::extraction_provenance(provenance_capture, &current).map(
        |mut provenance| {
            let observed = captured_at(provenance_capture);
            provenance["captured_at"] = json!(observed);
            provenance["matches_current_url"] =
                json!(matches_url(&provenance_capture["source_url"], current_url));
            provenance["superseded"] = json!(latest_page_time > observed);
            provenance
        },
    );
    let email_links = contact_inventory(
        captures,
        page,
        structured.map(|_| &evidence),
        &current,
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
        "extraction_provenance": provenance,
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

    #[test]
    fn current_listing_reads_preserve_legacy_callers_and_refuse_changed_display_fields() {
        let mut ws = Workspace::in_memory().unwrap();
        let job = saved_job();
        ws.import_job(job.clone()).unwrap();
        let legacy = json!({"id": job.id});
        let current = json!({"id": job.id, "expected_listing": {
            "title": job.title, "employer": job.employer, "source": job.source,
            "content_hash": job.content_hash, "canonical_url": job.canonical_url
        }});
        assert_eq!(read(&ws, &legacy).unwrap(), read(&ws, &current).unwrap());
        for field in [
            "title",
            "employer",
            "source",
            "content_hash",
            "canonical_url",
        ] {
            let mut older = current.clone();
            older["expected_listing"][field] = json!("older");
            let error = read(&ws, &older).unwrap_err();
            let mut bytes = Vec::new();
            error.reply(&mut bytes);
            let wire = String::from_utf8(bytes).unwrap();
            let (head, body) = wire.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with("HTTP/1.1 409 Conflict"));
            let response: Value = serde_json::from_str(body).unwrap();
            assert_eq!(response["code"], "listing_changed");
            assert!(response.get("board_salary").is_none());
        }
        assert!(read(&ws, &json!({"id":job.id,"expected_listing":false})).is_err());
    }

    #[test]
    fn unreadable_capture_keeps_exact_publisher_pay_but_holds_capture_based_review() {
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let mut job = saved_job();
        job.source = "greenhouse".into();
        job.canonical_url = Some("https://boards.greenhouse.io/fixture/jobs/203".into());
        ws.import_job(job.clone()).unwrap();
        let check = ws
            .begin_greenhouse_pay(job.clone(), "checked".into())
            .unwrap()
            .unwrap();
        let pay = check.parse(br#"{"id":203,"title":"Fictional Engineer","company_name":"Example","absolute_url":"https://boards.greenhouse.io/fixture/jobs/203","pay_input_ranges":[{"title":"On Target Earnings","currency_type":"USD","min_cents":900719925474099301}]}"#).unwrap();
        assert!(ws.record_greenhouse_pay(&check, 100, &pay).unwrap());
        let request = json!({"id":job.id,"expected_listing":{"title":job.title,"employer":job.employer,
            "source":job.source,"canonical_url":job.canonical_url,"content_hash":job.content_hash}});
        let healthy = read(&ws, &request).unwrap();
        assert_eq!(
            healthy["greenhouse_pay"]["pay"]["ranges"][0]["minimum_cents"],
            "900719925474099301"
        );
        assert!(healthy.get("listing_capture_status").is_none());

        #[cfg(windows)]
        assert!(ws
            .save_job_source_only(&job.id, b"Unreadable capture fixture")
            .unwrap());
        #[cfg(not(windows))]
        rusqlite::Connection::open(ws.db_path.as_ref().unwrap())
            .unwrap()
            .execute(
                "INSERT INTO job_capture_followup_metadata(job_id,sealed_metadata) VALUES(?1,?2)",
                rusqlite::params![job.id.as_str(), b"Unreadable capture fixture".as_slice()],
            )
            .unwrap();

        let partial = read(&ws, &request).unwrap();
        assert_eq!(partial["listing_capture_status"], "unreadable");
        assert_eq!(partial["greenhouse_pay"], healthy["greenhouse_pay"]);
        assert!(partial.get("email_links").is_none());
        assert!(partial.get("posting_date_evidence").is_none());
        assert!(load_contacts(&ws, &job, None).is_err());
        let mut changed = request;
        changed["expected_listing"]["title"] = "Changed title".into();
        assert!(matches!(
            read(&ws, &changed),
            Err(RequestError::ListingChanged)
        ));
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

    fn with_contact(mut capture: Value, address: &str) -> Value {
        capture["email_links"] = json!({
            "status":"captured",
            "contacts":[{"address":address,"source":"page_text","page_text_excerpt":format!("Apply to {address}")}]
        });
        capture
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
    fn newer_page_contacts_and_provenance_do_not_inherit_the_older_posting_dates() {
        let earlier = with_contact(
            observed(200, CURRENT, CURRENT, "203", 60_000),
            "old@example.test",
        );
        let mut latest = with_contact(
            json!({"source_url":CURRENT,"captured_at":300,"structured_source_status":"unavailable"}),
            "new@example.test",
        );
        latest["extraction_provenance"] = json!({"kind":"local_model"});
        let result = project(&[earlier, latest], &saved_job(), None).unwrap();
        assert_eq!(result["salary_evidence"]["value"]["minValue"], 60_000);
        assert_eq!(result["captured_at"], 200);
        assert_eq!(result["later_current_capture_at"], 300);
        assert_eq!(result["extraction_provenance"]["kind"], "local_model");
        assert_eq!(result["extraction_provenance"]["captured_at"], 300);
        assert_eq!(
            result["email_links"]["contacts"][0]["address"],
            "new@example.test"
        );
        assert!(!result.to_string().contains("old@example.test"));
    }

    #[test]
    fn refuses_page_contacts_when_the_latest_capture_reports_a_different_requisition() {
        let first = with_contact(
            observed(200, CURRENT, CURRENT, "203", 60_000),
            "old@example.test",
        );
        let latest = with_contact(
            observed(300, CURRENT, CURRENT, "204", 70_000),
            "other-role@example.test",
        );
        let result = project(
            &[first, latest],
            &saved_job(),
            Some("Contact saved@example.test."),
        )
        .unwrap();
        assert_eq!(result["posting_source_review"], "identity_conflict");
        assert_eq!(
            result["email_links"]["page_capture_review"],
            "identity_conflict"
        );
        let contacts = result["email_links"]["contacts"].as_array().unwrap();
        assert_eq!(contacts.len(), 1);
        assert_eq!(contacts[0]["address"], "saved@example.test");
        assert_eq!(contacts[0]["source"], "saved_listing");
    }

    #[test]
    fn a_newer_page_without_a_contact_inventory_does_not_restore_earlier_addresses() {
        let mut earlier = with_contact(
            observed(200, CURRENT, CURRENT, "203", 60_000),
            "old@example.test",
        );
        earlier["extraction_provenance"] = json!({"kind":"structured"});
        let latest = json!({"source_url":CURRENT,"captured_at":300});
        let result = project(&[earlier, latest], &saved_job(), None).unwrap();
        assert_eq!(result["extraction_provenance"]["captured_at"], 200);
        assert_eq!(result["extraction_provenance"]["superseded"], true);
        assert_eq!(result["email_links"]["status"], "unavailable");
        assert_eq!(result["email_links"]["page_capture_at"], 300);
        assert!(!result.to_string().contains("old@example.test"));
    }

    #[test]
    fn exact_undated_receipts_remain_available_and_historical_routes_are_held_for_review() {
        let current = with_contact(json!({"source_url":CURRENT}), "legacy@example.test");
        let result = project(&[current], &saved_job(), None).unwrap();
        assert_eq!(result["email_links"]["status"], "captured");
        assert_eq!(
            result["email_links"]["contacts"][0]["address"],
            "legacy@example.test"
        );
        assert!(result["email_links"]["page_capture_at"].is_null());

        for metadata in [
            json!({"source_url":"https://example.test/other"}),
            json!({}),
        ] {
            let historical = with_contact(metadata, "historical@example.test");
            let result = project(&[historical], &saved_job(), None).unwrap();
            assert_eq!(result["email_links"]["page_capture_review"], "historical");
            assert_eq!(result["email_links"]["status"], "unavailable");
            assert!(!result.to_string().contains("historical@example.test"));
        }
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

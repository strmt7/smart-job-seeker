//! Dashboard, listing and document reads from the active workspace.

use crate::http_server::Request;
use crate::request_error::RequestError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::{DiscoveryTarget, Workspace};

pub(crate) enum Route {
    State,
    ListingDescription,
    Document,
    Duplicates,
    EmailDraft,
}

impl Route {
    pub(crate) fn select(request: &Request) -> Option<Self> {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/state") => Some(Self::State),
            ("POST", "/api/listing-description") => Some(Self::ListingDescription),
            ("POST", "/api/documents/download") => Some(Self::Document),
            ("POST", "/api/duplicates/review-page") => Some(Self::Duplicates),
            ("POST", "/api/attempts/email-draft") => Some(Self::EmailDraft),
            _ => None,
        }
    }

    pub(crate) fn bind(self, ws: &Workspace, request: &Request) -> Result<Read, RequestError> {
        Ok(match self {
            Self::State => Read::State {
                sealing: ws.sealing_status(),
            },
            Self::ListingDescription => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                let content_hash = match body.get("content_hash") {
                    Some(Value::String(hash)) => Some(hash.clone()),
                    Some(Value::Null) => None,
                    _ => return Err("Missing listing content revision".into()),
                };
                Read::ListingDescription { job, content_hash }
            }
            Self::Document => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let id = body["id"].as_str().ok_or("missing document id")?;
                Read::Document { id: id.into() }
            }
            Self::Duplicates => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                let after = match body.get("after") {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(id)) if !id.trim().is_empty() && id != job.as_str() => {
                        id.clone()
                    }
                    _ => return Err("Invalid duplicate review cursor".into()),
                };
                Read::Duplicates { job, after }
            }
            Self::EmailDraft => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                let attempt = body["attempt_id"].as_str().ok_or("Missing attempt ID")?;
                if attempt.len() != 32 || !attempt.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err("Invalid email draft attempt".into());
                }
                Read::EmailDraft {
                    job,
                    attempt: attempt.to_owned(),
                }
            }
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Read {
    State {
        sealing: String,
    },
    ListingDescription {
        job: JobIdentityId,
        content_hash: Option<String>,
    },
    Document {
        id: String,
    },
    Duplicates {
        job: JobIdentityId,
        after: String,
    },
    EmailDraft {
        job: JobIdentityId,
        attempt: String,
    },
}

impl Read {
    pub(crate) fn reply(self, ws: &Workspace, stream: &mut impl Write) -> Result<(), RequestError> {
        match self {
            Self::State { sealing } => {
                let value = ws.read_snapshot(|workspace| project(workspace, sealing))?;
                crate::json_reply(stream, "200 OK", value);
            }
            Self::ListingDescription { job, content_hash } => {
                let value = ws.read_snapshot(|workspace| {
                    let saved = workspace.job(&job)?.ok_or("This listing is no longer saved")?;
                    if saved.content_hash != content_hash {
                        return Err(RequestError::from("The listing changed. Refresh saved jobs before reading it."));
                    }
                    let description = workspace.job_description(&job)?.unwrap_or_default();
                    let end = description.floor_char_boundary(description.len().min(30_000));
                    Ok(json!({"job_id":job,"description":&description[..end],"truncated":end<description.len()}))
                })?;
                crate::json_reply(stream, "200 OK", value);
            }
            Self::Document { id } => {
                let bytes = ws.document_content(&id)?.ok_or("document not found")?;
                crate::document_reply(stream, &bytes);
            }
            Self::Duplicates { job, after } => {
                let page = ws.read_snapshot(|workspace| {
                    if workspace.job(&job)?.is_none() {
                        return Err(RequestError::from("This listing is no longer saved"));
                    }
                    Ok(workspace.duplicate_review_page(&job, &after)?)
                })?;
                crate::json_reply(stream, "200 OK", json!(page));
            }
            Self::EmailDraft { job, attempt } => {
                if ws.job(&job)?.is_none() {
                    return Err("Job not found".into());
                }
                let root = crate::attempt_record::archive_root(ws)?;
                let bytes = crate::attempt_record::email_draft_at(root, &job, &attempt)?;
                crate::document_reply(stream, &bytes);
            }
        }
        Ok(())
    }
}

fn project(ws: &Workspace, sealing: String) -> Result<Value, RequestError> {
    let facts = ws.facts()?;
    let skills: Vec<String> = facts
        .iter()
        .filter(|fact| !fact.requires_review && !fact.text.trim().is_empty())
        .map(|fact| fact.text.clone())
        .collect();
    let stored_profile = ws.candidate_profile()?;
    let profile_revision =
        waypoint_domain::sha256_hex(stored_profile.as_deref().unwrap_or("").as_bytes());
    let profile: Value = match stored_profile {
        Some(content) => serde_json::from_str(&content).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    let constraints = crate::campaign_constraints(&profile)?;
    let observed_now = crate::now();
    let ranked = ws.ranked(&constraints, &skills, observed_now)?;
    let mut jobs = Vec::with_capacity(ranked.strict.len() + ranked.excluded.len());
    for row in ranked.strict {
        let basis = match_basis(&skills, row.description_available);
        let jobicy_check = waypoint_workspace::jobicy_status::supported(&row.job);
        let mut result = json!({
            "job":row.job,
            "score":(basis == "text_overlap").then_some(row.score),
            "matched":if basis == "text_overlap" { row.matched_skills } else { vec![] },
            "match_basis":basis,
            "remote_status":row.remote_status,
            "remote_location_matches":row.remote_location_matches,
            "observation":crate::listing_observation(&row.job, observed_now),
            "source_board":DiscoveryTarget::for_listing(&row.job),
            "unknown_constraints":row.unknown_constraints,
        });
        if jobicy_check {
            result["jobicy_status_supported"] = json!(true);
        }
        jobs.push(result);
    }
    for row in ranked.excluded {
        let basis = match_basis(&skills, row.description_available);
        let jobicy_check = waypoint_workspace::jobicy_status::supported(&row.job);
        let mut result = json!({
            "job":row.job,
            "score":(basis == "text_overlap").then_some(row.score),
            "matched":if basis == "text_overlap" { row.matched_skills } else { vec![] },
            "match_basis":basis,
            "remote_status":row.remote_status,
            "remote_location_matches":row.remote_location_matches,
            "observation":crate::listing_observation(&row.job, observed_now),
            "source_board":DiscoveryTarget::for_listing(&row.job),
            "unknown_constraints":row.unknown_constraints,
            "excluded_reasons":row.reasons,
        });
        if jobicy_check {
            result["jobicy_status_supported"] = json!(true);
        }
        jobs.push(result);
    }
    let routes = ws.job_application_routes()?;
    let visibility = ws.job_visibility_overrides()?;
    let jobicy = ws.jobicy_observations()?;
    for row in &mut jobs {
        let id = row["job"]["id"].as_str().ok_or("Saved job has no ID")?;
        let archive = visibility.get(id).copied();
        let route = routes.get(id);
        let observation = jobicy.get(id).copied();
        if let Some(route) = route {
            row["source_application_url"] = json!(route);
        }
        if let Some(observation) = observation {
            row["jobicy_status"] = json!(observation);
        }
        // Jobs with no visibility history use the implicit active revision zero.
        if let Some(archive) = archive {
            row["archived"] = json!(archive.archived);
            row["archive_revision"] = json!(archive.archive_revision);
        }
    }
    let facts: Vec<Value> = facts
        .iter()
        .map(|fact| json!({"id":fact.id,"text":fact.text,"requires_review":fact.requires_review}))
        .collect();
    let documents: Vec<Value> = ws.documents()?.iter().map(|doc| json!({
        "id":doc.id,"name":doc.name,"attachment_name":crate::attempt_record::attachment_filename(&doc.name),
        "size":doc.size,"created_at":doc.created_at,
    })).collect();
    let reviews: Vec<Value> = ws.manual_reviews()?.iter().map(|review| json!({
        "job_id":review.job_id,"reason":review.reason,"revision":review.revision,"reason_count":review.reason_count,
    })).collect();
    let (total, pending, bounded, missing_employer) = ws.duplicate_coverage_counts()?;
    Ok(json!({
        "jobs":jobs,
        "facts":facts,
        "documents":documents,
        "reviews":reviews,
        "duplicate_index_pending":ws.duplicate_index_pending()?,
        "duplicate_coverage":{"total":total,"pending":pending,"bounded":bounded,"missing_employer":missing_employer},
        "profile":profile,
        "profile_revision":profile_revision,
        "sealing":sealing,
    }))
}

fn match_basis(skills: &[String], description_available: bool) -> &'static str {
    if skills.is_empty() {
        "no_reviewed_qualifications"
    } else if !description_available {
        "no_description"
    } else {
        "text_overlap"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_job_visibility_preserves_the_saved_role_and_its_review_history() {
        let (_directory, mut ws, job, _) = crate::source_answer::tests::fixture();
        let preparation = crate::email_prepare::Preparation::admit(
            &ws,
            &json!({
                "id":job, "recipient":"hiring@example.invalid", "subject":"Fictional role",
                "message":"Fictional saved draft", "documents":[],
            }),
            false,
        )
        .unwrap();
        let draft = preparation.save(&ws).unwrap();
        let other = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/another","title":"Another role","employer":"Example"}),
            1,
        )
        .unwrap();
        let other = other["id"].as_str().unwrap();
        assert_eq!(
            ws.add_ai_duplicates(&job, &[(other.into(), "Fictional candidate match".into())])
                .unwrap(),
            1
        );

        let call = |ws: &mut Workspace, method: &str, path: &str, body: Value, status: &str| {
            let request = Request {
                method: method.into(),
                path: path.into(),
                filename: String::new(),
                body: serde_json::to_vec(&body).unwrap(),
            };
            let mut response = Vec::new();
            if let Err(error) = crate::serve_request(&mut response, request, ws, &mut None, None) {
                assert!(response.is_empty());
                error.reply(&mut response);
            }
            assert!(response.starts_with(format!("HTTP/1.1 {status}\r\n").as_bytes()));
            let split = response
                .windows(4)
                .position(|part| part == b"\r\n\r\n")
                .unwrap();
            response.split_off(split + 4)
        };
        let state = |ws: &mut Workspace| -> Value {
            serde_json::from_slice(&call(ws, "GET", "/api/state", Value::Null, "200 OK")).unwrap()
        };
        let attempts = |ws: &mut Workspace| -> Value {
            serde_json::from_slice(&call(
                ws,
                "POST",
                "/api/attempts/list",
                json!({"id":job}),
                "200 OK",
            ))
            .unwrap()
        };
        let duplicates = |ws: &mut Workspace| -> Value {
            serde_json::from_slice(&call(
                ws,
                "POST",
                "/api/duplicates/review-page",
                json!({"id":job}),
                "200 OK",
            ))
            .unwrap()
        };
        let visibility =
            |ws: &mut Workspace, archived: bool, revision: u64, status: &str| -> Value {
                serde_json::from_slice(&call(
                    ws,
                    "POST",
                    "/api/jobs/visibility",
                    json!({"id":job,"archived":archived,"archive_revision":revision}),
                    status,
                ))
                .unwrap()
            };
        let row = |state: &Value, id: &str| {
            state["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["job"]["id"] == id)
                .unwrap()
                .clone()
        };
        let observed_attempts = attempts(&mut ws);
        let attempt = observed_attempts["attempts"][0]["attempt_id"]
            .as_str()
            .unwrap();
        let pending_pairs = duplicates(&mut ws);
        assert_eq!(pending_pairs["pairs"].as_array().unwrap().len(), 1);
        let before = row(&state(&mut ws), job.as_str());
        assert!(before.get("archived").is_none());
        assert!(before.get("archive_revision").is_none());

        assert_eq!(
            visibility(&mut ws, true, 0, "200 OK"),
            json!({"archived":true,"archive_revision":1})
        );
        assert_eq!(
            visibility(&mut ws, true, 0, "409 Conflict")["error"],
            "Saved job visibility changed. Refresh saved jobs and try again."
        );
        assert_eq!(
            visibility(&mut ws, false, 1 << 53, "400 Bad Request")["error"],
            "Invalid archive revision"
        );
        let updated_state = state(&mut ws);
        let archived = row(&updated_state, job.as_str());
        assert_eq!(archived["archived"], true);
        assert_eq!(archived["archive_revision"], 1);
        assert_eq!(archived["job"], before["job"]);
        assert_eq!(
            archived["source_application_url"],
            before["source_application_url"]
        );
        assert!(row(&updated_state, other).get("archived").is_none());
        assert!(row(&updated_state, other).get("archive_revision").is_none());
        assert_eq!(attempts(&mut ws), observed_attempts);
        assert_eq!(duplicates(&mut ws), pending_pairs);
        assert_eq!(
            call(
                &mut ws,
                "POST",
                "/api/attempts/email-draft",
                json!({"id":job,"attempt_id":attempt}),
                "200 OK",
            ),
            draft.mime
        );

        assert_eq!(
            visibility(&mut ws, false, 1, "200 OK"),
            json!({"archived":false,"archive_revision":2})
        );
        let restored = row(&state(&mut ws), job.as_str());
        assert_eq!(restored["archived"], false);
        assert_eq!(restored["archive_revision"], 2);
        assert_eq!(restored["job"], before["job"]);
    }

    #[test]
    fn listing_description_reads_current_role_without_splitting_utf8() {
        let mut ws = Workspace::in_memory().unwrap();
        let result = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.test/role","title":"Engineer","employer":"Fixture"}),
            1,
        )
        .unwrap();
        let id = JobIdentityId::new(result["id"].as_str().unwrap()).unwrap();
        let saved = ws.job(&id).unwrap().unwrap();
        let current = Read::ListingDescription {
            job: id.clone(),
            content_hash: saved.content_hash.clone(),
        };
        let mut response = Vec::new();
        current.reply(&ws, &mut response).unwrap();
        let empty = String::from_utf8(response).unwrap();
        let empty: Value = serde_json::from_str(empty.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(empty["description"], "");
        assert_eq!(empty["truncated"], false);

        let prefix = "a".repeat(29_999);
        let body = format!("{prefix}é onward");
        let imported = waypoint_store::StoredJob {
            id: JobIdentityId::new("fixture-import").unwrap(),
            canonical_url: Some("https://example.test/imported".into()),
            ..saved
        };
        ws.import_manual_job(imported.clone(), Some(&body)).unwrap();
        let mut response = Vec::new();
        Read::ListingDescription {
            job: imported.id.clone(),
            content_hash: imported.content_hash,
        }
        .reply(&ws, &mut response)
        .unwrap();
        let response = String::from_utf8(response).unwrap();
        let value: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(value["job_id"], imported.id.as_str());
        assert_eq!(value["description"], prefix);
        assert_eq!(value["truncated"], true);

        for (job, reason) in [
            (id, "listing changed"),
            (JobIdentityId::new("missing").unwrap(), "no longer saved"),
        ] {
            let mut response = Vec::new();
            let error = Read::ListingDescription {
                job,
                content_hash: Some("older-revision".into()),
            }
            .reply(&ws, &mut response)
            .unwrap_err();
            assert!(String::from(error).contains(reason));
            assert!(response.is_empty());
        }
    }
}

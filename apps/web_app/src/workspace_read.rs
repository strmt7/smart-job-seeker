//! Dashboard and document reads from the active workspace.

use crate::http_server::Request;
use crate::request_error::RequestError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

pub(crate) enum Route {
    State,
    Document,
    Duplicates,
}

impl Route {
    pub(crate) fn select(request: &Request) -> Option<Self> {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/state") => Some(Self::State),
            ("POST", "/api/documents/download") => Some(Self::Document),
            ("POST", "/api/duplicates/review-page") => Some(Self::Duplicates),
            _ => None,
        }
    }

    pub(crate) fn bind(self, ws: &Workspace, request: &Request) -> Result<Read, RequestError> {
        Ok(match self {
            Self::State => Read::State {
                sealing: ws.sealing_status(),
            },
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
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Read {
    State { sealing: String },
    Document { id: String },
    Duplicates { job: JobIdentityId, after: String },
}

impl Read {
    pub(crate) fn reply(self, ws: &Workspace, stream: &mut impl Write) -> Result<(), RequestError> {
        match self {
            Self::State { sealing } => {
                let value = ws.read_snapshot(|workspace| project(workspace, sealing))?;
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
        jobs.push(json!({
            "job":row.job,
            "score":(basis == "text_overlap").then_some(row.score),
            "matched":if basis == "text_overlap" { row.matched_skills } else { vec![] },
            "match_basis":basis,
            "remote_status":row.remote_status,
            "observation":crate::listing_observation(&row.job, observed_now),
            "unknown_constraints":row.unknown_constraints,
        }));
    }
    for row in ranked.excluded {
        let basis = match_basis(&skills, row.description_available);
        jobs.push(json!({
            "job":row.job,
            "score":(basis == "text_overlap").then_some(row.score),
            "matched":if basis == "text_overlap" { row.matched_skills } else { vec![] },
            "match_basis":basis,
            "remote_status":row.remote_status,
            "observation":crate::listing_observation(&row.job, observed_now),
            "unknown_constraints":row.unknown_constraints,
            "excluded_reasons":row.reasons,
        }));
    }
    let routes = ws.job_application_routes()?;
    for row in &mut jobs {
        if let Some(route) = row["job"]["id"].as_str().and_then(|id| routes.get(id)) {
            row["source_application_url"] = json!(route);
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

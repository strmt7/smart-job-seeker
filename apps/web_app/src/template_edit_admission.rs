//! Compact identity of the exact reviewed template edit queue.
use crate::template_plan::BoundJobExcerpt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub(crate) const PREFIX: &str = "template-edit-";

/// Stable admission scope retained alongside the published edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Scope {
    pub(crate) request_digest: String,
    pub(crate) document_id: String,
    pub(crate) job_id: Option<String>,
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Computes the compact identity from the exact ordered reviewed queue in
/// `body`. Uses no workspace or model data; current source and job context
/// are checked separately before processing and publication.
///
/// # Errors
/// Rejects malformed changes, optional evidence or unreviewed input.
fn request_digest(body: &Value, document: &str, job: Option<&str>) -> Result<String, String> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Review the replacement before exporting".into());
    }
    let edits = match body.get("edits") {
        Some(items) => items.as_array().ok_or("Invalid changes")?.as_slice(),
        None => std::slice::from_ref(body),
    };
    if edits.is_empty() || edits.len() > 5 {
        return Err("Queue between one and five changes".into());
    }
    let mut ordered = Vec::with_capacity(edits.len());
    for edit in edits {
        let before = edit["before"].as_str().ok_or("Missing original text")?;
        let after = edit["after"].as_str().ok_or("Missing replacement text")?;
        if before.is_empty()
            || before.len() > 1000
            || after.len() > 4000
            || before.chars().chain(after.chars()).any(char::is_control)
        {
            return Err("Each change needs a single-line passage within the size limits".into());
        }
        let suggestion = edit
            .get("suggestion_digest")
            .map(|value| {
                value
                    .as_str()
                    .filter(|digest| valid_digest(digest))
                    .ok_or("Invalid suggestion context")
            })
            .transpose()?;
        let suggestion_job = edit
            .get("suggestion_job_id")
            .map(|value| value.as_str().ok_or("Invalid suggestion job identity"))
            .transpose()?;
        let evidence = edit
            .get("job_evidence")
            .map(|value| {
                serde_json::from_value::<BoundJobExcerpt>(value.clone())
                    .map_err(|_| "Invalid job excerpt for this suggestion")
            })
            .transpose()?;
        let excerpt = evidence.map(|item| {
            json!([
                item.excerpt.text,
                item.excerpt.start_byte,
                item.excerpt.listing_sha256,
                item.request_sha256,
                item.binding_sha256
            ])
        });
        ordered.push(json!([before, after, suggestion, suggestion_job, excerpt]));
    }
    Ok(waypoint_domain::sha256_hex(
        json!(["waypoint-template-edit-v1", document, job, true, ordered])
            .to_string()
            .as_bytes(),
    ))
}

/// Decodes the nonce's original request scope before source preparation.
/// Legacy requests without a browser nonce retain their old contract.
///
/// # Errors
/// Refuses a missing digest, changed queue, or malformed reviewed fields.
pub(crate) fn admission_scope(body: &Value, document: &str) -> Result<Option<Scope>, String> {
    if body.get("request_id").is_none() {
        return if body.get("request_digest").is_some() {
            Err("Missing template edit request ID".into())
        } else {
            Ok(None)
        };
    }
    let job = match body.get("job_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(job)) => Some(job.as_str()).filter(|job| !job.is_empty()),
        _ => return Err("Invalid template edit job identity".into()),
    };
    let supplied = body["request_digest"]
        .as_str()
        .filter(|digest| valid_digest(digest))
        .ok_or("Invalid or missing template edit request digest")?;
    let actual = request_digest(body, document, job)?;
    if actual != supplied {
        return Err("Template edit request digest does not match the reviewed queue".into());
    }
    Ok(Some(Scope {
        request_digest: actual,
        document_id: document.to_owned(),
        job_id: job.map(str::to_owned),
    }))
}

/// Reads the compact original digest from a stable status request.
pub(crate) fn status_scope<'a>(body: &'a Value, id: &str) -> Result<Option<&'a str>, String> {
    match body.get("request_digest") {
        None if !id.starts_with(PREFIX) => Ok(None),
        Some(Value::String(value)) if valid_digest(value) => Ok(Some(value)),
        _ => Err("Invalid or missing template edit request digest".into()),
    }
}

/// Checks the original scope before active or durable result collection.
pub(crate) fn check(
    id: &str,
    actual: Option<&Scope>,
    expected: Option<&str>,
) -> Result<(), String> {
    if actual.map(|scope| scope.request_digest.as_str()) != expected
        || id.starts_with(PREFIX) && actual.is_none()
    {
        return Err("Template edit does not match the original reviewed queue".into());
    }
    Ok(())
}

/// Adds stable source/job and digest metadata to a task result.
pub(crate) fn receipt(id: &str, scope: Option<&Scope>, mut result: Value) -> Value {
    if let Some(scope) = scope {
        result["task_id"] = json!(id);
        result["request_digest"] = json!(scope.request_digest);
        result["document_id"] = json!(scope.document_id);
        result["job_id"] = json!(scope.job_id);
    }
    result
}

/// Stable browser task IDs retain the original 32-hex-character archive suffix.
pub(crate) fn archive_id(task: &str) -> &str {
    task.strip_prefix("template-edit-b-").unwrap_or(task)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_reviewed_edit_digest_matches_browser_unicode_array() {
        let body = json!({"reviewed":true,"job_id":"job-😀","edits":[
            {"before":"Built \"π\" \\ tools","after":"München"},
            {"before":"Old","after":"","suggestion_digest":"a".repeat(64),"suggestion_job_id":"job-😀",
             "job_evidence":{"excerpt":{"text":"Role 😀","start_byte":42,"listing_sha256":"b".repeat(64)},"request_sha256":"c".repeat(64),"binding_sha256":"d".repeat(64)}}
        ]});
        let digest = request_digest(&body, "doc-Μ", Some("job-😀")).unwrap();
        assert_eq!(
            digest,
            "7304f9bb9520c768d92696ff3005fb5da7a03f08f2fdf40e890c6a583010639e"
        );
        let mut changed = body.clone();
        changed["edits"].as_array_mut().unwrap().reverse();
        assert_ne!(
            request_digest(&changed, "doc-Μ", Some("job-😀")).unwrap(),
            digest
        );
        assert_ne!(request_digest(&body, "doc-Μ", None).unwrap(), digest);
    }
}

//! Compact request identity for advisory template planning and passage work.
//! The existing current workspace input digests remain authoritative.
use crate::template_plan::BoundJobExcerpt;
use serde_json::{json, Value};

pub(crate) const PLAN_PREFIX: &str = "template-plan-";
pub(crate) const SUGGEST_PREFIX: &str = "template-suggest-";

/// Decodes an optional reviewed job excerpt before stable admission.
/// # Errors
/// Refuses malformed evidence rather than binding an ambiguous request.
pub(crate) fn evidence(body: &Value) -> Result<Option<BoundJobExcerpt>, String> {
    body.get("plan_evidence")
        .map(|value| {
            serde_json::from_value(value.clone())
                .map_err(|_| "Invalid template plan evidence".into())
        })
        .transpose()
}

/// Computes the ordered request digest from the original document, job,
/// optional literal passage and verified excerpt. No workspace or model is read.
pub(crate) fn digest(
    document: &str,
    job: &str,
    before: Option<&str>,
    evidence: Option<&BoundJobExcerpt>,
) -> String {
    let excerpt = evidence.map(|item| {
        json!([
            item.excerpt.text,
            item.excerpt.start_byte,
            item.excerpt.listing_sha256,
            item.request_sha256,
            item.binding_sha256
        ])
    });
    waypoint_domain::sha256_hex(
        json!([
            "waypoint-template-advice-v1",
            if before.is_some() {
                "suggestion"
            } else {
                "plan"
            },
            document,
            job,
            before,
            excerpt
        ])
        .to_string()
        .as_bytes(),
    )
}

/// Decodes the exact optional original digest for a template task.
/// # Errors
/// Refuses a missing or malformed stable request digest.
pub(crate) fn scope<'a>(body: &'a Value, id: &str) -> Result<Option<&'a str>, String> {
    let stable = id.starts_with(PLAN_PREFIX) || id.starts_with(SUGGEST_PREFIX);
    match body.get("request_digest") {
        None if !stable => Ok(None),
        Some(Value::String(value))
            if value.len() == 64
                && value
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) =>
        {
            Ok(Some(value))
        }
        _ => Err("Invalid or missing template request digest".into()),
    }
}

/// Verifies the original request scope before replay or collection.
pub(crate) fn check(actual: Option<&str>, expected: Option<&str>) -> Result<(), String> {
    if expected.is_some() && actual != expected {
        return Err("Template advice belongs to a different request".into());
    }
    Ok(())
}

/// Adds the task and exact admission digest to a stable reply.
pub(crate) fn receipt(id: &str, scope: Option<&str>, mut result: Value) -> Value {
    if let Some(digest) = scope {
        result["task_id"] = json!(id);
        result["request_digest"] = json!(digest);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_plan::JobExcerpt;

    #[test]
    fn ordered_template_digest_matches_the_browser_unicode_array() {
        let evidence = BoundJobExcerpt {
            excerpt: JobExcerpt {
                text: "Quoted role 😀".into(),
                start_byte: 42,
                listing_sha256: "a".repeat(64),
            },
            request_sha256: "b".repeat(64),
            binding_sha256: "c".repeat(64),
        };
        let value = digest(
            "doc-Μ",
            "job-😀",
            Some("Built \"π\" \\ tools"),
            Some(&evidence),
        );
        assert_eq!(
            value,
            "c613f54b0cf2e824119ec56a1f8c2a55caf74f1fe6a6981f753b02649d09f1eb"
        );
        assert_ne!(
            value,
            digest("doc-Μ", "job-😀", Some("Built \"π\" \\ tools"), None)
        );
        assert_ne!(value, digest("doc-Μ", "job-😀", None, None));
    }
}

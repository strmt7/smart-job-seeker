//! HTTP owner for search requests, saved batches and reviewed candidate selections.

use crate::request_error::RequestError;
use crate::{
    candidate_selection, form_admission_id, json_reply, random_id, search_plan_routes, web_search,
    web_search_batch,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::Workspace;

/// Handles a web-search POST to `path` with decoded JSON `body` and workspace
/// `ws`. Writes the task identity, progress, saved selection or cancellation
/// acknowledgement to `stream`. Returns `None` for unrelated routes.
///
/// # Errors
/// Returns an error for invalid inputs, a stale plan or selection, a search
/// task that cannot start or be found, or an unavailable workspace operation.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/web-search/batch-start" => start_batch(ws, body),
        "/api/web-search/batch-status" => batch_status(ws, body),
        "/api/web-search/batch-pending" => web_search_batch::pending_with_saved(ws),
        "/api/web-search/selection" => selection(ws, body),
        "/api/web-search/batch-cancel" => cancel_batch(body),
        "/api/web-search/start" => start_single(ws, body),
        "/api/web-search/pending" => web_search::pending_receipt().map_err(Into::into),
        "/api/web-search/status" => single_status(body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Creates a batch from the provider and phrases in `body`. When retrying
/// selected pages, only `ws` can supply prior successful results. The returned
/// task receipt includes whether progress can be recovered after restart.
fn start_batch(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    search_plan_routes::check_binding(ws, body)?;
    let provider = body["provider"].as_str().ok_or("missing provider")?;
    let prefer_fresh = freshness(body)?;
    let queries = body["queries"]
        .as_array()
        .ok_or("missing search phrases")?
        .iter()
        .map(|query| {
            query
                .as_str()
                .map(str::to_owned)
                .ok_or("Search phrases must be text")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if queries.is_empty() || queries.len() > 10 {
        return Err("Enter 1 to 10 search phrases".into());
    }
    let id = random_id()?;
    let pages = body
        .get("pages")
        .map_or(Some(1), Value::as_u64)
        .ok_or("Invalid page count")?;
    if !(1..=5).contains(&pages) {
        return Err("Choose 1 to 5 pages per search phrase".into());
    }
    let admission = if let Some(plan) = body.get("page_plan") {
        let pairs = selected_search_pages(plan, &queries, pages)?;
        let retry_source = body
            .get("retry_source_task")
            .filter(|value| !value.is_null())
            .map(|value| value.as_str().ok_or("Invalid previous search identity"))
            .transpose()?;
        let prior = retry_source
            .map(|source| web_search_batch::previous_successful_history(ws, source))
            .transpose()?
            .unwrap_or_default();
        web_search_batch::start_selected_with_freshness(
            Some(ws),
            id.clone(),
            provider.to_owned(),
            pairs,
            prior,
            prefer_fresh,
            retry_source,
        )?
    } else {
        web_search_batch::start_with_freshness(
            Some(ws),
            id.clone(),
            provider.to_owned(),
            queries,
            pages as u8,
            prefer_fresh,
        )?
    };
    Ok(admission.response(id))
}

/// Polls the task in `body`, returning progress after the caller's acknowledged
/// result count or a saved checkpoint from `ws` when the worker has closed.
fn batch_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = task_id(body)?;
    let acknowledged = body["acknowledged"].as_u64().unwrap_or(0);
    let acknowledged =
        usize::try_from(acknowledged).map_err(|_| "Invalid batch acknowledgement")?;
    web_search_batch::status(ws, id, acknowledged)
}

/// Loads a selection from `ws`, or saves the items in `body` at the caller's
/// expected revision. Returns the current revision and any requested items.
fn selection(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    match body["action"].as_str() {
        Some("load") => {
            let (revision, items) = candidate_selection::load(ws)?;
            Ok(json!({"revision":revision,"items":items}))
        }
        Some("save") => {
            let expected = body["revision"]
                .as_u64()
                .ok_or("Missing selection revision")?;
            let revision = candidate_selection::save(ws, expected, &body["items"])?;
            Ok(json!({"revision":revision}))
        }
        _ => Err("Invalid selection action".into()),
    }
}

/// Requests cancellation of the batch identified in `body` and acknowledges it.
fn cancel_batch(body: &Value) -> Result<Value, RequestError> {
    web_search_batch::cancel(task_id(body)?)?;
    Ok(json!({"ok":true}))
}

/// Decodes and normalizes a quick-search request without contacting a provider.
fn single_admission(body: &Value) -> Result<web_search::Admission, RequestError> {
    let provider = body["provider"].as_str().ok_or("missing provider")?;
    let query = body["query"].as_str().ok_or("missing query")?;
    let prefer_fresh = freshness(body)?;
    let plan = body
        .get("plan_digest")
        .filter(|value| !value.is_null())
        .map(|value| value.as_str().ok_or("Invalid search plan binding"))
        .transpose()?;
    Ok(web_search::Admission::new(
        provider,
        query,
        prefer_fresh,
        plan,
    )?)
}

/// Starts or replays a single provider query with its original plan attachment.
/// # Errors
/// Refuses changed admissions, stale new plans or unavailable workers.
fn start_single(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let stable = body.get("request_id").is_some();
    if !stable {
        search_plan_routes::check_binding(ws, body)?;
    }
    let admission = single_admission(body)?;
    let id = form_admission_id(
        body,
        web_search::ADMISSION_PREFIX,
        "Invalid web search request ID",
    )?;
    if stable {
        if let Some(result) = web_search::replay_admission(&id, &admission)? {
            return Ok(admission.scoped_result(&id, result));
        }
        search_plan_routes::check_binding(ws, body)?;
    }
    let result = web_search::start_with_freshness(Some(ws), id.clone(), admission.clone())?
        .response(id.clone());
    Ok(admission.scoped_result(&id, result))
}

/// Collects the exact original query scope before reading any result.
fn single_status(body: &Value) -> Result<Value, RequestError> {
    let id = task_id(body)?;
    let stable = id.starts_with(web_search::ADMISSION_PREFIX);
    let keys = ["provider", "query", "prefer_fresh", "plan_digest"];
    let has_scope = keys.iter().any(|key| body.get(*key).is_some());
    if !stable && !has_scope {
        return Ok(web_search::poll_scoped(id, None)?);
    }
    if keys.iter().any(|key| body.get(*key).is_none()) {
        return Err("Web search status requires its original query and provider".into());
    }
    let admission = single_admission(body)?;
    Ok(web_search::poll_scoped(id, Some(&admission))?)
}

/// Returns the task ID string in `body`, or a missing-field error.
fn task_id(body: &Value) -> Result<&str, RequestError> {
    body["task_id"]
        .as_str()
        .ok_or_else(|| "missing task id".into())
}

/// Reads the optional preference in `body`, defaulting to ordinary provider
/// order and reporting a request error for a present non-boolean value.
fn freshness(body: &Value) -> Result<bool, RequestError> {
    match body.get("prefer_fresh") {
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| "Invalid freshness preference".into()),
    }
}

/// Returns the ordered query/page pairs in `plan` within the reviewed `queries`
/// and the requested `pages` per phrase. Rejects unknown phrases and invalid bounds.
fn selected_search_pages(
    plan: &Value,
    queries: &[String],
    pages: u64,
) -> Result<Vec<(String, u8)>, String> {
    let plan = plan
        .as_array()
        .filter(|items| !items.is_empty() && items.len() <= 50)
        .ok_or("Invalid selected-page plan")?;
    plan.iter()
        .map(|item| {
            let query = item["query"]
                .as_str()
                .ok_or("Invalid selected-page query")?;
            if !queries.iter().any(|entered| entered.trim() == query) {
                return Err("Selected-page queries must match the reviewed search phrases".into());
            }
            let page = item["page"]
                .as_u64()
                .filter(|page| *page >= 1 && *page <= pages && *page <= 5)
                .ok_or("Invalid selected-page number")?;
            Ok((query.to_owned(), page as u8))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_search_pages_must_match_reviewed_queries_and_bounds() {
        let queries = vec!["first role".to_owned(), "second role".to_owned()];
        assert_eq!(
            selected_search_pages(&json!([{"query":"first role","page":2}]), &queries, 2).unwrap(),
            vec![("first role".to_owned(), 2)]
        );
        assert!(
            selected_search_pages(&json!([{"query":"other role","page":1}]), &queries, 2).is_err()
        );
        assert!(
            selected_search_pages(&json!([{"query":"first role","page":3}]), &queries, 2).is_err()
        );
        assert!(
            selected_search_pages(&json!([{"query":"first role","page":0}]), &queries, 2).is_err()
        );
        assert!(selected_search_pages(&json!([]), &queries, 2).is_err());
    }
}

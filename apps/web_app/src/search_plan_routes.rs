//! Search phrase planning, scope freshness and the plan's HTTP task lifecycle.

use crate::fit_input::profile_fit_instructions;
use crate::request_error::RequestError;
use crate::{json_reply, model_preferences, random_id, search_planner};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

/// The exact reviewed material used to generate or validate a search plan.
pub(crate) struct SearchPlanContext {
    pub(crate) facts: Vec<String>,
    pub(crate) instructions: String,
    pub(crate) digest: String,
    protected: Vec<String>,
    pub(crate) coverage: Option<Value>,
}

/// Captures the candidate profile and facts from `ws` in one SQLite snapshot.
/// When `include_coverage` is true, the returned coverage describes that same
/// snapshot. The binding digest also includes evidence omitted from the prompt.
///
/// # Errors
/// Returns an error if the profile or its constraints are invalid, or the
/// workspace cannot provide a consistent read.
pub(crate) fn read_context(
    ws: &Workspace,
    include_coverage: bool,
) -> Result<SearchPlanContext, RequestError> {
    let (facts, profile, facts_digest, coverage) = ws.read_snapshot(|ws| {
        let facts: Vec<String> = ws
            .reviewed_facts_bounded(20, 1000)?
            .into_iter()
            .map(|fact| fact.text)
            .collect();
        let profile: Value = match ws.candidate_profile()? {
            Some(text) => serde_json::from_str(&text).map_err(|_| "stored profile is invalid")?,
            None => json!({}),
        };
        let coverage = include_coverage
            .then(|| ws.reviewed_fact_coverage(1000))
            .transpose()?;
        Ok::<_, RequestError>((facts, profile, ws.active_facts_digest()?, coverage))
    })?;
    let full_instructions = profile_fit_instructions(&profile)?;
    let instructions: String = full_instructions.chars().take(2000).collect();
    let protected = search_planner::protected_identifiers(&profile);
    let digest = Sha256Digest::of(
        &json!({"facts":facts,"active_facts_digest":facts_digest,"instructions":instructions,"full_instructions":full_instructions,"protected":protected}).to_string(),
    );
    let coverage = coverage.map(|(total, oversized)| {
        let prompt_facts = search_planner::prompt_qualifications(&facts).len();
        json!({"reviewed_total":total,"included":facts.len(),"oversized":oversized,
            "prompt_facts":prompt_facts,"repeated":facts.len() - prompt_facts,
            "over_limit":total.saturating_sub(oversized).saturating_sub(facts.len()),
            "instructions_used_chars":instructions.chars().count(),"instructions_total_chars":full_instructions.chars().count()})
    });
    Ok(SearchPlanContext {
        facts,
        instructions,
        digest: digest.as_str().to_owned(),
        protected,
        coverage,
    })
}

/// Verifies the optional plan digest in `body` against the current `ws` inputs.
/// An absent or null digest allows a manually entered search.
///
/// # Errors
/// Returns an error for an invalid or superseded binding or an unavailable workspace read.
pub(crate) fn check_binding(ws: &Workspace, body: &Value) -> Result<(), RequestError> {
    let Some(value) = body.get("plan_digest").filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let digest = value.as_str().ok_or("Invalid search plan binding")?;
    if digest != read_context(ws, false)?.digest {
        return Err("Profile, qualifications or search instructions changed; generate new phrases or edit the search manually.".into());
    }
    Ok(())
}

/// Handles the search plan POST `path` with its decoded JSON `body` and `ws` inputs.
/// Returns `None` for unrelated routes. Writes the task identity, task status,
/// cancellation result or freshness check to `stream` for handled requests.
///
/// # Errors
/// Returns an error for invalid task inputs, unavailable workspace data, or a
/// planner task that cannot start or be found.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/search-plan/start" => start(ws),
        "/api/search-plan/pending" => search_planner::pending()
            .map(|task_id| json!({"task_id":task_id}))
            .map_err(Into::into),
        "/api/search-plan/status" => status(ws, body),
        "/api/search-plan/cancel" => cancel(body),
        "/api/search-plan/current" => current(ws, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Starts phrase generation from the saved evidence in `ws` and returns its task ID.
fn start(ws: &Workspace) -> Result<Value, RequestError> {
    let context = read_context(ws, false)?;
    if context.facts.is_empty() && context.instructions.trim().is_empty() {
        return Err("Add qualifications or search instructions first".into());
    }
    let model = model_preferences::ModelSelection::configured(ws)?;
    let id = random_id()?;
    search_planner::start(
        id.clone(),
        model,
        context.facts,
        context.instructions,
        context.digest,
        context.protected,
    )?;
    Ok(json!({"task_id":id}))
}

/// Reads the task in `body` and returns its current or terminal status.
/// A completed plan carries source coverage from `ws` when the inputs still
/// match. Changed inputs produce a terminal `stale` reply.
fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let mut result = search_planner::poll(id)?;
    if result["status"] == "complete" {
        let context = read_context(ws, true)?;
        if result["input_digest"].as_str() != Some(context.digest.as_str()) {
            return Ok(
                json!({"status":"stale","error":"Profile, qualifications or search instructions changed; generate new phrases."}),
            );
        }
        result["source_coverage"] = context
            .coverage
            .ok_or("Search plan source coverage is unavailable")?;
    }
    Ok(result)
}

/// Requests cancellation of the task in `body` and returns its current stop status.
fn cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    Ok(search_planner::cancel(id)?)
}

/// Reports whether the plan digest in `body` still matches the inputs in `ws`.
fn current(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let digest = body["input_digest"]
        .as_str()
        .ok_or("missing input digest")?;
    Ok(json!({"current":digest == read_context(ws, false)?.digest}))
}

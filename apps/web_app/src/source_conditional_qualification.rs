//! Script-free fictional application, replayed offline with no submission surface.
use super::{save_image, Case};
use crate::{
    form_preview::FormPreview,
    form_task::{prepare_mapping, ModelSource},
    ReviewSession,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use waypoint_applications::driver::{BrowserDriver, LiveForm};
use waypoint_applications::form_mapping::PacketValue;
use waypoint_browser::{rehearsal::RehearsalConfig, CdpDriver};
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

pub(super) const ENTRY: &str = "https://fixture.invalid/conditional.html";
const DESCRIPTION: &str = "Fictional opening for an engineer to maintain a library catalogue.";
const JOB: &str = "conditional-fixture";
const INSPECTION: &str = "fixture-inspection";

// A file origin cannot pass the navigation route's HTTPS policy. Supply a
// local response to the existing isolated replay transport. Never fetch it.
pub(super) fn configure_replay(config: &mut RehearsalConfig, dir: &Path) -> Result<(), String> {
    configure_frame_replay(config, dir, None)
}

/// Serve an optional second fictional document exclusively from the sealed replay.
pub(super) fn configure_frame_replay(
    config: &mut RehearsalConfig,
    dir: &Path,
    child: Option<(&str, &str)>,
) -> Result<(), String> {
    let entry = if config.entry == "conditional.html" {
        ENTRY
    } else {
        live_ui::ENTRY
    };
    let html =
        fs::read_to_string(config.content_root.join(&config.entry)).map_err(|e| e.to_string())?;
    let mut builder =
        waypoint_browser::rehearsal_capture::SnapshotBuilder::start(&dir.join("offline"), entry)?;
    for (url, html) in std::iter::once((entry, html.as_str())).chain(child) {
        let wire=format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}",html.len());
        let response = waypoint_net::read_asset_response(
            &mut std::io::Cursor::new(wire.into_bytes()),
            "GET",
            1024 * 1024,
        )
        .map_err(|e| e.to_string())?;
        builder.add(url, response)?;
    }
    let snapshot = builder.finish()?;
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    Ok(())
}

pub(super) const EMAIL: &str = "Your contact email address";
const COUNTRY: &str = "Country of your mailing address";
const CITY: &str = "City of residence";

/// A flat page has no ancestor section keys that would change the schema
/// on reload. Check the browser identity separately from schema equality.
pub(super) fn check_reload(
    driver: &mut CdpDriver,
    original: &LiveForm,
    folder: &Path,
) -> Result<(), String> {
    driver.bind_form_review();
    // Force a new document from the same sealed response before entry.
    // No answers are present, so the load cannot clear evidence of a write.
    if driver.current_url().map_err(|e| e.to_string())? != ENTRY
        || driver.inspect_current().map_err(|e| e.to_string())? != *original
        || driver.review_binding_changed()
    {
        return Err("Missing stable conditional document before reload".into());
    }
    let (width, height) = driver.page_dimensions().map_err(|e| e.to_string())?;
    let before = driver
        .screenshot_tile(0., 0., width, height)
        .map_err(|e| e.to_string())?;
    save_image(&folder.join("before-reload.png"), &before)?;
    let reloaded = driver.open(ENTRY).map_err(|e| e.to_string())?;
    let after = driver
        .screenshot_tile(0., 0., width, height)
        .map_err(|e| e.to_string())?;
    save_image(&folder.join("after-reload.png"), &after)?;
    if !driver.review_binding_changed() {
        return Err("The previous review survived document replacement".into());
    }
    if *original != reloaded
        || before != after
        || driver.current_url().map_err(|e| e.to_string())? != ENTRY
    {
        return Err("Reload changed the conditional form, its image or its URL".into());
    }
    driver.bind_form_review();
    Ok(())
}

pub(super) fn case() -> Case {
    Case {
        id: "conditional",
        html: r#"<style>select{font:22px Arial;width:520px;padding:10px}
            .locality{display:none}body:has(option[value=fi]:checked) .locality{display:block}</style>
            <label for="nation">Country of your mailing address</label>
            <select id="nation"><option value="">Choose a country</option>
            <option value="is">Iceland</option><option value="fi">Finland</option><option value="no">Norway</option></select>
            <div class="locality"><label for="town">City of residence</label><input id="town"></div>
            <label for="reply">Your contact email address</label><input id="reply">"#,
        expected: vec![
            (COUNTRY, "Finland"),
            (CITY, "Tampere"),
            (EMAIL, "sara+work@example.invalid"),
        ],
        matches: true,
        manual_allowed: false,
    }
}

fn capture(browser: &mut CdpDriver, folder: &Path, name: &str) -> Result<(), String> {
    let image = browser
        .screenshot_tile(0.0, 0.0, 900.0, 620.0)
        .map_err(|e| e.to_string())?;
    save_image(&folder.join(name), &image)
}

// Independently grade the entire proposal before each synthetic approval.
// The planner only receives the observed form and the fixture profile.
fn grade(
    preview: &FormPreview,
    runtime: &Value,
    expanded: bool,
    evidence: &mut Value,
) -> Result<(), String> {
    *evidence = json!({"runtime":runtime, "suggestions":preview.suggestions,
        "warnings":preview.manual_review,"schema":preview.schema});
    let mut expected = vec![
        ("#nation", "Finland"),
        ("#reply", "sara+work@example.invalid"),
    ];
    if expanded {
        expected.insert(1, ("#town", "Tampere"));
    }
    if runtime["engine"] != "Strata"
        || runtime["requests"][0]["task"] != "form_mapping"
        || runtime["stopped"] != true
        || runtime["invalid_completions"] != 0
        || preview.schema.fields.len() != expected.len()
        || preview.suggestions.len() != expected.len()
        || preview
            .suggestions
            .iter()
            .zip(expected)
            .any(|(m, (selector, value))| {
                m.field_selector != selector
                    || m.value != PacketValue::Text(value.into())
                    || preview.model_review_selectors.contains(selector)
            })
    {
        return Err(
            "The conditional form or its ordered mappings differed from the independent key".into(),
        );
    }
    Ok(())
}

// Invoke the application's route handlers without opening a network listener.
struct Review {
    ws: Workspace,
    session: Option<ReviewSession>,
    deadline: Instant,
}
impl Review {
    fn current(&mut self) -> Result<&mut ReviewSession, String> {
        self.session
            .as_mut()
            .ok_or_else(|| "Missing browser session".into())
    }
    fn post(&mut self, path: &str, body: &Value) -> Result<Value, String> {
        let mut bytes = Vec::new();
        let reply = match path {
            "/api/form/visual-focus"
            | "/api/form/visual-review-start"
            | "/api/form/visual-review-status" => crate::form_visual_routes::reply(
                &mut bytes,
                &self.ws,
                &mut self.session,
                path,
                body,
            ),
            "/api/form/session-status" => crate::form_inspection_routes::reply(
                &mut bytes,
                &mut self.ws,
                &mut self.session,
                path,
                body,
                None,
            ),
            "/api/form/history-value" => crate::history_advice_routes::reply(
                &mut bytes,
                &self.ws,
                &mut self.session,
                path,
                body,
            ),
            "/api/form/fill" => crate::form_fill_routes::reply(
                &mut bytes,
                &mut self.ws,
                &mut self.session,
                path,
                body,
            ),
            "/api/form/recapture-start" | "/api/form/recapture-status" => {
                crate::form_recapture_routes::reply(
                    &mut bytes,
                    &self.ws,
                    &mut self.session,
                    path,
                    body,
                )
            }
            "/api/form/rescan-start"
            | "/api/form/open-link-status"
            | "/api/form/navigation-cancel" => crate::form_navigation_routes::reply(
                &mut bytes,
                &self.ws,
                &mut self.session,
                path,
                body,
            ),
            _ => return Err("Unexpected qualification operation".into()),
        };
        if let Err(error) = reply.ok_or("Missing application route")? {
            error.reply(&mut bytes);
        }
        let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
        let (headers, payload) = text
            .split_once("\r\n\r\n")
            .ok_or("Malformed route response")?;
        let data: Value = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        if !headers.starts_with("HTTP/1.1 200 ") {
            return Err(format!(
                "{}: {}",
                data["code"].as_str().unwrap_or("error"),
                data["error"].as_str().unwrap_or("Missing error")
            ));
        }
        Ok(data)
    }
    fn task(&mut self, start: &str, status: &str) -> Result<Value, String> {
        let current = self.current()?;
        let job = current.job_id.clone();
        let body = if start == "/api/form/rescan-start" {
            json!({"session_id":current.id, "job_id":JOB, "after_addition":true})
        } else {
            json!({"session_id":current.id})
        };
        let started = self.post(start, &body)?;
        let task = started["task_id"].as_str().ok_or("Missing task ID")?;
        let has_marker = |ws: &Workspace| {
            ws.manual_review_reasons(&job)
                .map(|items| items.iter().any(|r| r.reason.ends_with(task)))
                .map_err(|e| e.to_string())
        };
        let registered = self.session.is_none() && has_marker(&self.ws)?;
        loop {
            let result = self.post(status, &started)?;
            if result["status"] != "running" {
                if result["status"] != "complete" {
                    return Err(format!("{start} failed: {}", result["error"]));
                }
                if !registered
                    || has_marker(&self.ws)?
                    || result["session_id"] != self.current()?.id
                {
                    return Err(format!(
                        "Task ownership or pending record failed for {start}"
                    ));
                }
                return Ok(result);
            }
            if Instant::now() >= self.deadline {
                return Err("Conditional review timed out".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn exercise(
        &mut self,
        folder: &Path,
        evidence: &mut Value,
    ) -> Result<Option<FormPreview>, String> {
        let initial = json!({"session_id":self.current()?.id,"reviewed":true,"job_id":JOB});
        let first = self.post("/api/form/fill", &initial);
        evidence["initial"]["stop"] = json!(first.as_ref().err());
        if !first.is_err_and(|e| e.starts_with("questions_added: ")) {
            return Err("The original review did not stop at the new field".into());
        }
        if !self
            .post(
                "/api/form/rescan-start",
                &json!({
                    "session_id":initial["session_id"],"job_id":"unrelated","after_addition":true
                }),
            )
            .is_err_and(|error| error.contains("No matching review"))
        {
            return Err("An unrelated job could request the new plan".into());
        }
        let current = self.current()?;
        if !current.fill_attempted || !current.filled || current.completed_selectors != ["#nation"]
        {
            return Err("Unexpected first batch actions".into());
        }
        let record = current
            .record
            .as_ref()
            .ok_or("Missing partial record")?
            .test_directory()
            .to_owned();
        capture(&mut current.driver, folder, "replanned.png")?;
        for selector in ["#town", "#reply"] {
            current
                .driver
                .verify_text_value(selector, "")
                .map_err(|e| e.to_string())?;
        }
        evidence["initial"]["pending_fields_blank"] = json!(true);
        let recapture = self.task("/api/form/recapture-start", "/api/form/recapture-status")?;
        evidence["recapture"] = recapture.clone();
        if recapture["page_verified"] != false
            || recapture["fields_checked"] != 1
            || [
                "captured",
                "fields_verified",
                "context_current",
                "event_saved",
                "manual_review_required",
            ]
            .iter()
            .any(|k| recapture[*k] != true)
        {
            return Err("Recapture lost partial evidence or accepted a changed layout".into());
        }
        if !self
            .post("/api/form/fill", &initial)
            .is_err_and(|e| e.contains("already been filled"))
        {
            return Err("The consumed review was reusable".into());
        }
        let attempt: Value = serde_json::from_slice(
            &fs::read(record.join("attempt.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        evidence["attempt_id"] = attempt["attempt_id"].clone();
        if std::env::var("WAYPOINT_CANCEL_RESCAN").as_deref() == Ok("1") {
            self.cancel_rescan(&initial, &record, evidence)?;
            evidence["passed"] = json!(true);
            return Ok(None);
        }
        let rescan = self.task("/api/form/rescan-start", "/api/form/open-link-status")?;
        let current = self.current()?;
        evidence["rescan_warnings"] = json!(current.preview.manual_review);
        if initial["session_id"] == current.id
            || !current.fill_attempted
            || current.filled
            || !current.completed_selectors.is_empty()
            || current.prior_sections.last().is_none_or(|s| {
                s.completed != ["#nation"] || s.inspection_id != initial["session_id"]
            })
        {
            return Err("Rescan lost the previous action or reused stale authority".into());
        }
        grade(
            &current.preview,
            &rescan["inference"],
            true,
            &mut evidence["replanned"],
        )?;
        let next = current.id.clone();
        if !self
            .post(
                "/api/form/rescan-start",
                &json!({
                    "session_id":next,"job_id":JOB,"after_addition":true
                }),
            )
            .is_err_and(|error| error.contains("No matching review"))
        {
            return Err("The new plan reused an earlier extension".into());
        }
        if !self
            .post("/api/form/fill", &initial)
            .is_err_and(|e| e.contains("does not match"))
            || !self
                .post("/api/form/fill", &json!({"session_id":next}))
                .is_err_and(|e| e.contains("Explicit review"))
        {
            return Err("Rescan did not require a separate current review".into());
        }
        let result = self.post(
            "/api/form/fill",
            &json!({"session_id":next,"reviewed":true,"job_id":JOB}),
        )?;
        let current = self.current()?;
        if result["filled"] != 3
            || result["entered"] != 2
            || result["already_matching"] != 1
            || result["non_read_request_observed"] != false
            || result["network_observation_unavailable"] != false
            || current
                .record
                .as_ref()
                .is_none_or(|r| r.test_directory() != record)
        {
            return Err("Unexpected rescan fill outcome".into());
        }
        let preview = current.preview.clone();
        evidence["archive"] = archive(&record, false)?;
        for (index, stage) in ["initial", "replanned"].iter().enumerate() {
            if evidence["archive"][index]["requested"] != evidence[*stage]["suggestions"] {
                return Err("The archived answers differ from the graded proposal".into());
            }
        }
        evidence["passed"] = json!(true);
        Ok(Some(preview))
    }

    fn cancel_rescan(
        &mut self,
        initial: &Value,
        record: &Path,
        evidence: &mut Value,
    ) -> Result<(), String> {
        use crate::strata_runtime::OBSERVED_MAPPING;
        if OBSERVED_MAPPING
            .lock()
            .unwrap()
            .take()
            .is_none_or(|dir| dir.exists())
        {
            return Err("Initial mapping cleanup was not confirmed".into());
        }
        let job = self.current()?.job_id.clone();
        let started = self.post(
            "/api/form/rescan-start",
            &json!({"session_id":initial["session_id"],"job_id":JOB,"after_addition":true}),
        )?;
        let id = started["task_id"].as_str().ok_or("Missing rescan task")?;
        let marker = crate::form_links::pending_reason(id);
        let pending = |ws: &Workspace| {
            ws.manual_review_reasons(&job)
                .map(|items| items.iter().any(|r| r.reason == marker))
                .map_err(|e| e.to_string())
        };
        if self.session.is_some()
            || !pending(&self.ws)?
            || self
                .post(
                    "/api/form/navigation-cancel",
                    &json!({"task_id":"wrong-task"}),
                )
                .is_ok()
        {
            return Err("Rescan ownership check failed".into());
        }
        let status = "/api/form/open-link-status";
        let stop = "/api/form/navigation-cancel";
        let scratch = loop {
            let dir = OBSERVED_MAPPING.lock().unwrap().clone();
            if let Some(dir) =
                dir.filter(|dir| dir.join("model-runtime/generation.started").is_file())
            {
                break dir;
            }
            if Instant::now() >= self.deadline {
                return Err("Rescan generation did not start in time".into());
            }
            let result = self.post(status, &started)?;
            if result["status"] != "running" {
                return Err(format!(
                    "Rescan ended before the first observed token: {}",
                    result["error"]
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let session_status = "/api/form/session-status";
        let before = self.post(session_status, &json!({}))?;
        let running = self.post(status, &started)?;
        if before["navigation"]["task"] != id
            || before["navigation"]["job"] != job.as_str()
            || before["navigation"]["stopping"] != false
            || running["status"] != "running"
            || running["stopping"] != false
        {
            return Err("The workspace did not identify the active rescan".into());
        }
        let timer = Instant::now();
        let requested = self.post(stop, &started)?;
        let repeated = self.post(stop, &started)?;
        let stopping = self.post(session_status, &json!({}))?;
        if requested["status"] != "stopping"
            || !matches!(repeated["status"].as_str(), Some("finished" | "stopping"))
            || stopping["navigation"]["task"] != id
            || stopping["navigation"]["job"] != job.as_str()
            || stopping["navigation"]["stopping"] != true
            || !pending(&self.ws)?
        {
            return Err("Cancellation lost the registered rescan".into());
        }
        let result = loop {
            let result = self.post(status, &started)?;
            if result["status"] != "running" {
                break result;
            }
            if result["stopping"] != true {
                return Err("The pending review lost its stop state".into());
            }
            if Instant::now() >= self.deadline {
                return Err("Rescan did not settle".into());
            }
            std::thread::sleep(Duration::from_millis(30));
        };
        let events = fs::read_to_string(record.join("events.jsonl")).map_err(|e| e.to_string())?;
        let event: Value =
            serde_json::from_str(events.lines().last().ok_or("No cancellation evidence")?)
                .map_err(|e| e.to_string())?;
        let settled_ms = timer.elapsed().as_millis();
        let after = self.post(session_status, &json!({}))?;
        evidence["cancellation"] = json!({
            "first_token": true, "settlement_ms": settled_ms,
            "result": result, "scratch_removed": !scratch.exists(), "browser_closed": event["browser_closed"],
            "observed_non_read_requests": event["observed_non_read_requests"],
            "workspace": {
                "before": before, "running": running, "requested": requested, "repeated": repeated,
                "stopping": stopping, "after": after,
            }
        });
        if result["status"] != "failed"
            || after["active"] != false
            || after["navigation"] != Value::Null
            || result["error"] != "Form inspection was stopped"
            || scratch.exists()
            || event["type"] != "review_interrupted"
            || event["browser_closed"] != true
            || event["completed_fields"] != 1
            || event["observed_non_read_requests"] != 0
            || pending(&self.ws)?
            || self.session.is_some()
            || crate::form_links::busy()
            || self.post(status, &started)? != result
            || self.post(stop, &started)?["status"] != "finished"
            || self.post("/api/form/fill", initial).is_ok()
        {
            return Err("Cancellation or its retained result was incomplete".into());
        }
        evidence["archive"] = archive(record, true)?;
        if evidence["archive"][0]["requested"] != evidence["initial"]["suggestions"] {
            return Err("Archived interrupted answers do not match the first plan".into());
        }
        Ok(())
    }
}

fn recorded_batches(dir: &Path) -> Result<Vec<Value>, String> {
    let events = fs::read_to_string(dir.join("events.jsonl")).map_err(|e| e.to_string())?;
    let mut batches = Vec::new();
    for line in events.lines() {
        let event: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if !matches!(
            event["type"].as_str(),
            Some("fill_incomplete" | "fill_commands_verified")
        ) {
            continue;
        }
        let mut files = Vec::new();
        for key in ["answer_file", "outcome_file"] {
            let relative = event[key].as_str().ok_or("Missing archive evidence")?;
            let path = dir.join(relative);
            if path.parent() != Some(dir.join("answers").as_path()) {
                return Err("Unexpected answer path".into());
            }
            let file: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            files.push(file);
        }
        if files[0]["type"] != "fields_requested"
            || files[1]["type"] != event["type"]
            || files[1]["completed_commands"] != event["completed_commands"]
            || files[1]["answer_file"] != event["answer_file"]
        {
            return Err("Archive files disagree with the event log".into());
        }
        batches.push(json!({"type":event["type"],"requested":files[0]["answers"],"completed":files[1]["completed_commands"]}));
    }
    Ok(batches)
}

fn archive(dir: &Path, partial: bool) -> Result<Value, String> {
    let batches = recorded_batches(dir)?;
    if batches.len() != if partial { 1 } else { 2 }
        || batches[0]["type"] != "fill_incomplete"
        || batches[0]["completed"][0]["selector"] != "#nation"
        || (!partial
            && (batches[1]["type"] != "fill_commands_verified"
                || batches[1]["completed"][0]["already_matching"] != true))
    {
        return Err("Partial and completed outcomes were not preserved".into());
    }
    for (index, batch) in batches.iter().enumerate() {
        let actions = batch["completed"]
            .as_array()
            .ok_or("Missing recorded actions")?;
        if actions.len() != [1, 3][index]
            || actions.iter().any(|a| a["verified"] != true)
            || batch["requested"]
                .as_array()
                .is_none_or(|a| a.len() != index + 2)
        {
            return Err("Wrong archived action counts or verification".into());
        }
    }
    Ok(json!(batches))
}

pub(super) fn run(
    owner: &mut Option<CdpDriver>,
    url: &str,
    entry: LiveForm,
    folder: &Path,
    evidence: &mut Value,
    deadline: Instant,
) -> Result<Option<FormPreview>, String> {
    *evidence = json!({"passed":false});
    if url != ENTRY {
        return Err("Conditional qualification requires the exact offline replay".into());
    }
    let (ws, id) = fictional_workspace(&folder.with_file_name("workspace"), JOB, url)?;
    let profile = json!({"country":"Finland","city":"Tampere","email":"sara+work@example.invalid"});
    ws.save_candidate_profile(&profile.to_string())
        .map_err(|e| e.to_string())?;
    capture(owner.as_mut().unwrap(), folder, "initial.png")?;
    let planned = prepare_mapping(
        ModelSource::Native(None),
        entry,
        &profile,
        &[],
        &Default::default(),
    )?;
    grade(
        &planned.preview,
        &planned.inference.ok_or("Missing initial inference")?,
        false,
        &mut evidence["initial"],
    )?;
    let inspection = INSPECTION;
    let revision = crate::form_task::begin_pending(&ws, &id, inspection, crate::now())?;
    let session = session(
        owner.take().unwrap(),
        planned.preview,
        id,
        url,
        &profile,
        revision,
        deadline,
    );
    let mut review = Review {
        ws,
        session: Some(session),
        deadline,
    };
    let result = review.exercise(folder, evidence);
    *owner = review.session.map(|session| session.driver);
    result
}

fn fictional_workspace(
    directory: &Path,
    job: &str,
    url: &str,
) -> Result<(Workspace, JobIdentityId), String> {
    let mut ws = Workspace::open(directory).map_err(|e| e.to_string())?;
    let id = JobIdentityId::new(job).unwrap();
    ws.import_manual_job(
        waypoint_store::StoredJob {
            id: id.clone(),
            title: "Fictional opening".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.into()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        },
        Some(DESCRIPTION),
    )
    .map_err(|e| e.to_string())?;
    ws.index_next_duplicate_job("").map_err(|e| e.to_string())?;
    crate::require_duplicate_index_ready(&ws)?;
    Ok((ws, id))
}

fn session(
    mut driver: CdpDriver,
    preview: FormPreview,
    id: JobIdentityId,
    url: &str,
    profile: &Value,
    revision: i64,
    deadline: Instant,
) -> ReviewSession {
    driver.bind_form_review();
    ReviewSession {
        id: "fixture-session".into(),
        job_id: id,
        inspection_task_id: INSPECTION.into(),
        navigation_task_id: None,
        rescan: None,
        inspection_pending_revision: revision,
        experience_revisions: vec![],
        url: url.into(),
        listing_binding: None,
        profile_digest: Sha256Digest::of(&profile.to_string()),
        preview,
        driver,
        created: Instant::now(),
        ttl: deadline.saturating_duration_since(Instant::now()),
        filled: false,
        fill_attempted: false,
        completed_selectors: vec![],
        prior_sections: vec![],
        prior_sections_omitted: false,
        selected_choices: vec![],
        answer_drafts: Default::default(),
        visible: false,
        staged_files: vec![],
        attachments: vec![],
        pending_choice_visual: None,
        last_visual_freshness_key: None,
        record: None,
    }
}

#[path = "source_career_redraw.rs"]
mod career_redraw;
#[path = "source_closeup_qualification.rs"]
pub(super) mod closeups;
#[path = "source_embedded_review.rs"]
mod embedded_review;
#[path = "source_live_review_ui.rs"]
pub(super) mod live_ui;
#[path = "source_progressive_qualification.rs"]
pub(super) mod progressive;

// Run in a second test process after the entire first process tree has exited.
// Read through the same archive contract as the workspace after restarting.
// Simulate a later correction in memory. The original workspace and immutable
// attempt files must still resolve to their original evidence afterwards.
fn check_saved_career(ws: &Workspace, root: &Path, job: &JobIdentityId, ui: &Value) {
    let (_, attempt) = ui["attempt"].as_str().unwrap().rsplit_once('-').unwrap();
    let answers = ui["history_answers"].as_array().unwrap();
    assert_eq!(answers.len(), 5);
    let year = answers
        .iter()
        .find(|row| row["history_source"]["component"] == "start_year")
        .unwrap();
    let entry = year["history_source"]["entry_id"].as_str().unwrap();
    let verify = |history: &Value, corrected: bool| {
        assert_eq!(history["unreadable"], 0);
        assert_eq!(history["truncated"], false);
        let rows = history["items"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        let request = &rows[1]["data"];
        assert_eq!(request["type"], "fields_requested");
        let fields = request["fields"].as_array().unwrap();
        assert_eq!(
            fields
                .iter()
                .filter(|row| row.get("source_career_history").is_some())
                .count(),
            answers.len()
        );
        let mut affected = 0;
        for answer in answers {
            let row = fields
                .iter()
                .find(|r| r["selector"] == answer["selector"])
                .unwrap();
            assert_eq!(row["value"]["text"], answer["value"]);
            let source = &row["source_career_history"];
            for key in ["entry_id", "component", "source_sha256", "review_sha256"] {
                assert_eq!(source[key], answer["history_source"][key]);
            }
            let expected = if corrected && source["entry_id"] == entry {
                affected += 1;
                "entry_changed_or_unchecked"
            } else {
                "entry_unchanged"
            };
            assert_eq!(source["current_entry_status"], expected);
        }
        assert_eq!(affected, if corrected { 2 } else { 0 });
    };
    let original = crate::attempt_record::answer_history(ws, job, attempt, 0).unwrap();
    verify(&original, false);
    let mut profile: Value =
        serde_json::from_str(&ws.candidate_profile().unwrap().unwrap()).unwrap();
    let mut saved: Value =
        serde_json::from_str(profile["career_history"].as_str().unwrap()).unwrap();
    let role = saved["employment"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == entry)
        .unwrap();
    role["start_date"] = json!("2021-05");
    profile["career_history"] = json!(saved.to_string());
    let (corrected, revision) =
        crate::attempt_record::answer_history_at(root, job, attempt, 0, || {
            Ok(Some(profile.to_string()))
        })
        .unwrap();
    assert!(revision.is_some());
    verify(&corrected, true);
    assert_eq!(
        crate::attempt_record::answer_history(ws, job, attempt, 0).unwrap(),
        original
    );
    println!(
        "Reopened five career answers. A changed record affected two links and preserved three."
    );
}

// The retained inspection reason represents a session that ended without the
// normal close action. No browser, profile state or model is reconstructed.
#[test]
#[ignore = "requires a completed private conditional or rendered contact workflow"]
fn reopen_conditional_review_archive() {
    use crate::attempt_record;
    assert_eq!(
        std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref(),
        Ok("1")
    );
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let native = std::path::PathBuf::from(std::env::var_os("WAYPOINT_CONDITIONAL_REOPEN").unwrap())
        .canonicalize()
        .unwrap();
    assert_eq!(native.parent(), Some(target.as_path()));
    assert!(native
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("rendered-form-vision-native-"));
    let root = native.join("workspace");
    for path in [&root, &root.join("jobs.sqlite3")] {
        assert!(!crate::recorded_preview::linked(
            &fs::symlink_metadata(path).unwrap()
        ));
    }
    let bytes = fs::read(native.join("results.private.json")).unwrap();
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_CONDITIONAL_DIGEST").unwrap()
    );
    let report: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(report["complete"], true);
    assert_eq!(report["mapping"]["passed"], true);
    if std::env::var("WAYPOINT_LIVE_REVIEW_UI").as_deref() == Ok("1") {
        let job = JobIdentityId::new("grouped-ui").unwrap();
        let ws = Workspace::open(&root).unwrap();
        let saved = ws.job(&job).unwrap().unwrap();
        assert_eq!(report["ui"]["rendered"]["switched"], true);
        let other = JobIdentityId::new(live_ui::OTHER).unwrap();
        let untouched = ws.job(&other).unwrap().unwrap();
        assert_eq!(untouched.canonical_url.as_deref(), Some(live_ui::OTHER_URL));
        assert_eq!(untouched.state, ApplicationState::Shortlisted);
        assert!(ws.manual_review_reasons(&other).unwrap().is_empty());
        assert_eq!(saved.canonical_url.as_deref(), Some(live_ui::ENTRY));
        assert_eq!(saved.state, ApplicationState::Shortlisted);
        let pending = ws.manual_review_reasons(&job).unwrap();
        let inspection = report["ui"]["inspection"].as_str().unwrap();
        let revision = report["ui"]["revision"].as_i64().unwrap();
        assert_eq!(inspection.len(), 32);
        assert!(pending
            .iter()
            .any(|r| r.reason == crate::form_task::pending_reason(inspection)
                && r.revision == revision));
        assert_eq!(report["ui"]["context_checked"], true);
        assert_eq!(
            report["ui"]["listing_refused"] == true,
            live_ui::stale_listing()
        );
        let expected = if live_ui::stale_listing() {
            live_ui::UPDATED
        } else {
            DESCRIPTION
        };
        assert_eq!(ws.job_description(&job).unwrap().as_deref(), Some(expected));
        let changed = report["ui"]["swapped"] == true;
        assert_eq!(changed, live_ui::change_requested());
        assert_eq!(
            report["ui"]["control_replaced"] == true,
            live_ui::replace_control()
        );
        assert_eq!(
            pending
                .iter()
                .any(|r| r.reason == "Form changed during visual review"),
            changed
        );
        assert_eq!(report["ui"]["rendered"]["settled"], true);
        assert_eq!(
            report["ui"]["career_refused"] == true,
            live_ui::replace_career_row()
        );
        if live_ui::during_history() {
            assert_eq!(report["ui"]["during_generation"], true);
            assert_eq!(report["ui"]["rendered"]["filled"], 0);
            let ui = &report["ui"];
            let task = ui["rescan"].as_str().unwrap();
            assert_ne!(task, inspection);
            assert_eq!(ui["wrong_stop_refused"], true);
            assert!(!pending
                .iter()
                .any(|r| r.reason == crate::form_links::pending_reason(task)));
            let (_, attempt) = ui["attempt"].as_str().unwrap().rsplit_once('-').unwrap();
            let history = attempt_record::answer_history(&ws, &job, attempt, 0).unwrap();
            assert_eq!(history["unreadable"], 0);
            let rows = history["items"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            assert!(rows
                .iter()
                .all(|row| row["data"]["type"] == "fields_inspected"));
        } else if live_ui::replace_career_row() {
            assert!(pending
                .iter()
                .any(|r| r.reason == "Application needs manual review"));
        } else if live_ui::career() {
            check_saved_career(&ws, &root, &job, &report["ui"]);
        }
        if live_ui::addition() {
            let ui = &report["ui"];
            let rescan = ui["rescan"].as_str().unwrap();
            assert_ne!(rescan, inspection);
            assert_eq!(ui["wrong_stop_refused"], true);
            assert!(!pending
                .iter()
                .any(|r| r.reason == crate::form_links::pending_reason(rescan)));
            assert!(pending
                .iter()
                .any(|r| r.reason == "Application needs manual review"));
            assert_eq!(
                pending.iter().any(|r| r.reason
                    == "Application navigation stopped; review the application manually"),
                live_ui::stop_rescan()
            );
            assert_eq!(ui["stop_verified"] == true, live_ui::stop_rescan());
            let (_, attempt) = ui["attempt"].as_str().unwrap().rsplit_once('-').unwrap();
            let history = attempt_record::answer_history(&ws, &job, attempt, 0).unwrap();
            assert_eq!(history["unreadable"], 0);
            let kinds: Vec<_> = history["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["data"]["type"].as_str().unwrap())
                .collect();
            let mut expected = vec!["fields_inspected", "fields_requested", "fill_incomplete"];
            if !live_ui::stop_rescan() {
                let redraw = super::redraw::terminal_stage();
                if super::redraw::recover() {
                    let rejected = ui["recovery"]["task"].as_str().unwrap();
                    assert_ne!(rejected, rescan);
                    assert!(!pending
                        .iter()
                        .any(|r| r.reason == crate::form_links::pending_reason(rejected)));
                    expected.push("fields_inspected");
                }
                if live_ui::progressive() && redraw != Some(1) {
                    let middle = ui["middle_rescan"].as_str().unwrap();
                    assert_ne!(middle, inspection);
                    assert_ne!(middle, rescan);
                    assert!(!pending
                        .iter()
                        .any(|r| r.reason == crate::form_links::pending_reason(middle)));
                    expected.extend(["fields_inspected", "fields_requested", "fill_incomplete"]);
                }
                expected.push("fields_inspected");
                if let Some(step) = redraw {
                    assert_eq!(ui["invalidated"]["step"], step);
                } else {
                    expected.extend(["fields_requested", "fill_commands_verified"]);
                }
            }
            assert_eq!(kinds, expected);
            let images = attempt_record::screenshot_index(&root, &job, attempt, 0).unwrap();
            assert_eq!(images["unreadable"], 0);
            let names = images["items"].as_array().unwrap();
            assert!(names.len() >= 3);
            for name in names {
                attempt_record::screenshot_image(&root, &job, attempt, name.as_str().unwrap())
                    .unwrap();
            }
            assert_eq!(
                attempt_record::review_summary(&root, &job, attempt).unwrap()["submission_status"],
                "not_assessed"
            );
            println!(
                "Reopened rendered rescan: {} answers, {} screenshots",
                kinds.len(),
                names.len()
            );
        }
        let stopped = live_ui::stop_closeups();
        assert_eq!(
            pending
                .iter()
                .any(|r| r.reason == crate::form_visual_routes::STOP_REASON),
            stopped
        );
        if live_ui::exit_closeup() {
            let ui = &report["ui"];
            assert_eq!(ui["worker_exit_verified"], true);
            assert!(pending
                .iter()
                .any(|r| r.reason == crate::visual_review::VISUAL_FAILURE_REASON));
            let id = ui["admitted_detail"].as_str().unwrap();
            assert!(!pending
                .iter()
                .any(|r| r.reason == crate::visual_review::pending_reason(id)));
            let (_, attempt) = ui["attempt"].as_str().unwrap().rsplit_once('-').unwrap();
            let images = attempt_record::screenshot_index(&root, &job, attempt, 0).unwrap();
            let interrupted: Vec<_> = images["contexts"]
                .as_object()
                .unwrap()
                .values()
                .filter(|context| context["visual_task_id"] == id)
                .collect();
            assert_eq!(interrupted.len(), 1);
            assert!(interrupted[0]["visual_followup"].is_null());
            assert_ne!(interrupted[0]["followup_stop_requested"], true);
        }
        if stopped {
            let folder = report["ui"]["attempt"].as_str().unwrap();
            let (_, attempt) = folder.rsplit_once('-').unwrap();
            let images = attempt_record::screenshot_index(&root, &job, attempt, 0).unwrap();
            let marked: Vec<_> = images["contexts"]
                .as_object()
                .unwrap()
                .values()
                .filter(|context| context["followup_stop_requested"] == true)
                .collect();
            assert_eq!(marked.len(), 1);
            assert_eq!(marked[0]["visual_task_id"], report["ui"]["stop_task"]);
            assert_eq!(marked[0]["visual_followup"]["status"], "same");
        }
        return;
    }
    let attempt = report["mapping"]["attempt_id"].as_str().unwrap();
    let job = JobIdentityId::new(JOB).unwrap();
    let ws = Workspace::open(&root).unwrap();
    let saved = ws.job(&job).unwrap().unwrap();
    assert_eq!(saved.canonical_url.as_deref(), Some(ENTRY));
    assert_eq!(saved.state, ApplicationState::Shortlisted);
    let pending = ws.manual_review_reasons(&job).unwrap();
    for reason in [
        crate::form_task::pending_reason(INSPECTION),
        "Application needs manual review".into(),
    ] {
        assert!(pending.iter().any(|r| r.reason == reason));
    }
    let dir = attempt_record::attempt_directory(&ws, &job, attempt).unwrap();
    let read = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
    };
    assert_eq!(read("attempt.json")["status"], "manual_review");
    let original = read("original-job.json");
    assert_eq!(original["description"], DESCRIPTION);
    assert_eq!(original["source_url"], ENTRY);
    let cancelled = std::env::var("WAYPOINT_CANCEL_RESCAN").as_deref() == Ok("1");
    assert_eq!(cancelled, report["mapping"]["cancellation"].is_object());
    if cancelled {
        assert!(
            pending
                .iter()
                .any(|r| r.reason
                    == "Application navigation stopped; review the application manually")
        );
        assert!(!pending
            .iter()
            .any(|r| r.reason.starts_with("Application navigation pending:")));
    }
    let progressive = progressive::enabled();
    let batches = if progressive {
        json!(recorded_batches(&dir).unwrap())
    } else {
        archive(&dir, cancelled).unwrap()
    };
    assert_eq!(batches, report["mapping"]["archive"]);
    let history = attempt_record::answer_history(&ws, &job, attempt, 0).unwrap();
    assert_eq!(history["unreadable"], 0);
    let kinds: Vec<_> = history["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["data"]["type"].as_str().unwrap())
        .collect();
    let expected = [
        "fields_requested",
        "fill_incomplete",
        "fields_inspected",
        "fields_requested",
        "fill_commands_verified",
    ];
    if progressive {
        assert_eq!(kinds, [&expected[..3], &expected].concat());
        assert!(!pending
            .iter()
            .any(|r| r.reason.starts_with("Application navigation pending:")));
    } else {
        assert_eq!(kinds, &expected[..if cancelled { 2 } else { 5 }]);
    }
    let screenshots = attempt_record::screenshot_index(&root, &job, attempt, 0).unwrap();
    assert_eq!(screenshots["unreadable"], 0);
    let names = screenshots["items"].as_array().unwrap();
    assert!(names.len() >= 3);
    for name in names {
        attempt_record::screenshot_image(&root, &job, attempt, name.as_str().unwrap()).unwrap();
    }
    let summary = attempt_record::review_summary(&root, &job, attempt).unwrap();
    assert_eq!(summary["submission_status"], "not_assessed");
    println!(
        "Reopened conditional archive: {} answers, {} screenshots",
        kinds.len(),
        names.len()
    );
}

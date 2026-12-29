//! Drive the production HTTP parser, request dispatcher and response writer.
//! Allow one isolated inspection among two saved fictional jobs.
//! No request can create another browser, contact an employer or deliver a packet.
use super::{
    change_requested, swap_and_check, CdpDriver, ContactTruth, Review, FILL, FOCUS, START, STATUS,
    STOP,
};
use crate::source_vision_qualification::redraw;
use crate::{
    form_inspection_routes::Fixture,
    http_server::{Request, Response},
};
use serde_json::{json, Value};
use std::path::Path;
use waypoint_applications::driver::BrowserDriver;

const INSPECT: &str = "/api/form/inspect-start";
const POLL: &str = "/api/form/inspect-status";
const RESCAN: &str = "/api/form/rescan-start";
const PROGRESS: &str = "/api/form/open-link-status";
const CANCEL: &str = "/api/form/navigation-cancel";
const HISTORY: &str = "/api/form/history-advice-start";
const HISTORY_STATUS: &str = "/api/form/history-advice-status";
const CONTEXT: &str = "/api/form/review-context";
const JOB: &str = "grouped-ui";

fn workspace_read(request: &Request) -> bool {
    let path = request.path.as_str();
    match request.method.as_str() {
        "GET" => {
            crate::public_asset(path).is_some()
                || matches!(
                    path,
                    "/api/state"
                        | "/api/state?encoding=gzip"
                        | "/api/state?encoding=gzip&evidence=shared"
                        | "/api/tool-status"
                        | "/api/native-model-preferences"
                        | "/api/model-status"
                        | "/api/runtime-start/active"
                        | "/api/model-install/active"
                )
        }
        "POST" => matches!(
            path,
            "/api/form/session-status"
                | "/api/form/recapture-pending"
                | "/api/letter/export-pending"
                | "/api/search-plan/pending"
                | "/api/discover/pending"
                | "/api/gmail/status"
                | "/api/storage/status"
                | "/api/documents/convert-pdf-pending"
                | "/api/web-search/selection"
                | "/api/web-search/pending"
                | "/api/web-search/batch-pending"
                | "/api/application-check/pending"
                | "/api/listing-inspect/pending"
                | "/api/documents/edit-template-pending"
                | "/api/draft/pending"
                | "/api/jobs/review-list"
                | "/api/preparation/status"
                | "/api/tools-setup/pending"
                | "/api/pdf-setup/pending"
                | "/api/pdf-probe/pending"
                | "/api/fit/batch"
                | "/api/listing-description"
                | "/api/jobs/selected"
        ),
        _ => false,
    }
}

#[test]
fn workspace_reads_never_admit_entry_or_delivery() {
    let read = |method: &str, path: &str| {
        workspace_read(&Request {
            method: method.into(),
            path: path.into(),
            filename: String::new(),
            body: Vec::new(),
        })
    };
    assert!(read("GET", "/api/state?encoding=gzip&evidence=shared"));
    assert!(read("POST", "/api/form/session-status"));
    for path in [
        INSPECT,
        POLL,
        CONTEXT,
        FILL,
        START,
        FOCUS,
        STATUS,
        "/api/form/close",
        "/api/form/inspect-start?x",
        "/api/email/send",
        "/api/form/submit",
        "/api/state?unknown",
    ] {
        assert!(!read("GET", path));
        assert!(!read("POST", path));
    }
}

pub(super) struct Journey<'a> {
    review: &'a mut Review,
    key: &'a ContactTruth<'a>,
    ui: &'a mut Value,
    owner: &'a mut Option<CdpDriver>,
    folder: &'a Path,
    filled: bool,
    stage: usize,
    expanded: Option<ContactTruth<'static>>,
    generation: Option<std::path::PathBuf>,
}

impl<'a> Journey<'a> {
    pub(super) fn new(
        review: &'a mut Review,
        key: &'a ContactTruth<'a>,
        ui: &'a mut Value,
        owner: &'a mut Option<CdpDriver>,
        folder: &'a Path,
    ) -> Self {
        Self {
            review,
            key,
            ui,
            owner,
            folder,
            filled: false,
            stage: 0,
            expanded: None,
            generation: None,
        }
    }

    pub(super) fn dispatch(
        &mut self,
        request: Request,
        mut response: Response,
    ) -> Result<Response, String> {
        let path = request.path.clone();
        let read = workspace_read(&request);
        let fixture = if read {
            None
        } else {
            if request.method != "POST" {
                return Err(format!("Unexpected request {path}"));
            }
            let body: Value = serde_json::from_slice(&request.body).map_err(|e| e.to_string())?;
            self.authorize(&path, &body)?
        };
        let result = crate::serve_request(
            &mut response,
            request,
            &mut self.review.ws,
            &mut self.review.session,
            fixture,
        );
        if path == FILL && self.stage < super::transitions() {
            match result {
                Err(error @ crate::request_error::RequestError::QuestionsAdded(_)) => {
                    let current = self.review.current()?;
                    if !current.filled
                        || !current.fill_attempted
                        || current.completed_selectors != super::partial_edits(self.stage)
                        || !current.driver.has_review_extension()
                    {
                        return Err("First approval did not stop at the new question".into());
                    }
                    super::verify_partial(&mut current.driver, self.stage)?;
                    self.ui[if self.stage == 0 {
                        "initial_edits"
                    } else {
                        "middle_edits"
                    }] = json!(current.completed_selectors);
                    error.reply(&mut response);
                    return Ok(response);
                }
                Err(error) => return Err(format!("Missing added questions signal: {error}")),
                Ok(()) => return Err("First approval continued past a new question".into()),
            }
        }
        if path == FILL && super::replace_career_row() {
            match result {
                Err(error @ crate::request_error::RequestError::FormChanged(_)) => {
                    error.reply(&mut response);
                    self.ui["career_refused"] = json!(true);
                    return Ok(response);
                }
                _ => return Err("Expected refusal of a replaced employment row".into()),
            }
        }
        if path == FILL && super::stale_listing() {
            match result {
                Err(error @ crate::request_error::RequestError::ListingChanged) => {
                    error.reply(&mut response);
                    self.ui["listing_refused"] = json!(true);
                    return Ok(response);
                }
                _ => return Err("Expected a changed-listing refusal".into()),
            }
        }
        result.map_err(|e| format!("{path}: {e}"))?;
        if read {
            return Ok(response);
        }
        let bytes = response.finish();
        let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
        let (headers, payload) = text.split_once("\r\n\r\n").ok_or("Malformed HTTP reply")?;
        if !headers.starts_with("HTTP/1.1 200 ") {
            return Err(format!("Request failed {path}"));
        }
        let reply: Value = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        self.observe(&path, reply)?;
        Response::from_worker_reply(bytes).ok_or_else(|| "Invalid workspace response frame".into())
    }

    /// Probe the real selection gate on the isolated, script-free form.
    fn reject_implicit_selection(&mut self, body: &Value) -> Result<(), String> {
        let mut implicit = body.clone();
        implicit.as_object_mut().unwrap().remove("selectors");
        let mut output = Vec::new();
        let refusal = crate::form_fill_routes::reply(
            &mut output,
            &mut self.review.ws,
            &mut self.review.session,
            FILL,
            &implicit,
        )
        .ok_or("Missing handler")?;
        if !matches!(refusal,Err(crate::request_error::RequestError::Message(reason))
            if reason == "Select the fields to fill after inspecting the page again.")
            || !output.is_empty()
        {
            return Err("A recovered plan accepted implicit selection".into());
        }
        self.ui["implicit_selection_refused"] = json!(true);
        Ok(())
    }

    fn authorize(&mut self, path: &str, body: &Value) -> Result<Option<Fixture>, String> {
        if self.ui["swapped"] == true && path != STATUS {
            return Err("Workspace continued after reassignment".into());
        }
        if path == INSPECT
            && body["id"] == JOB
            && body["visible"] == false
            && body["require_no_session"] == true
            && body["source_application"].is_null()
            && self.review.session.is_none()
        {
            let driver = self.owner.take().ok_or("Repeated browser launch")?;
            return Ok(Some(Fixture::Replay(Box::new(driver))));
        }
        if path == POLL
            && self.review.session.is_none()
            && self.ui["inspection"].is_string()
            && body["task_id"] == self.ui["inspection"]
        {
            return Ok(None);
        }
        if (super::addition() || super::during_history()) && matches!(path, PROGRESS | CANCEL) {
            if self.review.session.is_some()
                || !self.ui["rescan"].is_string()
                || body["task_id"] != self.ui["rescan"]
                || (path == CANCEL
                    && (!super::stop_rescan()
                        || self.generation.is_none()
                        || self.ui["cancel_requested"] == true))
            {
                return Err("Unexpected task or stop before generation".into());
            }
            return Ok(None);
        }
        let current = self.review.current()?;
        if body["session_id"] != current.id || current.job_id.as_str() != JOB || current.visible {
            return Err("Unexpected review session".into());
        }
        match path {
            RESCAN if super::during_history() => {
                if self.ui["career_refused"] != true
                    || self.ui["context_checked"] != true
                    || !self.ui["rescan"].is_null()
                    || body != &json!({"session_id":current.id})
                    || current.preview.review_mode()
                        != crate::form_preview::ReviewMode::InspectAgain
                    || !current.driver.review_binding_changed()
                    || current.filled
                    || current.fill_attempted
                    || !current.completed_selectors.is_empty()
                {
                    return Err(
                        "Expected one explicit reinspection after career invalidation".into(),
                    );
                }
                for &(selector, _, _) in &self.key.applicant {
                    current
                        .driver
                        .verify_text_value(selector, "")
                        .map_err(|e| e.to_string())?;
                }
                self.key.verify_untouched(&mut current.driver)?;
            }
            RESCAN if redraw::recover() && self.ui["invalidated"].is_object() => {
                if self.stage != 1
                    || self.filled
                    || body.get("after_addition").is_some()
                    || current.preview.review_mode()
                        != crate::form_preview::ReviewMode::InspectAgain
                    || self.ui["context_checked"] != true
                    || self.ui["recovery"].is_object()
                {
                    return Err("Expected one explicit reinspection of a retired proposal".into());
                }
                redraw::verify_remaining(current, 1)?;
            }
            RESCAN
                if self.stage < super::transitions()
                    && self.filled
                    && self.ui[if self.stage == 0 {
                        "initial_edits"
                    } else {
                        "middle_edits"
                    }]
                    .is_array()
                    && body["job_id"] == JOB
                    && body["after_addition"] == true =>
            {
                super::verify_partial(&mut current.driver, self.stage)?;
                if super::stop_rescan()
                    && crate::strata_runtime::OBSERVED_MAPPING
                        .lock()
                        .unwrap()
                        .take()
                        .is_none_or(|path| !matches!(path.try_exists(), Ok(false)))
                {
                    return Err("Initial mapper did not drain before rescan".into());
                }
            }
            HISTORY
                if super::career()
                    && !self.filled
                    && self.ui["context_checked"] == true
                    && self.ui["history_task"].is_null()
                    && body["entry_id"] == "all" =>
            {
                let expected: Vec<_> = self.key.applicant.iter().skip(1).map(|row| row.0).collect();
                if body["selectors"] != json!(expected) {
                    return Err(
                        "Career request did not select exactly the blank history fields".into(),
                    );
                }
            }
            HISTORY_STATUS
                if super::career()
                    && !self.filled
                    && self.ui["history_task"].is_string()
                    && body["task_id"] == self.ui["history_task"] => {}
            CONTEXT if body["job_id"] == JOB && !self.filled => {}
            FILL if !self.filled
                && body["job_id"] == JOB
                && self.ui["context_checked"] == true
                && body["reviewed"] == true =>
            {
                if super::during_history() {
                    return Err("Unexpected fill request during history replacement".into());
                }
                if super::career() {
                    if self.ui["history_rechecked"] != true {
                        return Err("Missing history review before entry".into());
                    }
                    self.ui["history_answers"] = body["answers"].clone();
                }
                let (prepared, _) = crate::prepare_reviewed_fill(&current.preview, body)?;
                let key = self.expanded.as_ref().unwrap_or(self.key);
                let mut selected = key.applicant.clone();
                if self.stage > 0 && self.stage < super::transitions() {
                    let new_fields = super::partial_edits(self.stage);
                    selected.retain(|(selector, _, _)| new_fields.contains(selector));
                }
                if prepared.suggestions.len() != selected.len()
                    || !selected.iter().all(|&(selector, _, value)| {
                        prepared.suggestions.iter().any(|m| {
                            m.field_selector == selector
                                && crate::visual_review::expected_value(&m.value).as_deref()
                                    == Some(value)
                        })
                    })
                {
                    return Err("Workspace selection differs from the frozen applicant".into());
                }
                // Exercise the real handler with a valid session and both a missing
                // and a different job. The isolated browser has no delivery surface.
                let id = current.job_id.clone();
                for wrong in [None, Some(super::OTHER)] {
                    let mut probe = body.clone();
                    if let Some(other) = wrong {
                        probe["job_id"] = json!(other);
                    } else {
                        probe.as_object_mut().unwrap().remove("job_id");
                    }
                    let mut output = Vec::new();
                    let refusal = crate::form_fill_routes::reply(
                        &mut output,
                        &mut self.review.ws,
                        &mut self.review.session,
                        FILL,
                        &probe,
                    )
                    .ok_or("Missing fill handler")?;
                    let session = self.review.current()?;
                    if !matches!(refusal, Err(crate::request_error::RequestError::Message(reason))
                        if reason == "Form session does not match the selected job")
                        || !output.is_empty()
                        || session.filled
                        || session.fill_attempted != self.expanded.is_some()
                        || !session.completed_selectors.is_empty()
                    {
                        return Err("Wrong job reached entry".into());
                    }
                }
                if redraw::recover() && self.stage == 1 {
                    self.reject_implicit_selection(body)?;
                    redraw::verify_remaining(self.review.current()?, 1)?;
                }
                self.ui["rejected_job_bindings"] = json!(2 * (self.stage + 1));
                if super::replace_career_row() {
                    let digest = swap_and_check(
                        &mut self.review.current()?.driver,
                        self.key,
                        false,
                        self.folder,
                    )?;
                    self.ui["career_viewport_hash"] = json!(digest);
                }
                if super::stale_listing() {
                    let updated = self
                        .review
                        .ws
                        .replace_reviewed_description(
                            &id,
                            Some(super::super::DESCRIPTION),
                            super::UPDATED,
                            &crate::now().to_string(),
                        )
                        .map_err(|e| e.to_string())?;
                    if !matches!(updated, waypoint_store::ReviewedDescriptionResult::Updated) {
                        return Err("Fictional listing did not change".into());
                    }
                }
                self.filled = true;
            }
            START | FOCUS | STATUS if self.stage < super::transitions() => {
                return Err("Automatic verification started on stale answers".into());
            }
            START | FOCUS if super::exit_closeup() && self.ui["admitted_detail"].is_string() => {
                return Err("Unexpected visual retry after worker exit".into());
            }
            START if super::exit_closeup() && body["target_selector"].is_string() => {
                if !self.filled
                    || body["target_selector"] != self.key.applicant[0].0
                    || self.ui["captures"].as_array().map(Vec::len) != Some(1)
                {
                    return Err("Unexpected interruption target".into());
                }
                crate::strata_runtime::exit_test::arm()?;
            }
            STOP if super::stop_closeups()
                && self.ui["captures"]
                    .as_array()
                    .is_some_and(|rows| rows.len() == 1)
                && self.ui["stop_task"].is_null()
                && self.ui["running_detail"].is_string()
                && body["task_id"] == self.ui["running_detail"]
                && body["job_id"] == JOB
                && body["target_selector"] == self.key.applicant[0].0 => {}
            START | FOCUS
                if self.filled && !super::stale_listing() && self.ui["stop_task"].is_null() => {}
            STATUS if self.filled && !super::stale_listing() => {}
            _ => return Err(format!("Unexpected operation {path}")),
        }
        Ok(None)
    }

    fn observe(&mut self, path: &str, reply: Value) -> Result<(), String> {
        if super::during_history() && path == CONTEXT && self.ui["expanded_session"].is_string() {
            self.reject_implicit_selection(&json!({
                "job_id":JOB, "session_id":self.ui["expanded_session"], "reviewed":true, "answers":[]
            }))?;
        }
        let ui = &mut self.ui;
        match path {
            RESCAN => {
                let task = reply["task_id"].as_str().ok_or("Missing rescan")?;
                if self.review.session.is_some()
                    || task == ui["inspection"]
                    || self
                        .review
                        .post(CANCEL, &json!({"task_id":ui["inspection"]}))
                        .is_ok()
                {
                    return Err("An unrelated stop reached the new inspection".into());
                }
                ui["wrong_stop_refused"] = json!(true);
                if redraw::recover() && ui["invalidated"].is_object() {
                    let mut old = ui["invalidated"].take();
                    old["session"] = ui["expanded_session"].take();
                    old["image"] = ui["expanded_image"].take();
                    old["task"] = ui["rescan"].take();
                    ui["recovery"] = old;
                    self.stage = 0;
                    self.expanded = None;
                }
                if self.stage > 0 {
                    if ui["rescan"] == task {
                        return Err("Reused rescan task".into());
                    }
                    ui["middle_rescan"] = ui["rescan"].take();
                    ui["middle_mapping"] = ui["expanded_mapping"].take();
                    ui["middle_image"] = ui["expanded_image"].take();
                    ui["middle_session"] = ui["expanded_session"].take();
                }
                ui["rescan"] = json!(task);
                return Ok(());
            }
            CANCEL => {
                if reply["status"] != "stopping" {
                    return Err("Stop was not acknowledged during generation".into());
                }
                ui["cancel_requested"] = json!(true);
                return Ok(());
            }
            PROGRESS if reply["status"] == "running" => {
                if super::stop_rescan() && self.generation.is_none() {
                    let dir = crate::strata_runtime::OBSERVED_MAPPING
                        .lock()
                        .unwrap()
                        .clone();
                    if let Some(dir) =
                        dir.filter(|p| p.join("model-runtime/generation.started").is_file())
                    {
                        self.generation = Some(dir);
                        std::fs::write(self.folder.join("rescan.started"), b"1")
                            .map_err(|e| e.to_string())?;
                    }
                }
                return Ok(());
            }
            PROGRESS if super::stop_rescan() => {
                let root = self.generation.as_ref().ok_or("No observed generation")?;
                if reply["status"] != "failed"
                    || reply["error"] != "Form inspection was stopped"
                    || !matches!(root.try_exists(), Ok(false))
                    || self.review.session.is_some()
                    || ui["cancel_requested"] != true
                {
                    return Err("Incomplete stop or retained worker state".into());
                }
                let events = self
                    .folder
                    .parent()
                    .unwrap()
                    .join("workspace/application-records")
                    .join(ui["attempt"].as_str().unwrap())
                    .join("events.jsonl");
                let log = std::fs::read_to_string(events).map_err(|e| e.to_string())?;
                let event: Value = serde_json::from_str(log.lines().last().ok_or("No stop event")?)
                    .map_err(|e| e.to_string())?;
                if event["type"] != "review_interrupted"
                    || event["browser_closed"] != true
                    || event["observed_non_read_requests"] != 0
                    || event["completed_fields"] != 1
                {
                    return Err("Stop lacks confirmed browser closure".into());
                }
                ui["scratch_removed"] = json!(true);
                ui["interruption"] = event;
                return Ok(());
            }
            PROGRESS if super::during_history() => {
                let current = self.review.current()?;
                if reply["status"] != "complete"
                    || reply["requires_selection"] != true
                    || !current.requires_field_selection()
                    || current.id == ui["session"]
                    || current.navigation_task_id.as_deref() != ui["rescan"].as_str()
                    || reply["session_id"] != current.id
                    || current.inspection_task_id != ui["inspection"]
                    || current.job_id.as_str() != JOB
                    || current.url != super::ENTRY
                    || current.visible
                    || current.listing_binding.is_none()
                    || current.driver.review_binding_changed()
                    || !current.prior_sections.is_empty()
                    || current.preview.review_mode() != crate::form_preview::ReviewMode::Active
                {
                    return Err("Reinspection did not renew the career review".into());
                }
                if !ui["history"].is_null() || !ui["history_answers"].is_null() {
                    return Err("Stale history present before fresh request".into());
                }
                ui["retired_history_task"] = ui["history_task"].take();
                ui["expanded_session"] = json!(current.id);
                ui["expanded_image"] = json!(waypoint_domain::Sha256Digest::of(
                    reply["screenshot"]
                        .as_str()
                        .ok_or("Missing career reinspection image")?
                )
                .as_str());
                ui["inference"] = reply["inference"].clone();
                ui["context_checked"] = json!(false);
            }
            PROGRESS => {
                let current = self.review.current()?;
                if reply["status"] != "complete"
                    || current.id == ui["session"]
                    || current.id == ui["middle_session"]
                    || current.navigation_task_id.as_deref() != ui["rescan"].as_str()
                    || reply["session_id"] != current.id
                    || current.inspection_task_id != ui["inspection"]
                    || !current.fill_attempted
                    || current.filled
                    || !current.completed_selectors.is_empty()
                    || current.prior_sections.last().is_none_or(|section| {
                        section.completed != super::partial_edits(self.stage)
                            || section.inspection_id
                                != ui[if self.stage == 0 {
                                    "session"
                                } else {
                                    "middle_session"
                                }]
                    })
                {
                    return Err("Missing fresh session or retained first answer".into());
                }
                let recovering = ui["recovery"].is_object() && self.stage == 0;
                if reply["requires_selection"] != recovering
                    || ui["recovery"]["session"] == current.id
                {
                    return Err("Reinspection selection or session was not renewed".into());
                }
                if !recovering && redraw::stage() == Some(self.stage + 1) {
                    let pending = redraw::receipt().ok_or("Missing pre-publication proposal")?;
                    if reply["review_mode"] != "inspect_again"
                        || reply["suggestions"] != json!([])
                        || !reply["inference"].is_null()
                        || reply["links"] != json!([])
                        || reply["other_links"] != json!([])
                        || reply["other_links_available"] != false
                        || !current.preview.suggestions.is_empty()
                    {
                        return Err("Outdated review still offered actions".into());
                    }
                    redraw::verify_remaining(current, self.stage + 1)?;
                    ui["invalidated"] = pending;
                } else {
                    super::verify_partial(&mut current.driver, self.stage)?;
                }
                ui["expanded_session"] = json!(current.id);
                ui["expanded_image"] = json!(waypoint_domain::Sha256Digest::of(
                    reply["screenshot"]
                        .as_str()
                        .ok_or("Missing expanded image")?
                )
                .as_str());
                ui["inference"] = reply["inference"].clone();
                self.stage += 1;
                self.expanded = Some(super::stage_truth(self.stage));
                self.filled = false;
                ui["context_checked"] = json!(false);
            }
            INSPECT => {
                ui["inspection"] = reply["task_id"].clone();
                return Ok(());
            }
            POLL if reply["status"] == "running" => return Ok(()),
            POLL if reply["status"] == "complete" => {
                let current = self.review.current()?;
                if current.job_id.as_str() != JOB
                    || current.inspection_task_id != ui["inspection"]
                    || current.visible
                    || current.url != super::ENTRY
                    || current.listing_binding.is_none()
                    || reply["session_id"] != current.id
                    || reply["screenshot"].as_str().is_none_or(str::is_empty)
                {
                    return Err("Inspection did not bind the selected job and browser".into());
                }
                ui["inference"] = reply["inference"].clone();
                ui["inspection_image"] = json!(waypoint_domain::Sha256Digest::of(
                    reply["screenshot"]
                        .as_str()
                        .ok_or("Missing inspection screenshot")?
                )
                .as_str());
                ui["revision"] = json!(current.inspection_pending_revision);
                ui["attempt"] = json!(current
                    .record
                    .as_ref()
                    .and_then(|r| r.test_directory().file_name())
                    .and_then(|v| v.to_str())
                    .ok_or("Missing inspection archive")?);
                ui["session"] = json!(current.id);
            }
            POLL => return Err(format!("Inspection failed: {}", reply["error"])),
            HISTORY => {
                if ui["retired_history_task"].is_string()
                    && reply["task_id"] == ui["retired_history_task"]
                {
                    return Err("History task reused across inspections".into());
                }
                ui["history_task"] = reply["task_id"].clone();
            }
            HISTORY_STATUS if super::during_history() && ui["expanded_session"].is_null() => {
                if reply["task_id"] != ui["history_task"] || !reply["advice"].is_null() {
                    return Err("Unexpected advice after employment row replacement".into());
                }
                if reply["status"] == "running" {
                    if self.generation.is_none() {
                        let dir = crate::strata_runtime::OBSERVED_MAPPING
                            .lock()
                            .unwrap()
                            .clone();
                        if let Some(root) =
                            dir.filter(|p| p.join("model-runtime/generation.started").is_file())
                        {
                            let digest = swap_and_check(
                                &mut self.review.current()?.driver,
                                self.key,
                                false,
                                self.folder,
                            )?;
                            let runtime = root.join("model-runtime");
                            if !runtime
                                .join("generation.started")
                                .try_exists()
                                .map_err(|e| e.to_string())?
                                || runtime
                                    .join("generation.finished")
                                    .try_exists()
                                    .map_err(|e| e.to_string())?
                            {
                                return Err("Missed the first generation window".into());
                            }
                            ui["during_generation"] = json!(true);
                            ui["career_viewport_hash"] = json!(digest);
                            self.generation = Some(root);
                        }
                    }
                    return Ok(());
                }
                if reply["status"] != "failed"
                    || reply["inspect_again"] != true
                    || self
                        .generation
                        .as_ref()
                        .is_none_or(|p| !matches!(p.try_exists(), Ok(false)))
                {
                    return Err("Missing history refusal or worker teardown".into());
                }
                ui["career_refused"] = json!(true);
                ui["rejected_job_bindings"] = json!(0);
            }
            HISTORY_STATUS if reply["status"] == "running" => return Ok(()),
            HISTORY_STATUS => {
                if reply["status"] != "complete" || reply["task_id"] != ui["history_task"] {
                    return Err(format!("History request failed: {}", reply["error"]));
                }
                let advice = &reply["advice"];
                if ui["history"].is_null() {
                    ui["history"] = advice.clone();
                } else if ui["history"] == *advice {
                    ui["history_rechecked"] = json!(true);
                } else {
                    return Err("Career suggestions changed between reads".into());
                }
                let proposals = advice["proposals"]
                    .as_array()
                    .ok_or("Missing history proposals")?;
                let current = self.review.current()?;
                let schema =
                    waypoint_domain::Sha256Digest::of(&current.preview.schema.schema_hash_input());
                for proposal in proposals {
                    let selector = proposal["selector"]
                        .as_str()
                        .ok_or("Missing career selector")?;
                    let source = proposal["source_sha256"]
                        .as_str()
                        .ok_or("Missing career source")?;
                    let digest = crate::history_answer_source::review_digest(
                        &current.id,
                        &schema,
                        selector,
                        source,
                    );
                    if proposal["review_sha256"] != digest.as_str() {
                        return Err("Career source did not match the active inspection".into());
                    }
                }
                if proposals.len() + 1 != self.key.applicant.len()
                    || !self
                        .key
                        .applicant
                        .iter()
                        .skip(1)
                        .all(|&(selector, label, value)| {
                            proposals.iter().any(|item| {
                                item["selector"] == selector
                                    && item["label"] == label
                                    && item["value"]["text"] == value
                                    && item["semantic_check"]["status"] == "supported"
                            })
                        })
                {
                    return Err("Career proposals differ from independent expected values".into());
                }
            }
            CONTEXT => {
                let current = self.review.current()?;
                let renewed = self.expanded.is_some() || ui["expanded_session"].is_string();
                if reply["job"]["id"] != JOB
                    || reply["session_id"] != current.id
                    || (renewed && reply["navigation_task_id"] != ui["rescan"])
                    || reply["inspection_task_id"] != ui["inspection"]
                {
                    return Err("Saved review context differs from inspection".into());
                }
                if ui["invalidated"].is_object() {
                    if reply["review_mode"] != "inspect_again"
                        || !reply["review_only_reason"].is_string()
                        || reply["profile"] != json!({})
                        || reply["documents"] != json!([])
                    {
                        return Err("Stale review retained preparation data".into());
                    }
                    ui["context_checked"] = json!(true);
                    return Ok(());
                }
                if !reply["review_only_reason"].is_null() || reply["review_mode"] != "active" {
                    return Err("Unexpected review-only context".into());
                }
                let exact =
                    crate::suggestions::suggest_exact(&current.preview.schema, &reply["profile"])?;
                let proposal = if renewed {
                    "expanded_mapping"
                } else {
                    "mapping"
                };
                ui[proposal] =
                    json!({"fields":current.preview.schema.fields, "exact_candidates":exact.len()});
                let inference = ui["inference"].take();
                super::super::super::check_contact_mapping(
                    &current.preview,
                    &exact,
                    Some(&inference),
                    &mut ui[proposal],
                    Some(self.expanded.as_ref().unwrap_or(self.key)),
                )?;
                ui["context_checked"] = json!(true);
            }
            FILL => {
                if super::addition()
                    && (reply["entered"] != if super::progressive() { 1 } else { 2 }
                        || reply["already_matching"] != if super::progressive() { 2 } else { 1 }
                        || reply["filled"] != 3
                        || self.expanded.is_none())
                {
                    return Err("A retained answer was retyped or a new answer was skipped".into());
                }
                ui["completed_selectors"] = reply["completed_selectors"].clone();
                if reply["non_read_request_observed"] == true
                    || reply["network_observation_unavailable"] == true
                {
                    return Err("Network observation did not permit review".into());
                }
            }
            START => {
                if (super::stop_closeups() || super::exit_closeup())
                    && reply["target_selector"].is_string()
                {
                    ui["admitted_detail"] = reply["task_id"].clone();
                }
                if reply["record_saved"] != true {
                    return Err("Missing start receipt".into());
                }
                let detail =
                    std::env::var("WAYPOINT_GROUPED_CONTACTS").as_deref() == Ok("contact-regions");
                if change_requested() && reply["target_selector"].is_string() == detail {
                    let digest = swap_and_check(
                        &mut self.review.current()?.driver,
                        self.key,
                        detail,
                        self.folder,
                    )?;
                    ui["swapped"] = json!(true);
                    ui["control_replaced"] = json!(super::replace_control());
                    ui["viewport_hash"] = json!(digest);
                }
            }
            STOP => {
                if reply["recorded"] != true
                    || reply["task_id"] != ui["running_detail"]
                    || reply["session_id"] != ui["session"]
                {
                    return Err("Stop receipt does not match the running close-up".into());
                }
                ui["stop_task"] = reply["task_id"].clone();
            }
            STATUS if reply["status"] == "running" => {
                if (super::stop_closeups() || super::exit_closeup())
                    && reply["target_selector"] == self.key.applicant[0].0
                {
                    ui["running_detail"] = ui["admitted_detail"].clone();
                }
                return Ok(());
            }
            STATUS => ui["captures"].as_array_mut().unwrap().push(reply),
            FOCUS => {}
            _ => return Err("Unexpected route".into()),
        }
        self.key
            .verify_untouched(&mut self.review.current()?.driver)
    }
}

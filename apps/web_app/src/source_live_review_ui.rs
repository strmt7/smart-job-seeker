//! One isolated rendered workspace driving a second, offline form browser.
//! The child receives only a private launch address and a scenario flag.
use super::super::{addition_key, ContactTruth};
use super::{fictional_workspace, Review};
use crate::{http_server, owned_runtime, source_vision_qualification::redraw};
#[path = "source_review_http.rs"]
mod http;
use processkit::{Command, ProcessGroup, ProcessGroupOptions};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use waypoint_applications::driver::BrowserDriver;
use waypoint_browser::CdpDriver;

pub(in super::super) const ENTRY: &str = "https://fixture.invalid/repeated-contacts.html";
pub(super) const OTHER: &str = "second-ui";
pub(super) const OTHER_URL: &str = "https://other.invalid/designer";
const FILL: &str = "/api/form/fill";
const FOCUS: &str = "/api/form/visual-focus";
const START: &str = "/api/form/visual-review-start";
const STATUS: &str = "/api/form/visual-review-status";
const STOP: &str = "/api/form/visual-followup-stop";

pub(in super::super) fn career_date_change() -> bool {
    career() && std::env::var("WAYPOINT_CAREER_DATE_CHANGE").as_deref() == Ok("1")
}

pub(in super::super) fn career() -> bool {
    matches!(
        std::env::var("WAYPOINT_GROUPED_CONTACTS").as_deref(),
        Ok("career-order" | "career-return")
    )
}

pub(in super::super) fn addition() -> bool {
    matches!(
        std::env::var("WAYPOINT_GROUPED_CONTACTS").as_deref(),
        Ok("conditional-contact" | "progressive-address")
    )
}

pub(in super::super) fn progressive() -> bool {
    std::env::var("WAYPOINT_GROUPED_CONTACTS").as_deref() == Ok("progressive-address")
}

fn transitions() -> usize {
    if progressive() {
        2
    } else {
        usize::from(addition())
    }
}

fn stage_truth(stage: usize) -> ContactTruth<'static> {
    if progressive() {
        super::progressive::key().truth(stage)
    } else {
        addition_key().truth(stage > 0)
    }
}

fn partial_edits(stage: usize) -> Vec<&'static str> {
    if progressive() {
        super::progressive::key()
            .edits(stage)
            .iter()
            .map(String::as_str)
            .collect()
    } else {
        addition_key().initial_edits.clone()
    }
}

fn verify_partial(driver: &mut CdpDriver, stage: usize) -> Result<(), String> {
    if progressive() {
        super::progressive::key().verify_reveal(driver, stage)
    } else {
        addition_key().verify_partial(driver)
    }
}

pub(in super::super) fn stop_rescan() -> bool {
    addition() && std::env::var("WAYPOINT_CANCEL_RESCAN").as_deref() == Ok("1")
}

pub(super) fn exit_closeup() -> bool {
    std::env::var("WAYPOINT_EXIT_CLOSEUP").as_deref() == Ok("1")
}

pub(super) fn stop_closeups() -> bool {
    std::env::var("WAYPOINT_STOP_CLOSEUPS").as_deref() == Ok("1")
}

pub(super) const UPDATED: &str = "Revised opening for an engineer to maintain a railway timetable.";

pub(in super::super) fn stale_listing() -> bool {
    std::env::var("WAYPOINT_STALE_LISTING").as_deref() == Ok("1")
}

pub(super) fn during_history() -> bool {
    replace_career_row() && std::env::var("WAYPOINT_DURING_HISTORY").as_deref() == Ok("1")
}

pub(in super::super) fn replace_career_row() -> bool {
    career() && std::env::var("WAYPOINT_REPLACE_CAREER_ROW").as_deref() == Ok("1")
}

pub(in super::super) fn replace_control() -> bool {
    std::env::var("WAYPOINT_REPLACE_CONTROL").as_deref() == Ok("1")
}

pub(in super::super) fn change_requested() -> bool {
    replace_control() || std::env::var("WAYPOINT_SWAP_SECTIONS").as_deref() == Ok("1")
}

fn headings(detail: bool) -> [&'static str; 2] {
    if detail {
        ["g4", "g8"]
    } else {
        ["title-a", "title-b"]
    }
}

// A remounted fieldset has a fresh native group ID. Check that the only
// schema change is that same replacement on both members of the row.
pub(super) fn verify_career_remount(
    original: &waypoint_applications::driver::LiveForm,
    changed: &waypoint_applications::driver::LiveForm,
) -> Result<(), String> {
    if original.walls != changed.walls || !original.shares_inspected_native_scope(changed) {
        return Err("Career remount changed the page scope or barriers".into());
    }
    let mut expected = original.schema.clone();
    let mut replacement = None;
    for selector in ["#c1", "#c5"] {
        let old = expected
            .fields
            .iter_mut()
            .find(|f| f.selector == selector)
            .ok_or("Missing original row member")?;
        let new = changed
            .schema
            .fields
            .iter()
            .find(|f| f.selector == selector)
            .ok_or("Missing replacement row member")?;
        let ([prior], [next]) = (
            old.context.sections.as_mut_slice(),
            new.context.sections.as_slice(),
        ) else {
            return Err("Unexpected employment section hierarchy".into());
        };
        let pair = (prior.id.clone(), next.id.clone());
        if prior.id == next.id
            || next.id.is_empty()
            || replacement.replace(pair.clone()).is_some_and(|p| p != pair)
        {
            return Err("Expected one new employment group for both controls".into());
        }
        prior.id.clone_from(&next.id);
    }
    if expected != changed.schema {
        return Err("The career remount changed more than row identity".into());
    }
    Ok(())
}

fn swap_and_check(
    driver: &mut CdpDriver,
    key: &ContactTruth<'_>,
    detail: bool,
    folder: &Path,
) -> Result<String, String> {
    let original = driver.inspect_current().map_err(|e| e.to_string())?;
    if driver.review_binding_changed() {
        return Err("The form changed before the scheduled replacement".into());
    }
    let (width, height) = driver.page_dimensions().map_err(|e| e.to_string())?;
    let before = driver
        .screenshot_tile(0., 0., width, height)
        .map_err(|e| e.to_string())?;
    super::save_image(&folder.join("before-swap.png"), &before)?;
    if replace_career_row() {
        driver.replace_career_group().map_err(|e| e.to_string())?;
    } else if replace_control() {
        driver
            .replace_rehearsal_control()
            .map_err(|e| e.to_string())?;
    } else {
        driver
            .swap_rehearsal_headings(headings(detail))
            .map_err(|e| e.to_string())?;
    }
    let after = driver
        .screenshot_tile(0., 0., width, height)
        .map_err(|e| e.to_string())?;
    super::save_image(&folder.join("after-swap.png"), &after)?;
    let changed = driver.inspect_current().map_err(|e| e.to_string())?;
    if before != after {
        return Err("Viewport changed during reassignment".into());
    }
    if replace_career_row() {
        if !driver.review_binding_changed() {
            return Err("The remounted row retained the native control binding".into());
        }
        verify_career_remount(&original, &changed)?;
    } else if replace_control() {
        if !driver.review_binding_changed() || original != changed {
            return Err("Expected only the native input identity to change".into());
        }
    } else {
        for &(selector, label, _) in &key.applicant {
            let field = changed
                .schema
                .fields
                .iter()
                .find(|field| field.selector == selector)
                .ok_or("Applicant control disappeared during reassignment")?;
            if field.label == label {
                return Err("Applicant label stayed the same during reassignment".into());
            }
        }
    }
    Ok(waypoint_domain::Sha256Digest::of(&after)
        .as_str()
        .to_owned())
}

/// Prove the fixture can change identity without a redraw before loading the model.
pub(in super::super) fn check_swap(
    driver: &mut CdpDriver,
    key: &ContactTruth<'_>,
    detail: bool,
    original: &waypoint_applications::driver::LiveForm,
    folder: &Path,
) -> Result<(), String> {
    driver.bind_form_review();
    swap_and_check(driver, key, detail, folder)?;
    if !replace_control() {
        driver
            .swap_rehearsal_headings(headings(detail))
            .map_err(|e| e.to_string())?;
    }
    if driver.inspect_current().map_err(|e| e.to_string())?.schema != original.schema {
        return Err("The initial schema was not restored".into());
    }
    driver.bind_form_review();
    Ok(())
}

/// Isolate the browser and route decisions from model quality. Each probe
/// gets its own workspace, reviewed answers, journal and fresh document.
fn check_rescan_guards(
    owner: &mut Option<CdpDriver>,
    root: &Path,
    deadline: Instant,
    ui: &mut Value,
) -> Result<(), String> {
    use crate::{form_links, form_preview};
    use waypoint_applications::form_mapping::{BrowserCommand, PacketValue, ProposedMapping};

    let key = addition_key();
    let preview =
        |live: &waypoint_applications::driver::LiveForm, expanded| form_preview::FormPreview {
            schema: live.schema.clone(),
            suggestions: key
                .truth(expanded)
                .applicant
                .into_iter()
                .map(|(selector, _, answer)| ProposedMapping {
                    field_selector: selector.into(),
                    value: PacketValue::Text(answer.into()),
                })
                .collect(),
            manual_review: live.walls.clone(),
            model_review_selectors: Default::default(),
        };
    let profile = json!(key.profile);
    for scenario in ["remount", "earlier-answer"] {
        let directory = root.join(scenario);
        let (ws, job) = fictional_workspace(&directory, "probe", ENTRY)?;
        ws.save_candidate_profile(&profile.to_string())
            .map_err(|e| e.to_string())?;
        let revision = crate::form_task::begin_pending(&ws, &job, super::INSPECTION, crate::now())?;
        let mut driver = owner.take().ok_or("Missing probe browser")?;
        let initial = driver.inspect_current().map_err(|e| e.to_string())?;
        let session = super::session(
            driver,
            preview(&initial, false),
            job,
            ENTRY,
            &profile,
            revision,
            deadline,
        );
        let mut review = Review {
            ws,
            session: Some(session),
            deadline,
        };
        let first = review.post(
            FILL,
            &json!({"session_id":"fixture-session","reviewed":true,"job_id":"probe"}),
        );
        if !matches!(&first, Err(error) if error.starts_with("questions_added: ")) {
            return Err(format!(
                "Missing first stop during {scenario}: {:?}",
                first.err()
            ));
        }
        let mut current = review
            .session
            .take()
            .ok_or("Probe lost the partial session")?;
        key.verify_partial(&mut current.driver)?;
        current.rescan = form_links::Rescan::begin(&mut current)?;
        let live = current
            .driver
            .inspect_current()
            .map_err(|e| e.to_string())?;
        current.driver.bind_form_review();
        form_links::remember_prior_section(&mut current);
        current.preview = preview(&live, true);
        current.completed_selectors.clear();
        current.filled = false;
        current.id = crate::random_id()?;
        if current.rescan.is_none() || !form_links::page_is_current(&mut current, Some(ENTRY)) {
            return Err(format!("Stable {scenario} page was refused"));
        }
        let task = crate::random_id()?;
        let pending_revision =
            form_links::begin_pending(&review.ws, &current.job_id, &task, crate::now())?;
        let mut completed = form_links::CompletedNavigation {
            session: current,
            pending_revision,
            experience_revisions: vec![],
            inference: None,
            observed_url: Some(ENTRY.into()),
        };
        let page = completed.capture();
        if page.screenshot.is_none() {
            return Err("Missing probe image".into());
        }
        let driver = &mut completed.session.driver;
        if scenario == "remount" {
            let (width, height) = driver.page_dimensions().map_err(|e| e.to_string())?;
            let before = driver
                .screenshot_tile(0., 0., width, height)
                .map_err(|e| e.to_string())?;
            driver
                .replace_revealed_control()
                .map_err(|e| e.to_string())?;
            let after = driver
                .screenshot_tile(0., 0., width, height)
                .map_err(|e| e.to_string())?;
            super::save_image(&root.join("before-remount.png"), &before)?;
            super::save_image(&root.join("after-remount.png"), &after)?;
            if before != after
                || driver.inspect_current().map_err(|e| e.to_string())? != live
                || !driver.review_binding_changed()
            {
                return Err(
                    "Required a different native node with identical pixels and schema".into(),
                );
            }
        }
        let reply = completed
            .publish(&review.ws, &mut review.session, &task, page)
            .map_err(|e| e.to_string())?;
        let current = review.current()?;
        let name = key.profile["full_name"];
        let change_name = |driver: &mut CdpDriver, value: &str| -> Result<(), String> {
            driver
                .execute(&BrowserCommand::Fill {
                    selector: "#p8".into(),
                    value: PacketValue::Text(value.into()),
                })
                .map_err(|e| e.to_string())?;
            driver
                .verify_text_value("#p8", value)
                .map_err(|e| e.to_string())
        };
        let invalidation = if scenario == "remount" {
            if reply["suggestions"] != json!([])
                || !reply["inference"].is_null()
                || !current
                    .preview
                    .manual_review
                    .iter()
                    .any(|r| r == form_preview::CHANGED_INFORMATIONAL_PREVIEW)
            {
                return Err("A replacement input inherited the proposal".into());
            }
            "navigation_invalidated"
        } else {
            if current.preview.suggestions.len() != 3 {
                return Err("Stable rescan lost its suggestions".into());
            }
            change_name(&mut current.driver, "Other Example")?;
            "rescan_invalidated"
        };
        // Deliberately omit the prior answer. Reverting the page must not
        // reactivate a stale approval or create another requested batch.
        let request = json!({"session_id":current.id,"job_id":"probe","reviewed":true,"selectors":["#p2","#p5"]});
        for pass in 0..2 {
            if pass == 1 && scenario == "earlier-answer" {
                change_name(&mut review.current()?.driver, name)?;
            }
            let refused = review.post(FILL, &request);
            if !matches!(&refused,Err(error) if error.starts_with("form_changed: ")) {
                return Err(format!(
                    "Stale fill was not rejected for {scenario}: {:?}",
                    refused.err()
                ));
            }
        }
        let current = review.current()?;
        key.verify_partial(&mut current.driver)?;
        let path = current
            .record
            .as_ref()
            .ok_or("Missing probe journal")?
            .test_directory()
            .join("events.jsonl");
        let events = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let rows: Vec<Value> = events
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        if rows
            .iter()
            .filter(|e| e["type"] == "fields_requested")
            .count()
            != 1
            || rows
                .iter()
                .filter(|e| e["type"] == invalidation && e["task_id"] == task)
                .count()
                != 1
            || rows.iter().any(|e| {
                matches!(
                    e["type"].as_str(),
                    Some("fields_filled" | "navigation_mapping" | "capture_incomplete")
                )
            })
            || current
                .driver
                .observed_non_read_requests()
                .map_err(|e| e.to_string())?
                != 0
        {
            return Err(format!("Invalid probe evidence for {scenario}"));
        }
        ui["rescan_guards"][scenario] = json!({"event":invalidation,"task":task});
        current.driver.open(ENTRY).map_err(|e| e.to_string())?;
        *owner = review.session.map(|s| s.driver);
    }
    Ok(())
}

pub(in super::super) fn exercise(
    owner: &mut Option<CdpDriver>,
    mapping: &mut Value,
    key: &ContactTruth<'_>,
    root: &Path,
    deadline: Instant,
    ui: &mut Value,
) -> Result<(), String> {
    let driver = owner.as_mut().ok_or("Missing isolated form")?;
    if driver.current_url().map_err(|e| e.to_string())? != ENTRY {
        return Err("Workspace requires the exact isolated replay".into());
    }
    key.verify_untouched(driver)?;
    if addition() && !progressive() && !stop_rescan() {
        check_rescan_guards(owner, root, deadline, ui)?;
    }
    let (mut ws, id) = fictional_workspace(&root.join("workspace"), "grouped-ui", ENTRY)?;
    let mut other = ws
        .job(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Missing first job")?;
    other.id = waypoint_domain::JobIdentityId::new(OTHER).unwrap();
    other.title = "Product designer".into();
    other.employer = "Studio Example".into();
    other.canonical_url = Some(OTHER_URL.into());
    other.content_hash = None;
    ws.import_manual_job(
        other,
        Some("Create illustrations and accessible product designs."),
    )
    .map_err(|e| e.to_string())?;
    for _ in 0..2 {
        if !ws.duplicate_index_pending().map_err(|e| e.to_string())? {
            break;
        }
        ws.index_next_duplicate_job("").map_err(|e| e.to_string())?;
    }
    crate::require_duplicate_index_ready(&ws)?;
    let profile = if let Some(profile) = &key.profile {
        profile.clone()
    } else if progressive() {
        super::progressive::key().profile()
    } else if addition() {
        json!(addition_key().profile)
    } else {
        json!({"full_name":"Elena Example","email":"elena+careers@example.invalid"})
    };
    ws.save_candidate_profile(&profile.to_string())
        .map_err(|e| e.to_string())?;
    let mut review = Review {
        ws,
        session: None,
        deadline,
    };
    let outcome = drive(&root.join("ui"), &mut review, key, ui, owner);
    let stopped = crate::form_task::shutdown();
    let navigation = crate::form_links::shutdown();
    if let Some(session) = review.session {
        *owner = Some(session.driver);
    }
    *mapping = ui["mapping"].take();
    stopped?;
    navigation?;
    outcome
}

fn drive(
    folder: &Path,
    review: &mut Review,
    key: &ContactTruth<'_>,
    ui: &mut Value,
    owner: &mut Option<CdpDriver>,
) -> Result<(), String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = format!("{}{}", crate::random_id()?, crate::random_id()?);
    let seed = json!({"origin":format!("http://127.0.0.1:{port}"),"token":token,"career":career(),"replaceCareer":replace_career_row(),"duringHistory":during_history(),"narrow":career_date_change() || progressive(),"addition":addition(),"transitions":transitions(),"stopRescan":stop_rescan(),"redraw":redraw::stage(),"recover":redraw::recover(),"swap":change_requested(),"stale":stale_listing(),"stopCloseups":stop_closeups(),"exitCloseup":exit_closeup()});
    let access = http_server::Access::new(port, token, |path| crate::public_asset(path).is_some());
    let mut transport = http_server::Server::new(listener, access).map_err(|e| e.to_string())?;
    let required = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| format!("Missing UI input {name}"))
    };
    let app = Path::new(env!("CARGO_MANIFEST_DIR"));
    let command = Command::new(required("WAYPOINT_UI_NODE")?)
        .arg(app.join("scripts/qualify-review.cjs"))
        .arg(folder)
        .arg("--in-process")
        .arg(required("WAYPOINT_UI_PLAYWRIGHT")?)
        .arg(required("WAYPOINT_PDF_PYTHON")?)
        .arg(app.join("../../tools/qualify_ui_pair.py"))
        .arg("--live-contacts");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let group =
        ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(2 * 1024u64.pow(3)))
            .map_err(|e| e.to_string())?;
    let pipes = owned_runtime::launch_piped(&runtime, &group, command)?;
    let mut reader = BufReader::new(pipes.reader);
    let deadline = review.deadline;
    let mut input = pipes.input.ok_or("Missing workspace pipe")?;
    let run = (|| {
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), input.write_line(&seed.to_string()))
                .await
                .map_err(|_| "Workspace launch timed out".to_string())?
                .map_err(|e| e.to_string())
        })?;
        let mut line = Vec::new();
        let mut output = (&mut reader).take(1024);
        let mut finished = Box::pin(output.read_until(b'\n', &mut line));
        let mut journey = http::Journey::new(review, key, ui, owner, folder);
        while Instant::now() < deadline {
            transport.poll().map_err(|e| e.to_string())?;
            while let Some((id, request)) = transport.next_request() {
                let response = journey.dispatch(request, transport.response_buffer(id))?;
                transport.respond(id, response).map_err(|e| e.to_string())?;
            }
            if let Ok(result) = runtime.block_on(async {
                tokio::time::timeout(Duration::from_millis(1), &mut finished).await
            }) {
                result.map_err(|e| e.to_string())?;
                drop(finished);
                if line != b"{\"done\":true}\n" {
                    return Err("Workspace did not finish".to_owned());
                }
                return Ok(());
            }
        }
        Err("Workspace exceeded the review deadline".to_owned())
    })();
    drop(transport);
    if let Err(error) = &run {
        ui["driver_error"] = json!(error);
        let _ = runtime.block_on(async {
            tokio::time::timeout(
                Duration::from_secs(2),
                input.write_line(r#"{"abort":true}"#),
            )
            .await
        });
    }
    drop(input);
    let stop = Instant::now() + Duration::from_secs(15);
    let output = runtime.block_on(owned_runtime::complete_guarded(
        &group,
        async { Ok(pipes.terminal.await) },
        &|| {
            if Instant::now() > stop {
                return Err("Workspace teardown timed out".into());
            }
            Ok(())
        },
    ));
    owned_runtime::wait_until_drained(&group)?;
    let output = output?
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    run?;
    let report: Value = serde_json::from_slice(
        &fs::read(folder.join("results.private.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    ui["rendered"] = report["cases"][0].clone();
    if output.code() != Some(0) || output.truncated() || output.timed_out() {
        return Err(format!(
            "Rendered workspace failed: {}",
            report["errors"][0]
        ));
    }
    if report["closed"]["cleanup_complete"] != true
        || report["errors"] != json!([])
        || report["exits"] != json!([0])
        || ui["rendered"]["inspected"] != 1
        || ui["rendered"]["switched"] != true
        || report["ready"]["appcontainer"] != true
        || report["ready"]["capabilities"] != 0
        || report["ready"]["network_isolation"]["loopback_exempt"] != false
    {
        return Err("Workspace isolation or cleanup failed".into());
    }
    if redraw::recover()
        && (ui["rendered"]["blockedAt"] != 1
            || ui["rendered"]["reselected"] != true
            || ui["implicit_selection_refused"] != true
            || !ui["recovery"]["session"].is_string())
    {
        return Err("Missing explicit recovery and fresh approval".into());
    }
    let expected_refusals = if during_history() {
        0
    } else if let Some(step) = redraw::terminal_stage() {
        2 * step
    } else if stop_rescan() {
        2
    } else {
        2 * (1 + transitions())
    };
    if during_history()
        && (ui["during_generation"] != true
            || ui["rendered"]["filled"] != 0
            || !ui["retired_history_task"].is_string()
            || ui["history_rechecked"] != true
            || ui["rendered"]["historyReviewed"] != true
            || !ui["history_answers"].is_null()
            || ui["context_checked"] != true)
    {
        return Err("A stale history result escaped or the live replacement was missed".into());
    }
    if ui["rejected_job_bindings"] != expected_refusals {
        return Err("Missing cross-job refusal evidence".into());
    }
    if let Some(step) = redraw::terminal_stage() {
        if ui["rendered"]["blockedAt"] != step
            || ui["rendered"]["settled"] != true
            || ui["captures"] != json!([])
            || ui["context_checked"] != true
            || ui["invalidated"]["step"] != step
        {
            return Err("Missing rendered stale-review evidence".into());
        }
        return redraw::verify_remaining(review.current()?, step);
    }
    if stale_listing() || replace_career_row() {
        let current = review.current()?;
        let refused = if during_history() {
            ui["career_refused"] == true
                && ui["rendered"]["careerStop"] == true
                && ui["rendered"]["reinspected"] == true
                && ui["expanded_session"] == current.id
                && ui["expanded_mapping"]["applicant_matches"] == true
                && ui["expanded_mapping"]["referee_held"] == true
                && !current.driver.review_binding_changed()
                && current.preview.review_mode() == crate::form_preview::ReviewMode::Active
        } else if replace_career_row() {
            ui["career_refused"] == true
                && ui["rendered"]["careerStop"] == true
                && current.driver.review_binding_changed()
                && current.preview.review_mode() == crate::form_preview::ReviewMode::InspectAgain
        } else {
            ui["listing_refused"] == true && ui["rendered"]["listingStop"] == true
        };
        if !refused
            || ui["captures"] != json!([])
            || current.filled
            || current.fill_attempted
            || !current.completed_selectors.is_empty()
        {
            return Err("Changed review allowed entry or follow-up".into());
        }
        for &(selector, _, _) in &key.applicant {
            current
                .driver
                .verify_text_value(selector, "")
                .map_err(|e| e.to_string())?;
        }
        return key.verify_untouched(&mut current.driver);
    }
    if stop_rescan() {
        if review.session.is_some()
            || ui["rendered"]["cancelledReopened"] != true
            || ui["captures"] != json!([])
            || ui["cancel_requested"] != true
            || ui["scratch_removed"] != true
            || ui["wrong_stop_refused"] != true
        {
            return Err("Missing interruption or unexpected resumed review".into());
        }
        ui["stop_verified"] = json!(true);
        return Ok(());
    }
    let expanded = addition().then(|| stage_truth(transitions()));
    let key = expanded.as_ref().unwrap_or(key);
    if seed["swap"] == true {
        grade_swap(ui)?;
    } else if exit_closeup() {
        grade_exit(ui, key)?;
        ui["worker_exit_verified"] = json!(true);
    } else {
        grade(ui, key)?;
    }
    if addition() || key.counterexample.is_some() {
        let &(selector, label, _) = key
            .applicant
            .iter()
            .find(|(_, label, value)| {
                if let Some((target, _)) = key.counterexample {
                    *label == target
                } else if progressive() {
                    label.ends_with("Postal code")
                } else {
                    value.contains('@')
                }
            })
            .ok_or("Missing negative control field")?;
        let rows = ui["captures"].as_array().unwrap();
        let image = rows
            .iter()
            .find(|row| row["target_selector"] == selector)
            .unwrap_or(&rows[0]);
        let negative = crate::visual_review::compare_saved_observations(
            &image["visual_review"],
            &[(
                label.to_string(),
                if let Some((_, wrong)) = key.counterexample {
                    wrong
                } else if progressive() {
                    super::progressive::key().incorrect_code()
                } else {
                    addition_key().incorrect_expected_email
                }
                .to_string(),
            )],
        )?;
        if negative["comparisons"][0]["status"] != "differs_from_transcription" {
            return Err("Wrong expected value was not distinguished".into());
        }
        ui[if career() {
            "wrong_start_year"
        } else if progressive() || key.counterexample.is_some() {
            "wrong_postal_code"
        } else {
            "wrong_email"
        }] = negative;
    }
    let current = review.current()?;
    for &(selector, _, answer) in &key.applicant {
        current
            .driver
            .verify_text_value(selector, answer)
            .map_err(|e| e.to_string())?;
    }
    key.verify_untouched(&mut current.driver)
}

fn grade_exit(ui: &Value, key: &ContactTruth<'_>) -> Result<(), String> {
    let [overview, failed] = ui["captures"]
        .as_array()
        .ok_or("Missing captures")?
        .as_slice()
    else {
        return Err("Missing overview or unexpected close-up retry".into());
    };
    if !overview["target_selector"].is_null()
        || overview["status"] != "complete"
        || overview["form_identity_status"] != "same"
        || overview["visual_freshness"] != "same"
        || overview["final_signature_status"] != "same"
        || overview["record_saved"] != true
        || overview["freshness_record_saved"] != true
        || overview["visual_review"]["comparisons"]
            .as_array()
            .is_none_or(|checks| {
                checks.len() != 2 || checks.iter().any(|c| c["status"] != "unobserved")
            })
        || !ui["admitted_detail"].is_string()
        || ui["running_detail"] != ui["admitted_detail"]
        || failed["status"] != "failed"
        || failed["record_saved"] != true
        || failed["target_selector"] != key.applicant[0].0
        || failed["error"] != "Strata response missing or incomplete"
        || !failed["visual_review"].is_null()
        || !crate::strata_runtime::exit_test::verified(
            failed["screenshot_hash"]
                .as_str()
                .ok_or("Missing image identity")?,
        )
        || ui["rendered"]["workerExitReopened"] != true
        || ui["rendered"]["matches"] != 0
        || ui["rendered"]["pageMatches"] != 0
    {
        return Err("No verified recovery for interrupted visual generation".into());
    }
    Ok(())
}

fn grade_swap(ui: &Value) -> Result<(), String> {
    let rows = ui["captures"].as_array().ok_or("Missing captures")?;
    let last = rows.last().ok_or("Missing changed form capture")?;
    let rendered = &ui["rendered"];
    if ui["swapped"] != true
        || rendered["identityStop"] != true
        || rendered["matches"] != 0
        || rendered["pageMatches"] != 0
        || rows.len() != 1 + usize::from(last["target_selector"].is_string())
        || last["form_identity_status"] != "changed"
        || last["visual_freshness"] != "changed"
        || last["final_signature_status"] != "same"
        || last["visual_review"]["comparisons"]
            .as_array()
            .is_none_or(|checks| {
                checks.is_empty()
                    || checks.iter().any(|c| {
                        c["dom_status"] != "unconfirmed" || c["status"] != "matches_transcription"
                    })
            })
        || rows.iter().any(|row| {
            row["status"] != "complete"
                || row["record_saved"] != true
                || row["freshness_record_saved"] != true
        })
    {
        return Err("Form change was not safely retained".into());
    }
    Ok(())
}

fn grade(ui: &Value, key: &ContactTruth<'_>) -> Result<(), String> {
    let rows = ui["captures"].as_array().ok_or("No visual captures")?;
    let first = rows.first().ok_or("Missing whole page review")?;
    if !first["target_selector"].is_null()
        || rows.len() > key.applicant.len() + 1
        || first["visual_review"]["comparisons"]
            .as_array()
            .map(Vec::len)
            != Some(key.applicant.len())
        || rows.iter().any(|row| {
            row["status"] != "complete"
                || row["form_identity_status"] != "same"
                || row["visual_freshness"] != "same"
                || row["final_signature_status"] != "same"
                || row["record_saved"] != true
                || row["freshness_record_saved"] != true
        })
    {
        return Err("Missing, stale or incomplete visual evidence".into());
    }
    let stopped = stop_closeups();
    if stopped
        && (rows.len() != 2
            || ui["rendered"]["stoppedAndReopened"] != true
            || ui["rendered"]["pageMatches"] != 0
            || ui["rendered"]["matches"] != 1
            || !ui["stop_task"].is_string()
            || ui["stop_task"] != ui["running_detail"]
            || rows[1]["target_selector"] != key.applicant[0].0)
    {
        return Err("Missing stopped review or extra close-up".into());
    }
    let mut resolved = 0;
    for &(selector, label, answer) in &key.applicant {
        let matching = |v: &Value| {
            v["label"] == label
                && v["expected"] == answer
                && v["status"] == "matches_transcription"
                && v["dom_status"] == "matches"
        };
        if first["visual_review"]["comparisons"]
            .as_array()
            .unwrap()
            .iter()
            .any(matching)
        {
            continue;
        }
        if stopped && selector == key.applicant[1].0 {
            continue;
        }
        let detail = rows[1..]
            .iter()
            .find(|row| row["target_selector"] == selector)
            .ok_or("Missing follow-up for an unresolved field")?;
        let report = &detail["visual_review"];
        if report["presence_assisted"] != true
            || report["comparisons"].as_array().map(Vec::len) != Some(1)
            || !matching(&report["comparisons"][0])
        {
            return Err("Close-up did not recover the field".into());
        }
        resolved += 1;
    }
    if rows.len() != resolved + 1
        || ui["rendered"]["followups"] != resolved
        || ui["rendered"]["filled"] != transitions() + 1
    {
        return Err("Unexpected extra capture or missing rendered result".into());
    }
    Ok(())
}

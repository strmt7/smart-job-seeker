//! One isolated rendered workspace driving a second, offline form browser.
//! The private pipe dispatches only a checked fictional fill and visual reads.
use super::super::ContactTruth;
use super::{fictional_workspace, session, Review, INSPECTION};
use crate::{form_preview::FormPreview, form_review_context::CompletedReviewPage, owned_runtime};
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

pub(super) const ENTRY: &str = "https://fixture.invalid/repeated-contacts.html";
const FILL: &str = "/api/form/fill";
const FOCUS: &str = "/api/form/visual-focus";
const START: &str = "/api/form/visual-review-start";
const STATUS: &str = "/api/form/visual-review-status";

pub(in super::super) fn exercise(
    owner: &mut Option<CdpDriver>,
    preview: FormPreview,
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
    let (ws, id) = fictional_workspace(&root.join("workspace"), "grouped-ui", ENTRY)?;
    let profile = json!({"full_name":"Elena Example","email":"elena+careers@example.invalid"});
    ws.save_candidate_profile(&profile.to_string())
        .map_err(|e| e.to_string())?;
    let revision = crate::form_task::begin_pending(&ws, &id, INSPECTION, crate::now())?;
    let page = CompletedReviewPage {
        screenshot: None,
        links: vec![],
        other_links: vec![],
        other_links_available: false,
        inference: None,
    };
    let folder = root.join("ui");
    let live = session(
        owner.take().unwrap(),
        preview,
        id,
        ENTRY,
        &profile,
        revision,
        deadline,
    );
    let response = page.response(&live, live.ttl.as_secs());
    let seed = json!({"job":{"id":live.job_id.as_str(),"employer":"Example","title":"Fictional opening"},
                    "context":{"profile":profile,"documents":[],"unreadable_documents":0},
                    "result":response});
    let mut review = Review {
        ws,
        session: Some(live),
        deadline,
    };
    let outcome = drive(&folder, &mut review, key, ui, &seed);
    *owner = review.session.map(|s| s.driver);
    outcome
}

fn drive(
    folder: &Path,
    review: &mut Review,
    key: &ContactTruth<'_>,
    ui: &mut Value,
    seed: &Value,
) -> Result<(), String> {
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
        .arg(required("WAYPOINT_UI_EXE")?)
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
    let run = (|| {
        let mut input = pipes.input.ok_or("Missing workspace pipe")?;
        let mut reply = seed.clone();
        let mut filled = false;
        loop {
            let frame = runtime.block_on(async {
                let mut line = Vec::new();
                tokio::time::timeout(
                    deadline
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_secs(90)),
                    async {
                        input
                            .write_line(&reply.to_string())
                            .await
                            .map_err(|e| e.to_string())?;
                        (&mut reader)
                            .take(65536)
                            .read_until(b'\n', &mut line)
                            .await
                            .map_err(|e| e.to_string())?;
                        if !line.ends_with(b"\n") {
                            return Err("Incomplete UI request".to_owned());
                        }
                        serde_json::from_slice::<Value>(&line).map_err(|e| e.to_string())
                    },
                )
                .await
                .map_err(|_| "Workspace stopped responding".to_owned())?
            })?;
            if frame["done"] == true {
                break;
            }
            let path = frame["path"].as_str().ok_or("Missing UI operation")?;
            let body = &frame["body"];
            if body["session_id"] != seed["result"]["session_id"] {
                return Err("Unexpected session".into());
            }
            match path {
                FILL if !filled => {
                    let (prepared, _) =
                        crate::prepare_reviewed_fill(&review.current()?.preview, body)?;
                    if prepared.suggestions.len() != 2
                        || !key.applicant.iter().all(|&(selector, _, value)| {
                            prepared.suggestions.iter().any(|m| {
                                m.field_selector == selector
                                    && crate::visual_review::expected_value(&m.value).as_deref()
                                        == Some(value)
                            })
                        })
                    {
                        return Err("Workspace selection differs from the frozen applicant".into());
                    }
                    filled = true;
                }
                START | FOCUS | STATUS if filled => {}
                _ => return Err("Unexpected workspace operation".into()),
            }
            reply = review.post(path, body)?;
            if path == FILL {
                ui["completed_selectors"] = reply["completed_selectors"].clone();
                if reply["non_read_request_observed"] == true
                    || reply["network_observation_unavailable"] == true
                {
                    return Err("Network observation did not permit review".into());
                }
            }
            if path == START && reply["record_saved"] != true {
                return Err("Missing start receipt".into());
            }
            if path == STATUS && reply["status"] != "running" {
                ui["captures"].as_array_mut().unwrap().push(reply.clone());
            }
            if path != STATUS || reply["status"] != "running" {
                key.verify_untouched(&mut review.current()?.driver)?;
            }
        }
        Ok::<(), String>(())
    })();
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
    if output.code() != Some(0) || output.truncated() || output.timed_out() {
        return Err("Rendered workspace failed".into());
    }
    let report: Value = serde_json::from_slice(
        &fs::read(folder.join("results.private.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    ui["rendered"] = report["cases"][0].clone();
    if report["closed"]["cleanup_complete"] != true
        || report["errors"] != json!([])
        || report["exits"] != json!([0, 0])
        || report["ready"]["appcontainer"] != true
        || report["ready"]["capabilities"] != 0
        || report["ready"]["network_isolation"]["loopback_exempt"] != false
    {
        return Err("Workspace isolation or cleanup failed".into());
    }
    grade(ui, key)?;
    let current = review.current()?;
    for (selector, _, answer) in key.applicant {
        current
            .driver
            .verify_text_value(selector, answer)
            .map_err(|e| e.to_string())?;
    }
    key.verify_untouched(&mut current.driver)
}

fn grade(ui: &Value, key: &ContactTruth<'_>) -> Result<(), String> {
    let rows = ui["captures"].as_array().ok_or("No visual captures")?;
    let first = rows.first().ok_or("Missing whole page review")?;
    if !first["target_selector"].is_null()
        || rows.len() > 3
        || first["visual_review"]["comparisons"]
            .as_array()
            .map(Vec::len)
            != Some(2)
        || rows.iter().any(|row| {
            row["status"] != "complete"
                || row["visual_freshness"] != "same"
                || row["final_signature_status"] != "same"
                || row["record_saved"] != true
                || row["freshness_record_saved"] != true
        })
    {
        return Err("Missing, stale or incomplete visual evidence".into());
    }
    let mut resolved = 0;
    for (selector, label, answer) in key.applicant {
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
        || ui["rendered"]["filled"] != 1
    {
        return Err("Unexpected extra capture or missing rendered result".into());
    }
    Ok(())
}

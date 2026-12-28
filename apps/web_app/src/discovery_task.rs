//! Bounded sequential public-board discovery with incremental persistence.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use waypoint_connectors::{discovery_provider, is_employer_board};
use waypoint_workspace::{
    DiscoveryTarget, FetchFailure, Fetcher, LiveFetcher, Workspace, WorkspaceError,
};

pub(crate) const ADMISSION_PREFIX: &str = "discovery-";
const MAX_TARGETS: usize = 10;
const REPORT_DELIVERY_TIMEOUT: Duration = Duration::from_secs(30);
const CHECKPOINT_FAILED: &str =
    "The board run stopped while saving progress. The recorded history shows which boards committed.";
const INVALID_CHECKPOINT: &str = "The saved board discovery report is invalid";

struct Task {
    id: String,
    binding: Option<String>,
    rx: Receiver<Message>,
    cancel: Arc<AtomicBool>,
    processed_rows: Arc<AtomicUsize>,
    total: usize,
    history: Vec<Value>,
    listing: Option<(String, String)>,
    durable: bool,
}
enum Message {
    Board {
        target: DiscoveryTarget,
        url: String,
        result: Result<String, FetchFailure>,
        observed_at: i64,
    },
    Skipped(DiscoveryTarget),
    Done,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
// In-process server tests and direct lifecycle fixtures share this task slot.
// Keep their workspace-owned collection paths separate during a test run.
#[cfg(test)]
static TASK_FIXTURE_LOCK: Mutex<()> = Mutex::new(());
static COMPLETED: Mutex<Option<Checkpoint>> = Mutex::new(None);

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    version: u8,
    task_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    binding: Option<String>,
    result: Value,
}

impl Checkpoint {
    fn new(id: String, binding: Option<String>, result: Value) -> Self {
        Self {
            version: if binding.is_some() { 3 } else { 2 },
            task_id: id,
            binding,
            result,
        }
    }

    fn encode(id: &str, binding: Option<&str>, result: &Value) -> Result<String, String> {
        let mut result = result.clone();
        if let Some(history) = result["history"].as_array_mut() {
            for entry in history {
                if entry["source"] == "jobicy" {
                    entry["board"] = json!("Remote listings");
                }
                if let Some(sources) = entry
                    .get_mut("coverage")
                    .and_then(|coverage| coverage.get_mut("sources"))
                    .and_then(Value::as_array_mut)
                {
                    for source in sources {
                        // Provider errors can include the original request URL.
                        source["detail"] = Value::Null;
                    }
                }
            }
        }
        serde_json::to_string(&Self::new(
            id.to_owned(),
            binding.map(str::to_owned),
            result,
        ))
        .map_err(|error| error.to_string())
    }

    fn latest(ws: &Workspace) -> Result<Option<Self>, String> {
        let Some(content) = ws
            .latest_board_discovery_checkpoint()
            .map_err(|error| error.to_string())?
        else {
            return Ok(None);
        };
        let mut checkpoint: Self =
            serde_json::from_str(&content).map_err(|_| INVALID_CHECKPOINT)?;
        let result = &mut checkpoint.result;
        let total = result["total"].as_u64().ok_or(INVALID_CHECKPOINT)?;
        let processed = result["processed"].as_u64().ok_or(INVALID_CHECKPOINT)?;
        let skipped = result["skipped"].as_u64().ok_or(INVALID_CHECKPOINT)?;
        let history = result["history"].as_array().ok_or(INVALID_CHECKPOINT)?;
        let valid_binding = match (checkpoint.version, checkpoint.binding.as_deref()) {
            (1 | 2, None) => true,
            (3, Some(digest)) => {
                checkpoint.task_id.starts_with(ADMISSION_PREFIX)
                    && digest.len() == 64
                    && digest
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            }
            _ => false,
        };
        if !valid_binding
            || checkpoint.task_id.is_empty()
            || checkpoint.task_id.len() > 128
            || !checkpoint
                .task_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            || !(1..=MAX_TARGETS as u64).contains(&total)
            || processed > total
            || processed != history.len() as u64
            || skipped
                != history
                    .iter()
                    .filter(|item| item["skipped"] == "rate_limited")
                    .count() as u64
        {
            return Err(INVALID_CHECKPOINT.into());
        }
        match result["status"].as_str() {
            Some("running") => {
                result["status"] = json!("failed");
                result["error"] = json!(if processed == total {
                    "The app stopped after recording all board reports, before it recorded the run outcome."
                } else if checkpoint.version == 1 {
                    "The app stopped before recording all board reports. Some jobs from those boards may already be saved."
                } else {
                    "The app stopped before finishing the run. Only the recorded boards committed their imports."
                });
            }
            Some("complete") if processed == total || result["cancelled"] == true => {}
            Some("failed") if result["error"].as_str().is_some() => {}
            _ => return Err(INVALID_CHECKPOINT.into()),
        }
        Ok(Some(checkpoint))
    }
}

impl Task {
    fn progress(&self, status: &str) -> Value {
        self.progress_for(status, &self.history)
    }

    fn progress_for(&self, status: &str, history: &[Value]) -> Value {
        let skipped = history
            .iter()
            .filter(|row| row["skipped"] == "rate_limited")
            .count();
        json!({"status":status,"processed":history.len(),"skipped":skipped,
            "total":self.total,"history":history})
    }

    fn next_checkpoint(&self, report: &Value) -> Result<Option<String>, String> {
        if !self.durable {
            return Ok(None);
        }
        let mut history = self.history.clone();
        history.push(report.clone());
        Checkpoint::encode(
            &self.id,
            self.binding.as_deref(),
            &self.progress_for("running", &history),
        )
        .map(Some)
    }

    fn save(&self, ws: &Workspace, result: &Value) -> Result<(), String> {
        if self.durable {
            let content = Checkpoint::encode(&self.id, self.binding.as_deref(), result)?;
            ws.save_board_discovery_checkpoint(&content)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn checkpoint_failed(&self) -> Value {
        self.cancel.store(true, Ordering::Release);
        let mut result = self.progress("failed");
        result["error"] = json!(CHECKPOINT_FAILED);
        result
    }
}

fn completed(ws: &Workspace) -> Result<Option<Checkpoint>, String> {
    let cached = COMPLETED
        .lock()
        .map_err(|_| "Discovery task unavailable")?
        .clone();
    if cached.is_some() {
        return Ok(cached);
    }
    Checkpoint::latest(ws)
}

/// Finds `id` in the retained result or the workspace's latest checkpoint.
/// An unrelated cached result must not obscure the exact durable receipt.
fn completed_for(ws: &Workspace, id: &str) -> Result<Option<Checkpoint>, String> {
    let cached = COMPLETED
        .lock()
        .map_err(|_| "Discovery task unavailable")?
        .as_ref()
        .filter(|run| run.task_id == id)
        .cloned();
    if cached.is_some() {
        return Ok(cached);
    }
    Ok(Checkpoint::latest(ws)?.filter(|run| run.task_id == id))
}

/// Reports the active task or latest retained run for `ws`.
/// # Errors
/// Reports unavailable task state or an invalid saved checkpoint.
pub fn pending(ws: &Workspace) -> Result<Value, String> {
    let tasks = TASK.lock().map_err(|_| "Discovery task unavailable")?;
    Ok(match tasks.as_ref() {
        Some(task) => json!({"active":true,"task_id":task.id,"history":task.history}),
        None => match completed(ws)? {
            Some(run) => json!({"active":false,"last":{"task_id":run.task_id,"result":run.result}}),
            None => json!({"active":false}),
        },
    })
}
/// Only a newly processed posting extends the wait for space in the mailbox.
/// Polling the UI or simply holding a transaction open cannot renew it.
fn delivery_expired(
    now: Instant,
    deadline: &mut Instant,
    previous: &mut usize,
    rows: usize,
) -> bool {
    if rows != *previous {
        *previous = rows;
        *deadline = now + REPORT_DELIVERY_TIMEOUT;
    }
    now >= *deadline
}

/// Sends a completed report or terminal message within the delivery deadline.
/// A stop request prevents new fetches while the worker delivers this message.
/// Returns false when delivery times out or the receiver disconnects.
fn send_bounded(
    sender: &SyncSender<Message>,
    processed: &AtomicUsize,
    mut message: Message,
) -> bool {
    let mut previous = processed.load(Ordering::Relaxed);
    let mut deadline = Instant::now() + REPORT_DELIVERY_TIMEOUT;
    loop {
        match sender.try_send(message) {
            Ok(()) => return true,
            Err(TrySendError::Full(m)) => {
                message = m;
                if delivery_expired(
                    Instant::now(),
                    &mut deadline,
                    &mut previous,
                    processed.load(Ordering::Relaxed),
                ) {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(TrySendError::Disconnected(_)) => return false,
        }
    }
}
/// Binds an admitted board request to its ordered `targets`, optional
/// search `plan_digest` and exact selected `listing` identity and URL.
/// Only the resulting digest is retained in the durable checkpoint.
pub(crate) fn request_binding(
    targets: &[DiscoveryTarget],
    plan_digest: Option<&str>,
    listing: Option<&(String, String)>,
) -> String {
    waypoint_domain::Sha256Digest::of(
        &json!({"targets":targets,"plan_digest":plan_digest,"listing":listing}).to_string(),
    )
    .as_str()
    .to_owned()
}

/// Admits the run identified by `id`, ordered `targets` and optional
/// selected `listing` into `ws`. A supplied `binding` identifies exact
/// retries of the current or latest retained run without a new fetch.
/// # Errors
/// Refuses unavailable targets, changed bindings, a busy run or failed reservation.
pub fn start(
    id: String,
    targets: Vec<DiscoveryTarget>,
    ws: &mut Workspace,
    listing: Option<(String, String)>,
    binding: Option<String>,
) -> Result<(), String> {
    start_bound_with_fetcher(
        id,
        targets,
        // Full employer feeds can exceed a page-sized response budget.
        // Keep the shared network cap and the single sequential board worker.
        Arc::new(LiveFetcher::for_board_discovery()),
        Some(ws),
        listing,
        binding,
    )
}

#[cfg(test)]
fn start_with_fetcher(
    id: String,
    targets: Vec<DiscoveryTarget>,
    fetcher: Arc<dyn Fetcher>,
    workspace: Option<&mut Workspace>,
    listing: Option<(String, String)>,
) -> Result<(), String> {
    start_bound_with_fetcher(id, targets, fetcher, workspace, listing, None)
}

fn start_bound_with_fetcher(
    id: String,
    targets: Vec<DiscoveryTarget>,
    fetcher: Arc<dyn Fetcher>,
    workspace: Option<&mut Workspace>,
    listing: Option<(String, String)>,
    binding: Option<String>,
) -> Result<(), String> {
    if targets.is_empty() || targets.len() > MAX_TARGETS {
        return Err("Choose 1 to 10 job boards".into());
    }
    if targets.iter().filter(|t| t.source == "jobicy").count() > 1 {
        return Err("Only one Jobicy search is allowed per run".into());
    }
    for t in &targets {
        let valid = match t.source.as_str() {
            "jobicy" => {
                t.board.trim().chars().count() >= 3
                    && t.board.chars().count() <= 50
                    && t.board.len() <= 200
                    && !t.board.chars().any(char::is_control)
            }
            source => is_employer_board(source, &t.board),
        };
        if !valid {
            return Err("Invalid source or search term".into());
        }
    }
    let mut task = TASK.lock().map_err(|_| "Discovery task unavailable")?;
    if let Some(binding) = binding.as_deref() {
        let same = |original: Option<&str>| {
            if original == Some(binding) {
                Ok(())
            } else {
                Err("Board discovery request belongs to different inputs".into())
            }
        };
        if let Some(active) = task.as_ref().filter(|active| active.id == id) {
            return same(active.binding.as_deref());
        }
        if let Some(ws) = workspace.as_deref() {
            if let Some(retained) = completed_for(ws, &id)? {
                return same(retained.binding.as_deref());
            }
        } else if let Some(retained) = COMPLETED
            .lock()
            .map_err(|_| "Discovery task unavailable")?
            .as_ref()
            .filter(|retained| retained.task_id == id)
        {
            return same(retained.binding.as_deref());
        }
    }
    if task.is_some() {
        return Err("A discovery run is already active or has uncollected results".into());
    }
    let jobicy_at = targets
        .iter()
        .any(|t| t.source == "jobicy")
        .then(crate::now);
    if jobicy_at.is_some() && workspace.is_none() {
        return Err("Jobicy rate limit storage unavailable".into());
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let (admit, admitted) = mpsc::sync_channel(1);
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = cancel.clone();
    let processed_rows = Arc::new(AtomicUsize::new(0));
    let total = targets.len();
    let next = Task {
        id,
        binding,
        rx,
        processed_rows: processed_rows.clone(),
        cancel,
        total,
        history: Vec::new(),
        listing,
        durable: workspace.is_some(),
    };
    let worker = std::thread::Builder::new().name("direct-board-discovery".into()).spawn(move || {
        if admitted.recv().is_err() {
            return;
        }
        let registry = waypoint_workspace::default_registry();
        let mut limited_sources = std::collections::HashSet::new();
        for target in targets {
            if worker_cancel.load(Ordering::Acquire) {
                break;
            }
            let provider = discovery_provider(&target.source);
            if limited_sources.contains(provider) {
                if !send_bounded(&tx, &processed_rows, Message::Skipped(target)) {
                    return;
                }
                continue;
            }
            match waypoint_connectors::discovery_plan(&registry, &target.source, &target.board) {
                Ok(plan) => {
                    let result = fetcher.get(&plan.url);
                    let observed_at = crate::now();
                    let rate_limited = matches!(&result, Err(FetchFailure::Network(message)) if message == "http 429");
                    if rate_limited {
                        limited_sources.insert(provider.to_owned());
                    }
                    if !send_bounded(
                        &tx,
                        &processed_rows,
                        Message::Board {
                            target,
                            url: plan.url,
                            result,
                            observed_at,
                        },
                    ) {
                        return;
                    }
                }
                Err(e) => {
                    let result = Err(FetchFailure::Network(e.to_string()));
                    if !send_bounded(
                        &tx,
                        &processed_rows,
                        Message::Board {
                            target,
                            url: String::new(),
                            result,
                            observed_at: crate::now(),
                        },
                    ) {
                        return;
                    }
                }
            }
        }
        let _ = send_bounded(&tx, &processed_rows, Message::Done);
    }).map_err(|error| format!("Could not start the board discovery worker: {error}"))?;
    let reserve = || -> Result<(), String> {
        if let Some(workspace) = workspace {
            let content =
                Checkpoint::encode(&next.id, next.binding.as_deref(), &next.progress("running"))?;
            if !workspace
                .begin_board_discovery_checkpoint(&content, jobicy_at)
                .map_err(|error| format!("Could not save board discovery admission: {error}"))?
            {
                return Err(
                    "Jobicy search is limited to once per hour; existing results remain available"
                        .into(),
                );
            }
        }
        Ok(())
    };
    if let Err(error) = reserve() {
        drop(admit);
        let _ = worker.join();
        return Err(error);
    }
    if admit.send(()).is_err() {
        let _ = worker.join();
        return Err("The board discovery worker stopped before admission completed".into());
    }
    *task = Some(next);
    Ok(())
}
fn listing_response_status(
    target: &DiscoveryTarget,
    result: &Result<String, FetchFailure>,
    checked_url: &str,
) -> &'static str {
    let Ok(body) = result else {
        return "unavailable";
    };
    let parsed = waypoint_workspace::parse_discovery_payload(&target.source, &target.board, body);
    match parsed {
        Ok(jobs) if jobs.iter().any(|job| job.source_url == checked_url) => "found",
        Ok(_) => "not_seen",
        Err(_) => "unavailable",
    }
}

/// Collects available discovery results for the matching task into the supplied workspace and
/// returns progress or terminal evidence, or replays a saved completed run.
///
/// # Errors
/// Reports unknown run, unavailable state or workspace collection failure.
pub fn poll(id: &str, ws: &mut Workspace) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Discovery task unavailable")?;
    let Some(task) = tasks.as_mut().filter(|t| t.id == id) else {
        return completed_for(ws, id)?
            .map(|run| run.result)
            .ok_or_else(|| "Discovery run not found".into());
    };
    match task.rx.try_recv() {
        Ok(Message::Board {
            target,
            url,
            result,
            observed_at,
        }) => {
            let rate_limited =
                matches!(&result, Err(FetchFailure::Network(message)) if message == "http 429");
            let listing_check = task.listing.as_ref().map(|(job_id, checked_url)| {
                let still_current = waypoint_domain::JobIdentityId::new(job_id)
                    .ok()
                    .and_then(|id| ws.job(&id).ok().flatten())
                    .is_some_and(|job| {
                        job.canonical_url.as_deref() == Some(checked_url)
                            && DiscoveryTarget::for_listing(&job).as_ref() == Some(&target)
                    });
                let status = if !still_current {
                    "changed"
                } else {
                    listing_response_status(&target, &result, checked_url)
                };
                json!({"job_id":job_id,"status":status})
            });
            let more = if target.source == "jobicy" {
                result
                    .as_ref()
                    .ok()
                    .and_then(|body| serde_json::from_str::<Value>(body).ok())
                    .and_then(|data| data.get("hasMore").and_then(Value::as_bool))
            } else {
                None
            };
            let report = ws.import_fetched_board_with_progress(
                &target,
                &url,
                result,
                observed_at,
                || {
                    task.processed_rows.fetch_add(1, Ordering::Relaxed);
                },
                |outcome| {
                    let mut summary = outcome.summary();
                    if rate_limited {
                        summary.push_str(
                            ". This provider asked us to slow down (HTTP 429). We skipped its remaining boards.",
                        );
                    }
                    let report = json!({
                        "source": target.source, "board": target.board, "summary": summary,
                        "coverage": outcome.coverage, "parsed": outcome.parsed,
                        "rejected_urls": outcome.rejected_urls,
                        "unresolved_postings": outcome.unresolved_postings + outcome.unresolved_greenhouse_postings,
                        "has_more": more, "listing_check": listing_check
                    });
                    let checkpoint = task.next_checkpoint(&report).map_err(WorkspaceError::Journal)?;
                    Ok((report, checkpoint))
                },
            );
            let Ok(report) = report else {
                let result = task.checkpoint_failed();
                return finish(&mut tasks, result);
            };
            task.history.push(report.clone());
            let mut progress = task.progress("running");
            for key in ["source", "board", "summary", "coverage", "has_more"] {
                progress[key] = report[key].clone();
            }
            Ok(progress)
        }
        Ok(Message::Skipped(target)) => {
            let report = json!({"source":target.source,"board":target.board,"summary":"Not attempted: this provider returned HTTP 429 earlier in this run.","skipped":"rate_limited"});
            let saved = task.next_checkpoint(&report).and_then(|checkpoint| {
                if let Some(content) = checkpoint {
                    ws.save_board_discovery_checkpoint(&content)
                        .map_err(|error| error.to_string())?;
                }
                Ok(())
            });
            if saved.is_err() {
                let result = task.checkpoint_failed();
                return finish(&mut tasks, result);
            }
            task.history.push(report);
            Ok(task.progress("running"))
        }
        Err(TryRecvError::Empty) => Ok(task.progress("running")),
        terminal => {
            let cancelled = task.cancel.load(Ordering::Acquire);
            let mut result = if matches!(terminal, Ok(Message::Done)) || cancelled {
                let mut result = task.progress("complete");
                result["cancelled"] = json!(cancelled);
                result
            } else {
                let mut result = task.progress("failed");
                result["error"] = json!("Discovery worker stopped before completion");
                result
            };
            if task.save(ws, &result).is_err() {
                result = task.checkpoint_failed();
            }
            finish(&mut tasks, result)
        }
    }
}

fn finish(tasks: &mut Option<Task>, result: Value) -> Result<Value, String> {
    let task = tasks.take().ok_or("Discovery run not found")?;
    *COMPLETED.lock().map_err(|_| "Discovery task unavailable")? =
        Some(Checkpoint::new(task.id, task.binding, result.clone()));
    Ok(result)
}

/// Drain at most one result on the workspace-owning thread even when the UI
/// is closed. Completed results remain available through `poll` and `pending`.
pub fn collect_background(ws: &mut Workspace) -> Result<(), String> {
    // A concurrently running in-process server must not import a direct
    // lifecycle fixture's results into a different workspace. Its next
    // scheduled collection can proceed when the fixture releases the slot.
    #[cfg(test)]
    let _fixture = match TASK_FIXTURE_LOCK.try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::WouldBlock) => return Ok(()),
        Err(std::sync::TryLockError::Poisoned(_)) => {
            return Err("Discovery fixture unavailable".into())
        }
    };
    collect_background_inner(ws)
}

/// Drains one message from the task into its owning workspace. Direct
/// lifecycle fixtures call this while holding their fixture lock.
/// # Errors
/// Reports unavailable task state or a collection failure.
fn collect_background_inner(ws: &mut Workspace) -> Result<(), String> {
    let id = TASK
        .lock()
        .map_err(|_| "Discovery task unavailable")?
        .as_ref()
        .map(|task| task.id.clone());
    if let Some(id) = id {
        poll(&id, ws)?;
    }
    Ok(())
}
/// Requests cancellation of the exact active discovery run without waiting for the worker.
///
/// # Errors
/// Reports unavailable state or unknown task.
pub fn cancel(id: &str) -> Result<(), String> {
    let tasks = TASK.lock().map_err(|_| "Discovery task unavailable")?;
    let task = tasks
        .as_ref()
        .filter(|t| t.id == id)
        .ok_or("Discovery run not found")?;
    task.cancel.store(true, Ordering::Release);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_workspace::StaticFetcher;

    /// Collects the task identified by `id` on the workspace thread until it
    /// finishes. A new report resets the watchdog for the next delivery.
    fn finished(id: &str, ws: &mut Workspace) -> Value {
        let mut processed = 0;
        let mut deadline = Instant::now() + REPORT_DELIVERY_TIMEOUT;
        loop {
            let result = poll(id, ws).unwrap();
            if result["status"] != "running" {
                return result;
            }
            let count = result["processed"].as_u64().unwrap();
            if count > processed {
                processed = count;
                deadline = Instant::now() + REPORT_DELIVERY_TIMEOUT;
            }
            assert!(
                Instant::now() < deadline,
                "Discovery task {id} stopped making progress: {result}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn board_fixture(board: &str, posting: u64) -> Message {
        let target = DiscoveryTarget::new("greenhouse", board);
        let url = waypoint_connectors::discovery_plan(
            &waypoint_workspace::default_registry(),
            &target.source,
            &target.board,
        )
        .unwrap()
        .url;
        let result = Ok(json!([{
            "id":posting,"title":"Fictional engineer","location":{"name":"Berlin"},
            "absolute_url":format!("https://job-boards.greenhouse.io/{board}/jobs/{posting}")
        }])
        .to_string());
        Message::Board {
            target,
            url,
            result,
            observed_at: 1_798_000_000,
        }
    }

    #[test]
    fn delivery_timeout_counts_inactivity_even_when_many_rows_were_already_processed() {
        let start = Instant::now();
        let mut deadline = start + REPORT_DELIVERY_TIMEOUT;
        let mut previous = 15;
        let tick = deadline;
        assert!(!delivery_expired(tick, &mut deadline, &mut previous, 16));
        assert_eq!(deadline, tick + REPORT_DELIVERY_TIMEOUT);
        let stalled = deadline;
        assert!(delivery_expired(stalled, &mut deadline, &mut previous, 16));
    }

    #[test]
    fn completed_board_reports_reopen_with_their_original_attribution_and_counts() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let Message::Board {
            target,
            url,
            result,
            ..
        } = board_fixture("reported", 123)
        else {
            unreachable!();
        };
        let fetcher = StaticFetcher::default().route(&url, &result.unwrap());
        let id = "board-report-reopen";
        start_with_fetcher(
            id.into(),
            vec![target],
            Arc::new(fetcher),
            Some(&mut ws),
            None,
        )
        .unwrap();
        let result = finished(id, &mut ws);
        assert_eq!(result["status"], "complete");
        assert_eq!(result["processed"], 1);
        assert_eq!(result["history"][0]["board"], "reported");
        assert_eq!(result["history"][0]["parsed"], 1);
        assert_eq!(result["history"][0]["rejected_urls"], 0);
        assert_eq!(result["history"][0]["coverage"]["sources"][0]["results"], 1);
        assert_eq!(ws.job_count().unwrap(), 1);
        COMPLETED.lock().unwrap().take();
        drop(ws);

        let mut reopened = Workspace::open(directory.path()).unwrap();
        assert_eq!(
            pending(&reopened).unwrap(),
            json!({"active":false,"last":{"task_id":id,"result":result}})
        );
        assert_eq!(poll(id, &mut reopened).unwrap(), result);
        assert_eq!(reopened.job_count().unwrap(), 1);
    }

    #[test]
    fn exact_board_admission_replays_active_retained_and_interrupted_checkpoints() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        use std::sync::atomic::AtomicUsize;
        struct Counted {
            routes: StaticFetcher,
            calls: Arc<AtomicUsize>,
        }
        impl Fetcher for Counted {
            fn get(&self, url: &str) -> Result<String, FetchFailure> {
                self.calls.fetch_add(1, Ordering::AcqRel);
                self.routes.get(url)
            }
        }
        const REQUEST_ID: &str = "b-0123456789abcdef0123456789abcdef";
        const ID: &str = "discovery-b-0123456789abcdef0123456789abcdef";
        let Message::Board {
            target,
            url,
            result,
            ..
        } = board_fixture("admission", 245)
        else {
            unreachable!();
        };
        let targets = vec![target];
        let binding = request_binding(&targets, None, None);
        let listing = (
            "fictional-job".into(),
            "https://example.invalid/listing".into(),
        );
        assert_ne!(
            binding,
            request_binding(&targets, Some("different-plan"), None)
        );
        assert_ne!(binding, request_binding(&targets, None, Some(&listing)));
        let mut ordered = targets.clone();
        ordered.push(DiscoveryTarget::new("lever", "fictional"));
        let ordered_binding = request_binding(&ordered, None, None);
        ordered.reverse();
        assert_ne!(ordered_binding, request_binding(&ordered, None, None));
        let calls = Arc::new(AtomicUsize::new(0));
        let fetcher = Arc::new(Counted {
            routes: StaticFetcher::default().route(&url, &result.unwrap()),
            calls: calls.clone(),
        });
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(dir.path()).unwrap();
        start_bound_with_fetcher(
            ID.into(),
            targets.clone(),
            fetcher.clone(),
            Some(&mut ws),
            None,
            Some(binding.clone()),
        )
        .unwrap();
        let initial = ws.latest_board_discovery_checkpoint().unwrap().unwrap();
        let initial_json: Value = serde_json::from_str(&initial).unwrap();
        assert_eq!(initial_json["version"], 3);
        assert_eq!(initial_json["binding"], binding);
        // An exact HTTP replay while the fixture owns an active slot
        // cannot start a real source fetch. It must return the same ID.
        let mut reply = Vec::new();
        crate::serve_request(
            &mut reply,
            crate::http_server::Request {
                method: "POST".into(),
                path: "/api/discover/start".into(),
                filename: String::new(),
                body: serde_json::to_vec(&json!({"targets":targets,"request_id":REQUEST_ID}))
                    .unwrap(),
            },
            &mut ws,
            &mut None,
            None,
        )
        .unwrap();
        let reply = String::from_utf8(reply).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(reply.split_once("\r\n\r\n").unwrap().1).unwrap(),
            json!({"task_id":ID})
        );
        let changed = vec![DiscoveryTarget::new("greenhouse", "different")];
        let mismatch = "Board discovery request belongs to different inputs";
        assert_eq!(
            start_bound_with_fetcher(
                ID.into(),
                changed.clone(),
                fetcher.clone(),
                Some(&mut ws),
                None,
                Some(request_binding(&changed, None, None))
            )
            .unwrap_err(),
            mismatch
        );
        assert_eq!(
            ws.latest_board_discovery_checkpoint().unwrap().as_deref(),
            Some(initial.as_str())
        );
        let result = finished(ID, &mut ws);
        assert_eq!(result["status"], "complete");
        assert_eq!(result["processed"], 1);
        assert_eq!(ws.job_count().unwrap(), 1);
        assert_eq!(calls.load(Ordering::Acquire), 1);
        let terminal = ws.latest_board_discovery_checkpoint().unwrap().unwrap();
        start_bound_with_fetcher(
            ID.into(),
            targets.clone(),
            fetcher.clone(),
            Some(&mut ws),
            None,
            Some(binding.clone()),
        )
        .unwrap();
        assert_eq!(poll(ID, &mut ws).unwrap(), result);
        assert_eq!(
            ws.latest_board_discovery_checkpoint().unwrap().as_deref(),
            Some(terminal.as_str())
        );
        COMPLETED.lock().unwrap().take();
        drop(ws);
        let mut reopened = Workspace::open(dir.path()).unwrap();
        let durable = Checkpoint::latest(&reopened).unwrap().unwrap();
        assert_eq!(durable.binding.as_deref(), Some(binding.as_str()));
        assert_eq!(durable.result, result);
        // A previous cached result must not obscure or replace the exact
        // latest durable admission after workspace reopen.
        *COMPLETED.lock().unwrap() = Some(Checkpoint::new(
            "previous".into(),
            None,
            json!({"status":"complete"}),
        ));
        start_bound_with_fetcher(
            ID.into(),
            targets.clone(),
            fetcher.clone(),
            Some(&mut reopened),
            None,
            Some(binding.clone()),
        )
        .unwrap();
        assert_eq!(poll(ID, &mut reopened).unwrap(), result);
        assert_eq!(
            start_bound_with_fetcher(
                ID.into(),
                changed.clone(),
                fetcher.clone(),
                Some(&mut reopened),
                None,
                Some(request_binding(&changed, None, None))
            )
            .unwrap_err(),
            mismatch
        );
        assert_eq!(reopened.job_count().unwrap(), 1);
        assert_eq!(calls.load(Ordering::Acquire), 1);
        COMPLETED.lock().unwrap().take();
        // Simulate a fresh workspace with only the original admission
        // checkpoint: its run stopped before recording any report.
        let mut interrupted = Workspace::in_memory().unwrap();
        interrupted
            .save_board_discovery_checkpoint(&initial)
            .unwrap();
        start_bound_with_fetcher(
            ID.into(),
            targets,
            fetcher,
            Some(&mut interrupted),
            None,
            Some(binding),
        )
        .unwrap();
        let interrupted_result = poll(ID, &mut interrupted).unwrap();
        assert_eq!(interrupted_result["status"], "failed");
        assert_eq!(interrupted_result["processed"], 0);
        assert_eq!(interrupted.job_count().unwrap(), 0);
        assert_eq!(calls.load(Ordering::Acquire), 1);
        assert_eq!(
            interrupted
                .latest_board_discovery_checkpoint()
                .unwrap()
                .as_deref(),
            Some(initial.as_str())
        );
        let mut malformed = initial_json;
        malformed["binding"] = json!("not-a-digest");
        interrupted
            .save_board_discovery_checkpoint(&malformed.to_string())
            .unwrap();
        assert_eq!(
            Checkpoint::latest(&interrupted).err().unwrap(),
            INVALID_CHECKPOINT
        );
    }

    #[test]
    fn stopping_keeps_the_current_fetch_when_a_previous_report_is_queued() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        struct HeldBoard {
            routes: StaticFetcher,
            held_url: String,
            fetched: mpsc::Sender<String>,
            release: Mutex<Receiver<()>>,
        }
        impl Fetcher for HeldBoard {
            fn get(&self, url: &str) -> Result<String, FetchFailure> {
                self.fetched.send(url.to_owned()).unwrap();
                if url == self.held_url {
                    self.release
                        .lock()
                        .unwrap()
                        .recv_timeout(REPORT_DELIVERY_TIMEOUT)
                        .unwrap();
                }
                self.routes.get(url)
            }
        }
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let mut targets = Vec::new();
        let mut urls = Vec::new();
        let mut routes = StaticFetcher::default();
        for (board, posting) in [("queued", 123), ("current", 456), ("later", 789)] {
            let Message::Board {
                target,
                url,
                result,
                ..
            } = board_fixture(board, posting)
            else {
                unreachable!();
            };
            routes = routes.route(&url, &result.unwrap());
            targets.push(target);
            urls.push(url);
        }
        let (fetched, fetches) = mpsc::channel();
        let (release, held) = mpsc::channel();
        let id = "board-stop-with-buffered-report";
        start_with_fetcher(
            id.into(),
            targets,
            Arc::new(HeldBoard {
                routes,
                held_url: urls[1].clone(),
                fetched,
                release: Mutex::new(held),
            }),
            Some(&mut ws),
            None,
        )
        .unwrap();
        for url in &urls[..2] {
            assert_eq!(fetches.recv_timeout(REPORT_DELIVERY_TIMEOUT).unwrap(), *url);
        }
        assert_eq!(ws.job_count().unwrap(), 0);
        // Simulate an unrelated in-process server's background collector
        // while the first report is queued in our fixture's task slot.
        let mut unrelated = Workspace::in_memory().unwrap();
        collect_background(&mut unrelated).unwrap();
        assert_eq!(unrelated.job_count().unwrap(), 0);
        assert_eq!(pending(&ws).unwrap()["history"], json!([]));
        cancel(id).unwrap();
        release.send(()).unwrap();
        // The channel is full until collection begins. A worker that discards
        // the in-flight response can exit before the receiver drains it.
        assert_eq!(
            fetches.recv_timeout(Duration::from_millis(500)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        let result = finished(id, &mut ws);
        assert_eq!(result["cancelled"], true);
        assert_eq!(result["total"], 3);
        assert_eq!(result["processed"], 2);
        assert_eq!(result["history"][0]["board"], "queued");
        assert_eq!(result["history"][1]["board"], "current");
        assert_eq!(
            fetches.recv_timeout(REPORT_DELIVERY_TIMEOUT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        assert_eq!(ws.job_count().unwrap(), 2);
        COMPLETED.lock().unwrap().take();
        drop(ws);
        let mut reopened = Workspace::open(directory.path()).unwrap();
        assert_eq!(poll(id, &mut reopened).unwrap(), result);
        assert_eq!(reopened.job_count().unwrap(), 2);
    }

    #[test]
    fn restarted_discovery_exposes_only_the_recorded_board_prefix() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        for fail_checkpoint in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let mut ws = Workspace::open(directory.path()).unwrap();
            let id = "board-report-prefix";
            let (sender, rx) = mpsc::sync_channel(1);
            let task = Task {
                id: id.into(),
                binding: None,
                rx,
                cancel: Arc::new(AtomicBool::new(false)),
                processed_rows: Arc::default(),
                total: 2,
                history: Vec::new(),
                listing: None,
                durable: true,
            };
            task.save(&ws, &task.progress("running")).unwrap();
            *TASK.lock().unwrap() = Some(task);
            sender.send(board_fixture("first-board", 123)).unwrap();
            let prefix = poll(id, &mut ws).unwrap();
            assert_eq!(prefix["processed"], 1);
            assert_eq!(ws.job_count().unwrap(), 1);
            if fail_checkpoint {
                let fault = rusqlite::Connection::open(ws.db_path.as_ref().unwrap()).unwrap();
                fault
                    .execute_batch(
                        "CREATE TRIGGER reject_board_receipt BEFORE UPDATE ON meta
                     WHEN NEW.key='latest_board_discovery'
                     BEGIN SELECT RAISE(ABORT,'fictional board checkpoint failure'); END;",
                    )
                    .unwrap();
                sender.send(board_fixture("second-board", 456)).unwrap();
                let failed = poll(id, &mut ws).unwrap();
                assert_eq!(failed["status"], "failed");
                assert_eq!(failed["error"], CHECKPOINT_FAILED);
                assert_eq!(failed["history"], prefix["history"]);
                assert_eq!(ws.job_count().unwrap(), 1);
            }
            drop(sender);
            TASK.lock().unwrap().take();
            COMPLETED.lock().unwrap().take();
            drop(ws);

            let mut reopened = Workspace::open(directory.path()).unwrap();
            let pending = pending(&reopened).unwrap();
            assert_eq!(pending["active"], false);
            assert_eq!(pending["last"]["task_id"], id);
            let result = poll(id, &mut reopened).unwrap();
            assert_eq!(result, pending["last"]["result"]);
            assert_eq!(result["status"], "failed");
            assert_eq!(result["processed"], 1);
            assert_eq!(result["total"], 2);
            assert_eq!(result["history"], prefix["history"]);
            assert!(result["error"]
                .as_str()
                .unwrap()
                .contains("Only the recorded boards"));
            assert_eq!(reopened.job_count().unwrap(), 1);
        }
    }

    #[test]
    fn old_partial_discovery_preserves_uncertainty_about_unrecorded_imports() {
        let ws = Workspace::in_memory().unwrap();
        let checkpoint = json!({"version":1,"task_id":"legacy","result":{
            "status":"running","total":2,"processed":1,"skipped":0,
            "history":[{"source":"greenhouse","board":"fictional"}]}});
        ws.save_board_discovery_checkpoint(&checkpoint.to_string())
            .unwrap();
        let result = Checkpoint::latest(&ws).unwrap().unwrap().result;
        assert_eq!(result["processed"], 1);
        assert!(result["error"]
            .as_str()
            .unwrap()
            .contains("may already be saved"));
    }

    #[test]
    fn rate_limit_skips_same_source_and_continues_other_providers() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        use std::sync::atomic::AtomicUsize;
        struct RateLimited(Arc<AtomicUsize>);
        impl Fetcher for RateLimited {
            fn get(&self, url: &str) -> Result<String, FetchFailure> {
                self.0.fetch_add(1, Ordering::Relaxed);
                if url.starts_with("https://api.eu.lever.co/") {
                    Err(FetchFailure::Network("http 429".into()))
                } else {
                    Ok("[]".into())
                }
            }
        }
        let calls = Arc::new(AtomicUsize::new(0));
        start_with_fetcher(
            "rate-limit".into(),
            vec![
                DiscoveryTarget::new("lever-eu", "one"),
                DiscoveryTarget::new("lever", "two"),
                DiscoveryTarget::new("greenhouse", "three"),
            ],
            Arc::new(RateLimited(calls.clone())),
            None,
            None,
        )
        .unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let result = finished("rate-limit", &mut ws);
        assert_eq!(result["status"], "complete");
        assert_eq!(result["processed"], 3);
        assert_eq!(result["skipped"], 1);
        assert_eq!(result["total"], 3);
        assert_eq!(result["history"][1]["skipped"], "rate_limited");
        assert_eq!(result["history"][2]["source"], "greenhouse");
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }
    #[test]
    fn listing_response_checks_exact_url_without_guessing_closure() {
        let target = DiscoveryTarget::new("greenhouse", "fixture");
        let body = Ok(r#"[{"id":1,"title":"Engineer","location":{"name":"Berlin"},"absolute_url":"https://example.org/job"}]"#.to_string());
        assert_eq!(
            listing_response_status(&target, &body, "https://example.org/job"),
            "found"
        );
        assert_eq!(
            listing_response_status(&target, &body, "https://example.org/other"),
            "not_seen"
        );
        assert_eq!(
            listing_response_status(&target, &Ok("not json".into()), "https://example.org/job"),
            "unavailable"
        );
        assert_eq!(
            listing_response_status(
                &target,
                &Err(FetchFailure::Network("fixture".into())),
                "https://example.org/job"
            ),
            "unavailable"
        );
    }

    #[test]
    fn buffered_board_keeps_its_fetch_time_when_polled() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        let target = DiscoveryTarget::new("greenhouse", "fixture");
        let registry = waypoint_workspace::default_registry();
        let plan =
            waypoint_connectors::discovery_plan(&registry, &target.source, &target.board).unwrap();
        let (sender, receiver) = mpsc::sync_channel(1);
        assert!(sender.send(Message::Board {
            target, url: plan.url,
            result: Ok(r#"[{"id":123,"title":"Engineer","location":{"name":"Berlin"},"absolute_url":"https://example.org/job"}]"#.into()),
            observed_at: 1750000000,
        }).is_ok());
        let id = "buffered-observation";
        *TASK.lock().unwrap() = Some(Task {
            id: id.into(),
            binding: None,
            rx: receiver,
            cancel: Arc::new(AtomicBool::new(false)),
            processed_rows: Arc::default(),
            total: 1,
            history: Vec::new(),
            listing: None,
            durable: false,
        });
        let mut ws = Workspace::in_memory().unwrap();
        let result = poll(id, &mut ws).unwrap();
        assert!(sender.send(Message::Done).is_ok());
        assert_eq!(poll(id, &mut ws).unwrap()["status"], "complete");
        assert_eq!(
            result["coverage"]["sources"][0]["last_checked"],
            "1750000000"
        );
        let job = ws.jobs().unwrap().remove(0);
        assert_eq!(job.first_seen.as_deref(), Some("1750000000"));
        assert_eq!(job.last_seen.as_deref(), Some("1750000000"));
    }

    #[test]
    fn background_results_are_persisted_incrementally() {
        let _guard = TASK_FIXTURE_LOCK.lock().unwrap();
        let target = DiscoveryTarget::new("greenhouse", "fixture");
        let plan = waypoint_connectors::discovery_plan(
            &waypoint_workspace::default_registry(),
            "greenhouse",
            "fixture",
        )
        .unwrap();
        let fetcher=StaticFetcher::default().route(&plan.url,r#"[{"id":123,"title":"Engineer","location":{"name":"Remote"},"absolute_url":"https://job-boards.greenhouse.io/fixture/jobs/123"}]"#);
        let failed_target = DiscoveryTarget::new("lever", "missing");
        start_with_fetcher(
            "fixture".into(),
            vec![target, failed_target],
            Arc::new(fetcher),
            None,
            None,
        )
        .unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        assert_eq!(pending(&ws).unwrap()["task_id"], "fixture");
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut seen = false;
        let mut degraded = false;
        loop {
            let result = poll("fixture", &mut ws).unwrap();
            if result.get("summary").is_some() {
                seen = true;
                assert_eq!(ws.job_count().unwrap(), 1);
                if result["source"] == "lever" {
                    degraded = result["summary"]
                        .as_str()
                        .unwrap()
                        .contains("Incomplete results for 1 of 1 source");
                }
            }
            if result["status"] == "complete" {
                assert_eq!(result["history"].as_array().unwrap().len(), 2);
                assert_eq!(result["history"][0]["source"], "greenhouse");
                assert_eq!(result["history"][1]["source"], "lever");
                assert_eq!(poll("fixture", &mut ws).unwrap(), result);
                assert_eq!(pending(&ws).unwrap()["active"], false);
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(seen);
        assert!(degraded);
        let saved = ws.jobs().unwrap().into_iter().next().unwrap();
        let listing_id = saved.id.as_str().to_owned();
        let listing_url = saved.canonical_url.unwrap();
        let target = DiscoveryTarget::new("greenhouse", "fixture");
        let fetcher = StaticFetcher::default().route(&plan.url, r#"[{"id":123,"title":"Engineer","location":{"name":"Remote"},"absolute_url":"https://job-boards.greenhouse.io/fixture/jobs/123"}]"#);
        start_with_fetcher(
            "listing-check".into(),
            vec![target],
            Arc::new(fetcher),
            None,
            Some((listing_id.clone(), listing_url)),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let result = poll("listing-check", &mut ws).unwrap();
            if result["status"] == "complete" {
                assert_eq!(result["history"][0]["listing_check"]["job_id"], listing_id);
                assert_eq!(result["history"][0]["listing_check"]["status"], "found");
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        let background_target = DiscoveryTarget::new("greenhouse", "background");
        let background_plan = waypoint_connectors::discovery_plan(
            &waypoint_workspace::default_registry(),
            "greenhouse",
            "background",
        )
        .unwrap();
        let background_fetcher = StaticFetcher::default().route(&background_plan.url,
            r#"[{"id":124,"title":"Scientist","location":{"name":"Remote"},"absolute_url":"https://example.com/other-job"}]"#);
        start_with_fetcher(
            "background".into(),
            vec![background_target],
            Arc::new(background_fetcher),
            None,
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            collect_background_inner(&mut ws).unwrap();
            if pending(&ws).unwrap()["active"] == false {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(ws.job_count().unwrap(), 2);
        assert_eq!(pending(&ws).unwrap()["last"]["task_id"], "background");
        assert_eq!(poll("background", &mut ws).unwrap()["status"], "complete");
        let jobicy = DiscoveryTarget::new("jobicy", "materials engineer");
        let plan = waypoint_connectors::discovery_plan(
            &waypoint_workspace::default_registry(),
            "jobicy",
            "materials engineer",
        )
        .unwrap();
        let fetcher=StaticFetcher::default().route(&plan.url,r#"{"success":true,"hasMore":true,"jobs":[{"id":44,"url":"https://jobicy.com/jobs/44-example","jobTitle":"Materials engineer","companyName":"Fixture","jobGeo":"Europe","jobExcerpt":"Research"}]}"#);
        const JOBICY_ID: &str = "discovery-b-abcdef0123456789abcdef0123456789";
        let jobicy_binding = request_binding(std::slice::from_ref(&jobicy), None, None);
        start_bound_with_fetcher(
            JOBICY_ID.into(),
            vec![jobicy.clone()],
            Arc::new(fetcher.clone()),
            Some(&mut ws),
            None,
            Some(jobicy_binding.clone()),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let result = poll(JOBICY_ID, &mut ws).unwrap();
            if result.get("summary").is_some() {
                assert_eq!(result["has_more"], true);
                assert_eq!(ws.job_count().unwrap(), 3);
                let job = ws
                    .jobs()
                    .unwrap()
                    .into_iter()
                    .find(|j| j.source == "jobicy")
                    .unwrap();
                assert_eq!(
                    job.canonical_url.as_deref(),
                    Some("https://jobicy.com/jobs/44-example")
                );
            }
            if result["status"] == "complete" {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        let jobicy_checkpoint = ws.latest_board_discovery_checkpoint().unwrap().unwrap();
        assert!(!jobicy_checkpoint.contains("materials engineer"));
        // Replaying the same ID must bypass the provider reservation,
        // which still refuses a genuinely new request below.
        start_bound_with_fetcher(
            JOBICY_ID.into(),
            vec![jobicy.clone()],
            Arc::new(fetcher.clone()),
            Some(&mut ws),
            None,
            Some(jobicy_binding),
        )
        .unwrap();
        assert_eq!(pending(&ws).unwrap()["active"], false);
        assert_eq!(
            ws.latest_board_discovery_checkpoint().unwrap().as_deref(),
            Some(jobicy_checkpoint.as_str())
        );
        assert_eq!(
            Checkpoint::latest(&ws).unwrap().unwrap().result["history"][0]["board"],
            "Remote listings"
        );
        assert!(start_with_fetcher(
            "again".into(),
            vec![jobicy],
            Arc::new(fetcher),
            Some(&mut ws),
            None
        )
        .is_err());
        assert_eq!(
            ws.latest_board_discovery_checkpoint().unwrap().as_deref(),
            Some(jobicy_checkpoint.as_str())
        );
        let (sender, rx) = mpsc::sync_channel(1);
        drop(sender);
        *TASK.lock().unwrap() = Some(Task {
            id: "interrupted".into(),
            binding: None,
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            processed_rows: Arc::default(),
            total: 2,
            history: vec![json!({"source":"greenhouse","board":"fixture","summary":"1 saved"})],
            listing: None,
            durable: false,
        });
        let failed = poll("interrupted", &mut ws).unwrap();
        assert_eq!(failed["status"], "failed");
        assert_eq!(failed["history"].as_array().unwrap().len(), 1);
        assert_eq!(poll("interrupted", &mut ws).unwrap(), failed);
    }
}

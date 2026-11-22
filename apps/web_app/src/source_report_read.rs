//! Verify saved page evidence and archive drafts without holding the workspace owner.
use super::{capture_child, status, SelectedReport, Status};
use crate::attempt_record::SourcePage;
use crate::http_server::{Request, Response, Server};
use crate::source_answer::{self, Completion, DraftFile, DraftHistory};
use processkit::{ProcessGroup, ProcessGroupOptions};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::Duration,
};
use tokio::{io::AsyncReadExt, time};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

pub(crate) const WORKER_FLAG: &str = "--job-source-report-worker";
const WORKSPACE_ROOT: &str = "WAYPOINT_SOURCE_REPORT_WORKSPACE";
const INPUT_BYTES: usize = source_answer::DRAFT_BYTES + 64 * 1024;
const OUTPUT_BYTES: usize = super::SOURCE_SUMMARY_BYTES + source_answer::DRAFT_HISTORY_BYTES + 4096;
const WORKER_MEMORY: u64 = 512 * 1024 * 1024;
// Leave room in the HTTP deadline to verify exit and return an explicit result.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const WAITERS: usize = 3;
const REPORT_UNAVAILABLE: &str =
    "The saved page report could not be verified. Available files remain in the application record.";
const EXIT_UNCONFIRMED: &str = "The report reader could not be closed. Reopen Smart Jobseeker.";

struct Outcome {
    result: Result<DiskResult, String>,
    exit_verified: bool,
}

type DiskResult = Result<Evidence, String>;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    report: Value,
    drafts: Option<DraftHistory>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DiskRequest {
    source: SourcePage,
    operation: Operation,
}

#[derive(Deserialize, Serialize)]
enum Operation {
    Inspect,
    DraftHistory {
        number: usize,
    },
    Archive {
        report_digest: Sha256Digest,
        draft: DraftFile,
    },
}

impl DiskRequest {
    fn execute(self, root: &Path) -> DiskResult {
        let (directory, report) = self.source.read(root)?;
        let drafts = match self.operation {
            Operation::Inspect => None,
            Operation::DraftHistory { number } => Some(source_answer::read_drafts(
                &directory,
                &self.source.attempt,
                number,
            )?),
            Operation::Archive {
                report_digest,
                draft,
            } => {
                if report_digest != Sha256Digest::of(&report.to_string()) {
                    return Err("The saved question changed before the draft was saved".into());
                }
                draft.save(&directory)?;
                None
            }
        };
        Ok(Evidence { report, drafts })
    }
}

enum Reply {
    Status(SelectedReport),
    Details(SourcePage),
    Question {
        source: SourcePage,
        number: usize,
        action: AnswerAction,
    },
}

enum AnswerAction {
    Review,
    Start {
        expected_digest: String,
    },
    Finish {
        task: String,
    },
    Archived {
        task: String,
        draft_digest: Sha256Digest,
    },
}

enum ResponsePlan {
    Immediate(Value),
    Deferred(Box<(DiskRequest, Reply)>),
}

impl ResponsePlan {
    fn deferred(request: DiskRequest, reply: Reply) -> Self {
        Self::Deferred(Box::new((request, reply)))
    }
}

fn plan(ws: &Workspace, path: &str, bytes: &[u8]) -> Result<ResponsePlan, String> {
    let body: Value = serde_json::from_slice(bytes).map_err(|_| "invalid JSON")?;
    if matches!(path, "/api/job-source/pending" | "/api/job-source/status") {
        let id = if path == "/api/job-source/status" {
            Some(
                body["task_id"]
                    .as_str()
                    .ok_or("Missing page-copy identity")?,
            )
        } else {
            None
        };
        return match status(ws, id)? {
            Status::Immediate(value) => Ok(ResponsePlan::Immediate(value)),
            Status::Report(report) => {
                let source = SourcePage::committed(&report.run);
                Ok(ResponsePlan::deferred(
                    DiskRequest {
                        source,
                        operation: Operation::Inspect,
                    },
                    Reply::Status(report),
                ))
            }
        };
    }
    let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job identity")?)
        .map_err(|error| error.to_string())?;
    let attempt = body["attempt_id"]
        .as_str()
        .ok_or("Missing page-copy identity")?;
    if path == "/api/attempts/source-page-details" {
        ws.job(&job)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        let source = SourcePage::select(ws, &job, attempt)?;
        return Ok(ResponsePlan::deferred(
            DiskRequest {
                source: source.clone(),
                operation: Operation::Inspect,
            },
            Reply::Details(source),
        ));
    }
    let number = body["number"]
        .as_u64()
        .filter(|n| (1..=256).contains(n))
        .ok_or("Choose an observed question")? as usize;
    if path == "/api/job-source/answer-status" {
        let task = body["task_id"].as_str().ok_or("Missing answer task")?;
        let answer = source_answer::poll(&job, attempt, number, task)?;
        if answer["status"] != "complete" {
            return Ok(ResponsePlan::Immediate(answer));
        }
        let source = SourcePage::select(ws, &job, attempt)?;
        return Ok(ResponsePlan::deferred(
            DiskRequest {
                source: source.clone(),
                operation: Operation::Inspect,
            },
            Reply::Question {
                source,
                number,
                action: AnswerAction::Finish {
                    task: task.to_owned(),
                },
            },
        ));
    }
    source_answer::shortlisted_job(ws, &job)?;
    let source = SourcePage::select(ws, &job, attempt)?;
    let (operation, action) = if path == "/api/job-source/question" {
        (Operation::DraftHistory { number }, AnswerAction::Review)
    } else {
        (
            Operation::Inspect,
            AnswerAction::Start {
                expected_digest: body["digest"].as_str().unwrap_or_default().to_owned(),
            },
        )
    };
    Ok(ResponsePlan::deferred(
        DiskRequest {
            source: source.clone(),
            operation,
        },
        Reply::Question {
            source,
            number,
            action,
        },
    ))
}

impl Reply {
    fn finish(
        self,
        ws: &Workspace,
        result: Result<DiskResult, String>,
    ) -> Result<ResponsePlan, String> {
        match self {
            Self::Status(selected) => {
                let report = result.and_then(|inner| {
                    inner
                        .map(|evidence| evidence.report)
                        .map_err(|_| REPORT_UNAVAILABLE.to_owned())
                });
                selected.finish(ws, report).map(ResponsePlan::Immediate)
            }
            Self::Details(source) => {
                let evidence = result??;
                Ok(ResponsePlan::Immediate(
                    crate::attempt_record::source_page_projection(
                        ws,
                        &source.job,
                        &source.attempt,
                        evidence.report,
                    ),
                ))
            }
            Self::Question {
                source,
                number,
                action,
            } => action.finish(ws, source, number, result?),
        }
    }
}

impl AnswerAction {
    fn finish(
        self,
        ws: &Workspace,
        source: SourcePage,
        number: usize,
        result: DiskResult,
    ) -> Result<ResponsePlan, String> {
        match self {
            Self::Review | Self::Start { .. } => {
                let evidence = result?;
                let input = source_answer::inputs_from_report(
                    ws,
                    &source.job,
                    &source.attempt,
                    number,
                    &evidence.report,
                )?;
                let value = match self {
                    Self::Review => {
                        let drafts = evidence
                            .drafts
                            .ok_or("Saved drafts could not be verified")?;
                        source_answer::project_context(&input, drafts)
                    }
                    Self::Start { expected_digest } => {
                        source_answer::start(ws, input, Some(&expected_digest))?
                    }
                    _ => unreachable!(),
                };
                Ok(ResponsePlan::Immediate(value))
            }
            Self::Finish { task } => {
                let report = result.map(|evidence| evidence.report);
                let prepared = source_answer::prepare_result(
                    ws,
                    &source.job,
                    &source.attempt,
                    number,
                    &task,
                    report.as_ref().map_err(Clone::clone),
                )?;
                match prepared {
                    Completion::Immediate(value) => Ok(ResponsePlan::Immediate(value)),
                    Completion::Prepared(prepared) => {
                        let report_digest = Sha256Digest::of(&report?.to_string());
                        let draft_digest = prepared.draft.digest();
                        Ok(ResponsePlan::deferred(
                            DiskRequest {
                                source: source.clone(),
                                operation: Operation::Archive {
                                    report_digest,
                                    draft: prepared.draft,
                                },
                            },
                            Reply::Question {
                                source,
                                number,
                                action: Self::Archived { task, draft_digest },
                            },
                        ))
                    }
                }
            }
            Self::Archived { task, draft_digest } => {
                let report = result?.report;
                let prepared = source_answer::prepare_result(
                    ws,
                    &source.job,
                    &source.attempt,
                    number,
                    &task,
                    Ok(&report),
                )?;
                match prepared {
                    Completion::Immediate(value) => Ok(ResponsePlan::Immediate(value)),
                    Completion::Prepared(prepared) if prepared.draft.digest() == draft_digest => {
                        prepared.saved().map(ResponsePlan::Immediate)
                    }
                    Completion::Prepared(_) => {
                        Err("The saved draft no longer matches the current answer".into())
                    }
                }
            }
        }
    }
}

struct Reading {
    request_sha256: String,
    waiters: Vec<(usize, Reply)>,
    cancelled: Arc<AtomicBool>,
    worker: JoinHandle<Outcome>,
}

#[derive(Default)]
pub(crate) struct Pending {
    reading: Option<Reading>,
    exit_unconfirmed: bool,
}

impl Pending {
    pub(crate) fn handle(
        &mut self,
        ws: &Workspace,
        server: &mut Server,
        connection: usize,
        request: &Request,
    ) -> bool {
        if request.method != "POST"
            || !matches!(
                request.path.as_str(),
                "/api/job-source/pending"
                    | "/api/job-source/status"
                    | "/api/attempts/source-page-details"
                    | "/api/job-source/question"
                    | "/api/job-source/answer-start"
                    | "/api/job-source/answer-status"
            )
        {
            return false;
        }
        self.deliver(
            ws,
            server,
            connection,
            plan(ws, &request.path, &request.body),
        );
        true
    }

    fn deliver(
        &mut self,
        ws: &Workspace,
        server: &mut Server,
        connection: usize,
        plan: Result<ResponsePlan, String>,
    ) {
        match plan {
            Ok(ResponsePlan::Immediate(value)) => respond(server, connection, Ok(value)),
            Ok(ResponsePlan::Deferred(pending)) => {
                let (request, reply) = *pending;
                match self.start(ws, connection, request, reply) {
                    Ok(()) => {}
                    Err(error) => send(
                        server,
                        connection,
                        "503 Service Unavailable",
                        json!({"error":error}),
                    ),
                }
            }
            Err(error) => respond(server, connection, Err(error)),
        }
    }

    fn start(
        &mut self,
        ws: &Workspace,
        connection: usize,
        request: DiskRequest,
        reply: Reply,
    ) -> Result<(), String> {
        if self.exit_unconfirmed {
            return Err(EXIT_UNCONFIRMED.into());
        }
        let request = serde_json::to_vec(&request).map_err(|_| "Cannot encode report request")?;
        if request.len() > INPUT_BYTES {
            return Err("Report request exceeds its size limit".into());
        }
        let request_sha256 = waypoint_domain::sha256_hex(&request);
        if let Some(reading) = &mut self.reading {
            if reading.request_sha256 == request_sha256 && reading.waiters.len() < WAITERS {
                reading.waiters.push((connection, reply));
                return Ok(());
            }
            return Err("A saved page report is being checked. Try again shortly.".into());
        }
        let root = ws
            .db_path
            .as_deref()
            .and_then(Path::parent)
            .ok_or("Page copy directory is unavailable")?
            .to_owned();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let worker = std::thread::Builder::new()
            .name("source-report-verification".into())
            .spawn(move || {
                let mut exit_verified = true;
                let result = read(root, request, &stop, &mut exit_verified);
                Outcome {
                    result,
                    exit_verified,
                }
            })
            .map_err(|_| "Cannot start report verification")?;
        self.reading = Some(Reading {
            request_sha256,
            waiters: vec![(connection, reply)],
            cancelled,
            worker,
        });
        Ok(())
    }

    pub(crate) fn poll(&mut self, ws: &Workspace, server: &mut Server) {
        let Some(reading) = &mut self.reading else {
            return;
        };
        reading.waiters.retain(|(id, _)| server.is_handling(*id));
        if reading.waiters.is_empty() {
            reading.cancelled.store(true, Ordering::Release);
        }
        if !reading.worker.is_finished() {
            return;
        }
        let reading = self.reading.take().expect("finished report reader");
        let result = reading.worker.join().unwrap_or_else(|_| Outcome {
            result: Err(EXIT_UNCONFIRMED.into()),
            exit_verified: false,
        });
        if !result.exit_verified {
            self.exit_unconfirmed = true;
            eprintln!("{EXIT_UNCONFIRMED}");
        }
        for (id, reply) in reading.waiters {
            self.deliver(ws, server, id, reply.finish(ws, result.result.clone()));
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(reading) = self.reading.take() {
            reading.cancelled.store(true, Ordering::Release);
            if !reading
                .worker
                .join()
                .is_ok_and(|outcome| outcome.exit_verified)
            {
                eprintln!("{EXIT_UNCONFIRMED}");
            }
        }
    }
}

fn respond(server: &mut Server, id: usize, result: Result<Value, String>) {
    match result {
        Ok(value) => send(server, id, "200 OK", value),
        Err(error) => send(server, id, "400 Bad Request", json!({"error":error})),
    }
}

fn send(server: &mut Server, id: usize, status: &str, value: Value) {
    let mut response = Response::default();
    crate::json_reply(&mut response, status, value);
    if let Err(error) = server.respond(id, response) {
        eprintln!("Local report response failed: {error}");
    }
}

fn read(
    root: PathBuf,
    request: Vec<u8>,
    stop: &AtomicBool,
    exit_verified: &mut bool,
) -> Result<DiskResult, String> {
    let mut memory =
        sysinfo::System::new().map_err(|_| "Cannot sample memory for report verification")?;
    memory.refresh_memory();
    super::host_reserve(
        memory.available_memory().saturating_sub(WORKER_MEMORY),
        memory.total_memory(),
    )
    .map_err(|_| "Report verification is paused to preserve host memory. Try again shortly.")?;
    let exe = std::env::current_exe().map_err(|_| "Cannot locate the report worker")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot start the report worker runtime")?;
    runtime.block_on(async {
        if stop.load(Ordering::Acquire) {
            return Err("The report check was stopped".into());
        }
        let group = ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(WORKER_MEMORY))
            .map_err(|_| "Cannot contain the report worker")?;
        let mut child = capture_child::gated_command(&exe)
            .arg(WORKER_FLAG)
            .env(WORKSPACE_ROOT, root)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot start the report worker")?;
        *exit_verified = false;
        let mut contained = false;
        let result = async {
            let pid = child.id().ok_or("The report worker has no process identity")?;
            group.adopt(&child).map_err(|_| "Cannot assign the report worker to its owned group")?;
            contained = true;
            capture_child::verify_member(&group, pid)?;
            let verify = async {
                capture_child::send(&mut child, &request)
                    .await.map_err(|_| "Cannot request report verification")?;
                let mut output = Vec::new();
                child.stdout.take().ok_or("The report worker has no result pipe")?
                    .take(OUTPUT_BYTES as u64 + 1)
                    .read_to_end(&mut output).await.map_err(|_| REPORT_UNAVAILABLE)?;
                if output.len() > OUTPUT_BYTES {
                    return Err("The verified report exceeds its size limit");
                }
                if !child.wait().await.map_err(|_| REPORT_UNAVAILABLE)?.success() {
                    return Err(REPORT_UNAVAILABLE);
                }
                Ok(output)
            };
            let cancelled = async {
                while !stop.load(Ordering::Acquire) {
                    time::sleep(Duration::from_millis(50)).await;
                }
            };
            tokio::select! {
                output = time::timeout(READ_TIMEOUT, verify) => {
                    output.map_err(|_| "Report verification timed out. Try again to check the saved report.")?
                        .map_err(str::to_owned)
                }
                _ = cancelled => Err("The report check was stopped".into()),
            }
        }.await;
        capture_child::drain(&group, &mut child, contained)
            .await.map_err(|_| EXIT_UNCONFIRMED)?;
        *exit_verified = true;
        serde_json::from_slice(&result?).map_err(|_| REPORT_UNAVAILABLE.into())
    })
}

pub(crate) fn worker_main() -> i32 {
    // The parent releases input only after Job admission. EOF exits before
    // inspecting the workspace, including if the launcher itself is lost.
    let mut bytes = Vec::new();
    if std::io::stdin()
        .take(INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.is_empty()
        || bytes.len() > INPUT_BYTES
    {
        return 1;
    }
    let result = (|| {
        let request: DiskRequest = serde_json::from_slice(&bytes).ok()?;
        let root = PathBuf::from(std::env::var_os(WORKSPACE_ROOT)?);
        if !root.is_absolute() {
            return None;
        }
        let value = request.execute(&root);
        let mut output = std::io::stdout().lock();
        serde_json::to_writer(&mut output, &value).ok()?;
        output.flush().ok()
    })();
    i32::from(result.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_archive_uses_current_revisions_at_acknowledgement() {
        let _guard = crate::answer_task::TEST_LOCK.lock().unwrap();
        let (folder, mut ws, job, report) = source_answer::tests::fixture();
        let attempt = report["attempt_id"].as_str().unwrap();
        let task = "archived-answer-fixture";
        let input = source_answer::inputs_from_report(&ws, &job, attempt, 1, &report).unwrap();
        let original_digest = input.digest.clone();
        crate::answer_task::set_completed_fixture(
            task,
            input,
            json!({"text":"I built a fictional Rust service."}),
        );
        let body = json!({"id":job.as_str(),"attempt_id":attempt,"number":1,"task_id":task});
        let prepare_archive = |ws: &Workspace| {
            let ResponsePlan::Deferred(read) = plan(
                ws,
                "/api/job-source/answer-status",
                &serde_json::to_vec(&body).unwrap(),
            )
            .unwrap() else {
                panic!("A completed answer still requires evidence");
            };
            let (read, reply) = *read;
            let ResponsePlan::Deferred(archive) =
                reply.finish(ws, Ok(read.execute(folder.path()))).unwrap()
            else {
                panic!("Read verification cannot acknowledge publication");
            };
            let (archive, reply) = *archive;
            let request: DiskRequest =
                serde_json::from_slice(&serde_json::to_vec(&archive).unwrap()).unwrap();
            (request.execute(folder.path()), reply)
        };

        let (evidence, reply) = prepare_archive(&ws);
        let ResponsePlan::Immediate(result) = reply.finish(&ws, Ok(evidence)).unwrap() else {
            panic!("Expected a verified archive");
        };
        assert_eq!(result["status"], "complete");
        let directory = crate::attempt_record::attempt_directory(&ws, &job, attempt).unwrap();
        let path = directory.join(result["saved_file"].as_str().unwrap());
        let saved = std::fs::read(&path).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&saved).unwrap()["context_digest"],
            original_digest
        );

        let (evidence, reply) = prepare_archive(&ws);
        ws.add_fact(
            "Confirmed a fictional service upgrade.",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        let ResponsePlan::Immediate(result) = reply.finish(&ws, Ok(evidence)).unwrap() else {
            panic!("A stale answer must finish without another write");
        };
        assert_eq!(result["status"], "failed");
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        let input = source_answer::inputs_from_report(&ws, &job, attempt, 1, &report).unwrap();
        let history = source_answer::read_drafts(&directory, attempt, 1).unwrap();
        assert_eq!(
            source_answer::project_context(&input, history)["drafts"][0]["current"],
            false
        );
    }
}

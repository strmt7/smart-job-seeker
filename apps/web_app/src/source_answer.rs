//! Advisory drafts from saved public questions. No browser, fill plan or grant.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::Read, path::Path};
use waypoint_browser::capture_discovery::PublicFormOutline;
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

pub(crate) const DRAFT_BYTES: usize = 256 * 1024;
const DRAFT_LIMIT: usize = 8;
#[cfg(windows)]
pub(crate) const DRAFT_HISTORY_BYTES: usize = DRAFT_LIMIT * (DRAFT_BYTES + 1024);

fn read_record(path: &Path) -> Result<Value, String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "Saved question record not found")?;
    if !metadata.is_file()
        || crate::recorded_preview::linked(&metadata)
        || metadata.len() > DRAFT_BYTES as u64
    {
        return Err("Invalid saved question record".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(DRAFT_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read saved question record")?;
    if bytes.len() > DRAFT_BYTES {
        return Err("Saved question record exceeds its limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "Invalid saved question record".into())
}

/// Returns the exact saved job when shortlisted or prepared and not held by duplicate review. Does
/// not change the stage.
/// # Errors
/// Reports missing/ineligible job, unresolved duplicate hold or workspace read failure.
pub(crate) fn shortlisted_job(
    ws: &Workspace,
    job: &JobIdentityId,
) -> Result<waypoint_store::StoredJob, String> {
    let selected = ws
        .job(job)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    if !matches!(
        selected.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) {
        return Err("Shortlist this job before preparing answers".into());
    }
    if ws.has_duplicate_hold(job).map_err(|e| e.to_string())? {
        return Err("Review possible duplicates before preparing answers".into());
    }
    Ok(selected)
}

#[cfg(any(test, not(windows)))]
/// Reads the saved page report and builds the advisory input for its exact job, attempt and
/// observed control number.
/// # Errors
/// Rejects unavailable/stale saved evidence or invalid question/admission context.
pub fn inputs(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
    number: usize,
) -> Result<crate::answer_task::Inputs, String> {
    let record = crate::attempt_record::source_page_report(ws, job, attempt)?;
    inputs_from_report(ws, job, attempt, number, &record)
}

/// Builds advisory inputs for question `number` in `record` from the saved
/// `job` and `attempt`. The role and candidate inputs in `ws` come from one
/// snapshot. Returns an error if the saved question or current scope changed.
pub(crate) fn inputs_from_report(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
    number: usize,
    record: &Value,
) -> Result<crate::answer_task::Inputs, String> {
    let stale = "Save a new copy of the current job page before preparing answers";
    let source_digest = record["source_url_sha256"].as_str().ok_or(stale)?;
    if record["status"] != "complete"
        || record["job_id"] != job.as_str()
        || record["attempt_id"] != attempt
        || record["result"]["archive_written"] != true
    {
        return Err(stale.into());
    }
    let discovery = &record["result"]["report"]["discovery"];
    let snapshot = discovery["form_outline_snapshot_sha256"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Saved questions have no rendering checkpoint; save a new page copy")?;
    let outline: PublicFormOutline = serde_json::from_value(discovery["form_outline"].clone())
        .map_err(|_| "Saved page questions are unavailable")?;
    if !outline.valid() || !matches!(outline.status.as_str(), "observed" | "partial") {
        return Err("Saved page questions are incomplete or invalid".into());
    }
    let control = outline
        .controls
        .iter()
        .find(|c| c.number == number)
        .ok_or("Choose a question from this page copy")?;
    if control.role != "textbox" || control.disabled == Some(true) || control.context_incomplete {
        return Err(
            "This control needs manual review; choose a text question with its saved context"
                .into(),
        );
    }
    let label = control
        .label
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or("The saved question has no complete label")?;
    let question = [
        control.context.join(" · "),
        label.to_owned(),
        control.description.clone().unwrap_or_default(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n");
    if crate::answer_task::json_prefix(&question, 1000) != question
        || waypoint_applications::driver::is_sensitive_label(&question)
    {
        return Err("This question needs your own answer or manual review".into());
    }
    let (selected, description, remote, all_facts, profile, search_instructions) = ws
        .read_snapshot(|ws| {
            let selected = shortlisted_job(ws, job)?;
            if crate::job_capture::capture_url(ws, &selected, Some(source_digest))?.is_none() {
                return Err(stale.into());
            }
            let all_facts = crate::fit_input::fit_reviewed_facts(ws)?;
            let profile = crate::fit_input::load_fit_profile(ws)?;
            let search_instructions = crate::fit_input::profile_fit_instructions(&profile)?;
            if all_facts.is_empty() {
                return Err("Add reviewed qualifications before drafting an answer".into());
            }
            let description = ws.job_description(job)?.unwrap_or_default();
            let remote = ws.job_remote_status(job)?;
            Ok::<_, crate::request_error::RequestError>((
                selected,
                description,
                remote,
                all_facts,
                profile,
                search_instructions,
            ))
        })?;
    let search_instructions: String = search_instructions.chars().take(2000).collect();
    let (listing, listing_digest) = crate::fit_input::saved_question_listing(
        &selected,
        &description,
        remote,
        &all_facts,
        &search_instructions,
    );
    let description_digest = Sha256Digest::of(&description);
    let instructions = profile["document_instructions"].as_str().unwrap_or("");
    if crate::answer_task::json_prefix(instructions, 1000) != instructions {
        return Err(
            "Writing instructions are too long for this answer; shorten them in settings".into(),
        );
    }
    let facts = crate::fit_semantic_pool(&all_facts, &format!("{question}\n{listing}"));
    let digest = Sha256Digest::of(&json!({"version":"source-answer-v1","job":job.as_str(),"attempt":attempt,"record":record,"snapshot":snapshot,"control":control,"listing_digest":listing_digest,"description_digest":description_digest.as_str(),"all_facts":all_facts,"facts":facts,"profile":profile}).to_string()).as_str().to_owned();
    Ok(crate::answer_task::Inputs {
        numeric_only: false,
        session_id: format!("source:{}:{attempt}", job.as_str()),
        selector: format!("control:{number}"),
        digest,
        question,
        listing,
        available_facts: all_facts.len(),
        facts,
        instructions: instructions.to_owned(),
        max_length_utf16: None,
        min_length_utf16: None,
    })
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DraftHistory {
    drafts: Vec<DraftEntry>,
    partial: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DraftEntry {
    file: String,
    context_digest: Value,
    question: Value,
    answer: Value,
}

/// Returns matching retained drafts for the exact attempt and control number, with a partial flag
/// if the directory or draft bounds are reached.
/// # Errors
/// Reports archive directory or draft read failure.
pub(crate) fn read_drafts(
    root: &Path,
    attempt: &str,
    number: usize,
) -> Result<DraftHistory, String> {
    let mut drafts = Vec::new();
    let mut partial = false;
    let mut files_read = 0;
    for (index, entry) in fs::read_dir(root)
        .map_err(|_| "Cannot inspect saved drafts")?
        .enumerate()
    {
        if index >= 2000 || drafts.len() >= DRAFT_LIMIT {
            partial = true;
            break;
        }
        let entry = entry.map_err(|_| "Cannot inspect saved drafts")?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("question-draft-") && name.ends_with(".json") {
            if files_read >= DRAFT_LIMIT {
                partial = true;
                break;
            }
            files_read += 1;
            let mut value = read_record(&entry.path())?;
            if value["type"] == "saved_question_draft"
                && value["control_number"] == number
                && value["source_attempt"] == attempt
            {
                drafts.push(DraftEntry {
                    file: name,
                    context_digest: value["context_digest"].take(),
                    question: value["question"].take(),
                    answer: value["answer"].take(),
                });
            }
        }
    }
    Ok(DraftHistory { drafts, partial })
}

/// Consumes the retained history and returns the question, current context digest and draft
/// projections marked current or historical. Does not write or start inference.
pub(crate) fn project_context(input: &crate::answer_task::Inputs, history: DraftHistory) -> Value {
    let drafts: Vec<_> = history
        .drafts
        .into_iter()
        .map(|entry| {
            json!({"file":entry.file,"current":entry.context_digest == input.digest,
            "question":entry.question,"answer":entry.answer})
        })
        .collect();
    json!({"question":input.question,"digest":input.digest,"drafts":drafts,"drafts_partial":history.partial,"notice":"This is a saved-page observation. Review the full question and current form before using any draft. Field limits and later steps were not assessed."})
}

/// Starts an advisory draft for `job` with `input` after checking the saved
/// role and its `reviewed_digest` in `ws`. Returns the owned model task ID.
/// An archived role remains available for reading saved questions and drafts.
pub(crate) fn start(
    ws: &Workspace,
    job: &JobIdentityId,
    input: crate::answer_task::Inputs,
    reviewed_digest: Option<&str>,
) -> Result<Value, String> {
    if reviewed_digest != Some(input.digest.as_str()) {
        return Err("Question or supporting information changed; review the question again".into());
    }
    if ws
        .job_visibility(job)
        .map_err(|error| error.to_string())?
        .is_some_and(|visibility| visibility.archived)
    {
        return Err("Restore the archived job before preparing its answer.".into());
    }
    let model = crate::model_preferences::for_native(ws)?;
    let task = crate::random_id()?;
    crate::answer_task::start(
        crate::answer_task::Purpose::SavedQuestion,
        task.clone(),
        model,
        input,
    )?;
    Ok(json!({"task_id":task}))
}

#[cfg(any(test, not(windows)))]
/// Returns the current question context with its matching retained draft history for the saved
/// attempt.
/// # Errors
/// Reports unavailable archive or draft read failure.
pub fn context(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
    number: usize,
    input: &crate::answer_task::Inputs,
) -> Result<Value, String> {
    let root = crate::attempt_record::attempt_directory(ws, job, attempt)?;
    Ok(project_context(input, read_drafts(&root, attempt, number)?))
}

/// Reads the exact saved-question advisory task scoped to job, attempt and control number. Does
/// not persist a new draft.
/// # Errors
/// Reports mismatched or unavailable task.
pub(crate) fn poll(
    job: &JobIdentityId,
    attempt: &str,
    number: usize,
    task: &str,
) -> Result<Value, String> {
    let session = format!("source:{}:{attempt}", job.as_str());
    let selector = format!("control:{number}");
    let result = crate::answer_task::poll(
        task,
        crate::answer_task::Purpose::SavedQuestion,
        Some(&session),
        Some(&selector),
    )?;
    if !matches!(result["status"].as_str(), Some("running" | "complete")) {
        return crate::answer_task::complete(task, result);
    }
    Ok(result)
}

pub(crate) enum Completion {
    Immediate(Value),
    Prepared(PreparedAnswer),
}

pub(crate) struct PreparedAnswer {
    pub(crate) draft: DraftFile,
    result: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DraftFile {
    task: String,
    value: Value,
}

/// Returns an immediate running/failure outcome or prepares the immutable draft from the completed
/// task and current saved question context. A stale digest becomes a failed completion.
/// # Errors
/// Reports unavailable task or invalid draft identity.
pub(crate) fn prepare_result(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
    number: usize,
    task: &str,
    report: Result<&Value, String>,
) -> Result<Completion, String> {
    let result = poll(job, attempt, number, task)?;
    if result["status"] != "complete" {
        return Ok(Completion::Immediate(result));
    }
    let input = report.and_then(|value| inputs_from_report(ws, job, attempt, number, value));
    let Some(input) = input
        .ok()
        .filter(|input| result["digest"].as_str() == Some(input.digest.as_str()))
    else {
        return crate::answer_task::complete(task, json!({
            "status":"failed",
            "error":"The saved question, job or qualifications changed; prepare the answer again",
            "session_id":result["session_id"],
            "selector":result["selector"],
        })).map(Completion::Immediate);
    };
    let draft = DraftFile {
        task: task.to_owned(),
        value: json!({"schema":1,"type":"saved_question_draft","question":input.question,"source_attempt":attempt,
            "control_number":number,"context_digest":input.digest,"answer":result["answer"],"filled":false,"submitted":false}),
    };
    draft.filename()?;
    Ok(Completion::Prepared(PreparedAnswer { draft, result }))
}

impl DraftFile {
    fn filename(&self) -> Result<String, String> {
        let task = &self.task;
        if task.len() > 64
            || task.is_empty()
            || !task.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err("Invalid answer draft identity".into());
        }
        Ok(format!("question-draft-{task}.json"))
    }

    #[cfg(windows)]
    /// Returns the digest of the serialized retained draft value; does not read the archive.
    pub(crate) fn digest(&self) -> Sha256Digest {
        Sha256Digest::of(&self.value.to_string())
    }

    /// Publishes the immutable draft under the supplied attempt root, or accepts identical
    /// retained content during recovery.
    /// # Errors
    /// Rejects invalid draft identity, changed retained record or archive write failure.
    pub(crate) fn save(&self, root: &Path) -> Result<(), String> {
        use std::io::{ErrorKind, Write};
        let destination = root.join(self.filename()?);
        // An interrupted response can replay its exact immutable sidecar.
        match fs::symlink_metadata(&destination) {
            Ok(_) => {
                if read_record(&destination)? == self.value {
                    return Ok(());
                }
                return Err("Saved answer record changed".into());
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err("Cannot inspect saved answer draft".into()),
        }
        let bytes =
            serde_json::to_vec_pretty(&self.value).map_err(|_| "Cannot encode answer draft")?;
        if bytes.len() > DRAFT_BYTES {
            return Err("Answer draft exceeds the record limit".into());
        }
        let mut file =
            tempfile::NamedTempFile::new_in(root).map_err(|_| "Cannot save answer draft")?;
        file.write_all(&bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| "Cannot save answer draft")?;
        file.persist_noclobber(&destination)
            .map_err(|_| "Cannot preserve answer draft")?;
        if read_record(&destination)? != self.value {
            return Err("Saved answer record changed".into());
        }
        Ok(())
    }
}

impl PreparedAnswer {
    /// Consumes the prepared answer, attaches its retained file/question metadata and completes
    /// the exact advisory task. The caller must save the draft first.
    /// # Errors
    /// Reports invalid draft identity or failed completion publication.
    pub(crate) fn saved(mut self) -> Result<Value, String> {
        self.result["saved_file"] = json!(self.draft.filename()?);
        self.result["question"] = self.draft.value["question"].clone();
        crate::answer_task::complete(&self.draft.task, self.result)
    }
}

#[cfg(any(test, not(windows)))]
/// Collects the exact advisory result, checks the saved context, preserves the prepared draft and
/// publishes completion when ready. Does not fill or submit a form.
/// # Errors
/// Reports unavailable task, invalid record or failed draft/completion persistence.
pub fn finish(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
    number: usize,
    task: &str,
) -> Result<Value, String> {
    let result = poll(job, attempt, number, task)?;
    if result["status"] != "complete" {
        return Ok(result);
    }
    let report = crate::attempt_record::source_page_report(ws, job, attempt);
    match prepare_result(
        ws,
        job,
        attempt,
        number,
        task,
        report.as_ref().map_err(Clone::clone),
    )? {
        Completion::Immediate(result) => Ok(result),
        Completion::Prepared(prepared) => {
            let root = crate::attempt_record::attempt_directory(ws, job, attempt)?;
            prepared.draft.save(&root)?;
            prepared.saved()
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    const ATTEMPT: &str = "source-question-fixture";
    fn post(ws: &mut Workspace, path: &str, body: &Value) -> Result<Value, String> {
        use std::{
            io::{Read, Write},
            net::{TcpListener, TcpStream},
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let data = body.to_string();
        write!(client,"POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{data}",data.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let result = crate::serve(&mut server, ws, &mut None, "fixture-token", port);
        drop(server);
        result?;
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).map_err(|e| e.to_string())
    }
    pub(crate) fn fixture() -> (tempfile::TempDir, Workspace, JobIdentityId, Value) {
        fixture_with_shortlist(true)
    }
    fn fixture_with_shortlist(
        shortlisted: bool,
    ) -> (tempfile::TempDir, Workspace, JobIdentityId, Value) {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(dir.path()).unwrap();
        let listing = "https://jobs.ashbyhq.com/fictional/question";
        let application = "https://jobs.ashbyhq.com/fictional/question/application";
        let payload = json!({"jobs":[{
            "id":"question", "title":"Fictional engineer",
            "jobUrl":listing, "applyUrl":application,
            "descriptionPlain":"Build reliable software using Rust."
        }]});
        let fetcher = waypoint_workspace::StaticFetcher::default().route(
            "https://api.ashbyhq.com/posting-api/job-board/fictional?includeCompensation=true",
            &payload.to_string(),
        );
        assert_eq!(
            ws.discover(
                &[waypoint_workspace::DiscoveryTarget::new(
                    "ashby",
                    "fictional"
                )],
                &fetcher,
                1,
            )
            .inserted,
            1
        );
        let job =
            JobIdentityId::new(ws.job_id_by_canonical_url(listing).unwrap().unwrap()).unwrap();
        if shortlisted {
            ws.set_state(&job, ApplicationState::Shortlisted).unwrap();
        }
        ws.add_fact(
            "Built a fictional Rust service.",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        let record = crate::attempt_record::AttemptRecord::start(&ws, &job, ATTEMPT, 2)
            .unwrap()
            .unwrap();
        let value = json!({"status":"complete","job_id":job.as_str(),"attempt_id":ATTEMPT,"source_url_sha256":waypoint_domain::sha256_hex(application.as_bytes()),"result":{"archive_written":true,"report":{"discovery":{"form_outline_snapshot_sha256":"a".repeat(64),"form_outline":{"schema":1,"scope":"root_frame_accessibility_tree","status":"observed","reason":null,"nodes":3,"omitted_controls":0,"unlabelled_controls":0,"omitted_texts":0,"controls":[{"number":1,"role":"textbox","label":"Describe relevant experience","description":"Use a concrete example","context":["Engineering"],"context_incomplete":false,"required":true,"disabled":null}]}}}}});
        record.source_capture_result(&value).unwrap();
        (dir, ws, job, value)
    }
    fn rewrite(ws: &Workspace, job: &JobIdentityId, value: &Value) {
        let root = crate::attempt_record::attempt_directory(ws, job, ATTEMPT).unwrap();
        fs::write(
            root.join("source-page-summary.json"),
            serde_json::to_vec(value).unwrap(),
        )
        .unwrap();
    }
    #[test]
    fn saved_question_uses_complete_context_and_reviewed_facts_only() {
        let (_dir, ws, job, _) = fixture();
        let input = inputs(&ws, &job, ATTEMPT, 1).unwrap();
        assert_eq!(
            input.question,
            "Engineering\nDescribe relevant experience\nUse a concrete example"
        );
        assert!(input
            .facts
            .iter()
            .any(|s| s.contains("fictional Rust service")));
        assert_eq!(input.max_length_utf16, None);
        assert_eq!(inputs(&ws, &job, ATTEMPT, 1).unwrap().digest, input.digest);
        assert_eq!(
            context(&ws, &job, ATTEMPT, 1, &input).unwrap()["drafts"],
            json!([])
        );
    }
    #[test]
    fn question_endpoint_binds_the_selection_and_rejects_stale_start_before_inference() {
        let (_dir, mut ws, job, _) = fixture();
        let body = json!({"id":job.as_str(),"attempt_id":ATTEMPT,"number":1});
        let preview = post(&mut ws, "/api/job-source/question", &body).unwrap();
        assert!(preview["question"]
            .as_str()
            .unwrap()
            .contains("Engineering"));
        let mut stale = body.clone();
        stale["digest"] = json!("old");
        assert!(post(&mut ws, "/api/job-source/answer-start", &stale)
            .unwrap_err()
            .contains("changed"));
        ws.set_job_visibility(&job, true, 0).unwrap();
        let archived = post(&mut ws, "/api/job-source/question", &body).unwrap();
        assert_eq!(archived, preview);
        let mut start = body.clone();
        start["digest"] = archived["digest"].clone();
        assert_eq!(
            post(&mut ws, "/api/job-source/answer-start", &start).unwrap_err(),
            "Restore the archived job before preparing its answer."
        );
        let mut wrong = body;
        wrong["number"] = json!(257);
        assert!(post(&mut ws, "/api/job-source/question", &wrong).is_err());
    }
    #[test]
    fn unavailable_ambiguous_sensitive_and_action_controls_do_not_become_drafts() {
        let (_dir, ws, job, original) = fixture();
        for (key, replacement) in [
            ("role", json!("button")),
            ("role", json!("searchbox")),
            ("disabled", json!(true)),
            ("context_incomplete", json!(true)),
            ("label", Value::Null),
            ("label", json!("Salary expectations")),
            ("context", json!(["Work authorization"])),
            ("description", json!("State your citizenship")),
            ("value", json!("must-not-be-used")),
        ] {
            let mut value = original.clone();
            value["result"]["report"]["discovery"]["form_outline"]["controls"][0][key] =
                replacement;
            rewrite(&ws, &job, &value);
            assert!(inputs(&ws, &job, ATTEMPT, 1).is_err(), "{key}");
        }
        rewrite(&ws, &job, &original);
        assert!(inputs(&ws, &job, ATTEMPT, 2).is_err());
        assert!(inputs(&ws, &job, "../elsewhere", 1).is_err());
    }
    #[test]
    fn old_or_mismatched_captures_require_another_copy() {
        let (_dir, ws, job, original) = fixture();
        for (key, replacement) in [
            ("source_url_sha256", Value::Null),
            ("source_url_sha256", json!("b".repeat(64))),
            ("job_id", json!("other-job")),
            ("status", json!("failed")),
            ("attempt_id", json!("other-attempt")),
        ] {
            let mut value = original.clone();
            value[key] = replacement;
            rewrite(&ws, &job, &value);
            assert!(inputs(&ws, &job, ATTEMPT, 1).is_err(), "{key}");
        }
        let mut value = original;
        value["result"]["archive_written"] = json!(false);
        rewrite(&ws, &job, &value);
        assert!(inputs(&ws, &job, ATTEMPT, 1).is_err());
    }
    #[test]
    fn facts_instructions_and_source_changes_invalidate_context() {
        let (_dir, mut ws, job, mut record) = fixture();
        let first = inputs(&ws, &job, ATTEMPT, 1).unwrap().digest;
        ws.add_fact(
            "Documented fictional service recovery.",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        let second = inputs(&ws, &job, ATTEMPT, 1).unwrap().digest;
        assert_ne!(first, second);
        ws.save_candidate_profile(
            &json!({"document_instructions":"Use plain wording."}).to_string(),
        )
        .unwrap();
        let third = inputs(&ws, &job, ATTEMPT, 1).unwrap().digest;
        assert_ne!(second, third);
        record["result"]["report"]["discovery"]["form_outline_snapshot_sha256"] =
            json!("c".repeat(64));
        rewrite(&ws, &job, &record);
        assert_ne!(third, inputs(&ws, &job, ATTEMPT, 1).unwrap().digest);
    }

    #[test]
    fn saved_question_refuses_a_preview_after_an_omitted_role_title_changes() {
        let (_dir, mut ws, job, _) = fixture();
        let mut role = ws.job(&job).unwrap().unwrap();
        role.title = "a".repeat(12_000);
        ws.import_job(role.clone()).unwrap();
        let mut request = json!({"id": job, "attempt_id": ATTEMPT, "number": 1});
        let original = inputs(&ws, &job, ATTEMPT, 1).unwrap();
        let preview = post(&mut ws, "/api/job-source/question", &request).unwrap();
        assert_eq!(preview["digest"], original.digest);

        role.title.replace_range(1_750..1_751, "b");
        ws.import_job(role).unwrap();
        let current = inputs(&ws, &job, ATTEMPT, 1).unwrap();
        assert_eq!(current.question, original.question);
        assert_eq!(current.listing, original.listing);
        assert_eq!(current.facts, original.facts);
        assert_ne!(current.digest, original.digest);

        request["digest"] = preview["digest"].clone();
        assert_eq!(
            post(&mut ws, "/api/job-source/answer-start", &request).unwrap_err(),
            "Question or supporting information changed; review the question again"
        );
    }

    #[test]
    fn preparation_requires_shortlisting() {
        let (_dir, ws, job, _) = fixture_with_shortlist(false);
        assert!(inputs(&ws, &job, ATTEMPT, 1)
            .err()
            .unwrap()
            .contains("Shortlist"));
    }
    #[test]
    fn drafts_archive_once_replay_and_stale_results_cannot_revive() {
        let _guard = crate::answer_task::TEST_LOCK.lock().unwrap();
        let (_dir, mut ws, job, _) = fixture();
        let input = inputs(&ws, &job, ATTEMPT, 1).unwrap();
        crate::answer_task::set_completed_fixture(
            crate::answer_task::Purpose::SavedQuestion,
            "question-task",
            input.clone(),
            json!({"text":"I built a fictional Rust service.","sources":input.facts,"evidence_check":{"status":"supported"}}),
        );
        assert!(finish(&ws, &job, ATTEMPT, 2, "question-task").is_err());
        let result = finish(&ws, &job, ATTEMPT, 1, "question-task").unwrap();
        assert_eq!(result["status"], "complete");
        assert_eq!(
            finish(&ws, &job, ATTEMPT, 1, "question-task").unwrap(),
            result
        );
        let root = crate::attempt_record::attempt_directory(&ws, &job, ATTEMPT).unwrap();
        let saved = fs::read(root.join(result["saved_file"].as_str().unwrap())).unwrap();
        assert_eq!(
            context(&ws, &job, ATTEMPT, 1, &input).unwrap()["drafts"][0]["current"],
            true
        );
        ws.add_fact(
            "New fictional qualification.",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        assert_eq!(
            finish(&ws, &job, ATTEMPT, 1, "question-task").unwrap()["status"],
            "failed"
        );
        assert_eq!(
            saved,
            fs::read(root.join(result["saved_file"].as_str().unwrap())).unwrap()
        );
        assert_eq!(
            context(
                &ws,
                &job,
                ATTEMPT,
                1,
                &inputs(&ws, &job, ATTEMPT, 1).unwrap()
            )
            .unwrap()["drafts"][0]["current"],
            false
        );
    }
}

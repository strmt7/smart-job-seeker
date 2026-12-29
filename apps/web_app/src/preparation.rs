//! Workspace-owned document preparation. An explicit selection creates one
//! durable order. The owner advances one step at a time through the existing
//! draft worker, independent of status polling or the initiating tab.
use crate::{
    draft_request_id, draft_review, draft_start, draft_task, random_id,
    request_error::RequestError,
    review_list::binding,
    workspace_read::{review_queue_status, ReviewQueueStatus},
};
use serde::Deserialize;
use serde_json::{json, Value};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::preparation::{Batch, DocumentWork, Outcome, Phase};
use waypoint_workspace::Workspace;

type Result<T> = std::result::Result<T, RequestError>;
const STALE: &str = "The batch changed. Refresh its progress before continuing.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    request_id: String,
    ids: Vec<String>,
    kind: String,
}

fn candidate(ws: &Workspace) -> Result<Sha256Digest> {
    // Profile contains the immutable library IDs of the selected templates.
    Ok(Sha256Digest::of(
        &json!([
            ws.profile_revision()?,
            ws.active_facts_digest()?,
            ws.candidate_profile()?.as_deref().map(Sha256Digest::of)
        ])
        .to_string(),
    ))
}

fn plan(
    ws: &Workspace,
    job: &JobIdentityId,
) -> Result<(Outcome, Option<JobIdentityId>, Option<Sha256Digest>)> {
    let Some(row) = ws.job(job)? else {
        return Ok((Outcome::Unavailable, None, None));
    };
    if review_queue_status(ws, &row)? != ReviewQueueStatus::Ready {
        return Ok((Outcome::Unavailable, None, None));
    }
    let Some((owner, group)) = ws.preparation_owner(job)? else {
        return Ok((Outcome::CheckDuplicates, None, None));
    };
    if owner != *job {
        return Ok((Outcome::Duplicate, Some(owner), None));
    }
    // If two previously distinct jobs are linked while drafting, even
    // the newly preferred listing must stop before creating another draft.
    let digest = Sha256Digest::of(&json!([binding(ws, &row)?, group]).to_string());
    Ok((Outcome::Waiting, Some(owner), Some(digest)))
}

fn persist(ws: &Workspace, version: i64, batch: &Batch) -> Result<()> {
    if !ws.save_preparation(version, batch)? {
        return Err(STALE.into());
    }
    Ok(())
}

/// Admit once for an exact ordered command. Never substitute an unselected
/// preferred listing, even if it is known to represent the same vacancy.
pub(crate) fn start(ws: &Workspace, body: &Value) -> Result<Value> {
    let input: Selection =
        serde_json::from_value(body.clone()).map_err(|_| "Invalid document selection")?;
    draft_request_id(&json!(input.request_id))?;
    let kinds: &[&str] = match input.kind.as_str() {
        "cv" => &["cv"],
        "cover_letter" => &["cover_letter"],
        "both" => &["cv", "cover_letter"],
        _ => return Err("Choose a document type.".into()),
    };
    if input.ids.is_empty()
        || input.ids.len() > 10
        || input.ids.iter().enumerate().any(|(i, id)| {
            id.trim().is_empty() || id.encode_utf16().count() > 200 || input.ids[..i].contains(id)
        })
    {
        return Err("Choose up to 10 different saved jobs.".into());
    }
    let command = Sha256Digest::of(&json!([input.kind, input.ids]).to_string());
    ws.write_transaction::<_, RequestError>(|ws| {
        if let Some((_, batch)) = ws.preparation_batch(Some(&input.request_id))? {
            if batch.command != command {
                return Err("This request already belongs to another selection.".into());
            }
            return Ok(());
        }
        if ws.preparation_batch(None)?.is_some() || draft_task::pending()?.is_some() {
            return Err("Finish or stop the current drafts first.".into());
        }
        let mut documents = Vec::new();
        for id in input.ids {
            let job = JobIdentityId::new(id).map_err(|e| e.to_string())?;
            let (outcome, preferred, binding) = plan(ws, &job)?;
            for kind in kinds {
                documents.push(DocumentWork {
                    job: job.clone(),
                    kind: kind.to_string(),
                    task: format!("b-{}", random_id()?),
                    binding: binding.clone(),
                    preferred: preferred.clone(),
                    outcome,
                });
            }
        }
        let phase = if documents.iter().any(|d| d.outcome == Outcome::Waiting) {
            Phase::Running
        } else {
            Phase::Finished
        };
        let batch = Batch {
            request_id: input.request_id.clone(),
            command,
            candidate: candidate(ws)?,
            phase,
            documents,
        };
        persist(ws, 0, &batch)
    })?;
    status(ws, &json!({"request_id":input.request_id}))
}

/// Return job labels and outcomes only. Do not copy candidate data, draft
/// content or internal evidence digests into the progress projection.
pub(crate) fn status(ws: &Workspace, body: &Value) -> Result<Value> {
    ws.read_snapshot(|ws| {
        let id = match body.get("request_id") {
            None => ws.latest_preparation_id()?,
            Some(value) => Some(draft_request_id(value)?.ok_or("Missing batch identifier")?),
        };
        let Some(id) = id else {
            return Ok(json!({"batch": null}));
        };
        let (version, batch) = ws.preparation_batch(Some(&id))?.ok_or("Batch not found")?;
        let mut rows = Vec::with_capacity(batch.documents.len());
        for doc in &batch.documents {
            let job = ws.job(&doc.job)?;
            let saved = matches!(doc.outcome, Outcome::Saved | Outcome::Historical);
            let pdf = if saved {
                ws.prepared_pdf(&doc.task)?.map(|pdf| json!({
                    "id": pdf.document, "task": pdf.task, "text_matches": pdf.text_matches
                }))
            } else {
                None
            };
            rows.push(json!({
                "pdf": pdf, "id": doc.job, "kind": doc.kind, "outcome": doc.outcome,
                "title": job.as_ref().map(|j| &j.title),
                "employer": job.as_ref().map(|j| &j.employer),
                "preferred": doc.preferred, "draft_id": saved.then_some(&doc.task)
            }));
        }
        Ok(json!({"batch": {
            "request_id": id, "revision": version.to_string(), "phase": batch.phase, "documents": rows
        }}))
    })
}

/// Return the exact reviewed PDF receipt, without exposing sealed text or
/// pending archival data. Check freshness separately from historical ownership.
pub(crate) fn pdf(ws: &Workspace, body: &Value) -> Result<Value> {
    let batch = draft_request_id(&body["request_id"])?.ok_or("Missing batch identifier")?;
    let draft = draft_request_id(&body["draft_id"])?.ok_or("Missing draft identifier")?;
    let job =
        JobIdentityId::new(body["id"].as_str().ok_or("Missing job")?).map_err(|e| e.to_string())?;
    let kind = body["kind"].as_str().ok_or("Missing document type")?;
    ws.read_snapshot(|ws| {
        let pdf = ws.prepared_pdf(&draft)?.ok_or("No reviewed PDF was saved for this draft.")?;
        if body["document_id"] != pdf.document || body["task_id"] != pdf.task {
            return Err("The saved PDF changed. Refresh the batch.".into());
        }
        let current = current_result(ws, &json!(batch), &job, &draft, kind)?;
        let saved = ws.reviewed_export_receipt(&pdf.task)?.ok_or("Missing export receipt")?;
        let receipt: Value = serde_json::from_slice(&saved.outcome)
            .map_err(|_| "The saved export receipt is unreadable")?;
        if saved.job_id != job.as_str() || saved.document_id != pdf.document
            || !saved.provenance_available || receipt["id"] != pdf.document
            || receipt["job_id"] != job.as_str() || receipt["kind"] != kind
            || receipt["status"] != "complete"
            || (receipt["text_check"]["status"] == "matches") != pdf.text_matches
        {
            return Err("The saved PDF does not match the selected draft.".into());
        }
        let bytes = ws.document_content(&pdf.document)?.ok_or("The saved PDF is unavailable.")?;
        if waypoint_domain::sha256_hex(&bytes) != pdf.digest {
            return Err("The saved PDF has changed. Please review it again.".into());
        }
        Ok(json!({
            "id": pdf.document, "task_id": pdf.task, "job_id": job, "kind": kind,
            "draft_id": draft, "request_id": batch, "current": current,
            "name": receipt["name"], "text_check": receipt["text_check"],
            "record_saved": receipt["record_saved"], "draft_provenance_saved": receipt["draft_provenance_saved"]
        }))
    })
}

/// Pause and stop never abandon a child while it still owns the worker.
pub(crate) fn control(ws: &Workspace, body: &Value) -> Result<Value> {
    let id = draft_request_id(&body["request_id"])?.ok_or("Missing batch identifier")?;
    ws.write_transaction::<_, RequestError>(|ws| {
        let (revision, mut batch) = ws.preparation_batch(Some(&id))?.ok_or(STALE)?;
        if body["revision"].as_str() != Some(revision.to_string().as_str()) {
            return Err(STALE.into());
        }
        let active = batch
            .documents
            .iter()
            .any(|d| d.outcome == Outcome::Drafting);
        batch.phase = match (body["action"].as_str(), batch.phase) {
            (Some("pause"), Phase::Running) => {
                if active {
                    Phase::Pausing
                } else {
                    Phase::Paused
                }
            }
            (Some("resume"), Phase::Paused) => Phase::Running,
            (Some("stop"), Phase::Running | Phase::Pausing | Phase::Paused) => Phase::Stopping,
            _ => return Err(STALE.into()),
        };
        settle(&mut batch);
        persist(ws, revision, &batch)
    })?;
    status(ws, body)
}

fn settle(batch: &mut Batch) {
    if batch
        .documents
        .iter()
        .any(|d| d.outcome == Outcome::Drafting)
    {
        return;
    }
    if batch.phase == Phase::Stopping {
        for d in &mut batch.documents {
            if d.outcome == Outcome::Waiting {
                d.outcome = Outcome::Cancelled;
            }
        }
        batch.phase = Phase::Stopped;
    } else if !batch
        .documents
        .iter()
        .any(|d| d.outcome == Outcome::Waiting)
    {
        batch.phase = Phase::Finished;
    } else if batch.phase == Phase::Pausing {
        batch.phase = Phase::Paused;
    }
}

/// The caller owns a consistent workspace snapshot.
fn matches_inputs(ws: &Workspace, batch: &Batch, doc: &DocumentWork) -> Result<bool> {
    let (state, _, digest) = plan(ws, &doc.job)?;
    Ok(state == Outcome::Waiting && digest == doc.binding && candidate(ws)? == batch.candidate)
}

fn current(ws: &Workspace, batch: &Batch, doc: &DocumentWork) -> Result<bool> {
    ws.read_snapshot(|ws| matches_inputs(ws, batch, doc))
}

/// Bind a batch review to its exact sealed result. Keep an older version
/// readable, but never upgrade it to current if a listing is merged later.
pub(crate) fn current_result(
    ws: &Workspace,
    request: &Value,
    job: &JobIdentityId,
    task: &str,
    kind: &str,
) -> Result<bool> {
    let id = draft_request_id(request)?.ok_or("Missing batch identifier")?;
    let (_, batch) = ws.preparation_batch(Some(&id))?.ok_or("Batch not found")?;
    let doc = batch
        .documents
        .iter()
        .find(|doc| {
            doc.job == *job
                && doc.task == task
                && doc.kind == kind
                && matches!(doc.outcome, Outcome::Saved | Outcome::Historical)
        })
        .ok_or("This draft does not belong to the selected batch.")?;
    Ok(doc.outcome == Outcome::Saved && matches_inputs(ws, &batch, doc)?)
}

/// On restart reconcile the exact child against sealed history. A missing
/// result is interrupted, never an instruction to start another model call.
/// New work waits for a fresh resume gesture after process loss.
pub(crate) fn step(ws: &Workspace, reopening: bool) -> Result<()> {
    advance(ws, reopening, draft_start::start_reserved)
}

fn advance(
    ws: &Workspace,
    reopening: bool,
    launch: impl FnOnce(&Workspace, &Value, &Batch, &DocumentWork) -> Result<Value>,
) -> Result<()> {
    let Some((mut revision, mut batch)) = ws.preparation_batch(None)? else {
        return Ok(());
    };
    if reopening && batch.phase == Phase::Running {
        batch.phase = Phase::Pausing;
    }
    if let Some(index) = batch
        .documents
        .iter()
        .position(|d| d.outcome == Outcome::Drafting)
    {
        let doc = &batch.documents[index];
        let result = draft_review::status(
            ws,
            &json!({"task_id":doc.task,"job_id":doc.job,"kind":doc.kind}),
        );
        let outcome = match result {
            Ok(data) if data["status"] == "running" => return Ok(()),
            Ok(data) if data["status"] == "complete" && data["saved"] == true => {
                if data["current"] == true && current(ws, &batch, doc)? {
                    Outcome::Saved
                } else {
                    Outcome::Historical
                }
            }
            Ok(data) if data["status"] == "complete" => {
                return Err("The draft could not be saved securely.".into())
            }
            Ok(_) => Outcome::Failed,
            Err(RequestError::Message(reason)) if reason == "Draft task not found" => {
                Outcome::Interrupted
            }
            Err(e) => return Err(e),
        };
        batch.documents[index].outcome = outcome;
        if matches!(outcome, Outcome::Failed | Outcome::Interrupted)
            && batch.phase == Phase::Running
        {
            batch.phase = Phase::Pausing;
        }
    } else if batch.phase == Phase::Running {
        let Some(index) = batch
            .documents
            .iter()
            .position(|d| d.outcome == Outcome::Waiting)
        else {
            return Err(STALE.into());
        };
        if draft_task::pending()?.is_some() {
            return Ok(());
        }
        if current(ws, &batch, &batch.documents[index])? {
            // Reserve before spawning. The workspace owner serializes
            // mutations. Re-read bound inputs in the worker admission snapshot.
            batch.documents[index].outcome = Outcome::Drafting;
            persist(ws, revision, &batch)?;
            revision += 1;
            let doc = &batch.documents[index];
            let body = json!({"id":doc.job,"request_id":doc.task,"kind":doc.kind,"priority_ids":[],"batch":true});
            if launch(ws, &body, &batch, doc).is_ok() {
                return Ok(());
            }
            batch.documents[index].outcome = Outcome::Failed;
            batch.phase = Phase::Pausing;
        } else {
            batch.documents[index].outcome = Outcome::Changed;
        }
    } else if batch.phase == Phase::Paused {
        return Ok(());
    }
    settle(&mut batch);
    persist(ws, revision, &batch)
}

pub(crate) fn verify_claim(ws: &Workspace, batch: &Batch, doc: &DocumentWork) -> Result<()> {
    if !matches_inputs(ws, batch, doc)? {
        return Err(STALE.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::ApplicationState;
    use waypoint_store::StoredJob;

    fn add(ws: &mut Workspace, id: &str) -> JobIdentityId {
        let job = StoredJob {
            id: JobIdentityId::new(id).unwrap(),
            title: if id == "mirror" {
                "Systems Engineer (Remote)"
            } else {
                "Systems Engineer"
            }
            .into(),
            employer: "Fictional".into(),
            location: "Athens".into(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(format!("https://example.org/openings/{id}")),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: true,
            source: "manual".into(),
            requisition_id: None,
            posted_at: None,
        };
        ws.import_manual_job(job, Some("Fictional description"))
            .unwrap();
        JobIdentityId::new(id).unwrap()
    }

    fn pair(ws: &Workspace, a: &JobIdentityId, b: &JobIdentityId, same: bool) {
        ws.select_duplicate_pair(a, b).unwrap().unwrap();
        assert!(ws.decide_duplicate(a, b, same).unwrap());
    }

    fn request(ids: Vec<&str>) -> Value {
        json!({"request_id":format!("b-{}","1".repeat(32)),"ids":ids,"kind":"both"})
    }

    fn no_launch(_: &Workspace, _: &Value, _: &Batch, _: &DocumentWork) -> Result<Value> {
        panic!("unexpected draft launch")
    }

    #[test]
    fn confirmed_mirror_and_independent_same_title_preserve_order_and_replay() {
        let _lock = draft_task::TEST_LOCK.lock().unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let a = add(&mut ws, "preferred");
        let mirror = add(&mut ws, "mirror");
        let b = add(&mut ws, "distinct");
        let closed = add(&mut ws, "closed");
        pair(&ws, &a, &mirror, true);
        for id in [&a, &mirror] {
            pair(&ws, id, &b, false);
        }
        for id in [&a, &mirror, &b] {
            pair(&ws, id, &closed, false);
        }
        ws.set_job_visibility(&closed, true, 0).unwrap();
        let body = request(vec!["mirror", "preferred", "distinct", "closed"]);
        let receipt = start(&ws, &body).unwrap();
        let rows = receipt["batch"]["documents"].as_array().unwrap();
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[0]["preferred"], "preferred");
        let outcomes: Vec<_> = rows
            .iter()
            .map(|d| d["outcome"].as_str().unwrap())
            .collect();
        assert_eq!(
            outcomes,
            [
                "duplicate",
                "duplicate",
                "waiting",
                "waiting",
                "waiting",
                "waiting",
                "unavailable",
                "unavailable"
            ]
        );
        assert_eq!(start(&ws, &body).unwrap(), receipt);
        assert!(start(&ws, &request(vec!["distinct"])).is_err());
        let mut other = body.clone();
        other["request_id"] = json!(format!("b-{}", "2".repeat(32)));
        assert!(start(&ws, &other).is_err());
        let command = |rev: &str, action: &str| json!({"request_id":body["request_id"],"revision":rev,"action":action});
        let mut malformed = command("1", "pause");
        malformed["revision"] = json!(1);
        assert!(control(&ws, &malformed).is_err());
        assert_eq!(
            control(&ws, &command("1", "pause")).unwrap()["batch"]["phase"],
            "paused"
        );
        advance(&ws, false, no_launch).unwrap();
        assert!(control(&ws, &command("1", "resume")).is_err());
        assert_eq!(
            control(&ws, &command("2", "resume")).unwrap()["batch"]["phase"],
            "running"
        );
        let stopped = control(&ws, &command("3", "stop")).unwrap();
        assert_eq!(stopped["batch"]["phase"], "stopped");
        assert_eq!(start(&ws, &body).unwrap(), stopped);
        assert!(ws.preparation_batch(None).unwrap().is_none());
    }

    #[test]
    fn transitive_conflicts_and_unresolved_neighbors_hold_the_entire_component() {
        let mut ws = Workspace::in_memory().unwrap();
        let a = add(&mut ws, "first");
        let b = add(&mut ws, "middle");
        let c = add(&mut ws, "last");
        pair(&ws, &a, &b, true);
        pair(&ws, &b, &c, true);
        ws.select_duplicate_pair(&a, &c).unwrap();
        assert_eq!(plan(&ws, &a).unwrap().0, Outcome::CheckDuplicates);
        pair(&ws, &a, &c, false);
        assert_eq!(plan(&ws, &a).unwrap().0, Outcome::CheckDuplicates);
        pair(&ws, &a, &c, true);
        assert_eq!(plan(&ws, &c).unwrap().1, Some(a.clone()));
        pair(&ws, &c, &a, true);
        assert_eq!(plan(&ws, &b).unwrap().0, Outcome::CheckDuplicates);
    }

    #[test]
    fn changed_candidate_or_listing_cannot_start_work() {
        let _lock = draft_task::TEST_LOCK.lock().unwrap();
        for candidate_changed in [true, false] {
            let mut ws = Workspace::in_memory().unwrap();
            let id = add(&mut ws, "opening");
            start(&ws, &request(vec!["opening"])).unwrap();
            if candidate_changed {
                ws.save_candidate_profile(r#"{"document_instructions":"Updated"}"#)
                    .unwrap();
            } else {
                ws.replace_reviewed_description(
                    &id,
                    Some("Fictional description"),
                    "New job",
                    "101",
                )
                .unwrap();
            }
            advance(&ws, false, no_launch).unwrap();
            advance(&ws, false, no_launch).unwrap();
            let batch = status(&ws, &json!({})).unwrap()["batch"].clone();
            assert_eq!(batch["phase"], "finished");
            assert!(batch["documents"]
                .as_array()
                .unwrap()
                .iter()
                .all(|d| d["outcome"] == "changed"));
        }
    }

    #[test]
    fn merging_two_selected_jobs_invalidates_even_the_new_preferred_job() {
        let _lock = draft_task::TEST_LOCK.lock().unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let a = add(&mut ws, "first");
        let b = add(&mut ws, "second");
        pair(&ws, &a, &b, false);
        let mut body = request(vec!["first", "second"]);
        body["kind"] = json!("cv");
        start(&ws, &body).unwrap();
        let (version, mut batch) = ws.preparation_batch(None).unwrap().unwrap();
        batch.documents[0].outcome = Outcome::Saved;
        persist(&ws, version, &batch).unwrap();
        pair(&ws, &b, &a, true);
        advance(&ws, false, no_launch).unwrap();
        let receipt = status(&ws, &json!({})).unwrap();
        assert_eq!(receipt["batch"]["documents"][1]["outcome"], "changed");
        assert_eq!(receipt["batch"]["phase"], "finished");
    }

    #[test]
    fn lost_child_does_not_repeat_and_pauses_remaining_documents() {
        let _lock = draft_task::TEST_LOCK.lock().unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        add(&mut ws, "opening");
        start(&ws, &request(vec!["opening"])).unwrap();
        advance(&ws, false, |ws, body, batch, doc| {
            verify_claim(ws, batch, doc)?;
            let (_, saved) = ws.preparation_batch(None)?.unwrap();
            assert_eq!(saved.documents[0].task, body["request_id"]);
            assert_eq!(saved.documents[0].outcome, Outcome::Drafting);
            Ok(json!({"task_id":doc.task}))
        })
        .unwrap();
        advance(&ws, true, no_launch).unwrap();
        advance(&ws, false, no_launch).unwrap();
        let (_, batch) = ws.preparation_batch(None).unwrap().unwrap();
        assert_eq!(batch.phase, Phase::Paused);
        assert_eq!(batch.documents[0].outcome, Outcome::Interrupted);
        assert_eq!(batch.documents[1].outcome, Outcome::Waiting);
    }

    #[cfg(all(windows, feature = "sqlcipher"))]
    #[test]
    fn sealed_child_after_restart_is_recovered_by_exact_identity_once() {
        let _lock = draft_task::TEST_LOCK.lock().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open_encrypted(folder.path()).unwrap();
        let job = add(&mut ws, "opening");
        let body = request(vec!["opening"]);
        start(&ws, &body).unwrap();
        advance(&ws,false,|ws,_,batch,doc|{
            verify_claim(ws,batch,doc)?;
            let digest=draft_review::draft_context_digest(ws,&doc.job,&doc.kind)?;
            let saved=json!({"status":"complete","job_id":doc.job,"kind":doc.kind,"digest":digest,"draft":{"paragraphs":[]}});
            ws.save_generated_draft(&doc.task,&doc.job,&doc.kind,crate::now(),&serde_json::to_vec(&saved).unwrap())?;
            Ok(json!({"task_id":doc.task}))
        }).unwrap();
        drop(ws);
        let mut ws = Workspace::open_encrypted(folder.path()).unwrap();
        advance(&ws, true, no_launch).unwrap();
        let receipt = start(&ws, &body).unwrap();
        assert_eq!(receipt["batch"]["documents"][0]["outcome"], "saved");
        assert_eq!(receipt["batch"]["phase"], "paused");
        assert_eq!(ws.generated_drafts(&job).unwrap().len(), 1);
        assert_eq!(status(&ws, &json!({})).unwrap(), receipt);

        let mut review = json!({
            "id": job, "draft_id": receipt["batch"]["documents"][0]["draft_id"],
            "batch_id": body["request_id"]
        });
        assert_eq!(draft_review::read(&ws, &review).unwrap()["current"], true);
        let mirror = add(&mut ws, "mirror");
        pair(&ws, &job, &mirror, true);
        assert_eq!(draft_review::read(&ws, &review).unwrap()["current"], false);
        review["batch_id"] = json!(format!("b-{}", "2".repeat(32)));
        assert!(draft_review::read(&ws, &review).is_err());
    }
}

//! Application email suggestions and the saved context needed to resume their review.
use crate::fit_input::{
    fit_listing_excerpt, fit_reviewed_facts, fit_semantic_pool, stored_job_listing,
};
use crate::{
    answer_task, campaign_constraints, model_preferences, random_id, request_error::RequestError,
};
use serde_json::{json, Value};
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};
use waypoint_store::StoredJob;
use waypoint_workspace::Workspace;

/// Reads the saved `job` and available PDF names and IDs for the attachment picker.
/// Includes the unreadable document count when metadata rows cannot be decoded.
/// A missing job returns a null job and an empty attachment list.
///
/// # Errors
/// Returns a request error when the workspace read fails.
pub(crate) fn composer_context(ws: &Workspace, job: &JobIdentityId) -> Result<Value, RequestError> {
    ws.read_snapshot(|ws| {
        let Some(row) = ws.job(job)? else {
            return Ok(json!({"job": null, "documents": []}));
        };
        let library = ws.document_library()?;
        let documents = library.documents.into_iter()
            .filter(|doc| doc.name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("pdf")))
            .map(|doc| json!({"id":doc.id,"name":doc.name}))
            .collect::<Vec<_>>();
        let mut context = json!({"job":{"id":row.id,"title":row.title,"employer":row.employer,
            "canonical_url":row.canonical_url,"content_hash":row.content_hash},"documents":documents});
        if library.unreadable > 0 {
            context["unreadable_documents"] = json!(library.unreadable);
        }
        Ok(context)
    })
}

fn job_id(value: &Value) -> Result<JobIdentityId, RequestError> {
    JobIdentityId::new(value.as_str().ok_or("missing job id")?)
        .map_err(|error| error.to_string().into())
}

fn displayed_job(
    ws: &Workspace,
    id: &JobIdentityId,
    body: &Value,
) -> Result<Option<StoredJob>, RequestError> {
    let job = ws.job(id)?;
    match (body.get("title"), body.get("employer")) {
        (None, None) => {}
        (Some(Value::String(title)), Some(Value::String(employer))) => {
            if job
                .as_ref()
                .is_some_and(|row| row.title != *title || row.employer != *employer)
            {
                return Err(RequestError::ListingChanged);
            }
        }
        _ => return Err("Invalid email listing details".into()),
    }
    Ok(job)
}

/// Binds the selected job and current workspace drafting inputs, then starts an unsent email-body
/// advice task. Returns its task ID.
///
/// # Errors
/// Reports invalid or stale job, unavailable source facts, model selection, identity or task
/// admission failure.
pub(crate) fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = job_id(&body["id"])?;
    let input = selected_inputs(ws, &job, body)?;
    let model = model_preferences::for_native(ws)?;
    let task = random_id()?;
    answer_task::start(answer_task::Purpose::Email, task.clone(), model, input)?;
    Ok(json!({"task_id":task}))
}

/// Returns progress or settles the matching email-body advice result, checking the current job
/// input digest before retaining completion.
///
/// # Errors
/// Reports invalid request scope, workspace or task state failure.
pub(crate) fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let task = body["task_id"].as_str().ok_or("missing task id")?;
    let expected = body.get("job_id").map(job_id).transpose()?;
    let mut result = answer_task::poll(
        task,
        answer_task::Purpose::Email,
        expected.as_ref().map(JobIdentityId::as_str),
        None,
    )?;
    if result["status"] == "running" {
        return Ok(result);
    }
    if result["status"] == "complete" {
        let job = job_id(&result["session_id"])?;
        let current = ws.read_snapshot(|ws| -> Result<_, RequestError> {
            let row = displayed_job(ws, &job, body)?;
            let Some(row) = row else { return Ok(false); };
            Ok(matches!(context_for_job(ws, &row)?, DraftContext::Ready(input) if result["digest"].as_str() == Some(input.digest.as_str())))
        })?;
        if !current {
            result = json!({"status":"failed","error":"The job, qualifications or instructions changed; draft the email again"});
        }
    }
    Ok(answer_task::complete(task, result)?)
}

enum DraftContext {
    Ineligible(&'static str),
    Ready(answer_task::Inputs),
}

/// Returns the selected saved job's eligible email-body drafting inputs from one workspace read
/// snapshot.
///
/// # Errors
/// Reports missing or stale job, ineligible application state or source evidence, or workspace
/// failure.
pub(crate) fn selected_inputs(
    ws: &Workspace,
    id: &JobIdentityId,
    body: &Value,
) -> Result<answer_task::Inputs, RequestError> {
    ws.read_snapshot(|ws| {
        let row = displayed_job(ws, id, body)?.ok_or("Job not found")?;
        match context_for_job(ws, &row)? {
            DraftContext::Ready(input) => Ok(input),
            DraftContext::Ineligible(reason) => Err(reason.into()),
        }
    })
}

fn context_for_job(ws: &Workspace, job: &StoredJob) -> Result<DraftContext, RequestError> {
    let id = &job.id;
    if !matches!(
        job.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) {
        return Ok(DraftContext::Ineligible(
            "Shortlist the job before drafting an email",
        ));
    }
    if ws.has_duplicate_hold(id)? {
        return Ok(DraftContext::Ineligible(
            "Review possible duplicate jobs before drafting an email",
        ));
    }
    let all_facts = fit_reviewed_facts(ws)?;
    if all_facts.is_empty() {
        return Ok(DraftContext::Ineligible(
            "Add reviewed qualifications before drafting an email",
        ));
    }
    let profile: Value = match ws.candidate_profile()? {
        Some(text) => serde_json::from_str(&text).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    campaign_constraints(&profile)?;
    let (listing, _) = fit_listing_excerpt(&stored_job_listing(ws, job)?);
    let instructions: String = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(2000)
        .collect();
    let question = format!("Write a concise application email body for the role {} at {}. Use only supported candidate facts, do not invent contact information, and leave the recipient and subject to the candidate.", job.title, job.employer);
    let facts = fit_semantic_pool(&all_facts, &format!("{question}\n{listing}"));
    let available_facts = all_facts.len();
    let digest = Sha256Digest::of(&json!({"version":"answer-semantic-v1","job_id":id.as_str(),"question":question,"listing":listing,"all_facts":all_facts,"facts":facts,"instructions":instructions}).to_string()).as_str().to_owned();
    Ok(DraftContext::Ready(answer_task::Inputs {
        numeric_only: false,
        max_length_utf16: None,
        min_length_utf16: None,
        session_id: id.as_str().to_owned(),
        selector: "email_body".into(),
        digest,
        question,
        listing,
        facts,
        available_facts,
        instructions,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composer_reopens_only_the_selected_heading_and_pdf_names() {
        let folder = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(folder.path()).unwrap();
        let added = crate::manual_job::add(&mut ws, &json!({"url":"https://example.invalid/role","title":"Fictional role","employer":"Example"}), 1).unwrap();
        let job = job_id(&added["id"]).unwrap();
        let listing = ws.job(&job).unwrap().unwrap();
        ws.add_document("new", "Résumé.PDF", b"%PDF-1.6", 3)
            .unwrap();
        ws.add_document("text", "notes.pdf.txt", b"private notes", 2)
            .unwrap();
        ws.add_document("old", "Previous.pdf", b"%PDF-1.6 earlier", 1)
            .unwrap();
        let request = crate::http_server::Request {
            method: "POST".into(),
            path: "/api/email-draft/context".into(),
            filename: String::new(),
            body: serde_json::to_vec(&json!({"id":job})).unwrap(),
        };
        let read = crate::workspace_read::Route::select(&request)
            .unwrap()
            .bind(&ws, &request)
            .unwrap();
        let mut bytes = Vec::new();
        read.reply(&ws, &mut bytes).unwrap();
        let response = String::from_utf8(bytes).unwrap();
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(body).unwrap(),
            json!({
                "job":{"id":job, "title":"Fictional role","employer":"Example",
                    "canonical_url":listing.canonical_url,"content_hash":listing.content_hash},
                "documents":[{"id":"new","name":"Résumé.PDF"},{"id":"old","name":"Previous.pdf"}],
            })
        );
        let missing = JobIdentityId::new("missing-role").unwrap();
        assert_eq!(
            composer_context(&ws, &missing).unwrap(),
            json!({"job":null,"documents":[]})
        );
        let database = rusqlite::Connection::open(folder.path().join("jobs.sqlite3")).unwrap();
        database
            .execute(
                "UPDATE documents SET name=?1 WHERE id='text'",
                [&[0xffu8][..]],
            )
            .unwrap();
        let partial = composer_context(&ws, &job).unwrap();
        assert_eq!(partial["job"]["id"], json!(job));
        assert_eq!(partial["unreadable_documents"], 1);
        assert_eq!(
            partial["documents"],
            json!([
                {"id":"new","name":"Résumé.PDF"},
                {"id":"old","name":"Previous.pdf"},
            ])
        );
        assert!(matches!(
            start(
                &ws,
                &json!({"id":job,"title":"Different role","employer":"Example"})
            ),
            Err(RequestError::ListingChanged)
        ));
    }
}

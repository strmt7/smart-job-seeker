//! Ordered workspace selection. A queued inspection is bound to the saved
//! opening, both routes and one task. It never approves or sends an application.
use crate::{
    request_error::RequestError, saved_listing_binding::listing_revision,
    workspace_read::review_queue_status,
};
use serde::Deserialize;
use serde_json::{json, Value};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::{
    review_list::{ReviewItem, ReviewList, CAPACITY},
    StoredJob,
};
use waypoint_workspace::Workspace;

const STALE: &str = "The review list changed. Refresh it before continuing.";
const CHANGED: &str = "The listing or application link changed. Check the job and add it again.";

pub(crate) fn binding(ws: &Workspace, job: &StoredJob) -> Result<Sha256Digest, RequestError> {
    let revision = listing_revision(job, ws.job_description(&job.id)?.as_deref());
    let destination = ws.job_application_route(&job.id)?;
    Ok(Sha256Digest::of(
        &json!([revision, destination]).to_string(),
    ))
}

/// Read eligibility and current identities under the same snapshot. Keep
/// missing rows in place until the user removes them.
pub(crate) fn read(ws: &Workspace) -> Result<Value, RequestError> {
    ws.read_snapshot(|ws| {
        let (revision, list) = ws.review_list()?;
        let mut jobs = Vec::with_capacity(list.items.len());
        for item in list.items {
            let Some(job) = ws.job(&item.job)? else {
                jobs.push(json!({"id":item.job,"status":"missing"}));
                continue;
            };
            let status = if binding(ws, &job)? != item.binding {
                json!("changed")
            } else {
                json!(review_queue_status(ws, &job)?)
            };
            jobs.push(
                json!({"id":item.job,"title":job.title,"employer":job.employer,
                "location":job.location,"status":status,"inspection_bound":item.inspection.is_some()}),
            );
        }
        Ok(json!({"revision":revision.to_string(),"jobs":jobs}))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    revision: String,
    ids: Vec<String>,
}

fn persist(ws: &Workspace, version: i64, list: &ReviewList) -> Result<(), RequestError> {
    if ws.replace_review_list(version, list)? {
        Ok(())
    } else {
        Err(STALE.into())
    }
}

/// One versioned list replacement. Replaying a lost reply is harmless.
/// A retained row always keeps its original binding, including when stale.
pub(crate) fn save(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let edit: Edit = serde_json::from_value(body.clone()).map_err(|_| "Invalid review list")?;
    let ids = &edit.ids;
    if ids.len() > CAPACITY
        || ids.iter().enumerate().any(|(i, id)| {
            id.trim().is_empty() || id.encode_utf16().count() > 200 || ids[..i].contains(id)
        })
    {
        return Err("Select up to 20 different saved jobs.".into());
    }
    let key = Sha256Digest::of(&json!([edit.revision, ids]).to_string());
    ws.write_transaction::<_, RequestError>(|ws| {
        let (version, mut list) = ws.review_list()?;
        if list.last_edit.as_ref() == Some(&key) {
            return Ok(());
        }
        if edit.revision != version.to_string() {
            return Err(STALE.into());
        }
        let mut items = Vec::with_capacity(ids.len());
        for id in ids {
            let job = JobIdentityId::new(id).map_err(|e| e.to_string())?;
            if let Some(old) = list.items.iter().find(|r| r.job == job) {
                items.push(old.clone());
            } else {
                let saved = ws.job(&job)?.ok_or("This job is no longer saved.")?;
                items.push(ReviewItem {
                    job,
                    binding: binding(ws, &saved)?,
                    inspection: None,
                });
            }
        }
        list.items = items;
        list.last_edit = Some(key);
        persist(ws, version, &list)
    })?;
    read(ws)
}

/// Called in the same writer transaction as the pending inspection. A
/// second tab holding the old revision cannot start a second task.
pub(crate) fn bind_inspection(
    ws: &Workspace,
    revision: &str,
    job: &StoredJob,
    task: &str,
) -> Result<(), RequestError> {
    let (version, mut list) = ws.review_list()?;
    let item = list
        .items
        .first_mut()
        .filter(|row| row.job == job.id && version.to_string() == revision)
        .ok_or(STALE)?;
    if item.binding != binding(ws, job)? {
        return Err(CHANGED.into());
    }
    item.inspection = Some(task.into());
    list.last_edit = None;
    persist(ws, version, &list)
}

/// Only the exact inspection that rendered can retire its row. If an
/// earlier response was lost, a second acknowledgement leaves the new
/// head untouched, even when the same opening was later re-added.
pub(crate) fn advance(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("Missing review job")?;
    let task = body["task"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("Missing inspection task")?;
    ws.write_transaction::<_, RequestError>(|ws| {
        let (version, mut list) = ws.review_list()?;
        if list
            .items
            .first()
            .is_some_and(|row| row.job.as_str() == id && row.inspection.as_deref() == Some(task))
        {
            let job = ws.job(&list.items[0].job)?.ok_or(STALE)?;
            if binding(ws, &job)? != list.items[0].binding {
                return Err(CHANGED.into());
            }
            list.items.remove(0);
            list.last_edit = None;
            persist(ws, version, &list)?;
        }
        Ok(())
    })?;
    read(ws)
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::ApplicationState;

    fn fixture(ws: &mut Workspace, id: &str) -> StoredJob {
        let job = StoredJob {
            id: JobIdentityId::new(id).unwrap(),
            title: "Engineer".into(),
            employer: "Fictional".into(),
            location: id.into(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(format!("https://example.org/{id}")),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "manual".into(),
            requisition_id: None,
            posted_at: None,
        };
        ws.import_manual_job(job, Some("Original description"))
            .unwrap();
        ws.job(&JobIdentityId::new(id).unwrap()).unwrap().unwrap()
    }

    #[test]
    fn list_survives_reopen_lost_reply_and_stale_tabs() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(dir.path()).unwrap();
        fixture(&mut ws, "Αθήνα");
        fixture(&mut ws, "Boston");
        let edit = json!({"revision":"0","ids":["Boston","Αθήνα"]});
        let saved = save(&ws, &edit).unwrap();
        assert_eq!(saved["revision"], "1");
        assert!(
            !saved.to_string().contains("description") && !saved.to_string().contains("https:")
        );
        drop(ws);
        let ws = Workspace::open(dir.path()).unwrap();
        assert_eq!(save(&ws, &edit).unwrap(), saved);
        assert_eq!(read(&ws).unwrap()["jobs"][0]["id"], "Boston");
        for invalid in [
            json!({"revision":"0","ids":[]}),
            json!({"revision":"1","ids":["missing"]}),
            json!({"revision":"1","ids":["Boston","Boston"]}),
            json!({"revision":"1","ids":[""]}),
            json!({"revision":"1","ids":[],"approve":true}),
        ] {
            assert!(save(&ws, &invalid).is_err());
            assert_eq!(read(&ws).unwrap(), saved);
        }
    }

    #[test]
    fn task_admission_rolls_back_and_late_receipts_cannot_skip_a_job() {
        let mut ws = Workspace::in_memory().unwrap();
        let first = fixture(&mut ws, "A");
        let second = fixture(&mut ws, "B");
        let initial = save(&ws, &json!({"revision":"0","ids":["A","B"]})).unwrap();
        assert!(bind_inspection(&ws, "1", &second, "wrong").is_err());
        let failed = ws.write_transaction::<(), RequestError>(|ws| {
            bind_inspection(ws, "1", &first, "lost")?;
            Err("Pending record rejected".into())
        });
        assert!(failed.is_err());
        assert_eq!(read(&ws).unwrap(), initial);
        ws.write_transaction::<_, RequestError>(|ws| {
            bind_inspection(ws, "1", &first, "exact")?;
            crate::form_task::begin_pending(ws, &first.id, "exact", 100)?;
            Ok(())
        })
        .unwrap();
        assert!(bind_inspection(&ws, "1", &first, "second-tab").is_err());
        let done = json!({"task":"exact","id":"A"});
        assert_eq!(
            advance(&ws, &json!({"task":"lost","id":"A"})).unwrap()["jobs"][0]["id"],
            "A"
        );
        let next = advance(&ws, &done).unwrap();
        assert_eq!(next["jobs"][0]["id"], "B");
        assert_eq!(advance(&ws, &done).unwrap(), next);
        let readded = save(&ws, &json!({"revision":next["revision"],"ids":["A","B"]})).unwrap();
        assert_eq!(advance(&ws, &done).unwrap(), readded);
    }

    #[test]
    fn changed_description_stays_blocked_across_unrelated_list_edits() {
        let mut ws = Workspace::in_memory().unwrap();
        let job = fixture(&mut ws, "A");
        let b = fixture(&mut ws, "B");
        save(&ws, &json!({"revision":"0","ids":["A"]})).unwrap();
        ws.replace_reviewed_description(
            &job.id,
            Some("Original description"),
            "New description",
            "101",
        )
        .unwrap();
        ws.set_job_visibility(&b.id, true, 0).unwrap();
        let result = save(&ws, &json!({"revision":"1","ids":["A","B"]})).unwrap();
        assert_eq!(result["jobs"][0]["status"], "changed");
        assert_eq!(result["jobs"][1]["status"], "archived");
        let fresh = ws.job(&job.id).unwrap().unwrap();
        assert_eq!(
            bind_inspection(&ws, "2", &fresh, "attempt")
                .unwrap_err()
                .to_string(),
            CHANGED
        );
        assert_eq!(read(&ws).unwrap(), result);
    }
}

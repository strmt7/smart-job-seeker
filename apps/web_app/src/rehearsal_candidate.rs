//! Explicit contact snapshots for the network-isolated saved-page actor.
//! Public capture requests contain only the digest, never candidate values.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
use waypoint_domain::JobIdentityId;
pub(crate) const SNAPSHOT_FILE: &str = "rehearsal-candidate.json";
pub(crate) const SNAPSHOT_BYTES: usize = 96 * 1024;
const MAX_DOCUMENTS: usize = 16;
pub(crate) const MAX_PDF_BYTES: usize = 10 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_REVIEW_BYTES: usize = 512 * 1024;
const CONTACT_ONLY_SCHEMA: u32 = 5;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    schema: u32,
    pub(crate) source_profile_sha256: String,
    pub(crate) contacts: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) documents: Vec<SnapshotDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) history: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) facts: Option<crate::rehearsal_facts::Snapshot>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    Cv,
    CoverLetter,
    Supporting,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DocumentSelection {
    pub(crate) document_id: String,
    pub(crate) role: Role,
    #[serde(default)]
    pub(crate) purpose: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) visual_attempt: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SnapshotDocument {
    pub(crate) id: String,
    pub(crate) selection: DocumentSelection,
    pub(crate) filename: String,
    pub(crate) sha256: String,
    size: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    visual_review: Option<SnapshotReview>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotReview {
    sha256: String,
    context_sha256: String,
    needs_followup: bool,
}
impl SnapshotDocument {
    /// Borrows the retained linked visual review digest, or None when no review is linked.
    pub(crate) fn visual_review_digest(&self) -> Option<&str> {
        self.visual_review
            .as_ref()
            .map(|review| review.sha256.as_str())
    }

    /// Returns the advisory description for the selected CV, cover letter or supporting PDF
    /// purpose.
    pub(crate) fn description(&self) -> String {
        match self.selection.role {
            Role::Cv => "The selected candidate CV/resume PDF".into(),
            Role::CoverLetter => "The selected candidate cover letter PDF".into(),
            Role::Supporting => format!("Selected supporting PDF: {}", self.selection.purpose),
        }
    }
}
fn document_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
/// Checks the supplied PDF selections for bounded count, distinct identities and supported
/// explicit roles/purposes and linked review shape. Does not read files.
///
/// # Errors
/// Rejects invalid, duplicate or unsupported selection.
pub(crate) fn validate_selections(selections: &[DocumentSelection]) -> Result<(), String> {
    let mut ids = std::collections::HashSet::new();
    let mut cv = false;
    let mut cover = false;
    if selections.len() > MAX_DOCUMENTS {
        return Err("Select at most 16 PDFs".into());
    }
    for selection in selections {
        if !document_id(&selection.document_id)
            || !ids.insert(&selection.document_id)
            || selection.purpose.chars().count() > 64
            || selection.purpose.chars().any(char::is_control)
            || (selection.role == Role::Supporting && selection.purpose.trim().is_empty())
            || (selection.role != Role::Supporting && !selection.purpose.is_empty())
        {
            return Err(
                "Each selected PDF needs a unique identity and an explicit, supported purpose"
                    .into(),
            );
        }
        if selection
            .visual_attempt
            .as_ref()
            .is_some_and(|id| id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("Invalid saved visual check identity".into());
        }
        let seen = match selection.role {
            Role::Cv => &mut cv,
            Role::CoverLetter => &mut cover,
            Role::Supporting => continue,
        };
        if *seen {
            return Err("Select only one CV and one cover letter".into());
        }
        *seen = true;
    }
    Ok(())
}
fn filename(role: Role, index: usize) -> String {
    match role {
        Role::Cv => "resume.pdf".into(),
        Role::CoverLetter => "cover-letter.pdf".into(),
        Role::Supporting => format!("supporting-{index}.pdf"),
    }
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|_| "Cannot create immutable candidate input")?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "Cannot retain candidate input".into())
}
fn retain(directory: &Path, snapshot: &Snapshot) -> Result<String, String> {
    let bytes =
        serde_json::to_vec_pretty(snapshot).map_err(|_| "Cannot encode candidate snapshot")?;
    if bytes.len() > SNAPSHOT_BYTES {
        return Err("Candidate snapshot exceeds its size limit".into());
    }
    write_new(&directory.join(SNAPSHOT_FILE), &bytes)?;
    Ok(waypoint_domain::sha256_hex(&bytes))
}
fn document_root(directory: &Path) -> Result<std::path::PathBuf, String> {
    ordinary(directory, true)?;
    let attempt = directory
        .parent()
        .ok_or("Candidate record is unavailable")?;
    ordinary(attempt, true)?;
    let materials = attempt.join("materials");
    ordinary(&materials, true)?;
    Ok(materials.join("rehearsal-documents"))
}
#[cfg(test)]
pub(crate) fn stage_selected(
    ws: &waypoint_workspace::Workspace,
    directory: &Path,
    job: &str,
    raw_profile: Option<&str>,
    selections: &[DocumentSelection],
) -> Result<String, String> {
    stage_inputs(
        ws,
        directory,
        job,
        raw_profile,
        InputSelection {
            contacts: raw_profile.is_some(),
            ..Default::default()
        },
        selections,
        || Ok(()),
    )
}

#[derive(Clone, Copy, Default)]
pub(crate) struct InputSelection {
    pub(crate) contacts: bool,
    pub(crate) history: bool,
    pub(crate) facts: bool,
}

/// Stages only the selected saved candidate material under the supplied job and owned directory,
/// binding its exact retained snapshot digest. Uses the supplied active-work guard.
///
/// # Errors
/// Rejects invalid selection or job, changed/unavailable material, refused guard or archive write
/// failure.
pub(crate) fn stage_inputs(
    ws: &waypoint_workspace::Workspace,
    directory: &Path,
    job: &str,
    raw_profile: Option<&str>,
    selection: InputSelection,
    selections: &[DocumentSelection],
    check_active: impl Fn() -> Result<(), String>,
) -> Result<String, String> {
    check_active()?;
    let InputSelection {
        contacts: use_contacts,
        history: use_history,
        facts: use_facts,
    } = selection;
    ordinary(directory, true)?;
    if !document_id(job) {
        return Err("Invalid candidate job binding".into());
    }
    validate_selections(selections)?;
    if selections.is_empty() && !use_contacts && !use_history && !use_facts {
        return Err("Select saved candidate information or candidate PDFs".into());
    }
    if (use_contacts || use_history || use_facts)
        && raw_profile.is_none_or(|raw| raw.len() > 256 * 1024)
    {
        return Err("Saved candidate profile is unavailable or exceeds its limit".into());
    }
    if raw_profile.is_some() && !use_contacts && !use_history && !use_facts {
        return Err("Saved candidate information was not selected".into());
    }
    let profile: Value = match raw_profile {
        Some(raw) => serde_json::from_str(raw).map_err(|_| "Saved candidate profile is invalid")?,
        None => json!({}),
    };
    let contacts = if use_contacts {
        crate::suggestions::contact_profile_snapshot(&profile)?
    } else {
        json!({})
    };
    let history = if use_history {
        Some(crate::candidate_history::checked_snapshot(
            profile["career_history"]
                .as_str()
                .ok_or("Add checked career history before using this option")?,
        )?)
    } else {
        None
    };
    let facts = use_facts
        .then(|| crate::rehearsal_facts::Snapshot::stage(ws, &profile))
        .transpose()?;
    let mut total = 0usize;
    let mut infos = Vec::new();
    for selection in selections {
        check_active()?;
        let info = ws
            .document_info(&selection.document_id)
            .map_err(|_| "Cannot read selected document metadata")?
            .ok_or("A selected document is no longer available")?;
        total = total
            .checked_add(info.size)
            .ok_or("Selected documents exceed their limit")?;
        if info.size == 0
            || info.size > MAX_PDF_BYTES
            || total > MAX_TOTAL_BYTES
            || !info.name.to_ascii_lowercase().ends_with(".pdf")
        {
            return Err(
                "Use PDFs up to 10 MiB each and 64 MiB in total; convert other formats first"
                    .into(),
            );
        }
        infos.push(info);
    }
    let root = document_root(directory)?;
    if !selections.is_empty() {
        fs::create_dir(&root).map_err(|_| "Cannot create candidate PDF folder")?;
    }
    let mut documents = Vec::new();
    for (index, (selection, info)) in selections.iter().zip(infos).enumerate() {
        check_active()?;
        let bytes = ws
            .document_content(&selection.document_id)
            .map_err(|_| "Cannot read selected PDF")?
            .ok_or("A selected PDF is no longer available")?;
        if bytes.len() != info.size || !bytes.starts_with(b"%PDF-") {
            return Err("Selected PDF bytes do not match their metadata or format".into());
        }
        check_active()?;
        let filename = filename(selection.role, index);
        let visual_review = selection
            .visual_attempt
            .as_deref()
            .map(|attempt| {
                let job = JobIdentityId::new(job).map_err(|error| error.to_string())?;
                let review =
                    crate::document_context::verified_visual_review(ws, &job, attempt, &bytes)?;
                let encoded = serde_json::to_vec(&review)
                    .map_err(|_| "Cannot encode the saved visual check")?;
                if encoded.len() > MAX_REVIEW_BYTES {
                    return Err("Saved visual check exceeds its size limit".into());
                }
                let context_sha256 = review["context_sha256"]
                    .as_str()
                    .ok_or("Saved visual check has no context")?
                    .to_owned();
                check_active()?;
                write_new(
                    &directory.join(format!("candidate-{filename}.review.json")),
                    &encoded,
                )?;
                Ok::<_, String>(SnapshotReview {
                    sha256: waypoint_domain::sha256_hex(&encoded),
                    context_sha256,
                    needs_followup: crate::document_visual::needs_followup(&review),
                })
            })
            .transpose()?;
        write_new(&root.join(&filename), &bytes)?;
        documents.push(SnapshotDocument {
            id: format!("document-{index}"),
            selection: selection.clone(),
            filename,
            sha256: waypoint_domain::sha256_hex(&bytes),
            size: bytes.len(),
            visual_review,
        });
    }
    check_active()?;
    retain(
        directory,
        &Snapshot {
            schema: if use_facts {
                4
            } else if use_history {
                3
            } else if documents.is_empty() {
                CONTACT_ONLY_SCHEMA
            } else {
                2
            },
            source_profile_sha256: raw_profile
                .map(|raw| waypoint_domain::sha256_hex(raw.as_bytes()))
                .unwrap_or_default(),
            contacts,
            job_id: Some(job.into()),
            documents,
            history,
            facts,
        },
    )
}
fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}
fn ordinary(path: &Path, is_directory: bool) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|_| "Candidate snapshot is unavailable")?;
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let linked = metadata.file_type().is_symlink();
    if linked || (is_directory && !metadata.is_dir()) || (!is_directory && !metadata.is_file()) {
        return Err("Candidate snapshot needs a regular local file and directory".into());
    }
    Ok(())
}
#[cfg(test)]
pub(crate) fn stage(directory: &Path, raw_profile: &str) -> Result<String, String> {
    ordinary(directory, true)?;
    if raw_profile.len() > 256 * 1024 {
        return Err("Saved profile exceeds the rehearsal input limit".into());
    }
    let profile: Value =
        serde_json::from_str(raw_profile).map_err(|_| "Saved contact profile is invalid")?;
    let contacts = crate::suggestions::contact_profile_snapshot(&profile)?;
    let snapshot = Snapshot {
        schema: 1,
        source_profile_sha256: waypoint_domain::sha256_hex(raw_profile.as_bytes()),
        contacts,
        job_id: None,
        documents: Vec::new(),
        history: None,
        facts: None,
    };
    retain(directory, &snapshot)
}
/// Returns the bounded retained candidate snapshot only when its bytes and content satisfy the
/// supplied expected digest and snapshot contract.
///
/// # Errors
/// Rejects invalid, missing, changed or unsupported snapshot evidence.
pub(crate) fn load(directory: &Path, expected: &str) -> Result<Snapshot, String> {
    if !digest(expected) {
        return Err("Invalid candidate snapshot binding".into());
    }
    ordinary(directory, true)?;
    let path = directory.join(SNAPSHOT_FILE);
    ordinary(&path, false)?;
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .and_then(|file| file.take(SNAPSHOT_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read candidate snapshot")?;
    if bytes.len() > SNAPSHOT_BYTES || waypoint_domain::sha256_hex(&bytes) != expected {
        return Err("Candidate snapshot changed or exceeds its limit".into());
    }
    let snapshot: Snapshot =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid candidate snapshot")?;
    let history_valid = match &snapshot.history {
        Some(raw) => {
            matches!(snapshot.schema, 3 | 4)
                && crate::candidate_history::checked_snapshot(raw)? == *raw
        }
        None => snapshot.schema != 3,
    };
    let facts_valid = match &snapshot.facts {
        Some(facts) => {
            facts.validate()?;
            snapshot.schema == 4
        }
        None => snapshot.schema != 4,
    };
    let contacts_empty = snapshot.contacts == json!({});
    let profile_valid = if snapshot.source_profile_sha256.is_empty() {
        snapshot.schema == 2 && contacts_empty
    } else {
        digest(&snapshot.source_profile_sha256)
            && ((matches!(snapshot.schema, 3 | 4) && contacts_empty)
                || crate::suggestions::contact_profile_snapshot(&snapshot.contacts)?
                    == snapshot.contacts)
    };
    if !profile_valid
        || !history_valid
        || !facts_valid
        || !matches!(snapshot.schema, 1..=CONTACT_ONLY_SCHEMA)
        || (snapshot.schema == 1
            && (bytes.len() > 48 * 1024
                || snapshot.job_id.is_some()
                || !snapshot.documents.is_empty()))
        || (snapshot.schema != 1 && snapshot.job_id.as_deref().is_none_or(|id| !document_id(id)))
        || (snapshot.schema == 2 && snapshot.documents.is_empty())
        || (snapshot.schema == CONTACT_ONLY_SCHEMA && !snapshot.documents.is_empty())
    {
        return Err("Candidate snapshot contains unsupported data".into());
    }
    let selections: Vec<_> = snapshot
        .documents
        .iter()
        .map(|doc| doc.selection.clone())
        .collect();
    validate_selections(&selections)?;
    let mut total = 0usize;
    for (index, doc) in snapshot.documents.iter().enumerate() {
        total = total
            .checked_add(doc.size)
            .ok_or("Candidate PDFs exceed their size limit")?;
        if doc.id != format!("document-{index}")
            || doc.filename != filename(doc.selection.role, index)
            || !digest(&doc.sha256)
            || doc.size == 0
            || doc.size > MAX_PDF_BYTES
            || total > MAX_TOTAL_BYTES
            || doc.selection.visual_attempt.is_some() != doc.visual_review.is_some()
            || doc
                .visual_review
                .as_ref()
                .is_some_and(|review| !digest(&review.sha256) || !digest(&review.context_sha256))
        {
            return Err("Invalid candidate document binding".into());
        }
    }
    Ok(snapshot)
}

/// Verifies the retained staged candidate snapshot and its selected materials for the exact
/// job/source binding, returning its verified metadata.
///
/// # Errors
/// Reports missing, changed or invalid staged evidence.
pub(crate) fn verify_staged_inputs(
    directory: &Path,
    job: &str,
    binding: &str,
    reported: Option<&Value>,
) -> Result<Value, String> {
    let snapshot = load(directory, binding)?;
    snapshot.attachments(directory, job)?;
    let metadata = snapshot.metadata(binding);
    if reported.is_some_and(|reported| reported != &metadata) {
        return Err("Saved form inputs differ from the prepared candidate snapshot".into());
    }
    Ok(metadata)
}

/// Updates the supplied preview projection with the current status of retained linked visual-
/// context digests when present. Missing current evidence is represented as unavailable. Does not
/// write the archive.
pub(crate) fn project_review_currency(
    ws: &waypoint_workspace::Workspace,
    job: &JobIdentityId,
    preview: &mut Value,
) {
    let Some(documents) = preview["verified_candidate_inputs"]["documents"].as_array() else {
        return;
    };
    let reviews: Vec<_> = documents
        .iter()
        .filter_map(|doc| doc["visual_review"]["context_sha256"].as_str())
        .collect();
    if !reviews.is_empty() {
        let current = crate::document_context::document_visual_digest(ws, job)
            .ok()
            .map(|context| reviews.iter().all(|review| *review == context.as_str()));
        preview["linked_visual_context_current"] = json!(current);
    }
}

impl Snapshot {
    /// Returns the retained candidate snapshot metadata for the supplied binding, including
    /// selected source scopes and digest/receipt observations. Does not establish current
    /// evidence.
    pub(crate) fn metadata(&self, binding: &str) -> Value {
        let mut value = json!({"scope":"saved_candidate_contacts","snapshot_sha256":binding,"source_profile_sha256":self.source_profile_sha256,"profile_sha256":waypoint_domain::sha256_hex(self.contacts.to_string().as_bytes()),"documents":"not_selected"});
        if matches!(self.schema, 2..=CONTACT_ONLY_SCHEMA) {
            value["scope"] = json!("saved_candidate_materials");
            value["contacts_selected"] = json!(self
                .contacts
                .as_object()
                .is_some_and(|contacts| !contacts.is_empty()));
            value["documents"] = json!(self.documents);
            value["document_review"] =
                json!(
                    if self.documents.iter().any(|doc| doc.visual_review.is_some()) {
                        "saved_checks_linked"
                    } else {
                        "not_established_by_selection"
                    }
                );
        }
        if let Some(history) = &self.history {
            value["history_selected"] = json!(true);
            value["history_sha256"] = json!(waypoint_domain::sha256_hex(history.as_bytes()));
            value["history_records"] = json!(crate::candidate_history::reviewed(history)
                .map(|records| records.len())
                .ok());
        }
        if let Some(facts) = &self.facts {
            if let Some(metadata) = facts.metadata().as_object() {
                for (key, item) in metadata {
                    value[key] = item.clone();
                }
            }
        }
        value
    }
    /// Returns the retained selected PDF attachment binding for the exact job after verifying the
    /// staged files, or None when no attachments are selected. Does not upload.
    ///
    /// # Errors
    /// Rejects mismatched job, changed/unavailable file or invalid retained attachment evidence.
    pub(crate) fn attachments(
        &self,
        directory: &Path,
        job: &str,
    ) -> Result<Option<waypoint_browser::rehearsal::RehearsalAttachments>, String> {
        if self.schema == 1 {
            return Ok(None);
        }
        if self.job_id.as_deref() != Some(job) {
            return Err("Candidate information belongs to a different job".into());
        }
        if self.documents.is_empty() {
            return Ok(None);
        }
        let root = document_root(directory)?;
        ordinary(&root, true)?;
        let mut files = std::collections::BTreeMap::new();
        const CHANGED: &str = "Candidate PDF changed after selection";
        const READ_ERROR: &str = "Cannot verify candidate PDF";
        for doc in &self.documents {
            let path = root.join(&doc.filename);
            ordinary(&path, false)?;
            let mut stream = fs::File::open(path)
                .map_err(|_| READ_ERROR)?
                .take(doc.size as u64 + 1);
            let mut header = [0; 5];
            stream
                .read_exact(&mut header)
                .map_err(|error| match error.kind() {
                    std::io::ErrorKind::UnexpectedEof => CHANGED,
                    _ => READ_ERROR,
                })?;
            if &header != b"%PDF-" {
                return Err(CHANGED.into());
            }
            let (digest, bytes) = waypoint_domain::sha256_stream(header.as_slice().chain(stream))
                .map_err(|_| READ_ERROR)?;
            if bytes != doc.size as u64 || digest != doc.sha256 {
                return Err(CHANGED.into());
            }
            if let Some(review) = &doc.visual_review {
                let path = directory.join(format!("candidate-{}.review.json", doc.filename));
                let (digest, _) =
                    crate::recorded_preview::fingerprint_file(&path, MAX_REVIEW_BYTES)?;
                if digest != review.sha256 {
                    return Err("Archived visual check changed after selection".into());
                }
            }
            files.insert(doc.filename.clone(), doc.sha256.clone());
        }
        Ok(Some(waypoint_browser::rehearsal::RehearsalAttachments {
            root,
            files,
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn selected(id: &str, role: Role) -> DocumentSelection {
        DocumentSelection {
            document_id: id.into(),
            role,
            purpose: String::new(),
            visual_attempt: None,
        }
    }
    fn folders() -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("materials")).unwrap();
        let snapshots = folder.path().join("screenshots");
        fs::create_dir(&snapshots).unwrap();
        (folder, snapshots)
    }
    #[test]
    fn qualification_only_snapshots_bind_claims_without_demo_contacts_or_documents() {
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let claim = ws
            .add_fact(
                "Fictional checked qualification",
                waypoint_workspace::FactOrigin::UserAttested,
            )
            .unwrap();
        ws.add_fact(
            "Unreviewed canary",
            waypoint_workspace::FactOrigin::ModelInferred,
        )
        .unwrap();
        let (_root, directory) = folders();
        let binding = stage_inputs(
            &ws,
            &directory,
            "job",
            Some("{}"),
            InputSelection {
                facts: true,
                ..Default::default()
            },
            &[],
            || Ok(()),
        )
        .unwrap();
        let loaded = load(&directory, &binding).unwrap();
        assert_eq!(loaded.schema, 4);
        assert_eq!(loaded.contacts, json!({}));
        assert!(loaded.documents.is_empty());
        assert!(loaded.history.is_none());
        assert_eq!(loaded.facts.as_ref().unwrap().facts[0].id, claim);
        assert_eq!(loaded.metadata(&binding)["facts_selected"], true);
        assert!(!fs::read_to_string(directory.join(SNAPSHOT_FILE))
            .unwrap()
            .contains("canary"));
        let mut value: Value =
            serde_json::from_slice(&fs::read(directory.join(SNAPSHOT_FILE)).unwrap()).unwrap();
        value["facts"]["facts"][0]["status"] = json!("inferred");
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(directory.join(SNAPSHOT_FILE), &bytes).unwrap();
        assert!(load(&directory, &waypoint_domain::sha256_hex(&bytes)).is_err());
    }

    fn workspace() -> waypoint_workspace::Workspace {
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.add_document(
            "cv",
            "Private CV.pdf",
            include_bytes!("rehearsal-sample.pdf"),
            1,
        )
        .unwrap();
        ws.add_document(
            "letter",
            "Letter.pdf",
            include_bytes!("rehearsal-cover-letter.pdf"),
            2,
        )
        .unwrap();
        ws
    }
    #[test]
    fn selected_pdfs_are_immutable_job_bound_and_never_introduce_demo_contacts() {
        let ws = workspace();
        let (_folder, snapshots) = folders();
        let selections = vec![
            selected("cv", Role::Cv),
            selected("letter", Role::CoverLetter),
        ];
        let binding = stage_selected(&ws, &snapshots, "job-one", None, &selections).unwrap();
        let snapshot = load(&snapshots, &binding).unwrap();
        assert_eq!(snapshot.contacts, json!({}));
        assert_eq!(snapshot.metadata(&binding)["contacts_selected"], false);
        assert_eq!(
            snapshot.metadata(&binding)["document_review"],
            "not_established_by_selection"
        );
        let attachments = snapshot
            .attachments(&snapshots, "job-one")
            .unwrap()
            .unwrap();
        assert_eq!(attachments.files.len(), 2);
        assert_ne!(
            attachments.files["resume.pdf"],
            attachments.files["cover-letter.pdf"]
        );
        assert_eq!(
            fs::read(attachments.root.join("resume.pdf")).unwrap(),
            ws.document_content("cv").unwrap().unwrap()
        );
        assert!(snapshot.attachments(&snapshots, "job-two").is_err());
        assert!(stage_selected(&ws, &snapshots, "job-one", None, &selections).is_err());
        fs::write(
            attachments.root.join("resume.pdf"),
            include_bytes!("rehearsal-cover-letter.pdf"),
        )
        .unwrap();
        assert!(snapshot.attachments(&snapshots, "job-one").is_err());
        assert_eq!(
            ws.document_content("cv").unwrap().unwrap(),
            include_bytes!("rehearsal-sample.pdf")
        );
    }

    #[test]
    fn stopping_during_pdf_staging_keeps_partial_files_without_a_snapshot() {
        let ws = workspace();
        let (_folder, snapshots) = folders();
        let root = document_root(&snapshots).unwrap();
        let result = stage_inputs(
            &ws,
            &snapshots,
            "job",
            None,
            InputSelection::default(),
            &[
                selected("cv", Role::Cv),
                selected("letter", Role::CoverLetter),
            ],
            || {
                if root.join("resume.pdf").exists() {
                    Err("fixture stopped after the first PDF".into())
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(result.unwrap_err(), "fixture stopped after the first PDF");
        assert!(root.join("resume.pdf").is_file());
        assert!(!root.join("cover-letter.pdf").exists());
        assert!(!snapshots.join(SNAPSHOT_FILE).exists());
    }

    #[test]
    fn archived_pdf_verification_requires_exact_size_and_pdf_header() {
        let ws = workspace();
        let (_folder, snapshots) = folders();
        let binding =
            stage_selected(&ws, &snapshots, "job", None, &[selected("cv", Role::Cv)]).unwrap();
        let mut snapshot = load(&snapshots, &binding).unwrap();
        let path = document_root(&snapshots).unwrap().join("resume.pdf");
        let original = fs::read(&path).unwrap();
        let mut longer = original.clone();
        longer.push(b' ');
        let mut invalid_header = original.clone();
        invalid_header[0] = b'!';
        let variants: [&[u8]; 3] = [&longer, &original[..original.len() - 1], &invalid_header];
        for changed in variants {
            fs::write(&path, changed).unwrap();
            snapshot.documents[0].sha256 = waypoint_domain::sha256_hex(changed);
            assert!(snapshot.attachments(&snapshots, "job").is_err());
        }
        fs::write(&path, &original).unwrap();
        snapshot.documents[0].sha256 = waypoint_domain::sha256_hex(&original);
        assert!(snapshot.attachments(&snapshots, "job").unwrap().is_some());
    }

    #[test]
    fn selected_contact_source_and_document_purposes_remain_explicit() {
        let ws = workspace();
        let (_folder, snapshots) = folders();
        let raw = r#"{"first_name":"Noor","email":"noor@example.invalid","custom_instructions":"not a contact"}"#;
        let mut support = selected("letter", Role::Supporting);
        support.purpose = "Professional registration".into();
        let binding = stage_selected(&ws, &snapshots, "job", Some(raw), &[support]).unwrap();
        let snapshot = load(&snapshots, &binding).unwrap();
        assert_eq!(
            snapshot.contacts,
            json!({"first_name":"Noor","email":"noor@example.invalid"})
        );
        assert_eq!(
            snapshot.source_profile_sha256,
            waypoint_domain::sha256_hex(raw.as_bytes())
        );
        assert_eq!(
            snapshot.documents[0].description(),
            "Selected supporting PDF: Professional registration"
        );
        assert_eq!(snapshot.documents[0].filename, "supporting-0.pdf");
        assert_eq!(
            snapshot.metadata(&binding)["scope"],
            "saved_candidate_materials"
        );
        assert_eq!(snapshot.metadata(&binding)["contacts_selected"], true);
    }
    #[test]
    fn unsupported_duplicate_and_ambiguous_document_selections_are_refused() {
        for value in [
            json!({"document_id":"cv","role":"unknown"}),
            json!({"document_id":"cv","role":"cv","path":"x"}),
        ] {
            assert!(serde_json::from_value::<DocumentSelection>(value).is_err());
        }
        for selections in [
            vec![selected("../cv", Role::Cv)],
            vec![selected("cv", Role::Supporting)],
            vec![selected("cv", Role::Cv), selected("cv", Role::CoverLetter)],
            vec![selected("cv", Role::Cv), selected("letter", Role::Cv)],
            (0..17)
                .map(|n| DocumentSelection {
                    document_id: format!("id-{n}"),
                    role: Role::Supporting,
                    purpose: "Certificate".into(),
                    visual_attempt: None,
                })
                .collect(),
            vec![DocumentSelection {
                document_id: "cv".into(),
                role: Role::Supporting,
                purpose: "x".repeat(65),
                visual_attempt: None,
            }],
            vec![DocumentSelection {
                document_id: "cv".into(),
                role: Role::Supporting,
                purpose: "a\nb".into(),
                visual_attempt: None,
            }],
        ] {
            assert!(validate_selections(&selections).is_err());
        }
    }
    #[test]
    fn missing_wrong_format_and_oversized_documents_never_become_candidate_inputs() {
        let ws = workspace();
        ws.add_document("docx", "Template.docx", b"PK", 1).unwrap();
        ws.add_document("invalid", "Broken.pdf", b"not a PDF", 1)
            .unwrap();
        let mut large = vec![b'x'; MAX_PDF_BYTES + 1];
        large[..5].copy_from_slice(b"%PDF-");
        ws.add_document("large", "Large.pdf", &large, 1).unwrap();
        drop(large);
        for id in ["missing", "docx", "invalid", "large"] {
            let (_folder, snapshots) = folders();
            assert!(
                stage_selected(&ws, &snapshots, "job", None, &[selected(id, Role::Cv)]).is_err()
            );
            assert!(!snapshots.join(SNAPSHOT_FILE).exists());
        }
    }
    #[test]
    fn hash_bound_catalog_cannot_change_paths_roles_aliases_or_resource_limits() {
        let ws = workspace();
        for (key, value) in [
            ("filename", json!("../resume.pdf")),
            ("id", json!("resume")),
            ("size", json!(MAX_PDF_BYTES + 1)),
            ("sha256", json!("bad")),
        ] {
            let (_folder, snapshots) = folders();
            let _ =
                stage_selected(&ws, &snapshots, "job", None, &[selected("cv", Role::Cv)]).unwrap();
            let path = snapshots.join(SNAPSHOT_FILE);
            let mut data: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            data["documents"][0][key] = value;
            let bytes = serde_json::to_vec(&data).unwrap();
            fs::write(path, &bytes).unwrap();
            assert!(load(&snapshots, &waypoint_domain::sha256_hex(&bytes)).is_err());
        }
    }
    fn checked_history() -> String {
        json!({"version":1,"employment":[{"id":"a".repeat(32),"employer":"Fictional Northstar","title":"Quality engineer","start_date":"2021","current":true,"reviewed":true},{"id":"b".repeat(32),"employer":"Unreviewed private employer","title":"Unreviewed role","reviewed":false}],"education":[]}).to_string()
    }
    #[test]
    fn history_only_snapshots_exclude_unchecked_records_and_demo_contacts() {
        let ws = workspace();
        let (_folder, snapshots) = folders();
        let raw=json!({"career_history":checked_history(),"first_name":"Avery","instructions":"private instructions"}).to_string();
        let binding = stage_inputs(
            &ws,
            &snapshots,
            "job",
            Some(&raw),
            InputSelection {
                history: true,
                ..Default::default()
            },
            &[],
            || Ok(()),
        )
        .unwrap();
        let snapshot = load(&snapshots, &binding).unwrap();
        assert_eq!(snapshot.contacts, json!({}));
        let history = snapshot.history.as_ref().unwrap();
        assert!(!history.contains("Unreviewed private employer"));
        assert!(!history.contains("private instructions"));
        assert_eq!(
            crate::candidate_history::reviewed(history).unwrap().len(),
            1
        );
        assert_eq!(snapshot.metadata(&binding)["contacts_selected"], false);
        assert_eq!(snapshot.metadata(&binding)["history_selected"], true);
        assert_eq!(snapshot.metadata(&binding)["history_records"], 1);
        assert!(snapshot.attachments(&snapshots, "job").unwrap().is_none());
        assert!(snapshot.attachments(&snapshots, "another-job").is_err());
        assert!(!snapshots
            .parent()
            .unwrap()
            .join("materials/rehearsal-documents")
            .exists());
    }
    #[test]
    fn history_catalogs_reject_unchecked_or_malformed_input_even_with_a_new_hash() {
        let ws = workspace();
        for history in [
            "".into(),
            "not JSON".into(),
            json!({"version":1,"employment":[],"education":[]}).to_string(),
        ] {
            let (_folder, snapshots) = folders();
            let raw = json!({"career_history":history}).to_string();
            assert!(stage_inputs(
                &ws,
                &snapshots,
                "job",
                Some(&raw),
                InputSelection {
                    history: true,
                    ..Default::default()
                },
                &[],
                || Ok(())
            )
            .is_err());
            assert!(!snapshots.join(SNAPSHOT_FILE).exists());
        }
        let (_folder, snapshots) = folders();
        let raw = json!({"career_history":checked_history()}).to_string();
        let binding = stage_inputs(
            &ws,
            &snapshots,
            "job",
            Some(&raw),
            InputSelection {
                history: true,
                ..Default::default()
            },
            &[],
            || Ok(()),
        )
        .unwrap();
        let mut snapshot = load(&snapshots, &binding).unwrap();
        snapshot.history = Some(checked_history());
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        fs::write(snapshots.join(SNAPSHOT_FILE), &bytes).unwrap();
        assert!(load(&snapshots, &waypoint_domain::sha256_hex(&bytes)).is_err());
    }
    #[test]
    fn selected_contacts_bind_to_the_job_without_needing_other_materials() {
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let (_folder, snapshots) = folders();
        let selection = InputSelection {
            contacts: true,
            ..Default::default()
        };
        let raw = r#"{"email":"person@example.invalid","work_authorization":"yes"}"#;
        let binding = stage_inputs(
            &ws,
            &snapshots,
            "selected-job",
            Some(raw),
            selection,
            &[],
            || Ok(()),
        )
        .unwrap();
        let snapshot = load(&snapshots, &binding).unwrap();
        assert_eq!(snapshot.schema, CONTACT_ONLY_SCHEMA);
        assert_eq!(snapshot.contacts, json!({"email":"person@example.invalid"}));
        let metadata = verify_staged_inputs(&snapshots, "selected-job", &binding, None).unwrap();
        assert_eq!(metadata["contacts_selected"], true);
        assert_eq!(metadata["documents"], json!([]));
        assert!(verify_staged_inputs(&snapshots, "another-job", &binding, None).is_err());

        let mut malformed = snapshot;
        malformed.contacts = json!({});
        let bytes = serde_json::to_vec(&malformed).unwrap();
        fs::write(snapshots.join(SNAPSHOT_FILE), &bytes).unwrap();
        assert!(load(&snapshots, &waypoint_domain::sha256_hex(&bytes)).is_err());
        let (_folder, empty) = folders();
        assert!(stage_inputs(
            &ws,
            &empty,
            "selected-job",
            Some("{}"),
            selection,
            &[],
            || Ok(())
        )
        .unwrap_err()
        .contains("Add saved contact details"));
        assert!(!empty.join(SNAPSHOT_FILE).exists());
    }

    #[test]
    fn contacts_are_explicit_bounded_and_never_replaced_by_demo_values() {
        let root = tempfile::tempdir().unwrap();
        let raw = r#"{"email":"case-two@example.invalid","first_name":"Morgan","country":"France","work_authorization":"yes","custom_instructions":"secret","api_key":"private","phone":12}"#;
        let binding = stage(root.path(), raw).unwrap();
        let snapshot = load(root.path(), &binding).unwrap();
        assert_eq!(
            snapshot.contacts,
            json!({"email":"case-two@example.invalid","first_name":"Morgan","country":"France"})
        );
        assert_eq!(
            snapshot.source_profile_sha256,
            waypoint_domain::sha256_hex(raw.as_bytes())
        );
        assert_eq!(snapshot.metadata(&binding)["documents"], "not_selected");
        assert!(
            stage(root.path(), raw).is_err(),
            "existing immutable input must not be overwritten"
        );
        assert!(load(root.path(), &"0".repeat(64)).is_err());
        assert!(load(root.path(), "../elsewhere").is_err());
        fs::write(root.path().join(SNAPSHOT_FILE), b"changed").unwrap();
        assert!(load(root.path(), &binding).is_err());
        for profile in [
            json!({}),
            json!({"email":" "}),
            json!({"first_name":"x".repeat(2001)}),
            json!({"consent":true}),
            json!([]),
        ] {
            let folder = tempfile::tempdir().unwrap();
            assert!(stage(folder.path(), &profile.to_string()).is_err());
            assert!(!folder.path().join(SNAPSHOT_FILE).exists());
        }
    }
    #[test]
    fn even_hash_bound_inputs_cannot_introduce_extra_fields_or_values() {
        for bytes in [br#"{"schema":1,"source_profile_sha256":"bad","contacts":{"email":"m@example.invalid"}}"#.to_vec(),serde_json::to_vec(&json!({"schema":1,"source_profile_sha256":"a".repeat(64),"contacts":{"email":"m@example.invalid","password":"private"}})).unwrap(),serde_json::to_vec(&json!({"schema":1,"source_profile_sha256":"a".repeat(64),"contacts":{"email":"m@example.invalid"},"instructions":"private"})).unwrap(),vec![b'x';SNAPSHOT_BYTES+1]] {
            let folder=tempfile::tempdir().unwrap();fs::write(folder.path().join(SNAPSHOT_FILE),&bytes).unwrap();
            assert!(load(folder.path(),&waypoint_domain::sha256_hex(&bytes)).is_err());
        }
    }
}

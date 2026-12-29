//! User-selected navigation to an application link in the current page.
use crate::{
    form_preview,
    form_task::{self, Delivery, ModelSource},
    manual_job, ReviewSession,
};
use std::sync::{atomic::AtomicBool, Arc, Mutex};
use std::thread::JoinHandle;
use waypoint_applications::driver::{BrowserDriver, PageLink};
use waypoint_applications::form_mapping::BrowserCommand;
use waypoint_domain::Sha256Digest;
use waypoint_policy::Operation;

const NAVIGATION_STOPPED: &str = "Application navigation was stopped";
const NAVIGATION_INTERRUPTED: &str = "Navigation stopped unexpectedly";

struct Task {
    id: String,
    job_id: waypoint_domain::JobIdentityId,
    inspection_task_id: String,
    pending_revision: i64,
    delivery: Arc<Delivery<CompletedNavigation>>,
    cancelled: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    failure: Option<NavigationFailure>,
}

pub struct CompletedNavigation {
    pub session: ReviewSession,
    pub pending_revision: i64,
    pub experience_revisions: Vec<(String, u64)>,
    pub inference: Option<serde_json::Value>,
    pub(crate) observed_url: Option<String>,
}

/// Require a complete fresh readback. The first selector anchors the
/// bounded native check. A cutoff or missing mapping fails the whole check.
pub(crate) fn retained_answers_match(
    driver: &mut waypoint_browser::CdpDriver,
    preview: &form_preview::FormPreview,
    completed: &[String],
) -> bool {
    completed.first().is_some_and(|first| {
        let checked = driver.with_review_timeout(|driver| {
            form_preview::verify_completed_fields(driver, preview, completed, first)
        });
        checked.verified == completed.len() && require_checked_previous_answers(&checked).is_ok()
    })
}

/// Proof for a single expanded form. Only the latest browser snapshot is
/// retained, together with the reviewed answers across consecutive additions.
pub(crate) struct Rescan {
    source_session: String,
    reinspected: bool,
    proof: Box<waypoint_browser::ReviewExtension>,
    answers: form_preview::FormPreview,
    selectors: Vec<String>,
}

/// Merge completed answers only. A later reviewed edit supersedes an earlier
/// answer for the same control. An unchecked field retains its previous value.
fn carried_answers(
    previous: Option<form_preview::FormPreview>,
    batch: &form_preview::FormPreview,
    completed: &[String],
) -> Option<form_preview::FormPreview> {
    if completed.is_empty() {
        return None;
    }
    let mut mappings = previous.map(|p| p.suggestions).unwrap_or_default();
    mappings.retain(|m| !completed.contains(&m.field_selector));
    for selector in completed {
        let mut candidates = batch
            .suggestions
            .iter()
            .filter(|m| &m.field_selector == selector);
        let mapping = candidates.next()?;
        if candidates.next().is_some() || mappings.iter().any(|m| &m.field_selector == selector) {
            return None;
        }
        mappings.push(mapping.clone());
    }
    Some(form_preview::FormPreview {
        schema: batch.schema.clone(),
        suggestions: mappings,
        manual_review: Vec::new(),
        model_review_selectors: Default::default(),
    })
}

impl Rescan {
    pub(crate) fn begin(session: &mut ReviewSession) -> Result<Option<Box<Self>>, String> {
        let prior = session.rescan.take();
        let Some(proof) = session.driver.take_review_extension() else {
            // Ordinary navigation or a manual inspection starts a new scope.
            return Ok(None);
        };
        let answers = carried_answers(
            prior.map(|previous| previous.answers),
            &session.preview,
            &session.completed_selectors,
        )
        .ok_or("Earlier answers are incomplete. Inspect the application again.")?;
        let selectors = answers
            .suggestions
            .iter()
            .map(|m| m.field_selector.clone())
            .collect();
        Ok(Some(Box::new(Self {
            source_session: session.id.clone(),
            reinspected: false,
            proof,
            answers,
            selectors,
        })))
    }

    /// Only a new inspection can refresh a prior observation. An automatic
    /// addition still consumes a one-use proof and starts with strict identity.
    fn prepare(session: &mut ReviewSession, same_page: bool) -> Result<(), String> {
        if same_page
            && !session.filled
            && session.completed_selectors.is_empty()
            && !session.driver.has_review_extension()
        {
            if let Some(guard) = &mut session.rescan {
                guard.reinspected = true;
                return Ok(());
            }
        }
        session.rescan = Self::begin(session)?;
        Ok(())
    }

    pub(crate) fn requires_selection(&self) -> bool {
        self.reinspected
    }

    fn accepts_inspection(
        &mut self,
        driver: &mut waypoint_browser::CdpDriver,
        live: &waypoint_applications::driver::LiveForm,
    ) -> bool {
        if !self.reinspected {
            return self.matches(driver, live);
        }
        retained_answers_match(driver, &self.answers, &self.selectors)
            && driver.with_review_timeout(|driver| self.proof.reinspect_hidden(driver, live))
    }

    fn matches(
        &self,
        driver: &mut waypoint_browser::CdpDriver,
        live: &waypoint_applications::driver::LiveForm,
    ) -> bool {
        retained_answers_match(driver, &self.answers, &self.selectors)
            && driver.with_review_timeout(|driver| self.proof.matches(driver, live))
    }
}

/// Check the current page after evidence collection and again before a new
/// fill on an expanded form. A selection can omit previously entered fields.
pub(crate) fn page_is_current(session: &mut ReviewSession, expected: Option<&str>) -> bool {
    if expected.is_none() && session.rescan.is_none() {
        return true;
    }
    let url_matches = |driver: &mut waypoint_browser::CdpDriver| {
        expected.is_none_or(|url| {
            driver
                .with_review_timeout(|d| d.current_url())
                .is_ok_and(|current| current == url)
        })
    };
    url_matches(&mut session.driver)
        && controls_are_current(session)
        && url_matches(&mut session.driver)
}

/// Compare the inspected controls and any earlier answers with the live
/// document, including the native identity of otherwise identical fields.
pub(crate) fn controls_are_current(session: &mut ReviewSession) -> bool {
    let preview = &session.preview;
    let driver = &mut session.driver;
    let Ok(live) = driver.with_review_timeout(|driver| driver.inspect_current()) else {
        return false;
    };
    live.schema == preview.schema
        && live.origin == preview.schema.origin
        && form_preview::same_reviewable_walls(preview, &live.walls)
        && !driver.review_binding_changed()
        && session.rescan.as_ref().is_none_or(|guard| {
            session
                .prior_sections
                .last()
                .is_some_and(|prior| prior.inspection_id == guard.source_session)
                && guard.matches(driver, &live)
        })
}

#[derive(Clone)]
pub struct NavigationFailure {
    pub job_id: waypoint_domain::JobIdentityId,
    pub reason: String,
    pub review_saved: bool,
    pub pending_revision: i64,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED_FAILURE: Mutex<Option<(String, NavigationFailure)>> = Mutex::new(None);

/// Returns the exact task-specific pending navigation reason.
pub fn pending_reason(task_id: &str) -> String {
    format!("Application navigation pending: {task_id}")
}

/// Records the pending navigation reason for the saved job at the supplied time, returning its
/// retained revision.
/// # Errors
/// Reports failed write or missing/unreadable reason.
pub fn begin_pending(
    ws: &waypoint_workspace::Workspace,
    job: &waypoint_domain::JobIdentityId,
    task_id: &str,
    timestamp: i64,
) -> Result<i64, String> {
    let reason = pending_reason(task_id);
    ws.mark_manual_review(job, &reason, timestamp)
        .map_err(|e| format!("Could not save pending navigation: {e}"))?;
    ws.manual_review_reasons(job)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|entry| entry.reason == reason)
        .map(|entry| entry.revision)
        .ok_or_else(|| "Pending navigation was not found after saving".into())
}

/// Clears the task-specific navigation reason at the supplied saved revision, returning whether it
/// was removed.
/// # Errors
/// Reports workspace update failure.
pub fn finish_pending(
    ws: &waypoint_workspace::Workspace,
    job: &waypoint_domain::JobIdentityId,
    task_id: &str,
    revision: i64,
) -> Result<bool, String> {
    ws.clear_manual_review_reason(job, &pending_reason(task_id), revision)
        .map_err(|e| format!("Could not clear pending navigation: {e}"))
}

/// Returns whether navigation work is registered; unavailable task state is conservatively busy.
pub fn busy() -> bool {
    TASK.lock().map(|task| task.is_some()).unwrap_or(true)
}

/// Recover a review and its stop request from the same registered worker.
#[derive(Debug, PartialEq, serde::Serialize)]
pub(crate) struct PendingNavigation {
    pub task: String,
    job: String,
    pub stopping: bool,
}

pub(crate) fn pending() -> Result<Option<PendingNavigation>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Navigation unavailable")?
        .as_ref()
        .map(|task| PendingNavigation {
            task: task.id.clone(),
            job: task.job_id.as_str().to_owned(),
            stopping: task.cancelled.load(std::sync::atomic::Ordering::Acquire),
        }))
}

/// Returns the registered navigation and inspection pending reasons for the exact job, or an empty
/// list when none match.
/// # Errors
/// Reports unavailable task state.
pub(crate) fn protected_reasons(
    job: &waypoint_domain::JobIdentityId,
) -> Result<Vec<String>, String> {
    let task = TASK.lock().map_err(|_| "Navigation unavailable")?;
    Ok(task
        .as_ref()
        .filter(|task| &task.job_id == job)
        .map_or_else(Vec::new, |task| {
            vec![
                pending_reason(&task.id),
                crate::form_task::pending_reason(&task.inspection_task_id),
            ]
        }))
}

fn permitted(url: &url::Url, operation: Operation) -> Result<(), String> {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || !waypoint_connectors::is_public_host_url(url.as_str())
    {
        return Err("Destination must be public HTTPS".into());
    }
    let source = manual_job::source(url.host_str().ok_or("Destination has no host")?);
    waypoint_workspace::default_registry()
        .check_with_review(source, operation, true)
        .map_err(|e| e.to_string())
}

/// Parses the supplied destination and checks the existing operation-specific policy. Does not
/// navigate.
/// # Errors
/// Rejects invalid or unsupported destination or refused permission.
pub fn check_destination(origin: &str, operation: Operation) -> Result<(), String> {
    let parsed = url::Url::parse(origin).map_err(|_| "Invalid destination")?;
    permitted(&parsed, operation)
}

/// Checks the saved source’s permission and, for HTTPS origins, the destination’s operation
/// permission. Non-HTTPS arguments use the existing source-only review policy.
/// # Errors
/// Rejects invalid destination or refused source/destination operation.
pub fn check_job_and_destination(
    source: &str,
    origin: &str,
    operation: Operation,
) -> Result<(), String> {
    if !origin.starts_with("https://") {
        return waypoint_workspace::default_registry()
            .check_with_review(source, operation, true)
            .map_err(|e| e.to_string());
    }
    let destination = url::Url::parse(origin).map_err(|_| "Invalid destination")?;
    let destination_source =
        manual_job::source(destination.host_str().ok_or("Destination has no host")?);
    let original_operation = if source == "jobicy" && destination_source != "jobicy" {
        Operation::Read
    } else {
        operation
    };
    waypoint_workspace::default_registry()
        .check_with_review(source, original_operation, true)
        .map_err(|e| e.to_string())?;
    permitted(&destination, operation)
}

/// Returns the observed supported application-link URLs from the supplied browser without
/// navigation.
/// # Errors
/// Reports native link observation failure.
pub fn candidates(driver: &mut dyn BrowserDriver) -> Result<Vec<String>, String> {
    Ok(link_choices(driver)?
        .likely
        .into_iter()
        .map(|link| link.url)
        .collect())
}

const LINK_SCAN_LIMIT: &str = "The page link-inspection limit was reached";
const LIKELY_LIMIT: usize = 10;
pub(crate) const OTHER_LIMIT: usize = 30;

/// Both lists come from the same observation. The ranking input excludes
/// destinations already presented as application links.
pub(crate) struct LinkChoices {
    pub(crate) page: String,
    pub(crate) likely: Vec<PageLink>,
    pub(crate) other: Vec<PageLink>,
}

#[cfg(test)]
fn other_candidates(driver: &mut dyn BrowserDriver) -> Result<Vec<PageLink>, String> {
    Ok(link_choices(driver)?.other)
}

/// Preserve link-read failures as review obligations instead of treating them as empty pages.
pub fn links_for_review(
    driver: &mut dyn BrowserDriver,
    review: &mut Vec<String>,
) -> (Vec<PageLink>, Vec<PageLink>, bool) {
    match link_choices(driver) {
        Ok(links) => {
            if links.likely.len() == LIKELY_LIMIT {
                review.push("The likely application-link limit was reached; additional links may be missing".into());
            }
            if links.other.len() == OTHER_LIMIT {
                review.push(
                    "The other-link limit was reached; additional links may be missing".into(),
                );
            }
            (links.likely, links.other, true)
        }
        Err(error) => {
            review.push(if error == LINK_SCAN_LIMIT {
                "The page link-inspection limit was reached; navigate manually".into()
            } else {
                "Page links could not be inspected. Inspect the page again.".into()
            });
            (Vec::new(), Vec::new(), false)
        }
    }
}

pub(crate) struct LinkInventory {
    pub page: String,
    pub observed: Vec<(PageLink, bool)>,
}

/// Resolve links against a stable page address. Reject a partial list because
/// an unseen anchor may carry a final-action label for the same destination.
pub(crate) fn link_inventory(driver: &mut dyn BrowserDriver) -> Result<LinkInventory, String> {
    let page = driver.current_url().map_err(|e| e.to_string())?;
    let current = url::Url::parse(&page).map_err(|_| "Invalid current URL")?;
    let inventory = driver.review_links().map_err(|e| e.to_string())?;
    if inventory.len() >= waypoint_applications::driver::PAGE_LINK_LIMIT {
        return Err(LINK_SCAN_LIMIT.into());
    }
    if driver.current_url().map_err(|e| e.to_string())? != page {
        return Err("The page changed while reading its links. Inspect again.".into());
    }
    let observed = vetted_page_links(&current, inventory);
    Ok(LinkInventory { page, observed })
}

/// Bound the generic form menu after every destination has been checked.
pub(crate) fn link_choices(driver: &mut dyn BrowserDriver) -> Result<LinkChoices, String> {
    let LinkInventory { page, observed } = link_inventory(driver)?;
    let mut choices = LinkChoices {
        page,
        likely: vec![],
        other: vec![],
    };
    for (link, recognized) in observed {
        if recognized
            && choices.likely.len() < LIKELY_LIMIT
            && !choices.likely.iter().any(|item| item.url == link.url)
        {
            choices.likely.push(link.clone());
        }
        if choices.other.len() < OTHER_LIMIT
            && !choices.other.iter().any(|item| item.url == link.url)
        {
            choices.other.push(link);
        }
    }
    Ok(choices)
}

/// Check all labels before limiting the display or choosing a specific opening.
/// The caller must reject truncated inventories before using any destination.
pub(crate) fn vetted_page_links(
    current: &url::Url,
    inventory: Vec<(PageLink, bool)>,
) -> Vec<(PageLink, bool)> {
    let mut blocked = std::collections::HashSet::new();
    let mut observed = Vec::new();
    for (link, recognized) in inventory {
        let Ok(url) = current.join(&link.url) else {
            continue;
        };
        let target = url.to_string();
        if link.label.trim().is_empty()
            || link.label == "Label unavailable"
            || link.label.chars().count() > 200
            || final_action_label(&link.label)
        {
            blocked.insert(target);
            continue;
        }
        // Keep hash routes intact. The fragment may identify a wizard step.
        let route = format!(
            "{}?{}#{}",
            url.path(),
            url.query().unwrap_or(""),
            url.fragment().unwrap_or("")
        )
        .to_ascii_lowercase();
        if ["submit", "confirm", "complete", "finish", "send"]
            .iter()
            .any(|word| route.contains(word))
            || permitted(&url, Operation::Read).is_err()
        {
            continue;
        }
        observed.push((
            PageLink {
                url: target,
                label: link.label,
            },
            recognized,
        ));
    }
    observed.retain(|(link, _)| !blocked.contains(&link.url));
    observed
}

fn final_action_label(label: &str) -> bool {
    let text = label.to_lowercase();
    [
        "submit",
        "send application",
        "finish application",
        "confirm application",
        "complete application",
        "wyślij aplikację",
        "wyślij zgłoszenie",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
}

fn reviewed_link_matches(
    link: &waypoint_applications::driver::PageLink,
    target: &str,
    label: &str,
) -> bool {
    link.url == target && link.label == label
}

const PRIOR_FIELDS_REVIEW: &str = "Fields filled before this inspection must be reviewed again; their earlier verification does not apply to the new inspection";
const PRIOR_MISSING_FIELDS_REVIEW: &str = "a custom control needs manual review: An earlier inspection found fields that disappeared while scrolling. Review the entire application; this inspection may still be incomplete.";
const PRIOR_CHOICES_REVIEW: &str = "Custom choices from an earlier inspection cannot be rechecked here; verify them in the application before submitting";
const PRIOR_CAPTURE_REVIEW: &str =
    "An earlier application capture was incomplete; the application record may be missing evidence";

fn mark_prior_capture_for_review(
    preview: &mut form_preview::FormPreview,
    previous_review: &[String],
) {
    let incomplete = previous_review.iter().any(|reason| {
        reason == PRIOR_CAPTURE_REVIEW
            || reason.starts_with("Inspection evidence incomplete:")
            || reason.starts_with("The previous section could not be fully captured before navigation:")
            || reason == "The previous section could not be captured because the application record is unavailable"
            || reason == "Attempt screenshot capture was incomplete"
    });
    if incomplete
        && !preview
            .manual_review
            .iter()
            .any(|reason| reason == PRIOR_CAPTURE_REVIEW)
    {
        preview.manual_review.push(PRIOR_CAPTURE_REVIEW.into());
    }
}

fn mark_prior_choices_for_review(
    preview: &mut form_preview::FormPreview,
    choices: &mut Vec<(String, String)>,
    previous_review: &[String],
) {
    if (!choices.is_empty()
        || previous_review
            .iter()
            .any(|reason| reason == PRIOR_CHOICES_REVIEW))
        && !preview
            .manual_review
            .iter()
            .any(|reason| reason == PRIOR_CHOICES_REVIEW)
    {
        preview.manual_review.push(PRIOR_CHOICES_REVIEW.into());
    }
    choices.clear();
}

fn mark_prior_fills_for_review(
    preview: &mut form_preview::FormPreview,
    completed: &[String],
    previous_review: &[String],
) {
    if (!completed.is_empty()
        || previous_review
            .iter()
            .any(|reason| reason == PRIOR_FIELDS_REVIEW))
        && !preview
            .manual_review
            .iter()
            .any(|reason| reason == PRIOR_FIELDS_REVIEW)
    {
        preview.manual_review.push(PRIOR_FIELDS_REVIEW.into());
    }
    if previous_review.iter().any(|reason| {
        reason == PRIOR_MISSING_FIELDS_REVIEW
            || (reason.starts_with("a custom control needs manual review: ")
                && reason.contains("field(s) seen earlier are absent from this inspection"))
    }) && !preview
        .manual_review
        .iter()
        .any(|reason| reason == PRIOR_MISSING_FIELDS_REVIEW)
    {
        preview
            .manual_review
            .push(PRIOR_MISSING_FIELDS_REVIEW.into());
    }
}

fn recheck_navigation_preview(
    driver: &mut waypoint_browser::CdpDriver,
    preview: &mut form_preview::FormPreview,
    profile: &serde_json::Value,
    observed_url: &str,
    initial_walls: &[String],
) -> Result<bool, String> {
    let fresh = driver
        .with_review_timeout(|browser| browser.inspect_current())
        .map_err(|e| format!("Final form check failed; inspect it again: {e}"))?;
    if driver.current_url().map_err(|e| e.to_string())? != observed_url {
        return Err("The application changed while preparing its review; inspect it again".into());
    }
    let changed = crate::form_task::merge_final_inspection(
        preview,
        &fresh,
        profile,
        initial_walls,
        driver.review_binding_changed(),
    )?;
    match driver.with_review_timeout(|browser| browser.page_text_bounded(32_000)) {
        Ok((text, truncated)) => {
            if crate::form_task::possible_no_ai_instruction(&text) {
                preview.manual_review.push("The page may ask candidates to answer without AI assistance. Read the original instructions and answer the affected questions yourself; this notice does not identify their scope.".into());
            }
            if truncated {
                preview.manual_review.push("Only part of the page text was checked for employer instructions; review the full page.".into());
            }
        }
        Err(_) => preview.manual_review.push(
            "Page text could not be checked for employer instructions; review the original page."
                .into(),
        ),
    }
    if driver.current_url().map_err(|e| e.to_string())? != observed_url {
        return Err(
            "The application changed while checking page instructions; inspect it again".into(),
        );
    }
    Ok(changed)
}

// Each section is separately capped before it is retained. Sixteen sections
// support longer wizards while keeping the serialized input to at most 4 MiB;
// in-memory object overhead can be higher.
const MAX_PRIOR_SECTIONS: usize = 16;
const MAX_PRIOR_SECTION_BYTES: usize = 256 * 1024;

pub(crate) fn remember_prior_section(session: &mut ReviewSession) {
    let attachment_groups =
        crate::current_attachment_groups(&session.attachments, &session.id).len();
    if session.completed_selectors.is_empty() && attachment_groups == 0 {
        return;
    }
    let suggestions: Vec<_> = session
        .preview
        .suggestions
        .iter()
        .filter(|mapping| {
            session
                .completed_selectors
                .contains(&mapping.field_selector)
        })
        .cloned()
        .collect();
    let size = serde_json::to_vec(&serde_json::json!({"schema":session.preview.schema,"suggestions":suggestions,"completed":session.completed_selectors})).map(|bytes| bytes.len());
    if size.is_err() || size.is_ok_and(|bytes| bytes > MAX_PRIOR_SECTION_BYTES) {
        session.prior_sections_omitted = true;
        return;
    }
    if session.prior_sections.len() >= MAX_PRIOR_SECTIONS {
        session.prior_sections.remove(0);
        session.prior_sections_omitted = true;
    }
    session.prior_sections.push(crate::PriorSection {
        route: session.driver.reviewed_route(),
        preview: form_preview::FormPreview {
            schema: session.preview.schema.clone(),
            suggestions,
            manual_review: vec![],
            model_review_selectors: Default::default(),
        },
        completed: session.completed_selectors.clone(),
        profile_digest: session.profile_digest.clone(),
        inspection_id: session.id.clone(),
        attachment_groups,
    });
}

fn prior_field_number(
    schema: &waypoint_applications::form_mapping::FormSchema,
    selector: &str,
) -> Option<(usize, usize)> {
    let mut matches = schema
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.selector == selector);
    let (index, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some((index + 1, schema.fields.len()))
}

fn review_prior_section(
    session: &mut ReviewSession,
    preview: &mut form_preview::FormPreview,
    profile: &serde_json::Value,
) {
    if session.prior_sections_omitted {
        preview.manual_review.push("Some earlier filled sections exceeded the in-memory review limit; inspect them manually.".into());
    }
    let Some(route) = session.driver.reviewed_route() else {
        return;
    };
    let matches: Vec<_> = session
        .prior_sections
        .iter()
        .filter(|section| {
            section.route.as_ref() == Some(&route) && section.preview.schema == preview.schema
        })
        .collect();
    let [section] = matches.as_slice() else {
        if matches.len() > 1 {
            preview.manual_review.push(
                "Multiple earlier filled sections have this same layout; inspect them manually."
                    .into(),
            );
        }
        return;
    };
    if section.profile_digest != waypoint_domain::Sha256Digest::of(&profile.to_string()) {
        preview.manual_review.push("The profile changed after an earlier section was filled; review its answers against the current profile.".into());
    }
    let before = session.driver.current_url().ok();
    let check = section.completed.first().map(|first| {
        session.driver.with_review_timeout(|driver| {
            form_preview::verify_completed_fields(
                driver,
                &section.preview,
                &section.completed,
                first,
            )
        })
    });
    let groups = crate::current_attachment_groups(&session.attachments, &section.inspection_id);
    let mut verified_attachments = 0usize;
    if groups.len() == section.attachment_groups && groups.len() <= 8 {
        let started = std::time::Instant::now();
        for (selector, paths) in &groups {
            if started.elapsed() >= std::time::Duration::from_secs(4)
                || !crate::staged_attachments_unchanged(
                    &session.attachments,
                    &section.inspection_id,
                    selector,
                )
                || session
                    .driver
                    .with_review_timeout(|driver| driver.verify_local_files(selector, paths))
                    .is_err()
            {
                break;
            }
            verified_attachments += 1;
        }
    }
    let schema_current = session
        .driver
        .with_review_timeout(|driver| driver.inspect_current())
        .is_ok_and(|current| current.schema == preview.schema);
    let after = session.driver.current_url().ok();
    let label = if before.is_none() || before != after || !schema_current {
        "A possible earlier section changed or could not be rechecked during verification; inspect its answers manually.".to_owned()
    } else if check
        .as_ref()
        .is_none_or(|check| check.failed_labels.is_empty() && check.unverified == 0)
    {
        format!("A possible earlier section has the same form layout; browser readback matched {} recorded field value(s) from this review session. This is not a visual check and does not prove it is the same section or that the values remain correct; review them manually.", check.as_ref().map_or(0, |check| check.verified))
    } else {
        let verified = check.as_ref().map_or(0, |check| check.verified);
        format!("A possible earlier section has the same form layout; {} field(s) matched, {} could not be verified or changed. Inspect the answers manually.", verified, section.completed.len().saturating_sub(verified))
    };
    if !section.completed.is_empty() || before.is_none() || before != after || !schema_current {
        preview.manual_review.push(label);
    }
    if before.is_some() && before == after && schema_current {
        if let Some(check) = &check {
            if !check.failed_labels.is_empty() || check.unverified > 0 {
                if let Some((index, total)) = section
                    .completed
                    .get(check.verified)
                    .and_then(|selector| prior_field_number(&preview.schema, selector))
                {
                    preview.manual_review.push(format!("Start reviewing at field {index} of {total} in this section's field list; later fields may not have been checked."));
                }
            }
        }
    }
    if section.attachment_groups > 0 {
        if before.is_none() || before != after || !schema_current {
            preview.manual_review.push("Earlier attachments could not be rechecked on a stable page; inspect them manually.".into());
        } else {
            preview.manual_review.push(format!("For this possible earlier section, {verified_attachments} of {} attachment field(s) matched their staged files. Review the section and attachments manually; this does not establish delivery.", section.attachment_groups));
            if verified_attachments < section.attachment_groups
                && groups.len() == section.attachment_groups
            {
                if let Some((index, total)) = groups
                    .get(verified_attachments)
                    .and_then(|(selector, _)| prior_field_number(&preview.schema, selector))
                {
                    preview.manual_review.push(format!("Start reviewing attachments at field {index} of {total} in this section's field list; later attachments may not have been checked."));
                }
            }
        }
    }
}

/// Transfers the reviewed session to the navigation worker for the supplied target, scope and
/// candidate/profile context. Returns the original session with the error if admission fails.
/// # Errors
/// Rejects changed or unqualified reviewed state, invalid destination or unavailable worker.
pub fn start(
    id: String,
    session: ReviewSession,
    target: Option<String>,
    allow_other: bool,
    reviewed_label: Option<String>,
    profile: serde_json::Value,
    review: (
        i64,
        Vec<waypoint_workspace::form_experience::ExperienceMatch>,
        ModelSource,
    ),
) -> Result<(), (Box<ReviewSession>, String)> {
    start_with_destination_check(
        id,
        session,
        target,
        allow_other,
        reviewed_label,
        profile,
        review,
        check_destination,
    )
}

fn require_checked_previous_answers(
    check: &form_preview::CompletedFieldCheck,
) -> Result<(), String> {
    if !check.failed_labels.is_empty() {
        return Err("A previously filled answer changed or could not be verified. Review the current section before navigating.".into());
    }
    if check.unverified != 0 {
        return Err("Not all previously filled answers could be checked before navigation. Review the current section before continuing.".into());
    }
    Ok(())
}

fn verify_navigation_state(session: &mut ReviewSession) -> Result<(), String> {
    crate::form_answer_routes::check_answer_page(session)?;
    if let Some(first) = session.completed_selectors.first() {
        let check = session.driver.with_review_timeout(|driver| {
            form_preview::verify_completed_fields(
                driver,
                &session.preview,
                &session.completed_selectors,
                first,
            )
        });
        require_checked_previous_answers(&check)?;
    }
    if !crate::choice_attachments_verified(session) {
        return Err("A previously attached file changed or could not be verified. Review the current section before navigating.".into());
    }
    Ok(())
}

fn reviewed_target_present(
    driver: &mut dyn BrowserDriver,
    target: &str,
    allow_other: bool,
    reviewed_label: Option<&str>,
) -> Result<bool, String> {
    let Some(label) = reviewed_label else {
        return Ok(false);
    };
    let choices = link_choices(driver)?;
    let links = if allow_other {
        &choices.other
    } else {
        &choices.likely
    };
    Ok(links
        .iter()
        .any(|link| reviewed_link_matches(link, target, label)))
}

fn capture_then_recheck(
    session: &mut ReviewSession,
    target: &str,
    allow_other: bool,
    reviewed_label: Option<&str>,
    warning: &mut Option<String>,
    capture: impl FnOnce(&mut ReviewSession) -> Option<String>,
) -> Result<(), String> {
    *warning = capture(session);
    verify_navigation_state(session)?;
    if !reviewed_target_present(&mut session.driver, target, allow_other, reviewed_label)? {
        return Err("The selected link changed during capture; inspect again".into());
    }
    Ok(())
}

/// Exercise the final navigation check without opening a destination.
/// The caller controls only the local fixture mutation during capture.
#[cfg(all(test, windows))]
pub(crate) fn rehearsal_navigation_check(
    session: &mut ReviewSession,
    link: &PageLink,
    capture: impl FnOnce(&mut ReviewSession),
) -> Result<(), String> {
    let label = Some(link.label.as_str());
    verify_navigation_state(session)?;
    if !reviewed_target_present(&mut session.driver, &link.url, false, label)? {
        return Err("Missing initial reviewed destination".into());
    }
    capture_then_recheck(session, &link.url, false, label, &mut None, |session| {
        capture(session);
        None
    })
}

/// Exercise the last gate before navigation on the script-free rehearsal.
/// Swapping accessible names keeps both URLs in the likely list.
#[cfg(all(test, windows))]
pub(crate) fn check_rehearsal_link_change(session: &mut ReviewSession) {
    let choices = link_choices(&mut session.driver).unwrap();
    let target = "https://jobs.example.org/opening-a";
    let label = "Apply now";
    let matches = |choices: &LinkChoices, url: &str, name: &str| {
        choices
            .likely
            .iter()
            .any(|link| reviewed_link_matches(link, url, name))
    };
    assert!(matches(&choices, target, label));
    assert!(matches(
        &choices,
        "https://jobs.example.org/opening-b",
        "Start application"
    ));
    assert!(matches(
        &choices,
        "https://jobs.example.org/opening-c",
        label
    ));
    for links in [&choices.likely, &choices.other] {
        assert!(!links.iter().any(|link| link.url.ends_with("/conflicting")));
    }
    let ids = ["opening-a-label", "opening-b-label"];
    capture_then_recheck(session, target, false, Some(label), &mut None, |_| None).unwrap();
    let refusal = capture_then_recheck(session, target, false, Some(label), &mut None, |session| {
        session.driver.swap_rehearsal_headings(ids).unwrap();
        None
    })
    .unwrap_err();
    assert!(
        refusal.contains("selected link changed during capture"),
        "{refusal}"
    );
    let changed = link_choices(&mut session.driver).unwrap();
    assert_eq!(changed.page, choices.page);
    assert!(matches(&changed, target, "Start application"));
    assert!(matches(
        &changed,
        "https://jobs.example.org/opening-b",
        label
    ));
    assert!(!reviewed_target_present(&mut session.driver, target, true, Some(label)).unwrap());
    session.driver.swap_rehearsal_headings(ids).unwrap();
    assert_eq!(session.driver.current_url().unwrap(), choices.page);
    assert!(!session.fill_attempted && session.record.is_none());
    assert_eq!(session.driver.observed_non_read_requests().unwrap(), 0);
}

fn observe_navigation(
    session: &mut ReviewSession,
    target: Option<&str>,
    allow_other: bool,
    reviewed_label: Option<&str>,
    destination_check: fn(&str, Operation) -> Result<(), String>,
    navigation_capture_warning: &mut Option<String>,
) -> Result<waypoint_applications::driver::LiveForm, String> {
    if target.is_some() {
        verify_navigation_state(session)?;
    }
    let fresh = session
        .driver
        .inspect_current()
        .map_err(|error| error.to_string())?;
    let Some(target) = target else {
        destination_check(&fresh.origin, Operation::Read)?;
        return Ok(fresh);
    };
    if session.driver.review_binding_changed() || !fresh.walls.is_empty() {
        return Err("The current page requires manual review".into());
    }
    if !reviewed_target_present(&mut session.driver, target, allow_other, reviewed_label)? {
        return Err("The selected link changed; inspect again".into());
    }
    let parsed = waypoint_net::parse_url(target).map_err(|error| error.to_string())?;
    waypoint_net::resolve_public(&parsed).map_err(|error| error.to_string())?;
    capture_then_recheck(
        session,
        target,
        allow_other,
        reviewed_label,
        navigation_capture_warning,
        |current| {
            match current.record.as_mut() {
            Some(record) => crate::attempt_record::capture_before_navigation(&mut current.driver, record, crate::now())
                .err().map(|error| format!("The previous section could not be fully captured before navigation: {error}")),
            None => Some("The previous section could not be captured because the application record is unavailable".into()),
        }
        },
    )?;
    let live = session
        .driver
        .open(target)
        .map_err(|error| error.to_string())?;
    let actual = session
        .driver
        .current_url()
        .map_err(|error| error.to_string())?;
    let actual = url::Url::parse(&actual).map_err(|_| "Invalid final destination")?;
    let selected = url::Url::parse(target).map_err(|_| "Invalid selected destination")?;
    if actual.origin() != selected.origin() {
        return Err("The application redirected to another site; review it manually".into());
    }
    permitted(&actual, Operation::Read)?;
    Ok(live)
}

fn close_navigation(mut session: ReviewSession, stopped: bool) -> Result<(), String> {
    let requests = stopped
        .then(|| session.driver.observed_non_read_requests().ok())
        .flatten();
    let closed = session
        .driver
        .execute(&BrowserCommand::Close)
        .map_err(|error| error.to_string());
    if stopped {
        if let Some(record) = session.record.as_mut() {
            let event = record.event(serde_json::json!({
                "type": "review_interrupted",
                "time": crate::now(),
                "reason": "Page review stopped",
                "browser_closed": closed.is_ok(),
                "observed_non_read_requests": requests,
                "completed_fields": session.completed_selectors.len()
            }));
            let status = record.status("manual_review", crate::now());
            if event.is_err() || status.is_err() {
                return Err(match closed {
                    Ok(()) => "The browser closed, but the page review could not be saved.".into(),
                    Err(error) => format!(
                        "The page review could not be saved. Browser closure was not confirmed: {error}"
                    ),
                });
            }
        }
    }
    closed
}

#[allow(clippy::too_many_arguments)]
fn start_with_destination_check(
    id: String,
    session: ReviewSession,
    target: Option<String>,
    allow_other: bool,
    reviewed_label: Option<String>,
    profile: serde_json::Value,
    review: (
        i64,
        Vec<waypoint_workspace::form_experience::ExperienceMatch>,
        ModelSource,
    ),
    destination_check: fn(&str, Operation) -> Result<(), String>,
) -> Result<(), (Box<ReviewSession>, String)> {
    let (pending_revision, experiences, source) = review;
    let mut tasks = match TASK.lock() {
        Ok(tasks) => tasks,
        Err(_) => return Err((Box::new(session), "Navigation unavailable".into())),
    };
    if tasks.is_some() {
        return Err((
            Box::new(session),
            "Application navigation is already running".into(),
        ));
    }
    let job_id = session.job_id.clone();
    let inspection_task_id = session.inspection_task_id.clone();
    let ttl = session.ttl;
    let delivery = Arc::new(Delivery::default());
    let worker_delivery = delivery.clone();
    let cancelled = Arc::new(AtomicBool::new(false));
    let stop = cancelled.clone();
    let worker = crate::task_slot::spawn_with_input(
        session,
        "application-navigation",
        move |mut session| {
            let navigation = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Rescan::prepare(&mut session, target.is_none())?;
            form_task::check_cancel(&stop)?;
            let mut capture_warning = None;
            let mut observed_url = None;
            let mut inference = None;
            let mut experience_revisions = Vec::new();
            // Capture the previous address before binding the new inspection.
            remember_prior_section(&mut session);
            let observed = observe_navigation(&mut session, target.as_deref(), allow_other, reviewed_label.as_deref(), destination_check, &mut capture_warning);
            let mut preview = match observed.and_then(|live| {
                if let Some(guard) = &mut session.rescan {
                    if !guard.accepts_inspection(&mut session.driver, &live) {
                        return Err("The new questions or earlier answers changed. Inspect the current page manually.".into());
                    }
                }
                Ok(live)
            }) {
                Ok(live) => {
                    let url = session.driver.current_url().map_err(|error| error.to_string())?;
                    let initial_walls = live.walls.clone();
                    session.driver.bind_form_review();
                    let relevant = form_task::relevant_experiences(&live.schema, &experiences);
                    let mut mapped = form_task::prepare_mapping(source, live, &profile, &relevant, &stop)?;
                    form_task::check_cancel(&stop)?;
                    if !recheck_navigation_preview(&mut session.driver, &mut mapped.preview, &profile, &url, &initial_walls)? {
                        inference = mapped.inference;
                        experience_revisions = mapped.lesson_revisions;
                    }
                    observed_url = Some(url);
                    mapped.preview
                }
                Err(error) => form_preview::FormPreview {
                    model_review_selectors: Default::default(),
                    schema: waypoint_applications::form_mapping::FormSchema {
                        origin: String::new(), fields: vec![], multi_step: false, steps: 1,
                    },
                    suggestions: vec![],
                    manual_review: vec![error],
                },
            };
            if form_preview::has_phone_mapping(&preview) {
                let before = session.driver.current_url().ok();
                let controls = session.driver.page_controls();
                if before.is_none() || session.driver.current_url().ok() != before {
                    preview.suggestions.clear();
                    preview.manual_review.push(form_preview::CHANGED_INFORMATIONAL_PREVIEW.into());
                    inference = None;
                    experience_revisions.clear();
                } else {
                    form_preview::guard_phone_country_picker(&mut preview, controls);
                }
            }
            if let Some(warning) = capture_warning {
                preview.manual_review.push(warning);
            }
            review_prior_section(&mut session, &mut preview, &profile);
            let new_id = crate::random_id()?;
            if session.pending_choice_visual.is_some()
                && !preview.manual_review.iter().any(|reason| reason == form_preview::POST_CHOICE_VISUAL_REQUIRED)
            {
                preview.manual_review.push(form_preview::POST_CHOICE_VISUAL_REQUIRED.into());
            }
            mark_prior_fills_for_review(&mut preview, &session.completed_selectors, &session.preview.manual_review);
            mark_prior_capture_for_review(&mut preview, &session.preview.manual_review);
            // Choices from the previous inspection cannot identify a control here.
            mark_prior_choices_for_review(&mut preview, &mut session.selected_choices, &session.preview.manual_review);
            if !session.attachments.is_empty() {
                preview.manual_review.push("Attachments from earlier inspections require review; a matching-layout check is only advisory. Check them in the application before submitting".into());
            }
            session.driver.bind_form_review();
            session.id = new_id;
            session.answer_drafts.clear();
            session.profile_digest = Sha256Digest::of(&profile.to_string());
            session.preview = preview;
            session.filled = false;
            session.completed_selectors.clear();
            session.created = std::time::Instant::now();
            form_task::check_cancel(&stop)?;
            Ok::<_, String>((experience_revisions, inference, observed_url))
        })).unwrap_or_else(|_| Err(NAVIGATION_INTERRUPTED.into()));
            let result = match navigation {
                Ok((experience_revisions, inference, observed_url)) => Ok(CompletedNavigation {
                    session,
                    pending_revision,
                    experience_revisions,
                    inference,
                    observed_url,
                }),
                Err(mut reason) => {
                    if let Err(error) =
                        close_navigation(session, stop.load(std::sync::atomic::Ordering::Acquire))
                    {
                        reason.push_str(&format!(". Review cleanup failed: {error}"));
                    }
                    Err(reason)
                }
            };
            worker_delivery.publish(result, &stop, ttl, (
            NAVIGATION_STOPPED,
            "The navigation result expired before it was collected. Inspect the application again.",
        ), |finished| close_navigation(finished.session, stop.load(std::sync::atomic::Ordering::Acquire)));
        },
    );
    let worker = match worker {
        Ok(worker) => worker,
        Err((session, _)) => {
            return Err((
                Box::new(session),
                "Could not start the navigation worker".into(),
            ));
        }
    };
    *tasks = Some(Task {
        id,
        job_id,
        inspection_task_id,
        pending_revision,
        delivery,
        cancelled,
        worker: Some(worker),
        failure: None,
    });
    Ok(())
}

impl Task {
    fn record_failure(&mut self, reason: String) -> NavigationFailure {
        let failure = NavigationFailure {
            job_id: self.job_id.clone(),
            reason,
            review_saved: false,
            pending_revision: self.pending_revision,
        };
        self.failure = Some(failure.clone());
        failure
    }

    fn settled_failure(&mut self) -> Result<Option<NavigationFailure>, String> {
        if let Some(failure) = &self.failure {
            return Ok(Some(failure.clone()));
        }
        Ok(self
            .delivery
            .settled_failure(&mut self.worker, NAVIGATION_INTERRUPTED)?
            .map(|reason| self.record_failure(reason)))
    }
}

pub type NavigationOutcome = Result<CompletedNavigation, NavigationFailure>;

/// Collects the ready navigation outcome once, or returns a retained failure. None means no result
/// is collectible yet.
/// # Errors
/// Reports unknown task or unavailable task/delivery state.
pub fn poll(id: &str) -> Result<Option<NavigationOutcome>, String> {
    let mut tasks = TASK.lock().map_err(|_| "Navigation unavailable")?;
    let Some(task) = tasks.as_mut().filter(|task| task.id == id) else {
        let completed = COMPLETED_FAILURE
            .lock()
            .map_err(|_| "Navigation unavailable")?;
        return completed
            .as_ref()
            .filter(|(task_id, _)| task_id == id)
            .map(|(_, failure)| Some(Err(failure.clone())))
            .ok_or_else(|| "Navigation task not found".into());
    };
    if let Some(finished) = task.delivery.collect(&task.cancelled)? {
        if task
            .worker
            .take()
            .is_some_and(|worker| worker.join().is_err())
        {
            return Ok(Some(
                Err(task.record_failure(NAVIGATION_INTERRUPTED.into())),
            ));
        }
        *tasks = None;
        return Ok(Some(Ok(*finished)));
    }
    Ok(task.settled_failure()?.map(Err))
}

/// Returns the exact registered task ID and settled failure, joining its finished worker when
/// needed. Does not acknowledge it.
/// # Errors
/// Reports unavailable task or delivery state.
pub fn pending_failure() -> Result<Option<(String, NavigationFailure)>, String> {
    let mut tasks = TASK.lock().map_err(|_| "Navigation unavailable")?;
    let Some(task) = tasks.as_mut() else {
        return Ok(None);
    };
    Ok(task
        .settled_failure()?
        .map(|failure| (task.id.clone(), failure)))
}

/// Request cancellation only for the matching review. Leave the worker and
/// pending marker registered until status collection verifies its exit.
/// A lost response can be retried without cancelling a replacement task.
pub(crate) fn cancel(id: &str) -> Result<&'static str, String> {
    let tasks = TASK.lock().map_err(|_| "Navigation unavailable")?;
    if let Some(task) = tasks.as_ref().filter(|task| task.id == id) {
        if task.failure.is_some() || task.worker.as_ref().is_none_or(JoinHandle::is_finished) {
            return Ok("finished");
        }
        task.delivery.request_stop(&task.cancelled);
        return Ok("stopping");
    }
    if COMPLETED_FAILURE
        .lock()
        .map_err(|_| "Navigation unavailable")?
        .as_ref()
        .is_some_and(|(task_id, _)| task_id == id)
    {
        return Ok("finished");
    }
    Err("Page review task not found".into())
}

/// Requests stop and joins the registered navigation worker when present. Retains failure for
/// later review.
/// # Errors
/// Reports unavailable state or worker panic.
pub fn shutdown() -> Result<(), String> {
    let mut tasks = TASK.lock().map_err(|_| "Navigation unavailable")?;
    if let Some(task) = tasks.as_mut() {
        task.delivery.request_stop(&task.cancelled);
        if task
            .worker
            .take()
            .is_some_and(|worker| worker.join().is_err())
        {
            task.record_failure(NAVIGATION_INTERRUPTED.into());
            return Err(NAVIGATION_INTERRUPTED.into());
        }
    }
    Ok(())
}

/// Release a failed task only after its manual-review flag has been saved.
pub fn acknowledge_failure(id: &str) -> Result<(), String> {
    let mut tasks = TASK.lock().map_err(|_| "Navigation unavailable")?;
    let mut completed = COMPLETED_FAILURE
        .lock()
        .map_err(|_| "Navigation unavailable")?;
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return if completed.as_ref().is_some_and(|(task_id, _)| task_id == id) {
            Ok(())
        } else {
            Err("Navigation task not found".into())
        };
    };
    let mut failure = task
        .failure
        .clone()
        .ok_or("Navigation failure is not ready")?;
    failure.review_saved = true;
    *completed = Some((id.to_owned(), failure));
    *tasks = None;
    Ok(())
}

#[cfg(all(windows, test))]
#[path = "navigation_native_qualification.rs"]
mod native_qualification;

#[cfg(test)]
mod tests {
    #[test]
    fn navigation_requires_previous_answers_to_be_checked() {
        let mut check = crate::form_preview::CompletedFieldCheck {
            selected_retained: true,
            verified: 2,
            unverified: 0,
            failed_labels: vec![],
            failed_details: vec![],
        };
        assert!(super::require_checked_previous_answers(&check).is_ok());
        check.unverified = 1;
        assert!(super::require_checked_previous_answers(&check).is_err());
        check.unverified = 0;
        check.failed_labels.push("First name".into());
        assert!(super::require_checked_previous_answers(&check).is_err());
    }

    #[test]
    #[ignore = "starts a local browser and tests navigation preflight"]
    fn changed_answer_or_attachment_prevents_worker_opening_a_reviewed_link() {
        use waypoint_applications::{
            driver::BrowserDriver,
            form_mapping::{BrowserCommand, PacketValue, ProposedMapping},
        };
        use waypoint_domain::{JobIdentityId, Sha256Digest};
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-local-model-wizard.html");
        let temp = tempfile::tempdir().unwrap();
        let source = std::fs::read_to_string(fixture).unwrap().replace(
            "<button type=\"button\" id=\"next\"",
            "<label for=\"resume\">Resume</label><input type=\"file\" id=\"resume\"><button type=\"button\" id=\"clear-resume\" onclick=\"document.getElementById('resume').value=''\">Clear attachment</button><button type=\"button\" id=\"next\"",
        );
        let fixture = temp.path().join("wizard.html");
        std::fs::write(&fixture, source).unwrap();
        let staged = temp.path().join("fictional.pdf");
        let original = b"%PDF-fictional";
        std::fs::write(&staged, original).unwrap();
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap())
            .unwrap()
            .to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let profile = serde_json::json!({"first_name":"Avery"});
        let mut preview = form_preview::suggest_without_model(live, &profile, "fixture").unwrap();
        preview
            .suggestions
            .retain(|mapping| mapping.field_selector != "#given");
        preview.suggestions.push(ProposedMapping {
            field_selector: "#given".into(),
            value: PacketValue::Text("Avery".into()),
        });
        driver
            .execute(&BrowserCommand::Fill {
                selector: "#given".into(),
                value: PacketValue::Text("Changed".into()),
            })
            .unwrap();
        driver.attach_local_file("#resume", &staged).unwrap();
        let mut session = crate::ReviewSession {
            id: "preflight-session".into(),
            job_id: JobIdentityId::new("preflight-job").unwrap(),
            inspection_task_id: "preflight-inspection".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.clone(),
            listing_binding: None,
            profile_digest: Sha256Digest::of(&profile.to_string()),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: true,
            fill_attempted: true,
            completed_selectors: vec!["#given".into()],
            prior_sections: vec![],
            prior_sections_omitted: false,
            selected_choices: vec![],
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            last_visual_freshness_key: None,
            record: None,
        };
        session
            .driver
            .execute(&BrowserCommand::Fill {
                selector: "#given".into(),
                value: PacketValue::Text("Avery".into()),
            })
            .unwrap();
        assert!(super::verify_navigation_state(&mut session).is_ok());
        let mut warning = None;
        let result = super::capture_then_recheck(
            &mut session,
            "https://example.invalid/next",
            false,
            None,
            &mut warning,
            |session| {
                session
                    .driver
                    .execute(&BrowserCommand::Fill {
                        selector: "#given".into(),
                        value: PacketValue::Text("Changed".into()),
                    })
                    .unwrap();
                Some("fictional capture warning".into())
            },
        );
        assert!(result
            .unwrap_err()
            .contains("previously filled answer changed"));
        assert_eq!(warning.as_deref(), Some("fictional capture warning"));
        assert_eq!(session.driver.current_url().unwrap(), url);
        assert!(super::verify_navigation_state(&mut session).is_err());
        fn fixture_check(_: &str, _: waypoint_policy::Operation) -> Result<(), String> {
            Ok(())
        }
        assert!(super::start_with_destination_check(
            "preflight-task".into(),
            session,
            Some("https://example.invalid/next".into()),
            false,
            None,
            profile.clone(),
            (0, vec![], ModelSource::WithoutModel(None)),
            fixture_check
        )
        .is_ok());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut returned = loop {
            if let Some(result) = super::poll("preflight-task").unwrap() {
                break match result {
                    Ok(completed) => completed.session,
                    Err(failure) => panic!("navigation failed: {}", failure.reason),
                };
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(returned.driver.current_url().unwrap(), url);
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("previously filled answer changed")));
        // Reinspect the same page, then change the staged file after attachment.
        let live = returned.driver.inspect_current().unwrap();
        returned.preview = form_preview::suggest_without_model(live, &profile, "fixture").unwrap();
        returned.completed_selectors.clear();
        returned.attachments = vec![(
            "#resume".into(),
            staged.clone(),
            returned.id.clone(),
            waypoint_domain::sha256_hex(original),
        )];
        std::fs::write(&staged, b"%PDF-changed").unwrap();
        assert!(super::start_with_destination_check(
            "attachment-preflight".into(),
            returned,
            Some("https://example.invalid/next".into()),
            false,
            None,
            profile.clone(),
            (0, vec![], ModelSource::WithoutModel(None)),
            fixture_check
        )
        .is_ok());
        let mut returned = loop {
            if let Some(result) = super::poll("attachment-preflight").unwrap() {
                break match result {
                    Ok(completed) => completed.session,
                    Err(failure) => panic!("navigation failed: {}", failure.reason),
                };
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(returned.driver.current_url().unwrap(), url);
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("previously attached file changed")));
        std::fs::write(&staged, original).unwrap();
        returned
            .driver
            .attach_local_file("#resume", &staged)
            .unwrap();
        returned
            .driver
            .execute(&BrowserCommand::Click {
                selector: "#clear-resume".into(),
            })
            .unwrap();
        let live = returned.driver.inspect_current().unwrap();
        returned.preview = form_preview::suggest_without_model(live, &profile, "fixture").unwrap();
        returned.attachments = vec![(
            "#resume".into(),
            staged.clone(),
            returned.id.clone(),
            waypoint_domain::sha256_hex(original),
        )];
        assert!(super::start_with_destination_check(
            "cleared-attachment".into(),
            returned,
            Some("https://example.invalid/next".into()),
            false,
            None,
            profile,
            (0, vec![], ModelSource::WithoutModel(None)),
            fixture_check
        )
        .is_ok());
        let mut returned = loop {
            if let Some(result) = super::poll("cleared-attachment").unwrap() {
                break match result {
                    Ok(completed) => completed.session,
                    Err(failure) => panic!("navigation failed: {}", failure.reason),
                };
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(returned.driver.current_url().unwrap(), url);
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("previously attached file changed")));
    }
    use super::*;
    use waypoint_applications::driver::{DriverError, LiveForm, SiteAck};
    use waypoint_applications::form_mapping::BrowserCommand;

    #[test]
    fn expired_delivery_reports_unconfirmed_browser_cleanup() {
        let delivery = Delivery::<()>::default();
        let cancelled = AtomicBool::new(false);
        let mut attempted = false;
        delivery.publish(
            Ok(()),
            &cancelled,
            std::time::Duration::ZERO,
            (NAVIGATION_STOPPED, "The navigation result expired"),
            |_| {
                attempted = true;
                Err("fictional cleanup acknowledgement unavailable".into())
            },
        );
        assert!(attempted);
        assert!(delivery.collect(&cancelled).unwrap().is_none());
        let reason = delivery
            .settled_failure(&mut None, NAVIGATION_INTERRUPTED)
            .unwrap()
            .unwrap();
        assert!(reason.contains("expired"));
        assert!(reason.contains("fictional cleanup acknowledgement unavailable"));
    }

    #[test]
    fn prior_fills_remain_a_review_obligation_after_navigation_or_rescan() {
        let mut preview = form_preview::FormPreview {
            schema: waypoint_applications::form_mapping::FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: true,
                steps: 2,
            },
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        mark_prior_fills_for_review(&mut preview, &[], &[]);
        assert!(preview.manual_review.is_empty());
        mark_prior_fills_for_review(&mut preview, &["#earlier-answer".into()], &[]);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason
                .contains("Fields filled before this inspection must be reviewed again")));
        let previous = preview.manual_review.clone();
        preview.manual_review.clear();
        mark_prior_fills_for_review(&mut preview, &[], &previous);
        mark_prior_fills_for_review(&mut preview, &[], &previous);
        assert_eq!(
            preview
                .manual_review
                .iter()
                .filter(|reason| *reason == PRIOR_FIELDS_REVIEW)
                .count(),
            1
        );
    }

    #[test]
    #[ignore = "opens a local fictional form to recheck a changed navigation preview"]
    fn navigation_preview_rechecks_changed_fields_and_page_instructions() {
        use waypoint_applications::{
            driver::BrowserDriver,
            form_mapping::{BrowserCommand, PacketValue, ProposedMapping},
        };
        let temp = tempfile::tempdir_in(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        )
        .unwrap();
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/form-controlled-change.html"),
        )
        .unwrap();
        let fixture = temp.path().join("fictional.html");
        std::fs::write(
            &fixture,
            source.replace("</body>", "<p>Do not use AI tools.</p></body>"),
        )
        .unwrap();
        let url = url::Url::from_file_path(&fixture).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let observed_url = driver.current_url().unwrap();
        let walls = live.walls.clone();
        let mut preview = form_preview::FormPreview {
            schema: live.schema,
            suggestions: vec![ProposedMapping {
                field_selector: "#first".into(),
                value: PacketValue::Text("Fictional".into()),
            }],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        assert!(!super::recheck_navigation_preview(
            &mut driver,
            &mut preview,
            &serde_json::json!({"first_name":"Fictional"}),
            &observed_url,
            &walls
        )
        .unwrap());
        assert_eq!(preview.suggestions.len(), 1);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("without AI assistance")));
        preview.manual_review.clear();
        driver
            .execute(&BrowserCommand::Click {
                selector: "#change".into(),
            })
            .unwrap();
        assert!(super::recheck_navigation_preview(
            &mut driver,
            &mut preview,
            &serde_json::json!({"first_name":"Fictional"}),
            &observed_url,
            &walls
        )
        .unwrap());
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("form changed during inspection")));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("without AI assistance")));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "captcha present"));
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("typed") && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "runs the background navigation worker on a fictional local wizard"]
    fn worker_reinspects_manually_advanced_wizard_without_submitting() {
        use waypoint_applications::{
            driver::BrowserDriver,
            form_mapping::{BrowserCommand, PacketValue},
        };
        use waypoint_domain::{JobIdentityId, Sha256Digest};
        fn local_fixture_only(origin: &str, _: waypoint_policy::Operation) -> Result<(), String> {
            if origin.starts_with("http://127.0.0.1:") {
                Ok(())
            } else {
                Err("Unexpected fixture origin".into())
            }
        }
        let _lease = crate::doc_suggest::lease().unwrap();
        let temp = tempfile::Builder::new()
            .prefix("waypoint-wizard-fixture-")
            .tempdir()
            .unwrap();
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/form-local-model-wizard.html"),
        )
        .unwrap();
        let source = source.replace("<label for=\"email\">", "<p>Do not use AI tools.</p><button type=\"button\" id=\"back\" onclick=\"document.getElementById('step-two').hidden=true;document.getElementById('step-one').hidden=false\">Back</button><label for=\"email\">").replace("<button type=\"button\" id=\"next\"", "<label for=\"resume\">Resume</label><input type=\"file\" id=\"resume\" accept=\".pdf\"><button type=\"button\" id=\"clear-file\" onclick=\"document.getElementById('resume').value=''\">Clear file</button><button type=\"button\" id=\"mutate\" onclick=\"document.getElementById('given').value='Changed'\">Change saved answer</button><button type=\"button\" id=\"next\"");
        let source = source.replace(
            "<label for=\"permit\">",
            "<label for=\"experience\">Describe relevant engineering experience</label><textarea id=\"experience\"></textarea><label for=\"permit\">",
        );
        use std::io::{Read, Write};
        use std::sync::{
            atomic::{AtomicBool, AtomicUsize, Ordering},
            Arc,
        };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = stop.clone();
        let non_get_requests = Arc::new(AtomicUsize::new(0));
        let observed_writes = non_get_requests.clone();
        let server = std::thread::spawn(move || {
            while !stop_worker.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                        let mut request = [0u8; 4096];
                        if let Ok(count) = stream.read(&mut request) {
                            if count > 0 && !request[..count].starts_with(b"GET ") {
                                observed_writes.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", source.len(), source);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(20))
                    }
                    Err(_) => break,
                }
            }
        });
        let staged = temp.path().join("fictional.pdf");
        let file_bytes = b"%PDF-fictional attachment";
        std::fs::write(&staged, file_bytes).unwrap();
        let url = format!("http://127.0.0.1:{port}/wizard");
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        driver.bind_form_review();
        let profile = serde_json::json!({"first_name":"Avery","email":"avery@example.invalid"});
        let mut preview =
            form_preview::suggest_without_model(live, &profile, "Fixture model unavailable")
                .unwrap();
        preview
            .suggestions
            .push(waypoint_applications::form_mapping::ProposedMapping {
                field_selector: "#given".into(),
                value: PacketValue::Text("Avery".into()),
            });
        driver
            .execute(&BrowserCommand::Fill {
                selector: "#given".into(),
                value: PacketValue::Text("Avery".into()),
            })
            .unwrap();
        let completed = vec!["#given".to_string()];
        let check =
            form_preview::verify_completed_fields(&mut driver, &preview, &completed, "#given");
        assert!(super::require_checked_previous_answers(&check).is_ok());
        driver
            .execute(&BrowserCommand::Click {
                selector: "#mutate".into(),
            })
            .unwrap();
        let check =
            form_preview::verify_completed_fields(&mut driver, &preview, &completed, "#given");
        assert!(super::require_checked_previous_answers(&check).is_err());
        driver
            .execute(&BrowserCommand::Fill {
                selector: "#given".into(),
                value: PacketValue::Text("Avery".into()),
            })
            .unwrap();
        driver.attach_local_file("#resume", &staged).unwrap();
        driver
            .execute(&BrowserCommand::Click {
                selector: "#next".into(),
            })
            .unwrap();
        let job_id = JobIdentityId::new("wizard-job").unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.import_manual_job(
            waypoint_store::StoredJob {
                id: job_id.clone(),
                title: "Fictional wizard role".into(),
                employer: "Fixture".into(),
                location: String::new(),
                state: waypoint_domain::ApplicationState::Shortlisted,
                canonical_url: Some(url.clone()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "manual".into(),
                requisition_id: None,
                posted_at: None,
            },
            None,
        )
        .unwrap();
        ws.save_candidate_profile(&profile.to_string()).unwrap();
        let qualification = ws
            .add_fact(
                "Built a fictional engineering tool.",
                waypoint_workspace::FactOrigin::UserAttested,
            )
            .unwrap();
        let revision = super::begin_pending(&ws, &job_id, "wizard-task", 1).unwrap();
        let session = crate::ReviewSession {
            id: "wizard-session".into(),
            job_id,
            inspection_task_id: "wizard-inspection".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url,
            listing_binding: None,
            profile_digest: Sha256Digest::of(&profile.to_string()),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: true,
            fill_attempted: true,
            completed_selectors: vec!["#given".into()],
            prior_sections: vec![],
            prior_sections_omitted: false,
            selected_choices: vec![],
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![(
                "#resume".into(),
                staged.clone(),
                "wizard-session".into(),
                waypoint_domain::sha256_hex(file_bytes),
            )],
            pending_choice_visual: None,
            last_visual_freshness_key: None,
            record: None,
        };
        assert!(super::start_with_destination_check(
            "wizard-task".into(),
            session,
            None,
            false,
            None,
            profile.clone(),
            (revision, vec![], ModelSource::WithoutModel(None)),
            local_fixture_only
        )
        .is_ok());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut returned = None;
        loop {
            let mut response = Vec::new();
            crate::form_navigation_routes::reply(
                &mut response,
                &ws,
                &mut returned,
                "/api/form/open-link-status",
                &serde_json::json!({"task_id":"wizard-task"}),
            )
            .unwrap()
            .unwrap();
            let response = String::from_utf8(response).unwrap();
            let body: serde_json::Value =
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
            if body["status"] == "complete" {
                let review = returned.as_ref().unwrap();
                assert_eq!(body["session_id"], review.id);
                assert_eq!(
                    body["fields"],
                    serde_json::json!(review.preview.fields_for_review())
                );
                assert_eq!(body["origin"], review.preview.schema.origin);
                assert_eq!(body["fill_attempted"], true);
                break;
            }
            assert_eq!(body["status"], "running", "{body}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let current = returned.as_ref().unwrap();
        let next_session = current.id.clone();
        let job_id = current.job_id.clone();
        ws.set_job_visibility(&job_id, true, 0).unwrap();
        let refused = crate::form_navigation_routes::reply(
            &mut Vec::new(),
            &ws,
            &mut returned,
            "/api/form/rescan-start",
            &serde_json::json!({"session_id":next_session}),
        )
        .unwrap()
        .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "Restore the archived job before inspecting its application."
        );
        assert_eq!(returned.as_ref().unwrap().id, next_session);
        ws.set_job_visibility(&job_id, false, 1).unwrap();
        let mut returned = returned.unwrap();
        let original =
            crate::form_answer_routes::answer_inputs(&ws, &returned, "#experience").unwrap();
        assert!(original.listing.contains("Fictional wizard role"));
        assert_eq!(original.facts, ["Built a fictional engineering tool."]);
        ws.correct_fact(&qualification, "Reviewed a fictional engineering tool.", 4)
            .unwrap();
        let corrected =
            crate::form_answer_routes::answer_inputs(&ws, &returned, "#experience").unwrap();
        assert_eq!(corrected.question, original.question);
        assert_ne!(corrected.digest, original.digest);
        assert_eq!(corrected.facts, ["Reviewed a fictional engineering tool."]);
        assert_ne!(returned.id, "wizard-session");
        assert_eq!(returned.navigation_task_id.as_deref(), Some("wizard-task"));
        assert!(returned.requires_field_selection());
        assert!(returned
            .preview
            .schema
            .fields
            .iter()
            .any(|field| field.selector == "#email"));
        assert!(returned
            .preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#email"));
        assert!(!returned
            .preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#permit"));
        assert_eq!(
            returned.driver.text_value_snapshot("#email").unwrap().value,
            ""
        );
        assert_eq!(
            returned
                .driver
                .text_value_snapshot("#permit")
                .unwrap()
                .value,
            ""
        );
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("without AI assistance")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Fields filled before this inspection")));
        assert!(returned.completed_selectors.is_empty());
        returned
            .driver
            .execute(&BrowserCommand::Click {
                selector: "#back".into(),
            })
            .unwrap();
        returned
            .driver
            .verify_text_value("#given", "Avery")
            .unwrap();
        assert!(super::start_with_destination_check(
            "wizard-return".into(),
            returned,
            None,
            false,
            None,
            profile.clone(),
            (0, vec![], ModelSource::WithoutModel(None)),
            local_fixture_only
        )
        .is_ok());
        let mut returned = loop {
            if let Some(outcome) = super::poll("wizard-return").unwrap() {
                break match outcome {
                    Ok(completed) => completed.session,
                    Err(failure) => panic!("navigation failed: {}", failure.reason),
                };
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("browser readback matched 1 recorded field")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("does not prove it is the same section")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("1 of 1 attachment field(s) matched")));
        std::fs::write(&staged, b"%PDF-changed attachment").unwrap();
        let mut changed_file_view = returned.preview.clone();
        changed_file_view.manual_review.clear();
        super::review_prior_section(&mut returned, &mut changed_file_view, &profile);
        assert!(changed_file_view
            .manual_review
            .iter()
            .any(|reason| reason.contains("0 of 1 attachment field(s) matched")));
        std::fs::write(&staged, file_bytes).unwrap();
        let mut revised_profile_view = returned.preview.clone();
        revised_profile_view.manual_review.clear();
        super::review_prior_section(
            &mut returned,
            &mut revised_profile_view,
            &serde_json::json!({"first_name":"Revised"}),
        );
        assert!(revised_profile_view
            .manual_review
            .iter()
            .any(|reason| reason.contains("profile changed after an earlier section")));
        returned
            .driver
            .execute(&BrowserCommand::Click {
                selector: "#mutate".into(),
            })
            .unwrap();
        returned
            .driver
            .execute(&BrowserCommand::Click {
                selector: "#clear-file".into(),
            })
            .unwrap();
        assert!(super::start_with_destination_check(
            "wizard-changed".into(),
            returned,
            None,
            false,
            None,
            profile,
            (0, vec![], ModelSource::WithoutModel(None)),
            local_fixture_only
        )
        .is_ok());
        let mut returned = loop {
            if let Some(outcome) = super::poll("wizard-changed").unwrap() {
                break match outcome {
                    Ok(completed) => completed.session,
                    Err(failure) => panic!("navigation failed: {}", failure.reason),
                };
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("could not be verified or changed")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("0 of 1 attachment field(s) matched")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Start reviewing at field 1 of 2")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Start reviewing attachments at field 2 of 2")));
        assert!(returned
            .preview
            .manual_review
            .iter()
            .all(|reason| !reason.contains("Avery")));
        returned.preview = returned.prior_sections[0].preview.clone();
        returned.completed_selectors = vec!["#given".into()];
        for _ in 0..5 {
            super::remember_prior_section(&mut returned);
        }
        assert!(returned.prior_sections.len() > 4);
        assert!(!returned.prior_sections_omitted);
        for _ in 0..super::MAX_PRIOR_SECTIONS {
            super::remember_prior_section(&mut returned);
        }
        assert_eq!(returned.prior_sections.len(), super::MAX_PRIOR_SECTIONS);
        assert!(returned.prior_sections_omitted);
        let mut ambiguous = returned.preview.clone();
        ambiguous.manual_review.clear();
        super::review_prior_section(
            &mut returned,
            &mut ambiguous,
            &serde_json::json!({"first_name":"Avery","email":"avery@example.invalid"}),
        );
        assert!(ambiguous
            .manual_review
            .iter()
            .any(|reason| reason.contains("same layout")));
        assert!(ambiguous
            .manual_review
            .iter()
            .any(|reason| reason.contains("exceeded the in-memory review limit")));
        returned.prior_sections.clear();
        returned.prior_sections_omitted = false;
        returned.completed_selectors.clear();
        returned.attachments[0].2 = returned.id.clone();
        super::remember_prior_section(&mut returned);
        assert_eq!(returned.prior_sections.len(), 1);
        assert!(returned.prior_sections[0].completed.is_empty());
        let mut attachment_only = returned.preview.clone();
        attachment_only.manual_review.clear();
        super::review_prior_section(
            &mut returned,
            &mut attachment_only,
            &serde_json::json!({"first_name":"Avery","email":"avery@example.invalid"}),
        );
        assert!(attachment_only
            .manual_review
            .iter()
            .any(|reason| reason.contains("0 of 1 attachment field(s) matched")));
        assert!(returned
            .driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
        stop.store(true, Ordering::Relaxed);
        server.join().unwrap();
        assert_eq!(
            non_get_requests.load(Ordering::Relaxed),
            0,
            "fixture received a non-GET request"
        );
    }

    #[test]
    fn earlier_custom_choices_remain_a_review_obligation_across_rescans() {
        let mut preview = form_preview::FormPreview {
            schema: waypoint_applications::form_mapping::FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: true,
                steps: 2,
            },
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut choices = vec![];
        mark_prior_choices_for_review(&mut preview, &mut choices, &[]);
        assert!(preview.manual_review.is_empty());
        choices.push(("#shared-selector".into(), "earlier choice".into()));
        mark_prior_choices_for_review(&mut preview, &mut choices, &[]);
        assert!(
            choices.is_empty(),
            "an old selector must not carry into the next inspection"
        );
        let previous = preview.manual_review.clone();
        preview.manual_review.clear();
        mark_prior_choices_for_review(&mut preview, &mut choices, &previous);
        mark_prior_choices_for_review(&mut preview, &mut choices, &previous);
        assert_eq!(preview.manual_review, vec![PRIOR_CHOICES_REVIEW]);
    }

    #[test]
    fn incomplete_capture_remains_visible_across_inspections() {
        let mut preview = form_preview::FormPreview {
            schema: waypoint_applications::form_mapping::FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: true,
                steps: 2,
            },
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        for failure in [
            "Inspection evidence incomplete: write failed",
            "The previous section could not be fully captured before navigation: timed out",
            "The previous section could not be captured because the application record is unavailable",
            "Attempt screenshot capture was incomplete",
        ] {
            preview.manual_review.clear();
            mark_prior_capture_for_review(&mut preview, &[failure.into()]);
            assert_eq!(preview.manual_review, vec![PRIOR_CAPTURE_REVIEW]);
            let previous = preview.manual_review.clone();
            preview.manual_review.clear();
            mark_prior_capture_for_review(&mut preview, &previous);
            mark_prior_capture_for_review(&mut preview, &previous);
            assert_eq!(preview.manual_review, vec![PRIOR_CAPTURE_REVIEW]);
        }
        preview.manual_review.clear();
        mark_prior_capture_for_review(&mut preview, &["unrelated review".into()]);
        assert!(preview.manual_review.is_empty());
    }

    #[test]
    fn consecutive_additions_preserve_skipped_answers_and_only_replace_reviewed_values() {
        use waypoint_applications::form_mapping::{FormSchema, PacketValue, ProposedMapping};
        let batch = |answers: &[(&str, &str)]| form_preview::FormPreview {
            schema: FormSchema {
                origin: "https://fixture.invalid".into(),
                fields: vec![],
                multi_step: false,
                steps: 1,
            },
            suggestions: answers
                .iter()
                .map(|(selector, answer)| ProposedMapping {
                    field_selector: (*selector).into(),
                    value: PacketValue::Text((*answer).into()),
                })
                .collect(),
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let first = batch(&[("a", "initial"), ("b", "unapproved")]);
        let retained = carried_answers(None, &first, &["a".into()]).unwrap();
        assert_eq!(retained.suggestions.len(), 1);
        let second = batch(&[("a", "ignored"), ("b", "added")]);
        let retained = carried_answers(Some(retained), &second, &["b".into()]).unwrap();
        assert_eq!(
            retained.suggestions,
            batch(&[("a", "initial"), ("b", "added")]).suggestions
        );
        let correction = batch(&[("a", "revised")]);
        let retained = carried_answers(Some(retained), &correction, &["a".into()]).unwrap();
        assert_eq!(
            retained.suggestions,
            batch(&[("b", "added"), ("a", "revised")]).suggestions
        );
        for rejected in [vec![], vec!["absent".into()], vec!["a".into(), "a".into()]] {
            assert!(carried_answers(None, &first, &rejected).is_none());
        }
        let ambiguous = batch(&[("a", "first"), ("a", "second")]);
        assert!(carried_answers(None, &ambiguous, &["a".into()]).is_none());
    }

    #[test]
    fn missing_field_observation_remains_a_historical_review_obligation() {
        let mut preview = form_preview::FormPreview {
            schema: waypoint_applications::form_mapping::FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let first = vec!["a custom control needs manual review: 1 field(s) seen earlier are absent from this inspection (Question). Scroll and inspect again; the form may be incomplete.".into()];
        mark_prior_fills_for_review(&mut preview, &[], &first);
        assert_eq!(preview.manual_review, vec![PRIOR_MISSING_FIELDS_REVIEW]);
        let prior = preview.manual_review.clone();
        preview.manual_review.clear();
        mark_prior_fills_for_review(&mut preview, &[], &prior);
        mark_prior_fills_for_review(&mut preview, &[], &prior);
        assert_eq!(preview.manual_review, vec![PRIOR_MISSING_FIELDS_REVIEW]);
    }

    #[test]
    fn cancel_navigation_only_stops_its_worker_and_retains_failure_until_recorded() {
        let _guard = crate::email_worker::TEST_LOCK.lock().unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let added = crate::manual_job::add(
            &mut ws,
            &serde_json::json!({
                "url":"https://example.invalid/review","title":"Fictional role","employer":"Fixture"
            }),
            1,
        )
        .unwrap();
        let job = waypoint_domain::JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let task = "cancel-navigation";
        let revision = begin_pending(&ws, &job, task, 1).unwrap();
        let cancelled = Arc::new(AtomicBool::new(false));
        let delivery = Arc::new(Delivery::default());
        let worker = {
            let flag = cancelled.clone();
            let result = delivery.clone();
            let (send, recv) = std::sync::mpsc::channel();
            let thread = std::thread::spawn(move || {
                recv.recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                result.publish(
                    Err(NAVIGATION_STOPPED.into()),
                    &flag,
                    std::time::Duration::from_secs(1),
                    ("stopped", "expired"),
                    |_: CompletedNavigation| unreachable!(),
                );
            });
            (send, thread)
        };
        *TASK.lock().unwrap() = Some(Task {
            id: task.into(),
            job_id: job.clone(),
            inspection_task_id: "original".into(),
            pending_revision: revision,
            delivery,
            cancelled: cancelled.clone(),
            worker: Some(worker.1),
            failure: None,
        });
        assert!(cancel("stale").is_err());
        assert!(!pending().unwrap().unwrap().stopping);
        assert!(!cancelled.load(std::sync::atomic::Ordering::Acquire));
        assert_eq!(cancel(task).unwrap(), "stopping");
        assert_eq!(cancel(task).unwrap(), "stopping");
        assert!(cancelled.load(std::sync::atomic::Ordering::Acquire));
        assert!(pending().unwrap().unwrap().stopping);
        assert!(poll(task).unwrap().is_none());
        assert!(protected_reasons(&job)
            .unwrap()
            .contains(&pending_reason(task)));
        worker.0.send(()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let failure = loop {
            if let Some(result) = poll(task).unwrap() {
                break result.err().unwrap();
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(failure.reason, NAVIGATION_STOPPED);
        assert!(!failure.review_saved && busy());
        crate::record_navigation_failure(&ws, task, &failure).unwrap();
        assert!(!busy());
        assert_eq!(cancel(task).unwrap(), "finished");
        assert!(poll(task).unwrap().unwrap().err().unwrap().review_saved);
        assert!(!ws
            .manual_review_reasons(&job)
            .unwrap()
            .iter()
            .any(|r| r.reason == pending_reason(task)));
    }

    #[test]
    fn disconnected_navigation_retains_the_job_for_review() {
        let _guard = crate::email_worker::TEST_LOCK.lock().unwrap();
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let added = crate::manual_job::add(
            &mut ws,
            &serde_json::json!({
                "url":"https://example.org/job", "title":"Engineer", "employer":"Fixture"
            }),
            1,
        )
        .unwrap();
        let job_id = waypoint_domain::JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let revision = begin_pending(&ws, &job_id, "fictional-navigation", 1).unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "fictional-navigation".into(),
            job_id: job_id.clone(),
            inspection_task_id: "fictional-inspection".into(),
            pending_revision: revision,
            delivery: Arc::new(Delivery::default()),
            cancelled: Arc::new(AtomicBool::new(false)),
            worker: None,
            failure: None,
        });
        assert_eq!(
            pending().unwrap(),
            Some(PendingNavigation {
                task: "fictional-navigation".into(),
                job: job_id.as_str().into(),
                stopping: false,
            })
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = "{}";
        write!(client, "POST /api/form/session-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let state: serde_json::Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(state["active"], false);
        assert_eq!(state["navigation"]["task"], "fictional-navigation");
        assert_eq!(state["navigation"]["job"], job_id.as_str());
        assert_eq!(state["navigation"]["stopping"], false);
        assert_eq!(
            protected_reasons(&job_id).unwrap(),
            vec![
                pending_reason("fictional-navigation"),
                crate::form_task::pending_reason("fictional-inspection"),
            ]
        );
        let first = poll("fictional-navigation")
            .unwrap()
            .unwrap()
            .err()
            .unwrap();
        let retry = poll("fictional-navigation")
            .unwrap()
            .unwrap()
            .err()
            .unwrap();
        assert_eq!(first.job_id, retry.job_id);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = serde_json::json!({"task_id":"fictional-navigation"}).to_string();
        write!(client, "POST /api/form/open-link-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let result: serde_json::Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result["status"], "failed");
        assert_eq!(result["error"], "Navigation stopped unexpectedly");
        let reviews = ws.manual_reviews().unwrap();
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].job_id, job_id.as_str());
        assert!(reviews[0].reason.contains("navigation stopped"));
        assert!(!ws
            .manual_review_reasons(&job_id)
            .unwrap()
            .iter()
            .any(|entry| entry.reason == pending_reason("fictional-navigation")));
        let revision = ws.manual_review_reasons(&job_id).unwrap()[0].revision;
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(client, "POST /api/form/open-link-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let repeated: serde_json::Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result, repeated);
        assert_eq!(
            ws.manual_review_reasons(&job_id).unwrap()[0].revision,
            revision
        );
        assert!(!busy());
    }

    #[test]
    fn pending_navigation_survives_reopen_and_preserves_other_reasons() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let dir = tempfile::tempdir_in(base).unwrap();
        let (job, revision) = {
            let mut ws = waypoint_workspace::Workspace::open(dir.path()).unwrap();
            let added = crate::manual_job::add(&mut ws, &serde_json::json!({"url":"https://example.org/navigation-fixture","title":"Role","employer":"Fixture"}), 1).unwrap();
            let job = waypoint_domain::JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
            let revision = begin_pending(&ws, &job, "navigation-task", 2).unwrap();
            ws.mark_manual_review(&job, "Another review issue", 3)
                .unwrap();
            (job, revision)
        };
        let ws = waypoint_workspace::Workspace::open(dir.path()).unwrap();
        assert!(ws
            .manual_review_reasons(&job)
            .unwrap()
            .iter()
            .any(|entry| entry.reason == pending_reason("navigation-task")));
        assert!(finish_pending(&ws, &job, "navigation-task", revision).unwrap());
        let reasons = ws.manual_review_reasons(&job).unwrap();
        assert_eq!(reasons.len(), 1);
        assert_eq!(reasons[0].reason, "Another review issue");
    }

    struct Links(Vec<String>);
    impl BrowserDriver for Links {
        fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
            panic!("candidate discovery must not navigate")
        }
        fn current_url(&mut self) -> Result<String, DriverError> {
            Ok("https://jobs.example.org/role".into())
        }
        fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
            Ok(self.0.clone())
        }
        fn page_links(
            &mut self,
        ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
            Ok(self
                .0
                .iter()
                .map(|url| waypoint_applications::driver::PageLink {
                    url: url.clone(),
                    label: "Example".into(),
                })
                .collect())
        }
        fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
            panic!("candidate discovery must not fill")
        }
        fn commit(&mut self) -> Result<SiteAck, DriverError> {
            panic!("candidate discovery must not submit")
        }
    }
    #[test]
    fn link_read_failures_are_recorded_without_conflating_empty_results() {
        struct FailingLinks;
        impl BrowserDriver for FailingLinks {
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                panic!("no navigation")
            }
            fn current_url(&mut self) -> Result<String, DriverError> {
                Ok("https://jobs.example.org/role".into())
            }
            fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
                Err(DriverError("fixture error".into()))
            }
            fn page_links(
                &mut self,
            ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
                Err(DriverError("fixture error".into()))
            }
            fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
                panic!("no fill")
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                panic!("no submit")
            }
        }
        let mut review = Vec::new();
        let (likely, other, available) = links_for_review(&mut FailingLinks, &mut review);
        assert!(likely.is_empty() && other.is_empty() && !available);
        assert_eq!(review.len(), 1);
        assert!(review[0].contains("could not be inspected"));
        let mut review = Vec::new();
        let (likely, other, available) = links_for_review(&mut Links(vec![]), &mut review);
        assert!(likely.is_empty() && other.is_empty() && available && review.is_empty());
    }
    #[test]
    fn reviewed_link_requires_the_same_label_and_destination() {
        let link = waypoint_applications::driver::PageLink {
            url: "https://jobs.example.org/apply".into(),
            label: "Continue".into(),
        };
        assert!(reviewed_link_matches(&link, &link.url, "Continue"));
        assert!(!reviewed_link_matches(&link, &link.url, "Submit"));
        assert!(!reviewed_link_matches(
            &link,
            "https://other.example.org/apply",
            "Continue"
        ));
    }
    #[test]
    fn recognized_navigation_rechecks_the_exact_reviewed_pair() {
        let target = "https://jobs.example.org/apply";
        let mut driver = Links(vec!["/apply".into()]);
        let check = |driver: &mut Links, label| {
            reviewed_target_present(driver, target, false, label).unwrap()
        };
        assert!(check(&mut driver, Some("Example")));
        assert!(!check(&mut driver, None));
        assert!(!check(&mut driver, Some("Other role")));
        driver.0[0] = "/different".into();
        assert!(!check(&mut driver, Some("Example")));
    }

    #[test]
    fn other_links_remain_bounded_and_exclude_final_action_routes() {
        let mut driver = Links(vec![
            "/unfamiliar-application".into(),
            "/submit".into(),
            "https://127.0.0.1/apply".into(),
        ]);
        let found = other_candidates(&mut driver).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].url,
            "https://jobs.example.org/unfamiliar-application"
        );
        assert_eq!(found[0].label, "Example");
        let mut many = Links((0..80).map(|i| format!("/page/{i}")).collect());
        assert_eq!(other_candidates(&mut many).unwrap().len(), 30);
        let mut review = Vec::new();
        let (_, links, available) = links_for_review(&mut many, &mut review);
        assert!(available);
        assert_eq!(links.len(), 30);
        assert!(review
            .iter()
            .any(|reason| reason.contains("other-link limit")));
        assert!(review
            .iter()
            .any(|reason| reason.contains("application-link limit")));
    }

    #[test]
    fn full_link_inventory_requires_manual_navigation() {
        let mut driver = Links((0..200).map(|i| format!("/page/{i}")).collect());
        assert!(candidates(&mut driver).unwrap_err().contains("limit"));
        assert!(other_candidates(&mut driver).unwrap_err().contains("limit"));
        let mut review = Vec::new();
        let (likely, other, available) = links_for_review(&mut driver, &mut review);
        assert!(likely.is_empty() && other.is_empty() && !available);
        assert_eq!(review.len(), 1);
        assert!(review[0].contains("navigate manually"));
    }

    #[test]
    fn final_action_labels_block_shared_destinations_in_both_lists() {
        struct Labelled;
        impl BrowserDriver for Labelled {
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                panic!("no navigation")
            }
            fn current_url(&mut self) -> Result<String, DriverError> {
                Ok("https://jobs.example.org/role".into())
            }
            fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
                Ok(vec!["/next".into(), "/step".into(), "/apply".into()])
            }
            fn page_links(
                &mut self,
            ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
                Ok(vec![
                    waypoint_applications::driver::PageLink {
                        url: "/next".into(),
                        label: "Continue".into(),
                    },
                    waypoint_applications::driver::PageLink {
                        url: "/next".into(),
                        label: "Submit application".into(),
                    },
                    waypoint_applications::driver::PageLink {
                        url: "/step".into(),
                        label: "Aplikuj teraz".into(),
                    },
                    waypoint_applications::driver::PageLink {
                        url: "/step".into(),
                        label: "Wyślij aplikację (opens in a new tab)".into(),
                    },
                    waypoint_applications::driver::PageLink {
                        url: "/apply".into(),
                        label: "Apply now".into(),
                    },
                ])
            }
            fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
                panic!("no fill")
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                panic!("no submit")
            }
        }
        let mut driver = Labelled;
        assert_eq!(
            candidates(&mut driver).unwrap(),
            vec!["https://jobs.example.org/apply"]
        );
        assert_eq!(
            other_candidates(&mut driver)
                .unwrap()
                .iter()
                .map(|link| link.url.as_str())
                .collect::<Vec<_>>(),
            vec!["https://jobs.example.org/apply"]
        );
    }

    #[test]
    #[ignore = "starts one headless browser against a local fixture"]
    fn browser_reports_distinct_labels_for_the_same_link() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-shared-link-labels.html");
        let url = format!(
            "file:///{}",
            fixture.display().to_string().replace('\\', "/")
        );
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver.open(&url).unwrap();
        let links = driver.page_links().unwrap();
        assert!(links
            .iter()
            .any(|link| link.url == "/next" && link.label == "Continue"));
        assert!(links
            .iter()
            .any(|link| link.url == "/next" && link.label == "Submit application"));
    }

    #[test]
    #[ignore = "starts one headless browser against a local fixture"]
    fn browser_full_link_inventory_is_reported_for_manual_review() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let dir = tempfile::tempdir_in(base).unwrap();
        let path = dir.path().join("many-links.html");
        let anchors: String = (0..200)
            .map(|i| format!("<a href='/page/{i}'>Page {i}</a>\n"))
            .collect();
        std::fs::write(
            &path,
            format!("<!doctype html><html><body>{anchors}</body></html>"),
        )
        .unwrap();
        let url = format!("file:///{}", path.display().to_string().replace('\\', "/"));
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver.open(&url).unwrap();
        let mut review = Vec::new();
        let (likely, other, available) = links_for_review(&mut driver, &mut review);
        assert!(likely.is_empty() && other.is_empty() && !available);
        assert!(review
            .iter()
            .any(|reason| reason.contains("link-inspection limit")));
    }

    #[test]
    fn hash_routes_preserve_the_reviewed_destination_and_exclude_final_actions() {
        let mut driver = Links(vec![
            "#/application".into(),
            "#/profile".into(),
            "#/submit".into(),
        ]);
        let links = other_candidates(&mut driver).unwrap();
        assert_eq!(
            links
                .iter()
                .map(|link| link.url.as_str())
                .collect::<Vec<_>>(),
            [
                "https://jobs.example.org/role#/application",
                "https://jobs.example.org/role#/profile"
            ]
        );
        assert!(reviewed_link_matches(
            &links[0],
            "https://jobs.example.org/role#/application",
            "Example"
        ));
        assert!(!reviewed_link_matches(
            &links[0],
            "https://jobs.example.org/role",
            "Example"
        ));
    }

    #[test]
    #[ignore = "starts one headless browser against a fictional local page"]
    fn browser_inspects_a_hash_routed_section_without_submitting() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-hash-navigation.html");
        let mut url = url::Url::from_file_path(path).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let first = driver.open(url.as_str()).unwrap();
        assert!(first
            .schema
            .fields
            .iter()
            .any(|field| field.selector == "#name"));
        url.set_fragment(Some("/profile"));
        let started = std::time::Instant::now();
        let next = driver.open(url.as_str()).unwrap();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "same-document navigation waited for a full page load"
        );
        assert_eq!(driver.current_url().unwrap(), url.as_str());
        assert!(
            next.schema
                .fields
                .iter()
                .any(|field| field.selector == "#email"),
            "profile section was not inspected: {:?}",
            next.schema.fields
        );
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }
    #[test]
    fn cross_origin_candidates_require_a_public_permitted_non_submit_route() {
        let mut driver = Links(vec![
            "https://boards.greenhouse.io/example/jobs/1?gh_jid=1".into(),
            "https://jobs.eu.lever.co/fixture/posting-42?source=listing".into(),
            "https://linkedin.com/jobs/1".into(),
            "https://127.0.0.1/apply".into(),
            "/apply?submit=true".into(),
        ]);
        assert_eq!(
            candidates(&mut driver).unwrap(),
            [
                "https://boards.greenhouse.io/example/jobs/1?gh_jid=1",
                "https://jobs.eu.lever.co/fixture/posting-42?source=listing",
            ]
        );
        assert!(check_job_and_destination(
            "jobicy",
            "https://boards.greenhouse.io",
            Operation::Prefill
        )
        .is_ok());
        assert!(
            check_job_and_destination("jobicy", "https://jobicy.com", Operation::Prefill).is_err()
        );
        assert!(check_job_and_destination(
            "user_supplied_url",
            "https://linkedin.com",
            Operation::Prefill
        )
        .is_err());
    }
}

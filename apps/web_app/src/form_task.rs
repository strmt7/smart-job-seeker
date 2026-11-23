//! One background form inspection with a leased transfer to the server owner.
use crate::{doc_suggest, form_preview, model_preferences::NativeSelection};
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    Arc, Condvar, Mutex,
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use waypoint_applications::driver::{BrowserDriver, LiveForm};
use waypoint_domain::{JobIdentityId, Sha256Digest};
#[cfg(any(windows, test))]
use waypoint_inference::Inference;
#[cfg(test)]
use waypoint_inference::OllamaInference;
use waypoint_workspace::form_experience::ExperienceMatch;

// A narrow advisory for explicit instructions in untrusted page text. This is
// not a comprehensive policy classifier and DOM text may include hidden text.
pub(crate) fn possible_no_ai_instruction(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let phrases: &[&[&str]] = &[
        &["without", "ai"],
        &["without", "artificial", "intelligence"],
        &["without", "the", "use", "of", "ai"],
        &["without", "the", "use", "of", "artificial", "intelligence"],
        &["do", "not", "use", "ai"],
        &["no", "ai", "assistance"],
        &["no", "ai", "tools"],
    ];
    phrases
        .iter()
        .any(|phrase| words.windows(phrase.len()).any(|window| window == *phrase))
}

#[cfg(test)]
pub(crate) struct CrossOriginFixture {
    pub url: String,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

#[cfg(test)]
impl Drop for CrossOriginFixture {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
pub(crate) fn cross_origin_form_fixture() -> CrossOriginFixture {
    use std::io::{Read, Write};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let child = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let parent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let child_port = child.local_addr().unwrap().port();
    let parent_port = parent.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let mut threads = vec![];
    for (listener, body) in [(child, "<form><label>Name <input name='name'></label></form>".to_owned()), (parent, format!("<iframe title='Fictional form' src='http://127.0.0.1:{child_port}/'></iframe><a href='#apply'>Apply elsewhere</a>"))] {
        listener.set_nonblocking(true).unwrap();
        let stop = stop.clone();
        threads.push(std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !stop.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(300)));
                        let mut request = [0u8; 2048]; let _ = stream.read(&mut request);
                        let response = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                        let _ = stream.write_all(response.as_bytes());
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(std::time::Duration::from_millis(10)),
                    Err(_) => break,
                }
            }
        }));
    }
    CrossOriginFixture {
        url: format!("http://127.0.0.1:{parent_port}/"),
        stop,
        threads,
    }
}

pub(crate) fn has_upload_control(
    fields: &[waypoint_applications::form_mapping::FormField],
) -> bool {
    fields.iter().any(|field| {
        matches!(
            field.field_type,
            waypoint_applications::form_mapping::FormFieldType::File
        )
    })
}

/// Multiple required data-entry controls suggest a form may already be open.
/// This is only a navigation hint, not proof that the form is an application.
fn has_required_data_entry_form(fields: &[waypoint_applications::form_mapping::FormField]) -> bool {
    use waypoint_applications::form_mapping::FormFieldType;
    fields
        .iter()
        .filter(|field| {
            field.required
                && matches!(
                    field.field_type,
                    FormFieldType::Text
                        | FormFieldType::Email
                        | FormFieldType::TextArea
                        | FormFieldType::Select { .. }
                        | FormFieldType::MultiSelect { .. }
                        | FormFieldType::Date
                        | FormFieldType::Month
                        | FormFieldType::Time
                        | FormFieldType::DateTimeLocal
                )
        })
        .take(2)
        .count()
        >= 2
}

pub(crate) fn has_main_fields_and_embedded_content(
    live: &waypoint_applications::driver::LiveForm,
) -> bool {
    !live.schema.fields.is_empty()
        && live.walls.iter().any(|wall| {
            wall == waypoint_browser::UNINSPECTED_FRAME_REVIEW
                || wall == waypoint_browser::SHADOW_FORM_REVIEW
        })
}

/// Open the listing, then at most one unambiguous same-origin application link.
/// No field action or submit action is issued here.
fn open_application_page(
    driver: &mut dyn BrowserDriver,
    url: &str,
) -> Result<(waypoint_applications::driver::LiveForm, Option<String>), String> {
    let mut live = driver.open(url).map_err(|e| e.to_string())?;
    if live.walls.iter().any(|wall| {
        wall != waypoint_browser::UNINSPECTED_FRAME_REVIEW
            && wall != waypoint_browser::SHADOW_FORM_REVIEW
    }) {
        return Ok((live, None));
    }
    let current = driver.current_url().map_err(|e| e.to_string())?;
    let original = url::Url::parse(url).map_err(|_| "Invalid listing URL")?;
    let reached = url::Url::parse(&current).map_err(|_| "Invalid current URL")?;
    if original.scheme() == "https" && original.origin() != reached.origin() {
        live.walls
            .push("The listing redirected to another site; continue manually".into());
        return Ok((live, None));
    }
    if original.scheme() == "https" {
        if let Some(warning) =
            crate::application_check::same_origin_path_redirect_notice(&original, &reached)
        {
            return Ok((live, Some(warning.into())));
        }
    }
    // A file upload is evidence that this may already be an application form.
    // Keep the current page for user review rather than navigating away from it;
    // this is not proof that the page accepts applications.
    if has_upload_control(&live.schema.fields) {
        return Ok((live, None));
    }
    if has_required_data_entry_form(&live.schema.fields) {
        return Ok((live, Some("This page has required data-entry fields; review it before following another application link.".into())));
    }
    if has_main_fields_and_embedded_content(&live) {
        return Ok((live, Some("The current page has visible fields and embedded content; review it before navigating away.".into())));
    }
    let links = match driver.application_links() {
        Ok(links) => links,
        Err(_) => {
            return Ok((
                live,
                Some(
                    "Application links could not be inspected; review navigation manually.".into(),
                ),
            ))
        }
    };
    let vetted = if links.is_empty() {
        Vec::new()
    } else {
        match crate::form_links::candidates(driver) {
            Ok(candidates) => candidates,
            Err(_) => return Ok((
                live,
                Some(
                    "Application link labels could not be checked completely; navigate manually."
                        .into(),
                ),
            )),
        }
    };
    if driver.current_url().map_err(|e| e.to_string())? != current {
        return Err("The page changed while checking application links; inspect it again".into());
    }
    if let Some(destination) =
        crate::application_check::vetted_application_destination(&current, &links, &vetted, false)
    {
        live = driver.open(&destination).map_err(|e| e.to_string())?;
        let final_url = driver.current_url().map_err(|e| e.to_string())?;
        let final_url = url::Url::parse(&final_url).map_err(|_| "Invalid application URL")?;
        if original.origin() != final_url.origin() {
            live.walls
                .push("The application link redirected to another site; continue manually".into());
        } else {
            let requested = url::Url::parse(&destination).map_err(|_| "Invalid application URL")?;
            if let Some(warning) =
                crate::application_check::application_path_redirect_notice(&requested, &final_url)
            {
                return Ok((live, Some(warning.into())));
            }
        }
    } else if !links.is_empty() {
        return Ok((
            live,
            Some("Application links are ambiguous or require manual navigation".into()),
        ));
    }
    Ok((live, None))
}

pub struct Finished {
    pub job_id: JobIdentityId,
    pub pending_revision: i64,
    pub url: String,
    pub route_binding: Option<(String, String)>,
    pub profile_digest: Sha256Digest,
    pub visible: bool,
    pub experience_revisions: Vec<(String, u64)>,
    pub inference: Option<serde_json::Value>,
    pub result: Result<(waypoint_browser::CdpDriver, form_preview::FormPreview), String>,
}

#[derive(Default)]
enum DeliveryState<T> {
    #[default]
    Pending,
    Ready(Box<T>, Instant),
    Collected,
    Closing,
    Failed(String),
}

pub(crate) struct Delivery<T = Finished> {
    state: Mutex<DeliveryState<T>>,
    changed: Condvar,
}

impl<T> Default for Delivery<T> {
    fn default() -> Self {
        Self {
            state: Mutex::new(DeliveryState::Pending),
            changed: Condvar::new(),
        }
    }
}

impl<T> Delivery<T> {
    pub(crate) fn publish(
        &self,
        result: Result<T, String>,
        cancelled: &AtomicBool,
        ttl: Duration,
        reasons: (&str, &str),
        close: impl FnOnce(T) -> Result<(), String>,
    ) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let finished = match result {
            Ok(finished) => finished,
            Err(error) => {
                *state = DeliveryState::Failed(error);
                return;
            }
        };
        *state = DeliveryState::Ready(Box::new(finished), Instant::now() + ttl);
        let (mut state, _) = self
            .changed
            .wait_timeout_while(state, ttl, |state| {
                matches!(state, DeliveryState::Ready(..)) && !cancelled.load(Ordering::Acquire)
            })
            .unwrap_or_else(|error| error.into_inner());

        if !matches!(*state, DeliveryState::Ready(..)) {
            return;
        }
        let DeliveryState::Ready(finished, _) =
            std::mem::replace(&mut *state, DeliveryState::Closing)
        else {
            unreachable!("matched the ready inspection under its delivery lock")
        };
        drop(state);

        let mut reason = if cancelled.load(Ordering::Acquire) {
            reasons.0.to_owned()
        } else {
            reasons.1.to_owned()
        };
        if let Err(error) = close(*finished) {
            reason.push_str(&format!(" Browser cleanup was not confirmed: {error}"));
        }
        *self.state.lock().unwrap_or_else(|error| error.into_inner()) =
            DeliveryState::Failed(reason);
    }

    pub(crate) fn request_stop(&self, cancelled: &AtomicBool) {
        let _state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        cancelled.store(true, Ordering::Release);
        self.changed.notify_one();
    }

    pub(crate) fn collect(&self, cancelled: &AtomicBool) -> Result<Option<Box<T>>, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Review delivery unavailable")?;
        if cancelled.load(Ordering::Acquire)
            || !matches!(*state, DeliveryState::Ready(_, deadline) if Instant::now() < deadline)
        {
            return Ok(None);
        }
        let DeliveryState::Ready(finished, _) =
            std::mem::replace(&mut *state, DeliveryState::Collected)
        else {
            unreachable!("matched the ready inspection under its delivery lock")
        };
        self.changed.notify_one();
        Ok(Some(finished))
    }

    pub(crate) fn settled_failure(
        &self,
        worker: &mut Option<JoinHandle<()>>,
        unexpected: &str,
    ) -> Result<Option<String>, String> {
        if worker.as_ref().is_some_and(|worker| !worker.is_finished()) {
            return Ok(None);
        }
        let panicked = worker.take().is_some_and(|worker| worker.join().is_err());
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Review delivery unavailable")?;
        if panicked || matches!(*state, DeliveryState::Pending) {
            *state = DeliveryState::Failed(unexpected.into());
        }
        match &*state {
            DeliveryState::Failed(error) => Ok(Some(error.clone())),
            _ => Ok(None),
        }
    }
}

impl Delivery<Finished> {
    fn finish(&self, finished: Finished, cancelled: &AtomicBool, ttl: Duration) {
        let result = match &finished.result {
            Ok(_) => Ok(finished),
            Err(_) if cancelled.load(Ordering::Acquire) => {
                Err("Form inspection was stopped".into())
            }
            Err(error) => Err(error.clone()),
        };
        self.publish(
            result,
            cancelled,
            ttl,
            (
                "Form inspection was stopped",
                "The inspection expired before it was collected. Inspect the application again.",
            ),
            |finished| {
                if let Ok((mut driver, _)) = finished.result {
                    driver
                        .execute(&waypoint_applications::form_mapping::BrowserCommand::Close)
                        .map_err(|error| error.to_string())?;
                }
                Ok(())
            },
        );
    }
}

struct Task {
    id: String,
    delivery: Arc<Delivery>,
    job_id: JobIdentityId,
    pending_revision: i64,
    url: String,
    route_binding: Option<(String, String)>,
    profile_digest: Sha256Digest,
    visible: bool,
    cancelled: Arc<AtomicBool>,
    phase: Arc<AtomicU8>,
    worker: Option<JoinHandle<()>>,
}

impl Task {
    fn request_stop(&self) {
        self.delivery.request_stop(&self.cancelled);
    }

    fn collect(&self) -> Result<Option<Box<Finished>>, String> {
        self.delivery.collect(&self.cancelled)
    }

    fn settled_failure(&mut self) -> Result<Option<String>, String> {
        self.delivery
            .settled_failure(&mut self.worker, "Form inspection stopped unexpectedly")
    }

    fn failure(&self, error: String) -> Finished {
        Finished {
            job_id: self.job_id.clone(),
            pending_revision: self.pending_revision,
            url: self.url.clone(),
            route_binding: self.route_binding.clone(),
            profile_digest: self.profile_digest.clone(),
            visible: self.visible,
            experience_revisions: vec![],
            inference: None,
            result: Err(error),
        }
    }
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
#[cfg(test)]
// HTTP fixtures inspect cross-module busy state; their task mutations must
// share a lock even though production modules have separate task mutexes.
pub(crate) use crate::email_worker::TEST_LOCK;
static COMPLETED_FAILURE: Mutex<Option<(String, String)>> = Mutex::new(None);

pub(crate) fn pending_reason(task_id: &str) -> String {
    format!("Application review in progress or interrupted: {task_id}")
}

pub fn begin_pending(
    ws: &waypoint_workspace::Workspace,
    job: &JobIdentityId,
    task_id: &str,
    timestamp: i64,
) -> Result<i64, String> {
    let reason = pending_reason(task_id);
    ws.mark_manual_review(job, &reason, timestamp)
        .map_err(|e| format!("Could not save pending inspection: {e}"))?;
    ws.manual_review_reasons(job)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|entry| entry.reason == reason)
        .map(|entry| entry.revision)
        .ok_or_else(|| "Pending inspection was not found after saving".into())
}

pub fn finish_pending(
    ws: &waypoint_workspace::Workspace,
    job: &JobIdentityId,
    task_id: &str,
    revision: i64,
) -> Result<bool, String> {
    ws.clear_manual_review_reason(job, &pending_reason(task_id), revision)
        .map_err(|e| format!("Could not clear pending inspection: {e}"))
}

pub fn busy() -> bool {
    TASK.lock().map(|task| task.is_some()).unwrap_or(true)
}

pub fn pending() -> Result<Option<(String, String)>, String> {
    let task = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    Ok(task
        .as_ref()
        .map(|task| (task.id.clone(), task.job_id.as_str().to_owned())))
}

/// Lessons describe classes of controls, not selectors or field values.
/// Only pass a class when a non-sensitive field of that class is present.
fn observed_platform(origin: &str) -> Option<waypoint_workspace::form_experience::Platform> {
    use waypoint_workspace::form_experience::Platform;
    let parsed = url::Url::parse(origin).ok()?;
    // A recognized hostname on a nonstandard port is a different origin and
    // does not establish that the form uses the provider's normal service.
    if parsed.scheme() != "https"
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    let host = parsed.host_str()?;
    match host {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" => Some(Platform::Greenhouse),
        "jobs.lever.co" => Some(Platform::Lever),
        "jobs.ashbyhq.com" => Some(Platform::Ashby),
        "apply.workable.com" => Some(Platform::Workable),
        _ if host.ends_with(".myworkdayjobs.com") => Some(Platform::Workday),
        _ => None,
    }
}

/// Keep newly observed walls even if the first inspection missed them. A
/// different schema cannot safely reuse mappings made for the earlier page.
fn schema_change_summary(
    before: &waypoint_applications::form_mapping::FormSchema,
    after: &waypoint_applications::form_mapping::FormSchema,
) -> String {
    use std::collections::HashMap;
    let before_fields: HashMap<_, _> = before.fields.iter().map(|f| (&f.selector, f)).collect();
    let after_fields: HashMap<_, _> = after.fields.iter().map(|f| (&f.selector, f)).collect();
    if before_fields.len() != before.fields.len() || after_fields.len() != after.fields.len() {
        return "The field inventory changed or contained repeated identifiers.".into();
    }
    let added = after_fields
        .keys()
        .filter(|key| !before_fields.contains_key(*key))
        .count();
    let removed = before_fields
        .keys()
        .filter(|key| !after_fields.contains_key(*key))
        .count();
    let changed = before_fields
        .iter()
        .filter(|(key, field)| after_fields.get(*key).is_some_and(|next| **field != *next))
        .count();
    let order_changed = before
        .fields
        .iter()
        .map(|f| &f.selector)
        .ne(after.fields.iter().map(|f| &f.selector));
    let structure_changed = before.multi_step != after.multi_step || before.steps != after.steps;
    format!("Inspection field changes: added {added}, removed {removed}, modified {changed}; order {}, step structure {}. No entered values are included.", if order_changed { "changed" } else { "unchanged" }, if structure_changed { "changed" } else { "unchanged" })
}

pub(crate) fn merge_final_inspection(
    preview: &mut form_preview::FormPreview,
    fresh: &waypoint_applications::driver::LiveForm,
    profile: &serde_json::Value,
    initial_walls: &[String],
) -> Result<bool, String> {
    if fresh.origin != preview.schema.origin {
        return Err("The application changed while preparing its review; inspect it again".into());
    }
    if fresh.schema != preview.schema {
        let reason =
            "The form changed during inspection; previous model suggestions were discarded";
        let detail = schema_change_summary(&preview.schema, &fresh.schema);
        let mut updated = form_preview::suggest_without_model(fresh.clone(), profile, reason)?;
        updated.suggestions.clear();
        updated.manual_review.retain(|item| {
            item != &format!(
                "{reason}; only exact labels or standard autocomplete hints are suggested"
            )
        });
        updated.manual_review.push(reason.into());
        updated.manual_review.push(detail);
        form_preview::refresh_required_review(&mut updated);
        updated
            .manual_review
            .push(form_preview::CHANGED_INFORMATIONAL_PREVIEW.into());
        for wall in initial_walls {
            if !updated.manual_review.contains(wall) {
                updated.manual_review.push(wall.clone());
            }
        }
        *preview = updated;
        return Ok(true);
    }
    for wall in &fresh.walls {
        if !preview.manual_review.contains(wall) {
            preview.manual_review.push(wall.clone());
        }
    }
    Ok(false)
}

pub(crate) fn relevant_experiences(
    schema: &waypoint_applications::form_mapping::FormSchema,
    experiences: &[ExperienceMatch],
) -> Vec<ExperienceMatch> {
    use waypoint_applications::form_mapping::FormFieldType as Field;
    use waypoint_workspace::form_experience::{Control, Stage};
    let field_control = |field: &waypoint_applications::form_mapping::FormField| {
        if field.sensitive {
            return None;
        }
        match field.field_type {
            Field::Text
            | Field::Number { .. }
            | Field::Email
            | Field::TextArea
            | Field::Date
            | Field::Month
            | Field::Time
            | Field::DateTimeLocal => Some(Control::Text),
            Field::Select { .. }
            | Field::MultiSelect { .. }
            | Field::Checkbox
            | Field::Radio { .. } => Some(Control::Choice),
            _ => None,
        }
    };
    let mut selected = Vec::new();
    for control in [Control::Text, Control::Choice] {
        let mut fields = schema
            .fields
            .iter()
            .filter(|field| field_control(field) == Some(control))
            .peekable();
        if fields.peek().is_none() {
            continue;
        }
        // Hints are labelled by control type. The top-page origin can rank
        // one type's hints only if none of that type's mapped fields is framed.
        let platform = if fields.any(|field| field.selector.contains("waypoint-frame:")) {
            None
        } else {
            observed_platform(&schema.origin)
        };
        // Prefer observations made while entering information. A review-stage
        // observation can still provide advisory context if none exist there.
        let eligible = |item: &&ExperienceMatch| {
            item.experience.enabled
                && item.experience.reviewed
                && item.experience.version == 1
                && item.experience.observed_at > 0
                && item.experience.control == control
        };
        let stage = if experiences
            .iter()
            .filter(eligible)
            .any(|item| item.experience.stage == Stage::EnterInformation)
        {
            Stage::EnterInformation
        } else {
            Stage::Review
        };
        let mut candidates: Vec<_> = experiences
            .iter()
            .filter(eligible)
            .filter(|item| item.experience.stage == stage)
            .cloned()
            .collect();
        for item in &mut candidates {
            item.same_platform = platform.is_some() && item.experience.platform == platform;
            // The model sees only the platform relation and opted-in notes.
            // Normalize the rest before selecting so indistinguishable hints
            // cannot consume slots needed by other observations.
            if !item.same_platform {
                item.experience.platform = None;
            }
            if !item.experience.use_note_in_model {
                item.experience.note = None;
            }
        }
        for hint in waypoint_workspace::form_experience::select_experience_hints(candidates) {
            if let Some(original) = experiences
                .iter()
                .find(|item| item.id == hint.id && item.revision == hint.revision)
            {
                let mut original = original.clone();
                original.same_platform = hint.same_platform;
                selected.push(original);
            }
        }
    }
    selected
}

pub(crate) fn used_experience_revisions(
    experiences: &[ExperienceMatch],
    attempted: bool,
) -> Vec<(String, u64)> {
    if !attempted {
        return Vec::new();
    }
    experiences
        .iter()
        .map(|item| (item.id.clone(), item.revision))
        .collect()
}

fn discovery_anchor_selector(current: &str, links: &[String]) -> Option<String> {
    let target = crate::application_check::application_destination(current, links)?;
    let from = url::Url::parse(current).ok()?;
    let to = url::Url::parse(&target).ok()?;
    let fragment = to.fragment()?;
    if from.origin() != to.origin()
        || from.path() != to.path()
        || from.query() != to.query()
        || fragment.contains('/')
    {
        return None;
    }
    Some(format!("[id=\"{fragment}\"]"))
}

fn should_seek_obscured_form(live: &waypoint_applications::driver::LiveForm) -> bool {
    live.schema.fields.is_empty()
        && live
            .walls
            .iter()
            .any(|wall| wall.contains("A field may be obscured, clipped or transparent"))
        && live
            .walls
            .iter()
            .all(|wall| form_preview::is_custom_review(wall))
}

fn warn_missing_observed_fields(
    previous: &waypoint_applications::driver::LiveForm,
    current: &mut waypoint_applications::driver::LiveForm,
) {
    let missing: Vec<_> = previous
        .schema
        .fields
        .iter()
        .filter(|field| {
            !current
                .schema
                .fields
                .iter()
                .any(|next| next.selector == field.selector)
        })
        .collect();
    if !missing.is_empty() {
        let labels: Vec<String> = missing
            .iter()
            .take(3)
            .map(|field| {
                let mut chars = field.label.chars().filter(|ch| !ch.is_control());
                let mut label: String = chars.by_ref().take(80).collect();
                if chars.next().is_some() {
                    label.push('…');
                }
                if label.trim().is_empty() {
                    "Unlabelled field".into()
                } else {
                    label
                }
            })
            .collect();
        current.walls.push(format!("a custom control needs manual review: {} field(s) seen earlier are absent from this inspection ({}{}). Scroll and inspect again; the form may be incomplete.", missing.len(), labels.join("; "), if missing.len() > labels.len() { "; more omitted" } else { "" }));
    }
}

#[cfg(test)]
pub fn start(
    id: String,
    job_id: JobIdentityId,
    url: String,
    profile: serde_json::Value,
    model: Result<Option<String>, String>,
    visible: bool,
    review: (i64, Vec<ExperienceMatch>),
) -> Result<(), String> {
    start_bound(
        id,
        job_id,
        url,
        profile,
        model,
        visible,
        (review.0, review.1, None),
    )
}

#[cfg(test)]
pub fn start_bound(
    id: String,
    job_id: JobIdentityId,
    url: String,
    profile: serde_json::Value,
    model: Result<Option<String>, String>,
    visible: bool,
    review: (i64, Vec<ExperienceMatch>, Option<(String, String)>),
) -> Result<(), String> {
    start_with_source(
        id,
        job_id,
        url,
        profile,
        ModelSource::Ready(model),
        visible,
        review,
    )
}

pub fn start_selected(
    id: String,
    job_id: JobIdentityId,
    url: String,
    profile: serde_json::Value,
    choice: Option<NativeSelection>,
    visible: bool,
    review: (i64, Vec<ExperienceMatch>, Option<(String, String)>),
) -> Result<(), String> {
    start_with_source(
        id,
        job_id,
        url,
        profile,
        ModelSource::Native(choice),
        visible,
        review,
    )
}

pub(crate) enum ModelSource {
    Native(Option<NativeSelection>),
    #[cfg(test)]
    Ready(Result<Option<String>, String>),
}

#[cfg(test)]
struct SelectedModel {
    runtime: std::net::SocketAddr,
    identity: crate::resident_inference::ResidentIdentity,
    context: u64,
}

pub(crate) fn check_cancel(cancelled: &AtomicBool) -> Result<(), String> {
    if cancelled.load(Ordering::Acquire) {
        Err("Form inspection was stopped".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
fn guarded_model_status(
    runtime: std::net::SocketAddr,
    cancelled: &AtomicBool,
) -> Result<serde_json::Value, String> {
    let started = Instant::now();
    let guard = || {
        check_cancel(cancelled)?;
        if started.elapsed() >= Duration::from_secs(6) {
            Err("Local model check timed out".into())
        } else {
            Ok(())
        }
    };
    guard()?;
    #[cfg(windows)]
    crate::check_inference_memory()?;
    guard()?;
    let status = crate::resident_model_status_at_guarded(runtime, Some(&guard))?;
    guard()?;
    Ok(status)
}

#[cfg(test)]
fn selected_model(
    status: &serde_json::Value,
    runtime: std::net::SocketAddr,
) -> Result<Option<SelectedModel>, String> {
    let Some(name) = crate::form_model_from_status(status)? else {
        return Ok(None);
    };
    let digest = status["model_digest"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Resident model digest is unavailable")?;
    let context = status["context_length"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("Resident model context is unavailable")?;
    Ok(Some(SelectedModel {
        runtime,
        identity: crate::resident_inference::ResidentIdentity {
            name,
            digest: digest.into(),
        },
        context,
    }))
}

#[cfg(test)]
fn resolve_legacy_fixture(
    model: Result<Option<String>, String>,
    cancelled: &AtomicBool,
) -> Result<Option<SelectedModel>, String> {
    let Some(expected) = model? else {
        return Ok(None);
    };
    let runtime = "127.0.0.1:11434".parse().expect("literal runtime address");
    let selected = selected_model(&guarded_model_status(runtime, cancelled)?, runtime)?;
    if selected
        .as_ref()
        .is_some_and(|model| model.identity.name == expected)
    {
        Ok(selected)
    } else {
        Err("The selected resident model changed".into())
    }
}

pub(crate) struct PreparedMapping {
    pub(crate) preview: form_preview::FormPreview,
    pub(crate) lesson_revisions: Vec<(String, u64)>,
    pub(crate) inference: Option<serde_json::Value>,
}

#[cfg(any(windows, test))]
fn suggest_with_lessons(
    model: &mut dyn Inference,
    live: LiveForm,
    profile: &serde_json::Value,
    lessons: &[ExperienceMatch],
) -> Result<PreparedMapping, String> {
    let mut informed = crate::experience_inference::ExperienceInference::new(model, lessons);
    let mut preview = form_preview::suggest_for_live_form(live, &mut informed, profile)?;
    let attempted = informed.attempted_with_hints();
    if attempted {
        preview.manual_review.push("A model mapping request included reviewed lessons as fallible context; verify every suggestion against this form.".into());
        if informed.conflicting_reports_attempted() {
            preview.manual_review.push("Reviewed lessons report conflicting outcomes for a similar form issue; verify this form independently.".into());
        }
        let (included, omitted) = informed.note_attempts();
        if included + omitted > 0 {
            preview.manual_review.push(format!("Across attempted mapping requests, opted-in note inclusions prepared: {included}; omitted by the context budget: {omitted}. A note can be counted more than once. This does not prove model receipt or use."));
        }
    }
    Ok(PreparedMapping {
        preview,
        lesson_revisions: used_experience_revisions(lessons, attempted),
        inference: None,
    })
}

pub(crate) fn prepare_mapping(
    source: ModelSource,
    live: LiveForm,
    profile: &serde_json::Value,
    lessons: &[ExperienceMatch],
    flag: &Arc<AtomicBool>,
) -> Result<PreparedMapping, String> {
    let without_model = |reason: &str| {
        Ok(PreparedMapping {
            preview: form_preview::suggest_without_model(live.clone(), profile, reason)?,
            lesson_revisions: Vec::new(),
            inference: None,
        })
    };
    check_cancel(flag)?;
    if form_preview::mapping_blocked(&live) {
        return without_model("");
    }
    let _lease = match doc_suggest::lease() {
        Ok(lease) => lease,
        Err(error) => return without_model(&error),
    };
    match source {
        #[cfg(windows)]
        ModelSource::Native(choice) => {
            use crate::llama_cpp_runtime::RunFailure;
            let stop = flag.clone();
            let started = Instant::now();
            let guard = Arc::new(move || {
                check_cancel(&stop)?;
                if started.elapsed() >= Duration::from_secs(15 * 60) {
                    return Err("Form mapping reached its time limit".into());
                }
                Ok(())
            });
            let result = crate::llama_cpp_runtime::run_with_cleanup_status(choice, guard, |llm| {
                suggest_with_lessons(llm, live.clone(), profile, lessons)
            });
            match result {
                Ok((mut mapping, inference)) => {
                    mapping.inference = Some(inference);
                    Ok(mapping)
                }
                Err(RunFailure::Unavailable(error)) => {
                    check_cancel(flag)?;
                    without_model(&format!("Local model unavailable: {error}"))
                }
                Err(RunFailure::Cleanup(error)) => Err(error),
            }
        }
        #[cfg(not(windows))]
        ModelSource::Native(choice) => {
            let _ = (choice, lessons);
            without_model("The native form mapping model is available on Windows")
        }
        #[cfg(test)]
        ModelSource::Ready(model) => {
            let admission = resolve_legacy_fixture(model, flag);
            check_cancel(flag)?;
            let model = match admission {
                Ok(Some(model)) => model,
                Ok(None) => return without_model("No eligible local model is loaded"),
                Err(error) => return without_model(&format!("Local model unavailable: {error}")),
            };
            let expected = model.identity.clone();
            let context = model.context;
            let address = model.runtime;
            let resident_cancel = flag.clone();
            let llm = OllamaInference::new(&format!("http://{address}"), expected.name.clone())
                .map_err(|e| e.to_string())?
                .with_resident_context()
                .with_cancel_flag(flag.clone());
            let identity = expected.clone();
            let resident = move || {
                let status = guarded_model_status(address, &resident_cancel)?;
                let observed =
                    selected_model(&status, address)?.ok_or("The resident model changed")?;
                if observed.identity != expected || observed.context != context {
                    return Err("The resident model or context changed".into());
                }
                Ok(Some(observed.identity))
            };
            let mut llm = crate::resident_inference::ResidentInference::new(
                llm,
                identity.name.clone(),
                resident,
            )
            .with_identity(identity)?;
            suggest_with_lessons(&mut llm, live, profile, lessons)
        }
    }
}

fn start_with_source(
    id: String,
    job_id: JobIdentityId,
    url: String,
    profile: serde_json::Value,
    source: ModelSource,
    visible: bool,
    review: (i64, Vec<ExperienceMatch>, Option<(String, String)>),
) -> Result<(), String> {
    let (pending_revision, experiences, route_binding) = review;
    let mut task = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    if task.is_some() {
        return Err("A form inspection is running or awaiting its result".into());
    }
    let delivery = Arc::new(Delivery::default());
    let mailbox = delivery.clone();
    let profile_digest = Sha256Digest::of(&profile.to_string());
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let phase = Arc::new(AtomicU8::new(0));
    let worker_phase = phase.clone();
    *task = Some(Task {
        id,
        delivery,
        job_id: job_id.clone(),
        pending_revision,
        url: url.clone(),
        route_binding: route_binding.clone(),
        profile_digest: profile_digest.clone(),
        visible,
        cancelled,
        phase,
        worker: None,
    });
    let worker = std::thread::Builder::new().name("form-inspection".into()).spawn(move || {
        let mut used_revisions = Vec::new();
        let mut inference = None;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_, String> {
            check_cancel(&flag)?;
            worker_phase.store(1, Ordering::Release);
            let mut driver = crate::runtime_setup::launch_browser(vec![], visible)
                .map_err(|e| e.to_string())?;
            check_cancel(&flag)?;
            let (mut live, navigation_warning) = open_application_page(&mut driver, &url)?;
            check_cancel(&flag)?;
            if should_seek_obscured_form(&live) {
                let current = driver.current_url().map_err(|e| e.to_string())?;
                let selector = driver.application_links().ok().and_then(|links| discovery_anchor_selector(&current, &links));
                if let Some(selector) = selector {
                    if driver.with_review_timeout(|browser| browser.scroll_field_into_view(&selector)).is_ok() {
                        std::thread::sleep(std::time::Duration::from_millis(600));
                        if driver.current_url().ok().as_deref() == Some(current.as_str()) {
                            if let Ok(mut refreshed) = driver.with_review_timeout(|browser| browser.inspect_current()) {
                                if refreshed.walls.iter().all(|wall| form_preview::is_custom_review(wall)) {
                                    match driver.with_review_timeout(|browser| browser.reveal_section_controls(&selector)) {
                                        Ok((count, truncated)) => {
                                            std::thread::sleep(std::time::Duration::from_millis(500));
                                            if let Ok(mut after) = driver.with_review_timeout(|browser| browser.inspect_current()) {
                                                warn_missing_observed_fields(&refreshed, &mut after);
                                                for wall in &refreshed.walls { if !after.walls.contains(wall) { after.walls.push(wall.clone()); } }
                                                after.walls.push(format!("a custom control needs manual review: Scrolled through {count} controls in the application section{}; inspect the entire form.", if truncated { " (the 12-control limit was reached)" } else { "" }));
                                                refreshed = after;
                                            } else {
                                                refreshed.walls.push("Could not inspect the form after scrolling; review manually.".into());
                                            }
                                        }
                                        Err(_) => refreshed.walls.push("Could not safely inspect all controls while scrolling; review manually.".into()),
                                    }
                                }
                                for wall in &live.walls { if !refreshed.walls.contains(wall) { refreshed.walls.push(wall.clone()); } }
                                refreshed.walls.push("a custom control needs manual review: Scrolled to a possible application section; other fields may be outside the inspected area.".into());
                                live = refreshed;
                            }
                        } else {
                            live.walls.push("The page changed while locating the application section; inspect manually.".into());
                        }
                    }
                }
                if driver.current_url().ok().as_deref() != Some(current.as_str()) {
                    live.schema.fields.clear();
                    live.walls.push("The page changed during form discovery; inspect manually.".into());
                }
            }
            check_cancel(&flag)?;
            let observed_url = driver.current_url().map_err(|e| e.to_string())?;
            let initial_walls = live.walls.clone();
            let relevant = relevant_experiences(&live.schema, &experiences);
            worker_phase.store(2, Ordering::Release);
            let prepared = prepare_mapping(source, live, &profile, &relevant, &flag)?;
            let mut preview = prepared.preview;
            used_revisions = prepared.lesson_revisions;
            inference = prepared.inference;
            check_cancel(&flag)?;
            worker_phase.store(3, Ordering::Release);
            let fresh = driver.with_review_timeout(|browser| browser.inspect_current())
                .map_err(|e| format!("Final form check failed; inspect it again: {e}"))?;
            if driver.current_url().map_err(|e| e.to_string())? != observed_url {
                return Err("The application changed while preparing its review; inspect it again".into());
            }
            if merge_final_inspection(&mut preview, &fresh, &profile, &initial_walls)? {
                used_revisions.clear();
            }
            if form_preview::has_phone_mapping(&preview) {
                let controls = driver.page_controls();
                form_preview::guard_phone_country_picker(&mut preview, controls);
            }
            if let Some(warning) = navigation_warning {
                preview.manual_review.push(warning);
            }
            match driver.with_review_timeout(|browser| browser.page_text_bounded(32_000)) {
                Ok((text, truncated)) => {
                    if possible_no_ai_instruction(&text) {
                        preview.manual_review.push("The page may ask candidates to answer without AI assistance. Read the original instructions and answer the affected questions yourself; this notice does not identify their scope.".into());
                    }
                    if truncated { preview.manual_review.push("Only part of the page text was checked for employer instructions; review the full page.".into()); }
                }
                Err(_) => preview.manual_review.push("Page text could not be checked for employer instructions; review the original page.".into()),
            }
            if driver.current_url().map_err(|e| e.to_string())? != observed_url {
                return Err("The application changed while checking page instructions; inspect it again".into());
            }
            check_cancel(&flag)?;
            Ok((driver, preview))
        }))
        .unwrap_or_else(|_| Err("Form inspection stopped unexpectedly".into()));
        mailbox.finish(Finished {
            job_id,
            pending_revision,
            url,
            route_binding,
            profile_digest,
            visible,
            experience_revisions: used_revisions,
            inference,
            result,
        }, &flag, crate::SESSION_TTL);
    });
    match worker {
        Ok(worker) => {
            task.as_mut().expect("registered inspection").worker = Some(worker);
            Ok(())
        }
        Err(error) => {
            *task = None;
            Err(format!("The form inspection could not start: {error}"))
        }
    }
}

pub fn progress(id: &str) -> Result<serde_json::Value, String> {
    let tasks = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    let task = tasks
        .as_ref()
        .filter(|task| task.id == id)
        .ok_or("Form inspection not found")?;
    let closing = matches!(
        *task
            .delivery
            .state
            .lock()
            .map_err(|_| "Form inspection unavailable")?,
        DeliveryState::Closing
    );
    let phase = if task.cancelled.load(Ordering::Acquire) || closing {
        "stopping"
    } else {
        match task.phase.load(Ordering::Acquire) {
            0 => "checking_model",
            1 => "opening",
            2 => "assessing",
            _ => "checking_form",
        }
    };
    Ok(serde_json::json!({"status":"running","phase":phase}))
}

pub fn cancel(id: &str) -> Result<serde_json::Value, String> {
    if completed_failure(id)?.is_some() {
        return Ok(serde_json::json!({"status":"finished"}));
    }
    let tasks = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    let task = tasks
        .as_ref()
        .filter(|task| task.id == id)
        .ok_or("Form inspection not found")?;
    if task.worker.as_ref().is_some_and(JoinHandle::is_finished) {
        return Ok(serde_json::json!({"status":"finished"}));
    }
    task.request_stop();
    Ok(serde_json::json!({"status":"stopping"}))
}

pub fn shutdown() -> Result<(), String> {
    let task = TASK
        .lock()
        .map_err(|_| "Form inspection unavailable")?
        .take();
    if let Some(mut task) = task {
        task.request_stop();
        if let Some(worker) = task.worker.take() {
            worker
                .join()
                .map_err(|_| "Form inspection stopped unexpectedly during shutdown")?;
        }
    }
    Ok(())
}

pub fn poll(id: &str) -> Result<Option<Finished>, String> {
    let mut tasks = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    let task = tasks
        .as_mut()
        .filter(|task| task.id == id)
        .ok_or("Form inspection not found")?;
    if let Some(finished) = task.collect()? {
        // The worker relinquished the browser, so joining only finishes the
        // in-memory transfer. Cancellation and expiry close on the worker.
        if task
            .worker
            .take()
            .is_some_and(|worker| worker.join().is_err())
        {
            let error = "Form inspection stopped unexpectedly".to_owned();
            *task
                .delivery
                .state
                .lock()
                .map_err(|_| "Form inspection unavailable")? = DeliveryState::Failed(error.clone());
            return Ok(Some(task.failure(error)));
        }
        *tasks = None;
        return Ok(Some(*finished));
    }
    Ok(task.settled_failure()?.map(|error| task.failure(error)))
}

pub struct InspectionFailure {
    pub task_id: String,
    pub job_id: JobIdentityId,
    pub pending_revision: i64,
    pub error: String,
}

pub fn pending_failure() -> Result<Option<InspectionFailure>, String> {
    let mut tasks = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    let Some(task) = tasks.as_mut() else {
        return Ok(None);
    };
    Ok(task.settled_failure()?.map(|error| InspectionFailure {
        task_id: task.id.clone(),
        job_id: task.job_id.clone(),
        pending_revision: task.pending_revision,
        error,
    }))
}

pub fn completed_failure(id: &str) -> Result<Option<String>, String> {
    let completed = COMPLETED_FAILURE
        .lock()
        .map_err(|_| "Form inspection unavailable")?;
    Ok(completed
        .as_ref()
        .filter(|(task_id, _)| task_id == id)
        .map(|(_, error)| error.clone()))
}

pub fn acknowledge_failure(id: &str, error: String) -> Result<(), String> {
    let mut tasks = TASK.lock().map_err(|_| "Form inspection unavailable")?;
    let task = tasks
        .as_mut()
        .filter(|task| task.id == id)
        .ok_or("Form inspection failure not found")?;
    if task.settled_failure()?.is_none() {
        return Err("Form inspection failure not found".into());
    }
    let mut completed = COMPLETED_FAILURE
        .lock()
        .map_err(|_| "Form inspection unavailable")?;
    *completed = Some((id.to_owned(), error));
    *tasks = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_applications::driver::{DriverError, LiveForm, SiteAck};
    use waypoint_applications::form_mapping::{
        BrowserCommand, FormField, FormFieldType, FormSchema,
    };

    #[test]
    fn admission_requires_model_digest_context_and_refuses_unknown_states() {
        let runtime = "127.0.0.1:12345".parse().unwrap();
        let status = serde_json::json!({"state":"ready","model":"fictional","model_digest":"a".repeat(64),"context_length":4096});
        let selected = selected_model(&status, runtime).unwrap().unwrap();
        assert_eq!(selected.identity.name, "fictional");
        assert_eq!(selected.context, 4096);
        for key in ["model", "model_digest", "context_length"] {
            let mut missing = status.clone();
            missing.as_object_mut().unwrap().remove(key);
            assert!(selected_model(&missing, runtime).is_err());
        }
        for state in ["multiple_models", "over_budget", "not_fully_gpu", "unknown"] {
            let mut invalid = status.clone();
            invalid["state"] = state.into();
            assert!(selected_model(&invalid, runtime).is_err());
        }
        assert!(
            selected_model(&serde_json::json!({"state":"no_model"}), runtime)
                .unwrap()
                .is_none()
        );
        let cancelled = AtomicBool::new(true);
        assert!(guarded_model_status(runtime, &cancelled)
            .unwrap_err()
            .contains("stopped"));
    }

    #[test]
    fn discovery_scroll_target_is_one_safe_same_page_anchor() {
        let base = "https://example.org/careers";
        assert_eq!(
            discovery_anchor_selector(base, &["#apply".into(), "#apply".into()]).as_deref(),
            Some("[id=\"apply\"]")
        );
        for links in [
            vec!["/apply"],
            vec!["https://other.example/apply#apply"],
            vec!["#submit"],
            vec!["#apply?x"],
            vec!["#apply", "#other"],
        ] {
            assert!(discovery_anchor_selector(
                base,
                &links.into_iter().map(str::to_owned).collect::<Vec<_>>()
            )
            .is_none());
        }
    }

    #[test]
    fn discovery_scroll_never_bypasses_a_captcha_or_other_wall() {
        let mut live = LiveForm { independent_fields: None,
origin: "https://example.org".into(), schema: FormSchema { origin: "https://example.org".into(), fields: vec![], multi_step: false, steps: 1 }, walls: vec!["a custom control needs manual review: A field may be obscured, clipped or transparent; check overlays and the visible browser".into()] };
        assert!(should_seek_obscured_form(&live));
        live.walls.push("captcha present".into());
        assert!(!should_seek_obscured_form(&live));
        live.walls.pop();
        live.walls.push("login required".into());
        assert!(!should_seek_obscured_form(&live));
    }

    #[test]
    fn discovery_warns_when_previously_observed_fields_disappear() {
        let field = FormField {
            context: Default::default(),
            selector: "#previous".into(),
            label: "Earlier field".into(),
            field_type: FormFieldType::Text,
            required: false,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        let previous = LiveForm {
            independent_fields: None,
            origin: "https://example.org".into(),
            schema: FormSchema {
                origin: "https://example.org".into(),
                fields: vec![field.clone()],
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let mut current = previous.clone();
        warn_missing_observed_fields(&previous, &mut current);
        assert!(current.walls.is_empty());
        current.schema.fields.clear();
        warn_missing_observed_fields(&previous, &mut current);
        assert!(
            current
                .walls
                .iter()
                .any(|wall| wall.contains("1 field(s) seen earlier")
                    && wall.contains("Earlier field"))
        );
        assert!(form_preview::is_custom_review(&current.walls[0]));
    }

    #[test]
    #[ignore = "read-only public application inspection; requires an explicitly supplied URL"]
    fn live_public_form_reports_no_ai_instruction() {
        let url = std::env::var("WAYPOINT_PUBLIC_APPLICATION_URL").unwrap();
        let parsed = url::Url::parse(&url).unwrap();
        crate::form_links::check_job_and_destination(
            crate::manual_job::source(parsed.host_str().unwrap()),
            &parsed.origin().ascii_serialization(),
            waypoint_policy::Operation::Read,
        )
        .unwrap();
        start(
            "notice-check".into(),
            JobIdentityId::new("fictional-notice-check").unwrap(),
            url,
            serde_json::json!({}),
            Ok(None),
            false,
            (0, vec![]),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let finished = loop {
            if let Some(result) = poll("notice-check").unwrap() {
                break result;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let (driver, preview) = finished.result.unwrap();
        assert!(
            preview
                .manual_review
                .iter()
                .any(|warning| warning.contains("without AI assistance")),
            "{:?}",
            preview.manual_review
        );
        assert!(driver.trace.iter().all(|item| !item.contains("typed")
            && !item.contains("clicked")
            && !item.contains("submitted")));
        println!(
            "read-only form fields={} advisory=true",
            preview.schema.fields.len()
        );
    }

    #[test]
    fn no_ai_instruction_advisory_handles_word_boundaries() {
        assert!(possible_no_ai_instruction(
            "Please answer yourself, without AI assistance."
        ));
        assert!(possible_no_ai_instruction("Do not use AI tools."));
        assert!(possible_no_ai_instruction(
            "WITHOUT the use of artificial intelligence"
        ));
        assert!(!possible_no_ai_instruction(
            "We use AI tools to review applications."
        ));
        assert!(!possible_no_ai_instruction(
            "This role requires maintaining data pipelines."
        ));
    }

    #[test]
    #[ignore = "read-only public form; requires a browser and an explicitly supplied field selector"]
    fn live_scroll_reveals_deferred_form_fields_without_filling() {
        let url = std::env::var("WAYPOINT_SCROLL_TEST_URL").unwrap();
        let selector = std::env::var("WAYPOINT_SCROLL_TEST_SELECTOR").unwrap();
        let parsed = url::Url::parse(&url).unwrap();
        let source = crate::manual_job::source(parsed.host_str().unwrap());
        crate::form_links::check_job_and_destination(
            source,
            &parsed.origin().ascii_serialization(),
            waypoint_policy::Operation::Read,
        )
        .unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let initial = driver.open(&url).unwrap();
        assert!(
            initial.schema.fields.is_empty(),
            "initial form state changed"
        );
        if let Ok(section) = std::env::var("WAYPOINT_SCROLL_TEST_SECTION") {
            let (count, truncated) = driver.reveal_section_controls(&section).unwrap();
            assert!(count > 0);
            println!("section controls scrolled: {count}; truncated: {truncated}");
        }
        driver.scroll_field_into_view(&selector).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let refreshed = driver.inspect_current().unwrap();
        assert!(
            !refreshed.schema.fields.is_empty(),
            "scroll did not reveal form fields"
        );
        println!(
            "fields after scroll: {}; walls: {:?}",
            refreshed.schema.fields.len(),
            refreshed.walls
        );
        assert!(driver.trace.iter().all(|entry| !entry.contains("typed")
            && !entry.contains("clicked")
            && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "read-only public form; captures bounded screenshots with a browser"]
    fn live_scroll_capture_reports_dimension_changes() {
        let url = std::env::var("WAYPOINT_SCROLL_TEST_URL").unwrap();
        let section = std::env::var("WAYPOINT_SCROLL_TEST_SECTION").unwrap();
        let parsed = url::Url::parse(&url).unwrap();
        let source = crate::manual_job::source(parsed.host_str().unwrap());
        crate::form_links::check_job_and_destination(
            source,
            &parsed.origin().ascii_serialization(),
            waypoint_policy::Operation::Read,
        )
        .unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver.open(&url).unwrap();
        driver.scroll_field_into_view(&section).unwrap();
        driver.reveal_section_controls(&section).unwrap();
        let before = driver.page_dimensions().unwrap();
        let width = before.0.min(2048.0);
        println!("initial dimensions: {before:?}");
        for index in 0..6 {
            let y = f64::from(index) * 2000.0;
            if y >= before.1 {
                break;
            }
            let image = driver
                .screenshot_tile(0.0, y, width, (before.1 - y).min(2000.0))
                .unwrap();
            assert!(!image.is_empty());
            drop(image);
            let after = driver.page_dimensions().unwrap();
            println!("after tile {index}: {after:?}");
            if after != before {
                for delay in [100, 500, 1000] {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    println!("after {delay}ms: {:?}", driver.page_dimensions().unwrap());
                }
            }
        }
        if before.1 > 2000.0 {
            let image = driver
                .screenshot_tile(0.0, before.1 - 2000.0, width, 2000.0)
                .unwrap();
            drop(image);
            println!(
                "after overlapping bottom tile: {:?}",
                driver.page_dimensions().unwrap()
            );
        }
        assert!(driver.trace.iter().all(|entry| !entry.contains("typed")
            && !entry.contains("clicked")
            && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a fictional browser and requires a resource-gated resident local model"]
    fn live_model_preview_rechecks_controlled_form_change() {
        use waypoint_applications::form_mapping::BrowserCommand;
        use waypoint_inference::{CapabilityReport, Inference, InferenceError, UsageReport};
        struct Counting<I> {
            inner: I,
            completed: usize,
        }
        impl<I: Inference> Inference for Counting<I> {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                self.inner.probe()
            }
            fn set_context_tags(&mut self, tags: &[&str]) {
                self.inner.set_context_tags(tags);
            }
            fn generate_structured(
                &mut self,
                schema: &str,
                prompt: &str,
                max: u32,
            ) -> Result<(serde_json::Value, UsageReport), InferenceError> {
                let result = self.inner.generate_structured(schema, prompt, max)?;
                self.completed += 1;
                Ok(result)
            }
        }
        let model = crate::resident_model()
            .unwrap()
            .expect("eligible resident model");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-controlled-change.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let initial = driver.open(url.as_str()).unwrap();
        assert!(!initial.walls.iter().any(|wall| wall == "captcha present"));
        let original_walls = initial.walls.clone();
        let llm = OllamaInference::new("http://127.0.0.1:11434", &model)
            .unwrap()
            .with_resident_context();
        let mut llm = Counting {
            inner: crate::resident_inference::ResidentInference::new(
                llm,
                model,
                crate::resident_model_identity,
            ),
            completed: 0,
        };
        let profile = serde_json::json!({"first_name":"Avery","email":"avery@example.invalid"});
        let mut preview = form_preview::suggest_for_live_form(initial, &mut llm, &profile).unwrap();
        assert!(llm.completed > 0, "a local model response is required");
        driver
            .execute(&BrowserCommand::Click {
                selector: "#change".into(),
            })
            .unwrap();
        let fresh = driver.inspect_current().unwrap();
        assert!(merge_final_inspection(&mut preview, &fresh, &profile, &original_walls).unwrap());
        assert!(preview
            .schema
            .fields
            .iter()
            .any(|field| field.label == "Additional question"));
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "captcha present"));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == form_preview::CHANGED_INFORMATIONAL_PREVIEW));
        for label in ["First name", "Email", "Additional question"] {
            assert!(preview
                .manual_review
                .iter()
                .any(|reason| reason == &format!("Required field needs review: {label}")));
        }
        assert!(!form_preview::same_reviewable_walls(&preview, &[]));
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("typed") && !entry.contains("submitted")));
    }

    #[test]
    fn final_inspection_preserves_late_walls_and_blocks_changed_schema() {
        use waypoint_applications::{
            driver::LiveForm,
            form_mapping::{FormField, FormFieldType, FormSchema},
        };
        let schema = FormSchema {
            origin: "https://example.invalid".into(),
            fields: vec![],
            multi_step: false,
            steps: 1,
        };
        let mut preview = form_preview::FormPreview {
            schema: schema.clone(),
            suggestions: vec![],
            manual_review: vec!["earlier wall".into()],
            model_review_selectors: Default::default(),
        };
        let mut fresh = LiveForm {
            independent_fields: None,
            origin: schema.origin.clone(),
            schema,
            walls: vec!["captcha present".into()],
        };
        let profile = serde_json::json!({"first_name":"Avery"});
        let initial = vec!["earlier wall".into()];
        assert!(!merge_final_inspection(&mut preview, &fresh, &profile, &initial).unwrap());
        assert!(preview
            .manual_review
            .iter()
            .any(|wall| wall == "captcha present"));
        assert!(preview
            .manual_review
            .iter()
            .any(|wall| wall == "earlier wall"));
        merge_final_inspection(&mut preview, &fresh, &profile, &initial).unwrap();
        assert_eq!(
            preview
                .manual_review
                .iter()
                .filter(|wall| *wall == "captcha present")
                .count(),
            1
        );
        fresh.schema.multi_step = true;
        fresh.schema.fields.push(FormField {
            context: Default::default(),
            selector: "#first".into(),
            label: "First name".into(),
            field_type: FormFieldType::Text,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: Some("given-name".into()),
        });
        assert!(merge_final_inspection(&mut preview, &fresh, &profile, &initial).unwrap());
        assert_eq!(preview.schema, fresh.schema);
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Required field needs review: First name"));
        assert!(!preview.manual_review.iter().any(|reason| reason
            .contains("only exact labels or standard autocomplete hints are suggested")));
        assert!(preview
            .manual_review
            .iter()
            .any(|wall| wall == form_preview::CHANGED_INFORMATIONAL_PREVIEW));
        assert!(preview
            .manual_review
            .iter()
            .any(|wall| wall.contains("added 1, removed 0, modified 0")
                && wall.contains("step structure changed")));
        let mut altered = fresh.schema.clone();
        altered.fields[0].label = "Confidential example".into();
        let detail = schema_change_summary(&fresh.schema, &altered);
        assert!(detail.contains("added 0, removed 0, modified 1"));
        assert!(!detail.contains("Confidential example"));
        assert!(preview
            .manual_review
            .iter()
            .any(|wall| wall == "earlier wall"));
        assert!(!form_preview::same_reviewable_walls(&preview, &[]));
        fresh.schema = preview.schema.clone();
        fresh.origin = "https://other.invalid".into();
        assert!(merge_final_inspection(&mut preview, &fresh, &profile, &initial).is_err());
    }

    #[test]
    fn lesson_selection_uses_live_non_sensitive_control_types() {
        use waypoint_applications::form_mapping::{FormField, FormFieldType as Field, FormSchema};
        use waypoint_workspace::form_experience::{
            Control, Experience, Observation, Outcome, Response, Stage,
        };
        let make = |control| ExperienceMatch {
            id: format!("{control:?}"),
            revision: 1,
            same_platform: false,
            experience: Experience {
                version: 1,
                reviewed: true,
                enabled: true,
                observed_at: 1,
                platform: None,
                stage: Stage::EnterInformation,
                control,
                observation: Observation::AmbiguousLabel,
                response: Response::InspectContext,
                outcome: Outcome::Unknown,
                note: None,
                use_note_in_model: false,
            },
        };
        let experiences = vec![
            make(Control::Text),
            make(Control::Choice),
            make(Control::Upload),
        ];
        let mut schema = FormSchema {
            origin: "https://example.invalid".into(),
            fields: vec![],
            multi_step: false,
            steps: 1,
        };
        assert!(relevant_experiences(&schema, &experiences).is_empty());
        let field = |field_type, sensitive| FormField {
            context: Default::default(),
            selector: "#fixture".into(),
            label: "Fixture".into(),
            field_type,
            required: false,
            sensitive,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        schema.fields.push(field(Field::Email, false));
        schema.fields.push(field(Field::Checkbox, true));
        assert_eq!(
            relevant_experiences(&schema, &experiences)
                .iter()
                .map(|x| x.experience.control)
                .collect::<Vec<_>>(),
            vec![Control::Text]
        );
        let mut review = make(Control::Text);
        review.id = "review".into();
        review.experience.stage = Stage::Review;
        let with_review = vec![experiences[0].clone(), review.clone()];
        assert_eq!(
            relevant_experiences(&schema, &with_review)[0]
                .experience
                .stage,
            Stage::EnterInformation
        );
        let fallback = relevant_experiences(&schema, std::slice::from_ref(&review));
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].experience.stage, Stage::Review);
        review.experience.reviewed = false;
        assert!(relevant_experiences(&schema, &[review]).is_empty());
        schema.fields[1].sensitive = false;
        assert_eq!(relevant_experiences(&schema, &experiences).len(), 2);
        schema.fields.clear();
        schema.fields.push(field(Field::File, false));
        assert!(relevant_experiences(&schema, &experiences).is_empty());
    }

    #[test]
    fn lesson_ranking_uses_observed_host_and_preserves_control_budgets() {
        use waypoint_applications::form_mapping::{FormField, FormFieldType as Field, FormSchema};
        use waypoint_workspace::form_experience::{
            Control, Experience, Observation, Outcome, Platform, Response, Stage,
        };
        assert_eq!(
            observed_platform("https://jobs.lever.co"),
            Some(Platform::Lever)
        );
        assert_eq!(
            observed_platform("https://jobs.lever.co.attacker.invalid"),
            None
        );
        assert_eq!(observed_platform("http://jobs.lever.co"), None);
        assert_eq!(observed_platform("https://jobs.lever.co:8443"), None);
        assert_eq!(
            observed_platform("https://jobs.lever.co:443"),
            Some(Platform::Lever)
        );
        assert_eq!(
            observed_platform("https://apply.workable.com"),
            Some(Platform::Workable)
        );
        assert_eq!(
            observed_platform("https://apply.workable.com.attacker.invalid"),
            None
        );
        let field = |field_type| FormField {
            context: Default::default(),
            selector: "#fixture".into(),
            label: "Fixture".into(),
            field_type,
            required: false,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        let schema = FormSchema {
            origin: "https://jobs.lever.co".into(),
            fields: vec![field(Field::Text), field(Field::Checkbox)],
            multi_step: false,
            steps: 1,
        };
        let item = |id: usize, control, platform, observed_at| ExperienceMatch {
            id: format!("{id:032x}"),
            revision: 1,
            same_platform: false,
            experience: Experience {
                version: 1,
                reviewed: true,
                enabled: true,
                observed_at,
                platform: Some(platform),
                stage: Stage::EnterInformation,
                control,
                observation: Observation::AmbiguousLabel,
                response: Response::InspectContext,
                outcome: Outcome::Unknown,
                note: None,
                use_note_in_model: false,
            },
        };
        let mut items: Vec<_> = (0..6)
            .map(|i| {
                let mut entry = item(i, Control::Text, Platform::Greenhouse, 100 + i as i64);
                entry.experience.observation = match i % 5 {
                    0 => Observation::AmbiguousLabel,
                    1 => Observation::ValueChanged,
                    2 => Observation::ValidationError,
                    3 => Observation::HiddenControl,
                    _ => Observation::UnexpectedNavigation,
                };
                entry
            })
            .collect();
        items.push(item(6, Control::Text, Platform::Lever, 1));
        items.push(item(7, Control::Choice, Platform::Lever, 1));
        let selected = relevant_experiences(&schema, &items);
        assert_eq!(selected.len(), 6);
        assert_eq!(selected[0].experience.platform, Some(Platform::Lever));
        assert_eq!(
            selected
                .iter()
                .filter(|value| value.experience.control == Control::Text)
                .count(),
            5
        );
        assert_eq!(
            selected
                .iter()
                .filter(|value| value.experience.control == Control::Choice)
                .count(),
            1
        );
        let mut unrelated = schema.clone();
        unrelated.origin = "https://example.invalid".into();
        assert!(relevant_experiences(&unrelated, &items)
            .iter()
            .all(|value| !value.same_platform));
        let mut alternate_port = schema.clone();
        alternate_port.origin = "https://jobs.lever.co:8443".into();
        let selected = relevant_experiences(&alternate_port, &items);
        assert!(!selected.is_empty());
        assert!(selected.iter().all(|value| !value.same_platform));
        let mut embedded = schema.clone();
        embedded.fields[0].selector = "waypoint-frame:12:34:input[name=given]".into();
        let mixed = relevant_experiences(&embedded, &items);
        assert!(mixed
            .iter()
            .filter(|value| value.experience.control == Control::Text)
            .all(|value| !value.same_platform));
        assert!(mixed
            .iter()
            .any(|value| value.experience.control == Control::Choice && value.same_platform));
        embedded.fields[0].selector =
            "waypoint-shadow:7:8:waypoint-frame:12:34:input[name=given]".into();
        assert!(relevant_experiences(&embedded, &items)
            .iter()
            .filter(|value| value.experience.control == Control::Text)
            .all(|value| !value.same_platform));
        embedded.fields[0].selector = "waypoint-shadow:7:8:input[name=given]".into();
        assert!(relevant_experiences(&embedded, &items)
            .iter()
            .any(|value| value.same_platform));
        embedded.fields[1].selector = "waypoint-frame:12:34:input[type=checkbox]".into();
        let mixed = relevant_experiences(&embedded, &items);
        assert!(mixed
            .iter()
            .any(|value| value.experience.control == Control::Text && value.same_platform));
        assert!(mixed
            .iter()
            .filter(|value| value.experience.control == Control::Choice)
            .all(|value| !value.same_platform));
        let mut workable_schema = schema.clone();
        workable_schema.origin = "https://apply.workable.com".into();
        let mut workable_lesson = item(8, Control::Text, Platform::Workable, 1);
        workable_lesson.experience.observation = Observation::ValidationError;
        items.push(workable_lesson);
        let workable_selected = relevant_experiences(&workable_schema, &items);
        assert_eq!(
            workable_selected[0].experience.platform,
            Some(Platform::Workable)
        );
        assert!(workable_selected[0].same_platform);
        let mut full: Vec<_> = (0..500)
            .map(|i| {
                let mut entry = item(
                    i,
                    if i < 250 {
                        Control::Text
                    } else {
                        Control::Choice
                    },
                    Platform::Greenhouse,
                    i as i64 + 1,
                );
                entry.experience.observation = match i % 5 {
                    0 => Observation::AmbiguousLabel,
                    1 => Observation::ValueChanged,
                    2 => Observation::ValidationError,
                    3 => Observation::HiddenControl,
                    _ => Observation::UnexpectedNavigation,
                };
                entry
            })
            .collect();
        full[0].experience.platform = Some(Platform::Lever);
        full[250].experience.platform = Some(Platform::Lever);
        let selected = relevant_experiences(&schema, &full);
        assert_eq!(selected.len(), 10);
        assert!(selected[0].same_platform && selected[5].same_platform);
        full[0].experience.observed_at = 0;
        let selected = relevant_experiences(&schema, &full);
        assert!(selected.iter().all(|item| item.experience.observed_at > 0));
        let mut reports: Vec<_> = (0..7)
            .map(|i| item(i, Control::Text, Platform::Lever, i as i64 + 1))
            .collect();
        reports[0].experience.outcome = Outcome::DidNotHelp;
        reports[1].experience.outcome = Outcome::Helped;
        for (index, report) in reports.iter_mut().enumerate().skip(2) {
            report.experience.observation = match index {
                2 => Observation::ValueChanged,
                3 => Observation::ValidationError,
                4 => Observation::HiddenControl,
                5 => Observation::UnexpectedNavigation,
                _ => Observation::AmbiguousLabel,
            };
            report.experience.response = Response::StopAndReview;
        }
        let selected = relevant_experiences(&schema, &reports);
        assert!(selected
            .iter()
            .any(|item| item.experience.outcome == Outcome::Helped));
        assert!(selected
            .iter()
            .any(|item| item.experience.outcome == Outcome::DidNotHelp));
        let mut private_duplicates: Vec<_> = (0..7)
            .map(|i| {
                let mut entry = item(
                    i,
                    Control::Text,
                    if i % 2 == 0 {
                        Platform::Ashby
                    } else {
                        Platform::Greenhouse
                    },
                    100 + i as i64,
                );
                entry.experience.note = Some(format!("private context {i}"));
                entry
            })
            .collect();
        for i in 7..9 {
            let mut entry = item(i, Control::Text, Platform::Ashby, i as i64);
            entry.experience.note = Some(format!("permitted context {i}"));
            entry.experience.use_note_in_model = true;
            private_duplicates.push(entry);
        }
        let selected = relevant_experiences(&schema, &private_duplicates);
        assert_eq!(selected.len(), 3);
        assert_eq!(
            selected
                .iter()
                .filter(|item| item.experience.use_note_in_model)
                .count(),
            2
        );
        assert!(selected
            .iter()
            .any(|item| item.experience.note.as_deref() == Some("private context 6")));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "loads a local model after the resource gate using fictional fields"]
    fn local_model_maps_embedded_fields_with_unestablished_lesson_platform() {
        use waypoint_applications::form_mapping::{
            FormField, FormFieldType, FormSchema, PacketValue,
        };
        use waypoint_workspace::form_experience::{
            Control, Experience, ExperienceMatch, Observation, Outcome, Platform, Response, Stage,
        };
        crate::experience_inference::tests::with_resource_gated_model(|| {
            let field = |selector: &str, label: &str, kind| FormField {
                context: Default::default(),
                selector: selector.into(),
                label: label.into(),
                field_type: kind,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: None,
            };
            let schema = FormSchema {
                origin: "https://jobs.lever.co".into(),
                fields: vec![
                    field("#given", "Your given name", FormFieldType::Text),
                    field(
                        "waypoint-frame:12:34:input[name=email]",
                        "Email address",
                        FormFieldType::Email,
                    ),
                    field(
                        "#country",
                        "Country",
                        FormFieldType::Select {
                            options: vec!["Germany".into(), "France".into()],
                        },
                    ),
                ],
                multi_step: false,
                steps: 1,
            };
            let lesson = ExperienceMatch {
                id: "00000000000000000000000000000001".into(),
                revision: 1,
                same_platform: false,
                experience: Experience {
                    version: 1,
                    reviewed: true,
                    enabled: true,
                    observed_at: 1,
                    platform: Some(Platform::Lever),
                    stage: Stage::EnterInformation,
                    control: Control::Text,
                    observation: Observation::AmbiguousLabel,
                    response: Response::InspectContext,
                    outcome: Outcome::Unknown,
                    note: None,
                    use_note_in_model: false,
                },
            };
            let mut choice_lesson = lesson.clone();
            choice_lesson.id = "00000000000000000000000000000002".into();
            choice_lesson.experience.control = Control::Choice;
            let selected = relevant_experiences(&schema, &[lesson, choice_lesson]);
            assert_eq!(selected.len(), 2);
            assert!(!selected[0].same_platform);
            assert!(selected[1].same_platform);
            let model = crate::resident_model().unwrap().unwrap();
            let llm = waypoint_inference::OllamaInference::new("http://127.0.0.1:11434", &model)
                .unwrap()
                .with_resident_context();
            let mut llm = crate::resident_inference::ResidentInference::new(
                llm,
                model,
                crate::resident_model_identity,
            );
            let mut experienced =
                crate::experience_inference::ExperienceInference::new(&mut llm, &selected);
            let (mappings, _, _) = crate::suggestions::suggest_with_review(
                &mut experienced,
                &schema,
                &serde_json::json!({"first_name":"Avery","email":"avery@example.invalid","country":"Germany"}),
            )
            .unwrap();
            assert!(experienced.attempted_with_hints());
            assert!(mappings
                .iter()
                .any(|m| m.field_selector == "#given"
                    && m.value == PacketValue::Text("Avery".into())));
            assert!(mappings.iter().any(|m| m.field_selector
                == "waypoint-frame:12:34:input[name=email]"
                && m.value == PacketValue::Text("avery@example.invalid".into())));
            assert!(mappings.iter().any(|m| m.field_selector == "#country"
                && m.value == PacketValue::Text("Germany".into())));
        });
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "loads a local model after the resource gate using fictional fields"]
    fn local_model_handles_lessons_on_unestablished_port() {
        use waypoint_applications::form_mapping::{
            FormField, FormFieldType, FormSchema, PacketValue,
        };
        use waypoint_workspace::form_experience::{
            Control, Experience, ExperienceMatch, Observation, Outcome, Platform, Response, Stage,
        };
        crate::experience_inference::tests::with_resource_gated_model(|| {
            let schema = FormSchema {
                origin: "https://jobs.lever.co:8443".into(),
                fields: vec![FormField {
                    context: Default::default(),
                    selector: "#email".into(),
                    label: "Your email address".into(),
                    field_type: FormFieldType::Email,
                    required: true,
                    sensitive: false,
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: None,
                }],
                multi_step: false,
                steps: 1,
            };
            let lesson = ExperienceMatch {
                id: "00000000000000000000000000000001".into(),
                revision: 1,
                same_platform: false,
                experience: Experience {
                    version: 1,
                    reviewed: true,
                    enabled: true,
                    observed_at: 1,
                    platform: Some(Platform::Lever),
                    stage: Stage::EnterInformation,
                    control: Control::Text,
                    observation: Observation::AmbiguousLabel,
                    response: Response::InspectContext,
                    outcome: Outcome::Unknown,
                    note: None,
                    use_note_in_model: false,
                },
            };
            let selected = relevant_experiences(&schema, &[lesson]);
            assert_eq!(selected.len(), 1);
            assert!(!selected[0].same_platform);
            let name = crate::resident_model().unwrap().unwrap();
            let llm = waypoint_inference::OllamaInference::new("http://127.0.0.1:11434", &name)
                .unwrap()
                .with_resident_context();
            let mut llm = crate::resident_inference::ResidentInference::new(
                llm,
                name,
                crate::resident_model_identity,
            );
            let mut experienced =
                crate::experience_inference::ExperienceInference::new(&mut llm, &selected);
            let (mappings, _, _) = crate::suggestions::suggest_with_review(
                &mut experienced,
                &schema,
                &serde_json::json!({"email":"fictional@example.invalid"}),
            )
            .unwrap();
            assert!(experienced.attempted_with_hints());
            assert!(mappings
                .iter()
                .any(|mapping| mapping.field_selector == "#email"
                    && mapping.value == PacketValue::Text("fictional@example.invalid".into())));
        });
    }

    #[cfg(all(windows, feature = "sqlcipher"))]
    #[test]
    #[ignore = "starts a fictional local browser and needs a preloaded local model and resource preflight"]
    fn live_inspection_worker_with_reviewed_note() {
        use waypoint_workspace::form_experience::{
            Control, Experience, Observation, Outcome, Response, Stage,
        };
        let _guard = TEST_LOCK.lock().unwrap();
        let model = crate::resident_model()
            .unwrap()
            .expect("eligible resident model");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-ambiguous-contact.html");
        let url = url::Url::from_file_path(path).unwrap().to_string();
        let id = "00000000000000000000000000000001";
        let dir = tempfile::tempdir().unwrap();
        let workspace = waypoint_workspace::Workspace::open_encrypted(dir.path()).unwrap();
        let experience = Experience {
            version: 1,
            reviewed: true,
            enabled: true,
            observed_at: 1,
            platform: None,
            stage: Stage::EnterInformation,
            control: Control::Text,
            observation: Observation::AmbiguousLabel,
            response: Response::InspectContext,
            outcome: Outcome::Helped,
            note: Some("Review contact questions that do not name a specific channel".into()),
            use_note_in_model: true,
        };
        assert_eq!(
            workspace.save_form_experience(id, 0, &experience).unwrap(),
            1
        );
        let experiences = workspace
            .related_form_experiences(Stage::EnterInformation, Control::Text, None)
            .unwrap();
        assert_eq!(experiences.len(), 1);
        assert_eq!(experiences[0].experience.note, experience.note);
        start(
            "fixture-note-inspection".into(),
            JobIdentityId::new("fixture-job").unwrap(),
            url,
            serde_json::json!({"email":"alex@example.invalid"}),
            Ok(Some(model)),
            false,
            (0, experiences),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        loop {
            if let Some(done) = poll("fixture-note-inspection").unwrap() {
                assert_eq!(done.experience_revisions, vec![(id.to_owned(), 1)]);
                let (driver, preview) = done.result.unwrap();
                println!(
                    "fictional note inspection warnings: {:?}, mappings: {:?}",
                    preview.manual_review, preview.suggestions
                );
                assert!(preview.manual_review.iter().any(
                    |reason| reason.contains("model mapping request included reviewed lessons")
                ));
                assert!(preview.manual_review.iter().any(|reason| reason.contains(
                    "opted-in note inclusions prepared: 1; omitted by the context budget: 0"
                )));
                assert!(!preview
                    .manual_review
                    .iter()
                    .any(|reason| reason
                        .contains("only exact labels or standard autocomplete hints")));
                assert!(preview
                    .suggestions
                    .iter()
                    .any(|m| m.field_selector == "#email"));
                assert!(!preview
                    .suggestions
                    .iter()
                    .any(|m| m.field_selector == "#contact" || m.field_selector == "#reach"));
                assert!(driver
                    .trace
                    .iter()
                    .all(|entry| !entry.contains("submitted")));
                assert!(workspace.revoke_form_experience(id, 1).unwrap());
                assert!(workspace
                    .related_form_experiences(Stage::EnterInformation, Control::Text, None)
                    .unwrap()
                    .is_empty());
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "inspection did not finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    #[cfg(windows)]
    #[test]
    fn new_experience_can_be_saved_during_inspection_but_not_revoked() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut ws = waypoint_workspace::Workspace::open(dir.path()).unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "fixture-pending".into(),
            delivery: Arc::new(Delivery::default()),
            job_id: JobIdentityId::new("fixture-job").unwrap(),
            pending_revision: 0,
            url: "https://example.invalid/job".into(),
            route_binding: None,
            profile_digest: Sha256Digest::of("fixture"),
            visible: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            phase: Arc::new(AtomicU8::new(1)),
            worker: None,
        });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut request = |path: &str, body: serde_json::Value| {
            let body = body.to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let served = crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port);
            if served.is_err() {
                return (served, serde_json::Value::Null);
            }
            drop(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            (
                served,
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap(),
            )
        };
        let (saved, value) = request(
            "/api/form-experiences/save",
            serde_json::json!({"confirmed":true,"experience":{"stage":"enter_information","control":"text","platform":null,"observation":"value_changed","response":"verify_value_again","outcome":"unknown"}}),
        );
        assert!(saved.is_ok());
        let (blocked, _) = request(
            "/api/form-experiences/revoke",
            serde_json::json!({"confirmed":true,"id":value["id"],"revision":value["revision"]}),
        );
        assert!(blocked
            .unwrap_err()
            .contains("Close the active form review"));
        let (blocked, _) = request(
            "/api/form-experiences/set-enabled",
            serde_json::json!({"confirmed":true,"id":value["id"],"revision":value["revision"],"enabled":false}),
        );
        assert!(blocked
            .unwrap_err()
            .contains("Close the active form review"));
        *TASK.lock().unwrap() = None;
        let (removed, _) = request(
            "/api/form-experiences/revoke",
            serde_json::json!({"confirmed":true,"id":value["id"],"revision":value["revision"]}),
        );
        assert!(removed.is_ok());
    }

    #[test]
    fn pending_inspection_survives_reopen_and_preserves_other_reasons() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let dir = tempfile::tempdir_in(base).unwrap();
        let (job, revision) = {
            let mut ws = waypoint_workspace::Workspace::open(dir.path()).unwrap();
            let added = crate::manual_job::add(&mut ws, &serde_json::json!({"url":"https://example.org/inspection-fixture","title":"Role","employer":"Fixture"}), 1).unwrap();
            let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
            let revision = begin_pending(&ws, &job, "inspection-task", 2).unwrap();
            ws.mark_manual_review(&job, "Another review issue", 3)
                .unwrap();
            (job, revision)
        };
        let ws = waypoint_workspace::Workspace::open(dir.path()).unwrap();
        assert!(ws
            .manual_review_reasons(&job)
            .unwrap()
            .iter()
            .any(|entry| entry.reason == pending_reason("inspection-task")));
        assert!(!finish_pending(&ws, &job, "inspection-task", revision + 1).unwrap());
        assert!(finish_pending(&ws, &job, "inspection-task", revision).unwrap());
        let reasons = ws.manual_review_reasons(&job).unwrap();
        assert_eq!(reasons.len(), 1);
        assert_eq!(reasons[0].reason, "Another review issue");
    }

    #[test]
    fn inspection_failure_survives_review_flag_error() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let _guard = TEST_LOCK.lock().unwrap();
        let posting = serde_json::json!({"url":"https://example.org/temporary","title":"Engineer","employer":"Fixture"});
        let mut source = waypoint_workspace::Workspace::in_memory().unwrap();
        let added = crate::manual_job::add(&mut source, &posting, 1).unwrap();
        let job_id = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "fixture-write-error".into(),
            delivery: Arc::new(Delivery::default()),
            job_id: job_id.clone(),
            pending_revision: 0,
            url: "https://example.org/temporary".into(),
            route_binding: None,
            profile_digest: Sha256Digest::of("fixture"),
            visible: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            phase: Arc::new(AtomicU8::new(1)),
            worker: None,
        });
        assert_eq!(
            pending().unwrap(),
            Some(("fixture-write-error".into(), job_id.as_str().into()))
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let body = serde_json::json!({"task_id":"fixture-write-error"}).to_string();
        let make_client = || {
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST /api/form/inspect-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            client
        };
        let _first_client = make_client();
        let (mut server, _) = listener.accept().unwrap();
        assert!(crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).is_err());
        assert!(busy());
        assert!(poll("fixture-write-error")
            .unwrap()
            .unwrap()
            .result
            .is_err());
        assert_eq!(
            crate::manual_job::add(&mut ws, &posting, 1).unwrap()["id"],
            job_id.as_str()
        );
        let mut client = make_client();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let result: serde_json::Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result["status"], "failed");
        assert_eq!(ws.manual_reviews().unwrap().len(), 1);
        assert!(!busy());
    }

    #[test]
    fn disconnected_worker_keeps_job_context_for_manual_review() {
        let _guard = TEST_LOCK.lock().unwrap();
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        #[cfg(all(windows, feature = "sqlcipher"))]
        let dir = tempfile::tempdir_in(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        )
        .unwrap();
        #[cfg(all(windows, feature = "sqlcipher"))]
        let mut ws = waypoint_workspace::Workspace::open_encrypted(dir.path()).unwrap();
        #[cfg(not(all(windows, feature = "sqlcipher")))]
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let added = crate::manual_job::add(
            &mut ws,
            &serde_json::json!({
                "url":"https://example.org/job", "title":"Engineer", "employer":"Fixture", "description":"Fictional role description"
            }),
            1,
        )
        .unwrap();
        let job_id = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let pending_revision = begin_pending(&ws, &job_id, "fictional-task", 2).unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "fictional-task".into(),
            delivery: Arc::new(Delivery::default()),
            job_id: job_id.clone(),
            pending_revision,
            url: "https://example.org/job".into(),
            route_binding: None,
            profile_digest: Sha256Digest::of("fictional-profile"),
            visible: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            phase: Arc::new(AtomicU8::new(1)),
            worker: None,
        });
        assert!(crate::active_form_review_reasons(&job_id, &None)
            .unwrap()
            .contains(&pending_reason("fictional-task")));
        assert!(poll("fictional-task").unwrap().unwrap().result.is_err());
        assert!(poll("fictional-task").unwrap().unwrap().result.is_err());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = serde_json::json!({"task_id":"fictional-task"}).to_string();
        write!(client, "POST /api/form/inspect-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let result: serde_json::Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result["status"], "failed");
        let reviews = ws.manual_reviews().unwrap();
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].job_id, job_id.as_str());
        assert!(reviews[0]
            .reason
            .contains("Form inspection stopped unexpectedly"));
        let revision = ws.manual_review_reasons(&job_id).unwrap()[0].revision;
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(client, "POST /api/form/inspect-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let repeated: serde_json::Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(repeated, result);
        assert_eq!(
            ws.manual_review_reasons(&job_id).unwrap()[0].revision,
            revision
        );
        #[cfg(all(windows, feature = "sqlcipher"))]
        {
            let records: Vec<_> = std::fs::read_dir(dir.path().join("application-records"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(records.len(), 1);
            let record = &records[0];
            let original: serde_json::Value =
                serde_json::from_slice(&std::fs::read(record.join("original-job.json")).unwrap())
                    .unwrap();
            assert_eq!(original["description"], "Fictional role description");
            assert_eq!(original["source_url"], "https://example.org/job");
            let attempt: serde_json::Value =
                serde_json::from_slice(&std::fs::read(record.join("attempt.json")).unwrap())
                    .unwrap();
            assert_eq!(
                attempt["status"], "manual_review",
                "inspection response: {result}"
            );
            let events = std::fs::read_to_string(record.join("events.jsonl")).unwrap();
            let inspections: Vec<serde_json::Value> = events
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .filter(|event: &serde_json::Value| event["type"] == "page_inspected")
                .collect();
            assert_eq!(inspections.len(), 1);
            assert_eq!(inspections[0]["screenshot_available"], false);
            assert!(inspections[0]["manual_review"]
                .as_array()
                .unwrap()
                .iter()
                .any(|reason| reason
                    .as_str()
                    .is_some_and(|reason| reason.contains("stopped unexpectedly"))));
        }
        assert!(!busy());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit fictional fixture, contained headless browser and owned native model"]
    fn native_mapping_reviews_repeated_labels_without_entering_values() {
        use std::path::PathBuf;
        use waypoint_applications::form_mapping::{BrowserCommand, PacketValue};

        let path = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_MAPPING_FIXTURE").unwrap())
            .canonicalize()
            .unwrap();
        let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(path.starts_with(&target) && path.metadata().unwrap().len() <= 128 * 1024);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_NATIVE_MAPPING_FIXTURE_SHA256").unwrap()
        );
        let config: waypoint_browser::rehearsal::RehearsalConfig =
            serde_json::from_slice(&bytes).unwrap();
        assert_eq!(config.schema, 1);
        assert!(config.replay_manifest.is_none() && config.attachments.is_none());
        assert!(config
            .content_root
            .canonicalize()
            .unwrap()
            .starts_with(&target));
        let python = crate::pdf_extract::configured_python().unwrap();
        let (mut driver, ready) = waypoint_browser::CdpDriver::launch_rehearsal(&python, config)
            .expect("isolated browser");
        assert!(
            ready.appcontainer && ready.capabilities == 0 && ready.entry_url.starts_with("file:")
        );
        let opened = driver.open(&ready.entry_url).expect("fictional form");
        assert!(opened.walls.is_empty(), "{:?}", opened.walls);
        assert_eq!(opened.schema.fields.len(), 4);
        let profile = serde_json::json!({"first_name":"Avery","email":"avery@example.invalid"});
        let flag = Arc::new(AtomicBool::new(false));
        let mut blocked = opened.clone();
        blocked
            .walls
            .push("login required (page asks for a password)".into());
        let blocked = prepare_mapping(ModelSource::Native(None), blocked, &profile, &[], &flag)
            .expect("blocked form stays reviewable");
        assert!(blocked.inference.is_none() && blocked.preview.suggestions.is_empty());
        flag.store(true, Ordering::Release);
        let stopped = prepare_mapping(
            ModelSource::Native(None),
            opened.clone(),
            &profile,
            &[],
            &flag,
        );
        assert!(matches!(stopped, Err(error) if error == "Form inspection was stopped"));
        flag.store(false, Ordering::Release);
        let mapping = prepare_mapping(
            ModelSource::Native(None),
            opened.clone(),
            &profile,
            &[],
            &flag,
        )
        .expect("native mapping outcome");
        println!("Native mapping receipt {:?}", mapping.inference);
        let evidence = mapping.inference.as_ref().expect("owned model receipt");
        assert_eq!(evidence["engine"], "llama.cpp");
        assert_eq!(evidence["context_tokens"], 65_536);
        assert_eq!(evidence["reasoning_effort"], "xhigh");
        assert_eq!(evidence["stopped"], true);
        assert!(evidence["verified_completions"].as_u64().unwrap() > 0);
        let inputs = &mapping.preview.schema.fields;
        let expected = [
            ("#applicant-name", PacketValue::Text("Avery".into())),
            (
                "#applicant-email",
                PacketValue::Text("avery@example.invalid".into()),
            ),
        ];
        for (selector, value) in &expected {
            assert!(inputs.iter().any(|field| field.selector == *selector));
            assert!(
                mapping.preview.suggestions.iter().any(|suggestion| {
                    suggestion.field_selector == *selector && suggestion.value == *value
                }),
                "missing {selector}: {:?}",
                mapping.preview.manual_review
            );
        }
        assert_eq!(mapping.preview.suggestions.len(), expected.len());
        let fresh = driver.inspect_current().unwrap();
        assert_eq!(
            opened.schema.schema_hash_input(),
            fresh.schema.schema_hash_input()
        );
        assert_eq!(opened.walls, fresh.walls);
        for field in &fresh.schema.fields {
            assert!(driver
                .text_value_snapshot(&field.selector)
                .unwrap()
                .value
                .is_empty());
        }
        assert!(driver.trace.iter().all(|event| {
            !["typed", "selected", "clicked", "attached", "submitted"]
                .iter()
                .any(|operation| event.contains(operation))
        }));
        driver.execute(&BrowserCommand::Close).unwrap();
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit private saved-page fixture and isolated browser; no model or external traffic"]
    fn inspection_handoff_expires_and_records_manual_review() {
        use std::path::PathBuf;

        #[derive(serde::Deserialize)]
        struct Fixture {
            python: PathBuf,
            config: waypoint_browser::rehearsal::RehearsalConfig,
            url: String,
        }
        struct Drain;
        impl Drop for Drain {
            fn drop(&mut self) {
                let _ = shutdown();
            }
        }

        let _guard = TEST_LOCK.lock().unwrap();
        let _drain = Drain;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let path = PathBuf::from(
            std::env::var_os("WAYPOINT_INSPECTION_HANDOFF_FIXTURE").expect("private fixture"),
        )
        .canonicalize()
        .unwrap();
        assert!(path.starts_with(&root));
        assert!(path.metadata().unwrap().len() <= 128 * 1024);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_INSPECTION_HANDOFF_FIXTURE_SHA256").unwrap()
        );
        let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(fixture.config.schema, 2);
        assert!(fixture.config.replay_manifest.is_some() && fixture.config.attachments.is_none());
        assert!(fixture
            .config
            .content_root
            .canonicalize()
            .unwrap()
            .starts_with(&root));
        let workspace = tempfile::tempdir_in(path.parent().unwrap()).unwrap();
        let mut ws = waypoint_workspace::Workspace::open(workspace.path()).unwrap();
        let mut observations = Vec::new();

        for case in ["collected", "stopped", "expired"] {
            let url = format!("https://fictional-handoff.invalid/{case}");
            let job = crate::manual_job::add(
                &mut ws,
                &serde_json::json!({
                    "url":url, "title":format!("Archive assistant {case}"),
                    "employer":"Fictional records office", "description":"Fictional position."
                }),
                1,
            )
            .unwrap();
            let job_id = JobIdentityId::new(job["id"].as_str().unwrap()).unwrap();
            let task_id = format!("fictional-inspection-{case}");
            let pending_revision = begin_pending(&ws, &job_id, &task_id, 2).unwrap();
            let (mut driver, ready) = waypoint_browser::CdpDriver::launch_rehearsal(
                &fixture.python,
                fixture.config.clone(),
            )
            .unwrap();
            assert!(
                ready.appcontainer && ready.capabilities == 0 && ready.entry_url == fixture.url
            );
            let form = driver.open(&fixture.url).unwrap();
            let replay = driver.rehearsal_replay_report().unwrap();
            assert_eq!(replay["external_delivery"], "not_performed_by_replay");
            assert_eq!(replay["blocked"], 0);
            let identity = processkit::process_info(ready.pid).unwrap().unwrap();
            let start = identity.start_time();
            assert!(start.is_some());
            assert!(processkit::process_is_alive(ready.pid, start).unwrap());
            let preview =
                form_preview::suggest_without_model(form, &serde_json::json!({}), "Fixture")
                    .unwrap();
            let delivery = Arc::new(Delivery::default());
            let cancelled = Arc::new(AtomicBool::new(false));
            let profile_digest = Sha256Digest::of("fixture-profile");
            let worker = {
                let delivery = delivery.clone();
                let cancelled = cancelled.clone();
                let result = Finished {
                    job_id: job_id.clone(),
                    pending_revision,
                    url: url.clone(),
                    route_binding: None,
                    profile_digest: profile_digest.clone(),
                    visible: false,
                    experience_revisions: vec![],
                    inference: None,
                    result: Ok((driver, preview)),
                };
                std::thread::spawn(move || {
                    delivery.finish(result, &cancelled, Duration::from_secs(2));
                })
            };
            *TASK.lock().unwrap() = Some(Task {
                id: task_id.clone(),
                delivery: delivery.clone(),
                job_id: job_id.clone(),
                pending_revision,
                url,
                route_binding: None,
                profile_digest,
                visible: false,
                cancelled,
                phase: Arc::new(AtomicU8::new(3)),
                worker: Some(worker),
            });
            let deadline = Instant::now() + Duration::from_secs(1);
            while !matches!(*delivery.state.lock().unwrap(), DeliveryState::Ready(..)) {
                assert!(
                    Instant::now() < deadline,
                    "Inspection never reached handoff"
                );
                std::thread::sleep(Duration::from_millis(5));
            }

            if case == "collected" {
                let (mut browser, _) = poll(&task_id).unwrap().unwrap().result.unwrap();
                assert!(processkit::process_is_alive(ready.pid, start).unwrap());
                assert_eq!(browser.current_url().unwrap(), fixture.url);
                browser.execute(&BrowserCommand::Close).unwrap();
                assert!(finish_pending(&ws, &job_id, &task_id, pending_revision).unwrap());
            } else {
                assert!(pending_failure().unwrap().is_none());
                if case == "stopped" {
                    assert_eq!(cancel(&task_id).unwrap()["status"], "stopping");
                }
                let deadline = Instant::now() + Duration::from_secs(15);
                while pending_failure().unwrap().is_none() {
                    assert!(Instant::now() < deadline, "Inspection cleanup timed out");
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(!processkit::process_is_alive(ready.pid, start).unwrap());
                crate::collect_pending_inspection_failure(&ws).unwrap();
                let expected = if case == "stopped" {
                    "was stopped"
                } else {
                    "expired"
                };
                let late = completed_failure(&task_id).unwrap().unwrap();
                assert!(late.contains(expected), "{late}");
                assert!(!late.contains("cleanup was not confirmed"), "{late}");
                assert_eq!(cancel(&task_id).unwrap()["status"], "finished");
                let reasons = ws.manual_review_reasons(&job_id).unwrap();
                assert!(reasons.iter().any(|entry| entry.reason.contains(expected)));
                assert!(!reasons
                    .iter()
                    .any(|entry| entry.reason == pending_reason(&task_id)));
                let records = std::fs::read_dir(workspace.path().join("application-records"))
                    .unwrap()
                    .count();
                assert_eq!(records, if case == "stopped" { 1 } else { 2 });
            }
            assert!(!busy());
            assert!(!processkit::process_is_alive(ready.pid, start).unwrap());
            assert!(!ready.content_root.exists());
            observations.push(serde_json::json!({
                "case":case, "browser_pid":ready.pid, "creation_token":start,
                "browser_exited":true, "profile_removed":true,
                "external_delivery":replay["external_delivery"],
            }));
        }
        let output = path.with_file_name("inspection-handoff.private.json");
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(output)
            .unwrap();
        serde_json::to_writer_pretty(file, &observations).unwrap();
    }

    #[test]
    #[ignore = "starts a local browser while holding the model lease"]
    fn busy_model_does_not_block_form_inspection() {
        use waypoint_workspace::form_experience::{
            Control, Experience, Observation, Outcome, Response, Stage,
        };
        let _guard = TEST_LOCK.lock().unwrap();
        let _lease = crate::doc_suggest::lease().unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-preview.html");
        let url = url::Url::from_file_path(path).unwrap().to_string();
        let lesson = ExperienceMatch {
            id: "fictional-lesson".into(),
            revision: 1,
            same_platform: false,
            experience: Experience {
                version: 1,
                reviewed: true,
                enabled: true,
                observed_at: 1,
                platform: None,
                stage: Stage::EnterInformation,
                control: Control::Text,
                observation: Observation::AmbiguousLabel,
                response: Response::InspectContext,
                outcome: Outcome::Unknown,
                note: None,
                use_note_in_model: false,
            },
        };
        start(
            "busy-fixture".into(),
            JobIdentityId::new("fixture-job").unwrap(),
            url,
            serde_json::json!({"country":"Germany"}),
            Ok(Some("fictional-model".into())),
            false,
            (0, vec![lesson]),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(done) = poll("busy-fixture").unwrap() {
                assert!(done.experience_revisions.is_empty());
                let (_, preview) = done.result.unwrap();
                assert!(preview
                    .suggestions
                    .iter()
                    .any(|item| item.field_selector == "#country"));
                assert!(preview
                    .manual_review
                    .iter()
                    .any(|reason| reason.contains("already running")));
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    struct FakeDriver {
        current: String,
        links: Vec<String>,
        opened: Vec<String>,
        redirect: Option<String>,
        direct_upload: bool,
    }
    impl BrowserDriver for FakeDriver {
        fn open(&mut self, url: &str) -> Result<LiveForm, DriverError> {
            self.opened.push(url.into());
            self.current = self.redirect.take().unwrap_or_else(|| url.into());
            let fields = if self.direct_upload && !url.ends_with("/apply") {
                vec![FormField {
                    context: Default::default(),
                    selector: "#resume".into(),
                    label: "Resume".into(),
                    field_type: FormFieldType::File,
                    required: false,
                    sensitive: false,
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: None,
                }]
            } else if url.ends_with("/apply") || url.ends_with("/form") {
                vec![FormField {
                    context: Default::default(),
                    selector: "#name".into(),
                    label: if url.ends_with("/form") {
                        "First name"
                    } else {
                        "Name"
                    }
                    .into(),
                    field_type: FormFieldType::Text,
                    required: true,
                    sensitive: false,
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: None,
                }]
            } else {
                vec![]
            };
            Ok(LiveForm {
                independent_fields: None,
                origin: "https://jobs.example.org".into(),
                schema: FormSchema {
                    origin: "https://jobs.example.org".into(),
                    fields,
                    multi_step: false,
                    steps: 1,
                },
                walls: vec![],
            })
        }
        fn current_url(&mut self) -> Result<String, DriverError> {
            Ok(self.current.clone())
        }
        fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
            if self.links == ["fixture-link-inspection-error"] {
                Err(DriverError("fictional link read failure".into()))
            } else {
                Ok(self.links.clone())
            }
        }
        fn page_links(
            &mut self,
        ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
            Ok(self
                .links
                .iter()
                .map(|url| waypoint_applications::driver::PageLink {
                    url: url.clone(),
                    label: "Apply".into(),
                })
                .collect())
        }
        fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
            panic!("inspection must not execute field actions")
        }
        fn commit(&mut self) -> Result<SiteAck, DriverError> {
            panic!("inspection must not submit")
        }
    }

    struct RedirectedApplicationDriver(FakeDriver);
    impl BrowserDriver for RedirectedApplicationDriver {
        fn open(&mut self, url: &str) -> Result<LiveForm, DriverError> {
            let page = self.0.open(url)?;
            if self.0.opened.len() == 2 {
                self.0.current = "https://jobs.example.org/other-role?token=fictional".into();
            }
            Ok(page)
        }
        fn current_url(&mut self) -> Result<String, DriverError> {
            self.0.current_url()
        }
        fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
            self.0.application_links()
        }
        fn page_links(
            &mut self,
        ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
            self.0.page_links()
        }
        fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
            panic!("inspection must not fill")
        }
        fn commit(&mut self) -> Result<SiteAck, DriverError> {
            panic!("inspection must not submit")
        }
    }

    #[test]
    fn followed_application_redirect_warns_about_role_without_exposing_query() {
        let mut driver = RedirectedApplicationDriver(FakeDriver {
            current: String::new(),
            links: vec!["/role/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        });
        let (_, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        let warning = warning.expect("redirect must require review");
        assert!(warning.contains("verify the role"));
        assert!(!warning.contains("fictional"));
        assert_eq!(driver.0.opened.len(), 2);
    }

    #[test]
    #[ignore = "starts a local browser against a fictional HTTP redirect"]
    fn browser_redirect_destination_is_reported_for_review() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let finished = Arc::new(AtomicBool::new(false));
        let server_finished = finished.clone();
        let server = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while !server_finished.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                        let mut request = [0u8; 4096];
                        let count = stream.read(&mut request).unwrap_or(0);
                        let request = String::from_utf8_lossy(&request[..count]);
                        if request.starts_with("GET /role/apply ") {
                            let _ = stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: /other-role\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        } else {
                            let body = "<html><body><form><label>Name<input name='name'></label></form></body></html>";
                            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
        });
        let requested = url::Url::parse(&format!("{base}/role/apply")).unwrap();
        let mut browser = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let page = browser.open(requested.as_str()).unwrap();
        let reached = url::Url::parse(&browser.current_url().unwrap()).unwrap();
        let warning =
            crate::application_check::application_path_redirect_notice(&requested, &reached)
                .unwrap();
        assert!(warning.contains("verify the role"));
        assert_eq!(page.schema.fields.len(), 1);
        assert!(browser
            .trace
            .iter()
            .all(|entry| !entry.contains("typed") && !entry.contains("submitted")));
        drop(browser);
        finished.store(true, Ordering::Relaxed);
        server.join().unwrap();
    }

    struct EmbeddedDriver(FakeDriver);
    impl BrowserDriver for EmbeddedDriver {
        fn open(&mut self, url: &str) -> Result<LiveForm, DriverError> {
            let mut page = self.0.open(url)?;
            page.walls
                .push(waypoint_browser::UNINSPECTED_FRAME_REVIEW.into());
            Ok(page)
        }
        fn current_url(&mut self) -> Result<String, DriverError> {
            self.0.current_url()
        }
        fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
            self.0.application_links()
        }
        fn page_links(
            &mut self,
        ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
            self.0.page_links()
        }
        fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
            panic!("inspection must not execute actions")
        }
        fn commit(&mut self) -> Result<SiteAck, DriverError> {
            panic!("inspection must not submit")
        }
    }

    struct ConflictingLinkDriver(FakeDriver);
    impl BrowserDriver for ConflictingLinkDriver {
        fn open(&mut self, url: &str) -> Result<LiveForm, DriverError> {
            self.0.open(url)
        }
        fn current_url(&mut self) -> Result<String, DriverError> {
            self.0.current_url()
        }
        fn application_links(&mut self) -> Result<Vec<String>, DriverError> {
            self.0.application_links()
        }
        fn page_links(
            &mut self,
        ) -> Result<Vec<waypoint_applications::driver::PageLink>, DriverError> {
            Ok(vec![
                waypoint_applications::driver::PageLink {
                    url: "/role/apply".into(),
                    label: "Apply".into(),
                },
                waypoint_applications::driver::PageLink {
                    url: "/role/apply".into(),
                    label: "Submit application".into(),
                },
            ])
        }
        fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
            panic!("inspection must not execute actions")
        }
        fn commit(&mut self) -> Result<SiteAck, DriverError> {
            panic!("inspection must not submit")
        }
    }

    #[test]
    fn form_worker_does_not_follow_conflicting_final_action_label() {
        let mut driver = ConflictingLinkDriver(FakeDriver {
            current: String::new(),
            links: vec!["/role/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        });
        let (_, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        assert_eq!(driver.0.opened, ["https://jobs.example.org/role"]);
        assert!(warning.unwrap().contains("manual navigation"));
    }

    #[test]
    fn embedded_form_with_main_fields_stays_on_current_page() {
        let mut driver = EmbeddedDriver(FakeDriver {
            current: String::new(),
            links: vec!["/other/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        });
        let (page, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/form").unwrap();
        assert_eq!(driver.0.opened, ["https://jobs.example.org/form"]);
        assert!(has_main_fields_and_embedded_content(&page));
        assert!(warning.unwrap().contains("review it before navigating"));

        let mut listing = EmbeddedDriver(FakeDriver {
            current: String::new(),
            links: vec!["/role/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        });
        let (page, _) =
            open_application_page(&mut listing, "https://jobs.example.org/role").unwrap();
        assert_eq!(
            listing.0.opened,
            [
                "https://jobs.example.org/role",
                "https://jobs.example.org/role/apply"
            ]
        );
        assert!(has_main_fields_and_embedded_content(&page));
    }

    #[test]
    #[ignore = "starts one local browser against a fictional process-isolated form"]
    fn isolated_embedded_form_does_not_follow_another_link() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_inaccessible_frame.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap())
            .unwrap()
            .to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let (page, _) = open_application_page(&mut driver, &url).unwrap();
        assert!(page.schema.fields.is_empty());
        assert!(page
            .walls
            .iter()
            .any(|wall| wall == waypoint_browser::INACCESSIBLE_FRAME_FORM_REVIEW));
        assert_eq!(driver.current_url().unwrap(), url);
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser against a fictional inaccessible form"]
    fn inaccessible_embedded_form_does_not_follow_another_link() {
        let fixture = cross_origin_form_fixture();
        let url = fixture.url.clone();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let (page, _) = open_application_page(&mut driver, &url).unwrap();
        assert!(page.schema.fields.is_empty());
        assert!(page
            .walls
            .iter()
            .any(|wall| wall == waypoint_browser::INACCESSIBLE_FRAME_FORM_REVIEW));
        assert_eq!(driver.current_url().unwrap(), url);
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser against a fictional embedded form"]
    fn embedded_form_inspection_does_not_follow_another_link() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-embedded-listing.html");
        let url = url::Url::from_file_path(fixture).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let (page, warning) = open_application_page(&mut driver, &url).unwrap();
        assert_eq!(driver.current_url().unwrap(), url);
        assert!(has_main_fields_and_embedded_content(&page));
        assert!(warning.unwrap().contains("review it before navigating"));
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    fn follows_clear_application_link_and_hands_off_ambiguous_destinations() {
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec!["/role/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        };
        let (form, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        assert!(warning.is_none());
        assert_eq!(
            driver.opened,
            [
                "https://jobs.example.org/role",
                "https://jobs.example.org/role/apply"
            ]
        );
        assert_eq!(form.schema.fields.len(), 1);
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec!["https://another.example/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        };
        let (form, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        assert_eq!(driver.opened.len(), 1);
        assert!(form.walls.is_empty());
        assert!(warning.unwrap().contains("ambiguous"));
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec![],
            opened: vec![],
            redirect: Some("https://another.example/job".into()),
            direct_upload: false,
        };
        let (form, _) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        assert!(!form.walls.is_empty());
    }

    #[test]
    fn form_worker_reports_same_site_redirect_before_following_links() {
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec!["/other/apply".into()],
            opened: vec![],
            redirect: Some("https://jobs.example.org/board?token=private".into()),
            direct_upload: false,
        };
        let (_, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        assert_eq!(driver.opened, ["https://jobs.example.org/role"]);
        let warning = warning.unwrap();
        assert!(warning.contains("different page"));
        assert!(!warning.contains("private"));
    }

    #[test]
    fn keeps_existing_upload_form_instead_of_following_another_link() {
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec!["/other/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: true,
        };
        let (form, _) =
            open_application_page(&mut driver, "https://jobs.example.org/role").unwrap();
        assert_eq!(driver.opened, ["https://jobs.example.org/role"]);
        assert_eq!(form.schema.fields[0].field_type, FormFieldType::File);
    }

    #[test]
    fn recognizes_multiple_required_data_entries_without_field_name_rules() {
        let field = |required, field_type| FormField {
            context: Default::default(),
            selector: "#example".into(),
            label: "Response".into(),
            field_type,
            required,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        assert!(has_required_data_entry_form(&[
            field(true, FormFieldType::Text),
            field(true, FormFieldType::TextArea)
        ]));
        assert!(!has_required_data_entry_form(&[
            field(true, FormFieldType::Text),
            field(false, FormFieldType::Email)
        ]));
        assert!(!has_required_data_entry_form(&[
            field(true, FormFieldType::Checkbox),
            field(true, FormFieldType::Text)
        ]));
    }

    #[test]
    #[ignore = "starts a local browser against a fictional form"]
    fn keeps_current_form_when_another_application_link_is_present() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-current-step-with-application-link.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap())
            .unwrap()
            .to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let (page, warning) = open_application_page(&mut driver, &url).unwrap();
        assert_eq!(driver.current_url().unwrap(), url);
        assert!(has_required_data_entry_form(&page.schema.fields));
        assert!(warning.unwrap().contains("required data-entry"));
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    fn ambiguous_links_do_not_block_existing_form_suggestions() {
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec!["https://other.example/apply".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        };
        let (form, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/form").unwrap();
        assert!(warning.unwrap().contains("ambiguous"));
        assert!(form.walls.is_empty());
        assert_eq!(driver.opened.len(), 1);
        let preview = form_preview::suggest_without_model(
            form,
            &serde_json::json!({"first_name":"Alex"}),
            "Model unavailable",
        )
        .unwrap();
        assert!(preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#name"));
    }

    #[test]
    fn failed_link_read_keeps_existing_form_available() {
        let mut driver = FakeDriver {
            current: String::new(),
            links: vec!["fixture-link-inspection-error".into()],
            opened: vec![],
            redirect: None,
            direct_upload: false,
        };
        let (form, warning) =
            open_application_page(&mut driver, "https://jobs.example.org/form").unwrap();
        assert!(warning.unwrap().contains("could not be inspected"));
        assert!(form.walls.is_empty());
        let preview = form_preview::suggest_without_model(
            form,
            &serde_json::json!({"first_name":"Alex"}),
            "Model unavailable",
        )
        .unwrap();
        assert!(preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#name"));
        assert_eq!(driver.opened.len(), 1);
    }

    #[test]
    #[ignore = "starts one headless browser against a fictional local form"]
    fn background_inspection_keeps_form_and_ambiguous_link_warning() {
        let _guard = TEST_LOCK.lock().unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/application-check-ambiguous-links.html");
        let url = url::Url::from_file_path(path).unwrap().to_string();
        start(
            "ambiguous-inspection-fixture".into(),
            JobIdentityId::new("fixture-job").unwrap(),
            url,
            serde_json::json!({"email":"alex@example.invalid"}),
            Ok(None),
            false,
            (0, vec![]),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(done) = poll("ambiguous-inspection-fixture").unwrap() {
                let (driver, preview) = done.result.unwrap();
                assert!(preview
                    .manual_review
                    .iter()
                    .any(|reason| reason.contains("Application links are ambiguous")));
                assert!(preview
                    .suggestions
                    .iter()
                    .any(|mapping| mapping.field_selector == "#email"));
                assert!(driver
                    .trace
                    .iter()
                    .all(|entry| !entry.contains("submitted")));
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "inspection did not finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    #[test]
    #[ignore = "starts one local browser and requires a preloaded local model and resource preflight"]
    fn local_model_inspects_form_with_ambiguous_links() {
        let _guard = TEST_LOCK.lock().unwrap();
        let model = std::env::var("WAYPOINT_VISION_BENCHMARK_MODEL")
            .unwrap_or_else(|_| "qwen3.5:9b".into());
        assert_eq!(
            crate::resident_model().unwrap().as_deref(),
            Some(model.as_str())
        );
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-ambiguous-contact.html");
        let url = url::Url::from_file_path(path).unwrap().to_string();
        start(
            "model-ambiguous-fixture".into(),
            JobIdentityId::new("fixture-job").unwrap(),
            url,
            serde_json::json!({"email":"alex@example.invalid"}),
            Ok(Some(model)),
            false,
            (0, vec![]),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        loop {
            if let Some(done) = poll("model-ambiguous-fixture").unwrap() {
                let (driver, preview) = done.result.unwrap();
                println!(
                    "fictional model inspection warnings: {:?}, mappings: {:?}",
                    preview.manual_review, preview.suggestions
                );
                assert!(preview
                    .manual_review
                    .iter()
                    .any(|reason| reason.contains("Application links are ambiguous")));
                assert!(
                    !preview.manual_review.iter().any(|reason| reason.contains(
                        "only exact labels or standard autocomplete hints are suggested"
                    )),
                    "the model pass fell back to exact labels"
                );
                assert!(
                    !preview
                        .suggestions
                        .iter()
                        .any(|mapping| mapping.field_selector == "#contact"),
                    "an ambiguous contact method must not be guessed"
                );
                assert!(
                    preview
                        .manual_review
                        .iter()
                        .any(|reason| reason
                            .contains("Where should our recruiting team send updates?")),
                    "the ambiguous field must be reported for review"
                );
                assert!(
                    !preview
                        .suggestions
                        .iter()
                        .any(|mapping| mapping.field_selector == "#reach"),
                    "a second ambiguous contact field must not be guessed"
                );
                assert!(
                    preview
                        .manual_review
                        .iter()
                        .any(|reason| reason.contains("How can we reach you?")),
                    "the second ambiguous field must be reported"
                );
                assert!(
                    preview
                        .suggestions
                        .iter()
                        .any(|mapping| mapping.field_selector == "#email"),
                    "an explicitly identified email field should remain usable"
                );
                assert!(driver
                    .trace
                    .iter()
                    .all(|entry| !entry.contains("submitted")));
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "inspection did not finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    #[test]
    #[ignore = "starts one headless browser against a fictional local form"]
    fn retains_a_live_upload_form_for_review() {
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-preview.html");
        let url = url::Url::from_file_path(fixture).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let (form, _) = open_application_page(&mut driver, &url).unwrap();
        assert!(form
            .schema
            .fields
            .iter()
            .any(|field| matches!(field.field_type, FormFieldType::File)));
        assert_eq!(driver.current_url().unwrap(), url);
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }
    #[test]
    #[ignore = "read-only public application worker inspection"]
    fn live_public_worker_rechecks_before_presenting_review() {
        public_worker_recheck(
            Err("model intentionally not started".into()),
            serde_json::json!({}),
        );
    }

    fn public_worker_recheck(model: Result<Option<String>, String>, profile: serde_json::Value) {
        let _guard = TEST_LOCK.lock().unwrap();
        let expected_model = matches!(&model, Ok(Some(_)));
        let expected_preferred = profile
            .get("preferred_name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let url =
            std::env::var("WAYPOINT_PUBLIC_APPLICATION_URL").expect("set public application URL");
        let parsed = url::Url::parse(&url).unwrap();
        let source = crate::manual_job::source(parsed.host_str().unwrap());
        crate::form_links::check_job_and_destination(
            source,
            &parsed.origin().ascii_serialization(),
            waypoint_policy::Operation::Read,
        )
        .unwrap();
        start(
            "public-worker-fixture".into(),
            JobIdentityId::new("fictional-job").unwrap(),
            url,
            profile,
            model,
            false,
            (0, vec![]),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(150);
        loop {
            if let Some(finished) = poll("public-worker-fixture").unwrap() {
                match finished.result {
                    Ok((driver, preview)) => {
                        println!(
                            "review returned: fields={} required={} suggestions={} warnings={} captcha={} informational={}",
                            preview.schema.fields.len(),
                            preview.schema.fields.iter().filter(|field| field.required).count(),
                            preview.suggestions.len(),
                            preview.manual_review.len(),
                            preview
                                .manual_review
                                .iter()
                                .any(|wall| wall == "captcha present"),
                            preview
                                .manual_review
                                .iter()
                                .any(|wall| wall == form_preview::CHANGED_INFORMATIONAL_PREVIEW)
                        );
                        println!("review warnings: {:?}", preview.manual_review);
                        let mapping_blocked = preview.schema.fields.is_empty() || preview.manual_review.iter().any(|reason| {
                            reason.starts_with("Field suggestions were not attempted because the page has a blocking inspection warning.")
                        });
                        if mapping_blocked {
                            println!("No mapping evaluation: no fields or a blocking inspection warning prevented mapping.");
                            assert!(preview.suggestions.is_empty());
                        }
                        if expected_model
                            && !mapping_blocked
                            && !preview
                                .manual_review
                                .iter()
                                .any(|reason| reason == form_preview::CHANGED_INFORMATIONAL_PREVIEW)
                        {
                            assert!(
                                !preview.suggestions.is_empty(),
                                "no local-model mapping was returned"
                            );
                            assert!(!preview.manual_review.iter().any(|reason| reason.contains("only exact labels or standard autocomplete hints are suggested")), "mapping used the deterministic fallback");
                        }
                        for field in &preview.schema.fields {
                            println!(
                                "field: required={} sensitive={} label={:?}",
                                field.required, field.sensitive, field.label
                            );
                        }
                        for mapping in &preview.suggestions {
                            let field = preview
                                .schema
                                .fields
                                .iter()
                                .find(|field| field.selector == mapping.field_selector)
                                .expect("suggestion references a visible field");
                            assert!(!field.sensitive, "sensitive field was suggested");
                            println!("suggested field: {:?}", field.label);
                            if expected_model {
                                use waypoint_applications::form_mapping::PacketValue;
                                let expected = if field.label.starts_with("Full name")
                                    || field.label == "Full legal name"
                                {
                                    "Avery Example"
                                } else if field.label.starts_with("First Name") {
                                    "Avery"
                                } else if field.label.starts_with("Last Name") {
                                    "Example"
                                } else if field.label.starts_with("Preferred name") {
                                    expected_preferred
                                        .as_deref()
                                        .expect("preferred name must be provided")
                                } else if field.label.starts_with("Email") {
                                    "avery@example.invalid"
                                } else if field.label.starts_with("Phone") {
                                    "+1 202 555 0101"
                                } else {
                                    panic!("unexpected suggestion for {:?}", field.label);
                                };
                                assert_eq!(
                                    mapping.value,
                                    PacketValue::Text(expected.into()),
                                    "incorrect fictional value for {:?}",
                                    field.label
                                );
                            }
                        }
                        if expected_model
                            && !mapping_blocked
                            && !preview
                                .manual_review
                                .iter()
                                .any(|reason| reason == form_preview::CHANGED_INFORMATIONAL_PREVIEW)
                        {
                            for label in ["First Name", "Last Name"] {
                                if preview
                                    .schema
                                    .fields
                                    .iter()
                                    .any(|field| field.label == label)
                                {
                                    assert!(preview.suggestions.iter().any(|mapping| preview.schema.fields.iter().any(|field| field.label == label && field.selector == mapping.field_selector)), "{label} was not suggested despite an explicit fictional profile value");
                                }
                            }
                        }
                        if expected_preferred.is_some() && !mapping_blocked {
                            assert!(
                                preview.suggestions.iter().any(|mapping| preview
                                    .schema
                                    .fields
                                    .iter()
                                    .any(|field| field.selector == mapping.field_selector
                                        && field.label.starts_with("Preferred name"))),
                                "preferred name was not suggested"
                            );
                        }
                        if preview
                            .manual_review
                            .iter()
                            .any(|wall| wall == form_preview::CHANGED_INFORMATIONAL_PREVIEW)
                        {
                            assert!(preview.suggestions.is_empty());
                            assert!(!form_preview::same_reviewable_walls(&preview, &[]));
                        }
                        assert!(driver.trace.iter().all(|entry| !entry.contains("typed")
                            && !entry.contains("clicked")
                            && !entry.contains("submitted")));
                    }
                    Err(error) => {
                        println!("review not returned: {error}");
                        assert!(
                            error.contains("changed") || error.contains("Final form check failed"),
                            "unexpected failure: {error}"
                        );
                    }
                }
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "inspection did not finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "resource-gated local model and read-only public application"]
    fn live_public_worker_with_resource_gated_model() {
        let id = "fictional-public-model-evaluation";
        crate::model_start::start(id.into(), "qwen3.5:9b".into()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(150);
        let result = loop {
            let result = crate::model_start::poll(id).unwrap();
            if result["status"] != "running" {
                break result;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "startup timed out; inspect runtime"
            );
            std::thread::sleep(std::time::Duration::from_millis(250));
        };
        assert_eq!(result["status"], "complete", "{result}");
        struct Unload(bool);
        impl Drop for Unload {
            fn drop(&mut self) {
                if self.0 {
                    let _ = waypoint_inference::ollama::http_request(
                        "127.0.0.1:11434".parse().unwrap(),
                        "POST",
                        "/api/generate",
                        Some(br#"{"model":"qwen3.5:9b","keep_alive":0}"#),
                        10_000,
                    );
                }
            }
        }
        let _unload = Unload(result["model"]["already_running"] != true);
        let mut profile = serde_json::json!({"full_name":"Avery Example","first_name":"Avery","last_name":"Example","email":"avery@example.invalid","phone":"+1 202 555 0101","city":"Fictional City"});
        if std::env::var("WAYPOINT_TEST_PREFERRED_NAME").as_deref() == Ok("1") {
            profile["preferred_name"] = serde_json::json!("Ace");
        }
        public_worker_recheck(Ok(Some("qwen3.5:9b".into())), profile);
    }

    #[test]
    #[ignore = "starts one headless browser against a fictional local fixture"]
    fn background_inspection_returns_the_live_form_without_filling() {
        let _guard = TEST_LOCK.lock().unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-preview.html");
        let url = url::Url::from_file_path(path).unwrap().to_string();
        start_bound(
            "inspection-fixture".into(),
            JobIdentityId::new("fixture-job").unwrap(),
            url,
            serde_json::json!({}),
            Err("fictional memory guard failure".into()),
            false,
            (
                0,
                vec![],
                Some(("ashby".into(), "https://example.invalid/listing".into())),
            ),
        )
        .unwrap();
        assert!(busy());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            if let Some(finished) = poll("inspection-fixture").unwrap() {
                assert_eq!(
                    finished.route_binding,
                    Some(("ashby".into(), "https://example.invalid/listing".into()))
                );
                let (driver, preview) = finished.result.unwrap();
                assert!(!preview.schema.fields.is_empty());
                assert!(preview.suggestions.is_empty());
                assert!(preview.manual_review.iter().any(|reason| reason
                    .contains("Local model unavailable: fictional memory guard failure")));
                assert!(preview
                    .manual_review
                    .iter()
                    .any(|reason| reason.contains("Required field needs review")));
                assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(!busy());
    }

    #[test]
    #[ignore = "read-only live Ashby form inspection; requires a reviewed URL"]
    fn source_route_live_inspection_does_not_fill_or_submit() {
        let _guard = TEST_LOCK.lock().unwrap();
        let route = std::env::var("WAYPOINT_LIVE_CHECK_URL").unwrap();
        let parsed = url::Url::parse(&route).unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("jobs.ashbyhq.com"));
        waypoint_net::resolve_public(&waypoint_net::parse_url(&route).unwrap()).unwrap();
        let listing = route
            .strip_suffix("/application")
            .expect("listing route")
            .to_owned();
        start_bound(
            "live-source-form".into(),
            JobIdentityId::new("fictional-job").unwrap(),
            route,
            serde_json::json!({}),
            Ok(None),
            false,
            (0, vec![], Some(("ashby".into(), listing.clone()))),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let finished = loop {
            if let Some(done) = poll("live-source-form").unwrap() {
                break done;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(finished.route_binding, Some(("ashby".into(), listing)));
        let (driver, preview) = finished.result.unwrap();
        println!(
            "Fields: {}; suggestions: {}; review reasons: {}",
            preview.schema.fields.len(),
            preview.suggestions.len(),
            preview.manual_review.len()
        );
        assert!(driver.trace.iter().all(|line| !line.contains("typed")
            && !line.contains("clicked")
            && !line.contains("submitted")));
    }

    #[test]
    #[ignore = "visible live app-worker rescan after an operator-reviewed cookie dialog; never fills or submits"]
    fn live_visible_inspection_and_rescan_after_review() {
        use std::io::Write;
        use waypoint_applications::driver::BrowserDriver;
        let _guard = TEST_LOCK.lock().unwrap();
        let url = std::env::var("WAYPOINT_LIVE_CHECK_URL").expect("reviewed public URL");
        let ready = std::env::var_os("WAYPOINT_VISIBLE_READY").expect("new ready marker");
        let resume = std::env::var_os("WAYPOINT_VISIBLE_RESUME").expect("new resume marker");
        assert!(!std::path::Path::new(&ready).exists() && !std::path::Path::new(&resume).exists());
        let parsed = url::Url::parse(&url).unwrap();
        assert_eq!(parsed.scheme(), "https");
        assert_eq!(parsed.host_str(), Some("apply.workable.com"));
        crate::form_links::check_destination(&url, waypoint_policy::Operation::Read).unwrap();
        waypoint_net::resolve_public(&waypoint_net::parse_url(&url).unwrap()).unwrap();
        let profile = if std::env::var_os("WAYPOINT_DIAGNOSTIC_FICTIONAL_PROFILE").is_some() {
            serde_json::json!({"first_name":"Avery","last_name":"Example","email":"avery@example.invalid","phone":"+12025550123"})
        } else {
            serde_json::json!({})
        };
        let job = JobIdentityId::new("fictional-live-review").unwrap();
        start_bound(
            "live-visible-inspection".into(),
            job.clone(),
            url.clone(),
            profile.clone(),
            Ok(None),
            true,
            (0, vec![], None),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let finished = loop {
            if let Some(done) = poll("live-visible-inspection").unwrap() {
                break done;
            }
            assert!(std::time::Instant::now() < deadline, "inspection timed out");
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let (mut driver, preview) = finished.result.unwrap();
        let initial = driver.inspect_current().unwrap();
        assert!(initial
            .walls
            .iter()
            .any(|w| w.contains("A dialog covers a form field")));
        let initial_count = preview.schema.fields.len();
        let mut session = crate::ReviewSession {
            id: "fictional-session".into(),
            job_id: job,
            inspection_task_id: "live-visible-inspection".into(),
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.clone(),
            route_binding: None,
            profile_digest: finished.profile_digest,
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(180),
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            selected_choices: vec![],
            answer_drafts: Default::default(),
            visible: true,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            last_visual_freshness_key: None,
            record: None,
        };
        let mut marker = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&ready)
            .unwrap();
        marker.write_all(b"ready").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
        while !std::path::Path::new(&resume).exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        assert!(
            std::path::Path::new(&resume).exists(),
            "visible review timed out"
        );
        assert_eq!(session.driver.current_url().unwrap(), url);
        crate::form_links::start(
            "live-visible-rescan".into(),
            session,
            None,
            false,
            None,
            profile,
            (0, vec![], ModelSource::Ready(crate::resident_model())),
        )
        .unwrap_or_else(|(_, error)| panic!("rescan start: {error}"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let session = loop {
            if let Some(result) = crate::form_links::poll("live-visible-rescan").unwrap() {
                break result
                    .unwrap_or_else(|error| panic!("rescan: {}", error.reason))
                    .session;
            }
            assert!(std::time::Instant::now() < deadline, "rescan timed out");
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        println!(
            "App worker: initial {} fields; rescanned {} fields; {} suggestions; {} review reasons",
            initial_count,
            session.preview.schema.fields.len(),
            session.preview.suggestions.len(),
            session.preview.manual_review.len()
        );
        if std::env::var_os("WAYPOINT_DIAGNOSTIC_FICTIONAL_PROFILE").is_some() {
            use waypoint_applications::form_mapping::PacketValue;
            let expected = [
                ("First name", "Avery"),
                ("Last name", "Example"),
                ("Email", "avery@example.invalid"),
            ];
            assert_eq!(session.preview.suggestions.len(), expected.len());
            for mapping in &session.preview.suggestions {
                let label = session
                    .preview
                    .schema
                    .fields
                    .iter()
                    .find(|field| field.selector == mapping.field_selector)
                    .map(|field| field.label.as_str())
                    .unwrap_or("unknown field");
                println!("Fictional suggestion: {label}: {:?}", mapping.value);
                let value = expected
                    .iter()
                    .find(|(name, _)| *name == label)
                    .expect("unexpected field suggestion")
                    .1;
                assert_eq!(
                    mapping.value,
                    PacketValue::Text(value.to_owned()),
                    "incorrect fictional mapping for {label}"
                );
            }
            for (label, _) in expected {
                assert_eq!(
                    session
                        .preview
                        .suggestions
                        .iter()
                        .filter(|mapping| session
                            .preview
                            .schema
                            .fields
                            .iter()
                            .any(|field| field.selector == mapping.field_selector
                                && field.label == label))
                        .count(),
                    1,
                    "missing or duplicate fictional mapping for {label}"
                );
            }
            let phone = session
                .preview
                .schema
                .fields
                .iter()
                .find(|field| field.label == "Phone")
                .expect("phone field");
            assert!(session
                .preview
                .model_review_selectors
                .contains(&phone.selector));
            assert!(session
                .preview
                .manual_review
                .iter()
                .any(|reason| reason.contains("phone-country control")));
        }
        assert!(session.preview.schema.fields.len() > initial_count);
        assert!(!session
            .preview
            .manual_review
            .iter()
            .any(|w| w.contains("A dialog covers a form field")));
        assert!(session
            .driver
            .trace
            .iter()
            .all(|entry| !entry.contains("typed") && !entry.contains("submitted")));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "resource-gated local-model rescan of a public form with fictional profile"]
    fn resource_gated_live_visible_inspection_and_rescan_after_review() {
        crate::experience_inference::tests::with_resource_gated_model(
            live_visible_inspection_and_rescan_after_review,
        );
    }
}

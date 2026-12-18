//! Form inspection, proposals and explicitly reviewed field entry.
//! The caller owns the browser. No operation here submits a form.
use crate::suggestions::ContactPlanningScope;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use waypoint_applications::driver::BrowserDriver;
use waypoint_applications::form_mapping::{
    BrowserCommand, FormField, FormFieldType, FormSchema, PacketValue, ProposedMapping,
};
use waypoint_domain::{ApprovalGrant, GrantOperation, IntentId, JobIdentityId, Sha256Digest};
use waypoint_inference::Inference;
use waypoint_policy::Operation;
use waypoint_workspace::Workspace;

#[derive(Clone)]
pub struct FormPreview {
    pub schema: FormSchema,
    pub suggestions: Vec<ProposedMapping>,
    pub manual_review: Vec<String>,
    pub model_review_selectors: std::collections::HashSet<String>,
}

fn proposed_phone_selectors(preview: &FormPreview) -> Vec<String> {
    preview
        .suggestions
        .iter()
        .filter_map(|mapping| {
            let PacketValue::Text(value) = &mapping.value else {
                return None;
            };
            if value.trim().is_empty() {
                return None;
            }
            let field = preview
                .schema
                .fields
                .iter()
                .find(|field| field.selector == mapping.field_selector)?;
            let label: String = field
                .label
                .chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            let telephone_hint = field.autocomplete.as_deref().is_some_and(|hint| {
                hint.split_ascii_whitespace().last().is_some_and(|token| {
                    matches!(token.to_ascii_lowercase().as_str(), "tel" | "tel-national")
                })
            });
            if telephone_hint
                || [
                    "phone",
                    "phonenumber",
                    "telephone",
                    "telephonenumber",
                    "mobile",
                    "mobilenumber",
                ]
                .iter()
                .any(|suffix| label.ends_with(suffix))
            {
                Some(field.selector.clone())
            } else {
                None
            }
        })
        .collect()
}

/// Returns whether the pending preview contains a proposed phone field mapping.
pub(crate) fn has_phone_mapping(preview: &FormPreview) -> bool {
    !proposed_phone_selectors(preview).is_empty()
}

/// A separate country picker can make any phone number ambiguous.
/// Do not guess the selected country or how the site's widget combines values.
pub(crate) fn guard_phone_country_picker(
    preview: &mut FormPreview,
    inventory: Result<waypoint_browser::PageControls, waypoint_applications::driver::DriverError>,
) -> bool {
    let phone_selectors = proposed_phone_selectors(preview);
    if phone_selectors.is_empty() {
        return false;
    }
    let (needs_review, unknown) = match inventory {
        Ok(controls) => {
            let picker = controls.controls.iter().any(|control| {
                let lower = control.label.to_lowercase();
                let words: Vec<_> = lower
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|word| !word.is_empty())
                    .collect();
                words
                    .iter()
                    .any(|word| matches!(*word, "phone" | "telephone" | "mobile"))
                    && words.iter().any(|word| {
                        matches!(
                            *word,
                            "country" | "calling" | "dial" | "dialing" | "dialling"
                        )
                    })
            });
            (
                picker || controls.incomplete,
                controls.incomplete && !picker,
            )
        }
        Err(_) => (true, true),
    };
    if !needs_review {
        return false;
    }
    for selector in &phone_selectors {
        preview.model_review_selectors.insert(selector.clone());
    }
    preview
        .suggestions
        .retain(|mapping| !phone_selectors.contains(&mapping.field_selector));
    preview.manual_review.push(if unknown {
        "The phone-country controls could not be fully inspected. Check the selected country and enter the phone number manually.".into()
    } else {
        "A separate phone-country control is present. Check its selected country and enter the phone number manually in the format the site expects.".into()
    });
    true
}

/// Workspace controls available for this observation. Backend actions
/// still validate their own preconditions against the live session.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReviewMode {
    Active,
    Manual,
    InspectAgain,
}

impl FormPreview {
    pub(crate) fn review_mode(&self) -> ReviewMode {
        if self
            .manual_review
            .iter()
            .any(|r| r == CHANGED_INFORMATIONAL_PREVIEW)
        {
            ReviewMode::InspectAgain
        } else if self.manual_review.iter().any(|r| {
            matches!(
                r.as_str(),
                "captcha present" | "ambiguous form controls need manual review"
            )
        }) {
            ReviewMode::Manual
        } else {
            ReviewMode::Active
        }
    }

    /// Preserve the field list for manual review but retire all proposed actions.
    pub(crate) fn invalidate_changed_page(&mut self) {
        self.suggestions.clear();
        // Keep model flags. Removing one could make a held file field eligible.
        if !self
            .manual_review
            .iter()
            .any(|r| r == CHANGED_INFORMATIONAL_PREVIEW)
        {
            self.manual_review
                .push(CHANGED_INFORMATIONAL_PREVIEW.into());
        }
    }

    /// Returns whether `field` can offer a saved PDF in this form review.
    pub(crate) fn is_reviewable_file_field(&self, field: &FormField) -> bool {
        matches!(field.field_type, FormFieldType::File)
            && self.review_mode() != ReviewMode::InspectAgain
            && !field.sensitive
            && !self.model_review_selectors.contains(&field.selector)
    }

    /// Returns selectors whose labels repeat after case and whitespace
    /// normalization, in the original schema order.
    pub fn repeated_label_selectors(&self) -> Vec<String> {
        let labels = ReviewLabels::new(&self.schema);
        self.schema
            .fields
            .iter()
            .filter(|field| labels.selectors(field).len() > 1)
            .map(|field| field.selector.clone())
            .collect()
    }

    /// Returns an ordered UI copy with repeated labels disambiguated and model
    /// review flags applied. The original schema stays available for live
    /// change detection and approval hashes.
    pub fn fields_for_review(&self) -> Vec<FormField> {
        let labels = ReviewLabels::new(&self.schema);
        self.schema
            .fields
            .iter()
            .cloned()
            .map(|mut field| {
                field.sensitive |= self.model_review_selectors.contains(&field.selector);
                field.label = labels.display(&field);
                field
            })
            .collect()
    }
}

// Unsupported custom questions remain review obligations; other walls block.
/// Returns whether the supplied reason belongs to the existing custom-control, embedded-scope or
/// related review categories. Does not clear the reason.
pub(crate) fn is_custom_review(reason: &str) -> bool {
    reason == waypoint_browser::UNINSPECTED_FRAME_REVIEW
        || reason == waypoint_browser::INACCESSIBLE_FRAME_FORM_REVIEW
        || reason == waypoint_browser::ISOLATED_FRAME_INSPECTION_UNAVAILABLE
        || reason == waypoint_browser::SHADOW_FORM_REVIEW
        || reason == waypoint_browser::CLOSED_SHADOW_FORM_REVIEW
        || reason == waypoint_browser::EMBEDDED_SCOPE_LIMIT_REVIEW
        || reason == waypoint_browser::NATIVE_DATALIST_REVIEW
        || reason.starts_with(waypoint_browser::INVALID_FIELD_REVIEW_PREFIX)
        || reason == "an unavailable field needs manual review"
        || reason == "a required hidden control needs manual review"
        || reason == "a required custom control needs manual review"
        || reason.starts_with("a required custom control needs manual review: ")
        || reason == "a custom control needs manual review"
        || reason.starts_with("a custom control needs manual review: ")
}

pub const POST_CHOICE_VISUAL_REQUIRED: &str = "Visual review required after a choice action";
pub const CHANGED_INFORMATIONAL_PREVIEW: &str = "The application changed during inspection; this view is informational only. Inspect again before filling.";

const UNRESOLVED_BUTTON_REVIEW: &str =
    "a button has an unresolved accessible name; manual review is needed";

/// Returns whether the fresh reviewable walls match the pending preview’s current eligible wall
/// set. Blocking or changed preview state remains ineligible.
pub fn same_reviewable_walls(preview: &FormPreview, fresh_walls: &[String]) -> bool {
    same_walls_for_operation(preview, fresh_walls, false)
}

/// Only reviewed custom-choice interaction may proceed past this one stable
/// warning. It remains a blocker for filling, navigation, and submission.
pub fn same_choice_reviewable_walls(preview: &FormPreview, fresh_walls: &[String]) -> bool {
    same_walls_for_operation(preview, fresh_walls, true)
}

fn same_walls_for_operation(
    preview: &FormPreview,
    fresh_walls: &[String],
    allow_unresolved_button: bool,
) -> bool {
    let permitted = |reason: &str| {
        is_custom_review(reason) || (allow_unresolved_button && reason == UNRESOLVED_BUTTON_REVIEW)
    };
    if preview.review_mode() != ReviewMode::Active
        || preview
            .manual_review
            .iter()
            .any(|reason| reason == POST_CHOICE_VISUAL_REQUIRED)
        || fresh_walls.iter().any(|wall| !permitted(wall))
    {
        return false;
    }
    let mut expected: Vec<_> = preview
        .manual_review
        .iter()
        .filter(|reason| permitted(reason))
        .collect();
    let mut actual: Vec<_> = fresh_walls.iter().collect();
    expected.sort();
    actual.sort();
    expected == actual
}

/// Returns two label lists from `preview`, each in schema order. The first
/// lists selected mappings. The second lists required fields without one
/// valid reviewed mapping. Live browser readback establishes actual values.
pub fn fill_coverage(preview: &FormPreview) -> (Vec<String>, Vec<String>) {
    let labels = ReviewLabels::new(&preview.schema);
    let selected: std::collections::HashSet<_> = preview
        .suggestions
        .iter()
        .map(|mapping| mapping.field_selector.as_str())
        .collect();
    let filled = preview
        .schema
        .fields
        .iter()
        .filter(|field| selected.contains(field.selector.as_str()))
        .map(|field| labels.display(field))
        .collect();
    let remaining = preview
        .schema
        .fields
        .iter()
        .filter(|field| field.required && !has_valid_reviewed_mapping(preview, field))
        .map(|field| labels.display(field))
        .collect();
    (filled, remaining)
}

fn has_valid_reviewed_mapping(
    preview: &FormPreview,
    field: &waypoint_applications::form_mapping::FormField,
) -> bool {
    if field.sensitive || preview.model_review_selectors.contains(&field.selector) {
        return false;
    }
    let mut matches = preview
        .suggestions
        .iter()
        .filter(|mapping| mapping.field_selector == field.selector);
    matches.next().is_some_and(|mapping| {
        // An unchecked optional checkbox is a valid reviewed answer;
        // a required checkbox still needs to be checked.
        (!field.required
            && matches!(
                (&field.field_type, &mapping.value),
                (FormFieldType::Checkbox, PacketValue::Bool(_))
            ))
            || required_value_valid(field, &mapping.value)
    }) && matches.next().is_none()
}

// A proposed answer is not evidence of a filled page, but an invalid answer
// must not make a required field disappear from the review list.
fn required_value_valid(
    field: &waypoint_applications::form_mapping::FormField,
    value: &PacketValue,
) -> bool {
    use waypoint_applications::form_mapping::{
        text_fits_field, valid_iso_date, valid_iso_datetime_local, valid_iso_month, valid_iso_time,
        valid_multi_select,
    };
    match (&field.field_type, value) {
        (FormFieldType::Text | FormFieldType::TextArea, PacketValue::Text(text)) => {
            !text.trim().is_empty() && text_fits_field(field, text)
        }
        (FormFieldType::Email, PacketValue::Text(text)) => {
            // Every HTML email address requires an @. This is only an early
            // check; the live browser must still validate syntax and any
            // multiple-address or site-specific constraints.
            text.contains('@') && text_fits_field(field, text)
        }
        (
            FormFieldType::Select { options } | FormFieldType::Radio { options },
            PacketValue::Text(text),
        ) => {
            !text.trim().is_empty()
                && options
                    .iter()
                    .filter(|option| option.trim().eq_ignore_ascii_case(text.trim()))
                    .count()
                    == 1
        }
        (FormFieldType::Number { min, max, .. }, PacketValue::Text(value)) => {
            number_within_known_bounds(value, min.as_deref(), max.as_deref())
        }
        (FormFieldType::MultiSelect { options }, PacketValue::TextList(values)) => {
            valid_multi_select(options, values)
        }
        (FormFieldType::Checkbox, PacketValue::Bool(value)) => *value,
        (FormFieldType::Date, PacketValue::Date(value)) => valid_iso_date(value),
        (FormFieldType::Month, PacketValue::Date(value)) => valid_iso_month(value),
        (FormFieldType::Time, PacketValue::Date(value)) => valid_iso_time(value),
        (FormFieldType::DateTimeLocal, PacketValue::Date(value)) => valid_iso_datetime_local(value),
        (FormFieldType::File, PacketValue::FileRef { name }) => !name.trim().is_empty(),
        _ => false,
    }
}

// This is an early review check, not a replacement for live browser validity.
// Invalid or absent HTML bounds do not impose a constraint.
fn number_within_known_bounds(value: &str, min: Option<&str>, max: Option<&str>) -> bool {
    use waypoint_applications::form_mapping::valid_number;
    if !valid_number(value) {
        return false;
    }
    let Ok(number) = value.parse::<f64>() else {
        return false;
    };
    let bound = |value: &str| {
        valid_number(value)
            .then(|| value.parse::<f64>().ok())
            .flatten()
    };
    !min.and_then(bound).is_some_and(|min| number < min)
        && !max.and_then(bound).is_some_and(|max| number > max)
}

/// Returns each selected mapping in request order with its original question,
/// review label, editing mode and proposed value.
///
/// # Errors
/// A requested selector is missing from the inspected `preview`.
pub fn requested_field_records(preview: &FormPreview) -> Result<Vec<Value>, String> {
    preview.suggestions.iter().map(|mapping| {
        let field = preview.schema.fields.iter().find(|field| field.selector == mapping.field_selector)
            .ok_or("Requested field is missing from the inspected form")?;
        Ok(serde_json::json!({"selector":field.selector,"question":field.label,"review_label":field_review_label(&preview.schema, field),"editing_mode":field.editing_mode,"value":mapping.value}))
    }).collect()
}

fn normalize_review_label(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Groups the original selectors by normalized label, retaining schema order.
struct ReviewLabels<'a> {
    by_label: HashMap<String, Vec<&'a str>>,
}

impl<'a> ReviewLabels<'a> {
    fn new(schema: &'a FormSchema) -> Self {
        let mut by_label = HashMap::<_, Vec<_>>::new();
        for field in &schema.fields {
            by_label
                .entry(normalize_review_label(&field.label))
                .or_default()
                .push(field.selector.as_str());
        }
        Self { by_label }
    }

    fn selectors(&self, field: &FormField) -> &[&'a str] {
        self.by_label
            .get(&normalize_review_label(&field.label))
            .map_or(&[], Vec::as_slice)
    }

    fn display(&self, field: &FormField) -> String {
        display_review_label(field, self.selectors(field))
    }
}

/// Repeated labels are common in address sections. Preserve the site's label
/// while making each unresolved control distinguishable in review messages.
pub(crate) fn field_review_label(schema: &FormSchema, field: &FormField) -> String {
    let normalized = normalize_review_label(&field.label);
    let matching: Vec<_> = schema
        .fields
        .iter()
        .filter(|other| normalize_review_label(&other.label) == normalized)
        .map(|other| other.selector.as_str())
        .collect();
    display_review_label(field, &matching)
}

fn display_review_label(field: &FormField, matching: &[&str]) -> String {
    if matching.len() <= 1 {
        return field.label.clone();
    }
    let position = matching
        .iter()
        .position(|selector| *selector == field.selector)
        .map_or(0, |index| index + 1);
    format!("{} (field {position} of {})", field.label, matching.len())
}

pub struct FillContext<'a> {
    pub intent: &'a IntentId,
    pub packet_digest: &'a Sha256Digest,
    pub source_reviewed: bool,
    pub timestamp: i64,
    pub completed: &'a mut Vec<Value>,
}

pub type ReviewedReplacements = std::collections::BTreeMap<String, String>;

/// Returns the digest binding the supplied selection snapshot to its exact scope and selector.
/// Does not establish current readback.
pub fn selection_snapshot_digest(
    scope: &str,
    selector: &str,
    snapshot: &waypoint_applications::driver::SelectSnapshot,
) -> String {
    Sha256Digest::of(
        &serde_json::json!({"scope":scope,"selector":selector,"selection":snapshot}).to_string(),
    )
    .as_str()
    .to_owned()
}

/// Returns the digest binding the supplied text snapshot to its exact scope and selector. Does not
/// establish current readback.
pub fn text_snapshot_digest(
    scope: &str,
    selector: &str,
    snapshot: &waypoint_applications::driver::TextSnapshot,
) -> String {
    Sha256Digest::of(
        &serde_json::json!({"scope":scope,"selector":selector,"text":snapshot}).to_string(),
    )
    .as_str()
    .to_owned()
}

/// Returns the digest binding the supplied choice snapshot to its exact scope and selector. Does
/// not establish current readback.
pub fn choice_snapshot_digest(
    scope: &str,
    selector: &str,
    snapshot: &waypoint_applications::driver::ChoiceSnapshot,
) -> String {
    Sha256Digest::of(
        &serde_json::json!({"scope":scope,"selector":selector,"choice":snapshot}).to_string(),
    )
    .as_str()
    .to_owned()
}

/// Returns the digest of the pending suggestions and any reviewed replacements, preserving the
/// original suggestions-only form when no replacements exist.
/// # Errors
/// Reports serialization failure.
pub fn fill_payload_digest(
    preview: &FormPreview,
    replacements: &ReviewedReplacements,
) -> Result<Sha256Digest, String> {
    let payload = if replacements.is_empty() {
        serde_json::to_string(&preview.suggestions)
    } else {
        serde_json::to_string(&serde_json::json!({"suggestions":preview.suggestions,"reviewed_replacements":replacements}))
    }.map_err(|e| e.to_string())?;
    Ok(Sha256Digest::of(&payload))
}

fn check_existing_value(
    driver: &mut dyn BrowserDriver,
    field: &waypoint_applications::form_mapping::FormField,
    value: &PacketValue,
    scope: &str,
    replacements: &ReviewedReplacements,
) -> Result<(), String> {
    if let Some(expected) = replacements.get(&field.selector) {
        let actual = match (&field.field_type, value) {
            (FormFieldType::Select { .. }, PacketValue::Text(_)) => {
                let snapshot = driver
                    .selected_option_snapshot(&field.selector)
                    .map_err(|error| error.to_string())?;
                selection_snapshot_digest(scope, &field.selector, &snapshot)
            }
            (
                FormFieldType::Text
                | FormFieldType::Number { .. }
                | FormFieldType::Email
                | FormFieldType::TextArea,
                PacketValue::Text(_),
            )
            | (
                FormFieldType::Date
                | FormFieldType::Month
                | FormFieldType::Time
                | FormFieldType::DateTimeLocal,
                PacketValue::Date(_),
            ) => {
                let snapshot = driver
                    .text_value_snapshot(&field.selector)
                    .map_err(|error| error.to_string())?;
                text_snapshot_digest(scope, &field.selector, &snapshot)
            }
            (FormFieldType::MultiSelect { .. }, PacketValue::TextList(_))
            | (FormFieldType::Radio { .. }, PacketValue::Text(_))
            | (FormFieldType::Checkbox, PacketValue::Bool(_)) => {
                let kind = match field.field_type {
                    FormFieldType::MultiSelect { .. } => "multi",
                    FormFieldType::Radio { .. } => "radio",
                    FormFieldType::Checkbox => "checkbox",
                    _ => unreachable!(),
                };
                let snapshot = driver
                    .choice_snapshot(&field.selector, kind)
                    .map_err(|error| error.to_string())?;
                choice_snapshot_digest(scope, &field.selector, &snapshot)
            }
            _ => return Err("Replacement approval does not apply to this field".into()),
        };
        if actual != *expected {
            return Err(format!(
                "{} changed since the existing value was reviewed",
                field.label
            ));
        }
        return Ok(());
    }
    match (&field.field_type, value) {
        (
            FormFieldType::Text
            | FormFieldType::Number { .. }
            | FormFieldType::Email
            | FormFieldType::TextArea,
            PacketValue::Text(text),
        )
        | (
            FormFieldType::Date
            | FormFieldType::Month
            | FormFieldType::Time
            | FormFieldType::DateTimeLocal,
            PacketValue::Date(text),
        ) => driver
            .ensure_text_replaceable(&field.selector, text)
            .map_err(|error| format!("{} needs manual review: {error}", field.label)),
        (FormFieldType::Select { .. }, PacketValue::Text(label)) => driver
            .ensure_choice_replaceable(&BrowserCommand::SelectOption {
                selector: field.selector.clone(),
                label: label.clone(),
            })
            .map_err(|error| format!("{} needs manual review: {error}", field.label)),
        (FormFieldType::MultiSelect { .. }, PacketValue::TextList(labels)) => driver
            .ensure_choice_replaceable(&BrowserCommand::SelectOptions {
                selector: field.selector.clone(),
                labels: labels.clone(),
            })
            .map_err(|error| format!("{} needs manual review: {error}", field.label)),
        (FormFieldType::Radio { .. }, PacketValue::Text(label)) => driver
            .ensure_choice_replaceable(&BrowserCommand::SelectRadio {
                selector: field.selector.clone(),
                label: label.clone(),
            })
            .map_err(|error| format!("{} needs manual review: {error}", field.label)),
        (FormFieldType::Checkbox, PacketValue::Bool(value)) => driver
            .ensure_choice_replaceable(&BrowserCommand::Fill {
                selector: field.selector.clone(),
                value: PacketValue::Bool(*value),
            })
            .map_err(|error| format!("{} needs manual review: {error}", field.label)),
        _ => Ok(()),
    }
}

/// Checks the proposed `preview` values against the current `driver` page.
/// Binds explicitly reviewed `replacements` to the given review `scope`.
/// Runs before commands or approval consumption.
///
/// # Errors
/// A field cannot be found, its existing value changed, or the browser could
/// not confirm the value can be replaced.
pub fn preflight_existing_values(
    driver: &mut dyn BrowserDriver,
    preview: &FormPreview,
    scope: &str,
    replacements: &ReviewedReplacements,
) -> Result<(), String> {
    for mapping in &preview.suggestions {
        let field = preview
            .schema
            .fields
            .iter()
            .find(|field| field.selector == mapping.field_selector)
            .ok_or("Reviewed field is unavailable")?;
        check_existing_value(driver, field, &mapping.value, scope, replacements)?;
    }
    Ok(())
}

/// Apply only the exact reviewed mappings, using one prefill grant. This path
/// has no submit or arbitrary click operation. The caller must keep the same
/// browser session and acquire permission for the actual destination first.
#[cfg(test)]
pub fn apply_reviewed_text_fields(
    ws: &mut Workspace,
    job_id: &JobIdentityId,
    driver: &mut dyn BrowserDriver,
    url: &str,
    preview: &FormPreview,
    grant: &mut ApprovalGrant,
    context: FillContext<'_>,
) -> Result<usize, String> {
    apply_reviewed_text_fields_with_replacements(
        ws,
        job_id,
        driver,
        url,
        (preview, &ReviewedReplacements::new(), None),
        grant,
        context,
    )
    .map_err(|error| error.to_string())
}

/// Recovery decisions must survive changes to the user-facing explanation.
#[derive(Debug)]
pub(crate) enum FillError {
    ReviewInvalidated(String),
    FormChanged { started: bool },
    QuestionsAdded(Box<waypoint_applications::driver::LiveForm>, usize),
    Network { observed: bool },
    Other(String),
}

impl std::fmt::Display for FillError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReviewInvalidated(reason) => f.write_str(reason),
            Self::QuestionsAdded(..) => f.write_str("The form changed after filling; additional questions need a new review"),
            Self::FormChanged { started } => {
                let phase = if *started { "after filling" } else { "before filling" };
                write!(f, "The form changed {phase}; inspect the fields and review it again")
            }
            Self::Network { observed: true } => f.write_str("A non-GET/HEAD request or outgoing WebSocket frame was observed during filling; stopped before the next field. Its purpose and delivery are unknown"),
            Self::Network { observed: false } => f.write_str("Network observation was unavailable during filling; requests may have occurred"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

impl From<String> for FillError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<&str> for FillError {
    fn from(message: &str) -> Self {
        Self::Other(message.to_owned())
    }
}

/// Applies the `review` for `job_id` at `url` to the current `driver` page.
/// The review carries the inspected preview, approved replacement snapshots,
/// and optional saved listing binding. Records the consumed `grant` in `ws`
/// before entering values and records field outcomes in `context.completed`.
/// Rechecks the inspected structure before each mapping. Reads the current
/// listing, eligibility and duplicate hold together before authorization,
/// immediately before each edit and after final readback. No database
/// transaction spans browser I/O. Returns the mapping count on success.
///
/// # Errors
/// A stale role, page, approval or preflight value blocks fill. A failure
/// after consumption can leave a partial field record and entered values for
/// manual review. The caller should retain that record before any retry.
pub fn apply_reviewed_text_fields_with_replacements(
    ws: &mut Workspace,
    job_id: &JobIdentityId,
    driver: &mut dyn BrowserDriver,
    url: &str,
    review: (
        &FormPreview,
        &ReviewedReplacements,
        Option<&crate::saved_listing_binding::SavedListingBinding>,
    ),
    grant: &mut ApprovalGrant,
    context: FillContext<'_>,
) -> Result<usize, FillError> {
    let (preview, replacements, listing_binding) = review;
    let FillContext {
        intent,
        packet_digest,
        source_reviewed,
        timestamp,
        completed,
    } = context;
    if grant.operation != GrantOperation::Prefill {
        return Err("A prefill grant is required".into());
    }
    // Browser reads can outlive a workspace revision. Each check takes a new
    // short snapshot and releases it before any browser operation.
    let checked_job = |ws: &Workspace| {
        ws.read_snapshot(|ws| -> Result<_, crate::request_error::RequestError> {
            let job = ws.job(job_id)?.ok_or("Job not found")?;
            if !crate::form_review_current(ws, &job, url, listing_binding)? {
                return Err("Job or destination changed; review again".into());
            }
            if ws.has_duplicate_hold(job_id)? {
                return Err(
                    "Review possible duplicate jobs before filling this application".into(),
                );
            }
            Ok(job)
        })
        .map_err(|error| FillError::ReviewInvalidated(error.to_string()))
    };
    let job = checked_job(ws)?;
    if !source_reviewed {
        return Err("Destination review is required".into());
    }
    let fresh = driver.inspect_current().map_err(|e| e.to_string())?;
    if driver.review_binding_changed()
        || !same_reviewable_walls(preview, &fresh.walls)
        || fresh.schema != preview.schema
        || fresh.origin != preview.schema.origin
    {
        return Err(FillError::FormChanged { started: false });
    }
    crate::form_links::check_job_and_destination(&job.source, &fresh.origin, Operation::Prefill)?;
    let mut seen = std::collections::HashSet::new();
    for mapping in &preview.suggestions {
        if !seen.insert(&mapping.field_selector) {
            return Err("Duplicate field mapping".into());
        }
        let field = fresh
            .schema
            .fields
            .iter()
            .find(|f| f.selector == mapping.field_selector)
            .ok_or("Unknown field")?;
        if let (FormFieldType::Number { min, max, .. }, PacketValue::Text(value)) =
            (&field.field_type, &mapping.value)
        {
            if waypoint_applications::form_mapping::valid_number(value)
                && !number_within_known_bounds(value, min.as_deref(), max.as_deref())
            {
                return Err(
                    "A numeric answer is outside the observed range; review it before filling"
                        .into(),
                );
            }
            if waypoint_applications::form_mapping::valid_number(value) {
                driver
                    .check_numeric_candidate(&field.selector, value)
                    .map_err(|e| e.to_string())?;
            }
        }
        let valid = match (&field.field_type, &mapping.value) {
            (FormFieldType::Number { .. }, PacketValue::Text(value)) => {
                waypoint_applications::form_mapping::valid_number(value)
            }
            (
                FormFieldType::Text | FormFieldType::Email | FormFieldType::TextArea,
                PacketValue::Text(text),
            ) => waypoint_applications::form_mapping::text_fits_field(field, text),
            (FormFieldType::Date, PacketValue::Date(value)) => {
                waypoint_applications::form_mapping::valid_iso_date(value)
            }
            (FormFieldType::Month, PacketValue::Date(value)) => {
                waypoint_applications::form_mapping::valid_iso_month(value)
            }
            (FormFieldType::Time, PacketValue::Date(value)) => {
                waypoint_applications::form_mapping::valid_iso_time(value)
            }
            (FormFieldType::DateTimeLocal, PacketValue::Date(value)) => {
                waypoint_applications::form_mapping::valid_iso_datetime_local(value)
            }
            (FormFieldType::Checkbox, PacketValue::Bool(_)) => true,
            (FormFieldType::MultiSelect { options }, PacketValue::TextList(values)) => {
                waypoint_applications::form_mapping::valid_multi_select(options, values)
            }
            (
                FormFieldType::Select { options } | FormFieldType::Radio { options },
                PacketValue::Text(value),
            ) => {
                options
                    .iter()
                    .filter(|option| option.trim().eq_ignore_ascii_case(value.trim()))
                    .count()
                    == 1
            }
            _ => false,
        };
        if field.sensitive || preview.model_review_selectors.contains(&field.selector) || !valid {
            return Err("Field requires manual handling".into());
        }
        if let (
            FormFieldType::Text | FormFieldType::Email | FormFieldType::TextArea,
            PacketValue::Text(value),
        ) = (&field.field_type, &mapping.value)
        {
            driver
                .check_text_candidate(&field.selector, value)
                .map_err(|e| e.to_string())?;
        }
        if let (
            FormFieldType::Date
            | FormFieldType::Month
            | FormFieldType::Time
            | FormFieldType::DateTimeLocal,
            PacketValue::Date(value),
        ) = (&field.field_type, &mapping.value)
        {
            driver
                .check_temporal_candidate(&field.selector, value)
                .map_err(|e| e.to_string())?;
        }
        check_existing_value(driver, field, &mapping.value, intent.as_str(), replacements)?;
    }
    let payload_digest = fill_payload_digest(preview, replacements)?;
    let schema_digest = Sha256Digest::of(&fresh.schema.schema_hash_input());
    let network_count = driver
        .observed_non_read_requests()
        .map_err(|_| "Network observation was unavailable before filling".to_string())?
        .ok_or("Network observation was unavailable before filling")?;
    checked_job(ws)?;
    grant
        .authorize(
            intent,
            &payload_digest,
            packet_digest,
            &schema_digest,
            &fresh.origin,
            false,
        )
        .map_err(|e| e.to_string())?;
    ws.record_consumed_prefill_grant(&waypoint_store::prefill_grants::PrefillGrantRecord {
        id: grant.id.as_str().to_owned(),
        job_id: job_id.as_str().to_owned(),
        intent_id: intent.as_str().to_owned(),
        payload_hash: payload_digest.as_str().to_owned(),
        profile_hash: packet_digest.as_str().to_owned(),
        schema_hash: schema_digest.as_str().to_owned(),
        destination: fresh.origin.clone(),
        created_at: timestamp,
    })
    .map_err(|e| e.to_string())?;
    for (index, mapping) in preview.suggestions.iter().enumerate() {
        // A lengthy preflight or a prior input can relabel a control
        // without changing its selector or existing value.
        verify_batch_structure(driver, preview, &fresh, index != 0)?;
        let field = fresh
            .schema
            .fields
            .iter()
            .find(|f| f.selector == mapping.field_selector)
            .ok_or("Unknown field")?;
        check_existing_value(driver, field, &mapping.value, intent.as_str(), replacements)?;
        let command = match (&field.field_type, &mapping.value) {
            (FormFieldType::MultiSelect { .. }, PacketValue::TextList(labels)) => {
                BrowserCommand::SelectOptions {
                    selector: mapping.field_selector.clone(),
                    labels: labels.clone(),
                }
            }
            (FormFieldType::Select { .. }, PacketValue::Text(label)) => {
                BrowserCommand::SelectOption {
                    selector: mapping.field_selector.clone(),
                    label: label.clone(),
                }
            }
            (FormFieldType::Radio { .. }, PacketValue::Text(label)) => {
                BrowserCommand::SelectRadio {
                    selector: mapping.field_selector.clone(),
                    label: label.clone(),
                }
            }
            _ => BrowserCommand::Fill {
                selector: mapping.field_selector.clone(),
                value: mapping.value.clone(),
            },
        };
        // Poll again after inspection to include late events from a previous input.
        verify_batch_network(driver, network_count)?;
        execute_and_verify_field(driver, preview, field, &command, completed, || {
            checked_job(ws).map(|_| ())
        })?;
        #[cfg(all(test, windows))]
        if let Some(change) = AFTER_REVIEWED_FIELD.take() {
            change();
        }
        verify_batch_network(driver, network_count)?;
    }
    // Check again after all writes because later fields can change earlier ones.
    for mapping in &preview.suggestions {
        verify_filled_field(driver, preview, &mapping.field_selector)
            .map_err(|error| format!("After filling, {error}"))?;
    }
    verify_batch_structure(driver, preview, &fresh, true)?;
    verify_batch_network(driver, network_count)?;
    checked_job(ws)?;
    Ok(preview.suggestions.len())
}

#[cfg(all(test, windows))]
thread_local! {
    pub(crate) static AFTER_REVIEWED_FIELD: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

fn verify_batch_network(driver: &mut dyn BrowserDriver, baseline: u64) -> Result<(), FillError> {
    match driver.observed_non_read_requests() {
        Ok(Some(count)) if count == baseline => Ok(()),
        Ok(Some(count)) if count > baseline => Err(FillError::Network { observed: true }),
        _ => Err(FillError::Network { observed: false }),
    }
}

fn verify_batch_structure(
    driver: &mut dyn BrowserDriver,
    preview: &FormPreview,
    approved: &waypoint_applications::driver::LiveForm,
    started: bool,
) -> Result<(), FillError> {
    let phase = if started {
        "after filling"
    } else {
        "before filling"
    };
    let fresh = driver.inspect_current().map_err(|error| {
        format!("The form could not be inspected {phase}; review it manually: {error}")
    })?;
    if driver.review_binding_changed()
        || fresh.origin != preview.schema.origin
        || fresh.schema != preview.schema
        || fresh.independent_fields != approved.independent_fields
        || !same_reviewable_walls(preview, &fresh.walls)
    {
        if started {
            if let Some(count) = waypoint_browser::review_addition(approved, &fresh) {
                return Err(FillError::QuestionsAdded(Box::new(fresh), count));
            }
        }
        return Err(FillError::FormChanged { started });
    }
    Ok(())
}

fn execute_and_verify_field(
    driver: &mut dyn BrowserDriver,
    preview: &FormPreview,
    field: &waypoint_applications::form_mapping::FormField,
    command: &BrowserCommand,
    completed: &mut Vec<Value>,
    before_write: impl FnOnce() -> Result<(), FillError>,
) -> Result<(), FillError> {
    // Avoid generating input/change events when the exact reviewed value is
    // already visible and valid. Verification remains required and the field
    // stays in the completed set for subsequent checks.
    if verify_filled_field(driver, preview, &field.selector).is_ok() {
        completed.push(serde_json::json!({"selector":field.selector,"label":field.label,"already_matching":true,"verified":true}));
        return Ok(());
    }
    before_write()?;
    driver.execute(command).map_err(|e| {
        format!(
            "Prefill stopped at {}; review the form: {e}",
            field_review_label(&preview.schema, field)
        )
    })?;
    completed
        .push(serde_json::json!({"selector":field.selector,"label":field.label,"verified":false}));
    verify_filled_field(driver, preview, &field.selector)
        .map_err(|error| format!("After filling, {error}"))?;
    if let Some(last) = completed.last_mut() {
        last["verified"] = serde_json::json!(true);
    }
    Ok(())
}

/// Bounded live-value check after navigation. A failure or budget cutoff is
/// explicit; remaining fields are not counted as verified.
pub struct CompletedFieldCheck {
    pub selected_retained: bool,
    pub verified: usize,
    pub unverified: usize,
    pub failed_labels: Vec<String>,
    /// Fixed native-constraint categories only; never an entered value.
    pub failed_details: Vec<String>,
}

/// Rechecks `selected` first, then the other selectors from the session's
/// `completed` list in order. Callers supply unique selectors including
/// `selected`. Compares current `driver` values with `preview` and reports
/// verified, failed and remaining coverage. Stops on the first failure or when
/// the eight-second check budget is reached between browser reads.
pub fn verify_completed_fields(
    driver: &mut dyn BrowserDriver,
    preview: &FormPreview,
    completed: &[String],
    selected: &str,
) -> CompletedFieldCheck {
    let start = std::time::Instant::now();
    verify_completed_fields_while(driver, preview, completed, selected, || {
        start.elapsed() < std::time::Duration::from_secs(8)
    })
}

/// Check each distinct control once. An inconsistent inventory cannot establish
/// coverage, even if the driver could read the selected field successfully.
fn verify_completed_fields_while(
    driver: &mut dyn BrowserDriver,
    preview: &FormPreview,
    completed: &[String],
    selected: &str,
    mut has_time: impl FnMut() -> bool,
) -> CompletedFieldCheck {
    let mut unique = HashSet::new();
    if !completed
        .iter()
        .all(|s| !s.is_empty() && unique.insert(s.as_str()))
        || !unique.contains(selected)
    {
        return CompletedFieldCheck {
            selected_retained: false,
            verified: 0,
            unverified: completed.len(),
            failed_labels: Vec::new(),
            failed_details: Vec::new(),
        };
    }
    let mut checked = 0usize;
    let mut verified = 0usize;
    let mut selected_retained = false;
    let mut failed_labels = Vec::new();
    let mut failed_details = Vec::new();
    for selector in std::iter::once(selected).chain(
        completed
            .iter()
            .map(String::as_str)
            .filter(|item| *item != selected),
    ) {
        if !has_time() {
            break;
        }
        checked += 1;
        let result = verify_filled_field(driver, preview, selector);
        let valid = result.is_ok();
        if selector == selected {
            selected_retained = valid;
        }
        if valid {
            verified += 1;
        } else {
            let label = preview
                .schema
                .fields
                .iter()
                .find(|field| field.selector == selector)
                .map(|field| field_review_label(&preview.schema, field))
                .unwrap_or_else(|| "Unknown field".into());
            if let Err(error) = result {
                if let Some(reason) = native_constraint_detail(&error) {
                    failed_details.push(format!("{label}: {reason}"));
                }
            }
            failed_labels.push(label);
            // A changed field or disconnected browser requires manual review;
            // do not spend the remaining budget repeatedly querying a broken page.
            break;
        }
    }
    CompletedFieldCheck {
        selected_retained,
        verified,
        unverified: completed.len().saturating_sub(checked),
        failed_labels,
        failed_details,
    }
}

fn native_constraint_detail(error: &str) -> Option<&'static str> {
    let (_, reason) =
        error.rsplit_once("A previously filled field failed a browser constraint: ")?;
    match reason {
        "a value is required" => Some("a value is required"),
        "the value does not match the expected type" => {
            Some("the value does not match the expected type")
        }
        "the value does not match the required format" => {
            Some("the value does not match the required format")
        }
        "the value is too short" => Some("the value is too short"),
        "the value is too long" => Some("the value is too long"),
        "the value is below the allowed minimum" => Some("the value is below the allowed minimum"),
        "the value is above the allowed maximum" => Some("the value is above the allowed maximum"),
        "the value does not match the allowed increment" => {
            Some("the value does not match the allowed increment")
        }
        "the browser cannot interpret the value" => Some("the browser cannot interpret the value"),
        "the site supplied a custom validation error" => {
            Some("the site supplied a custom validation error")
        }
        "the browser reports invalid input" => Some("the browser reports invalid input"),
        _ => None,
    }
}

/// Confirm a completed answer remains in the current field without changing it.
pub fn verify_filled_field(
    driver: &mut dyn BrowserDriver,
    preview: &FormPreview,
    selector: &str,
) -> Result<(), String> {
    let field = preview
        .schema
        .fields
        .iter()
        .find(|field| field.selector == selector)
        .ok_or("Completed field is no longer in the reviewed form")?;
    let mapping = preview
        .suggestions
        .iter()
        .find(|mapping| mapping.field_selector == selector)
        .ok_or("Reviewed answer is unavailable")?;
    let checked = match (&field.field_type, &mapping.value) {
        (
            FormFieldType::Text
            | FormFieldType::Number { .. }
            | FormFieldType::Email
            | FormFieldType::TextArea,
            PacketValue::Text(value),
        )
        | (
            FormFieldType::Date
            | FormFieldType::Month
            | FormFieldType::Time
            | FormFieldType::DateTimeLocal,
            PacketValue::Date(value),
        ) => driver.verify_text_value(selector, value),
        (FormFieldType::MultiSelect { .. }, PacketValue::TextList(labels)) => {
            driver.verify_choice(&BrowserCommand::SelectOptions {
                selector: selector.into(),
                labels: labels.clone(),
            })
        }
        (FormFieldType::Select { .. }, PacketValue::Text(label)) => {
            driver.verify_choice(&BrowserCommand::SelectOption {
                selector: selector.into(),
                label: label.clone(),
            })
        }
        (FormFieldType::Radio { .. }, PacketValue::Text(label)) => {
            driver.verify_choice(&BrowserCommand::SelectRadio {
                selector: selector.into(),
                label: label.clone(),
            })
        }
        (FormFieldType::Checkbox, PacketValue::Bool(value)) => {
            driver.verify_choice(&BrowserCommand::Fill {
                selector: selector.into(),
                value: PacketValue::Bool(*value),
            })
        }
        _ => {
            return Err(format!(
                "{} needs manual verification",
                field_review_label(&preview.schema, field)
            ))
        }
    };
    checked.map_err(|error| {
        format!(
            "{} needs review: {error}",
            field_review_label(&preview.schema, field)
        )
    })
}

#[cfg(test)]
pub fn inspect_and_suggest(
    driver: &mut dyn BrowserDriver,
    inference: &mut dyn Inference,
    url: &str,
    profile: &Value,
) -> Result<FormPreview, String> {
    let live = driver.open(url).map_err(|e| e.to_string())?;
    suggest_for_live_form(live, inference, profile)
}

/// Builds review suggestions for the inspected `live` form from the saved
/// `profile`. Uses `inference` when available and exact labels or standard
/// autocomplete hints if planning fails. Returns the schema, proposals and
/// manual review obligations for the caller to present.
pub fn suggest_for_live_form(
    live: waypoint_applications::driver::LiveForm,
    inference: &mut dyn Inference,
    profile: &Value,
) -> Result<FormPreview, String> {
    build_preview(live, Some(inference), profile, "", None).map(|(preview, _)| preview)
}

/// Proposals for the contained rehearsal. A failed model call must not silently
/// become an exact-label execution plan. Native/visual checks still authorize
/// no live action, and the caller keeps the original form for identity checks.
#[cfg(any(windows, test))]
pub(crate) fn suggest_for_recorded_form(
    live: waypoint_applications::driver::LiveForm,
    inference: &mut dyn Inference,
    profile: &Value,
    scope: &ContactPlanningScope,
) -> Result<(FormPreview, HashSet<String>), String> {
    build_preview(live, Some(inference), profile, "", Some(scope))
}

/// Builds a `live` review from the `profile` using exact labels or standard
/// autocomplete hints. Includes `reason` when the preview uses those fallback
/// suggestions.
pub fn suggest_without_model(
    live: waypoint_applications::driver::LiveForm,
    profile: &Value,
    reason: &str,
) -> Result<FormPreview, String> {
    build_preview(live, None, profile, reason, None).map(|(preview, _)| preview)
}

/// Returns whether the observed form is empty or has a wall outside the existing reviewable
/// mapping categories. This is not fill or submission authorization.
pub(crate) fn mapping_blocked(live: &waypoint_applications::driver::LiveForm) -> bool {
    live.schema.fields.is_empty()
        || live.walls.iter().any(|wall| {
            wall != "captcha present"
                && wall != "ambiguous form controls need manual review"
                && !is_custom_review(wall)
        })
}

fn build_preview(
    live: waypoint_applications::driver::LiveForm,
    inference: Option<&mut dyn Inference>,
    profile: &Value,
    no_model_reason: &str,
    recorded_scope: Option<&ContactPlanningScope>,
) -> Result<(FormPreview, HashSet<String>), String> {
    let unscoped = ContactPlanningScope::default();
    let scope = recorded_scope.unwrap_or(&unscoped);
    let has_captcha = live.walls.iter().any(|wall| wall == "captcha present");
    let has_ambiguity = live
        .walls
        .iter()
        .any(|wall| wall == "ambiguous form controls need manual review");
    let blocked = mapping_blocked(&live);
    let mut manual_review = live.walls;
    if manual_review
        .iter()
        .any(|wall| wall == "a required hidden control needs manual review")
    {
        manual_review.push("A required control is hidden. It may belong to another step or to a custom widget; inspect the visible browser and review all steps before proceeding.".into());
    }
    if blocked && !live.schema.fields.is_empty() {
        manual_review.push("Field suggestions were not attempted because the page has a blocking inspection warning. Resolve the warning and inspect again.".into());
    }
    if has_captcha && !blocked {
        manual_review.push("CAPTCHA integration detected. Suggestions are for review only; inspect the page again after resolving the obstacle before filling.".into());
    }
    if has_ambiguity && !blocked {
        manual_review.push("Some form controls are ambiguous. Suggestions are for review only; inspect the page again before filling.".into());
    }
    if live.schema.fields.is_empty() {
        manual_review.push("No form fields were detected; navigation, login, an embedded frame, or manual review may be required".into());
        if manual_review
            .iter()
            .any(|wall| wall.contains("A field may be obscured, clipped or transparent"))
        {
            manual_review.push("Some pages reveal fields as you scroll. Open the visible browser, scroll to the form and inspect again; an overlay or another issue may also be responsible.".into());
        }
    }
    if live.schema.multi_step {
        manual_review.push("A possible multi-step application was detected. Inspect each section manually; later steps and submission status are unknown".into());
    }
    let mut model_review_selectors: std::collections::HashSet<String> = live
        .schema
        .fields
        .iter()
        .filter(|field| crate::suggestions::credential_autocomplete(field))
        .map(|field| field.selector.clone())
        .collect();
    if !model_review_selectors.is_empty() {
        manual_review.push("Sign-in or authentication fields require manual review.".into());
    }
    if blocked {
        crate::suggestions::hold_address_history(
            &live.schema,
            &mut model_review_selectors,
            &mut manual_review,
        );
    }
    model_review_selectors.extend(scope.deferred.iter().cloned());
    let mut candidate_decisions = HashSet::new();
    let mut suggestions = if !blocked {
        let mapped = match inference {
            Some(inference) => {
                crate::suggestions::plan_contacts(inference, &live.schema, profile, scope)
            }
            None => Err(no_model_reason.to_owned()),
        };
        match mapped {
            Ok(plan) => {
                model_review_selectors.extend(plan.review_selectors);
                manual_review.extend(plan.warnings);
                candidate_decisions = plan.candidate_decisions;
                plan.suggestions
            }
            Err(error) => {
                if recorded_scope.is_some() {
                    return Err(error);
                }
                crate::suggestions::hold_address_history(
                    &live.schema,
                    &mut model_review_selectors,
                    &mut manual_review,
                );
                manual_review.push(format!(
                    "{error}; only exact labels or standard autocomplete hints are suggested"
                ));
                if crate::suggestions::missing_full_name_for_form(&live.schema, profile) {
                    manual_review.push("This form asks for a full name, but your profile has no full name for applications. Enter it in Personal details or handle the field manually.".into());
                }
                match crate::suggestions::suggest_exact(&live.schema, profile) {
                    Ok(items) => items,
                    Err(fallback_error) => {
                        manual_review.push(format!(
                            "Automatic field suggestions are unavailable: {fallback_error}. Continue manually."
                        ));
                        Vec::new()
                    }
                }
            }
        }
    } else {
        vec![]
    };
    // A blank contact decision is not evidence that the section belongs to
    // the applicant. Keep the same subject boundary for every answer source,
    // including the offline exact-match fallback and recorded forms.
    let mut other_person = HashSet::new();
    for field in &live.schema.fields {
        if field
            .context
            .sections
            .iter()
            .any(|section| crate::suggestions::names_other_person(&section.label))
        {
            other_person.insert(field.selector.as_str());
            candidate_decisions.remove(&field.selector);
            if model_review_selectors.insert(field.selector.clone()) {
                manual_review.push(format!(
                    "Check whose details are requested before answering: {}",
                    field_review_label(&live.schema, field)
                ));
            }
        }
    }
    suggestions.retain(|mapping| {
        if other_person.contains(mapping.field_selector.as_str()) {
            return false;
        }
        let Some(field) = live
            .schema
            .fields
            .iter()
            .find(|field| field.selector == mapping.field_selector)
        else {
            return true;
        };
        if let PacketValue::Text(text) = &mapping.value {
            if matches!(
                field.field_type,
                FormFieldType::Text
                    | FormFieldType::Number { .. }
                    | FormFieldType::Email
                    | FormFieldType::TextArea
            ) && !waypoint_applications::form_mapping::text_fits_field(field, text)
            {
                let too_short = !text.is_empty()
                    && field
                        .min_length_utf16
                        .is_some_and(|minimum| text.encode_utf16().count() < minimum as usize);
                let reason = if too_short {
                    "Suggested value is shorter than field minimum: "
                } else {
                    "Suggested value exceeds field limit: "
                };
                manual_review.push(format!(
                    "{reason}{}",
                    field_review_label(&live.schema, field)
                ));
                return false;
            }
        }
        true
    });
    let mut preview = FormPreview {
        schema: live.schema,
        suggestions,
        manual_review,
        model_review_selectors,
    };
    refresh_required_review_with_verified(&mut preview, &scope.verified);
    Ok((preview, candidate_decisions))
}

/// Recomputes required-field review warnings from the pending schema and valid reviewed mappings,
/// without live readback.
pub fn refresh_required_review(preview: &mut FormPreview) {
    refresh_required_review_with_verified(preview, &HashSet::new());
}

fn refresh_required_review_with_verified(preview: &mut FormPreview, verified: &HashSet<String>) {
    let labels = ReviewLabels::new(&preview.schema);
    let valid_selectors: HashSet<_> = preview
        .schema
        .fields
        .iter()
        .filter(|field| {
            verified.contains(&field.selector) || has_valid_reviewed_mapping(preview, field)
        })
        .map(|field| field.selector.clone())
        .collect();
    let field_warnings: std::collections::HashSet<_> = preview
        .schema
        .fields
        .iter()
        .filter(|field| field.required)
        .flat_map(|field| {
            [
                format!("Required field needs review: {}", field.label),
                format!("Required field needs review: {}", labels.display(field)),
            ]
        })
        .chain(
            preview
                .schema
                .fields
                .iter()
                .filter(|field| matches!(field.field_type, FormFieldType::Number { .. }))
                .map(|field| {
                    format!(
                        "Suggested number is outside the observed range: {}",
                        labels.display(field)
                    )
                }),
        )
        .chain(
            preview
                .schema
                .fields
                .iter()
                .filter(|field| matches!(field.field_type, FormFieldType::Email))
                .map(|field| format!("Email address needs an @: {}", labels.display(field))),
        )
        .collect();
    preview.manual_review.retain(|reason| {
        // The aggregate suggestion diagnostic is replaced by the field-specific
        // coverage below, which can be refreshed after a user edits a mapping.
        if reason.ends_with(" required field(s) have no suggestion and need manual review") {
            return false;
        }
        if field_warnings.contains(reason) {
            return false;
        }
        // Match the entire generated warning to a field, then require every
        // same-label field to be answered before clearing it.
        if let Some(field) = preview.schema.fields.iter().find(|field| {
            reason
                .strip_suffix(crate::suggestions::MATCHING_PROFILE_HINT)
                .unwrap_or(reason)
                == crate::suggestions::invalid_suggestion_warning(field)
                || *reason
                    == format!(
                        "Invalid or duplicate suggestion needs review: {}",
                        field.label
                    )
        }) {
            let all_answered = preview
                .schema
                .fields
                .iter()
                .filter(|other| other.label == field.label)
                .all(|other| valid_selectors.contains(&other.selector));
            if all_answered {
                return false;
            }
        }
        for prefix in [
            "Conflicting suggestions need review: ",
            "Suggested value exceeds field limit: ",
            "Suggested value is shorter than field minimum: ",
        ] {
            if let Some(label) = reason.strip_prefix(prefix) {
                if !preview
                    .schema
                    .fields
                    .iter()
                    .any(|field| field.label == label)
                {
                    if let Some(field) = preview
                        .schema
                        .fields
                        .iter()
                        .find(|field| field.label != label && labels.display(field) == label)
                    {
                        return !valid_selectors.contains(&field.selector);
                    }
                }
                let fields: Vec<_> = preview
                    .schema
                    .fields
                    .iter()
                    .filter(|field| field.label == label)
                    .collect();
                if !fields.is_empty()
                    && fields
                        .iter()
                        .all(|field| valid_selectors.contains(&field.selector))
                {
                    return false;
                }
            }
        }
        true
    });
    preview.manual_review.extend(
        preview
            .schema
            .fields
            .iter()
            .filter(|field| field.required && !valid_selectors.contains(&field.selector))
            .map(|field| format!("Required field needs review: {}", labels.display(field))),
    );
    for field in &preview.schema.fields {
        if matches!(field.field_type, FormFieldType::Email)
            && preview.suggestions.iter().any(|mapping| {
                mapping.field_selector == field.selector
                    && matches!(&mapping.value, PacketValue::Text(text) if !text.trim().is_empty() && !text.contains('@'))
            })
        {
            preview.manual_review.push(format!("Email address needs an @: {}", labels.display(field)));
        }
    }
    for field in &preview.schema.fields {
        let FormFieldType::Number { min, max, .. } = &field.field_type else {
            continue;
        };
        let mut mappings = preview
            .suggestions
            .iter()
            .filter(|mapping| mapping.field_selector == field.selector);
        let Some(PacketValue::Text(value)) = mappings.next().map(|mapping| &mapping.value) else {
            continue;
        };
        if mappings.next().is_none()
            && waypoint_applications::form_mapping::valid_number(value)
            && !number_within_known_bounds(value, min.as_deref(), max.as_deref())
        {
            preview.manual_review.push(format!(
                "Suggested number is outside the observed range: {}",
                labels.display(field)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use waypoint_applications::driver::{DriverError, LiveForm, SiteAck};
    use waypoint_applications::form_mapping::BrowserCommand;
    use waypoint_domain::ApplicationState;
    use waypoint_inference::{CapabilityReport, InferenceError, UsageReport};

    #[test]
    fn recorded_profile_matching_keeps_failure_review_and_constraints_authoritative() {
        struct ContactModel {
            fail: bool,
            manual: bool,
        }
        impl Inference for ContactModel {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }
            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                if self.fail {
                    return Err(InferenceError::Cancelled);
                }
                Ok((
                    json!({"mappings":[{"selector":"#candidate","profile_key":"first_name"}],
                    "manual_review":if self.manual {vec!["#candidate"]} else {vec![]}}),
                    UsageReport {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        wall_time_ms: 0,
                    },
                ))
            }
        }
        let live = LiveForm {
            origin: "https://fixture.invalid".into(),
            independent_fields: None,
            walls: vec![],
            schema: FormSchema {
                origin: "https://fixture.invalid".into(),
                multi_step: false,
                steps: 1,
                fields: vec![waypoint_applications::form_mapping::FormField {
                    selector: "#candidate".into(),
                    label: "First name".into(),
                    field_type: FormFieldType::Text,
                    required: true,
                    sensitive: false,
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: Some("given-name".into()),
                    context: Default::default(),
                }],
            },
        };
        let profile = json!({"first_name":"Avery"});
        let scope = ContactPlanningScope::default();
        for (fail, manual, expected) in [(false, false, 1), (false, true, 0), (true, false, 0)] {
            let (plan, _) = suggest_for_recorded_form(
                live.clone(),
                &mut ContactModel { fail, manual },
                &profile,
                &scope,
            )
            .unwrap();
            assert_eq!(
                plan.schema, live.schema,
                "The execution identity must not be masked for review"
            );
            assert_eq!(plan.suggestions.len(), expected);
            if fail || manual {
                assert!(plan.model_review_selectors.contains("#candidate"));
                assert!(!plan.manual_review.is_empty());
            }
        }
        // Even a confident applicant mapping must not cross a section
        // boundary. Some snapshots keep the heading separate from the label.
        for (heading, held) in [
            ("Emergency contact", true),
            ("Références", true),
            ("Applicant", false),
            ("Current employment", false),
        ] {
            let mut grouped = live.clone();
            grouped.schema.fields[0].context.sections.push(
                waypoint_applications::form_mapping::FormSection {
                    id: "group:2".into(),
                    label: heading.into(),
                    inferred: false,
                },
            );
            let offline = suggest_without_model(grouped.clone(), &profile, "Offline").unwrap();
            let (assisted, decisions) = suggest_for_recorded_form(
                grouped,
                &mut ContactModel {
                    fail: false,
                    manual: false,
                },
                &profile,
                &scope,
            )
            .unwrap();
            assert!(decisions.is_empty());
            for preview in [offline, assisted] {
                assert_eq!(
                    preview.model_review_selectors.contains("#candidate"),
                    held,
                    "{heading}"
                );
                assert_eq!(preview.suggestions.is_empty(), held, "{heading}");
            }
        }
        let mut constrained = live.clone();
        constrained.schema.fields[0].max_length_utf16 = Some(4);
        let (plan, _) = suggest_for_recorded_form(
            constrained.clone(),
            &mut ContactModel {
                fail: false,
                manual: false,
            },
            &profile,
            &scope,
        )
        .unwrap();
        assert!(plan.suggestions.is_empty());
        assert_eq!(plan.schema, constrained.schema);
        assert!(plan
            .manual_review
            .iter()
            .any(|w| w.contains("exceeds field limit")));
        let mut duplicate = live.clone();
        duplicate.schema.fields.push(live.schema.fields[0].clone());
        let scope = ContactPlanningScope {
            verified: HashSet::from(["#candidate".to_owned()]),
            ..ContactPlanningScope::default()
        };
        let (replan, _) = suggest_for_recorded_form(
            live.clone(),
            &mut ContactModel {
                fail: true,
                manual: false,
            },
            &profile,
            &scope,
        )
        .unwrap();
        assert_eq!(replan.schema, live.schema);
        assert!(replan.suggestions.is_empty());
        assert!(!replan
            .manual_review
            .iter()
            .any(|warning| warning.contains("Required field needs review")));
        assert!(suggest_for_recorded_form(
            duplicate.clone(),
            &mut ContactModel {
                fail: false,
                manual: false
            },
            &profile,
            &scope
        )
        .is_err());
        // The existing informational preview keeps its explicit exact fallback;
        // it is not silently promoted into the contained execution path.
        assert!(suggest_for_live_form(
            duplicate,
            &mut ContactModel {
                fail: false,
                manual: false
            },
            &profile
        )
        .is_ok());
    }

    #[test]
    fn incomplete_email_stays_in_review_until_corrected() {
        let field = waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: "#email".into(),
            label: "Email".into(),
            field_type: FormFieldType::Email,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: Some("email".into()),
        };
        let mut preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![field],
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![ProposedMapping {
                field_selector: "#email".into(),
                value: PacketValue::Text("incomplete".into()),
            }],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        refresh_required_review(&mut preview);
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Email address needs an @: Email"));
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Required field needs review: Email"));
        preview.suggestions[0].value = PacketValue::Text("avery@example.invalid".into());
        refresh_required_review(&mut preview);
        assert!(preview.manual_review.is_empty());
    }

    #[test]
    fn hidden_required_control_explains_review_without_changing_wall_binding() {
        let wall = "a required hidden control needs manual review".to_string();
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.invalid".into(),
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: true,
                steps: 2,
            },
            walls: vec![wall.clone()],
        };
        let preview = suggest_without_model(live, &json!({}), "Model unavailable").unwrap();
        assert!(preview
            .manual_review
            .iter()
            .any(|message| message.contains("another step or to a custom widget")));
        assert!(same_reviewable_walls(&preview, &[wall]));
        assert!(!same_reviewable_walls(&preview, &[]));
    }

    #[test]
    fn authentication_hint_is_reviewed_without_a_model() {
        let field = waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: "#login".into(),
            label: "Email".into(),
            field_type: FormFieldType::Email,
            required: false,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: Some("email webauthn".into()),
        };
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.invalid".into(),
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![field],
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let preview = suggest_without_model(
            live,
            &json!({"email":"avery@example.invalid"}),
            "Model unavailable",
        )
        .unwrap();
        assert!(preview.suggestions.is_empty());
        assert!(preview.model_review_selectors.contains("#login"));
        assert!(preview.fields_for_review()[0].sensitive);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("authentication")));
    }

    #[test]
    #[ignore = "starts one local browser with fictional fields; does not submit"]
    fn browser_keeps_authentication_field_for_manual_review() {
        use waypoint_domain::GrantId;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-auth-and-contact.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        assert_eq!(
            live.schema
                .fields
                .iter()
                .find(|f| f.selector == "#login")
                .unwrap()
                .autocomplete
                .as_deref(),
            Some("email webauthn")
        );
        let preview = suggest_without_model(
            live,
            &json!({"email":"avery@example.invalid"}),
            "Model unavailable",
        )
        .unwrap();
        assert!(preview.model_review_selectors.contains("#login"));
        assert!(!preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#login"));
        assert!(preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#contact"));
        assert!(
            preview
                .fields_for_review()
                .iter()
                .find(|f| f.selector == "#login")
                .unwrap()
                .sensitive
        );
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("auth-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("auth-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let grant_for = |candidate: &FormPreview, id: &str| ApprovalGrant {
            id: GrantId::new(id).unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&candidate.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&candidate.schema.schema_hash_input()),
            destination_origin: candidate.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut forged = preview.clone();
        forged.suggestions.push(ProposedMapping {
            field_selector: "#login".into(),
            value: PacketValue::Text("avery@example.invalid".into()),
        });
        let mut grant = grant_for(&forged, "auth-forged");
        let mut completed = Vec::new();
        assert!(apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &forged,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed
            }
        )
        .is_err());
        assert!(!grant.consumed);
        assert!(completed.is_empty());
        driver.verify_text_value("#login", "").unwrap();
        driver.verify_text_value("#contact", "").unwrap();
        let mut grant = grant_for(&preview, "auth-valid");
        assert_eq!(
            apply_reviewed_text_fields(
                &mut ws,
                &job_id,
                &mut driver,
                url.as_str(),
                &preview,
                &mut grant,
                FillContext {
                    intent: &intent,
                    packet_digest: &packet,
                    source_reviewed: true,
                    timestamp: 2,
                    completed: &mut completed
                }
            )
            .unwrap(),
            1
        );
        driver.verify_text_value("#login", "").unwrap();
        driver
            .verify_text_value("#contact", "avery@example.invalid")
            .unwrap();
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    fn phone_picker_requires_manual_review_without_affecting_other_fields() {
        let field = |selector: &str, label: &str, hint: Option<&str>| {
            waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: selector.into(),
                label: label.into(),
                field_type: FormFieldType::Text,
                required: false,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: hint.map(str::to_owned),
            }
        };
        let preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![
                    field("#phone", "Phone", Some("tel")),
                    field("#name", "Name", None),
                ],
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#phone".into(),
                    value: PacketValue::Text("+12025550123".into()),
                },
                ProposedMapping {
                    field_selector: "#name".into(),
                    value: PacketValue::Text("Avery".into()),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let controls = |label: &str, incomplete: bool| waypoint_browser::PageControls {
            controls: vec![waypoint_browser::PageControl {
                label: label.into(),
                disabled: false,
                selector: "#country".into(),
            }],
            incomplete,
        };
        let mut selected = preview.clone();
        assert!(guard_phone_country_picker(
            &mut selected,
            Ok(controls(
                "Change country for phone number, currently selected Example (+41)",
                false
            ))
        ));
        assert!(selected.model_review_selectors.contains("#phone"));
        assert_eq!(selected.suggestions.len(), 1);
        assert_eq!(selected.suggestions[0].field_selector, "#name");
        assert!(!selected.manual_review[0].contains("Example"));
        let mut unrelated = preview.clone();
        assert!(!guard_phone_country_picker(
            &mut unrelated,
            Ok(controls("Country of residence", false))
        ));
        assert_eq!(unrelated.suggestions.len(), 2);
        let mut national = preview.clone();
        national.suggestions[0].value = PacketValue::Text("2025550123".into());
        national.schema.fields[0].autocomplete = Some("tel-national".into());
        assert!(has_phone_mapping(&national));
        assert!(guard_phone_country_picker(
            &mut national,
            Ok(controls("Change country for phone number", false))
        ));
        assert!(national.model_review_selectors.contains("#phone"));
        let mut incomplete = preview;
        assert!(guard_phone_country_picker(
            &mut incomplete,
            Ok(controls("Other", true))
        ));
        assert!(incomplete.manual_review[0].contains("could not be fully inspected"));
    }

    #[test]
    fn source_route_prefill_rechecks_binding_before_writing() {
        type ListingChange = (&'static str, Box<dyn FnOnce()>);
        struct FixtureDriver {
            live: LiveForm,
            written: String,
            reveal_on_fill: bool,
            network_available: bool,
            relabel_on_preflight: bool,
            delayed_request: Option<u64>,
            change: Option<ListingChange>,
        }
        impl BrowserDriver for FixtureDriver {
            fn check_text_candidate(
                &mut self,
                selector: &str,
                value: &str,
            ) -> Result<(), DriverError> {
                if matches!(selector, "#name" | "#later") && !value.is_empty() {
                    if self.relabel_on_preflight && selector == "#later" {
                        self.live.schema.fields[0].label = "Referee name".into();
                    }
                    Ok(())
                } else {
                    Err(DriverError("invalid fixture text".into()))
                }
            }
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                Ok(self.live.clone())
            }
            fn inspect_current(&mut self) -> Result<LiveForm, DriverError> {
                if !self.written.is_empty() && self.delayed_request.is_some() {
                    self.delayed_request = Some(1);
                }
                Ok(self.live.clone())
            }
            fn execute(&mut self, command: &BrowserCommand) -> Result<(), DriverError> {
                if let BrowserCommand::Fill {
                    value: PacketValue::Text(value),
                    ..
                } = command
                {
                    self.written = value.clone();
                    if self.reveal_on_fill {
                        let mut extra = self.live.schema.fields[0].clone();
                        extra.selector = "#additional".into();
                        extra.label = "Additional question".into();
                        self.live.schema.fields.push(extra);
                    }
                    Ok(())
                } else {
                    Err(DriverError("unexpected command".into()))
                }
            }
            fn ensure_text_replaceable(&mut self, _: &str, _: &str) -> Result<(), DriverError> {
                Ok(())
            }
            fn verify_text_value(
                &mut self,
                selector: &str,
                expected: &str,
            ) -> Result<(), DriverError> {
                if self
                    .change
                    .as_ref()
                    .is_some_and(|(target, _)| *target == selector)
                {
                    self.change.take().unwrap().1();
                }
                if self.written == expected {
                    Ok(())
                } else {
                    Err(DriverError("mismatch".into()))
                }
            }
            fn observed_non_read_requests(&mut self) -> Result<Option<u64>, DriverError> {
                Ok(self
                    .network_available
                    .then_some(self.delayed_request.unwrap_or(0)))
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                panic!("must not submit")
            }
        }
        let listing = "https://jobs.ashbyhq.com/ashby/fixture";
        let route = "https://jobs.ashbyhq.com/ashby/fixture/application";
        let board = "https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true";
        let earlier = "Original requirements";
        let revised = "Updated requirements";
        let body = format!(
            r#"{{"jobs":[{{"id":"fixture","title":"Engineer","jobUrl":"{listing}","applyUrl":"{route}","descriptionPlain":"{earlier}"}}]}}"#
        );
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let target = [waypoint_workspace::DiscoveryTarget::new("ashby", "ashby")];
        let fetcher = waypoint_workspace::StaticFetcher::default().route(board, &body);
        ws.discover(&target, &fetcher, 100);
        let job = ws.jobs().unwrap().remove(0);
        ws.set_state(&job.id, ApplicationState::Shortlisted)
            .unwrap();
        let field = waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: "#name".into(),
            label: "Name".into(),
            field_type: FormFieldType::Text,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        let mut later = field.clone();
        later.selector = "#later".into();
        later.label = "Next answer".into();
        let schema = FormSchema {
            origin: "https://jobs.ashbyhq.com".into(),
            fields: vec![field, later],
            multi_step: false,
            steps: 1,
        };
        let preview = FormPreview {
            schema: schema.clone(),
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#name".into(),
                    value: PacketValue::Text("Fictional".into()),
                },
                ProposedMapping {
                    field_selector: "#later".into(),
                    value: PacketValue::Text("Must wait for review".into()),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut driver = FixtureDriver {
            live: LiveForm {
                independent_fields: None,
                origin: schema.origin.clone(),
                schema: schema.clone(),
                walls: vec![],
            },
            written: String::new(),
            reveal_on_fill: true,
            network_available: false,
            relabel_on_preflight: false,
            delayed_request: None,
            change: None,
        };
        let intent = IntentId::new("fixture-route").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let approval = |id: &str| ApprovalGrant {
            id: waypoint_domain::GrantId::new(id).unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: fill_payload_digest(&preview, &ReviewedReplacements::new())
                .unwrap(),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&schema.schema_hash_input()),
            destination_origin: schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: id.into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut grant = approval("fixture-route-grant");
        let binding =
            crate::saved_listing_binding::SavedListingBinding::capture(&job, Some(earlier), true)
                .unwrap();
        let changed = body.replace(route, "https://jobs.ashbyhq.com/ashby/fixture/new");
        let fetcher = waypoint_workspace::StaticFetcher::default().route(board, &changed);
        ws.discover(&target, &fetcher, 101);
        let mut completed = Vec::new();
        let mut attempt =
            |ws: &mut Workspace, driver: &mut FixtureDriver, grant: &mut ApprovalGrant| {
                completed.clear();
                apply_reviewed_text_fields_with_replacements(
                    ws,
                    &job.id,
                    driver,
                    route,
                    (&preview, &ReviewedReplacements::new(), Some(&binding)),
                    grant,
                    FillContext {
                        intent: &intent,
                        packet_digest: &packet,
                        source_reviewed: true,
                        timestamp: 102,
                        completed: &mut completed,
                    },
                )
            };
        assert!(attempt(&mut ws, &mut driver, &mut grant).is_err());
        assert!(driver.written.is_empty());
        assert!(!grant.consumed);
        let fetcher = waypoint_workspace::StaticFetcher::default().route(board, &body);
        ws.discover(&target, &fetcher, 103);
        assert_eq!(
            ws.replace_reviewed_description(&job.id, Some(earlier), revised, "104")
                .unwrap(),
            waypoint_store::ReviewedDescriptionResult::Updated
        );
        let error = attempt(&mut ws, &mut driver, &mut grant).unwrap_err();
        assert!(
            error.to_string().contains("Job or destination changed"),
            "{error}"
        );
        assert!(driver.written.is_empty());
        assert!(!grant.consumed);
        assert_eq!(
            ws.replace_reviewed_description(&job.id, Some(revised), earlier, "105")
                .unwrap(),
            waypoint_store::ReviewedDescriptionResult::Updated
        );
        let error = attempt(&mut ws, &mut driver, &mut grant).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Network observation was unavailable before filling"),
            "{error}"
        );
        assert!(driver.written.is_empty());
        assert!(!grant.consumed);
        driver.network_available = true;
        driver.live.schema.fields[0].label = "Referee name".into();
        let error = attempt(&mut ws, &mut driver, &mut grant).unwrap_err();
        assert!(matches!(error, FillError::FormChanged { started: false }));
        assert!(!grant.consumed);
        assert!(driver.written.is_empty());
        driver.live.schema = schema.clone();
        driver.relabel_on_preflight = true;
        let error = attempt(&mut ws, &mut driver, &mut approval("preflight-change")).unwrap_err();
        assert!(
            error.to_string().contains("form changed before filling"),
            "{error}"
        );
        assert!(driver.written.is_empty());
        driver.live.schema = schema.clone();
        driver.relabel_on_preflight = false;
        driver.reveal_on_fill = false;
        driver.delayed_request = Some(0);
        let error = attempt(&mut ws, &mut driver, &mut approval("delayed-request")).unwrap_err();
        assert!(matches!(error, FillError::Network { observed: true }));
        assert!(
            error.to_string().contains("observed during filling"),
            "{error}"
        );
        assert_eq!(driver.written, "Fictional");
        driver.delayed_request = None;
        let mut other = ws.job(&job.id).unwrap().unwrap();
        other.id = JobIdentityId::new("other-job").unwrap();
        other.title = "Product designer".into();
        other.employer = "Studio Example".into();
        other.canonical_url = Some("https://example.org/other".into());
        other.content_hash = None;
        other.requisition_id = None;
        let other_description = "Create accessible product designs.";
        let db = directory.path().join("jobs.sqlite3");
        // Seed an existing row awaiting background indexing. Manual import
        // normally indexes immediately and would make this check vacuous.
        {
            let mut store = waypoint_store::Store::open(&db).unwrap();
            store.upsert_job(&other).unwrap();
            store
                .set_job_description(&other.id, Some(other_description))
                .unwrap();
        }
        assert!(ws.duplicate_index_pending().unwrap());
        let archive = Workspace::open_archive_reader(&db).unwrap();
        let check_other = |reader: &Workspace| {
            let saved = reader.job(&other.id).unwrap().unwrap();
            assert_eq!(saved.state, ApplicationState::Shortlisted);
            assert_eq!(saved.canonical_url, other.canonical_url);
            assert_eq!(
                reader.job_description(&other.id).unwrap().as_deref(),
                Some(other_description)
            );
            assert!(!reader.has_duplicate_hold(&other.id).unwrap());
        };
        check_other(&archive);
        for (selector, expected, id) in [
            ("#name", "", "late-first"),
            ("#later", "Fictional", "late-second"),
        ] {
            driver.written.clear();
            let writer = Workspace::open_workspace_rank_worker(&db).unwrap();
            let key = job.id.clone();
            driver.change = Some((
                selector,
                Box::new(move || {
                    if selector == "#name" {
                        assert!(writer.duplicate_index_pending().unwrap());
                        writer.index_next_duplicate_job("").unwrap();
                        assert!(!writer.duplicate_index_pending().unwrap());
                    }
                    assert_eq!(
                        writer
                            .replace_reviewed_description(&key, Some(earlier), revised, "106")
                            .unwrap(),
                        waypoint_store::ReviewedDescriptionResult::Updated
                    );
                }),
            ));
            let mut late = approval(id);
            let error = attempt(&mut ws, &mut driver, &mut late).unwrap_err();
            assert!(
                error.to_string().contains("Job or destination changed"),
                "{error}"
            );
            assert!(late.consumed);
            assert_eq!(driver.written, expected);
            check_other(&archive);
            assert_eq!(
                archive.job_description(&job.id).unwrap().as_deref(),
                Some(revised)
            );
            assert_eq!(
                ws.replace_reviewed_description(&job.id, Some(revised), earlier, "107")
                    .unwrap(),
                waypoint_store::ReviewedDescriptionResult::Updated
            );
        }
        driver.reveal_on_fill = true;
        driver.written.clear();
        let error = attempt(&mut ws, &mut driver, &mut grant).unwrap_err();
        // The first input reveals another question. The consumed grant covered
        // the old layout and cannot authorize the next write on the new one.
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0]["selector"], "#name");
        assert_eq!(completed[0]["verified"], true);
        assert!(matches!(error, FillError::FormChanged { started: true }));
        assert!(
            error.to_string().contains("form changed after filling"),
            "{error}"
        );
        assert_eq!(driver.written, "Fictional");
        drop(archive);
        drop(ws);
        let reopened = Workspace::open(directory.path()).unwrap();
        check_other(&reopened);
        assert!(grant.consumed);
    }

    #[test]
    fn postfill_inspection_requires_review_for_new_fields_and_walls() {
        struct InspectDriver(LiveForm, bool);
        impl BrowserDriver for InspectDriver {
            fn review_binding_changed(&self) -> bool {
                self.1
            }
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                unreachable!()
            }
            fn inspect_current(&mut self) -> Result<LiveForm, DriverError> {
                Ok(self.0.clone())
            }
            fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
                panic!("inspection must not write")
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                panic!("inspection must not submit")
            }
        }
        let schema = FormSchema {
            origin: "https://example.invalid".into(),
            fields: vec![],
            multi_step: false,
            steps: 1,
        };
        let preview = FormPreview {
            schema: schema.clone(),
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut driver = InspectDriver(
            LiveForm {
                independent_fields: None,
                origin: schema.origin.clone(),
                schema,
                walls: vec![],
            },
            false,
        );
        let approved = driver.0.clone();
        assert!(verify_batch_structure(&mut driver, &preview, &approved, true).is_ok());
        driver.1 = true;
        for started in [false, true] {
            assert!(
                matches!(verify_batch_structure(&mut driver, &preview, &approved, started),
                Err(FillError::FormChanged { started: phase }) if phase == started)
            );
        }
        driver.1 = false;
        driver
            .0
            .schema
            .fields
            .push(waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: "#new".into(),
                label: "New required question".into(),
                field_type: FormFieldType::Text,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: None,
            });
        assert!(verify_batch_structure(&mut driver, &preview, &approved, true).is_err());
        driver.0.schema = preview.schema.clone();
        driver
            .0
            .walls
            .push("a required custom control needs manual review".into());
        assert!(verify_batch_structure(&mut driver, &preview, &approved, true).is_err());
        let scoped = |id: &str| {
            LiveForm::from_scoped_inspection(
                preview.schema.clone(),
                vec![],
                vec![],
                Some(id.into()),
            )
        };
        driver.0 = scoped("replacement-frame");
        assert!(verify_batch_structure(&mut driver, &preview, &scoped("old-frame"), true).is_err());
        assert!(
            verify_batch_structure(&mut driver, &preview, &scoped("replacement-frame"), true)
                .is_ok()
        );
    }

    #[test]
    fn replacement_approval_binds_session_selection_and_fill_payload() {
        let snapshot = waypoint_applications::driver::SelectSnapshot {
            index: 1,
            label: "Alpha".into(),
            value: "a".into(),
        };
        let digest = selection_snapshot_digest("prefill-session-a", "#choice", &snapshot);
        assert_ne!(
            digest,
            selection_snapshot_digest("prefill-session-b", "#choice", &snapshot)
        );
        assert_ne!(
            digest,
            selection_snapshot_digest("prefill-session-a", "#other", &snapshot)
        );
        let text = waypoint_applications::driver::TextSnapshot {
            value: "Old answer".into(),
        };
        assert_ne!(
            text_snapshot_digest("prefill-session-a", "#field", &text),
            text_snapshot_digest("prefill-session-b", "#field", &text)
        );
        let checkbox = waypoint_applications::driver::ChoiceSnapshot {
            kind: "checkbox".into(),
            checked: Some(true),
            selections: vec![],
        };
        let changed = waypoint_applications::driver::ChoiceSnapshot {
            checked: Some(false),
            ..checkbox.clone()
        };
        assert_ne!(
            choice_snapshot_digest("prefill-session-a", "#field", &checkbox),
            choice_snapshot_digest("prefill-session-a", "#field", &changed)
        );
        assert_ne!(
            choice_snapshot_digest("prefill-session-a", "#field", &checkbox),
            choice_snapshot_digest("prefill-session-b", "#field", &checkbox)
        );
        let preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![ProposedMapping {
                field_selector: "#choice".into(),
                value: PacketValue::Text("Beta".into()),
            }],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let plain = fill_payload_digest(&preview, &ReviewedReplacements::new()).unwrap();
        let mut approved = ReviewedReplacements::new();
        approved.insert("#choice".into(), digest);
        let bound = fill_payload_digest(&preview, &approved).unwrap();
        assert_ne!(plain, bound);
        approved.insert("#choice".into(), "0".repeat(64));
        assert_ne!(bound, fill_payload_digest(&preview, &approved).unwrap());
    }

    #[test]
    #[ignore = "starts a local browser against fictional preselected choices"]
    fn already_matching_choices_are_verified_without_change_events() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-existing-choices.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = FormPreview {
            schema: live.schema,
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#chosen".into(),
                    value: PacketValue::Text("Alpha".into()),
                },
                ProposedMapping {
                    field_selector: "#checked".into(),
                    value: PacketValue::Bool(true),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut completed = Vec::new();
        for mapping in &preview.suggestions {
            let field = preview
                .schema
                .fields
                .iter()
                .find(|field| field.selector == mapping.field_selector)
                .unwrap();
            let command = match &mapping.value {
                PacketValue::Text(label) => BrowserCommand::SelectOption {
                    selector: mapping.field_selector.clone(),
                    label: label.clone(),
                },
                _ => BrowserCommand::Fill {
                    selector: mapping.field_selector.clone(),
                    value: mapping.value.clone(),
                },
            };
            execute_and_verify_field(
                &mut driver,
                &preview,
                field,
                &command,
                &mut completed,
                || Ok(()),
            )
            .unwrap();
            assert_eq!(
                driver
                    .read_attribute(&field.selector, "data-change-events")
                    .unwrap(),
                None
            );
        }
        assert_eq!(completed.len(), 2);
        assert!(completed
            .iter()
            .all(|item| item["already_matching"] == true));
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser against fictional preselected choices"]
    fn existing_choices_are_not_replaced_without_review() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-existing-choices.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver.open(url.as_str()).unwrap();
        let select = |selector: &str, label: &str| BrowserCommand::SelectOption {
            selector: selector.into(),
            label: label.into(),
        };
        let multi = |selector: &str, label: &str| BrowserCommand::SelectOptions {
            selector: selector.into(),
            labels: vec![label.into()],
        };
        let radio = |selector: &str, label: &str| BrowserCommand::SelectRadio {
            selector: selector.into(),
            label: label.into(),
        };
        let checkbox = |selector: &str, value: bool| BrowserCommand::Fill {
            selector: selector.into(),
            value: PacketValue::Bool(value),
        };
        assert!(driver
            .ensure_choice_replaceable(&select("#empty", "Beta"))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&select("#chosen", "Alpha"))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&select("#chosen", "Beta"))
            .is_err());
        assert!(driver
            .ensure_choice_replaceable(&multi("#multi", "Alpha"))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&multi("#multi", "Beta"))
            .is_err());
        assert!(driver
            .ensure_choice_replaceable(&multi("#empty-multi", "Beta"))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&radio("#r1", "Alpha"))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&radio("#r1", "Beta"))
            .is_err());
        assert!(driver
            .ensure_choice_replaceable(&radio("#r3", "Beta"))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&checkbox("#checked", true))
            .is_ok());
        assert!(driver
            .ensure_choice_replaceable(&checkbox("#checked", false))
            .is_err());
        assert!(driver
            .ensure_choice_replaceable(&checkbox("#unchecked", true))
            .is_ok());
        let old_multi = driver.choice_snapshot("#multi", "multi").unwrap();
        assert_eq!(old_multi.selections[0].label, "Alpha");
        let old_radio = driver.choice_snapshot("#r1", "radio").unwrap();
        assert_eq!(old_radio.selections[0].label, "Alpha");
        assert_eq!(
            driver
                .choice_snapshot("#checked", "checkbox")
                .unwrap()
                .checked,
            Some(true)
        );
        driver.execute(&multi("#multi", "Beta")).unwrap();
        driver.execute(&radio("#r1", "Beta")).unwrap();
        assert_ne!(
            old_multi,
            driver.choice_snapshot("#multi", "multi").unwrap()
        );
        assert_ne!(old_radio, driver.choice_snapshot("#r1", "radio").unwrap());
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser against a fictional prefilled form"]
    fn already_matching_text_is_verified_without_retyping() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-existing-value.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let preview = FormPreview {
            schema: live.schema,
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#second".into(),
                    value: PacketValue::Text("Existing answer".into()),
                },
                ProposedMapping {
                    field_selector: "#first".into(),
                    value: PacketValue::Text("New response".into()),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut completed = Vec::new();
        for mapping in &preview.suggestions {
            let field = preview
                .schema
                .fields
                .iter()
                .find(|field| field.selector == mapping.field_selector)
                .unwrap();
            let command = BrowserCommand::Fill {
                selector: mapping.field_selector.clone(),
                value: mapping.value.clone(),
            };
            execute_and_verify_field(
                &mut driver,
                &preview,
                field,
                &command,
                &mut completed,
                || Ok(()),
            )
            .unwrap();
        }
        assert_eq!(completed.len(), 2);
        assert_eq!(completed[0]["already_matching"], true);
        assert_eq!(
            driver
                .read_attribute("#second", "data-input-events")
                .unwrap(),
            None
        );
        assert!(driver
            .read_attribute("#first", "data-input-events")
            .unwrap()
            .is_some());
        driver
            .verify_text_value("#second", "Existing answer")
            .unwrap();
        driver.verify_text_value("#first", "New response").unwrap();
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser against a fictional prefilled form"]
    fn conflicting_existing_text_stops_before_any_field_is_changed() {
        use waypoint_domain::GrantId;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-existing-value.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        assert!(driver
            .ensure_text_replaceable("#first", "New response")
            .is_ok());
        assert!(driver
            .ensure_text_replaceable("#second", "Existing answer")
            .is_ok());
        assert!(driver
            .ensure_text_replaceable("#second", "Different answer")
            .is_err());
        assert!(driver
            .ensure_text_replaceable("#additional", "New response")
            .is_ok());
        assert!(driver
            .ensure_text_replaceable("#editable", "Existing note")
            .is_ok());
        assert_eq!(
            driver.text_value_snapshot("#editable").unwrap().value,
            "Existing note"
        );
        assert!(driver
            .ensure_text_replaceable("#editable", "Different note")
            .is_err());
        let preview = FormPreview {
            schema: live.schema,
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#first".into(),
                    value: PacketValue::Text("New response".into()),
                },
                ProposedMapping {
                    field_selector: "#second".into(),
                    value: PacketValue::Text("Different answer".into()),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut ws = Workspace::in_memory().unwrap();
        let job = JobIdentityId::new("existing-value-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job.clone(),
            title: "Fictional role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.clone()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("existing-value-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("existing-value-grant").unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fictional".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        let error = apply_reviewed_text_fields(
            &mut ws,
            &job,
            &mut driver,
            &url,
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed,
            },
        )
        .unwrap_err();
        assert!(error.contains("different value"), "{error}");
        assert!(!grant.consumed);
        assert!(completed.is_empty());
        assert!(driver.ensure_text_replaceable("#first", "").is_ok());
        driver
            .verify_text_value("#second", "Existing answer")
            .unwrap();
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    fn completed_field_check_reports_budget_and_stops_after_failure() {
        struct CheckingDriver {
            failed: Option<String>,
        }
        impl BrowserDriver for CheckingDriver {
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                unreachable!()
            }
            fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
                unreachable!()
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                unreachable!()
            }
            fn verify_text_value(&mut self, selector: &str, _: &str) -> Result<(), DriverError> {
                if self.failed.as_deref() == Some(selector) {
                    Err(DriverError("A previously filled field failed a browser constraint: the value does not match the required format".into()))
                } else {
                    Ok(())
                }
            }
        }
        let fields: Vec<_> = (0..130)
            .map(|i| waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: format!("#field-{i}"),
                label: format!("Field {i}"),
                field_type: FormFieldType::Text,
                required: false,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: None,
            })
            .collect();
        let suggestions = fields
            .iter()
            .map(|field| ProposedMapping {
                field_selector: field.selector.clone(),
                value: PacketValue::Text("fictional".into()),
            })
            .collect();
        let completed: Vec<_> = fields.iter().map(|field| field.selector.clone()).collect();
        let preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions,
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let all = verify_completed_fields(
            &mut CheckingDriver { failed: None },
            &preview,
            &completed,
            "#field-129",
        );
        assert!(all.selected_retained);
        assert_eq!(all.verified, 130);
        assert_eq!(all.unverified, 0);
        assert!(all.failed_labels.is_empty());
        let late = verify_completed_fields(
            &mut CheckingDriver {
                failed: Some("#field-128".into()),
            },
            &preview,
            &completed,
            "#field-0",
        );
        assert_eq!(late.verified, 128);
        assert_eq!(late.failed_labels, vec!["Field 128"]);
        assert_eq!(late.unverified, 1);
        let mut ticks = 0..128;
        let limited = verify_completed_fields_while(
            &mut CheckingDriver { failed: None },
            &preview,
            &completed,
            "#field-129",
            || ticks.next().is_some(),
        );
        assert!(limited.selected_retained);
        assert_eq!(limited.verified, 128);
        assert_eq!(limited.unverified, 2);
        assert!(limited.failed_labels.is_empty());
        for inventory in [
            vec!["#field-1".into()],
            vec!["#field-0".into(), "#field-0".into()],
            vec!["#field-0".into(), String::new()],
        ] {
            let invalid = verify_completed_fields_while(
                &mut CheckingDriver { failed: None },
                &preview,
                &inventory,
                "#field-0",
                || panic!("invalid inventory must stop before any browser reads"),
            );
            assert!(!invalid.selected_retained);
            assert_eq!(invalid.verified, 0);
            assert_eq!(invalid.unverified, inventory.len());
        }
        let failed = verify_completed_fields(
            &mut CheckingDriver {
                failed: Some("#field-1".into()),
            },
            &preview,
            &completed,
            "#field-0",
        );
        assert!(failed.selected_retained);
        assert_eq!(failed.verified, 1);
        assert_eq!(failed.unverified, 128);
        assert_eq!(failed.failed_labels, vec!["Field 1"]);
        assert_eq!(
            failed.failed_details,
            vec!["Field 1: the value does not match the required format"]
        );
        assert!(native_constraint_detail(
            "A previously filled field failed a browser constraint: private-fixture"
        )
        .is_none());
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "requires an isolated headless browser bundle and a contained test process"]
    fn isolated_long_form_checks_late_changes() {
        use waypoint_browser::{rehearsal::RehearsalConfig, CdpDriver};
        assert_eq!(
            std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref(),
            Ok("1")
        );
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let engine =
            std::path::PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_VISION_BROWSER").unwrap())
                .canonicalize()
                .unwrap();
        assert!(engine.starts_with(target.canonicalize().unwrap()));
        let root = tempfile::tempdir_in(&target).unwrap();
        let entry = "long.html";
        let mut html = include_str!("../tests/form-long-review.html").to_owned();
        let extra: String = (40..130).map(|i| format!(
            r#"<label for="f{i}">Fictional field {i}</label><input id="f{i}" value="fictional">"#
        )).collect();
        html.insert_str(html.find("</form>").unwrap(), &extra);
        let targets = [
            (0, "First name", "Avery"),
            (65, "Last name", "Example"),
            (129, "Email address", "avery@example.invalid"),
        ];
        for (index, label, _) in targets {
            html = html.replace(
                &format!(
                    r#"Fictional field {index}</label><input id="f{index}" value="fictional">"#
                ),
                &format!(r#"{label}</label><input id="f{index}">"#),
            );
        }
        std::fs::write(root.path().join(entry), &html).unwrap();
        let config = RehearsalConfig {
            schema: 1,
            engine_files: crate::job_capture::inventory(&engine).unwrap(),
            engine_root: engine,
            content_files: [(
                entry.to_owned(),
                waypoint_domain::sha256_hex(html.as_bytes()),
            )]
            .into(),
            content_root: root.path().to_owned(),
            entry: entry.into(),
            seconds: 240,
            replay_manifest: None,
            attachments: None,
        };
        let python = crate::pdf_extract::configured_python().unwrap();
        let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
        assert!(
            ready.appcontainer
                && ready.capabilities == 0
                && !ready.network_isolation.loopback_exempt
        );
        let live = driver.open(&ready.entry_url).unwrap();
        let completed: Vec<_> = live
            .schema
            .fields
            .iter()
            .map(|f| f.selector.clone())
            .collect();
        assert_eq!(completed.len(), 130);
        let profile =
            json!({"first_name":"Avery","last_name":"Example","email":"avery@example.invalid"});
        let selected =
            suggest_without_model(live.clone(), &profile, "Offline exact mapping").unwrap();
        assert_eq!(selected.suggestions.len(), targets.len());
        for (index, label, answer) in targets {
            let selector = format!("#f{index}");
            assert_eq!(completed[index], selector);
            assert_eq!(live.schema.fields[index].label, label);
            driver.verify_text_value(&selector, "").unwrap();
            assert!(selected.suggestions.contains(&ProposedMapping {
                field_selector: selector,
                value: PacketValue::Text(answer.into()),
            }));
        }
        let mut ws = Workspace::in_memory().unwrap();
        let job = JobIdentityId::new("long-form").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job.clone(),
            title: "Fictional role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(ready.entry_url.clone()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("long-form-review").unwrap();
        let packet = Sha256Digest::of(&profile.to_string());
        let mut grant = ApprovalGrant {
            id: waypoint_domain::GrantId::new("long-form-prefill").unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: fill_payload_digest(&selected, &ReviewedReplacements::new())
                .unwrap(),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&selected.schema.schema_hash_input()),
            destination_origin: selected.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fictional".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut entries = Vec::new();
        let filled = apply_reviewed_text_fields(
            &mut ws,
            &job,
            &mut driver,
            &ready.entry_url,
            &selected,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut entries,
            },
        )
        .unwrap();
        assert!(grant.consumed);
        assert_eq!(filled, targets.len());
        assert_eq!(entries.len(), targets.len());
        assert!(entries
            .iter()
            .all(|e| e["verified"] == true && e.get("already_matching").is_none()));
        // Derive readback expectations from the fixture, independently of the proposals.
        let mut preview = FormPreview {
            schema: live.schema,
            suggestions: completed
                .iter()
                .map(|selector| ProposedMapping {
                    field_selector: selector.clone(),
                    value: PacketValue::Text("fictional".into()),
                })
                .collect(),
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        for (index, _, answer) in targets {
            preview.suggestions[index].value = PacketValue::Text(answer.into());
        }
        let check = driver.with_review_timeout(|driver| {
            verify_completed_fields(driver, &preview, &completed, &completed[0])
        });
        // Change only the reviewed answer. Nothing is written to the page.
        preview.suggestions[128].value = PacketValue::Text("different".into());
        let changed = driver.with_review_timeout(|driver| {
            verify_completed_fields(driver, &preview, &completed, &completed[0])
        });
        let requests = driver.observed_non_read_requests();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(requests.unwrap(), 0);
        assert!(check.selected_retained && check.failed_labels.is_empty());
        assert_eq!((check.verified, check.unverified), (130, 0));
        assert_eq!((changed.verified, changed.unverified), (128, 1));
        assert_eq!(changed.failed_labels, ["Fictional field 128"]);
    }

    #[test]
    #[ignore = "starts a local browser against a fictional form without submitting"]
    fn long_form_completed_field_review_checks_all_fields() {
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-long-review.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let completed: Vec<_> = live
            .schema
            .fields
            .iter()
            .map(|field| field.selector.clone())
            .collect();
        assert_eq!(completed.len(), 40);
        let suggestions = completed
            .iter()
            .map(|selector| ProposedMapping {
                field_selector: selector.clone(),
                value: PacketValue::Text("fictional".into()),
            })
            .collect();
        let preview = FormPreview {
            schema: live.schema,
            suggestions,
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let check = driver.with_review_timeout(|driver| {
            verify_completed_fields(driver, &preview, &completed, &completed[0])
        });
        assert!(check.selected_retained);
        assert_eq!(check.verified, 40);
        assert_eq!(check.unverified, 0);
        assert!(check.failed_labels.is_empty());
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("clicked") && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser against a fictional form without submitting"]
    fn later_field_native_validation_reason_reaches_completed_review() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_native_constraint.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let fill = |selector: &str, value: &str| BrowserCommand::Fill {
            selector: selector.into(),
            value: PacketValue::Text(value.into()),
        };
        driver.execute(&fill("#code", "AB-123")).unwrap();
        driver
            .execute(&fill("#email", "fictional@example.test"))
            .unwrap();
        let preview = FormPreview {
            schema: live.schema,
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#code".into(),
                    value: PacketValue::Text("AB-123".into()),
                },
                ProposedMapping {
                    field_selector: "#email".into(),
                    value: PacketValue::Text("fictional@example.test".into()),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let result = verify_completed_fields(
            &mut driver,
            &preview,
            &["#code".into(), "#email".into()],
            "#email",
        );
        assert!(result.selected_retained);
        assert_eq!(result.verified, 1);
        assert_eq!(result.failed_labels, vec!["Fictional reference"]);
        assert_eq!(
            result.failed_details,
            vec!["Fictional reference: the site supplied a custom validation error"]
        );
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("clicked") && !entry.contains("submitted")));
    }

    #[test]
    fn failed_immediate_verification_stops_later_field_commands() {
        struct RejectingDriver {
            written: Vec<String>,
        }
        impl BrowserDriver for RejectingDriver {
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                unreachable!()
            }
            fn execute(&mut self, command: &BrowserCommand) -> Result<(), DriverError> {
                if let BrowserCommand::Fill { selector, .. } = command {
                    self.written.push(selector.clone());
                }
                Ok(())
            }
            fn verify_text_value(&mut self, _: &str, _: &str) -> Result<(), DriverError> {
                Err(DriverError("site rejected value".into()))
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                unreachable!()
            }
        }
        let fields: Vec<_> = ["first", "second"]
            .iter()
            .map(|name| waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: format!("#{name}"),
                label: "Name".into(),
                field_type: FormFieldType::Text,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: None,
            })
            .collect();
        let suggestions = fields
            .iter()
            .map(|field| ProposedMapping {
                field_selector: field.selector.clone(),
                value: PacketValue::Text("Example".into()),
            })
            .collect();
        let preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions,
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut driver = RejectingDriver { written: vec![] };
        let mut completed = vec![];
        let outcome = preview.suggestions.iter().try_for_each(|mapping| {
            let field = preview
                .schema
                .fields
                .iter()
                .find(|field| field.selector == mapping.field_selector)
                .unwrap();
            let command = BrowserCommand::Fill {
                selector: mapping.field_selector.clone(),
                value: mapping.value.clone(),
            };
            execute_and_verify_field(
                &mut driver,
                &preview,
                field,
                &command,
                &mut completed,
                || Ok(()),
            )
        });
        assert!(outcome
            .unwrap_err()
            .to_string()
            .contains("Name (field 1 of 2)"));
        assert_eq!(driver.written, vec!["#first"]);
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0]["verified"], false);
    }

    #[test]
    fn failed_fill_reports_field_and_constraint_without_marking_it_complete() {
        struct RejectingDriver;
        impl BrowserDriver for RejectingDriver {
            fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
                unreachable!()
            }
            fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
                Err(DriverError(
                    "the value does not match the required format".into(),
                ))
            }
            fn commit(&mut self) -> Result<SiteAck, DriverError> {
                unreachable!()
            }
        }
        let field = waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: "#code".into(),
            label: "Reference code".into(),
            field_type: FormFieldType::Text,
            required: false,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        let preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![field.clone()],
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut completed = vec![];
        let error = execute_and_verify_field(
            &mut RejectingDriver,
            &preview,
            &field,
            &BrowserCommand::Fill {
                selector: "#code".into(),
                value: PacketValue::Text("private-fixture".into()),
            },
            &mut completed,
            || Ok(()),
        )
        .unwrap_err();
        assert!(error.to_string().contains("Reference code"));
        assert!(error.to_string().contains("required format"));
        assert!(!error.to_string().contains("private-fixture"));
        assert!(completed.is_empty());
    }

    #[test]
    fn optional_custom_choice_is_a_reviewable_obligation() {
        assert!(is_custom_review("a custom control needs manual review"));
        assert!(is_custom_review(
            "a required hidden control needs manual review"
        ));
        assert!(is_custom_review(
            "a custom control needs manual review: City"
        ));
        assert!(is_custom_review("an unavailable field needs manual review"));
        assert!(is_custom_review(waypoint_browser::UNINSPECTED_FRAME_REVIEW));
        assert!(is_custom_review(
            waypoint_browser::INACCESSIBLE_FRAME_FORM_REVIEW
        ));
        assert!(is_custom_review(
            waypoint_browser::ISOLATED_FRAME_INSPECTION_UNAVAILABLE
        ));
        assert!(is_custom_review(waypoint_browser::SHADOW_FORM_REVIEW));
        assert!(is_custom_review(
            waypoint_browser::CLOSED_SHADOW_FORM_REVIEW
        ));
        assert!(!is_custom_review(
            "a required field is disabled or read-only"
        ));
        assert!(is_custom_review(
            waypoint_browser::EMBEDDED_SCOPE_LIMIT_REVIEW
        ));
        assert!(is_custom_review(waypoint_browser::NATIVE_DATALIST_REVIEW));
        assert!(!is_custom_review(
            "A field format pattern exceeds the inspection limit; review it manually"
        ));
        assert!(!is_custom_review("captcha present"));
    }

    #[test]
    #[ignore = "starts one browser on a fictional wizard without submitting"]
    fn offline_wizard_reinspects_each_step_and_refuses_final_submit() {
        use waypoint_domain::GrantId;
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("wizard.html");
        let html = include_str!("../tests/form-local-model-wizard.html")
            .replace("Your given name", "First name");
        std::fs::write(&path, html).unwrap();
        let url = url::Url::from_file_path(path.canonicalize().unwrap())
            .unwrap()
            .to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let profile = json!({"first_name":"Avery", "email":"avery@example.invalid"});
        let first = suggest_without_model(live, &profile, "No model").unwrap();
        assert_eq!(first.suggestions.len(), 1);
        assert_eq!(first.suggestions[0].field_selector, "#given");
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("offline-wizard-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Fictional role".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.clone()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("offline-wizard-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut completed = Vec::new();
        let mut fill =
            |driver: &mut waypoint_browser::CdpDriver, preview: &FormPreview, grant_id: &str| {
                let mut grant = ApprovalGrant {
                    id: GrantId::new(grant_id).unwrap(),
                    intent_id: intent.clone(),
                    bound_payload_sha256: Sha256Digest::of(
                        &serde_json::to_string(&preview.suggestions).unwrap(),
                    ),
                    profile_revision: 1,
                    packet_sha256: packet.clone(),
                    form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
                    destination_origin: preview.schema.origin.clone(),
                    operation: GrantOperation::Prefill,
                    nonce: "fictional".into(),
                    explicit_user_gesture: true,
                    consumed: false,
                    expired: false,
                };
                apply_reviewed_text_fields(
                    &mut ws,
                    &job_id,
                    driver,
                    &url,
                    preview,
                    &mut grant,
                    FillContext {
                        intent: &intent,
                        packet_digest: &packet,
                        source_reviewed: true,
                        timestamp: 1,
                        completed: &mut completed,
                    },
                )
            };
        assert_eq!(
            fill(&mut driver, &first, "offline-wizard-first").unwrap(),
            1
        );
        driver.verify_text_value("#given", "Avery").unwrap();
        driver
            .execute(&BrowserCommand::Click {
                selector: "#next".into(),
            })
            .unwrap();
        let live = driver.inspect_current().unwrap();
        assert_ne!(first.schema, live.schema);
        assert!(fill(&mut driver, &first, "offline-wizard-stale").is_err());
        let second = suggest_without_model(live, &profile, "No model").unwrap();
        assert_eq!(second.suggestions.len(), 1);
        assert_eq!(second.suggestions[0].field_selector, "#email");
        assert!(second
            .schema
            .fields
            .iter()
            .any(|field| field.selector == "#permit" && field.sensitive));
        assert_eq!(
            fill(&mut driver, &second, "offline-wizard-second").unwrap(),
            1
        );
        driver
            .verify_text_value("#email", "avery@example.invalid")
            .unwrap();
        driver.verify_text_value("#permit", "").unwrap();
        assert!(driver
            .execute(&BrowserCommand::Click {
                selector: "button[type=submit]".into()
            })
            .is_err());
        assert_ne!(
            driver
                .read_attribute("body", "data-submitted")
                .unwrap()
                .as_deref(),
            Some("yes")
        );
    }

    #[test]
    fn coverage_flags_empty_required_values_for_review() {
        use waypoint_applications::form_mapping::FormField;
        let fields = [
            ("#name", "Name", FormFieldType::Text),
            ("#consent", "Consent", FormFieldType::Checkbox),
            ("#email", "Email", FormFieldType::Email),
            ("#missing", "Missing", FormFieldType::Text),
        ]
        .into_iter()
        .map(|(selector, label, field_type)| FormField {
            context: Default::default(),
            selector: selector.into(),
            label: label.into(),
            field_type,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        })
        .collect();
        let mut preview = FormPreview {
            model_review_selectors: Default::default(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#name".into(),
                    value: PacketValue::Text("  ".into()),
                },
                ProposedMapping {
                    field_selector: "#consent".into(),
                    value: PacketValue::Bool(false),
                },
                ProposedMapping {
                    field_selector: "#email".into(),
                    value: PacketValue::Text("test@example.test".into()),
                },
            ],
            manual_review: vec![],
        };
        let (filled, review) = fill_coverage(&preview);
        assert_eq!(filled, vec!["Name", "Consent", "Email"]);
        assert_eq!(review, vec!["Name", "Consent", "Missing"]);
        refresh_required_review(&mut preview);
        assert_eq!(
            preview.manual_review,
            vec![
                "Required field needs review: Name",
                "Required field needs review: Consent",
                "Required field needs review: Missing",
            ]
        );
        preview.manual_review.push("Visual review required".into());
        preview.suggestions[0].value = PacketValue::Text("Ada".into());
        preview.schema.fields[0].max_length_utf16 = Some(2);
        assert!(fill_coverage(&preview).1.contains(&"Name".to_owned()));
        preview.schema.fields[0].max_length_utf16 = None;
        preview.suggestions[2].value = PacketValue::Text(" ".into());
        refresh_required_review(&mut preview);
        assert_eq!(
            preview.manual_review,
            vec![
                "Visual review required",
                "Required field needs review: Consent",
                "Required field needs review: Email",
                "Required field needs review: Missing",
            ]
        );
        preview.schema.fields.push(FormField {
            context: Default::default(),
            selector: "#years".into(),
            label: "Years".into(),
            field_type: FormFieldType::Number {
                min: Some("2".into()),
                max: Some("10".into()),
                step: None,
            },
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        });
        preview.suggestions.push(ProposedMapping {
            field_selector: "#years".into(),
            value: PacketValue::Text("1".into()),
        });
        refresh_required_review(&mut preview);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Suggested number is outside the observed range: Years"));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Required field needs review: Years"));
        preview.suggestions.last_mut().unwrap().value = PacketValue::Text("2".into());
        refresh_required_review(&mut preview);
        assert!(!preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Years")));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Visual review required"));
        preview.schema.fields.last_mut().unwrap().required = false;
        preview.suggestions.last_mut().unwrap().value = PacketValue::Text("11".into());
        refresh_required_review(&mut preview);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Suggested number is outside the observed range: Years"));
        assert!(!preview
            .manual_review
            .iter()
            .any(|reason| reason == "Required field needs review: Years"));
        refresh_required_review(&mut preview);
        assert_eq!(
            preview
                .manual_review
                .iter()
                .filter(|reason| reason.contains("outside the observed range: Years"))
                .count(),
            1
        );
        preview.suggestions.last_mut().unwrap().value = PacketValue::Text("5".into());
        refresh_required_review(&mut preview);
        assert!(!preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Years")));
    }

    #[test]
    fn required_coverage_rejects_invalid_typed_answers() {
        use waypoint_applications::form_mapping::FormField;
        let mut field = FormField {
            context: Default::default(),
            selector: "#field".into(),
            label: "Field".into(),
            field_type: FormFieldType::Date,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        assert!(!required_value_valid(
            &field,
            &PacketValue::Text("2026-01-01".into())
        ));
        assert!(!required_value_valid(
            &field,
            &PacketValue::Date("2026-02-30".into())
        ));
        assert!(required_value_valid(
            &field,
            &PacketValue::Date("2026-02-28".into())
        ));
        field.field_type = FormFieldType::MultiSelect {
            options: vec!["A".into()],
        };
        assert!(!required_value_valid(
            &field,
            &PacketValue::TextList(vec![" ".into()])
        ));
        assert!(!required_value_valid(
            &field,
            &PacketValue::TextList(vec!["B".into()])
        ));
        assert!(required_value_valid(
            &field,
            &PacketValue::TextList(vec!["A".into()])
        ));
        field.field_type = FormFieldType::Text;
        field.max_length_utf16 = Some(2);
        assert!(!required_value_valid(
            &field,
            &PacketValue::Text("long".into())
        ));
        field.field_type = FormFieldType::Number {
            min: Some("2".into()),
            max: Some("10".into()),
            step: None,
        };
        assert!(!required_value_valid(
            &field,
            &PacketValue::Text("1".into())
        ));
        assert!(!required_value_valid(
            &field,
            &PacketValue::Text("11".into())
        ));
        assert!(required_value_valid(&field, &PacketValue::Text("2".into())));
        assert!(required_value_valid(
            &field,
            &PacketValue::Text("10".into())
        ));
        assert!(!required_value_valid(
            &field,
            &PacketValue::Text("NaN".into())
        ));
        assert!(number_within_known_bounds("3", Some("invalid"), None));
    }

    #[test]
    fn duplicate_labels_identify_the_unfilled_field_and_refresh_correctly() {
        use waypoint_applications::form_mapping::FormField;
        let fields = ["#personal-email", "#work-email"]
            .into_iter()
            .map(|selector| FormField {
                context: Default::default(),
                selector: selector.into(),
                label: "Email".into(),
                field_type: FormFieldType::Email,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: None,
            })
            .collect();
        let mut preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![ProposedMapping {
                field_selector: "#personal-email".into(),
                value: PacketValue::Text("avery@example.invalid".into()),
            }],
            manual_review: vec!["Visual review required".into()],
            model_review_selectors: Default::default(),
        };
        let shown = preview.fields_for_review();
        assert_eq!(
            preview.repeated_label_selectors(),
            ["#personal-email", "#work-email"]
        );
        assert_eq!(shown[0].label, "Email (field 1 of 2)");
        assert_eq!(shown[1].label, "Email (field 2 of 2)");
        let (filled, missing) = fill_coverage(&preview);
        assert_eq!(filled, ["Email (field 1 of 2)"]);
        assert_eq!(missing, ["Email (field 2 of 2)"]);
        refresh_required_review(&mut preview);
        assert_eq!(
            preview.manual_review,
            [
                "Visual review required",
                "Required field needs review: Email (field 2 of 2)"
            ]
        );
        preview.suggestions.push(ProposedMapping {
            field_selector: "#work-email".into(),
            value: PacketValue::Text("work@example.invalid".into()),
        });
        refresh_required_review(&mut preview);
        assert_eq!(preview.manual_review, ["Visual review required"]);
        assert_eq!(preview.schema.fields[0].label, "Email");
    }

    #[test]
    fn repeated_labels_ignore_case_and_whitespace_without_merging_distinct_fields() {
        use waypoint_applications::form_mapping::FormField;
        let fields = [
            ("#one", " Email Address "),
            ("#two", "email\u{a0}address"),
            ("#three", "Work email address"),
        ]
        .into_iter()
        .map(|(selector, label)| FormField {
            context: Default::default(),
            selector: selector.into(),
            label: label.into(),
            field_type: FormFieldType::Email,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        })
        .collect();
        let mut preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![ProposedMapping {
                field_selector: "#one".into(),
                value: PacketValue::Text("fictional@example.invalid".into()),
            }],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        assert_eq!(preview.repeated_label_selectors(), ["#one", "#two"]);
        let fields = preview.fields_for_review();
        assert_eq!(fields[0].label, " Email Address  (field 1 of 2)");
        assert_eq!(fields[1].label, "email\u{a0}address (field 2 of 2)");
        assert_eq!(fields[2].label, "Work email address");
        let (filled, missing) = fill_coverage(&preview);
        assert_eq!(filled, [" Email Address  (field 1 of 2)"]);
        assert_eq!(
            missing,
            ["email\u{a0}address (field 2 of 2)", "Work email address"]
        );
        refresh_required_review(&mut preview);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("field 2 of 2")));
        assert_eq!(preview.schema.fields[0].label, " Email Address ");

        let mut repeated_selector = preview.schema.fields[1].clone();
        repeated_selector.selector = "#one".into();
        preview.schema.fields.push(repeated_selector);
        assert_eq!(preview.repeated_label_selectors(), ["#one", "#two", "#one"]);
        let fields = preview.fields_for_review();
        assert_eq!(fields[0].label, " Email Address  (field 1 of 3)");
        assert_eq!(fields[1].label, "email\u{a0}address (field 2 of 3)");
        assert_eq!(fields[3].label, "email\u{a0}address (field 1 of 3)");
        assert_eq!(
            fields[3].label,
            field_review_label(&preview.schema, &preview.schema.fields[3])
        );
    }

    #[test]
    fn requested_field_records_preserve_question_value_and_repeated_identity() {
        use waypoint_applications::form_mapping::FormField;
        let fields = [
            ("#personal", "Email"),
            ("#work", "EMAIL"),
            ("#start", "Start date"),
        ]
        .into_iter()
        .map(|(selector, label)| FormField {
            context: Default::default(),
            selector: selector.into(),
            label: label.into(),
            field_type: FormFieldType::Text,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        })
        .collect();
        let mut preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#work".into(),
                    value: PacketValue::Text("fictional@example.invalid".into()),
                },
                ProposedMapping {
                    field_selector: "#start".into(),
                    value: PacketValue::Date("2029-01-01".into()),
                },
            ],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let recorded = requested_field_records(&preview).unwrap();
        assert_eq!(recorded[0]["question"], "EMAIL");
        assert_eq!(recorded[0]["review_label"], "EMAIL (field 2 of 2)");
        assert_eq!(recorded[0]["selector"], "#work");
        assert_eq!(
            recorded[0]["value"],
            json!({"text":"fictional@example.invalid"})
        );
        assert_eq!(recorded[1]["value"], json!({"date":"2029-01-01"}));
        preview.suggestions[0].field_selector = "#missing".into();
        assert!(requested_field_records(&preview).is_err());
    }

    #[test]
    #[ignore = "starts one local browser against a fictional form without submitting"]
    fn duplicate_labels_are_distinguishable_on_a_live_form() {
        use waypoint_applications::driver::BrowserDriver;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-duplicate-labels.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let preview =
            suggest_without_model(live, &serde_json::json!({}), "Model unavailable").unwrap();
        let fields = preview.fields_for_review();
        assert_eq!(
            fields
                .iter()
                .map(|field| field.label.as_str())
                .collect::<Vec<_>>(),
            ["Email (field 1 of 2)", "Email (field 2 of 2)"]
        );
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Required field needs review: Email (field 1 of 2)"));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Required field needs review: Email (field 2 of 2)"));
        let mapped = suggest_without_model(
            driver.inspect_current().unwrap(),
            &serde_json::json!({"email":"avery@example.invalid"}),
            "Model unavailable",
        )
        .unwrap();
        assert_eq!(mapped.suggestions.len(), 2);
        assert_eq!(mapped.repeated_label_selectors().len(), 2);
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser against a fictional form without submitting"]
    fn similar_labels_require_individual_review_on_a_live_form() {
        use waypoint_applications::driver::BrowserDriver;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-similar-labels.html")
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(path).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let preview = suggest_without_model(
            live,
            &json!({"email":"fictional@example.invalid"}),
            "Model unavailable",
        )
        .unwrap();
        assert_eq!(preview.suggestions.len(), 2);
        assert_eq!(preview.repeated_label_selectors().len(), 2);
        let fields = preview.fields_for_review();
        assert_eq!(
            fields
                .iter()
                .map(|field| field.label.as_str())
                .collect::<Vec<_>>(),
            ["EMAIL (field 1 of 2)", "email (field 2 of 2)"]
        );
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    struct Model;
    impl Inference for Model {
        fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
            unreachable!()
        }
        fn generate_structured(
            &mut self,
            _: &str,
            _: &str,
            _: u32,
        ) -> Result<(Value, UsageReport), InferenceError> {
            Ok((
                json!({"mappings":[{"selector":"#candidate","profile_key":"first_name"}],"manual_review":[]}),
                UsageReport {
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    wall_time_ms: 0,
                },
            ))
        }
    }
    struct WalledDriver;
    impl BrowserDriver for WalledDriver {
        fn open(&mut self, _: &str) -> Result<LiveForm, DriverError> {
            Ok(LiveForm {
                independent_fields: None,
                origin: "https://example.test".into(),
                schema: FormSchema {
                    origin: "https://example.test".into(),
                    fields: vec![],
                    multi_step: false,
                    steps: 1,
                },
                walls: vec!["captcha present".into()],
            })
        }
        fn execute(&mut self, _: &BrowserCommand) -> Result<(), DriverError> {
            panic!("preview must not execute browser actions")
        }
        fn commit(&mut self) -> Result<SiteAck, DriverError> {
            panic!("preview must not submit")
        }
    }
    #[test]
    fn conflicting_profile_mapping_remains_a_required_review() {
        struct ConflictingModel;
        impl Inference for ConflictingModel {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }
            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                Ok((
                    json!({"mappings":[{"selector":"#first","profile_key":"last_name"}],"manual_review":[]}),
                    UsageReport {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        wall_time_ms: 0,
                    },
                ))
            }
        }
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![waypoint_applications::form_mapping::FormField {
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
                }],
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let mut preview = suggest_for_live_form(
            live,
            &mut ConflictingModel,
            &json!({"first_name":"Example", "last_name":"Person"}),
        )
        .unwrap();
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Required field needs review: First name"));
        assert!(preview.manual_review.iter().any(|reason| reason
            == &format!(
                "{}{}",
                crate::suggestions::invalid_suggestion_warning(&preview.schema.fields[0]),
                crate::suggestions::MATCHING_PROFILE_HINT
            )));
        preview.suggestions.push(ProposedMapping {
            field_selector: "#first".into(),
            value: PacketValue::Text("Example".into()),
        });
        refresh_required_review(&mut preview);
        assert!(preview.manual_review.is_empty());
    }

    #[test]
    fn model_review_flag_is_preserved_without_mutating_browser_schema() {
        struct ReviewModel;
        impl Inference for ReviewModel {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }
            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                Ok((
                    json!({"mappings":[],"manual_review":["#question"]}),
                    UsageReport {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        wall_time_ms: 0,
                    },
                ))
            }
        }
        let schema = FormSchema {
            origin: "https://example.test".into(),
            fields: vec![waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: "#question".into(),
                label: "Tem autorização legal para trabalhar neste país?".into(),
                field_type: FormFieldType::Text,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: Some("email".into()),
            }],
            multi_step: false,
            steps: 1,
        };
        let live = LiveForm {
            independent_fields: None,
            origin: schema.origin.clone(),
            schema: schema.clone(),
            walls: vec![],
        };
        let preview = suggest_for_live_form(
            live,
            &mut ReviewModel,
            &json!({"email":"avery@example.invalid"}),
        )
        .unwrap();
        assert_eq!(preview.schema, schema);
        assert!(preview.suggestions.is_empty());
        assert!(preview.model_review_selectors.contains("#question"));
        assert!(preview.fields_for_review()[0].sensitive);
        assert!(preview
            .manual_review
            .iter()
            .any(|warning| warning.contains("Model flagged a field")));
    }

    #[test]
    fn unavailable_model_marks_unreviewed_fields_manual_in_preview() {
        struct Unavailable;
        impl Inference for Unavailable {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }
            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                Err(InferenceError::RuntimeUnreachable("fictional".into()))
            }
        }
        let schema = FormSchema {
            origin: "https://example.test".into(),
            fields: vec![waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: "#question".into(),
                label: "A question".into(),
                field_type: FormFieldType::Text,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: Some("email".into()),
            }],
            multi_step: false,
            steps: 1,
        };
        let live = LiveForm {
            independent_fields: None,
            origin: schema.origin.clone(),
            schema: schema.clone(),
            walls: vec![],
        };
        let preview = suggest_for_live_form(
            live,
            &mut Unavailable,
            &json!({"email":"avery@example.invalid"}),
        )
        .unwrap();
        assert_eq!(preview.schema, schema);
        assert!(preview.suggestions.is_empty());
        assert!(preview.model_review_selectors.contains("#question"));
        assert!(preview.fields_for_review()[0].sensitive);
        assert!(preview
            .manual_review
            .iter()
            .any(|warning| warning.contains("Sensitivity review unavailable")));
    }
    #[test]
    fn wall_stops_before_suggestions() {
        let preview = inspect_and_suggest(
            &mut WalledDriver,
            &mut Model,
            "https://example.test",
            &json!({"first_name":"A"}),
        )
        .unwrap();
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("captcha")));
        assert!(preview.suggestions.is_empty());
    }

    #[test]
    fn captcha_fields_are_advisory_and_require_a_fresh_unblocked_inspection() {
        struct CompleteModel;
        impl Inference for CompleteModel {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }
            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                Ok((
                    json!({"mappings":[{"selector":"#candidate","profile_key":"first_name"}],"manual_review":[]}),
                    UsageReport {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        wall_time_ms: 0,
                    },
                ))
            }
        }
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![waypoint_applications::form_mapping::FormField {
                    context: Default::default(),
                    selector: "#candidate".into(),
                    label: "First name".into(),
                    field_type: FormFieldType::Text,
                    required: true,
                    sensitive: false,
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: Some("given-name".into()),
                }],
                multi_step: false,
                steps: 1,
            },
            walls: vec!["captcha present".into()],
        };
        let preview =
            suggest_without_model(live.clone(), &json!({"first_name":"A"}), "offline").unwrap();
        assert_eq!(preview.suggestions.len(), 1);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("review only")));
        assert!(!same_reviewable_walls(&preview, &live.walls));
        assert!(!same_reviewable_walls(&preview, &[]));
        let modeled =
            suggest_for_live_form(live.clone(), &mut CompleteModel, &json!({"first_name":"A"}))
                .unwrap();
        assert_eq!(modeled.suggestions.len(), 1);
        assert!(!same_reviewable_walls(&modeled, &[]));

        let mut ambiguous = live.clone();
        ambiguous
            .walls
            .push("ambiguous form controls need manual review".into());
        let modeled = suggest_for_live_form(
            ambiguous.clone(),
            &mut CompleteModel,
            &json!({"first_name":"A"}),
        )
        .unwrap();
        assert_eq!(modeled.suggestions.len(), 1);
        assert!(!same_reviewable_walls(&modeled, &ambiguous.walls));
        assert!(!same_reviewable_walls(&modeled, &[]));
        for (reasons, expected) in [
            (vec![], "active"),
            (vec!["captcha present"], "manual"),
            (vec!["ambiguous form controls need manual review"], "manual"),
        ] {
            let mut view = modeled.clone();
            view.manual_review = reasons.into_iter().map(str::to_owned).collect();
            assert_eq!(json!(view.review_mode()), expected);
            view.invalidate_changed_page();
            view.invalidate_changed_page();
            assert_eq!(json!(view.review_mode()), "inspect_again");
            assert!(view.suggestions.is_empty());
            assert!(!same_reviewable_walls(&view, &[]));
            assert_eq!(
                view.manual_review
                    .iter()
                    .filter(|reason| *reason == CHANGED_INFORMATIONAL_PREVIEW)
                    .count(),
                1
            );
        }

        let mut mixed = live;
        mixed.walls.push("login required".into());
        let preview = suggest_without_model(mixed, &json!({"first_name":"A"}), "offline").unwrap();
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("suggestions were not attempted")));
    }

    #[test]
    fn unresolved_button_permits_only_stable_choice_review() {
        let unresolved = "a button has an unresolved accessible name; manual review is needed";
        let custom = "a custom control needs manual review: Position";
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.invalid".into(),
            schema: FormSchema {
                origin: "https://example.invalid".into(),
                fields: vec![],
                multi_step: false,
                steps: 1,
            },
            walls: vec![unresolved.into(), custom.into()],
        };
        let mut preview = suggest_without_model(live.clone(), &json!({}), "fixture").unwrap();
        assert!(!same_reviewable_walls(&preview, &live.walls));
        assert!(same_choice_reviewable_walls(&preview, &live.walls));
        assert!(!same_choice_reviewable_walls(&preview, &[custom.into()]));
        let mut changed = live.walls.clone();
        changed.push("captcha present".into());
        assert!(!same_choice_reviewable_walls(&preview, &changed));
        changed.pop();
        changed.push("login required".into());
        assert!(!same_choice_reviewable_walls(&preview, &changed));
        preview
            .manual_review
            .push(POST_CHOICE_VISUAL_REQUIRED.into());
        assert!(!same_choice_reviewable_walls(&preview, &live.walls));
    }

    #[test]
    fn hidden_empty_form_suggests_scrolling_without_promising_a_fix() {
        let mut live = LiveForm {
            independent_fields: None,
origin: "https://example.invalid".into(),
            schema: FormSchema { origin: "https://example.invalid".into(), fields: vec![], multi_step: false, steps: 1 },
            walls: vec!["a custom control needs manual review: A field may be obscured, clipped or transparent; check overlays and the visible browser".into()],
        };
        let preview = suggest_without_model(live.clone(), &json!({}), "offline").unwrap();
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("reveal fields as you scroll")));
        live.walls.clear();
        let preview = suggest_without_model(live, &json!({}), "offline").unwrap();
        assert!(!preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("reveal fields as you scroll")));
    }

    #[test]
    #[ignore = "starts one local browser and inspects fictional custom choices"]
    fn custom_radio_visual_result_requires_unchanged_snapshot() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_custom_radio_action.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "fixture").unwrap();
        #[cfg(not(windows))]
        let directory = tempfile::tempdir().unwrap();
        #[cfg(not(windows))]
        let mut ws = Workspace::open(directory.path()).unwrap();
        #[cfg(windows)]
        let mut ws = Workspace::in_memory().unwrap();
        let job = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/fictional","title":"Role","employer":"Fixture"}),
            1,
        )
        .unwrap();
        let mut session = Some(crate::ReviewSession {
            id: "fixture-session".into(),
            job_id: JobIdentityId::new(job["id"].as_str().unwrap()).unwrap(),
            inspection_task_id: "fixture".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.to_string(),
            listing_binding: None,
            profile_digest: Sha256Digest::of("fixture"),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            selected_choices: vec![],
            last_visual_freshness_key: None,
            record: None,
        });
        let (inventory, digest) =
            crate::custom_radio_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        let group = inventory
            .groups
            .iter()
            .find(|g| g.label == "Working arrangement")
            .unwrap();
        let selector = group.selector.clone();
        let other_selector = &inventory
            .groups
            .iter()
            .find(|group| group.label == "Danger")
            .unwrap()
            .selector;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let request = |ws: &mut Workspace,
                       session: &mut Option<crate::ReviewSession>,
                       path: &str,
                       body: Value|
         -> Result<Value, String> {
            let body = body.to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let served = crate::serve(&mut server, ws, session, "fixture-token", port);
            drop(server);
            served?;
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1)
                .map_err(|error| error.to_string())
        };
        let status =
            |ws: &mut Workspace, session: &mut Option<crate::ReviewSession>, body: Value| {
                request(ws, session, "/api/form/control-vision-status", body)
            };
        #[cfg(not(windows))]
        {
            let job_id = session.as_ref().unwrap().job_id.clone();
            session.as_mut().unwrap().record = crate::attempt_record::AttemptRecord::start(
                &ws,
                &job_id,
                "fixture-radio-admission",
                1,
            )
            .unwrap();
            let record_dir = std::fs::read_dir(directory.path().join("application-records"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            for (route, option) in [
                ("/api/form/custom-radio-group-vision-start", None),
                ("/api/form/custom-radio-option-vision-start", Some("Remote")),
            ] {
                let nonce = waypoint_domain::Sha256Digest::of(route);
                let request_id = format!("b-{}", &nonce.as_str()[..32]);
                let expected_id = format!("form-control-vision-{request_id}");
                let mut body = json!({"session_id":"fixture-session","selector":selector,"snapshot_digest":digest,"request_id":request_id});
                if let Some(option) = option {
                    body["option"] = json!(option);
                }
                let started = request(&mut ws, &mut session, route, body.clone()).unwrap();
                let task = started["task_id"].as_str().unwrap();
                assert_eq!(task, expected_id);
                assert!(started["screenshot"]
                    .as_str()
                    .is_some_and(|image| !image.is_empty()));
                assert_eq!(started["capture_saved"], true);
                let pending_reason = format!("Control visual review pending: {task}");
                let pending_revision = ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .into_iter()
                    .find(|reason| reason.reason == pending_reason)
                    .unwrap()
                    .revision;
                let count_captures = || {
                    std::fs::read_to_string(record_dir.join("events.jsonl"))
                        .unwrap()
                        .lines()
                        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                        .filter(|event| {
                            event["type"] == "custom_radio_visual_capture"
                                && event["task_id"] == task
                        })
                        .count()
                };
                assert_eq!(count_captures(), 1);
                assert_eq!(
                    request(&mut ws, &mut session, route, body.clone()).unwrap(),
                    started
                );
                assert_eq!(count_captures(), 1);
                assert_eq!(
                    ws.manual_review_reasons(&job_id)
                        .unwrap()
                        .into_iter()
                        .find(|reason| reason.reason == pending_reason)
                        .unwrap()
                        .revision,
                    pending_revision
                );
                let mut changed = body.clone();
                changed["snapshot_digest"] = json!("0".repeat(64));
                assert!(request(&mut ws, &mut session, route, changed)
                    .unwrap_err()
                    .contains("belongs to different inputs"));
                assert!(status(&mut ws, &mut session, json!({"task_id":task}))
                    .unwrap_err()
                    .contains("requires its original scope"));
                assert!(ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .iter()
                    .any(|reason| reason.reason == pending_reason));
                let mut scope = json!({"task_id":task,"session_id":"fixture-session","radio_selector":selector});
                if let Some(option) = option {
                    scope["radio_option"] = json!(option);
                }
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
                let collected = loop {
                    let result = status(&mut ws, &mut session, scope.clone()).unwrap();
                    if result["status"] != "running" {
                        break result;
                    }
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                };
                assert_eq!(collected["status"], "failed");
                assert_eq!(
                    collected["error"],
                    "Native control vision is available on Windows"
                );
                assert_eq!(collected["pending_finished"], true);
                assert_eq!(collected["failure_recorded"], true);
                assert!(!ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .iter()
                    .any(|reason| reason.reason == pending_reason));
                assert_eq!(status(&mut ws, &mut session, scope).unwrap(), collected);
                assert_eq!(
                    request(&mut ws, &mut session, route, body).unwrap(),
                    started
                );
                assert_eq!(count_captures(), 1);
                assert!(!ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .iter()
                    .any(|reason| reason.reason == pending_reason));
                assert_eq!(crate::control_vision::pending().unwrap()["active"], false);
            }
            // Whole-form visual admission uses the real capture path on Linux,
            // then collects the explicit unsupported-platform result without inference.
            let _visual_guard = crate::visual_review::TEST_TASK_LOCK.lock().unwrap();
            let start_route = "/api/form/visual-review-start";
            let status_route = "/api/form/visual-review-status";
            let mut earlier = None;
            for half in [0, 1] {
                let nonce = waypoint_domain::Sha256Digest::of(&format!("fixture-page-half-{half}"));
                let request_id = format!("b-{}", &nonce.as_str()[..32]);
                let body = json!({"session_id":"fixture-session","segment":0,"half":half,"target_selector":null,"request_id":request_id});
                let started = request(&mut ws, &mut session, start_route, body.clone()).unwrap();
                let task = started["task_id"].as_str().unwrap();
                assert_eq!(task, format!("form-visual-review-{request_id}"));
                assert_eq!(started["record_saved"], true);
                let pending = crate::visual_review::pending_reason(task);
                let revision = ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .into_iter()
                    .find(|reason| reason.reason == pending)
                    .unwrap()
                    .revision;
                let count_captures = || {
                    std::fs::read_to_string(record_dir.join("events.jsonl"))
                        .unwrap()
                        .lines()
                        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                        .filter(|event| {
                            event["type"] == "visual_capture" && event["task_id"] == task
                        })
                        .count()
                };
                assert_eq!(
                    request(&mut ws, &mut session, start_route, body.clone()).unwrap(),
                    started
                );
                assert_eq!(count_captures(), 1);
                let mut changed = body.clone();
                changed["half"] = json!(1 - half);
                assert!(request(&mut ws, &mut session, start_route, changed)
                    .unwrap_err()
                    .contains("different capture"));
                assert!(
                    request(&mut ws, &mut session, status_route, json!({"task_id":task}))
                        .unwrap_err()
                        .contains("original capture scope")
                );
                assert!(ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .iter()
                    .any(|reason| reason.reason == pending && reason.revision == revision));
                let scope = json!({"task_id":task,"session_id":"fixture-session","segment":0,"half":half,"target_selector":null});
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
                let outcome = loop {
                    let result =
                        request(&mut ws, &mut session, status_route, scope.clone()).unwrap();
                    if result["status"] != "running" {
                        break result;
                    }
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                };
                assert_eq!(outcome["status"], "failed");
                assert_eq!(
                    outcome["error"],
                    "Native form visual review is available on Windows"
                );
                assert_eq!(outcome["record_saved"], true);
                let saved: Value = serde_json::from_slice(
                    &std::fs::read(record_dir.join(format!("visual-result-{task}.json"))).unwrap(),
                )
                .unwrap();
                assert_eq!(saved["task_id"], task);
                assert_eq!(saved["status"], "failed");
                assert_eq!(
                    request(&mut ws, &mut session, start_route, body.clone()).unwrap(),
                    started
                );
                assert_eq!(count_captures(), 1);
                assert!(!ws
                    .manual_review_reasons(&job_id)
                    .unwrap()
                    .iter()
                    .any(|reason| reason.reason == pending));
                if let Some((old_body, old_scope, old_outcome)) = earlier.take() {
                    assert!(request(&mut ws, &mut session, start_route, old_body)
                        .unwrap_err()
                        .contains("no longer retained"));
                    assert_eq!(
                        request(&mut ws, &mut session, status_route, old_scope).unwrap(),
                        old_outcome
                    );
                }
                earlier = Some((body, scope, outcome));
            }
            session.as_mut().unwrap().record = None;
        }
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_custom_radio_option(&selector, "Remote")
            .unwrap();
        let job_id = session.as_ref().unwrap().job_id.clone();
        let question_image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_custom_radio_question(&selector)
            .unwrap();
        let revision =
            crate::control_vision::begin_pending(&ws, &job_id, "radio-question", 1).unwrap();
        crate::control_vision::set_radio_group_fixture(
            "radio-question",
            "fixture-session",
            job_id.as_str(),
            revision,
            (&selector, &digest, &question_image, "Working arrangement"),
        );
        let question = status(
            &mut ws,
            &mut session,
            json!({"task_id":"radio-question","session_id":"fixture-session","radio_selector":selector}),
        )
        .unwrap();
        assert_eq!(question["comparison"], "label_observed");
        assert_eq!(question["rank_task_id"], "custom-radio-group");
        let revision =
            crate::control_vision::begin_pending(&ws, &job_id, "radio-visual", 1).unwrap();
        crate::control_vision::set_radio_option_fixture(
            "radio-visual",
            "fixture-session",
            job_id.as_str(),
            revision,
            (&selector, &digest, &image, "Remote"),
        );
        let exact = json!({"task_id":"radio-visual","session_id":"fixture-session","radio_selector":selector,"radio_option":"Remote"});
        let wrong_group = json!({"task_id":"radio-visual","session_id":"fixture-session","radio_selector":other_selector,"radio_option":"Remote"});
        let wrong_option = json!({"task_id":"radio-visual","session_id":"fixture-session","radio_selector":selector,"radio_option":"On site"});
        let wrong_kind = json!({"task_id":"radio-visual","session_id":"fixture-session","radio_selector":selector});
        for request in [&wrong_group, &wrong_option, &wrong_kind] {
            assert!(status(&mut ws, &mut session, request.clone())
                .unwrap_err()
                .contains("belongs to a different group, option or review"));
        }
        let result = status(&mut ws, &mut session, exact.clone()).unwrap();
        assert!(status(&mut ws, &mut session, wrong_group)
            .unwrap_err()
            .contains("belongs to a different group, option or review"));
        assert_eq!(status(&mut ws, &mut session, exact).unwrap(), result);
        assert_eq!(result["comparison"], "label_observed");
        assert_eq!(result["rank_task_id"], "custom-radio-option");
        assert_eq!(result["pending_finished"], true);
        // A fresh model result attached to the old snapshot must be marked stale
        // if the page changes before its status is collected.
        let revision =
            crate::control_vision::begin_pending(&ws, &job_id, "radio-stale", 1).unwrap();
        crate::control_vision::set_radio_option_fixture(
            "radio-stale",
            "fixture-session",
            job_id.as_str(),
            revision,
            (&selector, &digest, &image, "Remote"),
        );
        session
            .as_mut()
            .unwrap()
            .driver
            .select_custom_radio_option(&selector, "Remote")
            .unwrap();
        let result = status(
            &mut ws,
            &mut session,
            json!({"task_id":"radio-stale","session_id":"fixture-session","radio_selector":selector,"radio_option":"Remote"}),
        )
        .unwrap();
        assert_eq!(result["comparison"], "stale");
        assert!(status(
            &mut ws,
            &mut session,
            json!({"task_id":"radio-stale","session_id":"fixture-session","rank_task_id":"custom-radio-option","control_index":0}),
        )
        .unwrap_err()
        .contains("belongs to a different control or review"));

        let driver = &mut session.as_mut().unwrap().driver;
        let (_, focus_digest) = crate::control_rank::snapshot(driver).unwrap();
        let focus_image = driver.screenshot_control(&selector).unwrap();
        let focus_id = "focused-visual";
        let rank = "fictional-ranked-controls";
        let revision = crate::control_vision::begin_pending(&ws, &job_id, focus_id, 1).unwrap();
        crate::control_vision::set_focused_fixture(
            focus_id,
            "fixture-session",
            rank,
            3,
            job_id.as_str(),
            revision,
            (
                &selector,
                &focus_digest,
                &focus_image,
                "Working arrangement",
            ),
        );
        let exact = json!({"task_id":focus_id,"session_id":"fixture-session","rank_task_id":rank,"control_index":3});
        let mut wrong_rank = exact.clone();
        wrong_rank["rank_task_id"] = json!("another-ranking");
        let mut wrong_index = exact.clone();
        wrong_index["control_index"] = json!(4);
        let mut wrong_session = exact.clone();
        wrong_session["session_id"] = json!("another-review");
        for mismatched in [&wrong_rank, &wrong_index, &wrong_session] {
            assert!(status(&mut ws, &mut session, mismatched.clone())
                .unwrap_err()
                .contains("belongs to a different control or review"));
        }
        assert_eq!(crate::control_vision::pending().unwrap()["active"], true);
        let focus = status(&mut ws, &mut session, exact.clone()).unwrap();
        assert_eq!(focus["status"], "complete");
        assert_eq!(focus["rank_task_id"], rank);
        assert_eq!(focus["control_index"], 3);
        assert_eq!(focus["choice"], false);
        assert_eq!(focus["pending_finished"], true);
        assert_eq!(crate::control_vision::pending().unwrap()["active"], false);
        for mismatched in [wrong_rank, wrong_index, wrong_session] {
            assert!(status(&mut ws, &mut session, mismatched)
                .unwrap_err()
                .contains("belongs to a different control or review"));
        }
        assert_eq!(status(&mut ws, &mut session, exact).unwrap(), focus);
        assert_eq!(
            status(&mut ws, &mut session, json!({"task_id":focus_id})).unwrap(),
            focus
        );
        assert!(session
            .as_ref()
            .unwrap()
            .driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser and inspects fictional custom choices"]
    fn custom_radio_endpoint_reports_options_without_interaction() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_custom_radio_required.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "fixture").unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let job = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/fictional","title":"Role","employer":"Fixture"}),
            1,
        )
        .unwrap();
        let mut session = Some(crate::ReviewSession {
            id: "fixture-session".into(),
            job_id: JobIdentityId::new(job["id"].as_str().unwrap()).unwrap(),
            inspection_task_id: "fixture".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.to_string(),
            listing_binding: None,
            profile_digest: Sha256Digest::of("fixture"),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            selected_choices: vec![],
            last_visual_freshness_key: None,
            record: None,
        });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let body = json!({"session_id":"fixture-session"}).to_string();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(client,"POST /api/form/custom-radio-groups HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let result: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result["groups"][0]["label"], "Work arrangement");
        assert_eq!(result["groups"][0]["options"][1]["label"], "Remote");
        assert_eq!(result["groups"][0]["options"][1]["checked"], true);
        assert_eq!(result["groups"][0]["options"][1]["disabled"], true);
        let selector = result["groups"][0]["selector"].as_str().unwrap();
        for (digest, expected) in [
            ("0".repeat(64), "page changed"),
            (
                result["snapshot_digest"].as_str().unwrap().to_owned(),
                "already selected",
            ),
        ] {
            let body = json!({"session_id":"fixture-session","selector":selector,"option":"On site","snapshot_digest":digest}).to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST /api/form/custom-radio-option-vision-start HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let error = crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port)
                .unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
        for (task_id, digest, expected_status) in [
            (
                "radio-advice-fresh",
                result["snapshot_digest"].as_str().unwrap().to_owned(),
                "complete",
            ),
            ("radio-advice-stale", "0".repeat(64), "failed"),
        ] {
            crate::choice_advice::set_radio_fixture(task_id, "fixture-session", &digest);
            let body = json!({"task_id":task_id}).to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST /api/form/custom-choice-advice-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port).unwrap();
            drop(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            let advice: Value =
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
            assert_eq!(advice["status"], expected_status);
            if expected_status == "complete" {
                assert_eq!(advice["radio"], true);
            }
        }
        let body = json!({"session_id":"fixture-session","selector":selector,"answer":"On site","snapshot_digest":result["snapshot_digest"]}).to_string();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(client,"POST /api/form/custom-radio-advice-start HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let exact: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(exact["method"], "exact");
        assert_eq!(exact["advice"]["option"], "On site");
        assert_eq!(exact["status"], "complete");
        assert_eq!(exact["radio"], true);
        assert!(exact["task_id"].is_null());
        assert_eq!(crate::choice_advice::pending().unwrap()["active"], false);
        const EXACT_REQUEST: &str = "b-fedcba9876543210fedcba9876543210";
        const EXACT_ID: &str = "form-choice-advice-b-fedcba9876543210fedcba9876543210";
        let status_body = json!({"task_id":EXACT_ID,"session_id":"fixture-session","selector":selector,"radio":true,"answer_sha256":waypoint_domain::Sha256Digest::of("On site").as_str()});
        let start_body = json!({"session_id":"fixture-session","selector":selector,"answer":"On site","snapshot_digest":result["snapshot_digest"],"request_id":EXACT_REQUEST});
        for (route, body) in [
            ("/api/form/custom-radio-advice-start", start_body.clone()),
            ("/api/form/custom-choice-advice-status", status_body.clone()),
            ("/api/form/custom-radio-advice-start", start_body),
        ] {
            let mut response = Vec::new();
            crate::serve_request(
                &mut response,
                crate::http_server::Request {
                    method: "POST".into(),
                    path: route.into(),
                    filename: String::new(),
                    body: serde_json::to_vec(&body).unwrap(),
                },
                &mut ws,
                &mut session,
                None,
            )
            .unwrap();
            let response = String::from_utf8(response).unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(response.split_once("\r\n\r\n").unwrap().1).unwrap(),
                exact
            );
        }
        assert_eq!(crate::choice_advice::pending().unwrap()["active"], false);
        let mut changed_url = url.clone();
        changed_url.set_fragment(Some("changed-exact-advice"));
        session
            .as_mut()
            .unwrap()
            .driver
            .open(changed_url.as_str())
            .unwrap();
        let mut stale_exact = None;
        for _ in 0..2 {
            let mut response = Vec::new();
            crate::serve_request(
                &mut response,
                crate::http_server::Request {
                    method: "POST".into(),
                    path: "/api/form/custom-choice-advice-status".into(),
                    filename: String::new(),
                    body: serde_json::to_vec(&status_body).unwrap(),
                },
                &mut ws,
                &mut session,
                None,
            )
            .unwrap();
            let response = String::from_utf8(response).unwrap();
            let value: Value =
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
            assert_eq!(value["status"], "failed");
            assert_eq!(value["error"], "The page changed; inspect the choice again");
            assert!(value["advice"].is_null());
            if let Some(previous) = stale_exact.as_ref() {
                assert_eq!(&value, previous);
            }
            stale_exact = Some(value);
        }
        let body = json!({"session_id":"fixture-session","selector":selector,"answer":"Remote","snapshot_digest":"0".repeat(64)}).to_string();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(client,"POST /api/form/custom-radio-advice-start HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        assert!(
            crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port)
                .unwrap_err()
                .contains("page changed")
        );
        assert!(session
            .as_ref()
            .unwrap()
            .driver
            .trace
            .iter()
            .all(|entry| !entry.contains("clicked") && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser and inspects fictional custom choices"]
    fn custom_choice_endpoint_reports_options_without_interaction() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_custom_choices.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "fixture").unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let job = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/fictional","title":"Role","employer":"Fixture"}),
            1,
        )
        .unwrap();
        let mut session = Some(crate::ReviewSession {
            id: "fixture-session".into(),
            job_id: JobIdentityId::new(job["id"].as_str().unwrap()).unwrap(),
            inspection_task_id: "fixture".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.to_string(),
            listing_binding: None,
            profile_digest: Sha256Digest::of("fixture"),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            selected_choices: vec![],
            last_visual_freshness_key: None,
            record: None,
        });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let body = json!({"session_id":"fixture-session"}).to_string();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(client,"POST /api/form/custom-choices HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let result: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result["choices"][0]["label"], "Job location");
        assert_eq!(result["choices"][0]["options"], json!(["Berlin", "Lisbon"]));
        assert!(session
            .as_ref()
            .unwrap()
            .driver
            .trace
            .iter()
            .all(|entry| !entry.contains("clicked") && !entry.contains("submitted")));
        let selector = result["choices"][0]["selector"]
            .as_str()
            .unwrap()
            .to_owned();
        let digest = result["snapshot_digest"].as_str().unwrap().to_owned();
        let stale_body = json!({"session_id":"fixture-session","selector":selector,"snapshot_digest":"0".repeat(64)}).to_string();
        let mut stale_client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stale_client,"POST /api/form/custom-choice-vision-start HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{stale_body}",stale_body.len()).unwrap();
        let (mut stale_server, _) = listener.accept().unwrap();
        let error = crate::serve(
            &mut stale_server,
            &mut ws,
            &mut session,
            "fixture-token",
            port,
        )
        .unwrap_err();
        assert!(error.contains("page changed"), "{error}");
        drop(stale_server);
        drop(stale_client);
        if std::env::var_os("WAYPOINT_TEST_CHOICE_VISION").is_some() {
            let body = json!({"session_id":"fixture-session","selector":selector,"snapshot_digest":digest}).to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST /api/form/custom-choice-vision-start HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port).unwrap();
            drop(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            let started: Value =
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
            let task_id = started["task_id"].as_str().unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
            loop {
                let body = json!({"task_id":task_id}).to_string();
                let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(client,"POST /api/form/control-vision-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
                let (mut server, _) = listener.accept().unwrap();
                crate::serve(&mut server, &mut ws, &mut session, "fixture-token", port).unwrap();
                drop(server);
                let mut response = String::new();
                client.read_to_string(&mut response).unwrap();
                let status: Value =
                    serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
                if status["status"] != "running" {
                    assert_eq!(status["status"], "complete", "{status}");
                    assert_eq!(status["choice"], true);
                    assert_eq!(status["comparison"], "label_observed", "{status}");
                    break;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "vision task timed out"
                );
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_field_context(&selector)
            .unwrap();
        let job_id = session.as_ref().unwrap().job_id.clone();
        let revision =
            crate::control_vision::begin_pending(&ws, &job_id, "choice-vision-fixture", 2).unwrap();
        crate::control_vision::set_choice_fixture(
            "choice-vision-fixture",
            "fixture-session",
            job_id.as_str(),
            revision,
            (&selector, &digest, &image, "Job location"),
            false,
        );
        let poll = |ws: &mut Workspace, session: &mut Option<crate::ReviewSession>| -> Value {
            let body = json!({"task_id":"choice-vision-fixture"}).to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST /api/form/control-vision-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            crate::serve(&mut server, ws, session, "fixture-token", port).unwrap();
            drop(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
        };
        let fresh = poll(&mut ws, &mut session);
        assert_eq!(fresh["choice"], true);
        assert_eq!(fresh["comparison"], "label_observed");
        session
            .as_mut()
            .unwrap()
            .driver
            .execute(&BrowserCommand::Click {
                selector: "#change-label".into(),
            })
            .unwrap();
        let stale = poll(&mut ws, &mut session);
        assert_eq!(stale["comparison"], "stale");
        assert!(session
            .as_ref()
            .unwrap()
            .driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a browser against a fictional form"]
    fn unannotated_choice_does_not_receive_a_profile_suggestion() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_unannotated_choice.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let location = live
            .schema
            .fields
            .iter()
            .find(|field| field.label == "Location")
            .unwrap();
        assert!(location.sensitive);
        let selector = location.selector.clone();
        let preview =
            suggest_without_model(live, &json!({"city":"Example City"}), "offline").unwrap();
        assert!(preview
            .suggestions
            .iter()
            .all(|mapping| mapping.field_selector != selector));
        assert!(driver.trace.iter().all(|entry| !entry.contains("typed")
            && !entry.contains("clicked")
            && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a browser against a fictional form"]
    fn native_special_controls_keep_other_fields_reviewable() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_native_special_controls.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let special: Vec<_> = live
            .schema
            .fields
            .iter()
            .filter(|field| field.label != "Name" && field.label != "Interview time")
            .map(|field| field.selector.clone())
            .collect();
        let preview = suggest_without_model(
            live,
            &json!({"first_name":"Avery","last_name":"Example"}),
            "offline",
        )
        .unwrap();
        assert!(!preview.manual_review.is_empty());
        assert!(preview
            .suggestions
            .iter()
            .all(|mapping| !special.contains(&mapping.field_selector)));
        assert!(preview
            .schema
            .fields
            .iter()
            .any(|field| field.label == "Name" && !field.sensitive));
        assert!(driver.trace.iter().all(|entry| !entry.contains("typed")
            && !entry.contains("clicked")
            && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser on a fictional form without submitting"]
    fn text_preflight_rejects_invalid_later_fields_before_any_write() {
        use waypoint_domain::GrantId;
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-preflight-text.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "offline").unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("text-preflight-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("text-preflight-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        driver
            .check_temporal_candidate("#date", "2026-02-01")
            .unwrap();
        driver.check_temporal_candidate("#time", "10:00").unwrap();
        for (email, code, date, time, expected) in [
            (
                "invalid-email",
                "AB",
                "2026-02-01",
                "10:00",
                "Text field needs review",
            ),
            (
                "candidate@example.invalid",
                "abc",
                "2026-02-01",
                "10:00",
                "Text field needs review",
            ),
            (
                "candidate@example.invalid",
                "AB",
                "2027-01-01",
                "10:00",
                "Date or time does not satisfy",
            ),
            (
                "candidate@example.invalid",
                "AB",
                "2026-02-01",
                "09:30",
                "Date or time does not satisfy",
            ),
        ] {
            let (candidate, _) = crate::prepare_reviewed_fill(&preview, &json!({"selectors":[],"answers":[{"selector":"#name","value":"Fictional"},{"selector":"#email","value":email},{"selector":"#code","value":code},{"selector":"#date","value":date},{"selector":"#time","value":time}]})).unwrap();
            let mut grant = ApprovalGrant {
                id: GrantId::new("text-preflight-grant").unwrap(),
                intent_id: intent.clone(),
                bound_payload_sha256: Sha256Digest::of(
                    &serde_json::to_string(&candidate.suggestions).unwrap(),
                ),
                profile_revision: 1,
                packet_sha256: packet.clone(),
                form_schema_sha256: Sha256Digest::of(&candidate.schema.schema_hash_input()),
                destination_origin: candidate.schema.origin.clone(),
                operation: GrantOperation::Prefill,
                nonce: "fixture".into(),
                explicit_user_gesture: true,
                consumed: false,
                expired: false,
            };
            let mut completed = Vec::new();
            let error = apply_reviewed_text_fields(
                &mut ws,
                &job_id,
                &mut driver,
                url.as_str(),
                &candidate,
                &mut grant,
                FillContext {
                    intent: &intent,
                    packet_digest: &packet,
                    source_reviewed: true,
                    timestamp: 1,
                    completed: &mut completed,
                },
            )
            .unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert!(!grant.consumed && completed.is_empty());
            driver.verify_text_value("#name", "").unwrap();
        }
        assert!(driver
            .trace
            .iter()
            .all(|event| !event.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser on a fictional numeric form"]
    fn changed_numeric_constraints_invalidate_review_before_filling() {
        use waypoint_domain::GrantId;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_number_constraints.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "offline").unwrap();
        driver.check_numeric_candidate("#years", "5").unwrap();
        let (preview, _) = crate::prepare_reviewed_fill(
            &preview,
            &json!({"selectors":[],"answers":[{"selector":"#years","value":"5"}]}),
        )
        .unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("number-constraint-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("number-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("number-grant").unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut invalid_preview = preview.clone();
        invalid_preview.suggestions[0].value = PacketValue::Text("11".into());
        let original_payload = grant.bound_payload_sha256.clone();
        grant.bound_payload_sha256 =
            Sha256Digest::of(&serde_json::to_string(&invalid_preview.suggestions).unwrap());
        let mut completed = Vec::new();
        let invalid = apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &invalid_preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed,
            },
        )
        .unwrap_err();
        assert!(invalid.contains("outside the observed range"), "{invalid}");
        assert!(!grant.consumed && completed.is_empty());
        driver.verify_text_value("#years", "3").unwrap();
        invalid_preview.suggestions[0].value = PacketValue::Text("4".into());
        grant.bound_payload_sha256 =
            Sha256Digest::of(&serde_json::to_string(&invalid_preview.suggestions).unwrap());
        let invalid_step = apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &invalid_preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed,
            },
        )
        .unwrap_err();
        assert!(
            invalid_step.contains("current constraints"),
            "{invalid_step}"
        );
        assert!(!grant.consumed && completed.is_empty());
        driver.verify_text_value("#years", "3").unwrap();
        grant.bound_payload_sha256 = original_payload;
        driver
            .execute(&BrowserCommand::Click {
                selector: "#change-max".into(),
            })
            .unwrap();
        let mut completed = Vec::new();
        let error = apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed,
            },
        )
        .unwrap_err();
        assert!(error.contains("Form changed"), "{error}");
        assert!(!grant.consumed);
        assert!(completed.is_empty());
        driver.verify_text_value("#years", "3").unwrap();
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn reviewed_time_reaches_browser_under_a_one_use_grant() {
        use waypoint_domain::GrantId;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_native_special_controls.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "offline").unwrap();
        let (preview, _) = crate::prepare_reviewed_fill(
            &preview,
            &json!({"selectors":[],"answers":[{"selector":"#time","value":"13:30"}]}),
        )
        .unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("time-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("time-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("time-grant").unwrap(),
            intent_id: IntentId::new(intent.as_str()).unwrap(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        assert_eq!(
            apply_reviewed_text_fields(
                &mut ws,
                &job_id,
                &mut driver,
                url.as_str(),
                &preview,
                &mut grant,
                FillContext {
                    intent: &intent,
                    packet_digest: &packet,
                    source_reviewed: true,
                    timestamp: 1,
                    completed: &mut completed
                }
            )
            .unwrap(),
            1
        );
        assert!(grant.consumed);
        driver.verify_text_value("#time", "13:30").unwrap();
        assert_eq!(completed.len(), 1);
        let mut replay_completed = Vec::new();
        assert!(apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 2,
                completed: &mut replay_completed
            }
        )
        .is_err());
        assert!(replay_completed.is_empty());
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted") && !entry.contains("clicked")));
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn reviewed_local_datetime_reaches_browser_under_a_one_use_grant() {
        use waypoint_domain::GrantId;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_native_special_controls.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(live, &json!({}), "offline").unwrap();
        let (preview, _) = crate::prepare_reviewed_fill(
            &preview,
            &json!({"selectors":[],"answers":[{"selector":"#datetime","value":"2026-11-01T13:30"}]}),
        )
        .unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("time-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("time-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("time-grant").unwrap(),
            intent_id: IntentId::new(intent.as_str()).unwrap(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        assert_eq!(
            apply_reviewed_text_fields(
                &mut ws,
                &job_id,
                &mut driver,
                url.as_str(),
                &preview,
                &mut grant,
                FillContext {
                    intent: &intent,
                    packet_digest: &packet,
                    source_reviewed: true,
                    timestamp: 1,
                    completed: &mut completed
                }
            )
            .unwrap(),
            1
        );
        assert!(grant.consumed);
        driver
            .verify_text_value("#datetime", "2026-11-01T13:30")
            .unwrap();
        assert_eq!(completed.len(), 1);
        let mut replay_completed = Vec::new();
        assert!(apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 2,
                completed: &mut replay_completed
            }
        )
        .is_err());
        assert!(replay_completed.is_empty());
        assert!(driver
            .trace
            .iter()
            .all(|entry| !entry.contains("submitted") && !entry.contains("clicked")));
    }

    #[test]
    #[ignore = "read-only inspection of a public application page"]
    fn live_public_application_structure_is_read_only() {
        let url = std::env::var("WAYPOINT_PUBLIC_APPLICATION_URL")
            .expect("set the public application URL");
        let parsed = url::Url::parse(&url).unwrap();
        let source = crate::manual_job::source(parsed.host_str().unwrap());
        crate::form_links::check_job_and_destination(
            source,
            parsed.origin().ascii_serialization().as_str(),
            waypoint_policy::Operation::Read,
        )
        .unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        assert!(!live.schema.fields.is_empty(), "no fields detected");
        if let Some(path) = std::env::var_os("WAYPOINT_PUBLIC_APPLICATION_SCREENSHOT") {
            use base64::Engine;
            let png = base64::engine::general_purpose::STANDARD
                .decode(driver.screenshot_base64().unwrap())
                .unwrap();
            std::fs::write(path, png).unwrap();
        }
        if std::env::var_os("WAYPOINT_EXPECT_NO_AI_NOTICE").is_some() {
            let (text, truncated) = driver.page_text_bounded(32_000).unwrap();
            println!(
                "no_ai_instruction_detected={} text_truncated={truncated}",
                crate::form_task::possible_no_ai_instruction(&text)
            );
            assert!(crate::form_task::possible_no_ai_instruction(&text));
        }
        let choices = driver.page_custom_choices().unwrap();
        println!(
            "fields={} required={} sensitive={} custom_choices={} expanded={} incomplete_choices={} inventory_incomplete={}",
            live.schema.fields.len(),
            live.schema.fields.iter().filter(|field| field.required).count(),
            live.schema.fields.iter().filter(|field| field.sensitive).count(),
            choices.choices.len(),
            choices.choices.iter().filter(|choice| choice.expanded).count(),
            choices.choices.iter().filter(|choice| choice.options_incomplete).count(),
            choices.incomplete,
        );
        for field in &live.schema.fields {
            if matches!(field.field_type, FormFieldType::TextArea) {
                let normalized = field.label.to_lowercase();
                println!(
                    "text_area label_chars={} mentions_ai={} mentions_without_ai={} sensitive={}",
                    field.label.chars().count(),
                    normalized.contains("ai"),
                    normalized.contains("without ai"),
                    field.sensitive
                );
            }
            if field.label.to_lowercase().contains("phone") {
                println!("phone field label={:?}, type={:?}, required={}, sensitive={}, autocomplete={:?}", field.label, field.field_type, field.required, field.sensitive, field.autocomplete);
            }
            if matches!(field.field_type, FormFieldType::Radio { .. }) {
                println!(
                    "radio={:?} sensitive={} required={}",
                    field.label, field.sensitive, field.required
                );
            }
        }
        let refreshed = driver.inspect_current().unwrap();
        println!(
            "initial_walls={} initial_captcha={} refreshed_walls={} refreshed_captcha={}",
            live.walls.len(),
            live.walls.iter().any(|wall| wall == "captcha present"),
            refreshed.walls.len(),
            refreshed.walls.iter().any(|wall| wall == "captcha present")
        );
        println!(
            "initial_wall_details={:?}; refreshed_wall_details={:?}",
            live.walls, refreshed.walls
        );
        assert!(driver.trace.iter().all(|entry| !entry.contains("typed")
            && !entry.contains("clicked")
            && !entry.contains("submitted")));
    }

    #[test]
    #[ignore = "read-only inspection of a public application page"]
    fn live_workable_custom_choice_inventory_is_read_only() {
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver
            .open("https://apply.workable.com/goglobal/j/4905C591AD/apply/")
            .unwrap();
        let inventory = driver.page_custom_choices().unwrap();
        let location = inventory
            .choices
            .iter()
            .find(|choice| choice.label == "Job location")
            .expect("visible location choice");
        assert!(!location.expanded && location.options.is_empty() && location.options_incomplete);
        assert!(driver.trace.iter().all(|entry| !entry.contains("clicked")
            && !entry.contains("typed")
            && !entry.contains("submitted")));
    }

    #[test]
    fn oversized_suggestion_does_not_block_other_fields() {
        let field = |selector: &str, label: &str, hint: &str, limit| {
            waypoint_applications::form_mapping::FormField {
                context: Default::default(),
                selector: selector.into(),
                label: label.into(),
                field_type: FormFieldType::Text,
                required: true,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: limit,
                min_length_utf16: None,
                pattern: None,
                autocomplete: Some(hint.into()),
            }
        };
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![
                    field("#first", "First name", "given-name", Some(2)),
                    field("#last", "Last name", "family-name", Some(20)),
                ],
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let mut preview = suggest_without_model(
            live,
            &json!({"first_name":"A😀", "last_name":"Example"}),
            "No model",
        )
        .unwrap();
        assert_eq!(preview.suggestions.len(), 1);
        assert_eq!(preview.suggestions[0].field_selector, "#last");
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Suggested value exceeds field limit: First name"));
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Required field needs review: First name"));
        preview.suggestions.push(ProposedMapping {
            field_selector: "#first".into(),
            value: PacketValue::Text("Long".into()),
        });
        refresh_required_review(&mut preview);
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Suggested value exceeds field limit: First name"));
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Required field needs review: First name"));
        preview.suggestions.last_mut().unwrap().value = PacketValue::Text("Al".into());
        preview
            .suggestions
            .push(preview.suggestions.last().unwrap().clone());
        refresh_required_review(&mut preview);
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Suggested value exceeds field limit: First name"));
        assert!(preview
            .manual_review
            .iter()
            .any(|item| item == "Required field needs review: First name"));
        preview.suggestions.pop();
        refresh_required_review(&mut preview);
        assert!(!preview
            .manual_review
            .iter()
            .any(|item| item.contains("First name")));
    }

    #[test]
    fn repeated_field_length_warnings_clear_independently() {
        let field = |selector: &str| waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: selector.into(),
            label: "First name".into(),
            field_type: FormFieldType::Text,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: Some(2),
            min_length_utf16: None,
            pattern: None,
            autocomplete: Some("given-name".into()),
        };
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![field("#first"), field("#second")],
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let mut preview =
            suggest_without_model(live, &json!({"first_name":"Avery"}), "No model").unwrap();
        let first = "Suggested value exceeds field limit: First name (field 1 of 2)";
        let second = "Suggested value exceeds field limit: First name (field 2 of 2)";
        assert!(preview.manual_review.iter().any(|warning| warning == first));
        assert!(preview
            .manual_review
            .iter()
            .any(|warning| warning == second));
        preview.suggestions.push(ProposedMapping {
            field_selector: "#first".into(),
            value: PacketValue::Text("Al".into()),
        });
        refresh_required_review(&mut preview);
        assert!(!preview.manual_review.iter().any(|warning| warning == first));
        assert!(preview
            .manual_review
            .iter()
            .any(|warning| warning == second));
        assert!(preview
            .manual_review
            .iter()
            .any(|warning| warning == "Required field needs review: First name (field 2 of 2)"));
    }

    #[test]
    fn optional_unchecked_checkbox_clears_conflict_without_clearing_required_review() {
        let mut field = waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: "#preference".into(),
            label: "Contact preference".into(),
            field_type: FormFieldType::Checkbox,
            required: false,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: None,
        };
        let warning = "Conflicting suggestions need review: Contact preference".to_string();
        let mut preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![field.clone()],
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![ProposedMapping {
                field_selector: "#preference".into(),
                value: PacketValue::Bool(false),
            }],
            manual_review: vec![warning.clone()],
            model_review_selectors: Default::default(),
        };
        refresh_required_review(&mut preview);
        assert!(!preview.manual_review.contains(&warning));
        field.required = true;
        preview.schema.fields[0] = field;
        preview.manual_review.push(warning.clone());
        refresh_required_review(&mut preview);
        assert!(preview.manual_review.contains(&warning));
        assert!(preview
            .manual_review
            .iter()
            .any(|text| text == "Required field needs review: Contact preference"));
    }

    #[test]
    fn edited_hinted_field_clears_warning_only_after_all_duplicate_labels_are_answered() {
        let field = |selector: &str| waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: selector.into(),
            label: "Phone number".into(),
            field_type: FormFieldType::Text,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: None,
            pattern: None,
            autocomplete: Some("tel-national".into()),
        };
        let fields = vec![field("#first"), field("#second")];
        let warning = crate::suggestions::invalid_suggestion_warning(&fields[0]);
        let mut preview = FormPreview {
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            suggestions: vec![],
            manual_review: vec![warning.clone()],
            model_review_selectors: Default::default(),
        };
        preview.suggestions.push(ProposedMapping {
            field_selector: "#first".into(),
            value: PacketValue::Text("2025550123".into()),
        });
        refresh_required_review(&mut preview);
        assert!(preview.manual_review.contains(&warning));
        preview.suggestions.push(ProposedMapping {
            field_selector: "#second".into(),
            value: PacketValue::Text("2025550123".into()),
        });
        refresh_required_review(&mut preview);
        assert!(!preview.manual_review.contains(&warning));
    }

    #[test]
    fn undersized_profile_suggestion_is_withheld_for_review() {
        let field = waypoint_applications::form_mapping::FormField {
            context: Default::default(),
            selector: "#first".into(),
            label: "First name".into(),
            field_type: FormFieldType::Text,
            required: true,
            sensitive: false,
            editing_mode: None,
            max_length_utf16: None,
            min_length_utf16: Some(3),
            pattern: None,
            autocomplete: Some("given-name".into()),
        };
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![field],
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let mut preview =
            suggest_without_model(live, &json!({"first_name":"😀"}), "No model").unwrap();
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == "Suggested value is shorter than field minimum: First name"));
        preview.suggestions.push(ProposedMapping {
            field_selector: "#first".into(),
            value: PacketValue::Text("A😀".into()),
        });
        refresh_required_review(&mut preview);
        assert!(!preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("shorter than field minimum")));
    }

    #[test]
    fn embedded_frame_keeps_reviewable_main_fields_but_requires_stable_warning() {
        let field = waypoint_applications::form_mapping::FormField {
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
        };
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![field],
                multi_step: false,
                steps: 1,
            },
            walls: vec![waypoint_browser::UNINSPECTED_FRAME_REVIEW.into()],
        };
        let preview =
            suggest_without_model(live, &json!({"first_name":"Fictional"}), "No model").unwrap();
        assert_eq!(preview.suggestions.len(), 1);
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason == waypoint_browser::UNINSPECTED_FRAME_REVIEW));
        assert!(same_reviewable_walls(
            &preview,
            &[waypoint_browser::UNINSPECTED_FRAME_REVIEW.into()]
        ));
        assert!(!same_reviewable_walls(&preview, &[]));
        assert!(!same_reviewable_walls(
            &preview,
            &["captcha present".into()]
        ));
    }

    #[test]
    fn site_invalid_field_remains_reviewable_but_change_requires_rescan() {
        let warning = format!(
            "{}First name",
            waypoint_browser::INVALID_FIELD_REVIEW_PREFIX
        );
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields: vec![waypoint_applications::form_mapping::FormField {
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
                }],
                multi_step: false,
                steps: 1,
            },
            walls: vec![warning.clone()],
        };
        let preview =
            suggest_without_model(live, &json!({"first_name":"Fictional"}), "No model").unwrap();
        assert_eq!(preview.suggestions.len(), 1);
        assert!(preview.manual_review.contains(&warning));
        assert!(same_reviewable_walls(&preview, &[warning]));
        assert!(!same_reviewable_walls(
            &preview,
            &[format!(
                "{}First name — New site message",
                waypoint_browser::INVALID_FIELD_REVIEW_PREFIX
            )]
        ));
        assert!(!same_reviewable_walls(&preview, &[]));
    }

    #[test]
    fn oversized_form_remains_open_for_manual_review() {
        use waypoint_applications::form_mapping::FormField;
        let fields = (0..201)
            .map(|index| FormField {
                context: Default::default(),
                selector: format!("#field-{index}"),
                label: format!("Field {index}"),
                field_type: FormFieldType::Text,
                required: false,
                sensitive: false,
                editing_mode: None,
                max_length_utf16: None,
                min_length_utf16: None,
                pattern: None,
                autocomplete: None,
            })
            .collect();
        let live = LiveForm {
            independent_fields: None,
            origin: "https://example.test".into(),
            schema: FormSchema {
                origin: "https://example.test".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            walls: vec![],
        };
        let preview = suggest_without_model(live, &json!({}), "No model").unwrap();
        assert_eq!(preview.schema.fields.len(), 201);
        assert!(preview.suggestions.is_empty());
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("200-field mapping limit")));
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn offline_form_preview_suggests_exact_matches_and_flags_other_required_fields() {
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-preview.html");
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(
            live,
            &json!({"country":"Germany", "first_name":"Example"}),
            "No eligible local model is loaded",
        )
        .unwrap();
        assert!(preview
            .suggestions
            .iter()
            .any(|item| item.field_selector == "#country"));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Given name")));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("standard autocomplete")));
        assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn month_field_is_detected_filled_and_verified_without_submission() {
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-month.html");
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut browser = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = browser.open(url.as_str()).unwrap();
        let field = live
            .schema
            .fields
            .iter()
            .find(|field| field.selector == "#start")
            .unwrap();
        assert_eq!(field.field_type, FormFieldType::Month);
        let fill = |selector: &str, value: &str| BrowserCommand::Fill {
            selector: selector.into(),
            value: PacketValue::Date(value.into()),
        };
        assert!(browser.execute(&fill("#start", "2019-12")).is_err());
        assert_eq!(browser.text_value_snapshot("#start").unwrap().value, "");
        assert!(browser.execute(&fill("#start", "2023-02-01")).is_err());
        browser.execute(&fill("#start", "2023-02")).unwrap();
        browser.verify_text_value("#start", "2023-02").unwrap();
        assert!(browser.execute(&fill("#day", "2023-02")).is_err());
        assert_eq!(browser.text_value_snapshot("#day").unwrap().value, "");
        assert!(browser.trace.iter().all(|line| !line.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn obscured_rich_text_is_not_filled() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-obscured-rich-text.html");
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver.open(url.as_str()).unwrap();
        let fill = |selector: &str| BrowserCommand::Fill {
            selector: selector.into(),
            value: PacketValue::Text("Fictional answer".into()),
        };
        assert!(driver.execute(&fill("#covered")).is_err());
        assert_eq!(driver.text_value_snapshot("#covered").unwrap().value, "");
        assert!(driver.execute(&fill("#focus-covered")).is_err());
        assert_eq!(
            driver.text_value_snapshot("#focus-covered").unwrap().value,
            ""
        );
        driver.execute(&fill("#clear")).unwrap();
        driver
            .verify_text_value("#clear", "Fictional answer")
            .unwrap();
        // The last inserted segment can change the page after pre-write checks.
        // A partial value can remain, but must not be reported as success.
        for selector in ["#input-covered", "#focus-shift"] {
            assert!(driver
                .execute(&BrowserCommand::Fill {
                    selector: selector.into(),
                    value: PacketValue::Text("\u{03a9}".into()),
                })
                .is_err());
        }
        assert_eq!(
            driver.text_value_snapshot("#input-covered").unwrap().value,
            "\u{03a9}"
        );
        assert_eq!(driver.text_value_snapshot("#other").unwrap().value, "");
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn field_hidden_before_write_is_not_modified() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-hidden-before-write.html");
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        driver.open(url.as_str()).unwrap();
        let fill = |selector: &str, value: &str| BrowserCommand::Fill {
            selector: selector.into(),
            value: PacketValue::Text(value.into()),
        };
        driver.execute(&fill("#first", "Avery")).unwrap();
        let error = driver.execute(&fill("#last", "Example")).unwrap_err();
        assert!(error.to_string().contains("no longer visibly rendered"));
        assert_eq!(driver.text_value_snapshot("#last").unwrap().value, "");
        let commands = [
            BrowserCommand::SelectOption {
                selector: "#country".into(),
                label: "Germany".into(),
            },
            BrowserCommand::Fill {
                selector: "#consent".into(),
                value: PacketValue::Bool(true),
            },
            BrowserCommand::Fill {
                selector: "#start".into(),
                value: PacketValue::Date("2026-12-01".into()),
            },
        ];
        for command in &commands {
            assert!(driver
                .execute(command)
                .unwrap_err()
                .to_string()
                .contains("no longer visibly rendered"));
        }
        assert_eq!(
            driver.selected_option_snapshot("#country").unwrap().value,
            ""
        );
        assert_eq!(
            driver
                .choice_snapshot("#consent", "checkbox")
                .unwrap()
                .checked,
            Some(false)
        );
        assert_eq!(driver.text_value_snapshot("#start").unwrap().value, "");
        assert!(driver
            .execute(&fill("#focus-target", "Should not be entered"))
            .is_err());
        assert_eq!(
            driver.text_value_snapshot("#focus-target").unwrap().value,
            ""
        );
        driver
            .execute(&fill("#stable-rich", "First line\nSecond line"))
            .unwrap();
        driver
            .verify_text_value("#stable-rich", "First line\nSecond line")
            .unwrap();
        assert!(driver
            .execute(&fill("#rich", "First line\nSecond line"))
            .is_err());
        assert_eq!(driver.text_value_snapshot("#other").unwrap().value, "");
        let hidden_radio = BrowserCommand::SelectRadio {
            selector: "#remote".into(),
            label: "Remote".into(),
        };
        assert!(driver.execute(&hidden_radio).is_err());
        assert!(driver
            .choice_snapshot("#remote", "radio")
            .unwrap()
            .selections
            .is_empty());
        let visible_radio = BrowserCommand::SelectRadio {
            selector: "#hidden-anchor".into(),
            label: "Visible".into(),
        };
        driver.execute(&visible_radio).unwrap();
        assert_eq!(
            driver
                .choice_snapshot("#visible-option", "radio")
                .unwrap()
                .selections[0]
                .value,
            "visible"
        );
        assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser against a fictional form without submitting"]
    fn hidden_filled_field_stops_later_writes_in_browser() {
        use waypoint_domain::GrantId;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/form-disappearing-field.html");
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = suggest_without_model(
            live,
            &json!({"first_name":"Avery","last_name":"Example"}),
            "No model",
        )
        .unwrap();
        assert_eq!(preview.suggestions.len(), 2);
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("disappearing-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("disappearing-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("disappearing-grant").unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        let error = apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed,
            },
        )
        .unwrap_err();
        assert!(error.contains("After filling"), "{error}");
        assert_eq!(completed.len(), 1);
        driver.verify_text_value("#last", "").unwrap();
        assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
    }

    #[test]
    #[ignore = "starts a local browser and does not submit"]
    fn offline_autocomplete_can_be_reviewed_and_filled_without_submission() {
        check_autocomplete_in_browser(false);
    }

    #[test]
    #[ignore = "starts a local browser and does not submit"]
    fn newly_revealed_question_requires_review_after_prefill() {
        check_autocomplete_in_browser(true);
    }

    fn check_autocomplete_in_browser(dynamic: bool) {
        use waypoint_domain::GrantId;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(if dynamic {
            "tests/form-autocomplete-dynamic.html"
        } else {
            "tests/form-autocomplete.html"
        });
        let url = url::Url::from_file_path(fixture).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        assert_eq!(
            live.schema.fields[0].autocomplete.as_deref(),
            Some("section-app given-name")
        );
        let preview = suggest_without_model(
            live,
            &json!({"first_name":"Example","email":"example@example.invalid"}),
            "No model",
        )
        .unwrap();
        assert_eq!(preview.suggestions.len(), 1);
        assert_eq!(preview.suggestions[0].field_selector, "#candidate");
        assert!(!preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#ambiguous"));
        assert!(!preview
            .suggestions
            .iter()
            .any(|mapping| mapping.field_selector == "#conflicting-type"));
        assert!(preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Preferred location")));
        assert!(!same_reviewable_walls(
            &preview,
            &["captcha present".into()]
        ));
        assert!(!same_reviewable_walls(&preview, &[]));
        assert!(driver
            .trace
            .iter()
            .all(|line| !line.contains("typed") && !line.contains("submitted")));
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("autocomplete-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("autocomplete-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("autocomplete-grant").unwrap(),
            intent_id: IntentId::new(intent.as_str()).unwrap(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        let result = apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            url.as_str(),
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut completed,
            },
        );
        if dynamic {
            let error = result.unwrap_err();
            assert!(error.contains("form changed after filling"), "{error}");
            assert_eq!(completed.len(), 1);
            assert!(grant.consumed);
        } else {
            assert_eq!(result.unwrap(), 1);
        }
        assert_eq!(
            driver
                .read_attribute("#candidate", "data-seen")
                .unwrap()
                .as_deref(),
            Some("Example")
        );
        assert_eq!(driver.read_attribute("#permit", "value").unwrap(), None);
        driver.verify_text_value("#conflicting-type", "").unwrap();
        assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local browser and does not submit"]
    fn reviewed_prefill_reaches_a_visible_embedded_form_after_hidden_frames() {
        use waypoint_domain::GrantId;
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        for (filename, text_option) in [
            ("form_iframe_controls.html", false),
            ("form_iframe_nested.html", false),
            ("form_shadow.html", false),
            ("form_mixed_scopes.html", false),
            ("form_four_scopes.html", false),
            ("form_datalist.html", false),
            ("form_datalist.html", true),
        ] {
            let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../crates/waypoint_browser/tests/fixtures")
                .join(filename);
            let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
            let live = driver.open(url.as_str()).unwrap();
            let mut preview = suggest_without_model(
                live,
                &json!({"first_name":"Fictional","country":"Germany"}),
                "No model",
            )
            .unwrap();
            // The fixtures deliberately use labels such as "Name" and "Region"
            // that do not establish the more specific autocomplete value. Model
            // a user-reviewed correction rather than silently trusting the hint.
            assert!(preview.suggestions.is_empty(), "{filename}");
            let hint = if filename == "form_datalist.html" {
                "country-name"
            } else {
                "given-name"
            };
            let field = preview
                .schema
                .fields
                .iter()
                .find(|field| {
                    if text_option {
                        field.selector == "#text-option"
                    } else {
                        field.autocomplete.as_deref() == Some(hint)
                    }
                })
                .unwrap_or_else(|| panic!("Missing {hint} field in {filename}"));
            preview.suggestions.push(ProposedMapping {
                field_selector: field.selector.clone(),
                value: PacketValue::Text(
                    if text_option {
                        "New Zealand"
                    } else if filename == "form_datalist.html" {
                        "Germany"
                    } else {
                        "Fictional"
                    }
                    .into(),
                ),
            });
            assert_eq!(preview.suggestions.len(), 1);
            let selector = preview.suggestions[0].field_selector.clone();
            assert!(
                selector.starts_with("waypoint-frame:")
                    || selector.starts_with("waypoint-shadow:")
                    || (filename == "form_datalist.html"
                        && (selector == "#region" || selector == "#text-option"))
            );
            assert!(preview
                .manual_review
                .iter()
                .any(|wall| wall == waypoint_browser::UNINSPECTED_FRAME_REVIEW
                    || wall == waypoint_browser::SHADOW_FORM_REVIEW
                    || wall == waypoint_browser::NATIVE_DATALIST_REVIEW));
            let mut ws = Workspace::in_memory().unwrap();
            let job_id = JobIdentityId::new("embedded-fixture").unwrap();
            ws.import_job(waypoint_store::StoredJob {
                id: job_id.clone(),
                title: "Role".into(),
                employer: "Example".into(),
                location: String::new(),
                state: ApplicationState::Shortlisted,
                canonical_url: Some(url.to_string()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "user_supplied_url".into(),
                requisition_id: None,
                posted_at: None,
            })
            .unwrap();
            let intent = IntentId::new("embedded-intent").unwrap();
            let packet = Sha256Digest::of("fictional profile");
            let mut grant = ApprovalGrant {
                id: GrantId::new("embedded-grant").unwrap(),
                intent_id: intent.clone(),
                bound_payload_sha256: Sha256Digest::of(
                    &serde_json::to_string(&preview.suggestions).unwrap(),
                ),
                profile_revision: 1,
                packet_sha256: packet.clone(),
                form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
                destination_origin: preview.schema.origin.clone(),
                operation: GrantOperation::Prefill,
                nonce: "fixture".into(),
                explicit_user_gesture: true,
                consumed: false,
                expired: false,
            };
            let mut completed = Vec::new();
            assert_eq!(
                apply_reviewed_text_fields(
                    &mut ws,
                    &job_id,
                    &mut driver,
                    url.as_str(),
                    &preview,
                    &mut grant,
                    FillContext {
                        intent: &intent,
                        packet_digest: &packet,
                        source_reviewed: true,
                        timestamp: 1,
                        completed: &mut completed
                    }
                )
                .unwrap(),
                1
            );
            if filename == "form_datalist.html" {
                driver
                    .verify_choice(&BrowserCommand::SelectOption {
                        selector: selector.clone(),
                        label: if text_option {
                            "New Zealand"
                        } else {
                            "Germany"
                        }
                        .into(),
                    })
                    .unwrap();
            } else {
                driver.verify_text_value(&selector, "Fictional").unwrap();
            }
            assert!(grant.consumed);
            assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
        }
    }

    #[test]
    #[ignore = "starts a local browser with a fictional profile and does not submit"]
    fn model_radio_suggestion_can_be_reviewed_and_filled() {
        use waypoint_domain::GrantId;
        struct RadioModel;
        impl Inference for RadioModel {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }
            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                Ok((
                    json!({"mappings":[{"selector":"#de","profile_key":"country"}],"manual_review":[]}),
                    UsageReport {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        wall_time_ms: 0,
                    },
                ))
            }
        }
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/radio-profile.html");
        let url = url::Url::from_file_path(fixture).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let preview = inspect_and_suggest(
            &mut driver,
            &mut RadioModel,
            &url,
            &json!({"country":"Germany"}),
        )
        .unwrap();
        assert_eq!(preview.suggestions.len(), 1);
        assert!(preview.manual_review.is_empty());
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("radio-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Fixture".into(),
            location: "".into(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.clone()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let intent = IntentId::new("radio-intent").unwrap();
        let packet = Sha256Digest::of("fictional profile");
        let mut grant = ApprovalGrant {
            id: GrantId::new("radio-grant").unwrap(),
            intent_id: IntentId::new(intent.as_str()).unwrap(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&preview.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut model_flagged = preview.clone();
        model_flagged
            .model_review_selectors
            .insert(preview.suggestions[0].field_selector.clone());
        assert!(apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            &url,
            &model_flagged,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 1,
                completed: &mut Vec::new()
            }
        )
        .is_err());
        assert!(!grant.consumed);
        assert_eq!(
            apply_reviewed_text_fields(
                &mut ws,
                &job_id,
                &mut driver,
                &url,
                &preview,
                &mut grant,
                FillContext {
                    intent: &intent,
                    packet_digest: &packet,
                    source_reviewed: true,
                    timestamp: 1,
                    completed: &mut Vec::new()
                }
            )
            .unwrap(),
            1
        );
        assert_eq!(
            driver
                .read_attribute("#de", "data-seen")
                .unwrap()
                .as_deref(),
            Some("true")
        );
        assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
    }

    #[test]
    #[ignore = "starts one local headless browser; no employer page or model is used"]
    fn reads_actual_fixture_and_proposes_mapping_without_submitting() {
        use waypoint_domain::GrantId;
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-preview.html");
        let url = format!(
            "file:///{}",
            fixture.display().to_string().replace('\\', "/")
        );
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let result = inspect_and_suggest(
            &mut driver,
            &mut Model,
            &url,
            &json!({"first_name":"Synthetic"}),
        )
        .unwrap();
        assert!(result
            .schema
            .fields
            .iter()
            .any(|field| field.selector == "#candidate"));
        assert_eq!(result.suggestions.len(), 1);
        assert_eq!(result.suggestions[0].field_selector, "#candidate");
        assert!(result
            .manual_review
            .iter()
            .any(|reason| reason.contains("Work authorization")));
        let intent = IntentId::new("fixture-intent").unwrap();
        let packet = Sha256Digest::of("fictional candidate packet");
        let snapshot = driver.text_value_snapshot("#candidate").unwrap();
        assert_eq!(snapshot.value, "Old value");
        let mut replacements = ReviewedReplacements::new();
        replacements.insert(
            "#candidate".into(),
            text_snapshot_digest(intent.as_str(), "#candidate", &snapshot),
        );
        let payload = fill_payload_digest(&result, &replacements).unwrap();
        let schema = Sha256Digest::of(&result.schema.schema_hash_input());
        let mut ws = Workspace::in_memory().unwrap();
        let job_id = JobIdentityId::new("prefill-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job_id.clone(),
            title: "Role".into(),
            employer: "Fixture".into(),
            location: "".into(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.clone()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let mut grant = ApprovalGrant {
            id: GrantId::new("fixture-grant").unwrap(),
            intent_id: IntentId::new("fixture-intent").unwrap(),
            bound_payload_sha256: payload,
            profile_revision: 1,
            packet_sha256: Sha256Digest::of("fictional candidate packet"),
            form_schema_sha256: schema,
            destination_origin: result.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "fixture".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        assert_eq!(
            apply_reviewed_text_fields_with_replacements(
                &mut ws,
                &job_id,
                &mut driver,
                &url,
                (&result, &replacements, None),
                &mut grant,
                FillContext {
                    intent: &intent,
                    packet_digest: &packet,
                    source_reviewed: true,
                    timestamp: 1,
                    completed: &mut Vec::new()
                }
            )
            .unwrap(),
            1
        );
        assert_eq!(
            driver
                .read_attribute("#candidate", "data-seen")
                .unwrap()
                .as_deref(),
            Some("Synthetic")
        );
        assert!(grant.consumed);
        assert!(apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            &url,
            &result,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 2,
                completed: &mut Vec::new()
            }
        )
        .is_err());
        let partial = FormPreview {
            model_review_selectors: Default::default(),
            schema: result.schema.clone(),
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#candidate".into(),
                    value: PacketValue::Text("Synthetic".into()),
                },
                ProposedMapping {
                    field_selector: "#email".into(),
                    value: PacketValue::Text("invalid-email".into()),
                },
            ],
            manual_review: vec![],
        };
        let mut partial_grant = ApprovalGrant {
            id: GrantId::new("partial-grant").unwrap(),
            intent_id: IntentId::new(intent.as_str()).unwrap(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&partial.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&partial.schema.schema_hash_input()),
            destination_origin: partial.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "partial".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        assert!(apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            &url,
            &partial,
            &mut partial_grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 3,
                completed: &mut completed
            }
        )
        .is_err());
        assert!(completed.is_empty());
        assert!(!partial_grant.consumed);
        let changed = FormPreview {
            model_review_selectors: Default::default(),
            schema: result.schema.clone(),
            suggestions: vec![
                ProposedMapping {
                    field_selector: "#candidate".into(),
                    value: PacketValue::Text("Synthetic".into()),
                },
                ProposedMapping {
                    field_selector: "#later-answer".into(),
                    value: PacketValue::Text("Later".into()),
                },
            ],
            manual_review: vec![],
        };
        let mut changed_grant = ApprovalGrant {
            id: GrantId::new("changed-grant").unwrap(),
            intent_id: IntentId::new(intent.as_str()).unwrap(),
            bound_payload_sha256: Sha256Digest::of(
                &serde_json::to_string(&changed.suggestions).unwrap(),
            ),
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&changed.schema.schema_hash_input()),
            destination_origin: changed.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: "changed".into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        let error = apply_reviewed_text_fields(
            &mut ws,
            &job_id,
            &mut driver,
            &url,
            &changed,
            &mut changed_grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: 4,
                completed: &mut completed,
            },
        )
        .unwrap_err();
        assert!(error.contains("Given name"), "{error}");
        assert_eq!(completed.len(), 2);
        assert!(driver.trace.iter().all(|line| !line.contains("submitted")));
        let ambiguous =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/form-ambiguous.html");
        let ambiguous_url = format!(
            "file:///{}",
            ambiguous.display().to_string().replace('\\', "/")
        );
        let blocked = driver.open(&ambiguous_url).unwrap();
        let selectors: std::collections::HashSet<_> = blocked
            .schema
            .fields
            .iter()
            .map(|field| field.selector.as_str())
            .collect();
        assert_eq!(blocked.schema.fields.len(), 2);
        assert_eq!(selectors.len(), 2, "fixture controls must be distinguished");
    }
}

//! Explicit, source-bound entry into one recorded cross-origin frame.
#[cfg(windows)]
#[path = "recorded_dialog.rs"]
mod dialog;
#[cfg(windows)]
pub use dialog::{DialogChoice, DialogDescription, RecordedDialog, RecordedDialogOutcome};
#[cfg(windows)]
#[path = "recorded_summary.rs"]
mod summary;
#[cfg(windows)]
pub use summary::{
    RecordedAttachmentVerification, RecordedAttachmentWitness, RecordedSummaryCapture,
    RecordedSummaryRegion, SummaryAnswer, SummaryKey,
};
#[cfg(windows)]
#[path = "recorded_document_transition.rs"]
mod section_document;
#[cfg(windows)]
pub use section_document::RecordedDocumentTransition;

use super::*;
#[cfg(windows)]
#[path = "composite_navigation.rs"]
mod composite_navigation;
use crate::frame_identity::FrameCensusLease;
#[cfg(windows)]
use crate::frame_identity::{InlineRecordedAddress, InlineRecordedScope};
#[cfg(windows)]
use composite_navigation::CompositeNavigation;
use std::{
    borrow::Cow,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::atomic::{AtomicU64, Ordering},
};
use waypoint_applications::driver::SelectSnapshot;
const PREFIX: &str = "waypoint-captured:";
static NEXT_SCOPE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct CapturedFrame {
    id: String,
    origin: String,
    label: String,
    parent_session: String,
    parent_frame: String,
    parent_loader: String,
    parent_url: String,
    owner: u64,
    target: String,
    loader: String,
    url: String,
}
impl CapturedFrame {
    /// Returns the opaque identity of this captured frame, not its URL or permission to enter it.
    pub fn id(&self) -> &str {
        &self.id
    }
    /// Returns the recorded frame origin as observed during its census.
    pub fn origin(&self) -> &str {
        &self.origin
    }
    /// Returns the observed human-readable frame label; it is not an identity key.
    pub fn label(&self) -> &str {
        &self.label
    }
}
pub struct CapturedFrames {
    pub frames: Vec<CapturedFrame>,
    pub uninspected: usize,
    pub truncated: bool,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedFieldKind {
    Text,
    Number,
    Month,
    Select,
    Radio,
    File,
}

impl RecordedFieldKind {
    /// Returns the control appearance used for both visual inspection and saved target readback.
    /// The native schema distinguishes number and month inputs from plain text boxes.
    pub fn visual_target(self) -> &'static str {
        match self {
            Self::Text | Self::Number | Self::Month => "text",
            Self::Select => "select",
            Self::Radio => "radio",
            Self::File => "file",
        }
    }

    fn reads_native_input(self) -> bool {
        matches!(self, Self::Text | Self::Number | Self::Month)
    }
}

#[cfg(windows)]
pub enum RecordedSectionOutcome {
    /// A witnessed section or document transition. The destination can require
    /// manual review, so the next round must inspect its own entry barriers.
    Advanced {
        label: String,
        form: LiveForm,
        document_transition: Option<RecordedDocumentTransition>,
        read_only_document: Option<Box<RecordedViewDocument>>,
    },
    /// Read-only evidence after a guarded click that did not establish progress.
    ReviewRequired {
        reason: RecordedSectionStop,
        form: LiveForm,
        image: String,
        summary: Option<Result<Box<RecordedSummaryCapture>, DriverError>>,
        document_transition: Option<RecordedDocumentTransition>,
        document: Box<RecordedViewDocument>,
    },
    Stopped(RecordedSectionStop),
}

#[cfg(windows)]
#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedSectionStop {
    NoForwardControl,
    IncompleteControls,
    AmbiguousControl,
    UnsupportedControl,
    RequiredFieldsUnverified,
    LimitReached,
    ControlChanged,
    DocumentChanged,
    PageNeedsReview,
    RelatedPageNeedsReview,
    WorkerNeedsReview,
    TransportNeedsReview,
    FieldChanged,
    ReplayGap,
    NoNewSection,
    NoEditableFields,
    UnexpectedTransition,
    NavigationNeedsReview,
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedSectionIntent {
    Advance,
    Review,
    /// The saved workflow can reach another editable section or a final review.
    Continue,
    /// Open an intermediate list of entries with a route to another item.
    ItemList,
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RecordedSectionChoice {
    pub control: usize,
    pub intent: RecordedSectionIntent,
}

#[cfg(windows)]
#[derive(serde::Serialize)]
pub struct RecordedSectionOption {
    pub id: usize,
    pub label: String,
    pub eligible: bool,
    /// Advisory evidence only. Absence means there was no proved transition.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub disabled_before_entry: bool,
}

/// One view's pre-entry observations. Never persist selectors or backend IDs
/// as a reusable navigation instruction.
#[cfg(windows)]
pub struct RecordedSectionBaseline {
    document: RecordedViewDocument,
    schema: String,
    on_container: bool,
    disabled: Vec<(PageControl, u64)>,
}

#[cfg(windows)]
impl RecordedSectionBaseline {
    fn was_disabled(&self, control: &PageControl, backend: Option<u64>) -> bool {
        !control.disabled
            && self.disabled.iter().any(|(old, id)| {
                Some(*id) == backend
                    && old.label == control.label
                    && old.selector == control.selector
            })
    }
}

/// An advisory planner and an independent visual check of the selected button.
#[cfg(windows)]
pub trait RecordedSectionReviewer {
    /// Optional context for a single verified entry interval.
    fn before_entry(&self) -> Option<&RecordedSectionBaseline> {
        None
    }

    /// Capture the current viewport on demand, after entries and option discovery.
    /// A proposal still requires fresh native and visual target verification.
    fn choose(
        &mut self,
        form: &LiveForm,
        options: &[RecordedSectionOption],
        capture: &mut dyn FnMut() -> Result<String, DriverError>,
    ) -> Result<Option<RecordedSectionChoice>, DriverError>;
    fn verify(&mut self, target: &RecordedTargetCapture) -> Result<(), DriverError>;
}

#[cfg(windows)]
#[derive(Clone, Copy)]
/// Retained host inspection and verified answers for a separately hosted editor.
pub struct RecordedParent<'a> {
    pub form: &'a LiveForm,
    pub entries: &'a [&'a RecordedFieldCapture],
}

#[cfg(windows)]
pub(super) struct MixedFrame {
    frame: CapturedFrame,
    // At most the broker's bounded document-response inventory. Retain
    // only this child's acknowledgments, never page bytes or field values.
    responses: Vec<Value>,
}

#[cfg(windows)]
pub(super) struct RecordedNavigation<'a> {
    pub(super) button: u64,
    document: &'a RecordedDocument,
    inline: Option<&'a InlineRecordedScope>,
    parent: Option<RecordedParent<'a>>,
    composite: Option<CompositeNavigation<'a>>,
    form: &'a LiveForm,
    entries: &'a [&'a RecordedFieldCapture],
    controls: &'a PageControls,
}

impl RecordedChoiceTarget<'_> {
    /// Opening a menu or hovering over an option can reset earlier answers
    /// without changing the form schema. Read each answer and share one
    /// closing inspection across the trigger and the earlier questions.
    pub(super) fn recheck(self, driver: &mut CdpDriver) -> Result<(), DriverError> {
        let current = driver.recheck_recorded_answers(self.entries)?;
        if current.native_question(self.selector) != Some(self.question) {
            return Err(DriverError(
                "The saved dropdown changed ownership. Inspect it again.".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(windows)]
impl RecordedNavigation<'_> {
    /// Hover can change an answer without changing the button or form schema.
    /// Recheck the reviewed scope and native answers before pressing the button.
    pub(super) fn recheck(
        &self,
        driver: &mut CdpDriver,
        selector: &str,
    ) -> Result<(), ClickFailure> {
        if driver.recorded_document()? != *self.document {
            return Err(review().into());
        }
        if let Some(composite) = &self.composite {
            composite.recheck(driver)?;
        } else {
            if let Some(parent) = self.parent {
                // Parent fields are rechecked separately after leaving the
                // frame. A parent ambiguity cannot revoke child answers.
                driver
                    .verify_parent_for_navigation(parent)
                    .map_err(ClickFailure::ParentReview)?;
            }
            if driver.inspect_current()? != *self.form
                || driver.recorded_section_controls(self.inline)? != *self.controls
            {
                return Err(review().into());
            }
        }
        driver
            .verify_recorded_fields(self.entries)
            .map_err(ClickFailure::FieldChanged)?;
        if driver.recorded_field_backend(selector)? != self.button {
            return Err(review().into());
        }
        Ok(())
    }
}

#[cfg(windows)]
enum SectionReview<'a> {
    KnownLabels(&'a mut dyn FnMut(&RecordedTargetCapture) -> Result<(), DriverError>),
    Planned(
        &'a mut dyn RecordedSectionReviewer,
        Option<&'a RecordedViewDocument>,
    ),
}

#[cfg(any(windows, test))]
fn recorded_forward_label(label: &str) -> bool {
    let label = label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    matches!(
        label.trim_end_matches(['→', '»', '>']).trim_end(),
        "next"
            | "continue"
            | "next step"
            | "next section"
            | "continue section"
            | "continue to next step"
            | "continue to next section"
            | "weiter"
            | "nächster schritt"
            | "suivant"
            | "étape suivante"
            | "siguiente"
            | "paso siguiente"
    )
}

#[cfg(windows)]
fn restricted_section_label(label: &str) -> bool {
    label
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "submit"
                    | "send"
                    | "apply"
                    | "save"
                    | "delete"
                    | "remove"
                    | "discard"
                    | "withdraw"
                    | "accept"
                    | "sign"
                    | "finish"
                    | "absenden"
                    | "senden"
                    | "speichern"
                    | "löschen"
                    | "soumettre"
                    | "envoyer"
                    | "enregistrer"
                    | "enviar"
                    | "guardar"
                    | "eliminar"
                    | "invia"
                    | "inviare"
                    | "salva"
            )
        })
}

#[cfg(windows)]
fn section_fields(form: &LiveForm) -> std::collections::BTreeSet<Vec<String>> {
    form.schema
        .fields
        .iter()
        .map(|field| {
            field
                .context
                .sections
                .iter()
                .map(|section| section.label.as_str())
                .chain(std::iter::once(field.label.as_str()))
                .map(|text| {
                    text.split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                })
                .collect()
        })
        .collect()
}

/// Pixels with independently verified field state in a recorded form.
/// Only the recorded driver can construct this evidence.
pub struct RecordedFieldCapture {
    image: String,
    detail: RecordedDetailCapture,
    input_panes: Option<Result<RecordedInputPanes, String>>,
    native_text_without_placeholder: bool,
    label: String,
    kind: RecordedFieldKind,
    required_marker: bool,
    command: BrowserCommand,
    network_before: u64,
    document: RecordedDocument,
    control: RecordedControlIdentity,
    observed_value: String,
    selection: Option<RecordedSelection>,
    value_comparison: &'static str,
    file_group_label: Option<String>,
    file_group_context: Option<waypoint_applications::form_mapping::FormFieldContext>,
    binding: RecordedFieldBinding,
    continuation: Option<LiveForm>,
}

pub struct RecordedInputPanes {
    pub start: String,
    pub end: String,
    pub extent: u32,
    pub width: u32,
}

enum RecordedSelection {
    Snapshot(SelectSnapshot),
    Combobox(crate::recorded_combobox::RecordedComboboxSelection),
}

impl RecordedSelection {
    fn option(&self) -> &SelectSnapshot {
        match self {
            Self::Snapshot(option) => option,
            Self::Combobox(proof) => &proof.option,
        }
    }
}

#[cfg(windows)]
pub struct RecordedDropdownInspection {
    pub form: LiveForm,
    pub open: bool,
}

struct RecordedFieldBinding {
    field: FormField,
    backend: u64,
    form: LiveForm,
}

type VerifyFieldDocument<'a> = &'a dyn Fn(&mut CdpDriver) -> Result<(), DriverError>;

struct RecordedFieldScope<'a> {
    progressive: bool,
    verify_document: Option<VerifyFieldDocument<'a>>,
}

/// A fresh, focused target image made by the recorded driver before an action.
/// The caller may refuse the action; accepting never bypasses native checks.
pub struct RecordedTargetCapture {
    image: String,
    detail: RecordedDetailCapture,
    label: String,
    kind: &'static str,
    required_marker: bool,
    file_group_label: Option<String>,
    witness: Option<RecordedFieldWitness>,
}

#[derive(Default)]
struct RecordedDetailCapture {
    image: Option<String>,
    error: Option<String>,
    focus: Option<[f64; 4]>,
    label_focus: Option<[f64; 4]>,
    section_focus: Vec<[f64; 4]>,
}

struct RecordedCustomRadio {
    option_node: u64,
    group_path: String,
    selected: bool,
}

/// Legacy native identity plus separate read-only structural evaluation identity.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RecordedControlIdentity {
    origin: String,
    selector: String,
    sections: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logical: Option<LogicalControlIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logical_error: Option<String>,
}

impl RecordedControlIdentity {
    /// Returns the captured control's ordered section labels, outermost first.
    pub fn sections(&self) -> &[String] {
        &self.sections
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
struct LogicalControlIdentity {
    schema: u8,
    document_url: String,
    selector: String,
    scopes: Vec<LogicalControlScope>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum LogicalControlScope {
    Frame {
        owner_selector: String,
        document_url: String,
    },
    Shadow {
        owner_selector: String,
    },
}

/// Only an observed recorded target can create this read-only witness.
#[derive(Clone)]
pub struct RecordedFieldWitness {
    selector: String,
    control: RecordedControlIdentity,
    schema: waypoint_applications::form_mapping::FormSchema,
    document: RecordedDocument,
    network_before: u64,
    kind: RecordedFieldKind,
}

/// Coherent current evidence; it never proves successful or valid entry.
pub struct RecordedFieldObservation {
    image: String,
    value: Option<String>,
    control: RecordedControlIdentity,
}
impl RecordedFieldObservation {
    /// Returns the recorded observation image as base64 PNG text.
    pub fn image(&self) -> &str {
        &self.image
    }
    /// Returns the observed scalar readback when available; None is not proof of an empty input.
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
    /// Returns the control identity bound to this observation.
    pub fn control(&self) -> &RecordedControlIdentity {
        &self.control
    }
}

fn required_marker_unambiguous(form: &LiveForm, field: &FormField) -> bool {
    let normalized = |label: &str| {
        label
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let label = normalized(&field.label);
    field.required
        && !label.is_empty()
        && !label.ends_with('*')
        && form
            .schema
            .fields
            .iter()
            .filter(|other| {
                let other = normalized(&other.label);
                other == label
                    || other
                        .strip_suffix('*')
                        .is_some_and(|base| base.trim_end() == label)
            })
            .count()
            == 1
}

/// A bare label in the overview can belong to a neighbor only if the schema
/// independently identifies exactly two distinct groups with that question.
fn paired_text_label(
    fields: &[FormField],
    selector: &str,
    path: &str,
    sections: &[String],
) -> bool {
    use waypoint_applications::form_mapping::FormFieldType;
    let Some(leaf) = path.strip_prefix(&format!("{} — ", sections.join(" — "))) else {
        return false;
    };
    if sections.is_empty() || leaf.trim().is_empty() || leaf.contains('—') {
        return false;
    }
    let normalize = |text: &str| text.trim().trim_end_matches('*').trim().to_lowercase();
    let key = normalize(leaf);
    let mut same = fields
        .iter()
        .filter(|field| normalize(field.label.rsplit('—').next().unwrap_or_default()) == key);
    let (Some(a), Some(b), None) = (same.next(), same.next(), same.next()) else {
        return false;
    };
    let (target, peer) = if a.selector == selector {
        (a, b)
    } else {
        (b, a)
    };
    let explicit = |field: &FormField| {
        !field.sensitive
            && matches!(field.field_type, FormFieldType::Text | FormFieldType::Email)
            && !field.context.sections.is_empty()
            && field.context.sections.iter().all(|group| {
                !group.inferred && !group.id.is_empty() && !group.label.trim().is_empty()
            })
    };
    if target.selector != selector
        || peer.selector == selector
        || target.label != path
        || !explicit(target)
        || !explicit(peer)
        || target.field_type != peer.field_type
        || !target
            .context
            .sections
            .iter()
            .map(|g| &g.label)
            .eq(sections)
    {
        return false;
    }
    let neighbor = peer
        .context
        .sections
        .iter()
        .map(|g| g.label.as_str())
        .collect::<Vec<_>>()
        .join(" — ");
    target.context.sections.last().map(|g| &g.id) != peer.context.sections.last().map(|g| &g.id)
        && peer.label == format!("{neighbor} — {leaf}")
        && normalize(&peer.label) != normalize(path)
}

/// A file chooser may be visually named by its explicit enclosing group while
/// its input has a hidden button label. Never infer an alternative from words.
fn unique_file_group_label(form: &LiveForm, field: &FormField) -> Option<String> {
    use waypoint_applications::form_mapping::FormFieldType;
    if field.field_type != FormFieldType::File || field.context.sections.is_empty() {
        return None;
    }
    if field
        .context
        .sections
        .iter()
        .any(|section| section.inferred || section.id.is_empty() || section.label.trim().is_empty())
    {
        return None;
    }
    let group = field.context.sections.last()?;
    let label = field
        .context
        .sections
        .iter()
        .map(|s| s.label.as_str())
        .collect::<Vec<_>>()
        .join(" — ");
    if label.len() > 300 || !field.label.starts_with(&format!("{label} — ")) {
        return None;
    }
    let same_group = form
        .schema
        .fields
        .iter()
        .filter(|other| {
            other.field_type == FormFieldType::File
                && other.context.sections.iter().any(|s| s.id == group.id)
        })
        .count();
    let labels = |field: &FormField| {
        field
            .context
            .sections
            .iter()
            .map(|s| {
                s.label
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
            .collect::<Vec<_>>()
    };
    let path = labels(field);
    let same_name = form
        .schema
        .fields
        .iter()
        .filter(|other| other.field_type == FormFieldType::File && labels(other) == path)
        .count();
    (same_group == 1 && same_name == 1).then_some(label)
}

impl RecordedTargetCapture {
    /// Returns whether this capture includes stable native-associated detail focus.
    pub fn associated_label_detail(&self) -> bool {
        self.detail.focus.is_some()
    }
    /// Returns a cloned read-only field witness if the capture established one.
    pub fn witness(&self) -> Option<RecordedFieldWitness> {
        self.witness.clone()
    }
    /// Returns the witness-bound control identity, or None without a valid witness.
    pub fn control(&self) -> Option<&RecordedControlIdentity> {
        self.witness.as_ref().map(|witness| &witness.control)
    }
    /// Returns explicit native headings for a text question with one same-named
    /// peer in a different group and complete detail geometry. Permits a fresh
    /// visual read only. The caller must verify the image and recheck the witness.
    pub fn paired_text_sections(&self) -> Option<&[String]> {
        let witness = self.witness.as_ref()?;
        let sections = witness.control.sections();
        (matches!(witness.kind, RecordedFieldKind::Text)
            && self.detail.image.is_some()
            && self.detail.focus.is_some()
            && self.detail.label_focus.is_some()
            && self.detail.section_focus.len() == sections.len()
            && paired_text_label(
                &witness.schema.fields,
                &witness.selector,
                &self.label,
                sections,
            ))
        .then_some(sections)
    }
    /// Returns the primary target capture image as base64 PNG text.
    pub fn image(&self) -> &str {
        &self.image
    }
    /// Returns the optional native-associated detail image as base64 PNG text.
    pub fn detail_image(&self) -> Option<&str> {
        self.detail.image.as_deref()
    }
    /// Returns the retained explanation when native detail capture was unavailable.
    pub fn detail_error(&self) -> Option<&str> {
        self.detail.error.as_deref()
    }
    /// Control edges (left, top, right, bottom) in fractional image coordinates.
    /// Only stable, native-associated detail captures include this information.
    pub fn detail_focus(&self) -> Option<[f64; 4]> {
        self.detail.focus
    }
    /// Printed field label edges in the same stable capture as the control.
    pub fn detail_label_focus(&self) -> Option<[f64; 4]> {
        self.detail.label_focus
    }
    /// Stable rendered fieldset captions, outermost first, in detail coordinates.
    pub fn detail_section_focus(&self) -> &[[f64; 4]] {
        &self.detail.section_focus
    }
    /// Returns the inspected target label as retained for review.
    pub fn label(&self) -> &str {
        &self.label
    }
    /// Returns the recorded target kind label, not a permission to interact.
    pub fn kind(&self) -> &str {
        self.kind
    }
    /// A trailing required asterisk may differ from the accessible label only
    /// when the inspected field is required and has no conflicting field label.
    pub fn required_marker(&self) -> bool {
        self.required_marker
    }
    /// Available only for one native file input in uniquely named, explicit groups.
    pub fn file_group_label(&self) -> Option<&str> {
        self.file_group_label.as_deref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecordedDocument {
    pub(super) url: String,
    pub(super) frame: String,
    pub(super) loader: String,
    pub(super) lease: Option<String>,
    pub(super) owner_scope: Option<String>,
}

/// The native document behind a saved view, including a bound nested document
/// when the form or terminal observation belongs to one.
#[cfg(windows)]
#[derive(Debug, PartialEq, Eq)]
pub struct RecordedViewDocument {
    container: RecordedDocument,
    inline: Option<InlineRecordedScope>,
    item_list: bool,
}

#[cfg(windows)]
impl RecordedViewDocument {
    /// Identify a separately attached document without exposing its session.
    /// Inline frames have their own enclosing-document proof.
    pub fn direct_child_identity(&self) -> Option<(String, String)> {
        self.container.lease.as_ref()?;
        self.inline.is_none().then(|| {
            (
                waypoint_domain::sha256_hex(self.container.frame.as_bytes()),
                waypoint_domain::sha256_hex(self.container.loader.as_bytes()),
            )
        })
    }

    /// Returns the saved inline document URL when bound, otherwise the containing document URL.
    pub fn url(&self) -> &str {
        self.inline
            .as_ref()
            .map_or(&self.container.url, |scope| &scope.navigation.url)
    }

    /// Return the independently observed embedded document and its enclosing
    /// replay request identity for comparison with a later navigation receipt.
    pub fn embedded_document_evidence(&self) -> Option<impl serde::Serialize> {
        section_document::RecordedEmbeddedDocument::new(&self.container, self.inline.as_ref()?)
    }
}

/// A rehearsal-only binding to the native controls reviewed by an earlier plan.
/// It has no authority to enter a value, navigate or perform an external write.
#[cfg(windows)]
pub struct RecordedReviewBinding {
    document: RecordedViewDocument,
    form: LiveForm,
    controls: std::collections::HashMap<
        String,
        (FormField, waypoint_applications::driver::NativeQuestion),
    >,
}

#[cfg(windows)]
#[derive(Clone, Copy)]
struct RecordedTransportObservation {
    unreplayed: u64,
    blocked_requests: u64,
    archive_read_cursor: usize,
    omitted_archive_reads: u64,
}

impl RecordedFieldCapture {
    /// Release pixels after archiving and visual review. Native readback
    /// verification continues to use the retained command and binding.
    pub fn release_archived_pixels(&mut self) {
        self.image = String::new();
        self.detail.image = None;
        self.input_panes = None;
    }

    /// Returns whether this field capture includes stable native-associated detail focus.
    pub fn associated_label_detail(&self) -> bool {
        self.detail.focus.is_some()
    }

    /// The browser verified a nonempty value and hidden placeholder before
    /// and after capturing the field. This says nothing about the pixels.
    pub fn has_verified_entered_text(&self) -> bool {
        self.native_text_without_placeholder
    }

    /// The detail has a native label binding and a nonempty native control
    /// value, with the placeholder hidden on both sides of the capture.
    pub fn literal_readback_available(&self) -> bool {
        self.associated_label_detail()
            && self.detail.image.is_some()
            && self.has_verified_entered_text()
    }
    /// A native-inspected additive state, never an approval or an old fill plan.
    pub fn continuation(&self) -> Option<&LiveForm> {
        self.continuation.as_ref()
    }

    /// Use only after current native verification, to avoid reentering a field.
    pub fn matches_field(&self, field: &FormField) -> bool {
        self.binding.field == *field
    }

    /// Selector recorded by the entry command. Native binding checks still
    /// govern whether an entry can be retained or reused.
    pub fn command_selector(&self) -> Option<&str> {
        match &self.command {
            BrowserCommand::Fill { selector, .. }
            | BrowserCommand::SelectOption { selector, .. }
            | BrowserCommand::SelectRadio { selector, .. }
            | BrowserCommand::UploadFile { selector, .. } => Some(selector),
            _ => None,
        }
    }

    /// Returns the optional native-associated detail image as base64 PNG text.
    pub fn detail_image(&self) -> Option<&str> {
        self.detail.image.as_deref()
    }
    /// Returns the retained explanation when native detail capture was unavailable.
    pub fn detail_error(&self) -> Option<&str> {
        self.detail.error.as_deref()
    }
    /// Two views of the same native input at the start and end of its scroll range.
    /// Presence of an error means the original view clipped entered characters.
    pub fn horizontal_input_images(&self) -> Option<Result<&RecordedInputPanes, &str>> {
        self.input_panes
            .as_ref()
            .map(|panes| panes.as_ref().map_err(String::as_str))
    }
    /// Returns the uniquely resolved file-group label when available.
    pub fn file_group_label(&self) -> Option<&str> {
        self.file_group_label.as_deref()
    }
    /// Stable, native-associated control edges in fractional detail coordinates.
    pub fn detail_focus(&self) -> Option<[f64; 4]> {
        self.detail.focus
    }
    /// The associated printed label in the same detail image as the value.
    pub fn detail_label_focus(&self) -> Option<[f64; 4]> {
        self.detail.label_focus
    }
    /// Stable rendered fieldset captions, outermost first, in detail coordinates.
    pub fn detail_section_focus(&self) -> &[[f64; 4]] {
        &self.detail.section_focus
    }
    /// Actual native text or the independently verified displayed choice.
    pub fn observed_value(&self) -> &str {
        &self.observed_value
    }
    /// Returns the retained native selection snapshot, if this capture has one.
    pub fn selected_option(&self) -> Option<&SelectSnapshot> {
        self.selection.as_ref().map(RecordedSelection::option)
    }
    /// Returns the retained comparison label describing the scalar readback check.
    pub fn value_comparison(&self) -> &'static str {
        self.value_comparison
    }
    /// Returns the recorded identity of the captured control and its section context.
    pub fn control(&self) -> &RecordedControlIdentity {
        &self.control
    }
    /// Returns whether the recorded required marker was unambiguous for this field.
    pub fn required_marker(&self) -> bool {
        self.required_marker
    }
    /// Returns the primary field capture image as base64 PNG text.
    pub fn image(&self) -> &str {
        &self.image
    }
    /// Returns the captured field label used for review.
    pub fn label(&self) -> &str {
        &self.label
    }
    /// Returns the requested scalar text, date, choice label or filename of the retained command.
    /// The observed readback is available separately.
    /// # Panics
    /// An invalid internal capture with a nonscalar command violates the construction invariant.
    pub fn value(&self) -> &str {
        match &self.command {
            BrowserCommand::Fill {
                value: PacketValue::Text(value) | PacketValue::Date(value),
                ..
            }
            | BrowserCommand::SelectOption { label: value, .. }
            | BrowserCommand::SelectRadio { label: value, .. }
            | BrowserCommand::UploadFile {
                file_name: value, ..
            } => value,
            _ => unreachable!("recorded field capture always has a scalar answer"),
        }
    }
    /// Returns the recorded native field kind; it does not establish editability on a fresh page.
    pub fn kind(&self) -> RecordedFieldKind {
        self.kind
    }
}
pub(super) struct CapturedScope {
    frame: CapturedFrame,
    session: String,
    key: String,
    parent_sheet: Option<(String, String, String)>,
}
#[derive(PartialEq)]
pub(super) struct CapturedPointerPoint {
    pub(super) session: String,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    #[cfg(windows)]
    inline: Option<InlineRecordedScope>,
    child_origin: [f64; 2],
    child_width: f64,
    child_height: f64,
}

#[derive(PartialEq)]
struct CapturedFrameProjection {
    session: String,
    offset: [f64; 2],
    viewport: [f64; 2],
}
fn frame_caption(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || url::Url::parse(raw).is_ok() {
        return None;
    }
    let label: String = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .take(160)
        .collect();
    (!label.trim().is_empty()).then_some(label)
}

fn review() -> DriverError {
    DriverError("The embedded form changed or could not be verified; inspect it again".into())
}
fn scope_key(frame: &CapturedFrame) -> Result<String, DriverError> {
    let epoch = NEXT_SCOPE
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
        .map_err(|_| review())?;
    Ok(waypoint_domain::sha256_hex(
        serde_json::to_string(&(
            epoch,
            &frame.parent_frame,
            &frame.parent_loader,
            frame.owner,
            &frame.target,
            &frame.loader,
            &frame.url,
        ))
        .map_err(|_| review())?
        .as_bytes(),
    ))
}
impl CdpDriver {
    /// Opt into method-only timing for an isolated recorded-page diagnostic.
    #[cfg(windows)]
    pub fn begin_recorded_call_timing(&mut self) -> Result<(), DriverError> {
        self.require_recorded_frames()?;
        self.cdp.begin_call_timing();
        Ok(())
    }

    /// Retain partial timings when the replay stops. No browser request is issued.
    #[cfg(windows)]
    pub fn take_recorded_call_timing(&mut self) -> Option<Value> {
        self.cdp.take_call_timing().map(|timings| json!(timings))
    }

    /// Try one same-document section change in the owned replay browser.
    /// Only newly observed controls count as progress.
    #[cfg(windows)]
    pub fn advance_recorded_section(
        &mut self,
        before: &LiveForm,
        visited: &[LiveForm],
        verified_fields: &[&RecordedFieldCapture],
        budget_available: bool,
    ) -> Result<RecordedSectionOutcome, DriverError> {
        self.advance_recorded_section_reviewed(
            before,
            visited,
            verified_fields,
            budget_available,
            |_| Ok(()),
        )
    }

    #[cfg(windows)]
    /// Continues the existing isolated recorded section workflow with the inspected `before` form,
    /// visited forms, verified fields and available budget. The callback reviews captured targets.
    /// Returns the existing advanced, review-required or stopped outcome.
    /// # Errors
    /// Reports invalid or changed recorded scope, callback refusal and native observation failures.
    pub fn advance_recorded_section_reviewed(
        &mut self,
        before: &LiveForm,
        visited: &[LiveForm],
        verified_fields: &[&RecordedFieldCapture],
        budget_available: bool,
        mut review_target: impl FnMut(&RecordedTargetCapture) -> Result<(), DriverError>,
    ) -> Result<RecordedSectionOutcome, DriverError> {
        self.advance_recorded_section_inner(
            before,
            visited,
            verified_fields,
            budget_available,
            SectionReview::KnownLabels(&mut review_target),
            None,
        )
    }

    #[cfg(windows)]
    /// Continues the existing isolated recorded section workflow with the inspected `before` form,
    /// visited forms, verified fields and available budget, using the supplied section reviewer.
    /// Returns the existing advanced, review-required or stopped outcome.
    /// # Errors
    /// Reports invalid or changed recorded scope, reviewer refusal and native observation failures.
    pub fn advance_recorded_section_planned(
        &mut self,
        before: &LiveForm,
        visited: &[LiveForm],
        verified_fields: &[&RecordedFieldCapture],
        budget_available: bool,
        reviewer: &mut dyn RecordedSectionReviewer,
    ) -> Result<RecordedSectionOutcome, DriverError> {
        self.advance_recorded_section_inner(
            before,
            visited,
            verified_fields,
            budget_available,
            SectionReview::Planned(reviewer, None),
            None,
        )
    }

    /// Advance a single child editor with both sets of answers bound to the
    /// same isolated replay. A child-only summary cannot certify the parent.
    /// # Errors
    /// Returns inspection, reviewer or transport failures.
    #[cfg(windows)]
    pub fn advance_mixed_child_planned(
        &mut self,
        parent: RecordedParent<'_>,
        before: &LiveForm,
        visited: &[LiveForm],
        verified_fields: &[&RecordedFieldCapture],
        reviewer: &mut dyn RecordedSectionReviewer,
    ) -> Result<RecordedSectionOutcome, DriverError> {
        use RecordedSectionOutcome::Stopped;
        let result = self.advance_recorded_section_inner(
            before,
            visited,
            verified_fields,
            true,
            SectionReview::Planned(reviewer, None),
            Some(parent),
        )?;
        if matches!(
            result,
            RecordedSectionOutcome::Advanced { .. } | RecordedSectionOutcome::ReviewRequired { .. }
        ) && self.verify_parent_for_navigation(parent).is_err()
        {
            return Ok(Stopped(RecordedSectionStop::NavigationNeedsReview));
        }
        Ok(result)
    }

    /// Continue from a bound, noneditable list reached in the recorded workflow.
    #[cfg(windows)]
    pub fn advance_recorded_item_list(
        &mut self,
        before: &LiveForm,
        document: &RecordedViewDocument,
        reviewer: &mut dyn RecordedSectionReviewer,
    ) -> Result<RecordedSectionOutcome, DriverError> {
        self.advance_recorded_section_inner(
            before,
            &[],
            &[],
            true,
            SectionReview::Planned(reviewer, Some(document)),
            None,
        )
    }

    #[cfg(windows)]
    fn advance_recorded_section_inner(
        &mut self,
        before: &LiveForm,
        visited: &[LiveForm],
        verified_fields: &[&RecordedFieldCapture],
        budget_available: bool,
        mut strategy: SectionReview<'_>,
        parent: Option<RecordedParent<'_>>,
    ) -> Result<RecordedSectionOutcome, DriverError> {
        use RecordedSectionOutcome::{Advanced, ReviewRequired, Stopped};
        use RecordedSectionStop::*;
        self.require_recorded_frames()?;
        let list = match &strategy {
            SectionReview::Planned(_, list) => *list,
            SectionReview::KnownLabels(_) => None,
        };
        if !before.walls.is_empty()
            || before.schema.fields.is_empty() != list.is_some()
            || list.is_some_and(|list| !list.item_list || before.independent_field_entry_blocked())
        {
            return Ok(Stopped(PageNeedsReview));
        }
        let document = self.recorded_document()?;
        let network_before = self.observed_non_read_requests()?;
        let replay_before = self.rehearsal_replay_report()?;
        if !Self::replay_transport_observation_is_clear(&replay_before) {
            return Ok(Stopped(TransportNeedsReview));
        }
        let related_pages = |report: &Value| -> Result<u64, RecordedSectionStop> {
            let pages = &report["related_pages"];
            if pages["status"] != "observed" || pages["omitted"] != 0 {
                return Err(ReplayGap);
            }
            let opened = pages["opened"].as_u64().ok_or(ReplayGap)?;
            let closed = pages["closed"].as_u64().ok_or(ReplayGap)?;
            let active = pages["active"].as_u64().ok_or(ReplayGap)?;
            if closed.checked_add(active) != Some(opened) {
                return Err(ReplayGap);
            }
            if active != 0 {
                return Err(RelatedPageNeedsReview);
            }
            Ok(opened)
        };
        let opened_before = match related_pages(&replay_before) {
            Ok(opened) => opened,
            Err(reason) => return Ok(Stopped(reason)),
        };
        let workers_before = &replay_before["worker_targets"];
        if workers_before["status"] != "observed"
            || workers_before["omitted"] != 0
            || replay_before["worker_startup_interruptions"] != 0
        {
            return Ok(Stopped(WorkerNeedsReview));
        }
        let replay_stop = |driver: &mut Self| -> Result<Option<RecordedSectionStop>, DriverError> {
            let replay = driver.rehearsal_replay_report()?;
            if !Self::replay_transport_observation_is_clear(&replay)
                || replay["unreplayed_transports"] != replay_before["unreplayed_transports"]
            {
                return Ok(Some(TransportNeedsReview));
            }
            match related_pages(&replay) {
                Err(reason) => return Ok(Some(reason)),
                Ok(opened) if opened > opened_before => return Ok(Some(RelatedPageNeedsReview)),
                Ok(opened) if opened < opened_before => return Ok(Some(ReplayGap)),
                Ok(_) => {}
            }
            if &replay["worker_targets"] != workers_before
                || replay["worker_startup_interruptions"] != 0
            {
                return Ok(Some(WorkerNeedsReview));
            }
            let stable = driver.observed_non_read_requests()? == network_before
                && [
                    "blocked",
                    "cached_non_read_replies",
                    "unmanaged_child_sessions",
                    "unsupported_targets",
                ]
                .iter()
                .all(|key| replay[*key] == replay_before[*key]);
            Ok((!stable).then_some(ReplayGap))
        };
        // Missing answers already preclude navigation. Composite forms may
        // have no single navigation document, but their field identities
        // still describe which required answers need manual review.
        let required_unverified = before
            .schema
            .fields
            .iter()
            .filter(|field| field.required)
            .any(|field| {
                !verified_fields
                    .iter()
                    .any(|capture| capture.command_selector() == Some(field.selector.as_str()))
            });
        if required_unverified || self.mixed_frame.is_some() {
            if self.inspect_current()? != *before || self.recorded_document()? != document {
                return Ok(Stopped(DocumentChanged));
            }
            if self.verify_recorded_fields(verified_fields).is_err() {
                return Ok(Stopped(FieldChanged));
            }
            if let Some(reason) = replay_stop(self)? {
                return Ok(Stopped(reason));
            }
            if required_unverified {
                return Ok(Stopped(RequiredFieldsUnverified));
            }
        }
        let mut composite = None;
        let mut inline = match list {
            Some(list) => {
                if self.verify_recorded_view_document(list).is_err()
                    || self.inspect_current()? != *before
                {
                    return Ok(Stopped(DocumentChanged));
                }
                list.inline.clone()
            }
            None => match self.section_documents(std::iter::once(before).chain(visited))? {
                (false, Some(address)) => {
                    Some(self.bind_recorded_inline_scope(&document.frame, address)?)
                }
                (true, Some(address)) => {
                    if !matches!(&strategy, SectionReview::Planned(_, None))
                        || self.section_documents(std::iter::once(before))?
                            != (true, Some(address.clone()))
                    {
                        return Ok(Stopped(NavigationNeedsReview));
                    }
                    composite = Some(self.bind_recorded_inline_scope(&document.frame, address)?);
                    None
                }
                (_, None) => None,
            },
        };
        let mut controls = self.recorded_section_controls(inline.as_ref())?;
        // The recorded container can own navigation for an embedded form.
        // Use its controls only when the bound field scope has no actions.
        let embedded_fields = if matches!(&strategy, SectionReview::Planned(_, None))
            && !controls.incomplete
            && controls.controls.is_empty()
        {
            inline.take()
        } else {
            None
        };
        if embedded_fields.is_some() {
            controls = self.recorded_section_controls(None)?;
        }
        if controls.incomplete {
            return Ok(Stopped(IncompleteControls));
        }
        if let Some(scope) = &composite {
            let child = self.recorded_section_controls(Some(scope))?;
            if child.incomplete {
                return Ok(Stopped(IncompleteControls));
            }
            if !child.controls.is_empty() || controls.controls.len() > 1 {
                return Ok(Stopped(AmbiguousControl));
            }
        }
        if controls.controls.is_empty() {
            return Ok(Stopped(NoForwardControl));
        }
        if self.mixed_frame.is_some()
            && (parent.is_none()
                || inline.is_some()
                || composite.is_some()
                || embedded_fields.is_some()
                || controls.controls.len() != 1)
        {
            return Ok(Stopped(NavigationNeedsReview));
        }
        if parent.is_some_and(|binding| self.verify_parent_for_navigation(binding).is_err()) {
            return Ok(Stopped(NavigationNeedsReview));
        }
        let (target, intent, backend) = match &mut strategy {
            SectionReview::KnownLabels(_) => {
                let mut candidates = controls.controls.iter().filter(|control| {
                    possible_next_label(&control.label) || recorded_forward_label(&control.label)
                });
                let Some(target) = candidates.next() else {
                    return Ok(Stopped(NoForwardControl));
                };
                if candidates.next().is_some() {
                    return Ok(Stopped(AmbiguousControl));
                }
                if target.disabled || !recorded_forward_label(&target.label) {
                    return Ok(Stopped(UnsupportedControl));
                }
                (target, RecordedSectionIntent::Advance, None)
            }
            SectionReview::Planned(reviewer, _) => {
                if !budget_available {
                    return Ok(Stopped(LimitReached));
                }
                if self.inspect_current()? != *before || self.recorded_document()? != document {
                    return Ok(Stopped(DocumentChanged));
                }
                let Some(backends) = self.recorded_section_option_backends(&controls)? else {
                    return Ok(Stopped(IncompleteControls));
                };
                if backends.iter().all(Option::is_none) {
                    return Ok(Stopped(UnsupportedControl));
                }
                let baseline = reviewer.before_entry().filter(|prior| {
                    !verified_fields.is_empty()
                        && list.is_none()
                        && composite.is_none()
                        && prior.document.container == document
                        && prior.document.inline.as_ref()
                            == inline.as_ref().or(embedded_fields.as_ref())
                        && prior.on_container == inline.is_none()
                        && prior.schema == before.schema.schema_hash_input()
                });
                if baseline.is_some() && self.verify_recorded_fields(verified_fields).is_err() {
                    return Ok(Stopped(FieldChanged));
                }
                let options = controls
                    .controls
                    .iter()
                    .zip(&backends)
                    .enumerate()
                    .map(|(index, (control, backend))| RecordedSectionOption {
                        id: index + 1,
                        label: control.label.clone(),
                        eligible: backend.is_some(),
                        disabled_before_entry: baseline
                            .is_some_and(|prior| prior.was_disabled(control, *backend)),
                    })
                    .collect::<Vec<_>>();
                let Some(choice) =
                    reviewer.choose(before, &options, &mut || self.screenshot_base64())?
                else {
                    return Ok(Stopped(NavigationNeedsReview));
                };
                if (list.is_some() && choice.intent != RecordedSectionIntent::Advance)
                    || (parent.is_some()
                        && !matches!(
                            choice.intent,
                            RecordedSectionIntent::Advance
                                | RecordedSectionIntent::Continue
                                | RecordedSectionIntent::Review
                        ))
                {
                    return Ok(Stopped(NavigationNeedsReview));
                }
                let Some((target, Some(backend))) = choice
                    .control
                    .checked_sub(1)
                    .and_then(|index| controls.controls.get(index).zip(backends.get(index)))
                else {
                    return Ok(Stopped(UnsupportedControl));
                };
                if self.inspect_current()? != *before || self.recorded_document()? != document {
                    return Ok(Stopped(DocumentChanged));
                }
                if self.recorded_section_controls(inline.as_ref())? != controls
                    || self.recorded_section_option_backend(target)? != Some(*backend)
                {
                    return Ok(Stopped(ControlChanged));
                }
                if let Some(reason) = replay_stop(self)? {
                    return Ok(Stopped(reason));
                }
                (target, choice.intent, Some(*backend))
            }
        };
        if !budget_available {
            return Ok(Stopped(LimitReached));
        }
        let button = match backend {
            Some(id) => id,
            None => self.recorded_field_backend(&target.selector)?,
        };
        let composite_guard = if let Some(scope) = composite.as_ref().or(embedded_fields.as_ref()) {
            let Some(guard) = CompositeNavigation::bind(
                &self.document()?,
                scope,
                &controls,
                before,
                button,
                embedded_fields.is_some(),
            ) else {
                return Ok(Stopped(NavigationNeedsReview));
            };
            Some(guard)
        } else {
            None
        };
        self.scroll_field_into_view(&target.selector)?;
        let image = self.screenshot_field_context(&target.selector)?;
        let detail = if let Some(expected) = backend {
            let focused = self.screenshot_control(&target.selector);
            if self.recorded_document()? != document {
                return Ok(Stopped(DocumentChanged));
            }
            if self.recorded_section_option_backend(target)? != Some(expected) {
                return Ok(Stopped(ControlChanged));
            }
            match focused {
                Ok(image) => RecordedDetailCapture {
                    image: Some(image),
                    ..Default::default()
                },
                Err(error) => RecordedDetailCapture {
                    error: Some(error.to_string()),
                    ..Default::default()
                },
            }
        } else {
            RecordedDetailCapture::default()
        };
        let screenshot = RecordedTargetCapture {
            witness: None,
            detail,
            image,
            label: target.label.clone(),
            required_marker: false,
            file_group_label: None,
            kind: "button",
        };
        match &mut strategy {
            SectionReview::KnownLabels(review_target) => review_target(&screenshot)?,
            SectionReview::Planned(reviewer, _) => reviewer.verify(&screenshot)?,
        }
        if self.recorded_document()? != document || self.inspect_current()? != *before {
            return Ok(Stopped(DocumentChanged));
        }
        if self.verify_recorded_fields(verified_fields).is_err() {
            return Ok(Stopped(FieldChanged));
        }
        if let Some(scope) = &embedded_fields {
            let embedded_controls = self.recorded_section_controls(Some(scope))?;
            if embedded_controls.incomplete || !embedded_controls.controls.is_empty() {
                return Ok(Stopped(ControlChanged));
            }
        }
        if self.recorded_section_controls(inline.as_ref())? != controls
            || (backend.is_some() && self.recorded_section_option_backend(target)? != backend)
        {
            return Ok(Stopped(ControlChanged));
        }
        if let Some(reason) = replay_stop(self)? {
            return Ok(Stopped(reason));
        }
        let navigation = RecordedNavigation {
            button,
            document: &document,
            inline: inline.as_ref(),
            parent,
            composite: composite_guard,
            form: before,
            entries: verified_fields,
            controls: &controls,
        };
        let node = self.node_id(&target.selector)?.ok_or_else(review)?;
        if let Err(failure) = self.try_guarded_click(
            node,
            &target.selector,
            ClickGuard::RecordedSection {
                label: &target.label,
                non_read_before: network_before,
                navigation: &navigation,
            },
        ) {
            return Ok(Stopped(
                if self.observed_non_read_requests()? > network_before {
                    ReplayGap
                } else {
                    match failure {
                        ClickFailure::FieldChanged(_) => FieldChanged,
                        ClickFailure::ParentReview(_) => NavigationNeedsReview,
                        ClickFailure::Control(_) => UnsupportedControl,
                    }
                },
            ));
        }
        let before_fields = section_fields(before);
        let seen: Vec<_> = visited.iter().map(section_fields).collect();
        let navigation_document = inline
            .as_ref()
            .map_or_else(|| document.clone(), |scope| scope.navigation.clone());
        let mut active_document = document.clone();
        let mut active_navigation = navigation_document.clone();
        let mut document_transition = None;
        let mut waiting_for_document = false;
        let mut observation = None;
        for _ in 0..3 {
            self.cdp
                .pump_checked(Duration::from_millis(300))
                .map_err(derr)?;
            if let Some(reason) = replay_stop(self)? {
                return Ok(Stopped(reason));
            }
            let mut current_document = self.recorded_document()?;
            if current_document != active_document {
                if inline.is_some() || backend.is_none() || document_transition.is_some() {
                    return Ok(Stopped(DocumentChanged));
                }
                if self.captured_scope.is_some() {
                    if self.validate_captured_frame(true).is_err() {
                        return Ok(Stopped(DocumentChanged));
                    }
                    current_document = self.recorded_document()?;
                }
            }
            let rebound = match inline.as_ref() {
                Some(scope) => match self.rebound_recorded_inline_scope(&document.frame, scope) {
                    Ok(rebound) => rebound,
                    Err(_) => return Ok(Stopped(DocumentChanged)),
                },
                None => None,
            };
            let current_navigation = rebound.as_ref().or(inline.as_ref()).map_or_else(
                || current_document.clone(),
                |scope| scope.navigation.clone(),
            );
            if current_navigation != active_navigation {
                if backend.is_none() || document_transition.is_some() {
                    return Ok(Stopped(DocumentChanged));
                }
                let Some(proof) = self.recorded_archive_transition(
                    &navigation_document,
                    &current_navigation,
                    &replay_before,
                    embedded_fields.as_ref(),
                )?
                else {
                    waiting_for_document = true;
                    observation = None;
                    continue;
                };
                if parent.is_some()
                    && self
                        .bind_mixed_transition(
                            &navigation_document,
                            &current_navigation,
                            &replay_before,
                            &proof,
                        )
                        .is_err()
                {
                    return Ok(Stopped(DocumentChanged));
                }
                document_transition = Some(proof);
                active_document = current_document;
                active_navigation = current_navigation;
                if rebound.is_some() {
                    inline = rebound;
                }
            }
            waiting_for_document = false;
            let after = self.inspect_current()?;
            if after.origin != before.origin || self.recorded_document()? != active_document {
                return Ok(Stopped(DocumentChanged));
            }
            if let Some(scope) = &inline {
                if self.recorded_inline_root(scope).is_err()
                    || (!after.schema.fields.is_empty()
                        && self
                            .recorded_section_address(std::iter::once(&after))?
                            .as_ref()
                            != Some(&scope.address))
                {
                    return Ok(Stopped(DocumentChanged));
                }
            }
            let manual_handoff = document_transition.is_some()
                && matches!(
                    intent,
                    RecordedSectionIntent::Advance | RecordedSectionIntent::Continue
                )
                && after.independent_field_entry_blocked();
            if !after.walls.is_empty() && !manual_handoff {
                observation = Some((after, PageNeedsReview));
                break;
            }
            let fields = section_fields(&after);
            let new_section = !fields.is_empty()
                && (document_transition.is_some()
                    || (!fields.is_subset(&before_fields) && !seen.contains(&fields)));
            let item_list = if intent == RecordedSectionIntent::ItemList
                && document_transition.is_some()
                && fields.is_empty()
                && !after.independent_field_entry_blocked()
            {
                let controls = self.recorded_section_controls(inline.as_ref())?;
                !controls.incomplete
                    && self
                        .recorded_section_option_backends(&controls)?
                        .is_some_and(|options| options.iter().any(Option::is_some))
            } else {
                false
            };
            // A list prediction can land in an editable item in the current document.
            // Require a stable native view before accepting this in-place transition.
            let same_document_editor = intent == RecordedSectionIntent::ItemList
                && new_section
                && document_transition.is_none()
                && !after.independent_field_entry_blocked();
            if new_section || manual_handoff || item_list {
                if intent == RecordedSectionIntent::Review
                    || (intent == RecordedSectionIntent::ItemList
                        && !item_list
                        && !same_document_editor)
                {
                    observation = Some((after, UnexpectedTransition));
                    break;
                }
                if (item_list || same_document_editor || parent.is_some())
                    && (self.inspect_current()? != after
                        || self.recorded_document()? != active_document)
                {
                    return Ok(Stopped(DocumentChanged));
                }
                if let Some(reason) = replay_stop(self)? {
                    return Ok(Stopped(reason));
                }
                if document_transition.is_some()
                    && self.recorded_archive_transition(
                        &navigation_document,
                        &active_navigation,
                        &replay_before,
                        embedded_fields.as_ref(),
                    )? != document_transition
                {
                    return Ok(Stopped(DocumentChanged));
                }
                if let Some(proof) = document_transition.as_mut().filter(|_| new_section) {
                    let destination = self.recorded_view_document(&after)?;
                    if destination.container != active_document
                        || !proof.bind_view_destination(&destination)
                    {
                        return Ok(Stopped(DocumentChanged));
                    }
                    self.verify_recorded_view_document(&destination)?;
                    if let Some(reason) = replay_stop(self)? {
                        return Ok(Stopped(reason));
                    }
                }
                return Ok(Advanced {
                    label: target.label.clone(),
                    form: after,
                    document_transition,
                    read_only_document: item_list.then(|| {
                        Box::new(RecordedViewDocument {
                            container: active_document,
                            inline,
                            item_list: true,
                        })
                    }),
                });
            }
            let reason = if intent == RecordedSectionIntent::ItemList || list.is_some() {
                UnexpectedTransition
            } else if after.schema.fields.is_empty() {
                NoEditableFields
            } else {
                NoNewSection
            };
            observation = Some((after, reason));
        }
        let Some((form, reason)) = observation else {
            return Ok(Stopped(if waiting_for_document {
                DocumentChanged
            } else {
                NoNewSection
            }));
        };
        let document = RecordedViewDocument {
            container: active_document.clone(),
            inline: inline.clone(),
            item_list: false,
        };
        let mut summary = matches!(reason, NoEditableFields)
            .then(|| self.recorded_summary_before_image(&active_document, inline));
        let overview = |driver: &mut Self| {
            if driver.captured_scope.is_some() {
                driver.screenshot_captured_frame()
            } else {
                driver.screenshot_base64()
            }
        };
        let image = if let Some(Ok(capture)) = &summary {
            match self.recorded_summary_inline_overview(capture) {
                Ok(Some(image)) => image,
                Ok(None) => overview(self)?,
                Err(error) => {
                    summary = Some(Err(error));
                    overview(self)?
                }
            }
        } else {
            overview(self)?
        };
        let summary = summary.map(|result| {
            let capture = result?;
            self.verify_recorded_summary_native(&capture)?;
            Ok(Box::new(capture))
        });
        if self.inspect_current()? != form || self.verify_recorded_view_document(&document).is_err()
        {
            return Ok(Stopped(DocumentChanged));
        }
        if let Some(reason) = replay_stop(self)? {
            return Ok(Stopped(reason));
        }
        if document_transition.is_some()
            && self.recorded_archive_transition(
                &navigation_document,
                &active_navigation,
                &replay_before,
                embedded_fields.as_ref(),
            )? != document_transition
        {
            return Ok(Stopped(DocumentChanged));
        }
        Ok(ReviewRequired {
            reason,
            form,
            image,
            summary,
            document_transition,
            document: Box::new(document),
        })
    }

    #[cfg(windows)]
    fn recorded_section_address<'a>(
        &self,
        forms: impl Iterator<Item = &'a LiveForm>,
    ) -> Result<Option<InlineRecordedAddress>, DriverError> {
        match self.section_documents(forms)? {
            (true, Some(_)) => Err(review()),
            (_, address) => Ok(address),
        }
    }

    #[cfg(windows)]
    fn section_documents<'a>(
        &self,
        forms: impl Iterator<Item = &'a LiveForm>,
    ) -> Result<(bool, Option<InlineRecordedAddress>), DriverError> {
        let mut container = false;
        let mut address = None;
        for field in forms.flat_map(|form| &form.schema.fields) {
            let raw = match &self.captured_scope {
                Some(scope) => field
                    .selector
                    .strip_prefix(PREFIX)
                    .and_then(|selector| selector.split_once(':'))
                    .filter(|(key, _)| *key == scope.key)
                    .map(|(_, raw)| raw)
                    .ok_or_else(review)?,
                None => &field.selector,
            };
            let Some(current) = InlineRecordedAddress::from_selector(raw)? else {
                container = true;
                continue;
            };
            if address
                .as_ref()
                .is_some_and(|previous| *previous != current)
            {
                return Err(DriverError(
                    "The saved workflow spans multiple control documents and needs review".into(),
                ));
            }
            address = Some(current);
        }
        Ok((container, address))
    }

    #[cfg(windows)]
    /// Observe visible disabled native buttons on the recorded form, or on
    /// its container when the embedded field document has no controls.
    /// # Errors
    /// Returns an error if the offline replay or native identities are lost.
    pub fn recorded_section_baseline(
        &mut self,
        form: &LiveForm,
    ) -> Result<Option<RecordedSectionBaseline>, DriverError> {
        let document = self.recorded_view_document(form)?;
        if self.mixed_frame.is_some()
            || self
                .recorded_section_address(std::iter::once(form))
                .is_err()
        {
            return Ok(None);
        }
        let mut controls = self.recorded_section_controls(document.inline.as_ref())?;
        let on_container = document.inline.is_none() || controls.controls.is_empty();
        if document.inline.is_some() && on_container && !controls.incomplete {
            controls = self.recorded_section_controls(None)?;
        }
        if controls.incomplete {
            return Ok(None);
        }
        let started = Instant::now();
        let mut disabled = Vec::new();
        for control in &controls.controls {
            if started.elapsed() >= Duration::from_secs(4) {
                return Ok(None);
            }
            if !control.disabled
                || restricted_section_label(&control.label)
                || controls
                    .controls
                    .iter()
                    .filter(|other| other.label == control.label)
                    .count()
                    != 1
            {
                continue;
            }
            let Some(node) = self.node_id(&control.selector)? else {
                continue;
            };
            let result = self
                .cdp
                .call("DOM.describeNode", json!({"nodeId":node}))
                .map_err(derr)?;
            let target = &result["node"];
            let attrs = attributes(target);
            if matches!(target["nodeName"].as_str(), Some("BUTTON" | "INPUT"))
                && attrs.contains_key("disabled")
                && attrs
                    .get("type")
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("button"))
            {
                if let Some(id) = target["backendNodeId"].as_u64().filter(|id| *id > 0) {
                    disabled.push((control.clone(), id));
                }
            }
        }
        let scope = document.inline.as_ref().filter(|_| !on_container);
        if disabled.is_empty() || self.recorded_section_controls(scope)? != controls {
            return Ok(None);
        }
        self.verify_recorded_view_document(&document)?;
        Ok(Some(RecordedSectionBaseline {
            document,
            schema: form.schema.schema_hash_input(),
            on_container,
            disabled,
        }))
    }

    #[cfg(windows)]
    fn recorded_section_controls(
        &mut self,
        inline: Option<&InlineRecordedScope>,
    ) -> Result<PageControls, DriverError> {
        match inline {
            Some(scope) => {
                let root = self.recorded_inline_root(scope)?;
                self.page_controls_in(&root, &scope.address.prefix)
            }
            None => self.page_controls(),
        }
    }

    #[cfg(windows)]
    fn recorded_section_option_backends(
        &mut self,
        controls: &PageControls,
    ) -> Result<Option<Vec<Option<u64>>>, DriverError> {
        let labels = controls
            .controls
            .iter()
            .map(|control| {
                control
                    .label
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            })
            .collect::<Vec<_>>();
        let started = Instant::now();
        let mut backends = Vec::with_capacity(labels.len());
        for (control, label) in controls.controls.iter().zip(&labels) {
            if started.elapsed() >= Duration::from_secs(4) {
                return Ok(None);
            }
            let backend = if labels.iter().filter(|other| *other == label).count() == 1 {
                self.with_review_timeout(|driver| driver.recorded_section_option_backend(control))?
            } else {
                None
            };
            backends.push(backend);
        }
        Ok(Some(backends))
    }

    #[cfg(windows)]
    fn recorded_section_option_backend(
        &mut self,
        control: &PageControl,
    ) -> Result<Option<u64>, DriverError> {
        if control.disabled || restricted_section_label(&control.label) {
            return Ok(None);
        }
        let node = self.node_id(&control.selector)?.ok_or_else(review)?;
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":node}))
            .map_err(derr)?;
        let object = resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(review)?;
        let checked = self.cdp.call("Runtime.callFunctionOn", json!({
            "objectId":object,
            "functionDeclaration":format!("function(label, limit) {{ {RECORDED_TAB_SCOPE} {RECORDED_SECTION_BUTTON} return recordedSectionButton(this, label, limit); }}"),
            "arguments":[{"value":control.label},{"value":FORM_CONTROL_INSPECTION_LIMIT}],
            "returnByValue":true}));
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let checked = checked.map_err(derr)?;
        released.map_err(derr)?;
        if checked.get("exceptionDetails").is_some()
            || checked
                .pointer("/result/value")
                .and_then(Value::as_bool)
                .is_none()
        {
            return Err(review());
        }
        if checked.pointer("/result/value").and_then(Value::as_bool) == Some(false) {
            return Ok(None);
        }
        let described = self
            .cdp
            .call("DOM.describeNode", json!({"nodeId":node}))
            .map_err(derr)?;
        described
            .pointer("/node/backendNodeId")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .map(Some)
            .ok_or_else(review)
    }

    #[cfg(windows)]
    /// Returns the recorded inline document scope referenced by `selector`, or None for a
    /// selector without inline addressing.
    /// # Errors
    /// Rejects stale captured scope, malformed addressing or unavailable native document binding.
    pub(super) fn recorded_inline_control_scope(
        &mut self,
        selector: &str,
    ) -> Result<Option<InlineRecordedScope>, DriverError> {
        let raw = self.decode_captured_selector(selector)?;
        let Some(address) = InlineRecordedAddress::from_selector(&raw)? else {
            return Ok(None);
        };
        let document = self.recorded_document()?;
        self.bind_recorded_inline_scope(&document.frame, address)
            .map(Some)
    }

    /// Exercise an unambiguous text or native choice control. Bind pixels to
    /// readback on both sides of capture and reject a changed scope.
    pub fn rehearse_recorded_field(
        &mut self,
        form: &LiveForm,
        selector: &str,
        value: &str,
    ) -> Result<RecordedFieldCapture, DriverError> {
        self.rehearse_recorded_field_reviewed(form, selector, value, &[], |_| Ok(()))
    }

    /// Exercises the existing local recorded scalar field, binding `form`, `selector`, requested
    /// `value`, previously verified fields and the review callback. Returns the recorded capture.
    /// # Errors
    /// Reports changed or unsupported controls, callback refusal, native readback or capture failure.
    pub fn rehearse_recorded_field_reviewed(
        &mut self,
        form: &LiveForm,
        selector: &str,
        value: &str,
        verified_fields: &[&RecordedFieldCapture],
        review_target: impl FnMut(&RecordedTargetCapture) -> Result<(), DriverError>,
    ) -> Result<RecordedFieldCapture, DriverError> {
        self.rehearse_recorded_field_inner(
            form,
            selector,
            value,
            verified_fields,
            RecordedFieldScope {
                progressive: false,
                verify_document: None,
            },
            review_target,
        )
    }

    /// Allow only a positively verified conditional post-entry state. The caller
    /// must abandon its old plan and review/replan against the returned state.
    pub fn rehearse_recorded_field_progressive(
        &mut self,
        form: &LiveForm,
        selector: &str,
        value: &str,
        verified_fields: &[&RecordedFieldCapture],
        review_target: impl FnMut(&RecordedTargetCapture) -> Result<(), DriverError>,
    ) -> Result<RecordedFieldCapture, DriverError> {
        self.rehearse_recorded_field_inner(
            form,
            selector,
            value,
            verified_fields,
            RecordedFieldScope {
                progressive: true,
                verify_document: None,
            },
            review_target,
        )
    }

    /// Expose uniquely owned choices that mount only on opening an archived
    /// dropdown. No answer is selected. The next plan must use the new schema.
    #[cfg(windows)]
    pub fn inspect_recorded_dropdown_options(
        &mut self,
        form: &LiveForm,
        selector: &str,
        verified_fields: &[&RecordedFieldCapture],
        review_target: impl FnOnce(&RecordedTargetCapture) -> Result<(), DriverError>,
    ) -> Result<Option<RecordedDropdownInspection>, DriverError> {
        use crate::recorded_combobox::review_combobox;
        use waypoint_applications::form_mapping::FormFieldType;
        self.require_recorded_frames()?;
        let mut fields = form.schema.fields.iter().enumerate().filter(|(_, field)| {
            field.selector == selector
                && !field.sensitive
                && matches!(&field.field_type, FormFieldType::Select { options } if options.is_empty())
        });
        let Some((index, field)) = fields.next() else {
            return Ok(None);
        };
        if fields.next().is_some() || form.independent_field_entry_blocked() {
            return Err(review_combobox());
        }
        let Some(original) = self.recorded_combobox_at(selector)? else {
            return Ok(None);
        };
        if !original.needs_options() || self.inspect_current()? != *form {
            return Err(review_combobox());
        }
        let document = self.recorded_view_document(form)?;
        let frame = document.inline.as_ref().map_or(
            document.container.frame.as_str(),
            InlineRecordedScope::frame,
        );
        let question = form.native_question(selector).ok_or_else(review_combobox)?;
        let non_read_before = self.observed_non_read_requests()?;
        let transport_before = self.verify_recorded_transport_activity(None)?;
        let stable = |driver: &mut Self| -> Result<bool, DriverError> {
            driver.stop_if_non_read_request_observed(non_read_before)?;
            let report = driver.rehearsal_replay_report()?;
            let after = Self::recorded_transport_observation(&report, Some(transport_before))?;
            if after.blocked_requests != transport_before.blocked_requests
                || after.omitted_archive_reads != transport_before.omitted_archive_reads
            {
                return Err(DriverError(
                    "The saved dropdown's archived response could not be verified".into(),
                ));
            }
            driver.verify_recorded_view_document(&document)?;
            let reads = report["archive_read_responses"]
                .as_array()
                .and_then(|items| items.get(transport_before.archive_read_cursor..))
                .ok_or_else(review_combobox)?;
            Ok(reads
                .iter()
                .filter(|receipt| receipt["frame"].as_str() == Some(frame))
                .all(|receipt| receipt["acknowledged"] == true))
        };
        self.scroll_field_into_view(selector)?;
        let control = self.recorded_control_identity(form, selector)?;
        review_target(&RecordedTargetCapture {
            image: self.screenshot_field_context(selector)?,
            detail: self.recorded_detail_context(selector, RecordedFieldKind::Select),
            label: field.label.clone(),
            kind: "select",
            required_marker: required_marker_unambiguous(form, field),
            file_group_label: None,
            witness: Some(RecordedFieldWitness {
                selector: selector.into(),
                control: control.clone(),
                schema: form.schema.clone(),
                document: document.container.clone(),
                network_before: non_read_before,
                kind: RecordedFieldKind::Select,
            }),
        })?;
        if self.inspect_current()? != *form {
            return Err(review_combobox());
        }
        self.verify_recorded_fields(verified_fields)?;
        let (options, open) = self.load_recorded_combobox_options(
            RecordedChoiceTarget {
                selector,
                question,
                entries: verified_fields,
                non_read_before,
            },
            &original,
            stable,
        )?;
        let current = self.inspect_current()?;
        let mut expected = form.schema.clone();
        expected.fields[index].field_type = FormFieldType::Select { options };
        if current.schema != expected
            || current.walls != form.walls
            || current.independent_field_entry_blocked()
            || current.native_question(selector) != Some(question)
            || self.recorded_field_backend(selector)? != question.control
            || self.recorded_control_identity(&current, selector)? != control
        {
            return Err(review_combobox());
        }
        self.verify_recorded_fields(verified_fields)?;
        if !stable(self)? {
            return Err(review_combobox());
        }
        Ok(Some(RecordedDropdownInspection {
            form: current,
            open,
        }))
    }

    /// Recheck the archived destination at the field-entry boundaries. Context
    /// carried from the preceding document expires on reload or another route.
    #[cfg(windows)]
    pub fn rehearse_recorded_field_after_transition(
        &mut self,
        form: &LiveForm,
        selector: &str,
        value: &str,
        verified_fields: &[&RecordedFieldCapture],
        transition: &RecordedDocumentTransition,
        review_target: impl FnMut(&RecordedTargetCapture) -> Result<(), DriverError>,
    ) -> Result<RecordedFieldCapture, DriverError> {
        self.rehearse_recorded_field_inner(
            form,
            selector,
            value,
            verified_fields,
            RecordedFieldScope {
                progressive: true,
                verify_document: Some(&|driver| {
                    driver.verify_recorded_transition_destination(form, transition)
                }),
            },
            review_target,
        )
    }

    /// Check the scoped browser evidence used before acting on a saved form.
    #[cfg(windows)]
    pub fn replay_transport_observation_is_clear(report: &Value) -> bool {
        let state = &report["transport_lifetimes"];
        state["status"] == "observed"
            && state["scope"] == "managed_page_and_frame_sessions"
            && state["monitored_sessions"].as_u64().is_some_and(|n| n > 0)
            && ["active", "lost", "omitted", "unmatched"]
                .iter()
                .all(|key| state[*key] == 0)
            && state["subscription_interrupted"] == false
            && state["started"].as_u64().is_some_and(|n| {
                state["closed"] == n
                    && report["unreplayed_transports"]
                        .as_u64()
                        .is_some_and(|total| total >= n)
            })
    }

    #[cfg(windows)]
    fn verify_recorded_transport_activity(
        &mut self,
        before: Option<RecordedTransportObservation>,
    ) -> Result<RecordedTransportObservation, DriverError> {
        let observed =
            Self::recorded_transport_observation(&self.rehearsal_replay_report()?, before)?;
        // An earlier refusal is not a new field failure. Its acknowledgment
        // must already be accounted for before accepting a new baseline.
        self.check_recorded_requests(before.unwrap_or(observed))?;
        if before.is_some_and(|prior| prior.blocked_requests != observed.blocked_requests) {
            return Err(review());
        }
        Ok(observed)
    }

    /// Runs on the existing per-key checkpoints without a full replay report,
    /// process audit or additional round trip for every keystroke.
    #[cfg(windows)]
    fn check_recorded_requests(
        &self,
        before: RecordedTransportObservation,
    ) -> Result<(), DriverError> {
        if self.cdp.observed_replay_refusals() != before.blocked_requests {
            return Err(DriverError(
                "A form request had no approved archived response. Review this field before continuing.".into()
            ));
        }
        Ok(())
    }

    #[cfg(windows)]
    fn recorded_transport_observation(
        report: &Value,
        before: Option<RecordedTransportObservation>,
    ) -> Result<RecordedTransportObservation, DriverError> {
        let unreplayed = report["unreplayed_transports"]
            .as_u64()
            .filter(|count| {
                Self::replay_transport_observation_is_clear(report)
                    && before.is_none_or(|prior| prior.unreplayed == *count)
            })
            .ok_or_else(|| {
                DriverError(
                    "Connection activity on the saved form needs review before continuing".into(),
                )
            })?;
        let blocked_requests = report["blocked"].as_u64().ok_or_else(review)?;
        let archive_read_cursor = report["archive_read_responses"]
            .as_array()
            .ok_or_else(review)?
            .len();
        let omitted_archive_reads = report["omitted_archive_read_responses"]
            .as_u64()
            .ok_or_else(review)?;
        Ok(RecordedTransportObservation {
            unreplayed,
            blocked_requests,
            archive_read_cursor,
            omitted_archive_reads,
        })
    }

    #[cfg(windows)]
    fn wait_recorded_choice_ready(
        &mut self,
        backend: u64,
        document: &RecordedViewDocument,
        network_before: u64,
        transport_before: RecordedTransportObservation,
        form: &LiveForm,
        choices: &crate::conditional_field::RecordedChoiceState<'_>,
    ) -> Result<(), DriverError> {
        let deadline = Instant::now() + self.load_wait;
        let frame = document.inline.as_ref().map_or(
            document.container.frame.as_str(),
            InlineRecordedScope::frame,
        );
        let watches_unmarked_reads = choices.watched_required_choices(form).next().is_some();
        loop {
            self.stop_if_non_read_request_observed(network_before)?;
            let report = self.rehearsal_replay_report()?;
            let observed = Self::recorded_transport_observation(&report, Some(transport_before))?;
            if observed.blocked_requests != transport_before.blocked_requests {
                return Err(DriverError("A request made by the saved choice had no approved archived response; review the form".into()));
            }
            self.verify_recorded_view_document(document)?;
            if !self.recorded_choice_loading(backend)? {
                if !watches_unmarked_reads {
                    return Ok(());
                }
                if observed.omitted_archive_reads != transport_before.omitted_archive_reads {
                    return Err(DriverError("The saved choice's response evidence is incomplete; review the dependent fields".into()));
                }
                let reads = report["archive_read_responses"]
                    .as_array()
                    .and_then(|items| items.get(transport_before.archive_read_cursor..))
                    .ok_or_else(review)?;
                let mut relevant = reads
                    .iter()
                    .filter(|receipt| receipt["frame"].as_str() == Some(frame))
                    .peekable();
                if relevant.peek().is_none() {
                    return Ok(());
                }
                if relevant.all(|receipt| receipt["acknowledged"] == true) {
                    let current = self.inspect_current()?;
                    let progress =
                        self.recorded_required_choice_progress(form, &current, choices)?;
                    // A dropdown can keep its old options while a response is
                    // applied. At the deadline, unchanged dropdowns may belong
                    // to independent questions or depend on a later answer.
                    if progress.refreshed
                        && !progress.awaiting_replacement_readback
                        && (!progress.awaiting_refresh || Instant::now() >= deadline)
                    {
                        return Ok(());
                    }
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(DriverError("The saved form is still loading after the browser's load deadline or its dependent choices have not refreshed; review the dependent fields".into()));
            }
            self.cdp
                .pump_checked(remaining.min(Duration::from_millis(250)))
                .map_err(derr)?;
        }
    }

    /// Finish editing the reviewed native input in an offline replay. Some
    /// forms validate, format or enable navigation only on change or blur.
    /// Never pick the next focus target, send Tab or synthesize a click.
    /// The caller rechecks transport, the value and the form after this step.
    fn finish_recorded_text(
        &mut self,
        selector: &str,
        backend: u64,
        network_before: u64,
    ) -> Result<(), DriverError> {
        let node = self.node_id(selector)?.ok_or_else(review)?;
        if self.backend_node_id(node)? != backend {
            return Err(review());
        }
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":node}))
            .map_err(derr)?;
        let object = resolved["object"]["objectId"].as_str().ok_or_else(review)?;
        self.ensure_text_focus(node, object)?;
        self.stop_if_non_read_request_observed(network_before)?;
        let result = self.cdp.call("Runtime.callFunctionOn", json!({
            "objectId":object, "returnByValue":true,
            "functionDeclaration":r#"function() {
                if (!this.isConnected || this.getRootNode().activeElement !== this) return false;
                if (!(this instanceof HTMLInputElement || this instanceof HTMLTextAreaElement))
                    return this.isContentEditable;
                const doc = this.ownerDocument;
                HTMLElement.prototype.blur.call(this);
                return this.isConnected && this.ownerDocument === doc && doc.activeElement === doc.body
                    && this.getRootNode().activeElement !== this;
            }"#
        })).map_err(derr)?;
        self.stop_if_non_read_request_observed(network_before)?;
        if result.get("exceptionDetails").is_some()
            || result["result"]["value"] != true
            || self.recorded_field_backend(selector)? != backend
        {
            return Err(DriverError(
                "The saved input changed or redirected focus at the end of editing".into(),
            ));
        }
        Ok(())
    }

    fn rehearse_recorded_field_inner(
        &mut self,
        form: &LiveForm,
        selector: &str,
        value: &str,
        verified_fields: &[&RecordedFieldCapture],
        scope: RecordedFieldScope<'_>,
        mut review_target: impl FnMut(&RecordedTargetCapture) -> Result<(), DriverError>,
    ) -> Result<RecordedFieldCapture, DriverError> {
        use waypoint_applications::form_mapping::FormFieldType;
        let progressive = scope.progressive;
        self.require_recorded_frames()?;
        let fields: Vec<_> = form
            .schema
            .fields
            .iter()
            .filter(|f| f.selector == selector)
            .collect();
        let [field] = fields.as_slice() else {
            return Err(review());
        };
        if form.independent_field_entry_blocked()
            || field.sensitive
            || value.trim().is_empty()
            || value.len() > 1000
        {
            return Err(review());
        }
        let (kind, command) = match &field.field_type {
            FormFieldType::Number { .. } => (
                RecordedFieldKind::Number,
                BrowserCommand::Fill {
                    selector: selector.into(),
                    value: PacketValue::Text(value.into()),
                },
            ),
            FormFieldType::Month if waypoint_applications::form_mapping::valid_iso_month(value) => {
                (
                    RecordedFieldKind::Month,
                    BrowserCommand::Fill {
                        selector: selector.into(),
                        value: PacketValue::Date(value.into()),
                    },
                )
            }
            FormFieldType::Text | FormFieldType::Email | FormFieldType::TextArea => (
                RecordedFieldKind::Text,
                BrowserCommand::Fill {
                    selector: selector.into(),
                    value: PacketValue::Text(value.into()),
                },
            ),
            FormFieldType::Select { options }
                if options.iter().filter(|label| *label == value).count() == 1 =>
            {
                (
                    RecordedFieldKind::Select,
                    BrowserCommand::SelectOption {
                        selector: selector.into(),
                        label: value.into(),
                    },
                )
            }
            FormFieldType::Radio { options }
                if options.iter().filter(|label| *label == value).count() == 1 =>
            {
                (
                    RecordedFieldKind::Radio,
                    BrowserCommand::SelectRadio {
                        selector: selector.into(),
                        label: value.into(),
                    },
                )
            }
            FormFieldType::File => (
                RecordedFieldKind::File,
                BrowserCommand::UploadFile {
                    selector: selector.into(),
                    file_name: value.into(),
                },
            ),
            _ => return Err(review()),
        };
        let document = self.recorded_document()?;
        let check_scope = |driver: &mut Self, phase: &str| {
            let current = driver.inspect_current()?;
            if current != *form || driver.recorded_document()? != document {
                return Err(DriverError(format!("The saved form changed {phase}; inspect it again before continuing (schema changed: {}, review notes changed: {}).", current.schema != form.schema, current.walls != form.walls)));
            }
            if let Some(verify) = scope.verify_document {
                verify(driver)?;
            }
            Ok(())
        };
        check_scope(self, "before the field review")?;
        let hidden_before = if progressive
            && matches!(kind, RecordedFieldKind::Text | RecordedFieldKind::Number)
            && form
                .hidden_required_review_count()
                .is_some_and(|count| count > 0)
        {
            self.review_identity.latest.clone()
        } else {
            None
        };
        let revealed = |driver: &Self, current: &LiveForm| {
            hidden_before
                .as_ref()
                .zip(driver.review_identity.latest.as_ref())
                .is_some_and(|(before, next)| before.required_reveal(form, next, current))
        };
        match kind {
            RecordedFieldKind::Number => {
                BrowserDriver::check_numeric_candidate(self, selector, value)?
            }
            RecordedFieldKind::Month => self.check_recorded_month_candidate(selector, value)?,
            _ => (),
        }
        let combobox = if matches!(kind, RecordedFieldKind::Select) {
            self.recorded_combobox_at(selector)?
        } else {
            None
        };
        // A matching label, value and node can survive transfer to a different
        // form. Bind the original question even for single-field rehearsals.
        let question = form.native_question(selector).ok_or_else(review)?;
        let backend = self.recorded_field_backend(selector)?;
        if question.control != backend {
            return Err(review());
        }
        let network_before = self.observed_non_read_requests()?;
        #[cfg(windows)]
        let transport_before = self.verify_recorded_transport_activity(None)?;
        // The form schema holds labels. Bind the actual code and position
        // before visual review, even if a change leaves those labels intact.
        let reviewed_option = if matches!(kind, RecordedFieldKind::Select) && combobox.is_none() {
            Some(
                self.select_option(selector, value, crate::ChoiceAction::Preview)?
                    .ok_or_else(review)?,
            )
        } else {
            None
        };
        let image = if matches!(kind, RecordedFieldKind::Radio) {
            self.screenshot_recorded_radio(selector, value, false, true)?
        } else {
            self.scroll_field_into_view(selector)?;
            self.screenshot_field_context(selector)?
        };
        let detail = self.recorded_detail_context(selector, kind);
        let control = self.recorded_control_identity(form, selector)?;
        review_target(&RecordedTargetCapture {
            detail,
            witness: Some(RecordedFieldWitness {
                selector: selector.to_owned(),
                control: control.clone(),
                schema: form.schema.clone(),
                document: document.clone(),
                network_before,
                kind,
            }),
            image,
            label: field.label.clone(),
            required_marker: required_marker_unambiguous(form, field),
            file_group_label: unique_file_group_label(form, field),
            kind: kind.visual_target(),
        })?;
        check_scope(self, "after the field image review")?;
        if hidden_before.is_some() && self.review_identity.latest != hidden_before {
            return Err(review());
        }
        if self.recorded_field_backend(selector)? != backend {
            return Err(review());
        }
        self.stop_if_non_read_request_observed(network_before)?;
        self.verify_recorded_fields(verified_fields)?;
        #[cfg(windows)]
        self.verify_recorded_transport_activity(Some(transport_before))?;
        let mut choice_state = crate::conditional_field::RecordedChoiceState::default();
        let mut selection = None;
        match kind {
            RecordedFieldKind::Text | RecordedFieldKind::Number => {
                self.ensure_text_replaceable(selector, value)?;
                if matches!(kind, RecordedFieldKind::Number) {
                    BrowserDriver::check_numeric_candidate(self, selector, value)?;
                } else {
                    BrowserDriver::check_text_candidate(self, selector, value)?;
                }
                let BrowserCommand::Fill { value, .. } = &command else {
                    return Err(review());
                };
                self.fill_guarded(selector, value, |driver, node| {
                    let current = driver.recheck_recorded_answers(verified_fields)?;
                    if current.native_question(selector) != Some(question)
                        || !current.schema.fields.contains(field)
                        || current.independent_field_entry_blocked()
                        || (current.walls != form.walls && !revealed(driver, &current))
                        || driver.recorded_document()? != document
                    {
                        return Err(review());
                    }
                    if let Some(verify) = scope.verify_document {
                        verify(driver)?;
                    }
                    // A fresh DOM inspection can invalidate frontend node IDs.
                    // Keep the original JavaScript object and backend identity.
                    let current_node = driver.node_id(selector)?.ok_or_else(review)?;
                    if driver.backend_node_id(current_node)? != backend {
                        return Err(review());
                    }
                    *node = current_node;
                    #[cfg(windows)]
                    driver.check_recorded_requests(transport_before)?;
                    driver.stop_if_non_read_request_observed(network_before)
                })?;
                if progressive {
                    if self.recorded_document()? != document {
                        return Err(review());
                    }
                    #[cfg(windows)]
                    self.verify_recorded_transport_activity(Some(transport_before))?;
                    self.finish_recorded_text(selector, backend, network_before)?;
                    if self.recorded_document()? != document {
                        return Err(review());
                    }
                }
            }
            RecordedFieldKind::Month => {
                self.ensure_text_replaceable(selector, value)?;
                self.check_recorded_month_candidate(selector, value)?;
                if self.native_text_snapshot(selector)?.value != value {
                    self.execute(&command)?;
                }
            }
            RecordedFieldKind::Select | RecordedFieldKind::Radio => {
                let before_choice = if progressive {
                    let observed = self.recorded_choice_state(form, selector);
                    if self.recorded_field_backend(selector)? != backend {
                        return Err(review());
                    }
                    self.stop_if_non_read_request_observed(network_before)?;
                    #[cfg(windows)]
                    self.verify_recorded_transport_activity(Some(transport_before))?;
                    observed
                } else {
                    Default::default()
                };
                let custom_radio = if matches!(kind, RecordedFieldKind::Radio) {
                    self.recorded_custom_radio(selector, value, false)?
                } else if combobox.is_none() {
                    let node = self.node_id(selector)?.ok_or_else(review)?;
                    let described = self
                        .cdp
                        .call("DOM.describeNode", json!({"nodeId":node}))
                        .map_err(derr)?;
                    if described["node"]["nodeName"] != "SELECT" {
                        return Err(review());
                    }
                    None
                } else {
                    None
                };
                let selected = if let Some(choice) = combobox.as_ref() {
                    choice
                        .selected()
                        .is_some_and(|option| option.label == value)
                } else {
                    custom_radio.as_ref().map_or_else(
                        || self.verify_choice(&command).is_ok(),
                        |radio| radio.selected,
                    )
                };
                if !selected {
                    #[cfg(windows)]
                    if progressive && self.recorded_choice_loading(backend)? {
                        return Err(DriverError(
                            "The saved form is still loading before choice entry; inspect it again"
                                .into(),
                        ));
                    }
                    #[cfg(windows)]
                    let choice_document = if progressive || combobox.is_some() {
                        Some(RecordedViewDocument {
                            container: document.clone(),
                            inline: self.recorded_inline_control_scope(selector)?,
                            item_list: false,
                        })
                    } else {
                        None
                    };
                    #[cfg(windows)]
                    let choice_transport = if progressive || combobox.is_some() {
                        self.verify_recorded_transport_activity(Some(transport_before))?
                    } else {
                        transport_before
                    };
                    if let Some(radio) = custom_radio {
                        self.click_node_guarded(
                            radio.option_node,
                            "reviewed saved radio option",
                            ClickGuard::RadioOption {
                                label: value,
                                group_selector: &radio.group_path,
                            },
                        )?;
                    } else if let Some(choice) = combobox.as_ref() {
                        let target = RecordedChoiceTarget {
                            selector,
                            question,
                            entries: verified_fields,
                            non_read_before: network_before,
                        };
                        let proof = self.enter_recorded_combobox(
                            target,
                            value,
                            choice,
                            |driver, before_selection| {
                                driver.stop_if_non_read_request_observed(network_before)?;
                                if driver.recorded_document()? != document
                                    || driver.recorded_field_backend(selector)? != backend
                                {
                                    return Err(review());
                                }
                                #[cfg(windows)]
                                {
                                    driver.verify_recorded_view_document(
                                        choice_document.as_ref().ok_or_else(review)?,
                                    )?;
                                    driver.verify_recorded_transport_activity(Some(
                                        choice_transport,
                                    ))?;
                                }
                                if before_selection {
                                    check_scope(driver, "while opening the saved dropdown")?;
                                }
                                Ok(())
                            },
                        )?;
                        selection = Some(RecordedSelection::Combobox(proof));
                    } else {
                        self.ensure_choice_replaceable(&command)?;
                        if let Some(expected) = &reviewed_option {
                            self.select_option(
                                selector,
                                value,
                                crate::ChoiceAction::Apply(Some(expected)),
                            )?;
                            self.verify_choice(&command)?;
                        } else {
                            self.execute(&command)?;
                        }
                    }
                    #[cfg(windows)]
                    if let Some(choice_document) = choice_document.as_ref() {
                        self.wait_recorded_choice_ready(
                            backend,
                            choice_document,
                            network_before,
                            choice_transport,
                            form,
                            &before_choice,
                        )?;
                    }
                    choice_state = before_choice;
                }
            }
            RecordedFieldKind::File => {
                let (path, hash) = self.recorded_attachment(value)?;
                self.attach_local_files_inner(selector, &[path], Some(&[]), Some(&hash))?;
            }
        }
        self.stop_if_non_read_request_observed(network_before)?;
        #[cfg(windows)]
        self.verify_recorded_transport_activity(Some(transport_before))?;
        if selection.is_none() && matches!(kind, RecordedFieldKind::Select) {
            let snapshot = match reviewed_option {
                Some(expected) => expected,
                None => self.recorded_selection_snapshot(selector)?,
            };
            selection = Some(RecordedSelection::Snapshot(snapshot));
        }
        self.verify_recorded_command(&command, selection.as_ref())?;
        let text_before = kind
            .reads_native_input()
            .then(|| self.native_text_snapshot(selector))
            .transpose()?;
        let observed_value = text_before
            .as_ref()
            .map_or(value, |snapshot| &snapshot.value)
            .to_owned();
        let value_comparison = if observed_value == value {
            "exact"
        } else if matches!(kind, RecordedFieldKind::Text)
            && waypoint_domain::telephone::same_international(value, &observed_value)
        {
            "international_telephone_presentation"
        } else {
            return Err(review());
        };
        let image = if matches!(kind, RecordedFieldKind::Radio) {
            self.screenshot_recorded_radio(selector, value, true, true)?
        } else {
            self.screenshot_field_feedback(selector)?
        };
        let detail = self.recorded_detail_context(selector, kind);
        let (native_text_without_placeholder, input_panes) = if let Some(before) = text_before {
            let after = self.native_text_snapshot(selector)?;
            if after.value != observed_value {
                return Err(review());
            }
            let entered = before.entered_without_placeholder && after.entered_without_placeholder;
            let panes = self.recorded_input_panes(selector, &document, &detail, &after)?;
            (entered, panes)
        } else {
            (false, None)
        };
        let post_form = if progressive {
            let current = self.inspect_current()?;
            if self.recorded_document()? != document {
                return Err(DriverError(
                    "The saved document changed during field entry".into(),
                ));
            }
            if let Some(verify) = scope.verify_document {
                verify(self)?;
            }
            let backed_dropdown = match &selection {
                Some(RecordedSelection::Combobox(proof)) if proof.has_backing() => Some(selector),
                _ => None,
            };
            if current != *form
                && !revealed(self, &current)
                && !self.recorded_conditional_form(form, &current, &choice_state, backed_dropdown)
            {
                return Err(DriverError(format!(
                    "The saved form changed during entry and the conditional transition could not be verified (fields: {} to {}, schema changed: {}, review notes changed: {}, same native scope: {}).",
                    form.schema.fields.len(), current.schema.fields.len(), current.schema != form.schema,
                    current.walls != form.walls, form.shares_inspected_native_scope(&current),
                )));
            }
            if current.native_question(selector) != Some(question)
                || self.recorded_field_backend(selector)? != backend
            {
                return Err(DriverError(
                    "The edited control changed its native identity during entry".into(),
                ));
            }
            self.verify_recorded_fields(verified_fields)?;
            current
        } else {
            check_scope(self, "after field entry")?;
            if self.recorded_field_backend(selector)? != backend {
                return Err(review());
            }
            form.clone()
        };
        self.verify_recorded_command(&command, selection.as_ref())?;
        self.observed_non_read_requests()?;
        self.stop_if_non_read_request_observed(network_before)?;
        #[cfg(windows)]
        self.verify_recorded_transport_activity(Some(transport_before))?;
        let file_group_label = unique_file_group_label(form, field);
        let continuation = (post_form != *form).then(|| post_form.clone());
        let binding = RecordedFieldBinding {
            field: post_form
                .schema
                .fields
                .iter()
                .find(|field| field.selector == selector)
                .ok_or_else(review)?
                .clone(),
            backend,
            form: post_form,
        };
        Ok(RecordedFieldCapture {
            detail,
            input_panes,
            native_text_without_placeholder,
            binding,
            continuation,
            file_group_context: file_group_label.as_ref().map(|_| field.context.clone()),
            file_group_label,
            observed_value,
            selection,
            value_comparison,
            control,
            image,
            label: field.label.clone(),
            required_marker: required_marker_unambiguous(form, field),
            kind,
            command,
            network_before,
            document,
        })
    }

    fn recorded_input_panes(
        &mut self,
        selector: &str,
        document: &RecordedDocument,
        detail: &RecordedDetailCapture,
        original: &super::NativeTextSnapshot,
    ) -> Result<Option<Result<RecordedInputPanes, String>>, DriverError> {
        let Some(viewport) = original.viewport.filter(|view| view.extent > 0) else {
            return Ok(None);
        };
        if !original.entered_without_placeholder
            || !viewport.horizontal_ltr
            || viewport.extent >= viewport.width
            || detail.focus.is_none()
            || detail.label_focus.is_none()
        {
            return Ok(Some(Err(
                "The clipped text needs overlapping, bound pixel captures".into(),
            )));
        }
        let backend = self.recorded_field_backend(selector)?;
        let check_identity = |driver: &mut Self| -> Result<(), DriverError> {
            if driver.recorded_document()? != *document
                || driver.recorded_field_backend(selector)? != backend
            {
                return Err(DriverError(
                    "The clipped input changed while inspecting its viewport".into(),
                ));
            }
            Ok(())
        };
        let check_view = |shown: super::NativeTextSnapshot, left: f64| -> Result<(), DriverError> {
            if shown.value != original.value
                || !shown.entered_without_placeholder
                || shown.viewport != Some(super::NativeInputViewport { left, ..viewport })
            {
                return Err(DriverError(
                    "The clipped input value or viewport changed during capture".into(),
                ));
            }
            Ok(())
        };
        let mut capture = |left| -> Result<String, DriverError> {
            check_identity(self)?;
            check_view(self.native_text_snapshot_at(selector, Some(left))?, left)?;
            let pane = self.recorded_detail_context(selector, RecordedFieldKind::Text);
            check_identity(self)?;
            check_view(self.native_text_snapshot(selector)?, left)?;
            if pane.focus != detail.focus
                || pane.label_focus != detail.label_focus
                || pane.section_focus != detail.section_focus
            {
                return Err(DriverError(
                    "The clipped input's visible label or geometry moved during capture".into(),
                ));
            }
            pane.image.ok_or_else(|| {
                DriverError(
                    pane.error
                        .unwrap_or_else(|| "Cannot capture the clipped input".into()),
                )
            })
        };
        let panes = (|| {
            let start = capture(0.0)?;
            let end = capture(f64::from(viewport.extent))?;
            Ok::<_, DriverError>(RecordedInputPanes {
                start,
                end,
                extent: viewport.extent,
                width: viewport.width,
            })
        })();
        check_identity(self)?;
        check_view(
            self.native_text_snapshot_at(selector, Some(viewport.left))?,
            viewport.left,
        )?;
        Ok(Some(panes.map_err(|error| error.to_string())))
    }

    // Both phases use the same bounded native rectangle without focus changes.
    // Existing before/after document, schema and value checks enclose capture.
    fn recorded_detail_context(
        &mut self,
        selector: &str,
        kind: RecordedFieldKind,
    ) -> RecordedDetailCapture {
        let tight_file_labels = match kind {
            RecordedFieldKind::File => true,
            RecordedFieldKind::Radio => return RecordedDetailCapture::default(),
            RecordedFieldKind::Text
            | RecordedFieldKind::Number
            | RecordedFieldKind::Month
            | RecordedFieldKind::Select => false,
        };
        match self.screenshot_field_detail_with_labels(selector, tight_file_labels) {
            Ok((image, bounds)) => RecordedDetailCapture {
                image: Some(image),
                focus: bounds.as_ref().map(|item| item.focus),
                label_focus: bounds.as_ref().and_then(|item| item.label_focus),
                section_focus: bounds.map(|item| item.section_focus).unwrap_or_default(),
                error: None,
            },
            Err(error) => RecordedDetailCapture {
                error: Some(error.to_string()),
                ..Default::default()
            },
        }
    }

    /// A read-only logical identity. It conveys no field-entry authority.
    pub fn recorded_control_identity(
        &mut self,
        form: &LiveForm,
        selector: &str,
    ) -> Result<RecordedControlIdentity, DriverError> {
        self.require_recorded_frames()?;
        let mut fields = form
            .schema
            .fields
            .iter()
            .filter(|field| field.selector == selector);
        let field = fields.next().ok_or_else(review)?;
        if fields.next().is_some() {
            return Err(review());
        }
        let logical = self.logical_control_identity(selector);
        let logical_error = logical.as_ref().err().map(|error| {
            let detail: String = error.0.chars().take(1900).collect();
            format!(
                "Structural identity unavailable: {detail}{}",
                if error.0.chars().count() > 1900 {
                    " (truncated)"
                } else {
                    ""
                }
            )
        });
        Ok(RecordedControlIdentity {
            logical: logical.ok(),
            logical_error,
            origin: form.origin.clone(),
            selector: self.decode_captured_selector(selector)?.into_owned(),
            sections: field
                .context
                .sections
                .iter()
                .map(|section| section.label.clone())
                .collect(),
        })
    }

    fn logical_control_identity(
        &mut self,
        selector: &str,
    ) -> Result<LogicalControlIdentity, DriverError> {
        let mut scopes = Vec::new();
        let document_url = if let Some(scope) = &self.captured_scope {
            let frame = scope.frame.clone();
            let owner = self.parent_frame_owner(&frame)?;
            let owner_selector = self.with_protocol_session(&frame.parent_session, |driver| {
                driver
                    .control_visibility_and_path(owner)
                    .map(|visibility| visibility.1)
            })?;
            scopes.push(LogicalControlScope::Frame {
                owner_selector,
                document_url: frame.url.clone(),
            });
            frame.parent_url
        } else {
            self.current_url()?
        };
        let resolved = self
            .resolve_control_node(selector, true)?
            .ok_or_else(review)?;
        scopes.extend(resolved.scopes);
        let selector = self.control_visibility_and_path(resolved.node)?.1;
        let identity = LogicalControlIdentity {
            schema: 1,
            document_url,
            selector,
            scopes,
        };
        if identity.scopes.len() > 8
            || identity.document_url.is_empty()
            || identity.document_url.len() > 8192
            || serde_json::to_vec(&identity).map_err(|_| review())?.len() > 32 * 1024
        {
            return Err(review());
        }
        Ok(identity)
    }

    /// Inspect after a failed action without changing values, retrying or
    /// granting entry. Navigation/schema/barrier/network changes refuse evidence.
    pub fn observe_recorded_field(
        &mut self,
        witness: &RecordedFieldWitness,
    ) -> Result<RecordedFieldObservation, DriverError> {
        self.require_recorded_frames()?;
        let check = |driver: &mut Self| {
            let current = driver.inspect_current()?;
            if current.origin != witness.control.origin
                || current.schema != witness.schema
                || current.independent_field_entry_blocked()
                || driver.recorded_document()? != witness.document
            {
                return Err(review());
            }
            driver.stop_if_non_read_request_observed(witness.network_before)
        };
        check(self)?;
        let text = witness.kind.reads_native_input();
        let read = |driver: &mut Self| -> Result<Option<String>, DriverError> {
            if text {
                Ok(Some(driver.text_value_snapshot(&witness.selector)?.value))
            } else {
                Ok(None)
            }
        };
        let value = read(self)?;
        let image = self.screenshot_field_feedback(&witness.selector)?;
        if read(self)? != value {
            return Err(review());
        }
        check(self)?;
        Ok(RecordedFieldObservation {
            image,
            value,
            control: witness.control.clone(),
        })
    }

    fn recorded_document(&mut self) -> Result<RecordedDocument, DriverError> {
        let url = self.current_url()?;
        let tree = self
            .cdp
            .call("Page.getFrameTree", json!({}))
            .map_err(derr)?;
        let frame = &tree["frameTree"]["frame"];
        let identity = |key: &str| {
            frame[key]
                .as_str()
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .ok_or_else(review)
        };
        Ok(RecordedDocument {
            url,
            frame: identity("id")?,
            loader: identity("loaderId")?,
            lease: self.captured_scope.as_ref().map(|scope| scope.key.clone()),
            owner_scope: self
                .captured_scope
                .as_ref()
                .map(|scope| scope.session.clone()),
        })
    }

    #[cfg(windows)]
    /// Returns the recorded native view document bound to `form`, including an inline scope
    /// when present.
    /// # Errors
    /// Rejects unavailable recorded framing or unresolved document identity.
    pub fn recorded_view_document(
        &mut self,
        form: &LiveForm,
    ) -> Result<RecordedViewDocument, DriverError> {
        self.require_recorded_frames()?;
        let container = self.recorded_document()?;
        let inline = match self.recorded_section_address(std::iter::once(form)) {
            Ok(Some(address)) => Some(self.bind_recorded_inline_scope(&container.frame, address)?),
            // Empty and composite read-only views describe their container.
            Ok(None) | Err(_) => None,
        };
        Ok(RecordedViewDocument {
            container,
            inline,
            item_list: false,
        })
    }

    #[cfg(windows)]
    /// Checks that `document` still matches the current recorded containing and inline scope.
    /// # Errors
    /// Reports changed or unavailable native document identity.
    pub fn verify_recorded_view_document(
        &mut self,
        document: &RecordedViewDocument,
    ) -> Result<(), DriverError> {
        if self.recorded_document()? != document.container {
            return Err(DriverError("The saved view document changed".into()));
        }
        if let Some(scope) = &document.inline {
            self.recorded_inline_root(scope)?;
        }
        Ok(())
    }

    #[cfg(windows)]
    /// Checks the current recorded `form` against the expected destination of `transition`.
    /// # Errors
    /// Reports changed or unavailable native destination binding.
    pub fn verify_recorded_transition_destination(
        &mut self,
        form: &LiveForm,
        transition: &RecordedDocumentTransition,
    ) -> Result<(), DriverError> {
        self.require_recorded_frames()?;
        let container = self.recorded_document()?;
        let inline = self
            .recorded_section_address(std::iter::once(form))?
            .map(|address| self.bind_recorded_inline_scope(&container.frame, address))
            .transpose()?;
        if !transition.matches_view_destination(&container, inline.as_ref()) {
            return Err(DriverError(
                "The application page changed after the verified section transition".into(),
            ));
        }
        Ok(())
    }

    /// Bind review evidence to the inspected questions after the model
    /// returns. The caller must supply the native document observed before inference.
    #[cfg(windows)]
    pub fn bind_recorded_review(
        &mut self,
        form: &LiveForm,
        document: RecordedViewDocument,
        selectors: &std::collections::HashSet<String>,
        previous: Option<RecordedReviewBinding>,
    ) -> Result<RecordedReviewBinding, DriverError> {
        self.require_recorded_frames()?;
        self.verify_recorded_view_document(&document)?;
        if form.independent_field_entry_blocked() || self.inspect_current()? != *form {
            return Err(review());
        }
        // Preserve the original native identity of any retained question.
        // Rebinding it here would silently accept a replacement control.
        let mut controls = previous
            .filter(|binding| {
                binding.document == document
                    && binding.form.shares_inspected_native_scope(form)
                    && binding.form.walls == form.walls
            })
            .map_or_else(std::collections::HashMap::new, |binding| binding.controls);
        for (field, question) in form.inspected_questions() {
            if selectors.contains(&field.selector)
                && self.recorded_field_backend(&field.selector).ok() == Some(question.control)
            {
                controls.insert(field.selector.clone(), (field.clone(), question.clone()));
            }
        }
        self.verify_recorded_view_document(&document)?;
        Ok(RecordedReviewBinding {
            document,
            form: form.clone(),
            controls,
        })
    }

    /// Reuse only unchanged, still-readable questions in the same native
    /// document. An unverified binding returns no decisions for reuse.
    #[cfg(windows)]
    pub fn retain_recorded_review(
        &mut self,
        binding: &mut RecordedReviewBinding,
        current: &LiveForm,
    ) -> std::collections::HashSet<String> {
        let same_document = |driver: &mut Self| {
            driver
                .verify_recorded_view_document(&binding.document)
                .is_ok()
        };
        if !binding.controls.is_empty()
            && binding.form.shares_inspected_native_scope(current)
            && binding.form.walls == current.walls
            && same_document(self)
            && self
                .inspect_current()
                .is_ok_and(|observed| observed == *current)
        {
            let observed: HashMap<_, _> = current
                .inspected_questions()
                .map(|(field, question)| (&field.selector, (field, question)))
                .collect();
            binding.controls.retain(|selector, (previous, question)| {
                observed.get(selector) == Some(&(&*previous, &*question))
                    && self.recorded_field_backend(selector).ok() == Some(question.control)
            });
            if same_document(self) {
                return binding.controls.keys().cloned().collect();
            }
        }
        binding.controls.clear();
        std::collections::HashSet::new()
    }

    /// Rechecks the current recorded field state against `capture` without entering a new value.
    /// # Errors
    /// Reports stale identity or failed value/readback verification.
    pub fn verify_recorded_field(
        &mut self,
        capture: &RecordedFieldCapture,
    ) -> Result<(), DriverError> {
        self.verify_recorded_field_state(capture).map(|_| ())
    }

    /// Recheck the retained answers at a single action boundary. An empty
    /// set has no work here. Typing and menu checks that also need the
    /// current target call `recheck_recorded_answers` directly, even when
    /// there are no earlier answers. Never reuse a snapshot across actions.
    fn verify_recorded_fields(
        &mut self,
        entries: &[&RecordedFieldCapture],
    ) -> Result<(), DriverError> {
        if !entries.is_empty() {
            self.recheck_recorded_answers(entries)?;
        }
        Ok(())
    }

    /// Re-read all retained values, then bind them to one current form snapshot.
    fn recheck_recorded_answers(
        &mut self,
        entries: &[&RecordedFieldCapture],
    ) -> Result<LiveForm, DriverError> {
        for entry in entries {
            self.verify_recorded_readback(entry)?;
        }
        let current = self.inspect_current()?;
        for entry in entries {
            self.verify_recorded_binding(entry, &current)?;
        }
        Ok(current)
    }

    fn verify_recorded_field_state(
        &mut self,
        capture: &RecordedFieldCapture,
    ) -> Result<bool, DriverError> {
        let entered = self.verify_recorded_readback(capture)?;
        let current = self.inspect_current()?;
        self.verify_recorded_binding(capture, &current)?;
        Ok(entered)
    }

    fn verify_recorded_readback(
        &mut self,
        capture: &RecordedFieldCapture,
    ) -> Result<bool, DriverError> {
        self.verify_recorded_command(&capture.command, capture.selection.as_ref())?;
        let native_text_without_placeholder = if capture.kind.reads_native_input() {
            let BrowserCommand::Fill { selector, .. } = &capture.command else {
                return Err(review());
            };
            let snapshot = self.native_text_snapshot(selector)?;
            if snapshot.value != capture.observed_value {
                return Err(review());
            }
            snapshot.entered_without_placeholder
        } else {
            false
        };
        if self.recorded_document()? != capture.document {
            return Err(review());
        }
        Ok(native_text_without_placeholder)
    }

    fn verify_recorded_binding(
        &mut self,
        capture: &RecordedFieldCapture,
        current: &LiveForm,
    ) -> Result<(), DriverError> {
        let binding = &capture.binding;
        let selector = &binding.field.selector;
        let question = binding.form.native_question(selector).ok_or_else(review)?;
        if !binding.form.shares_inspected_native_scope(current)
            || current.walls != binding.form.walls
            || !current.schema.fields.contains(&binding.field)
            || current.native_question(selector) != Some(question)
            || self.recorded_field_backend(selector)? != binding.backend
        {
            return Err(review());
        }
        if let Some(context) = &capture.file_group_context {
            let BrowserCommand::UploadFile { selector, .. } = &capture.command else {
                return Err(review());
            };
            let current = self.inspect_current()?;
            let fields: Vec<_> = current
                .schema
                .fields
                .iter()
                .filter(|f| &f.selector == selector)
                .collect();
            let [field] = fields.as_slice() else {
                return Err(review());
            };
            if &field.context != context
                || unique_file_group_label(&current, field) != capture.file_group_label
            {
                return Err(review());
            }
        }
        self.stop_if_non_read_request_observed(capture.network_before)
    }

    /// Recheck the full inspected form and the entered field without acting.
    pub fn verify_recorded_field_observation(
        &mut self,
        capture: &RecordedFieldCapture,
    ) -> Result<(), DriverError> {
        self.verify_recorded_observation_state(capture).map(|_| ())
    }

    fn verify_recorded_observation_state(
        &mut self,
        capture: &RecordedFieldCapture,
    ) -> Result<bool, DriverError> {
        self.require_recorded_frames()?;
        let binding = &capture.binding;
        if self.inspect_current()? != binding.form {
            return Err(review());
        }
        self.verify_recorded_field_state(capture)
    }

    /// Refresh the pixels of an entered field in its unchanged recorded form.
    /// No field input, focus, scroll or navigation is issued here.
    pub fn refresh_recorded_field_observation(
        &mut self,
        capture: &mut RecordedFieldCapture,
    ) -> Result<(), DriverError> {
        let text_before = self.verify_recorded_observation_state(capture)?;
        let selector = &capture.binding.field.selector;
        let image = if matches!(capture.kind, RecordedFieldKind::Radio) {
            self.screenshot_recorded_radio(selector, &capture.observed_value, true, false)?
        } else {
            self.screenshot_field_feedback(selector)?
        };
        let detail = self.recorded_detail_context(selector, capture.kind);
        let text_after = self.verify_recorded_observation_state(capture)?;
        if capture.associated_label_detail() && detail.focus.is_none() {
            return Err(DriverError(
                "The recorded field label could not be verified in a fresh image".into(),
            ));
        }
        capture.image = image;
        capture.detail = detail;
        if capture.input_panes.is_some() {
            capture.input_panes = Some(Err(
                "Clipped text requires a new bound viewport capture".into()
            ));
        }
        capture.native_text_without_placeholder = text_before && text_after;
        Ok(())
    }

    fn require_recorded_selection(
        &mut self,
        selector: &str,
        expected: &SelectSnapshot,
    ) -> Result<(), DriverError> {
        if self.recorded_selection_snapshot(selector)? != *expected {
            return Err(DriverError("The saved choice changed after entry".into()));
        }
        Ok(())
    }

    fn recorded_selection_snapshot(
        &mut self,
        selector: &str,
    ) -> Result<SelectSnapshot, DriverError> {
        match self.recorded_combobox_at(selector)? {
            Some(choice) => choice.selected().cloned().ok_or_else(review),
            None => self.selected_option_snapshot(selector),
        }
    }

    fn verify_recorded_command(
        &mut self,
        command: &BrowserCommand,
        selection: Option<&RecordedSelection>,
    ) -> Result<(), DriverError> {
        match command {
            BrowserCommand::Fill {
                selector,
                value: PacketValue::Text(value),
            } => self.verify_text_value(selector, value),
            BrowserCommand::Fill {
                selector,
                value: PacketValue::Date(value),
            } => {
                self.check_recorded_month_candidate(selector, value)?;
                self.verify_text_value(selector, value)
            }
            BrowserCommand::UploadFile {
                selector,
                file_name,
            } => {
                let (path, hash) = self.recorded_attachment(file_name)?;
                self.verify_local_files_inner(selector, &[path], Some(&hash))
            }
            BrowserCommand::SelectRadio { selector, label } => {
                if self.recorded_custom_radio(selector, label, true)?.is_some() {
                    Ok(())
                } else {
                    self.verify_choice(command)
                }
            }
            BrowserCommand::SelectOption { selector, label } => {
                if let Some(RecordedSelection::Combobox(proof)) = selection {
                    if &proof.option.label != label {
                        return Err(review());
                    }
                    return self.require_recorded_combobox_selection(selector, proof);
                }
                if let Some(choice) = self.recorded_combobox_at(selector)? {
                    if choice
                        .selected()
                        .is_none_or(|option| &option.label != label)
                    {
                        return Err(review());
                    }
                } else {
                    self.verify_choice(command)?;
                }
                let Some(RecordedSelection::Snapshot(option)) = selection else {
                    return Err(review());
                };
                self.require_recorded_selection(selector, option)
            }
            _ => self.verify_choice(command),
        }
    }

    fn check_recorded_month_candidate(
        &mut self,
        selector: &str,
        value: &str,
    ) -> Result<(), DriverError> {
        let node = self.node_id(selector)?.ok_or_else(review)?;
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":node}))
            .map_err(derr)?;
        let object = resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(review)?;
        let accepts = self.native_input_accepts_value(object, value, "month", false);
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let accepts = accepts?;
        released.map_err(derr)?;
        if !accepts {
            return Err(DriverError(
                "Month does not satisfy the field's current constraints; review it manually".into(),
            ));
        }
        Ok(())
    }

    fn recorded_attachment(&self, name: &str) -> Result<(PathBuf, String), DriverError> {
        let inventory = self.recorded_attachments.as_ref().ok_or_else(review)?;
        let hash = inventory.files.get(name).ok_or_else(review)?;
        Ok((inventory.root.join(name), hash.clone()))
    }

    fn recorded_custom_radio(
        &mut self,
        selector: &str,
        label: &str,
        require_checked: bool,
    ) -> Result<Option<RecordedCustomRadio>, DriverError> {
        let node = self.node_id(selector)?.ok_or_else(review)?;
        let described = self
            .cdp
            .call("DOM.describeNode", json!({"nodeId":node}))
            .map_err(derr)?;
        if !attributes(&described["node"])
            .get("role")
            .is_some_and(|role| role.eq_ignore_ascii_case("radiogroup"))
        {
            return Ok(None);
        }
        self.require_recorded_frames()?;
        let (visible, path, available, needs_review, dialog_obscured) =
            self.control_visibility_and_path(node)?;
        if !visible || !available || needs_review || dialog_obscured {
            return Err(review());
        }
        let group = self
            .custom_radio_group_at(node, &path)?
            .into_custom()
            .filter(|group| !group.incomplete)
            .ok_or_else(review)?;
        let mut matching = group.options.iter().filter(|option| option.label == label);
        let choice = matching.next().ok_or_else(review)?;
        if choice.disabled
            || choice.checked.is_none()
            || matching.next().is_some()
            || (require_checked && choice.checked != Some(true))
            || group
                .options
                .iter()
                .any(|option| option.label != label && option.checked != Some(false))
        {
            return Err(review());
        }
        self.verify_aria_validity(node, false)?;
        let option_node = self.custom_radio_option_in(node, label)?;
        let (visible, _, available, needs_review, dialog_obscured) =
            self.control_visibility_and_path(option_node)?;
        if !visible || !available || needs_review || dialog_obscured {
            return Err(review());
        }
        Ok(Some(RecordedCustomRadio {
            option_node,
            group_path: path,
            selected: choice.checked == Some(true),
        }))
    }

    fn screenshot_recorded_radio(
        &mut self,
        selector: &str,
        label: &str,
        require_checked: bool,
        scroll: bool,
    ) -> Result<String, DriverError> {
        let node =
            if let Some(radio) = self.recorded_custom_radio(selector, label, require_checked)? {
                radio.option_node
            } else {
                self.radio_selection_inner(selector, label, false, true, require_checked)?
                    .ok_or_else(review)?
            };
        if scroll {
            self.cdp
                .call("DOM.scrollIntoViewIfNeeded", json!({"nodeId":node}))
                .map_err(derr)?;
        }
        if self.captured_scope.is_some() {
            self.screenshot_captured_node(selector, node, true, true, false)
        } else {
            self.screenshot_radio_node(node)
        }
    }
    /// Checks that the recorded-frame prerequisite is available for the current browser owner.
    /// # Errors
    /// Refuses unsupported platforms, unavailable replay ownership or incompatible replay state.
    pub(super) fn require_recorded_frames(&mut self) -> Result<(), DriverError> {
        #[cfg(windows)]
        {
            if !matches!(self.browser, BrowserOwner::Rehearsal(_)) {
                return Err(DriverError(
                    "Embedded form entry requires an isolated recorded page".into(),
                ));
            }
            let report = self.rehearsal_replay_report()?;
            if report["mode"] != "offline_response_replay" {
                return Err(review());
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Err(DriverError(
                "Isolated recorded frame entry requires Windows".into(),
            ))
        }
    }
    fn with_protocol_session<T>(
        &mut self,
        session: &str,
        read: impl FnOnce(&mut Self) -> Result<T, DriverError>,
    ) -> Result<T, DriverError> {
        let previous = std::mem::replace(&mut self.cdp.session, session.to_owned());
        let outcome = catch_unwind(AssertUnwindSafe(|| read(self)));
        self.cdp.session = previous;
        match outcome {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }
    fn detach_captured_alias(&mut self, session: &str) -> Result<(), DriverError> {
        match self
            .cdp
            .call_browser("Target.detachFromTarget", json!({"sessionId":session}))
        {
            Ok(_) => Ok(()),
            Err(error) => {
                let missing = error
                    .0
                    .strip_prefix("Target.detachFromTarget: protocol error ")
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                    .is_some_and(|v| {
                        matches!(v["code"].as_i64(), Some(-32000 | -32602))
                            && v["message"] == "No session with given id"
                    });
                if missing {
                    Ok(())
                } else {
                    let stopped = self.browser.shutdown().is_ok();
                    Err(DriverError(if stopped {"The embedded form session could not close; its browser was stopped"}else{"The embedded form session could not close; browser cleanup is unconfirmed"}.into()))
                }
            }
        }
    }
    fn parent_frame_owner(&mut self, frame: &CapturedFrame) -> Result<u64, DriverError> {
        self.with_protocol_session(&frame.parent_session, |driver| {
            if driver.current_url()? != frame.parent_url {
                return Err(review());
            }
            let tree = driver
                .cdp
                .call("Page.getFrameTree", json!({}))
                .map_err(derr)?;
            if tree.pointer("/frameTree/frame/id").and_then(Value::as_str)
                != Some(&frame.parent_frame)
                || tree
                    .pointer("/frameTree/frame/loaderId")
                    .and_then(Value::as_str)
                    != Some(&frame.parent_loader)
            {
                return Err(review());
            }
            driver
                .cdp
                .call("DOM.getDocument", json!({"depth":0}))
                .map_err(derr)?;
            let owner = driver
                .cdp
                .call("DOM.getFrameOwner", json!({"frameId":frame.target}))
                .map_err(derr)?;
            if owner["backendNodeId"].as_u64() != Some(frame.owner) {
                return Err(review());
            }
            let node = if let Some(node) = owner["nodeId"].as_u64().filter(|n| *n > 0) {
                node
            } else {
                let nodes = driver
                    .cdp
                    .call(
                        "DOM.pushNodesByBackendIdsToFrontend",
                        json!({"backendNodeIds":[frame.owner]}),
                    )
                    .map_err(derr)?;
                nodes["nodeIds"][0]
                    .as_u64()
                    .filter(|n| *n > 0)
                    .ok_or_else(review)?
            };
            let (visible, _, _, needs_review, obscured) =
                driver.control_visibility_and_path(node)?;
            if !visible || needs_review || obscured {
                return Err(review());
            }
            Ok(node)
        })
    }
    fn frame_tree_binding(
        &mut self,
        session: &str,
        expected: &CapturedFrame,
    ) -> Result<(String, String), DriverError> {
        let tree = self
            .cdp
            .call_session(session, "Page.getFrameTree", json!({}))
            .map_err(derr)?;
        Self::bound_captured_frame_tree(&tree, expected)
    }

    fn bound_captured_frame_tree(
        tree: &Value,
        expected: &CapturedFrame,
    ) -> Result<(String, String), DriverError> {
        let frame = tree.pointer("/frameTree/frame").ok_or_else(review)?;
        if frame["id"] != expected.target || frame["parentId"] != expected.parent_frame {
            return Err(review());
        }
        let url = embedded_frame_url(tree)?;
        let origin = url::Url::parse(&url)
            .map_err(|_| review())?
            .origin()
            .ascii_serialization();
        if origin != expected.origin {
            return Err(review());
        }
        let loader = frame["loaderId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(review)?
            .to_owned();
        Ok((loader, url))
    }

    /// A leased protocol session can report a subtree whose root still names
    /// its external parent. Validate that edge before inspecting descendants.
    pub(super) fn captured_census_lease(
        &mut self,
        tree: &Value,
    ) -> Result<Option<FrameCensusLease>, DriverError> {
        let Some(scope) = self.captured_scope.as_ref() else {
            return Ok(None);
        };
        if self.cdp.session != scope.session {
            return Err(review());
        }
        let (loader, url) = Self::bound_captured_frame_tree(tree, &scope.frame)?;
        if loader != scope.frame.loader || url != scope.frame.url {
            return Err(review());
        }
        let frame = scope.frame.clone();
        let lease = FrameCensusLease {
            parent_frame: frame.parent_frame.clone(),
            key: scope.key.clone(),
        };
        self.parent_frame_owner(&frame)?;
        Ok(Some(lease))
    }
    /// Only direct recorded targets are offered. Uninspectable frames stay explicit.
    pub fn captured_frames(&mut self) -> Result<CapturedFrames, DriverError> {
        self.require_recorded_frames()?;
        if self.captured_scope.is_some() {
            return Err(DriverError(
                "Return to the parent page before choosing another embedded form".into(),
            ));
        }
        let tree = self
            .cdp
            .call("Page.getFrameTree", json!({}))
            .map_err(derr)?;
        let parent = tree.pointer("/frameTree/frame").ok_or_else(review)?;
        if parent.get("parentId").is_some() {
            return Err(review());
        }
        let parent_frame = parent["id"].as_str().ok_or_else(review)?.to_owned();
        let parent_loader = parent["loaderId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(review)?
            .to_owned();
        let parent_url = self.current_url()?;
        let root = self.document_with_frames(true)?;
        let mut owners = Vec::new();
        walk_with_visibility(&root, false, false, &mut |node, _, hidden| {
            if owners.len() >= 32 {
                return false;
            }
            let name = node["nodeName"].as_str().unwrap_or("");
            if !hidden && matches!(name.to_ascii_lowercase().as_str(), "iframe" | "frame") {
                if let (Some(node_id), Some(backend), Some(target)) = (
                    node["nodeId"].as_u64(),
                    node["backendNodeId"].as_u64(),
                    node["frameId"].as_str(),
                ) {
                    let attrs = attributes(node);
                    let label = [attrs.get("aria-label"), attrs.get("title")]
                        .into_iter()
                        .flatten()
                        .find_map(|label| frame_caption(label));
                    owners.push((node_id, backend, target.to_owned(), label));
                }
            }
            owners.len() < 32
        });
        let targets = self
            .cdp
            .call_browser("Target.getTargets", json!({}))
            .map_err(derr)?;
        let targets = targets["targetInfos"].as_array().ok_or_else(review)?;
        let mut result = CapturedFrames {
            frames: vec![],
            uninspected: 0,
            truncated: owners.len() >= 32,
        };
        let started = Instant::now();
        for (node, owner, target, label) in owners {
            if result.frames.len() >= 4 || started.elapsed() > Duration::from_secs(8) {
                result.truncated = true;
                break;
            }
            if self.frame_access(node)? != Some(false) {
                continue;
            }
            let matches: Vec<_> = targets
                .iter()
                .filter(|info| info["type"] == "iframe" && info["targetId"] == target)
                .collect();
            if matches.len() != 1 {
                result.uninspected += 1;
                continue;
            }
            let url = matches[0]["url"].as_str().unwrap_or("").to_owned();
            let Ok(parsed) = url::Url::parse(&url) else {
                result.uninspected += 1;
                continue;
            };
            let origin = parsed.origin().ascii_serialization();
            let mut choice = CapturedFrame {
                id: String::new(),
                origin,
                label: label
                    .or_else(|| matches[0]["title"].as_str().and_then(frame_caption))
                    .unwrap_or_else(|| "Embedded frame".into()),
                parent_session: self.cdp.session.clone(),
                parent_frame: parent_frame.clone(),
                parent_loader: parent_loader.clone(),
                parent_url: parent_url.clone(),
                owner,
                target: target.clone(),
                loader: String::new(),
                url,
            };
            let attached = self
                .cdp
                .call_browser(
                    "Target.attachToTarget",
                    json!({"targetId":target,"flatten":true}),
                )
                .map_err(derr)?;
            let session = attached["sessionId"]
                .as_str()
                .ok_or_else(review)?
                .to_owned();
            let binding = self.frame_tree_binding(&session, &choice);
            self.detach_captured_alias(&session)?;
            match binding {
                Ok((loader, url)) => {
                    choice.loader = loader;
                    choice.url = url;
                    choice.id = scope_key(&choice)?;
                    result.frames.push(choice);
                }
                Err(_) => result.uninspected += 1,
            }
        }
        Ok(result)
    }
    /// Enters the existing locally recorded `frame` scope and returns its current inspected form.
    /// A failed child inspection attempts to restore the parent scope.
    /// # Errors
    /// Refuses stale/mismatched frame ownership, unresolved parent review or native setup failure.
    pub fn enter_captured_frame(&mut self, frame: &CapturedFrame) -> Result<LiveForm, DriverError> {
        self.require_recorded_frames()?;
        if self.captured_scope.is_some() || self.cdp.session != frame.parent_session {
            return Err(review());
        }
        let parent = self.inspect_current()?;
        if parent.walls.iter().any(|wall| {
            ![
                INACCESSIBLE_FRAME_FORM_REVIEW,
                UNINSPECTED_FRAME_REVIEW,
                ISOLATED_FRAME_INSPECTION_UNAVAILABLE,
            ]
            .contains(&wall.as_str())
        }) {
            return Err(DriverError(
                "The parent page needs review before entering an embedded form".into(),
            ));
        }
        self.parent_frame_owner(frame)?;
        let attached = self
            .cdp
            .call_browser(
                "Target.attachToTarget",
                json!({"targetId":frame.target,"flatten":true}),
            )
            .map_err(derr)?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or_else(review)?
            .to_owned();
        let setup = (|| {
            let (loader, url) = self.frame_tree_binding(&session, frame)?;
            if loader != frame.loader || url != frame.url {
                return Err(review());
            }
            for method in ["Page.enable", "DOM.enable"] {
                self.cdp
                    .call_session(&session, method, json!({}))
                    .map_err(derr)?;
            }
            self.cdp
                .call_session(
                    &session,
                    "Network.enable",
                    json!({"maxTotalBufferSize":0,"maxResourceBufferSize":0,"maxPostDataSize":0}),
                )
                .map_err(derr)?;
            scope_key(frame)
        })();
        let key = match setup {
            Ok(key) => key,
            Err(error) => {
                self.detach_captured_alias(&session)?;
                return Err(error);
            }
        };
        self.captured_scope = Some(CapturedScope {
            frame: frame.clone(),
            session: session.clone(),
            key,
            parent_sheet: self.capture_sheet.take(),
        });
        self.cdp.session = session;
        self.root_node = None;
        self.document_status = None;
        self.pointer_position = None;
        match self.inspect_current() {
            Ok(form) => Ok(form),
            Err(error) => {
                self.leave_captured_frame()?;
                Err(error)
            }
        }
    }
    /// Leaves the active recorded child scope and returns the parent inspection.
    /// An expired mixed binding can only recover to a blocked parent.
    /// # Errors
    /// Reports absent scope, detach failure or failed parent inspection.
    pub fn leave_captured_frame(&mut self) -> Result<LiveForm, DriverError> {
        let scope = self.captured_scope.take().ok_or_else(review)?;
        self.cdp.session = scope.frame.parent_session.clone();
        self.root_node = None;
        self.document_status = None;
        self.pointer_position = None;
        self.capture_sheet = scope.parent_sheet;
        self.detach_captured_alias(&scope.session)?;
        match self.inspect_current() {
            #[cfg(windows)]
            Err(error) if self.mixed_frame.is_some() => {
                // Preserve the saved handoff after an unsolicited child load.
                // Never let recovery certify the old answers or mask detach errors.
                self.mixed_frame = None;
                match self.inspect_current() {
                    Ok(parent) if parent.independent_field_entry_blocked() => Ok(parent),
                    _ => Err(error),
                }
            }
            result => result,
        }
    }
    fn validate_captured_frame(&mut self, refresh: bool) -> Result<(), DriverError> {
        let Some(scope) = self.captured_scope.as_ref() else {
            return Ok(());
        };
        let frame = scope.frame.clone();
        let session = scope.session.clone();
        if self.cdp.session != session {
            return Err(review());
        }
        self.parent_frame_owner(&frame)?;
        let (loader, url) = self.frame_tree_binding(&session, &frame)?;
        if loader != frame.loader || url != frame.url {
            if !refresh {
                return Err(review());
            }
            let scope = self.captured_scope.as_mut().ok_or_else(review)?;
            scope.frame.loader = loader;
            scope.frame.url = url;
            scope.key = scope_key(&scope.frame)?;
            self.root_node = None;
            self.document_status = None;
            self.capture_sheet = None;
        }
        Ok(())
    }
    /// Returns `form` with its control selectors bound to the active captured scope when present.
    /// This binding does not perform a fresh native inspection.
    pub(super) fn bind_captured_form(&mut self, form: LiveForm) -> LiveForm {
        if let Some(scope) = &self.captured_scope {
            form.with_control_scope(&format!("{PREFIX}{}:", scope.key))
        } else {
            form
        }
    }
    /// Returns `raw` with the active captured scope prefix, or an owned unchanged string without a scope.
    pub(super) fn captured_selector(&self, raw: &str) -> String {
        match &self.captured_scope {
            Some(scope) => format!("{PREFIX}{}:{raw}", scope.key),
            None => raw.to_owned(),
        }
    }

    /// Returns the native locator for `node`; a captured scope uses the stable backend identity.
    /// # Errors
    /// Reports unavailable native node identity.
    pub(super) fn control_dom_locator(&mut self, node: u64) -> Result<Value, DriverError> {
        // Binding an inline document refreshes its DOM tree and frontend IDs.
        // Keep the original native node across that observation.
        if self.captured_scope.is_some() {
            return Ok(json!({"backendNodeId":self.backend_node_id(node)?}));
        }
        Ok(json!({"nodeId":node}))
    }
    /// Returns the inner selector text when `selector` matches the active captured scope,
    /// or the unchanged unscoped text when no captured scope exists.
    /// # Errors
    /// Rejects stale, mismatched or malformed scope references and failed live scope validation.
    pub(super) fn decode_captured_selector<'a>(
        &mut self,
        selector: &'a str,
    ) -> Result<Cow<'a, str>, DriverError> {
        match &self.captured_scope {
            Some(scope) => {
                let rest = selector
                    .strip_prefix(PREFIX)
                    .and_then(|s| s.split_once(':'))
                    .filter(|(key, _)| *key == scope.key)
                    .map(|(_, inner)| inner)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(review)?;
                self.validate_captured_frame(false)?;
                Ok(Cow::Borrowed(rest))
            }
            None if selector.starts_with(PREFIX) => Err(review()),
            None => Ok(Cow::Borrowed(selector)),
        }
    }
    /// Refreshes and validates the current captured form scope.
    /// # Errors
    /// Reports changed, absent or unverifiable recorded scope.
    pub(super) fn refresh_captured_form(&mut self) -> Result<(), DriverError> {
        #[cfg(windows)]
        if let (Some(pinned), Some(scope)) = (&self.mixed_frame, &self.captured_scope) {
            // Only a reviewed navigation with a verified response may bind
            // a new document. Inspection cannot adopt an incidental reload.
            if pinned.frame.id != scope.frame.id
                || pinned.frame.loader != scope.frame.loader
                || pinned.frame.url != scope.frame.url
            {
                return Err(review());
            }
            return self.validate_captured_frame(false);
        }
        self.validate_captured_frame(true)
    }
    /// Translate a verified child point into its direct parent's viewport. This
    /// is restricted to the recorded scope; transformed/covered frames refuse.
    pub(super) fn captured_pointer_point(
        &mut self,
        selector: &str,
        locator: &Value,
        x: f64,
        y: f64,
    ) -> Result<Option<CapturedPointerPoint>, DriverError> {
        if self.captured_scope.is_none() {
            return Ok(None);
        }
        #[cfg(windows)]
        let inline = self.recorded_inline_control_scope(selector)?;
        #[cfg(not(windows))]
        {
            let _ = selector;
            self.validate_captured_frame(false)?;
        }
        let resolved = self
            .cdp
            .call("DOM.resolveNode", locator.clone())
            .map_err(derr)?;
        let object = resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(review)?;
        let local=self.cdp.call("Runtime.callFunctionOn",json!({"objectId":object,"functionDeclaration":r#"function(){if(!this.isConnected)return null;const r=this.getBoundingClientRect(),x=(r.left+r.right)/2,y=(r.top+r.bottom)/2,root=this.getRootNode();const hit=typeof root.elementFromPoint==="function"?root.elementFromPoint(x,y):null;if(!hit||(hit!==this&&!this.contains(hit)))return null;for(let n=this,depth=0;n;n=n.parentElement){if(++depth>64)return null;const s=getComputedStyle(n);if(s.visibility!=="visible"||Number(s.opacity)===0)return null;}return {x,y,width:innerWidth,height:innerHeight};}"#,"returnByValue":true}));
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let local = local.map_err(derr)?;
        released.map_err(derr)?;
        if local.get("exceptionDetails").is_some() {
            return Err(review());
        }
        let local = local.pointer("/result/value").ok_or_else(review)?;
        let numbers: Vec<_> = ["x", "y", "width", "height"]
            .iter()
            .filter_map(|key| local[key].as_f64().filter(|v| v.is_finite()))
            .collect();
        let [local_x, local_y, child_width, child_height] = numbers.as_slice() else {
            return Err(review());
        };
        let local_viewport = [*child_width, *child_height];
        let local_point = [*local_x, *local_y];
        if *local_x < 0.0 || *local_y < 0.0 || local_x >= child_width || local_y >= child_height {
            return Err(review());
        }
        #[cfg(windows)]
        let (child_origin, viewport) = match inline.as_ref() {
            Some(scope) => {
                let projected =
                    self.inline_frame_projection(scope, local_viewport, &[local_point])?;
                (projected.offset, projected.viewport)
            }
            None => ([0.0, 0.0], local_viewport),
        };
        #[cfg(not(windows))]
        let (child_origin, viewport) = ([0.0, 0.0], local_viewport);
        if (local_point[0] + child_origin[0] - x).abs() > 0.5
            || (local_point[1] + child_origin[1] - y).abs() > 0.5
        {
            return Err(review());
        }
        let projection = self.captured_frame_projection(viewport, &[[x, y]])?;
        Ok(Some(CapturedPointerPoint {
            session: projection.session,
            x: projection.offset[0] + x,
            y: projection.offset[1] + y,
            width: projection.viewport[0],
            height: projection.viewport[1],
            #[cfg(windows)]
            inline,
            child_origin,
            child_width: *child_width,
            child_height: *child_height,
        }))
    }

    /// Bind viewport points to the current frame owner using native hit tests.
    fn captured_frame_projection(
        &mut self,
        viewport: [f64; 2],
        points: &[[f64; 2]],
    ) -> Result<CapturedFrameProjection, DriverError> {
        let frame = self
            .captured_scope
            .as_ref()
            .ok_or_else(review)?
            .frame
            .clone();
        let owner = self.parent_frame_owner(&frame)?;
        self.with_protocol_session(&frame.parent_session, |driver| {
            driver.frame_owner_projection(owner, viewport, points)
        })
    }

    /// Returns whether `point` can be projected from `viewport` through the current captured scope.
    pub(super) fn verify_captured_viewport_point(
        &mut self,
        viewport: [f64; 2],
        point: [f64; 2],
    ) -> bool {
        self.captured_frame_projection(viewport, &[point]).is_ok()
    }

    fn frame_owner_projection(
        &mut self,
        owner: u64,
        [width, height]: [f64; 2],
        points: &[[f64; 2]],
    ) -> Result<CapturedFrameProjection, DriverError> {
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":owner}))
            .map_err(derr)?;
        let object = resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(review)?;
        let checked=self.cdp.call("Runtime.callFunctionOn",json!({"objectId":object,"functionDeclaration":r#"function(points,width,height){
                if(!this.isConnected || !(this instanceof HTMLIFrameElement) || this.closest('a[href],button:not([type="button"]),input[type="submit" i],input[type="image" i]')) return null;
                if(Math.abs(this.clientWidth-width)>.5 || Math.abs(this.clientHeight-height)>.5) return null;
                const rect=this.getBoundingClientRect(),style=getComputedStyle(this);
                if([style.paddingLeft,style.paddingTop,style.paddingRight,style.paddingBottom].some(value=>parseFloat(value)!==0) || Math.abs(rect.width-this.offsetWidth)>.5 || Math.abs(rect.height-this.offsetHeight)>.5) return null;
                for(let current=this,depth=0;current;current=current.parentElement){if(++depth>64)return null;const s=getComputedStyle(current);if(s.transform!=='none' || s.perspective!=='none' || s.translate!=='none' || s.rotate!=='none' || s.scale!=='none' || Number(s.zoom)!==1 || s.visibility!=='visible' || Number(s.opacity)===0)return null;}
                const left=rect.left+this.clientLeft,top=rect.top+this.clientTop;
                if(!points.every(([x,y])=>{
                    const px=left+x,py=top+y;
                    return x>=0 && y>=0 && x<width && y<height && px>=0 && py>=0 && px<innerWidth && py<innerHeight && document.elementFromPoint(px,py)===this;
                })) return null;
                return [left,top,innerWidth,innerHeight];
            }"#,"arguments":[{"value":points},{"value":width},{"value":height}],"returnByValue":true}));
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let checked = checked.map_err(derr)?;
        released.map_err(derr)?;
        if checked.get("exceptionDetails").is_some() {
            return Err(review());
        }
        let [left, top, width, height]: [f64; 4] = serde_json::from_value(
            checked
                .pointer("/result/value")
                .cloned()
                .ok_or_else(review)?,
        )
        .map_err(|_| review())?;
        if ![left, top, width, height].into_iter().all(f64::is_finite)
            || width <= 0.0
            || height <= 0.0
        {
            return Err(review());
        }
        Ok(CapturedFrameProjection {
            session: self.cdp.session.clone(),
            offset: [left, top],
            viewport: [width, height],
        })
    }

    #[cfg(windows)]
    fn inline_frame_projection(
        &mut self,
        scope: &InlineRecordedScope,
        mut viewport: [f64; 2],
        points: &[[f64; 2]],
    ) -> Result<CapturedFrameProjection, DriverError> {
        self.recorded_inline_root(scope)?;
        let mut points = points.to_vec();
        let mut offset = [0.0, 0.0];
        for (frame, backend) in scope.frames.iter().rev() {
            let owner = self
                .cdp
                .call("DOM.getFrameOwner", json!({"frameId":frame}))
                .map_err(derr)?;
            if owner["backendNodeId"].as_u64() != Some(*backend) {
                return Err(review());
            }
            let node = owner["nodeId"]
                .as_u64()
                .filter(|id| *id > 0)
                .ok_or_else(review)?;
            let projected = self.frame_owner_projection(node, viewport, &points)?;
            viewport = projected.viewport;
            offset[0] += projected.offset[0];
            offset[1] += projected.offset[1];
            for [x, y] in &mut points {
                *x += projected.offset[0];
                *y += projected.offset[1];
            }
        }
        Ok(CapturedFrameProjection {
            session: self.cdp.session.clone(),
            offset,
            viewport,
        })
    }

    /// Capture a native viewport rectangle in the document that renders it.
    pub(super) fn screenshot_viewport_bounds(
        &mut self,
        quad: [f64; 8],
        viewport: [f64; 2],
        allow_larger_element: bool,
    ) -> Result<String, DriverError> {
        if self.captured_scope.is_none() {
            return self.screenshot_bounds(&quad, false, allow_larger_element, false);
        }
        self.screenshot_projected_viewport(
            quad,
            viewport,
            allow_larger_element,
            Self::captured_frame_projection,
        )
    }

    #[cfg(windows)]
    /// Returns a base64 PNG of the supplied inline `quad` projected through its `viewport`
    /// and any captured parent scope.
    /// # Errors
    /// Reports unavailable or changed native geometry, scope or image capture.
    pub(super) fn screenshot_inline_viewport_bounds(
        &mut self,
        inline: &InlineRecordedScope,
        quad: [f64; 8],
        viewport: [f64; 2],
    ) -> Result<String, DriverError> {
        self.screenshot_projected_viewport(quad, viewport, true, |driver, viewport, points| {
            let inside = driver.inline_frame_projection(inline, viewport, points)?;
            if driver.captured_scope.is_none() {
                return Ok(inside);
            }
            let inside_points: Vec<_> = points
                .iter()
                .map(|[x, y]| [x + inside.offset[0], y + inside.offset[1]])
                .collect();
            let mut outside = driver.captured_frame_projection(inside.viewport, &inside_points)?;
            outside.offset[0] += inside.offset[0];
            outside.offset[1] += inside.offset[1];
            Ok(outside)
        })
    }

    fn screenshot_projected_viewport(
        &mut self,
        mut quad: [f64; 8],
        viewport: [f64; 2],
        allow_larger_element: bool,
        mut project: impl FnMut(
            &mut Self,
            [f64; 2],
            &[[f64; 2]],
        ) -> Result<CapturedFrameProjection, DriverError>,
    ) -> Result<String, DriverError> {
        let [left, top, right, _, _, bottom, _, _] = quad;
        let dx = 0.5_f64.min((right - left) / 4.);
        let dy = 0.5_f64.min((bottom - top) / 4.);
        let points = [
            [left + dx, top + dy],
            [right - dx, top + dy],
            [right - dx, bottom - dy],
            [left + dx, bottom - dy],
            [(left + right) / 2., (top + bottom) / 2.],
        ];
        let projected = project(self, viewport, &points)?;
        for point in quad.as_chunks_mut::<2>().0 {
            point[0] += projected.offset[0];
            point[1] += projected.offset[1];
        }
        let image = if self.captured_scope.is_some() {
            self.with_captured_parent_capture(|driver| {
                driver.screenshot_bounds(&quad, false, allow_larger_element, false)
            })?
        } else {
            self.screenshot_bounds(&quad, false, allow_larger_element, false)?
        };
        if project(self, viewport, &points)? != projected {
            return Err(DriverError(
                "The embedded viewport moved during capture".into(),
            ));
        }
        Ok(image)
    }
    /// A parent-rendered viewport image, never an asserted full child-document capture.
    pub fn screenshot_captured_frame(&mut self) -> Result<String, DriverError> {
        self.capture_frame_image(FieldContextCrop::Standard)
    }

    /// Ask Chromium to rasterize the entire frame at 125% without changing
    /// its viewport, layout or focus. The ordinary screenshot limits apply.
    /// # Errors
    /// Returns an error if frame identity, bounds or the PNG cannot be verified.
    pub fn screenshot_dense_captured_frame(&mut self) -> Result<String, DriverError> {
        self.capture_frame_image(FieldContextCrop::DenseFrame)
    }

    fn capture_frame_image(&mut self, crop: FieldContextCrop) -> Result<String, DriverError> {
        self.validate_captured_frame(false)?;
        let frame = self
            .captured_scope
            .as_ref()
            .ok_or_else(review)?
            .frame
            .clone();
        let owner = self.parent_frame_owner(&frame)?;
        self.with_captured_parent_capture(|driver| {
            driver
                .cdp
                .call("DOM.scrollIntoViewIfNeeded", json!({"nodeId":owner}))
                .map_err(derr)?;
            let bounds = driver.node_capture_bounds(owner)?;
            let image = driver.screenshot_bounds_with_crop(&bounds, false, true, crop)?;
            if driver.node_capture_bounds(owner)? != bounds {
                return Err(DriverError("Frame moved during capture".into()));
            }
            Ok(image)
        })
    }

    /// Scrolls `selector` into view and returns its base64 PNG capture with the requested
    /// context and feedback options. No field value is changed by this observation.
    /// # Errors
    /// Reports missing or changed controls, unavailable geometry or capture failure.
    pub(super) fn screenshot_captured_field(
        &mut self,
        selector: &str,
        context: bool,
        feedback: bool,
    ) -> Result<String, DriverError> {
        self.scroll_field_into_view(selector)?;
        let node = self.node_id(selector)?.ok_or_else(review)?;
        self.screenshot_captured_node(selector, node, context, false, feedback)
    }

    fn screenshot_captured_node(
        &mut self,
        selector: &str,
        node: u64,
        context: bool,
        radio: bool,
        feedback: bool,
    ) -> Result<String, DriverError> {
        let file_context = context && feedback && !radio && self.is_native_file_node(node)?;
        let locator = self.control_dom_locator(node)?;
        let box_model = |driver: &mut Self| -> Result<[f64; 8], DriverError> {
            let response = driver
                .cdp
                .call("DOM.getBoxModel", locator.clone())
                .map_err(derr)?;
            let quad = response
                .pointer("/model/border")
                .and_then(Value::as_array)
                .ok_or_else(review)?;
            if quad.len() != 8 {
                return Err(review());
            }
            let mut values = [0.0; 8];
            for (dst, src) in values.iter_mut().zip(quad) {
                *dst = src.as_f64().filter(|v| v.is_finite()).ok_or_else(review)?;
            }
            Ok(values)
        };
        let quad = box_model(self)?;
        let x = (quad[0] + quad[2] + quad[4] + quad[6]) / 4.0;
        let y = (quad[1] + quad[3] + quad[5] + quad[7]) / 4.0;
        let point = self
            .captured_pointer_point(selector, &locator, x, y)?
            .ok_or_else(review)?;
        let bounds = recorded_field_crop(quad, &point, x, y, context, radio, file_context)?;
        let capture = |driver: &mut Self| driver.screenshot_bounds(&bounds, false, false, false);
        #[cfg(windows)]
        let image = match &point.inline {
            Some(inline) => {
                let mut local = bounds;
                for [coordinate_x, coordinate_y] in local.as_chunks_mut::<2>().0 {
                    *coordinate_x -= point.x - x + point.child_origin[0];
                    *coordinate_y -= point.y - y + point.child_origin[1];
                }
                self.screenshot_inline_viewport_bounds(
                    inline,
                    local,
                    [point.child_width, point.child_height],
                )?
            }
            None => self.with_captured_parent_capture(capture)?,
        };
        #[cfg(not(windows))]
        let image = self.with_captured_parent_capture(capture)?;
        if box_model(self)? != quad
            || self
                .captured_pointer_point(selector, &locator, x, y)?
                .as_ref()
                != Some(&point)
        {
            return Err(DriverError(
                "The embedded field moved during capture; inspect it again".into(),
            ));
        }
        Ok(image)
    }

    fn with_captured_parent_capture(
        &mut self,
        capture: impl FnOnce(&mut Self) -> Result<String, DriverError>,
    ) -> Result<String, DriverError> {
        let parent_session = self
            .captured_scope
            .as_ref()
            .ok_or_else(review)?
            .frame
            .parent_session
            .clone();
        let image = self.with_capture_styles(|driver| {
            let parent_sheet = driver
                .captured_scope
                .as_mut()
                .ok_or_else(review)?
                .parent_sheet
                .take();
            let child_sheet = std::mem::replace(&mut driver.capture_sheet, parent_sheet);
            let result = catch_unwind(AssertUnwindSafe(|| {
                driver.with_protocol_session(&parent_session, capture)
            }));
            let parent_sheet = std::mem::replace(&mut driver.capture_sheet, child_sheet);
            driver
                .captured_scope
                .as_mut()
                .ok_or_else(review)?
                .parent_sheet = parent_sheet;
            match result {
                Ok(result) => result,
                Err(panic) => std::panic::resume_unwind(panic),
            }
        })?;
        self.validate_captured_frame(false)?;
        Ok(image)
    }
}

fn recorded_field_crop(
    mut quad: [f64; 8],
    point: &CapturedPointerPoint,
    x: f64,
    y: f64,
    context: bool,
    radio: bool,
    file_context: bool,
) -> Result<[f64; 8], DriverError> {
    for [coordinate_x, coordinate_y] in quad.as_chunks_mut::<2>().0 {
        *coordinate_x -= point.child_origin[0];
        *coordinate_y -= point.child_origin[1];
    }
    let left = quad
        .iter()
        .step_by(2)
        .copied()
        .fold(f64::INFINITY, f64::min);
    let right = quad
        .iter()
        .step_by(2)
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let top = quad
        .iter()
        .skip(1)
        .step_by(2)
        .copied()
        .fold(f64::INFINITY, f64::min);
    let bottom = quad
        .iter()
        .skip(1)
        .step_by(2)
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    if left < 0.0
        || top < 0.0
        || right > point.child_width
        || bottom > point.child_height
        || right <= left
        || bottom <= top
    {
        return Err(DriverError(
            "The embedded field is not fully visible; review it manually".into(),
        ));
    }
    let (left, top, right, bottom) = if radio {
        let [left, top, right, bottom] = crate::radio_context_bounds(
            [left, top, right, bottom],
            [0.0, 0.0, point.child_width, point.child_height],
        )?;
        (left, top, right, bottom)
    } else if context && file_context {
        // File progress/errors can be below the chooser. Share the main-page
        // file context budget, clipped to this exact child. Other crops stay small.
        let start = context_left_edge(left, right, 0.0, point.child_width);
        let width = context_capture_width(start, right, point.child_width, true);
        if start + width < right {
            return Err(DriverError(
                "Embedded field exceeds the capture width".into(),
            ));
        }
        let (top, height) = context_vertical_bounds(top, bottom, 0.0, point.child_height, true);
        (start, top, start + width, top + height)
    } else if context {
        (
            (left - FIELD_CONTEXT_LEFT_PADDING).max(0.0),
            (top - 24.0).max(0.0),
            (right + 18.0).min(point.child_width),
            (bottom + 18.0).min(point.child_height),
        )
    } else {
        (left, top, right, bottom)
    };
    let (dx, dy) = (
        point.x - x + point.child_origin[0],
        point.y - y + point.child_origin[1],
    );
    let (left, top, right, bottom) = (left + dx, top + dy, right + dx, bottom + dy);
    Ok([left, top, right, top, right, bottom, left, bottom])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn prior_transport_creation_count_does_not_clear_an_active_connection() {
        let mut report = json!({
            "unreplayed_transports":1,
            "transport_lifetimes":{
                "status":"observed","scope":"managed_page_and_frame_sessions",
                "monitored_sessions":1,"started":1,"closed":0,"active":1,
                "lost":0,"omitted":0,"unmatched":0,"subscription_interrupted":false
            }
        });
        assert!(!CdpDriver::replay_transport_observation_is_clear(&report));
        report["transport_lifetimes"]["closed"] = json!(1);
        report["transport_lifetimes"]["active"] = json!(0);
        assert!(CdpDriver::replay_transport_observation_is_clear(&report));
        report["transport_lifetimes"]["subscription_interrupted"] = json!(true);
        assert!(!CdpDriver::replay_transport_observation_is_clear(&report));
    }
    use waypoint_applications::form_mapping::FormSchema;
    #[cfg(windows)]
    #[test]
    #[ignore = "explicit contained engine; grouped detail pixels and refusal cases"]
    fn native_grouped_control_detail_spans_columns() {
        use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
        let (template, folder, python) =
            crate::capture_session::qualification::qualification_config();
        let entry = "https://fixture.invalid/grouped-detail";
        for (name, style, allowed) in [
            ("two-columns", "", true),
            (
                "distant-label",
                "#direct{position:absolute;left:36px}",
                false,
            ),
            (
                "clipped-caption",
                "legend{width:32px;overflow:hidden;white-space:nowrap}",
                false,
            ),
        ] {
            let html = format!(
                r#"<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,">
                <style>body{{margin:24px;font:18px Arial}}fieldset{{width:980px}}
                .columns{{display:grid;grid-template-columns:1fr 1fr;gap:16px}}
                label{{display:block}}select{{width:100%;font:inherit}}{style}</style>
                <form><fieldset><legend>Residential address</legend><div class="columns">
                <div><label for="country">Country</label><select id="country"><option>Canada</option></select></div>
                <div><label id="direct" for="province">Province</label>
                <select id="province"><option>Select a province</option></select></div>
                </div></fieldset></form>"#
            );
            let wire = format!(
                "HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}",
                html.len()
            );
            let response = waypoint_net::read_asset_response(
                &mut std::io::Cursor::new(wire.into_bytes()),
                "GET",
                1024 * 1024,
            )
            .unwrap();
            let mut builder =
                crate::rehearsal_capture::SnapshotBuilder::start(&folder.join(name), entry)
                    .unwrap();
            builder.add(entry, response).unwrap();
            let snapshot = builder.finish().unwrap();
            let mut config = template.clone();
            config.schema = 2;
            config.content_root = snapshot.root;
            config.content_files = snapshot.files;
            config.entry = snapshot.entry;
            config.replay_manifest = Some(snapshot.manifest);
            let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
            let result = (|| {
                let before = driver.open(entry)?;
                let captured = driver.screenshot_field_detail_with_labels("#province", false);
                let unchanged = driver.inspect_current()? == before;
                Ok::<_, DriverError>((captured, unchanged))
            })();
            driver.execute(&BrowserCommand::Close).unwrap();
            assert!(ready.appcontainer && ready.capabilities == 0);
            let (captured, unchanged) = result.unwrap();
            assert!(unchanged, "{name} changed the inspected form");
            if allowed {
                let (image, bounds) = captured.unwrap();
                let bounds = bounds.unwrap();
                let width = bounds.bounds[2] - bounds.bounds[0];
                assert!(
                    width > crate::STANDARD_FIELD_CAPTURE_WIDTH
                        && width <= crate::MAX_FIELD_CAPTURE_WIDTH
                );
                assert!(bounds.label_focus.is_some() && bounds.section_focus.len() == 1);
                assert!(!image.is_empty());
            } else {
                assert!(
                    captured.is_err(),
                    "{name} supplied incomplete visual evidence"
                );
            }
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit contained engine; native file-label detail images and refusal matrix"]
    fn native_label_detail_file_context_bounds_and_refusals() {
        use waypoint_applications::driver::BrowserDriver;
        let (template, folder, python) =
            crate::capture_session::qualification::qualification_config();
        let mut cases = Vec::new();
        for (name, markup, css, allowed) in [
            ("wide", "<label for=upload>Upload your resume</label><input id=upload type=file>", "", true),
            ("wrapped", "<label>Upload your resume<input id=upload type=file></label>", "", true),
            ("referenced", "<div id=caption>Upload your resume</div><input id=upload type=file aria-labelledby=caption>", "", true),
            ("grouped", "<h1>Application</h1><fieldset><legend>Documents</legend><label for=upload>Resume</label><input id=upload type=file></fieldset>", "", true),
            ("wide-grouped", "<h1>Attachments</h1><fieldset><legend>Attachments</legend><label for=upload>Professional license</label><input id=upload type=file></fieldset><label>Referrer<input type=email></label>", "#upload{width:820px}", true),
            ("wide-rtl", "<fieldset dir=rtl><legend>المرفقات</legend><label for=upload>الشهادة</label><input id=upload type=file></fieldset>", "#upload{width:820px}", true),
            ("nested", "<fieldset><legend>Application</legend><fieldset><legend>Documents</legend><label for=upload>Resume</label><input id=upload type=file></fieldset></fieldset>", "", true),
            ("aria-external", "<h2 id=heading>Qualifications</h2><div role=group aria-labelledby=heading><label for=upload>Resume</label><input id=upload type=file></div>", "", true),
            ("aria-nested", "<fieldset><legend>Application</legend><h2><span id=first>Supporting</span> <span id=second>documents</span></h2><div role=group aria-labelledby='first second'><label for=upload>Resume</label><input id=upload type=file></div></fieldset>", "", true),
            ("aria-name-only", "<div role=group aria-label=Documents><label for=upload>Resume</label><input id=upload type=file></div>", "", true),
            ("aria-reused-label", "<div role=group aria-labelledby=heading><h2 id=heading>Resume</h2><input id=upload type=file aria-labelledby=heading></div>", "", true),
            ("aria-hidden", "<h2 id=heading>Qualifications</h2><div role=group aria-labelledby=heading><label for=upload>Resume</label><input id=upload type=file></div>", "h2{visibility:hidden}", false),
            ("aria-duplicate-id", "<h2 id=heading>Qualifications</h2><div id=heading>References</div><div role=group aria-labelledby=heading><label for=upload>Resume</label><input id=upload type=file></div>", "", false),
            ("group-label", "<fieldset><legend id=caption>Resume</legend><input id=upload type=file aria-labelledby=caption></fieldset>", "", true),
            ("multiline", "<label for=upload>Professional registration certificate with additional details</label><input id=upload type=file>", "label{width:190px}", true),
            ("unicode", "<label for=upload><span>Curriculum vitæ</span> — <span>Pièces jointes</span></label><input id=upload type=file>", "", true),
            ("hidden", "<label for=upload>Upload your resume</label><input id=upload type=file>", "label{visibility:hidden}", false),
            ("clipped", "<div class=clip><label for=upload>Upload your resume</label></div><input id=upload type=file>", ".clip{width:30px;overflow:hidden}", false),
            ("distant", "<label for=upload>Upload your resume</label><input id=upload type=file>", "label{margin-left:800px}", false),
            ("wide-distant", "<label for=upload>Supporting document</label><input id=upload type=file>", "#upload{width:820px}label[for=upload]{margin-left:810px}", false),
            ("generated", "<label for=upload>Upload your resume</label><input id=upload type=file>", "label::before{content:'Hidden from text ranges: '}", false),
            ("hidden-child", "<label for=upload>Resume <span>qualification</span></label><input id=upload type=file>", "span{opacity:0}", false),
            ("duplicate-ref", "<div id=caption>Upload your resume</div><input id=upload type=file aria-labelledby='caption caption'>", "", false),
            ("wrong-type", "<label for=upload>Upload your resume</label><input id=upload type=text>", "", false),
        ] {
            let entry = "https://fixture.invalid/file-label-context";
            let html = format!("<!doctype html><meta charset=utf-8><link rel=icon href=data:,><style>body{{font:18px Arial;margin:24px}}label,#caption{{display:block;margin:12px 0 4px}}input{{font:18px Arial;width:340px;padding:8px}}{css}</style><label for=neighbor>Country</label><select id=neighbor><option>Choose</option></select>{markup}");
            let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}", html.len());
            let response = waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire.into_bytes()), "GET", 1024*1024).unwrap();
            let mut builder = crate::rehearsal_capture::SnapshotBuilder::start(&folder.join(format!("file-{name}")), entry).unwrap();
            builder.add(entry,response).unwrap();let snapshot=builder.finish().unwrap();
            let mut config=template.clone();config.schema=2;config.content_root=snapshot.root;config.content_files=snapshot.files;config.entry=snapshot.entry;config.replay_manifest=Some(snapshot.manifest);
            let (mut driver,ready)=CdpDriver::launch_rehearsal(&python,config).unwrap();
            assert!(ready.appcontainer && ready.capabilities==0);
            let result=(|| -> Result<Value,DriverError> {
                let before=driver.open(entry)?;
                let original=driver.screenshot_field_feedback("#upload")?;
                let detail=driver.recorded_detail_context("#upload",crate::RecordedFieldKind::File);
                if driver.inspect_current()? != before { return Err(DriverError("Read-only detail capture changed the form".into())); }
                let repeated=driver.screenshot_field_feedback("#upload")?;
                if original.get(..44) != repeated.get(..44) { return Err(DriverError("Primary context geometry changed".into())); }
                if allowed {
                    let image=detail.image.ok_or_else(||DriverError(format!("File detail missing: {:?}",detail.error)))?;
                    let focus=detail.focus.ok_or_else(||DriverError("File label association was not bound".into()))?;
                    let expected_sections = match name {
                        "grouped" | "wide-grouped" | "wide-rtl" | "aria-external" => 1,
                        "nested" | "aria-nested" => 2,
                        _ => 0,
                    };
                    if detail.section_focus.len() != expected_sections
                        || detail.section_focus.iter().any(|bounds| bounds[3] >= focus[1])
                        || detail.section_focus.windows(2).any(|pair| pair[0][1] >= pair[1][1])
                    {
                        return Err(DriverError(format!(
                            "File group captions were not scoped in order: expected {expected_sections}, observed {}",
                            detail.section_focus.len()
                        )));
                    }
                    let node=driver.node_id("#upload")?.ok_or_else(||DriverError("File input disappeared".into()))?;
                    let bounds=driver.field_label_context_bounds(&json!({"nodeId":node}),true)?.ok_or_else(||DriverError("File label context disappeared".into()))?.bounds;
                    let (width,height)=(bounds[2]-bounds[0],bounds[5]-bounds[1]);
                    let wide_control = matches!(name, "wide-grouped" | "wide-rtl");
                    let width_range = if wide_control { 820.0..=1600.0 } else { 340.0..=720.0 };
                    if !width_range.contains(&width) || !(40.0..=400.0).contains(&height) {
                        return Err(DriverError("File-only bounds exceed their complete context budget".into()));
                    }
                    if wide_control {
                        let quad = driver.node_capture_bounds(node)?;
                        let left = bounds[0] + focus[0] * width;
                        let right = bounds[0] + focus[2] * width;
                        if detail.label_focus.is_none()
                            || (left - quad[0]).abs() > 1.0
                            || (right - quad[2]).abs() > 1.0
                        {
                            return Err(DriverError("Wide file detail lost the native control or its caption".into()));
                        }
                    }
                    crate::rehearsal_capture::write_new(&folder,&format!("file-{name}.base64.private.txt"),image.as_bytes()).map_err(DriverError)?;
                    if name == "wide" {
                        let label = driver.node_id("label[for=upload]")?
                            .ok_or_else(|| DriverError("Wide fixture label disappeared".into()))?;
                        let model = driver.cdp.call("DOM.getBoxModel", json!({"nodeId":label})).map_err(derr)?;
                        if model.pointer("/model/width").and_then(Value::as_f64).is_none_or(|width| width <= 704.0) {
                            return Err(DriverError("Wide fixture label does not exceed the element-box budget".into()));
                        }
                    }
                    Ok(json!({"width":width,"height":height,"associated":true,"focus":focus,"section_focus":detail.section_focus,"image_sha256":waypoint_domain::sha256_hex(image.as_bytes())}))
                } else if detail.image.is_none() && detail.error.is_some() && detail.focus.is_none() {
                    Ok(json!({"refused":true,"reason":detail.error}))
                } else {Err(DriverError("Incomplete/wrong-type file label context was accepted".into()))}
            })();
            let closed=driver.execute(&waypoint_applications::form_mapping::BrowserCommand::Close).is_ok();
            cases.push(json!({"case":name,"allowed":allowed,"result":result.as_ref().map_err(|error|error.to_string()),"closed":closed}));
            if result.is_err() || !closed {break;}
        }
        crate::rehearsal_capture::write_new(
            &folder,
            "file-label-context-cases.private.json",
            &serde_json::to_vec_pretty(&cases).unwrap(),
        )
        .unwrap();
        assert_eq!(cases.len(), 24);
        assert!(cases
            .iter()
            .all(|case| case["closed"] == true && case["result"].get("Ok").is_some()));
    }

    #[test]
    fn file_group_labels_require_explicit_unique_native_file_context() {
        let field: FormField = serde_json::from_value(json!({
            "selector":"#document","label":"Supporting material — Choose file","field_type":"file",
            "required":false,"sensitive":false,"context":{"sections":[{"id":"native-group","label":"Supporting material","inferred":false}]}
        })).unwrap();
        let original = LiveForm::from_inspection(
            FormSchema {
                origin: "https://example.org".into(),
                fields: vec![field],
                multi_step: false,
                steps: 1,
            },
            vec![],
            vec![],
        );
        let label = |form: &LiveForm| unique_file_group_label(form, &form.schema.fields[0]);
        assert_eq!(label(&original).as_deref(), Some("Supporting material"));
        let mut changed = original.clone();
        changed.schema.fields[0].context.sections[0].inferred = true;
        assert_eq!(label(&changed), None);
        changed = original.clone();
        changed.schema.fields[0].context.sections[0].id.clear();
        assert_eq!(label(&changed), None);
        changed = original.clone();
        changed.schema.fields[0].label = "Other — Choose file".into();
        assert_eq!(label(&changed), None);
        changed = original.clone();
        changed.schema.fields[0].field_type =
            waypoint_applications::form_mapping::FormFieldType::Text;
        assert_eq!(label(&changed), None);
        changed = original.clone();
        changed.schema.fields[0].context.sections.clear();
        assert_eq!(label(&changed), None);
        let mut second = original.schema.fields[0].clone();
        second.selector = "#second".into();
        changed = original.clone();
        changed.schema.fields.push(second.clone());
        assert_eq!(label(&changed), None, "two files in the same group");
        second.context.sections[0].id = "another-native-group".into();
        changed = original.clone();
        changed.schema.fields.push(second.clone());
        assert_eq!(
            label(&changed),
            None,
            "same visible group names remain ambiguous"
        );
        second.context.sections[0].label = "Other documents".into();
        second.label = "Other documents — Choose file".into();
        changed = original.clone();
        changed.schema.fields.push(second);
        assert_eq!(label(&changed).as_deref(), Some("Supporting material"));
    }

    #[test]
    fn paired_text_needs_two_explicit_and_distinct_native_owners() {
        let field = |id: &str, owner: &str| -> FormField {
            serde_json::from_value(json!({
                "selector":format!("#{id}"),"label":format!("{owner} — Πόλη"),"field_type":"text",
                "required":true,"sensitive":false,"context":{"sections":[{"id":id,"label":owner,"inferred":false}]}
            })).unwrap()
        };
        let first = field("one", "Κατοικία");
        let second = field("two", "Εργασία");
        let check = |fields: &[FormField]| {
            paired_text_label(fields, "#two", &second.label, &["Εργασία".to_owned()])
        };
        assert!(check(&[first.clone(), second.clone()]));
        assert!(!check(std::slice::from_ref(&second)));
        assert!(!check(&[
            first.clone(),
            second.clone(),
            field("third", "Άλλη")
        ]));
        assert!(!check(&[field("one", "Εργασία"), second.clone()]));
        for variant in 0..5 {
            let mut other = first.clone();
            match variant {
                0 => other.context.sections[0].inferred = true,
                1 => other.context.sections[0].id = "two".into(),
                2 => other.sensitive = true,
                3 => other.context.sections.clear(),
                _ => other.selector = "#two".into(),
            }
            assert!(!check(&[other, second.clone()]));
        }
    }

    #[test]
    fn required_marker_evidence_needs_unique_inspected_required_field() {
        let field: FormField = serde_json::from_value(json!({"selector":"#name","label":"Name","field_type":"text","required":true,"sensitive":false})).unwrap();
        let mut form = LiveForm::from_inspection(
            FormSchema {
                origin: "https://example.org".into(),
                fields: vec![field.clone()],
                multi_step: false,
                steps: 1,
            },
            vec![],
            vec![],
        );
        assert!(required_marker_unambiguous(&form, &field));
        let mut optional = field.clone();
        optional.required = false;
        assert!(!required_marker_unambiguous(&form, &optional));
        for label in ["Name", "NAME *", "Name*"] {
            let mut duplicate = field.clone();
            duplicate.selector = "#other".into();
            duplicate.label = label.into();
            form.schema.fields.push(duplicate);
            assert!(!required_marker_unambiguous(&form, &field));
            form.schema.fields.pop();
        }
        let mut literal = field.clone();
        literal.label = "Name*".into();
        assert!(!required_marker_unambiguous(&form, &literal));
    }

    #[test]
    fn recorded_forward_labels_leave_submit_and_ambiguous_phrases_for_review() {
        for label in [
            "Next",
            " Continue section ",
            "Next step →",
            "Étape suivante",
        ] {
            assert!(recorded_forward_label(label), "{label}");
        }
        for label in [
            "Continue to submit",
            "Continue with Google",
            "Next employer",
            "Save and send",
        ] {
            assert!(!recorded_forward_label(label), "{label}");
        }
    }

    fn point() -> CapturedPointerPoint {
        CapturedPointerPoint {
            session: "parent".into(),
            x: 330.0,
            y: 420.0,
            width: 1200.0,
            height: 800.0,
            #[cfg(windows)]
            inline: None,
            child_origin: [0.0, 0.0],
            child_width: 300.0,
            child_height: 100.0,
        }
    }

    #[test]
    fn field_context_is_clipped_to_the_bound_child_viewport() {
        let quad = [20.0, 10.0, 140.0, 10.0, 140.0, 30.0, 20.0, 30.0];
        assert_eq!(
            recorded_field_crop(quad, &point(), 80.0, 20.0, true, false, false).unwrap(),
            [250.0, 400.0, 408.0, 400.0, 408.0, 448.0, 250.0, 448.0]
        );
        assert_eq!(
            recorded_field_crop(quad, &point(), 80.0, 20.0, false, false, false).unwrap(),
            [270.0, 410.0, 390.0, 410.0, 390.0, 430.0, 270.0, 430.0]
        );
        assert_eq!(
            recorded_field_crop(quad, &point(), 80.0, 20.0, true, false, true).unwrap(),
            [250.0, 400.0, 550.0, 400.0, 550.0, 500.0, 250.0, 500.0]
        );
    }

    #[test]
    fn partially_visible_or_empty_child_control_never_becomes_a_complete_capture() {
        for quad in [
            [-1.0, 10.0, 10.0, 10.0, 10.0, 20.0, -1.0, 20.0],
            [20.0, 90.0, 30.0, 90.0, 30.0, 101.0, 20.0, 101.0],
            [20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0, 20.0],
        ] {
            assert!(recorded_field_crop(quad, &point(), 80.0, 20.0, true, false, false).is_err());
        }
    }
}

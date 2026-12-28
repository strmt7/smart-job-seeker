//! Resolve static and live field-label evidence under the inspection's existing budgets.
#[cfg(windows)]
use super::BrowserOwner;
use super::{CdpDriver, Control, RenderedFormLabel};
#[cfg(windows)]
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// The advisory field label and the evidence needed by later field mapping.
pub(super) struct FieldLabelContext {
    pub(super) label: String,
    pub(super) has_usable_label: bool,
    pub(super) has_label_candidate: bool,
    pub(super) has_placeholder: bool,
    pub(super) label_unverified: bool,
    pub(super) visible_label_required_marker: bool,
    pub(super) unassociated_textarea: bool,
}

/// Borrows the inspection's label inventory and owns its common native-label budget.
pub(super) struct FieldLabelResolver<'a> {
    pub(super) referenced: &'a HashMap<String, Option<String>>,
    pub(super) labels: &'a HashMap<String, String>,
    pub(super) wrapping_labels: &'a HashMap<u64, String>,
    pub(super) duplicate_labels: &'a HashSet<String>,
    pub(super) label_nodes: &'a HashMap<String, u64>,
    pub(super) wrapping_label_nodes: &'a HashMap<u64, u64>,
    pub(super) css_paths: &'a HashMap<u64, String>,
    pub(super) rendered: HashMap<u64, RenderedFormLabel>,
}

impl FieldLabelResolver<'_> {
    /// Read native associations once per fresh inventory. The key is the
    /// control, since a wrapping label can contain multiple controls.
    pub(super) fn inspect_labels(
        &mut self,
        driver: &mut CdpDriver,
        controls: &[Control],
        owned_rehearsal: bool,
    ) -> Result<(), super::DriverError> {
        let requested = controls
            .iter()
            .filter_map(|control| {
                if control.attrs.contains_key("aria-labelledby")
                    || control
                        .attrs
                        .get("aria-label")
                        .is_some_and(|s| !s.trim().is_empty())
                {
                    return None;
                }
                let id = control
                    .attrs
                    .get("id")
                    .map(String::as_str)
                    .unwrap_or_default();
                let label = if self.labels.contains_key(id) {
                    self.label_nodes.get(id)
                } else {
                    self.wrapping_label_nodes.get(&control.node_id)
                }?;
                Some((
                    control.node_id,
                    *label,
                    self.css_paths.get(&control.node_id)?.as_str(),
                ))
            })
            .collect::<Vec<_>>();
        let size = if owned_rehearsal {
            super::rendered_observations::CHUNK
        } else {
            1
        };
        let started = std::time::Instant::now();
        for group in requested.chunks(size) {
            if started.elapsed() >= std::time::Duration::from_secs(8) {
                break;
            }
            let nodes = group.iter().map(|(_, node, _)| *node).collect::<Vec<_>>();
            let paths = group.iter().map(|(_, _, path)| *path).collect::<Vec<_>>();
            let rows = driver.with_review_timeout(|driver| {
                driver.read_rendered_nodes(&nodes, false, Some(&paths))
            })?;
            for ((control, ..), row) in group.iter().zip(rows) {
                if let Some(label) = CdpDriver::parse_rendered_label(&row) {
                    self.rendered.insert(*control, label);
                }
            }
        }
        Ok(())
    }

    /// Resolves one field label, retaining review walls and using the caller's
    /// shared question budget; an unverified label remains advisory evidence.
    pub(super) fn resolve(
        &mut self,
        driver: &mut CdpDriver,
        control: &Control,
        unassociated_question_count: &mut usize,
        walls: &mut Vec<String>,
    ) -> FieldLabelContext {
        let id = control.attrs.get("id").cloned().unwrap_or_default();
        let referenced_label = control.attrs.get("aria-labelledby").map(|ids| {
            if ids.len() > 512 {
                return None;
            }
            let ids: Vec<_> = ids.split_whitespace().collect();
            if ids.is_empty() || ids.len() > 16 {
                return None;
            }
            let parts: Option<Vec<_>> = ids
                .iter()
                .map(|id| self.referenced.get(*id).and_then(Option::as_ref))
                .collect();
            parts.map(|parts| {
                parts
                    .into_iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        });
        if referenced_label
            .as_ref()
            .is_some_and(|value| value.as_ref().is_none_or(|text| text.trim().is_empty()))
        {
            walls.push("a field has an unresolved or ambiguous accessible label".into());
        }
        let mut has_label_candidate =
            self.labels.contains_key(&id) || self.wrapping_labels.contains_key(&control.node_id);
        let placeholder = control.attrs.get("placeholder");
        let has_placeholder = placeholder.is_some_and(|value| !value.trim().is_empty());
        let fallback = || {
            placeholder
                .cloned()
                .or_else(|| control.attrs.get("name").cloned())
                .or_else(|| (!id.is_empty()).then(|| id.clone()))
                .unwrap_or_else(|| "unlabelled field".into())
        };
        let mut has_usable_label = referenced_label
            .as_ref()
            .and_then(Option::as_deref)
            .is_some_and(|value| !value.trim().is_empty())
            || control
                .attrs
                .get("aria-label")
                .is_some_and(|value| !value.trim().is_empty())
            || self
                .labels
                .get(&id)
                .is_some_and(|value| !value.trim().is_empty())
            || self
                .wrapping_labels
                .get(&control.node_id)
                .is_some_and(|value| !value.trim().is_empty())
            || has_placeholder;
        let mut label = referenced_label
            .flatten()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                control
                    .attrs
                    .get("aria-label")
                    .filter(|value| !value.trim().is_empty())
                    .cloned()
            })
            .or_else(|| self.labels.get(&id).cloned())
            .or_else(|| self.wrapping_labels.get(&control.node_id).cloned())
            .unwrap_or_else(&fallback);
        let mut label_unverified = false;
        let mut visible_label_required_marker = false;
        if !control.attrs.contains_key("aria-labelledby")
            && control
                .attrs
                .get("aria-label")
                .is_none_or(|value| value.trim().is_empty())
        {
            if has_label_candidate {
                match self.rendered.remove(&control.node_id) {
                    Some(RenderedFormLabel::Associated(Some(rendered))) => {
                        visible_label_required_marker = rendered.trim_end().ends_with('*');
                        label = rendered;
                    }
                    Some(RenderedFormLabel::Unbound) => {
                        has_label_candidate = false;
                        has_usable_label = has_placeholder;
                        label = fallback();
                    }
                    Some(RenderedFormLabel::Associated(None)) | None => label_unverified = true,
                }
            }
            if has_label_candidate
                && (self.duplicate_labels.contains(&id)
                    || self
                        .label_nodes
                        .get(&id)
                        .zip(self.wrapping_label_nodes.get(&control.node_id))
                        .is_some_and(|(first, second)| first != second))
            {
                label_unverified = true;
            }
        }
        if label_unverified {
            label = format!("Unverified label (review): {label}");
        }
        #[cfg(windows)]
        if matches!(driver.browser, BrowserOwner::Rehearsal(_))
            && control.tag == "select"
            && !has_usable_label
            && !label_unverified
            && *unassociated_question_count < 16
        {
            *unassociated_question_count += 1;
            if let Ok(context) = driver.with_review_timeout(|driver| {
                driver.field_label_context(&json!({"nodeId":control.node_id}), false, "caption")
            }) {
                if let Some(caption) = context
                    .as_str()
                    .filter(|text| !text.is_empty() && text.len() <= 500)
                {
                    visible_label_required_marker = caption.trim_end().ends_with('*');
                    label = caption.to_owned();
                }
            }
        }
        let unassociated_textarea = control.tag == "textarea" && !has_usable_label;
        if unassociated_textarea && *unassociated_question_count < 16 {
            *unassociated_question_count += 1;
            if let Ok(Some(context)) = driver.with_review_timeout(|driver| {
                driver.rendered_unassociated_question(control.node_id, false)
            }) {
                label = format!("Possible question (review): {context}");
            }
        }
        if unassociated_textarea && label.trim().is_empty() {
            label = control
                .attrs
                .get("name")
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| "unlabelled field".into());
        }
        FieldLabelContext {
            label,
            has_usable_label,
            has_label_candidate,
            has_placeholder,
            label_unverified,
            visible_label_required_marker,
            unassociated_textarea,
        }
    }
}

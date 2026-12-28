//! Native rendered control verification before final field mapping.
use super::{
    add_hidden_selectors,
    form_tree_scan::{self, GroupContext, RadioContainer},
    possible_next_label, read_document_references, CdpDriver, Control, ControlVisibility,
    DriverError, NativeRadioScope, CLOSED_SHADOW_FORM_REVIEW, FORM_CONTROL_INSPECTION_LIMIT,
    SHADOW_FORM_REVIEW,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use waypoint_applications::driver::CompletionReview;

/// Retained structural evidence plus the rendered control observations.
/// The caller still resolves field names, section context and final schema.
pub(super) struct RenderedFormInventory {
    pub(super) datalists: HashMap<String, Vec<String>>,
    pub(super) controls: Vec<Control>,
    pub(super) recorded_radios: HashSet<u64>,
    pub(super) recorded_comboboxes: HashSet<u64>,
    pub(super) hidden_selectors: HashSet<String>,
    pub(super) hidden_required_nodes: Vec<u64>,
    pub(super) possible_choice_nodes: HashSet<u64>,
    pub(super) labels: HashMap<String, String>,
    pub(super) duplicate_labels: HashSet<String>,
    pub(super) wrapping_labels: HashMap<u64, String>,
    pub(super) label_nodes: HashMap<String, u64>,
    pub(super) wrapping_label_nodes: HashMap<u64, u64>,
    pub(super) radio_containers: HashMap<u64, RadioContainer>,
    pub(super) radio_group_required: HashMap<u64, bool>,
    pub(super) field_containers: HashMap<u64, Vec<GroupContext>>,
    pub(super) group_scan_incomplete: bool,
    pub(super) wall_flags: Vec<String>,
    pub(super) reviews: Vec<CompletionReview>,
    pub(super) text: String,
    pub(super) possible_next_step: bool,
    pub(super) has_step_context: bool,
    pub(super) css_paths: HashMap<u64, String>,
    pub(super) form_indices: HashMap<u64, usize>,
    pub(super) radio_scopes: HashMap<u64, NativeRadioScope>,
    pub(super) pending_frames: bool,
}

impl CdpDriver {
    /// Resolves the bounded navigation references and checks native visibility
    /// and selectors for the supplied document, returning the retained inventory.
    /// The original per-call timeout is restored on success or error.
    /// # Errors
    /// Rejects missing stable section identity, exceeded inspection budgets or
    /// native observation failures that require manual review.
    pub(super) fn read_rendered_form_inventory(
        &mut self,
        root: &Value,
        owned_rehearsal: bool,
    ) -> Result<RenderedFormInventory, DriverError> {
        let form_tree_scan::FormTreeScan {
            datalists,
            mut controls,
            hidden_required,
            has_inactive_container_candidate,
            recorded_radios,
            recorded_comboboxes,
            mut hidden_selectors,
            possible_choice_nodes,
            labels,
            duplicate_labels,
            wrapping_labels,
            label_nodes,
            wrapping_label_nodes,
            radio_containers,
            radio_group_required,
            field_containers,
            missing_section_identity,
            group_scan_incomplete,
            radio_requirement_scan_incomplete,
            mut wall_flags,
            mut reviews,
            mut custom_nodes,
            mut next_nodes,
            next_references,
            frame_nodes,
            shadow_nodes,
            text,
            mut possible_next_step,
            has_step_context,
        } = form_tree_scan::scan(root, owned_rehearsal);
        let mut form_indices = HashMap::new();
        let mut radio_scopes: HashMap<u64, NativeRadioScope> = HashMap::new();
        let mut pending_frames = false;
        let custom_label = form_tree_scan::custom_label;

        if missing_section_identity {
            return Err(DriverError(
                "A form section has no stable identity; inspect again or review manually".into(),
            ));
        }

        // A partial requirement map can make a required choice appear optional.
        // Unlike advisory section text, it must not enter a reviewable schema.
        if radio_requirement_scan_incomplete {
            return Err(DriverError(
                "Radio group requirements exceeded the inspection budget; review the form manually"
                    .into(),
            ));
        }

        // Accessible names may be provided by nodes elsewhere in the page.
        // Resolve only bounded, unambiguous references; unresolved names need
        // review rather than silently dropping a possible navigation control.
        if next_references.len().saturating_add(custom_nodes.len()) > FORM_CONTROL_INSPECTION_LIMIT
        {
            return Err(DriverError(
                "Form has too many controls for one inspection; manual review is needed".into(),
            ));
        }
        let mut wanted_next = std::collections::HashSet::new();
        for (_, ids) in &next_references {
            for id in ids.split_whitespace().take(16) {
                wanted_next.insert(id.to_owned());
            }
        }
        // A recorded choice can fall back to manual review after its rendered
        // list is inspected. Resolve its name in this same bounded document pass.
        let choice_names = controls
            .iter()
            .filter(|control| recorded_comboboxes.contains(&control.node_id))
            .take(FORM_CONTROL_INSPECTION_LIMIT)
            .filter_map(|control| control.attrs.get("aria-labelledby"));
        for ids in custom_nodes
            .iter()
            .filter_map(|(_, _, refs, _)| refs.as_ref())
            .chain(choice_names)
            .filter(|ids| ids.len() <= 512)
        {
            for id in ids.split_whitespace().take(16) {
                wanted_next.insert(id.to_owned());
            }
        }
        let next_labels = read_document_references(root, &wanted_next, None).names;
        for (node, ids) in next_references {
            let parts: Option<Vec<_>> = if ids.split_whitespace().count() > 16 {
                None
            } else {
                ids.split_whitespace()
                    .map(|id| next_labels.get(id).and_then(Option::as_ref))
                    .collect()
            };
            match parts {
                Some(parts)
                    if possible_next_label(
                        &parts
                            .iter()
                            .map(|part| part.as_str())
                            .collect::<Vec<_>>()
                            .join(" "),
                    ) =>
                {
                    next_nodes.push(node)
                }
                None => wall_flags.push(
                    "a button has an unresolved accessible name; manual review is needed".into(),
                ),
                _ => {}
            }
        }

        // Determine rendered visibility and a unique structural selector from
        // the live page. Bound both the count and the total inspection time.
        controls.retain(|control| {
            let ignored = !recorded_comboboxes.contains(&control.node_id)
                && control.attrs.get("type").is_some_and(|kind| {
                    matches!(
                        kind.to_ascii_lowercase().as_str(),
                        "hidden" | "submit" | "button" | "reset" | "image"
                    )
                });
            if ignored {
                add_hidden_selectors(&mut hidden_selectors, control);
            }
            !ignored
        });
        if controls
            .len()
            .saturating_add(hidden_required.len())
            .saturating_add(custom_nodes.len())
            .saturating_add(next_nodes.len())
            .saturating_add(frame_nodes.len())
            .saturating_add(shadow_nodes.len())
            > FORM_CONTROL_INSPECTION_LIMIT
        {
            return Err(DriverError(
                "Form has too many controls for one inspection; manual review is needed".into(),
            ));
        }
        let mut hidden_required_nodes = Vec::new();
        let mut css_paths = HashMap::new();
        let start = Instant::now();
        let previous_timeout = self.cdp.timeout;
        self.cdp.timeout = Duration::from_secs(1);
        let allow_recorded_choices = (!recorded_radios.is_empty()
            || !recorded_comboboxes.is_empty())
            && self.require_recorded_frames().is_ok();
        let checked = (|| -> Result<Vec<Control>, DriverError> {
            let mut visible = Vec::new();
            for (node, backend) in hidden_required {
                if start.elapsed() > Duration::from_secs(8) {
                    return Err(DriverError("Form visibility inspection exceeded its time budget; manual review is needed".into()));
                }
                let observation =
                    self.inspect_control_visibility(node, has_inactive_container_candidate);
                if !observation.is_ok_and(|state| {
                    state.inactive_form
                        || (state.native_disabled && !state.visible && !state.needs_review)
                }) {
                    hidden_required_nodes.extend(backend.filter(|id| *id != 0));
                    reviews.push(
                        waypoint_applications::driver::CompletionReview::HiddenRequiredControl,
                    );
                }
            }
            // Custom choice discovery can interact with the page. Only group
            // passive observations from the same owned document inspection.
            let size = if owned_rehearsal && !allow_recorded_choices {
                super::rendered_observations::CHUNK
            } else {
                1
            };
            let mut controls = controls.into_iter();
            let mut pending = Vec::new().into_iter();
            while !controls.as_slice().is_empty() {
                if start.elapsed() > Duration::from_secs(8) {
                    return Err(DriverError("Form visibility inspection exceeded its time budget; manual review is needed".into()));
                }
                if pending.len() == 0 {
                    let nodes = controls
                        .as_slice()
                        .iter()
                        .take(size)
                        .map(|control| control.node_id)
                        .collect::<Vec<_>>();
                    pending = self
                        .read_rendered_nodes(&nodes, has_inactive_container_candidate, None)?
                        .into_iter();
                }
                let mut control = controls.next().expect("nonempty control inventory");
                let node = control.node_id;
                let backend = control.backend;
                let observation = Self::parse_control_visibility(
                    &pending
                        .next()
                        .ok_or_else(|| DriverError("Missing rendered control".into()))?,
                );
                let ControlVisibility {
                    visible: rendered,
                    path,
                    available,
                    form_index,
                    radio_scope,
                    native_disabled,
                    native_read_only,
                    needs_review,
                    dialog_obscured,
                    inactive_form,
                } = match observation {
                    Ok(result) => result,
                    Err(error)
                        if error.0
                            == "Field visibility is unavailable; manual review is needed" =>
                    {
                        wall_flags.push("an unavailable field needs manual review".into());
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                if !rendered && inactive_form {
                    add_hidden_selectors(&mut hidden_selectors, &control);
                    continue;
                }
                if recorded_radios.contains(&control.node_id) {
                    let group = if allow_recorded_choices
                        && rendered
                        && available
                        && !needs_review
                        && !dialog_obscured
                    {
                        self.custom_radio_group_at(control.node_id, &path)?
                            .into_custom()
                    } else {
                        None
                    };
                    if let Some(group) = group.as_ref().filter(|group| !group.incomplete) {
                        control.options = group
                            .options
                            .iter()
                            .filter(|option| !option.disabled)
                            .map(|option| option.label.clone())
                            .collect();
                    }
                    if control.options.is_empty() {
                        reviews.push(
                            waypoint_applications::driver::CompletionReview::CustomControl(
                                waypoint_applications::driver::CustomControlReview {
                                    label: group.map(|group| group.label),
                                    required: control.attrs.contains_key("required")
                                        || control.attrs.get("aria-required").is_some_and(
                                            |value| value.eq_ignore_ascii_case("true"),
                                        ),
                                },
                            ),
                        );
                        continue;
                    }
                }
                if recorded_comboboxes.contains(&node) {
                    let mut needs_options = false;
                    if allow_recorded_choices
                        && rendered
                        && available
                        && !needs_review
                        && !dialog_obscured
                    {
                        if let Ok(Some(choice)) = self.read_recorded_combobox(node) {
                            needs_options = choice.needs_options();
                            control.options = choice.labels();
                        }
                    }
                    if control.options.is_empty() && !needs_options {
                        let required = control
                            .attrs
                            .get("aria-required")
                            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
                        custom_nodes.push((
                            node,
                            custom_label(&control.attrs),
                            control.attrs.get("aria-labelledby").cloned(),
                            required,
                        ));
                        continue;
                    }
                }
                if rendered && available {
                    if let Some(index) = form_index {
                        form_indices.insert(control.node_id, index);
                    }
                    if let Some(scope) = radio_scope {
                        radio_scopes.insert(control.node_id, scope);
                    }
                    css_paths.insert(control.node_id, path);
                    visible.push(control);
                } else {
                    let required = control.attrs.contains_key("required")
                        || control
                            .attrs
                            .get("aria-required")
                            .is_some_and(|value| value.eq_ignore_ascii_case("true"));
                    if !rendered && required && !native_disabled {
                        hidden_required_nodes.extend(backend.filter(|id| *id != 0));
                        reviews.push(
                            waypoint_applications::driver::CompletionReview::HiddenRequiredControl,
                        );
                    }
                    if needs_review {
                        wall_flags.push("a custom control needs manual review".into());
                        wall_flags.push("a custom control needs manual review: A field may be obscured, clipped or transparent; check overlays and the visible browser".into());
                        if dialog_obscured {
                            wall_flags.push("a custom control needs manual review: A dialog covers a form field; resolve it in the visible browser, then inspect again".into());
                        }
                    }
                    // Proven optional native inactive controls are outside the
                    // edit inventory. Required controls and unresolved locks
                    // still need review before independently entering fields.
                    if rendered
                        && !available
                        && (required || !(native_disabled || native_read_only))
                    {
                        wall_flags.push(if required {
                            "a required field is disabled or read-only".into()
                        } else {
                            "an unavailable field needs manual review".into()
                        });
                    }
                    add_hidden_selectors(&mut hidden_selectors, &control);
                }
            }
            for (node, label, references, required) in custom_nodes {
                if start.elapsed() > Duration::from_secs(8) {
                    return Err(DriverError("Form visibility inspection exceeded its time budget; manual review is needed".into()));
                }
                if self.control_visibility_and_path(node)?.0 {
                    let label = if let Some(ids) = references {
                        let parts: Vec<_> = ids.split_whitespace().collect();
                        if ids.len() <= 512 && !parts.is_empty() && parts.len() <= 16 {
                            parts
                                .iter()
                                .map(|id| next_labels.get(*id).and_then(Option::as_ref))
                                .collect::<Option<Vec<_>>>()
                                .map(|parts| {
                                    parts
                                        .into_iter()
                                        .map(String::as_str)
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                })
                                .filter(|value| !value.is_empty() && value.len() <= 160)
                        } else {
                            None
                        }
                    } else {
                        label
                    };
                    reviews.push(
                        waypoint_applications::driver::CompletionReview::CustomControl(
                            waypoint_applications::driver::CustomControlReview { label, required },
                        ),
                    );
                }
            }
            for (node, closed_form) in shadow_nodes {
                if start.elapsed() > Duration::from_secs(8) {
                    return Err(DriverError("Form visibility inspection exceeded its time budget; manual review is needed".into()));
                }
                if self.control_visibility_and_path(node)?.0 {
                    wall_flags.push(SHADOW_FORM_REVIEW.into());
                    if closed_form {
                        wall_flags.push(CLOSED_SHADOW_FORM_REVIEW.into());
                    }
                }
            }
            for node in frame_nodes {
                if start.elapsed() > Duration::from_secs(8) {
                    return Err(DriverError("Form visibility inspection exceeded its time budget; manual review is needed".into()));
                }
                let (visible, _, _, needs_review, _) = self.control_visibility_and_path(node)?;
                // Clipping or transparency is not positive evidence of an
                // absent frame. Its uninspected content must retain review.
                if visible || needs_review {
                    let model = self.cdp.call("DOM.getBoxModel", json!({"nodeId":node}));
                    let empty = model.as_ref().ok().is_some_and(|value| {
                        value.pointer("/model/width").and_then(Value::as_f64) == Some(0.0)
                            || value.pointer("/model/height").and_then(Value::as_f64) == Some(0.0)
                    });
                    if !empty {
                        pending_frames = true;
                    }
                }
            }
            for node in next_nodes {
                if possible_next_step {
                    break;
                }
                if start.elapsed() > Duration::from_secs(8) {
                    return Err(DriverError("Form visibility inspection exceeded its time budget; manual review is needed".into()));
                }
                let (visible, _, _, needs_review, _) = self.control_visibility_and_path(node)?;
                // Clipped or transparent indicators cannot be confidently
                // dismissed as absent; leave the workflow for manual review.
                possible_next_step = visible || needs_review;
            }
            Ok(visible)
        })();
        self.cdp.timeout = previous_timeout;
        let controls = checked?;
        Ok(RenderedFormInventory {
            datalists,
            controls,
            recorded_radios,
            recorded_comboboxes,
            hidden_selectors,
            hidden_required_nodes,
            possible_choice_nodes,
            labels,
            duplicate_labels,
            wrapping_labels,
            label_nodes,
            wrapping_label_nodes,
            radio_containers,
            radio_group_required,
            field_containers,
            group_scan_incomplete,
            wall_flags,
            reviews,
            text,
            possible_next_step,
            has_step_context,
            css_paths,
            radio_scopes,
            form_indices,
            pending_frames,
        })
    }
}

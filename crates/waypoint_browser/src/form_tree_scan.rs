//! Structural evidence from the already supplied DOM tree; no native calls.
use super::{
    add_hidden_selectors, attributes, collect_text, document_has_form_controls,
    leading_empty_select_option, native_datalist_options, option_caption, options_of,
    possible_next_label, recorded_combobox, static_datalists, supported_editing_host, walk,
    walk_with_visibility, Control, SHADOW_FORM_REVIEW, UNINSPECTED_FRAME_REVIEW,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use waypoint_applications::driver::CompletionReview;

pub(super) type RadioContainer = (u64, String, Option<String>);
type CustomControl = (u64, Option<String>, Option<String>, bool);
pub(super) type GroupContext = (u64, String, Option<String>, Option<u64>, bool, bool);

/// The ordered static controls and advisory observations before live paint and
/// identity checks. These observations do not establish stable native fields.
pub(super) struct FormTreeScan {
    pub(super) datalists: HashMap<String, Vec<String>>,
    pub(super) controls: Vec<Control>,
    pub(super) hidden_required: Vec<(u64, Option<u64>)>,
    pub(super) has_inactive_container_candidate: bool,
    pub(super) recorded_radios: HashSet<u64>,
    pub(super) recorded_comboboxes: HashSet<u64>,
    pub(super) hidden_selectors: HashSet<String>,
    pub(super) possible_choice_nodes: HashSet<u64>,
    pub(super) labels: HashMap<String, String>,
    pub(super) duplicate_labels: HashSet<String>,
    pub(super) wrapping_labels: HashMap<u64, String>,
    pub(super) label_nodes: HashMap<String, u64>,
    pub(super) wrapping_label_nodes: HashMap<u64, u64>,
    pub(super) radio_containers: HashMap<u64, RadioContainer>,
    pub(super) radio_group_required: HashMap<u64, bool>,
    pub(super) field_containers: HashMap<u64, Vec<GroupContext>>,
    pub(super) missing_section_identity: bool,
    pub(super) group_scan_incomplete: bool,
    pub(super) radio_requirement_scan_incomplete: bool,
    pub(super) wall_flags: Vec<String>,
    pub(super) reviews: Vec<CompletionReview>,
    pub(super) custom_nodes: Vec<CustomControl>,
    pub(super) next_nodes: Vec<u64>,
    pub(super) next_references: Vec<(u64, String)>,
    pub(super) frame_nodes: Vec<u64>,
    pub(super) shadow_nodes: Vec<(u64, bool)>,
    pub(super) text: String,
    pub(super) possible_next_step: bool,
    pub(super) has_step_context: bool,
}

/// Returns the bounded custom aria-label observation from the given attributes.
pub(super) fn custom_label(attrs: &HashMap<String, String>) -> Option<String> {
    attrs
        .get("aria-label")
        .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|value| !value.is_empty() && value.len() <= 160)
}

/// Walks the supplied `root` in the original document order without a CDP
/// call. `owned_rehearsal` preserves the original mode-specific inventory.
/// Live visibility, native identity and unresolved-label checks remain with
/// the caller. No detected wall or manual-review rule is relaxed.
pub(super) fn scan(root: &Value, owned_rehearsal: bool) -> FormTreeScan {
    let datalists = static_datalists(root);
    let mut controls = vec![];
    let mut hidden_required = Vec::new();
    let mut has_inactive_container_candidate = false;
    let mut recorded_radios = HashSet::new();
    let mut recorded_comboboxes = HashSet::new();
    let mut hidden_selectors = std::collections::HashSet::new();
    let mut possible_choice_nodes = std::collections::HashSet::new();
    let mut labels: HashMap<String, String> = HashMap::new();
    let mut duplicate_labels = std::collections::HashSet::new();
    let mut wrapping_labels: HashMap<u64, String> = HashMap::new();
    let mut label_nodes: HashMap<String, u64> = HashMap::new();
    let mut wrapping_label_nodes: HashMap<u64, u64> = HashMap::new();
    let mut groups = super::form_group_scan::GroupScan::new();
    let mut wall_flags: Vec<String> = vec![];
    let mut reviews = Vec::new();
    let mut custom_nodes = Vec::new();
    let mut next_nodes = Vec::new();
    let mut next_references = Vec::new();
    let mut frame_nodes = Vec::new();
    let mut shadow_nodes = Vec::new();
    let mut text = String::new();
    let mut possible_next_step = false;
    let mut has_step_context = false;
    walk_with_visibility(root, false, false, &mut |node, in_control, hidden| {
        let tag = node
            .get("nodeName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        // Challenge elements remain page barriers. A script reference alone
        // is an unresolved completion dependency, not an interactive wall.
        let attrs = attributes(node);
        has_inactive_container_candidate |= (tag == "dialog" && !attrs.contains_key("open"))
            || attrs
                .get("role")
                .is_some_and(|role| role.eq_ignore_ascii_case("tabpanel"));
        if let Some(children) = node
            .get("children")
            .and_then(Value::as_array)
            .filter(|children| (3..=20).contains(&children.len()))
        {
            let mut editable = Vec::new();
            let mut has_hidden = false;
            let mut has_list_hint = false;
            for child in children {
                let tag = child
                    .get("nodeName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let attributes = attributes(child);
                if tag == "input" {
                    let kind = attributes
                        .get("type")
                        .map(String::as_str)
                        .unwrap_or("text")
                        .to_ascii_lowercase();
                    if kind == "hidden" {
                        has_hidden = true;
                    } else if matches!(kind.as_str(), "text" | "search" | "email" | "tel" | "url") {
                        if let Some(id) = child.get("nodeId").and_then(Value::as_u64) {
                            editable.push(id);
                        }
                    }
                } else {
                    let role = attributes
                        .get("role")
                        .map(|value| value.to_ascii_lowercase())
                        .unwrap_or_default();
                    let tokens = format!(
                        "{} {}",
                        attributes.get("class").map(String::as_str).unwrap_or(""),
                        attributes.get("id").map(String::as_str).unwrap_or("")
                    )
                    .to_ascii_lowercase();
                    has_list_hint |= matches!(role.as_str(), "listbox" | "option")
                        || tokens
                            .split(|ch: char| !ch.is_ascii_alphanumeric())
                            .any(|token| {
                                matches!(
                                    token,
                                    "dropdown"
                                        | "autocomplete"
                                        | "suggestion"
                                        | "suggestions"
                                        | "listbox"
                                )
                            });
                }
            }
            if has_hidden && has_list_hint && editable.len() == 1 {
                possible_choice_nodes.insert(editable[0]);
            }
        }
        if !hidden {
            if let Some(roots) = node.get("shadowRoots").and_then(Value::as_array) {
                let relevant: Vec<_> = roots
                    .iter()
                    .filter(|root| {
                        matches!(
                            root.get("shadowRootType").and_then(Value::as_str),
                            Some("open" | "closed")
                        )
                    })
                    .collect();
                if !relevant.is_empty() {
                    if let Some(id) = node.get("nodeId").and_then(Value::as_u64) {
                        let closed_form = relevant.iter().any(|root| {
                            root.get("shadowRootType").and_then(Value::as_str) == Some("closed")
                                && document_has_form_controls(root)
                        });
                        shadow_nodes.push((id, closed_form));
                    } else {
                        wall_flags.push(SHADOW_FORM_REVIEW.into());
                    }
                }
            }
        }
        if matches!(tag.as_str(), "iframe" | "frame") && !hidden {
            if let Some(id) = node.get("nodeId").and_then(Value::as_u64) {
                frame_nodes.push(id);
            } else {
                wall_flags.push(UNINSPECTED_FRAME_REVIEW.into());
            }
        }
        if !hidden && !has_step_context {
            let role = attrs.get("role").map(String::as_str).unwrap_or_default();
            has_step_context = attrs
                .get("aria-current")
                .is_some_and(|v| v.eq_ignore_ascii_case("step"))
                || (role.eq_ignore_ascii_case("tab")
                    && attrs
                        .get("aria-selected")
                        .is_some_and(|v| v.eq_ignore_ascii_case("true")))
                || ((tag == "form" || role.eq_ignore_ascii_case("form"))
                    && attrs.contains_key("aria-describedby"));
        }
        // An accessible current-step indicator is evidence of a staged
        // workflow independent of the language used by its buttons.
        if !hidden
            && attrs
                .get("aria-current")
                .is_some_and(|value| value.eq_ignore_ascii_case("step"))
        {
            if let Some(id) = node.get("nodeId").and_then(Value::as_u64) {
                next_nodes.push(id);
            } else {
                possible_next_step = true;
            }
        }
        // A visible forward control still identifies a staged form while
        // it waits for required inputs. Click admission checks enabled
        // state separately against the current page.
        if (tag == "button"
            || attrs
                .get("role")
                .is_some_and(|role| role.eq_ignore_ascii_case("button"))
            || (tag == "input"
                && attrs.get("type").is_some_and(|kind| {
                    matches!(kind.to_ascii_lowercase().as_str(), "button" | "submit")
                })))
            && !hidden
        {
            let mut caption = String::new();
            collect_text(node, false, &mut caption);
            let caption = attrs
                .get("aria-label")
                .or_else(|| attrs.get("value"))
                .map(String::as_str)
                .unwrap_or(&caption);
            let caption = caption
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            if let Some(ids) = attrs
                .get("aria-labelledby")
                .filter(|ids| !ids.is_empty() && ids.len() <= 512)
            {
                if let Some(id) = node.get("nodeId").and_then(Value::as_u64) {
                    next_references.push((id, ids.clone()));
                } else {
                    possible_next_step = true;
                }
            } else if possible_next_label(&caption) {
                if let Some(id) = node.get("nodeId").and_then(Value::as_u64) {
                    next_nodes.push(id);
                } else {
                    possible_next_step = true;
                }
            }
        }
        for key in ["class", "id", "name", "src", "title", "data-sitekey"] {
            if let Some(v) = attrs.get(key) {
                let lv = v.to_lowercase();
                if lv.contains("captcha")
                    || lv.contains("recaptcha")
                    || lv.contains("hcaptcha")
                    || lv.contains("cf-turnstile")
                    || lv.contains("challenges.cloudflare.com/turnstile")
                {
                    if tag == "script" {
                        reviews.push(waypoint_applications::driver::CompletionReview::ChallengeSupportReference);
                    } else {
                        wall_flags.push("captcha present".into());
                    }
                }
            }
        }
        if hidden && !matches!(tag.as_str(), "input" | "textarea" | "select") {
            return !matches!(tag.as_str(), "script" | "style" | "noscript" | "template");
        }
        let plain_editor = supported_editing_host(&tag, &attrs);
        let recorded_combobox =
            owned_rehearsal && recorded_combobox::select_only_combobox(&tag, &attrs);
        // Typing into an editable choice widget does not establish that a
        // site-side option was selected, even if the text is retained.
        let dynamic_choice = !recorded_combobox
            && !(tag == "input"
                && attrs
                    .get("type")
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("password")))
            && ((tag != "select"
                && attrs
                    .get("role")
                    .is_some_and(|role| role.eq_ignore_ascii_case("combobox")))
                || (tag == "input"
                    && attrs.contains_key("list")
                    && native_datalist_options(&attrs, &datalists).is_none())
                || (matches!(tag.as_str(), "input" | "textarea")
                    && attrs.get("aria-autocomplete").is_some_and(|value| {
                        matches!(
                            value.to_ascii_lowercase().as_str(),
                            "list" | "both" | "inline"
                        )
                    })));
        let required_custom = attrs.contains_key("required")
            || attrs
                .get("aria-required")
                .is_some_and(|value| value.eq_ignore_ascii_case("true"));
        if required_custom
            && matches!(tag.as_str(), "input" | "textarea" | "select")
            && hidden
            && !attrs
                .get("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("hidden"))
        {
            if let Some(frontend) = node.get("nodeId").and_then(Value::as_u64) {
                hidden_required.push((frontend, node["backendNodeId"].as_u64()));
            } else {
                reviews
                    .push(waypoint_applications::driver::CompletionReview::HiddenRequiredControl);
            }
        }
        // Native radio inputs have a separate mapping. Custom groups
        // retain manual review unless the isolated replay can bind them.
        let custom_radio_group = (required_custom || owned_rehearsal)
            && attrs
                .get("role")
                .is_some_and(|role| role.eq_ignore_ascii_case("radiogroup"))
            && {
                let mut custom_radio = false;
                walk(node, false, &mut |child, _| {
                    let child_attrs = attributes(child);
                    let child_tag = child.get("nodeName").and_then(Value::as_str).unwrap_or("");
                    if child_attrs
                        .get("role")
                        .is_some_and(|role| role.eq_ignore_ascii_case("radio"))
                        && !(child_tag.eq_ignore_ascii_case("input")
                            && child_attrs
                                .get("type")
                                .is_some_and(|kind| kind.eq_ignore_ascii_case("radio")))
                    {
                        custom_radio = true;
                    }
                    true
                });
                custom_radio
            };
        let recorded_radio = owned_rehearsal && custom_radio_group;
        // Do not silently omit a required question on an otherwise readable form.
        if !hidden
            && (dynamic_choice
                || (required_custom && custom_radio_group && !recorded_radio)
                || required_custom
                    && !plain_editor
                    && !recorded_combobox
                    && (attrs.get("contenteditable").is_some_and(|value| {
                        matches!(
                            value.to_ascii_lowercase().as_str(),
                            "" | "true" | "plaintext-only"
                        ) && !matches!(tag.as_str(), "input" | "textarea" | "select")
                    }) || attrs.get("role").is_some_and(|role| {
                        match role.to_ascii_lowercase().as_str() {
                            "combobox" | "listbox" => tag != "select",
                            "spinbutton" => {
                                !(tag == "input"
                                    && attrs
                                        .get("type")
                                        .is_some_and(|kind| kind.eq_ignore_ascii_case("number")))
                            }
                            "slider" | "switch" => true,
                            "textbox" | "searchbox" | "checkbox" | "radio" => {
                                !matches!(tag.as_str(), "input" | "textarea" | "select")
                            }
                            _ => false,
                        }
                    })))
        {
            if let Some(id) = node.get("nodeId").and_then(Value::as_u64) {
                let label = custom_label(&attrs);
                let references = attrs.get("aria-labelledby").cloned();
                custom_nodes.push((id, label, references, required_custom));
            } else {
                wall_flags.push(
                    if required_custom {
                        "a required custom control needs manual review"
                    } else {
                        "a custom control needs manual review"
                    }
                    .into(),
                );
            }
        }
        if tag == "label" {
            let mut label_text = String::new();
            walk(node, false, &mut |child, inside_control| {
                let tag = child.get("nodeName").and_then(Value::as_str).unwrap_or("");
                if ["script", "style", "template", "noscript"]
                    .iter()
                    .any(|name| tag.eq_ignore_ascii_case(name))
                {
                    return false;
                }
                if tag == "#text" && !inside_control {
                    if let Some(text) = child.get("nodeValue").and_then(Value::as_str) {
                        label_text.push_str(text);
                        label_text.push(' ');
                    }
                }
                true
            });
            let label_text = label_text.split_whitespace().collect::<Vec<_>>().join(" ");
            if let Some(for_id) = attrs.get("for").filter(|value| !value.is_empty()) {
                if labels.contains_key(for_id) {
                    duplicate_labels.insert(for_id.clone());
                }
                labels
                    .entry(for_id.clone())
                    .or_insert_with(|| label_text.clone());
                if let Some(label_node) = node.get("nodeId").and_then(Value::as_u64) {
                    label_nodes.entry(for_id.clone()).or_insert(label_node);
                }
            }
            if !attrs.contains_key("for") && !label_text.is_empty() {
                walk(node, false, &mut |child, _| {
                    let tag = child
                        .get("nodeName")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if matches!(tag.as_str(), "input" | "textarea" | "select") {
                        if let Some(id) = child.get("nodeId").and_then(Value::as_u64) {
                            wrapping_labels
                                .entry(id)
                                .or_insert_with(|| label_text.clone());
                            if let Some(label_node) = node.get("nodeId").and_then(Value::as_u64) {
                                wrapping_label_nodes.entry(id).or_insert(label_node);
                            }
                        }
                        return false;
                    }
                    true
                });
            }
        }
        groups.observe(node, &tag, &attrs, owned_rehearsal);
        if matches!(tag.as_str(), "script" | "style" | "noscript" | "template") {
            return false; // skip this subtree for text collection
        }
        if dynamic_choice {
            return true;
        }
        if (matches!(tag.as_str(), "input" | "textarea" | "select")
            || plain_editor
            || recorded_radio
            || recorded_combobox)
            && !in_control
        {
            if node.get("nodeId").and_then(|v| v.as_u64()).is_some() {
                let empty_choice = if tag == "select" {
                    leading_empty_select_option(node, &attrs)
                } else {
                    None
                };
                let control = Control {
                    backend: node["backendNodeId"].as_u64(),
                    node_id: node
                        .get("nodeId")
                        .and_then(Value::as_u64)
                        .unwrap_or_default(),
                    tag: tag.clone(),
                    attrs: attrs.clone(),
                    options: if recorded_radio || recorded_combobox {
                        Vec::new()
                    } else if tag == "input" {
                        native_datalist_options(&attrs, &datalists)
                            .cloned()
                            .unwrap_or_default()
                    } else {
                        options_of(node, empty_choice)
                    },
                    select_prompt: empty_choice
                        .map(option_caption)
                        .filter(|caption| !caption.is_empty() && caption.len() <= 500),
                };
                if hidden {
                    add_hidden_selectors(&mut hidden_selectors, &control);
                } else {
                    if recorded_radio {
                        recorded_radios.insert(control.node_id);
                    }
                    if recorded_combobox {
                        recorded_comboboxes.insert(control.node_id);
                    }
                    controls.push(control);
                }
            }
            // Continue walking: a control may contain option children.
            return true;
        }
        if tag == "#text" {
            if let Some(value) = node.get("nodeValue").and_then(|v| v.as_str()) {
                text.push_str(value);
                text.push(' ');
            }
        }
        true
    });
    FormTreeScan {
        datalists,
        controls,
        hidden_required,
        has_inactive_container_candidate,
        recorded_radios,
        recorded_comboboxes,
        hidden_selectors,
        possible_choice_nodes,
        labels,
        duplicate_labels,
        wrapping_labels,
        label_nodes,
        wrapping_label_nodes,
        radio_containers: groups.radio_containers,
        radio_group_required: groups.radio_group_required,
        field_containers: groups.field_containers,
        missing_section_identity: groups.missing_section_identity,
        group_scan_incomplete: groups.group_scan_incomplete,
        radio_requirement_scan_incomplete: groups.radio_requirement_scan_incomplete,
        wall_flags,
        reviews,
        custom_nodes,
        next_nodes,
        next_references,
        frame_nodes,
        shadow_nodes,
        text,
        possible_next_step,
        has_step_context,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn native_choices_exclude_unavailable_options_and_groups() {
        let root = json!({"nodeName":"SELECT","nodeId":1,"attributes":["required",""],"children":[
            {"nodeName":"OPTION","attributes":["value","","label","Choose","hidden",""]},
            {"nodeName":"OPTION","attributes":["label","North","hidden",""]},
            {"nodeName":"OPTION","attributes":["label","East","inert",""]},
            {"nodeName":"OPTGROUP","attributes":["aria-hidden","TRUE"],"children":[
                {"nodeName":"OPTION","attributes":["label","West"]}]},
            {"nodeName":"OPTGROUP","attributes":["disabled",""],"children":[
                {"nodeName":"OPTION","attributes":["label","Central"]}]},
            {"nodeName":"OPTGROUP","attributes":["aria-hidden","false"],"children":[
                {"nodeName":"OPTION","attributes":["label","South"]}]}
        ]});
        let scan = scan(&root, false);
        assert_eq!(scan.controls.len(), 1);
        assert_eq!(scan.controls[0].select_prompt.as_deref(), Some("Choose"));
        assert_eq!(scan.controls[0].options, ["South"]);
    }

    #[test]
    fn static_inventory_retains_document_order_and_unresolved_observations() {
        let root = json!({"nodeName":"BODY","nodeId":1,"children":[
            {"nodeName":"LABEL","nodeId":2,"attributes":["for","email"],"children":[{"nodeName":"#text","nodeId":3,"nodeValue":"Email"}]},
            {"nodeName":"INPUT","nodeId":4,"attributes":["id","email","type","email","required",""]},
            {"nodeName":"INPUT","nodeId":5,"attributes":["id","name","type","text"]},
            {"nodeName":"INPUT","nodeId":6,"attributes":["id","hidden","type","text","hidden","","required",""]},
            {"nodeName":"SPAN","nodeId":7,"attributes":["aria-current","step"],"children":[{"nodeName":"#text","nodeValue":"Step one"}]},
            {"nodeName":"BUTTON","nodeId":8,"children":[{"nodeName":"#text","nodeValue":"Next"}]},
            {"nodeName":"DIV","nodeId":9,"attributes":["role","slider","aria-required","true","aria-label","Priority"]}
        ]});
        let scan = scan(&root, false);
        assert_eq!(
            scan.controls.iter().map(|c| c.node_id).collect::<Vec<_>>(),
            vec![4, 5]
        );
        assert_eq!(scan.labels.get("email").map(String::as_str), Some("Email"));
        assert_eq!(scan.hidden_required, vec![(6, None)]);
        assert!(scan.hidden_selectors.contains("#hidden"));
        assert_eq!(scan.next_nodes, vec![7, 8]);
        assert_eq!(
            scan.custom_nodes,
            vec![(9, Some("Priority".into()), None, true)]
        );
        assert!(!scan.missing_section_identity);
        assert!(!scan.group_scan_incomplete);
    }
}

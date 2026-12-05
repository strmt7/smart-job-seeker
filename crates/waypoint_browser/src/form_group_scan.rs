//! Ordered static section and radio-group observations from an already supplied DOM tree.
use super::{
    attributes, collect_text,
    form_tree_scan::{GroupContext, RadioContainer},
    recorded_combobox, supported_editing_host, walk_group_bounded,
};
use serde_json::Value;
use std::collections::HashMap;

const GROUP_TRAVERSAL_BUDGET: usize = 50_000;

pub(super) struct GroupScan {
    pub(super) radio_containers: HashMap<u64, RadioContainer>,
    pub(super) radio_group_required: HashMap<u64, bool>,
    pub(super) field_containers: HashMap<u64, Vec<GroupContext>>,
    pub(super) missing_section_identity: bool,
    pub(super) group_scan_incomplete: bool,
    pub(super) radio_requirement_scan_incomplete: bool,
    group_scan_budget: usize,
    radio_requirement_budget: usize,
}

impl GroupScan {
    /// Starts a static group scan with independent 50,000-node budgets for
    /// section metadata and radio requirements, shared across all groups.
    /// The caller supplies nodes in document order; later parent/child observations
    /// retain their original nearest-group precedence.
    pub(super) fn new() -> Self {
        Self {
            radio_containers: HashMap::new(),
            radio_group_required: HashMap::new(),
            field_containers: HashMap::new(),
            missing_section_identity: false,
            group_scan_incomplete: false,
            radio_requirement_scan_incomplete: false,
            group_scan_budget: GROUP_TRAVERSAL_BUDGET,
            radio_requirement_budget: GROUP_TRAVERSAL_BUDGET,
        }
    }

    /// Observes one supplied node and its bounded group descendants, retaining
    /// section identity, requirement, ambiguity and budget evidence. The tag and
    /// attrs are the caller's normalized name and original attributes;
    /// owned_rehearsal preserves the separately admitted recorded controls.
    /// Does not make native calls or establish rendered visibility.
    pub(super) fn observe(
        &mut self,
        node: &Value,
        tag: &str,
        attrs: &HashMap<String, String>,
        owned_rehearsal: bool,
    ) {
        // A plain container with one direct heading can describe a form
        // section even without a semantic section/fieldset element. The
        // heading is still checked for rendered visibility below.
        let headed_div = tag == "div"
            && attrs.get("role").is_none_or(|role| {
                role.eq_ignore_ascii_case("group") || role.eq_ignore_ascii_case("region")
            })
            && node
                .get("children")
                .and_then(Value::as_array)
                .is_some_and(|children| {
                    children
                        .iter()
                        .filter(|child| {
                            child
                                .get("nodeName")
                                .and_then(Value::as_str)
                                .is_some_and(|name| {
                                    matches!(
                                        name.to_ascii_lowercase().as_str(),
                                        "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                                    )
                                })
                        })
                        .take(2)
                        .count()
                        == 1
                });
        let named_field_group = headed_div
            || tag == "fieldset"
            || (tag == "section"
                && attrs
                    .get("role")
                    .is_none_or(|role| role.eq_ignore_ascii_case("region")))
            || attrs.get("role").is_some_and(|role| {
                role.eq_ignore_ascii_case("group") || role.eq_ignore_ascii_case("region")
            });
        let radio_group = attrs
            .get("role")
            .is_some_and(|role| role.eq_ignore_ascii_case("radiogroup"));
        if radio_group {
            let required = attrs
                .get("aria-required")
                .is_some_and(|value| value.eq_ignore_ascii_case("true"));
            // Outer groups are visited before inner ones, so the nearest
            // radiogroup determines the requirement for nested controls.
            let completed =
                walk_group_bounded(node, &mut self.radio_requirement_budget, &mut |child| {
                    let child_attrs = attributes(child);
                    if child
                        .get("nodeName")
                        .and_then(Value::as_str)
                        .is_some_and(|tag| tag.eq_ignore_ascii_case("input"))
                        && child_attrs
                            .get("type")
                            .is_some_and(|kind| kind.eq_ignore_ascii_case("radio"))
                    {
                        if let Some(id) = child.get("nodeId").and_then(Value::as_u64) {
                            self.radio_group_required.insert(id, required);
                        }
                    }
                    true
                });
            self.radio_requirement_scan_incomplete |= !completed;
        }
        if named_field_group || radio_group {
            let mut implicit_heading = None;
            let mut ambiguous_heading = false;
            let mut legend = if tag == "fieldset" {
                attrs
                    .get("aria-label")
                    .filter(|label| !label.trim().is_empty())
                    .cloned()
                    .or_else(|| {
                        node.get("children")
                            .and_then(Value::as_array)
                            .and_then(|children| {
                                children.iter().find(|child| {
                                    child
                                        .get("nodeName")
                                        .and_then(Value::as_str)
                                        .is_some_and(|name| name.eq_ignore_ascii_case("legend"))
                                })
                            })
                            .map(|node| {
                                let mut value = String::new();
                                collect_text(node, false, &mut value);
                                value.split_whitespace().collect::<Vec<_>>().join(" ")
                            })
                    })
                    .unwrap_or_default()
            } else {
                attrs.get("aria-label").cloned().unwrap_or_default()
            };
            let group_ref = attrs.get("aria-labelledby").cloned();
            if (tag == "section" || headed_div) && legend.trim().is_empty() && group_ref.is_none() {
                let headings: Vec<_> = node
                    .get("children")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|child| {
                        child
                            .get("nodeName")
                            .and_then(Value::as_str)
                            .is_some_and(|name| {
                                matches!(
                                    name.to_ascii_lowercase().as_str(),
                                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                                )
                            })
                    })
                    .take(2)
                    .collect();
                if let [heading] = headings.as_slice() {
                    let mut text = String::new();
                    collect_text(heading, false, &mut text);
                    legend = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    implicit_heading = heading.get("nodeId").and_then(Value::as_u64);
                    ambiguous_heading = implicit_heading.is_none() || legend.trim().is_empty();
                } else if headings.len() > 1 {
                    ambiguous_heading = true;
                }
            }
            if let Some(fieldset_id) = node
                .get("nodeId")
                .and_then(Value::as_u64)
                .filter(|_| !legend.is_empty() || group_ref.is_some() || ambiguous_heading)
            {
                // Frontend node IDs change on getDocument; backend IDs name
                // the same live node across inspections and change on replacement.
                let section_backend = node
                    .get("backendNodeId")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                self.missing_section_identity |= section_backend == 0;
                let completed =
                    walk_group_bounded(node, &mut self.group_scan_budget, &mut |child| {
                        let child_tag = child
                            .get("nodeName")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if matches!(
                            child_tag.as_str(),
                            "script" | "style" | "noscript" | "template"
                        ) {
                            return false;
                        }
                        if named_field_group
                            && (matches!(child_tag.as_str(), "input" | "textarea" | "select")
                                || supported_editing_host(&child_tag, &attributes(child))
                                || (owned_rehearsal
                                    && (attributes(child).get("role").is_some_and(|role| {
                                        role.eq_ignore_ascii_case("radiogroup")
                                    }) || recorded_combobox::select_only_combobox(
                                        &child_tag,
                                        &attributes(child),
                                    ))))
                        {
                            if let Some(id) = child.get("nodeId").and_then(Value::as_u64) {
                                let groups = self.field_containers.entry(id).or_default();
                                if groups.len() < 9 {
                                    groups.push((
                                        section_backend,
                                        legend.clone(),
                                        group_ref.clone(),
                                        implicit_heading,
                                        ambiguous_heading,
                                        headed_div && implicit_heading.is_some(),
                                    ));
                                }
                            }
                        }
                        if child_tag == "input" && (tag == "fieldset" || radio_group) {
                            if let Some(id) = child.get("nodeId").and_then(Value::as_u64) {
                                self.radio_containers
                                    .insert(id, (fieldset_id, legend.clone(), group_ref.clone()));
                            }
                        }
                        true
                    });
                self.group_scan_incomplete |= !completed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn observe(scan: &mut GroupScan, node: &Value) {
        let tag = node["nodeName"].as_str().unwrap().to_ascii_lowercase();
        scan.observe(node, &tag, &attributes(node), false);
    }

    #[test]
    fn nearest_radio_requirement_and_section_order_remain_distinct() {
        let inner = json!({"nodeName":"DIV","nodeId":20,"backendNodeId":200,
            "attributes":["role","radiogroup","aria-required","false","aria-label","Current"],
            "children":[{"nodeName":"INPUT","nodeId":30,"attributes":["type","radio"]}]});
        let outer = json!({"nodeName":"FIELDSET","nodeId":10,"backendNodeId":100,
            "attributes":["role","radiogroup","aria-required","true","aria-label","Prior"],
            "children":[inner.clone()]});
        let mut scan = GroupScan::new();
        observe(&mut scan, &outer);
        assert_eq!(scan.radio_group_required.get(&30), Some(&true));
        observe(&mut scan, &inner);
        assert_eq!(scan.radio_group_required.get(&30), Some(&false));
        assert_eq!(
            scan.radio_containers.get(&30),
            Some(&(20, "Current".into(), None))
        );
        assert_eq!(scan.field_containers.get(&30).unwrap()[0].0, 100);
        assert!(!scan.missing_section_identity);
        assert!(!scan.group_scan_incomplete);
        assert!(!scan.radio_requirement_scan_incomplete);
    }

    #[test]
    fn incomplete_radio_requirements_are_sticky_and_do_not_consume_section_budget() {
        let inner = json!({"nodeName":"DIV","nodeId":2,"backendNodeId":20,
            "attributes":["role","radiogroup","aria-required","false"],
            "children":[{"nodeName":"INPUT","nodeId":3,"attributes":["type","radio"]}]});
        let outer = json!({"nodeName":"DIV","nodeId":1,"backendNodeId":10,
            "attributes":["role","radiogroup","aria-required","true"],
            "children":[{"nodeName":"INPUT","nodeId":4,"attributes":["type","radio"]}, inner.clone()]});
        let mut scan = GroupScan::new();
        scan.radio_requirement_budget = 2;
        observe(&mut scan, &outer);
        assert_eq!(scan.radio_group_required.get(&4), Some(&true));
        assert!(!scan.radio_group_required.contains_key(&3));
        assert!(scan.radio_requirement_scan_incomplete);
        observe(&mut scan, &inner);
        assert!(scan.radio_requirement_scan_incomplete);
        assert_eq!(scan.radio_requirement_budget, 0);
        assert_eq!(scan.group_scan_budget, GROUP_TRAVERSAL_BUDGET);
        assert!(!scan.group_scan_incomplete);
    }

    #[test]
    fn missing_identity_and_exhausted_group_budget_are_retained() {
        let node = json!({"nodeName":"FIELDSET","nodeId":1,"attributes":["aria-label","Unbound"],
            "children":[{"nodeName":"INPUT","nodeId":2,"attributes":["type","text"]}]});
        let mut scan = GroupScan::new();
        scan.group_scan_budget = 0;
        observe(&mut scan, &node);
        assert!(scan.missing_section_identity);
        assert!(scan.group_scan_incomplete);
        assert!(scan.field_containers.is_empty());
        assert_eq!(scan.group_scan_budget, 0);
    }
}

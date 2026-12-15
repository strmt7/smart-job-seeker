//! Pure reference and selector context from the ordered rendered inventory.
use super::{
    form_tree_scan::{GroupContext, RadioContainer},
    selector_for, Control, NativeRadioScope, RadioGroup,
};
use std::collections::{HashMap, HashSet};

/// Collects direct labels before related group names under the original
/// document-order budget. No native label or identity check occurs here.
pub(super) fn name_references(
    controls: &[Control],
    radio_containers: &HashMap<u64, RadioContainer>,
    field_containers: &HashMap<u64, Vec<GroupContext>>,
) -> HashSet<String> {
    // Resolve ID references after collecting the controls because labels can
    // occur anywhere in the document, including after the input itself.
    let mut wanted = std::collections::HashSet::new();
    for control in controls {
        if let Some(ids) = control
            .attrs
            .get("aria-labelledby")
            .filter(|s| s.len() <= 512)
        {
            for id in ids.split_whitespace().take(16) {
                if wanted.len() < 160 {
                    wanted.insert(id.to_owned());
                }
            }
        }
    }
    // After direct field labels, spend the remaining budget in visible
    // document order. Hash-map order can change the verified groups on a rescan.
    let group_references = controls.iter().flat_map(|control| {
        let radio = radio_containers
            .get(&control.node_id)
            .and_then(|(_, _, reference)| reference.as_deref());
        let sections = field_containers
            .get(&control.node_id)
            .into_iter()
            .flatten()
            .filter_map(|(_, _, reference, _, _, _)| reference.as_deref());
        radio.into_iter().chain(sections)
    });
    for id in group_references
        .filter(|ids| ids.len() <= 512)
        .flat_map(|ids| ids.split_whitespace().take(16))
    {
        if wanted.len() >= 160 {
            break;
        }
        wanted.insert(id.to_owned());
    }
    wanted
}

/// Returns bounded validation-message references from visible invalid controls.
/// The native error-node read remains with the caller.
pub(super) fn error_references(controls: &[Control]) -> HashSet<String> {
    // Only visible fields can request error details. The current native
    // node references stay separate from the captured accessible names.
    let mut wanted_errors = std::collections::HashSet::new();
    for control in controls {
        if control.attrs.get("aria-invalid").is_some_and(|value| {
            let value = value.trim();
            !value.is_empty() && !value.eq_ignore_ascii_case("false")
        }) {
            if let Some(ids) = control
                .attrs
                .get("aria-errormessage")
                .filter(|ids| ids.len() <= 512 && ids.split_whitespace().count() <= 4)
            {
                for id in ids.split_whitespace() {
                    if wanted_errors.len() < 32 {
                        wanted_errors.insert(id.to_owned());
                    }
                }
            }
        }
    }
    wanted_errors
}

/// Selector collisions and native radio owner candidates before field mapping.
pub(super) struct SelectorContext {
    pub(super) selector_counts: HashMap<String, usize>,
    pub(super) radio_container_names: HashMap<u64, HashSet<(Option<NativeRadioScope>, String)>>,
    pub(super) native_radio_containers: HashMap<RadioGroup, HashSet<Option<u64>>>,
    pub(super) radio_selector_scopes: HashMap<String, HashSet<Option<NativeRadioScope>>>,
}

/// Indexes rendered controls in observation order. The supplied radio key
/// projection is the same one used by the final field mapper. No live calls.
pub(super) fn selector_context(
    controls: &[Control],
    radio_scopes: &HashMap<u64, NativeRadioScope>,
    radio_containers: &HashMap<u64, RadioContainer>,
    radio_group: &impl Fn(&Control, &str) -> RadioGroup,
) -> SelectorContext {
    let mut selector_counts: HashMap<String, usize> = HashMap::new();
    // A fieldset can name an entire section containing several unrelated
    // radio questions. Its legend alone does not identify those questions.
    // Use the final (nearest) container mapping so nested groups keep their
    // own accessible names; nearby text remains advisory, never authority.
    let mut radio_container_names: HashMap<u64, HashSet<(Option<NativeRadioScope>, String)>> =
        HashMap::new();
    let mut native_radio_containers: HashMap<RadioGroup, HashSet<Option<u64>>> = HashMap::new();
    let mut radio_selector_scopes: HashMap<String, HashSet<Option<NativeRadioScope>>> =
        HashMap::new();
    for control in controls {
        *selector_counts.entry(selector_for(control)).or_default() += 1;
        if control
            .attrs
            .get("type")
            .is_some_and(|kind| kind.eq_ignore_ascii_case("radio"))
        {
            let scope = radio_scopes.get(&control.node_id).copied();
            radio_selector_scopes
                .entry(selector_for(control))
                .or_default()
                .insert(scope);
            if let Some(name) = control.attrs.get("name").filter(|name| !name.is_empty()) {
                let container = radio_containers.get(&control.node_id).map(|(id, _, _)| *id);
                if let Some(container) = container {
                    radio_container_names
                        .entry(container)
                        .or_default()
                        .insert((scope, name.clone()));
                }
                if scope.is_some() {
                    native_radio_containers
                        .entry(radio_group(control, name))
                        .or_default()
                        .insert(container);
                }
            }
        }
    }
    SelectorContext {
        selector_counts,
        radio_container_names,
        native_radio_containers,
        radio_selector_scopes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(node_id: u64, attributes: &[(&str, &str)]) -> Control {
        Control {
            backend: Some(node_id),
            node_id,
            tag: "input".into(),
            attrs: attributes
                .iter()
                .map(|(key, value)| ((*key).into(), (*value).into()))
                .collect(),
            options: vec![],
            select_prompt: None,
        }
    }

    #[test]
    fn direct_names_precede_groups_and_invalid_errors_have_separate_budgets() {
        let mut controls = Vec::new();
        for node in 1..=158 {
            controls.push(control(
                node,
                &[("aria-labelledby", &format!("direct-{node}"))],
            ));
        }
        let groups = HashMap::from([
            (1, (10, "group".into(), Some("first-group".into()))),
            (2, (11, "group".into(), Some("second-group".into()))),
            (3, (12, "group".into(), Some("omitted-group".into()))),
        ]);
        let names = name_references(&controls, &groups, &HashMap::new());
        assert_eq!(names.len(), 160);
        assert!(names.contains("direct-158"));
        assert!(names.contains("first-group"));
        assert!(names.contains("second-group"));
        assert!(!names.contains("omitted-group"));

        let invalid: Vec<_> = (1..=33)
            .map(|node| {
                control(
                    node,
                    &[
                        ("aria-invalid", "true"),
                        ("aria-errormessage", &format!("invalid-{node}")),
                    ],
                )
            })
            .chain(std::iter::once(control(
                34,
                &[
                    ("aria-invalid", "false"),
                    ("aria-errormessage", "not-invalid"),
                ],
            )))
            .collect();
        let errors = error_references(&invalid);
        assert_eq!(errors.len(), 32);
        assert!(errors.contains("invalid-32"));
        assert!(!errors.contains("invalid-33"));
        assert!(!errors.contains("not-invalid"));
    }

    #[test]
    fn equal_selectors_keep_distinct_native_radio_owners() {
        let controls = [
            control(1, &[("type", "radio"), ("name", "question")]),
            control(2, &[("type", "radio"), ("name", "question")]),
        ];
        let groups = HashMap::from([(1, (10, "one".into(), None)), (2, (11, "two".into(), None))]);
        let scopes = HashMap::from([
            (1, NativeRadioScope::Form(101)),
            (2, NativeRadioScope::Form(102)),
        ]);
        let context = selector_context(&controls, &scopes, &groups, &|control, name| RadioGroup {
            container: None,
            scope: scopes.get(&control.node_id).copied(),
            name: name.into(),
        });
        let selector = selector_for(&controls[0]);
        assert_eq!(selector, selector_for(&controls[1]));
        assert_eq!(context.selector_counts[&selector], 2);
        assert_eq!(context.radio_selector_scopes[&selector].len(), 2);
        assert_eq!(context.native_radio_containers.len(), 2);
        assert_eq!(context.radio_container_names.len(), 2);
    }
}

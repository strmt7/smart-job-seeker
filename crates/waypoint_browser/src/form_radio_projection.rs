//! Ordered radio-group aggregation using captured native and structural identity.
use super::document_field::FieldIdentity;
use super::form_tree_scan::RadioContainer;
use super::{is_sensitive_label, Control, NativeRadioScope, RadioGroup};
use std::collections::{HashMap, HashSet};
use waypoint_applications::form_mapping::{FormField, FormFieldType};

/// Owns the per-inspection radio group index, without owning browser actions.
pub(super) struct RadioProjection<'a, F> {
    pub(super) radio_containers: &'a HashMap<u64, RadioContainer>,
    pub(super) native_radio_containers: &'a HashMap<RadioGroup, HashSet<Option<u64>>>,
    pub(super) radio_container_names: &'a HashMap<u64, HashSet<(Option<NativeRadioScope>, String)>>,
    pub(super) referenced: &'a HashMap<String, Option<String>>,
    pub(super) radio_group: &'a F,
    pub(super) radio_groups: HashMap<RadioGroup, usize>,
}

impl<F: Fn(&Control, &str) -> RadioGroup> RadioProjection<'_, F> {
    /// Adds or merges one observed radio option in the ordered field list.
    /// Returns the original identity for ungrouped controls; None means an
    /// aggregate was updated. The caller supplies the bounded native question
    /// read and shared inspection budget. Ambiguous groups retain review walls.
    pub(super) fn project(
        &mut self,
        control: &Control,
        identity: FieldIdentity,
        fields: &mut Vec<FormField>,
        walls: &mut Vec<String>,
        unassociated_question_count: &mut usize,
        mut read_question: impl FnMut(u64) -> Option<String>,
    ) -> Option<FieldIdentity> {
        let FieldIdentity {
            selector,
            label,
            required,
            sensitive,
            sections: section_path,
        } = identity;
        let name = control.attrs.get("name").filter(|name| !name.is_empty());
        let container = self.radio_containers.get(&control.node_id);
        let key = name.map(|name| (self.radio_group)(control, name));
        // A form-owned radio group can span different fieldsets or
        // include an option outside the visual container.
        let crosses_containers = key
            .as_ref()
            .and_then(|key| self.native_radio_containers.get(key))
            .is_some_and(|containers| containers.len() > 1);
        if let (Some((fieldset_id, legend, group_ref)), Some(key), false) =
            (container, key.as_ref(), crosses_containers)
        {
            let mut group_label = if let Some(ids) = group_ref {
                let ids: Vec<_> = ids.split_whitespace().collect();
                let resolved: Option<Vec<_>> = if ids.is_empty()
                    || ids.len() > 16
                    || group_ref.as_ref().is_some_and(|s| s.len() > 512)
                {
                    None
                } else {
                    ids.iter()
                        .map(|id| self.referenced.get(*id).and_then(Option::as_ref))
                        .collect()
                };
                match resolved {
                    Some(parts) => parts
                        .into_iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                    None => {
                        walls.push(
                            "a radio group has an unresolved or ambiguous accessible label".into(),
                        );
                        legend.clone()
                    }
                }
            } else {
                legend.clone()
            };
            let shared_container = self
                .radio_container_names
                .get(fieldset_id)
                .is_some_and(|names| names.len() > 1);
            if let Some(index) = self.radio_groups.get(key).copied() {
                let field: &mut waypoint_applications::form_mapping::FormField = &mut fields[index];
                if let FormFieldType::Radio { options } = &mut field.field_type {
                    options.push(label.clone());
                }
                if field.context.sections != section_path {
                    field.context.sections.clear();
                    field.sensitive = true;
                    walls.push(
                        "a radio group spans multiple section identities; review it manually"
                            .into(),
                    );
                }
                field.sensitive |= sensitive || shared_container;
                field.required |= required;
            } else {
                if shared_container {
                    let context = if *unassociated_question_count < 16 {
                        *unassociated_question_count += 1;
                        read_question(control.node_id).filter(|text| !text.is_empty())
                    } else {
                        None
                    };
                    group_label = match context {
                        Some(text) => {
                            format!("{group_label} — Possible question (review): {text}")
                        }
                        None => {
                            format!("{group_label} — Question context unavailable (review)")
                        }
                    };
                }
                let index = fields.len();
                self.radio_groups.insert(key.clone(), index);
                fields.push(FormField {
                    context: waypoint_applications::form_mapping::FormFieldContext {
                        sections: section_path,
                        select_prompt: None,
                    },
                    selector: selector.clone(),
                    label: group_label.clone(),
                    field_type: FormFieldType::Radio {
                        options: vec![label],
                    },
                    required,
                    sensitive: sensitive || shared_container || is_sensitive_label(&group_label),
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: None,
                });
            }
            return None;
        }
        if let (Some(key), Some(name)) = (
            key.filter(|key| key.scope.is_some()),
            name.filter(|name| crosses_containers || name.len() <= 512),
        ) {
            if let Some(index) = self.radio_groups.get(&key).copied() {
                let field: &mut waypoint_applications::form_mapping::FormField = &mut fields[index];
                if let FormFieldType::Radio { options } = &mut field.field_type {
                    options.push(label);
                }
                field.required |= required;
            } else {
                self.radio_groups.insert(key, fields.len());
                let context = if !crosses_containers && *unassociated_question_count < 16 {
                    *unassociated_question_count += 1;
                    read_question(control.node_id)
                } else {
                    None
                };
                let question = if crosses_containers {
                    walls.push(
                        "a radio question spans multiple visible groups; review it manually".into(),
                    );
                    "Radio question spans multiple visible groups".into()
                } else {
                    context.filter(|text| !text.is_empty()).map_or_else(
                        || format!("Unlabelled radio group: {name}"),
                        |text| format!("Possible question (review): {text}"),
                    )
                };
                fields.push(FormField {
                    context: Default::default(),
                    selector,
                    label: question,
                    field_type: FormFieldType::Radio {
                        options: vec![label],
                    },
                    required,
                    sensitive: true,
                    editing_mode: None,
                    max_length_utf16: None,
                    min_length_utf16: None,
                    pattern: None,
                    autocomplete: None,
                });
            }
            return None;
        }
        Some(FieldIdentity {
            selector,
            label,
            required,
            sensitive,
            sections: section_path,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_applications::form_mapping::FormSection;

    fn control(node: u64, name: Option<&str>) -> Control {
        Control {
            backend: Some(node),
            node_id: node,
            tag: "input".into(),
            attrs: name
                .into_iter()
                .map(|name| ("name".to_owned(), name.to_owned()))
                .collect(),
            options: Vec::new(),
            select_prompt: None,
        }
    }
    fn identity(
        node: u64,
        label: &str,
        section: &str,
        required: bool,
        sensitive: bool,
    ) -> FieldIdentity {
        FieldIdentity {
            selector: format!("#radio-{node}"),
            label: label.to_owned(),
            required,
            sensitive,
            sections: vec![FormSection {
                id: section.into(),
                label: section.into(),
                inferred: false,
            }],
        }
    }
    fn key(_: &Control, name: &str) -> RadioGroup {
        RadioGroup {
            container: None,
            scope: Some(NativeRadioScope::Document),
            name: name.to_owned(),
        }
    }
    #[test]
    fn contained_group_aggregates_order_requirements_and_section_conflicts() {
        let containers = HashMap::from([
            (1, (10, "Availability".into(), None)),
            (2, (10, "Availability".into(), None)),
        ]);
        let group = key(&control(1, Some("response")), "response");
        let native = HashMap::from([(group, HashSet::from([Some(10)]))]);
        let names = HashMap::new();
        let refs = HashMap::new();
        let mut projection = RadioProjection {
            radio_containers: &containers,
            native_radio_containers: &native,
            radio_container_names: &names,
            referenced: &refs,
            radio_group: &key,
            radio_groups: HashMap::new(),
        };
        let mut fields = Vec::new();
        let mut walls = Vec::new();
        let mut questions = 0;
        assert!(projection
            .project(
                &control(1, Some("response")),
                identity(1, "Yes", "group-1", false, false),
                &mut fields,
                &mut walls,
                &mut questions,
                |_| unreachable!()
            )
            .is_none());
        assert!(projection
            .project(
                &control(2, Some("response")),
                identity(2, "No", "group-2", true, true),
                &mut fields,
                &mut walls,
                &mut questions,
                |_| unreachable!()
            )
            .is_none());
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].selector, "#radio-1");
        assert_eq!(fields[0].label, "Availability");
        assert_eq!(
            fields[0].field_type,
            FormFieldType::Radio {
                options: vec!["Yes".into(), "No".into()]
            }
        );
        assert!(fields[0].required && fields[0].sensitive);
        assert!(fields[0].context.sections.is_empty());
        assert_eq!(questions, 0);
        assert!(walls
            .iter()
            .any(|wall| wall.contains("spans multiple section identities")));
    }

    #[test]
    fn uncontained_native_group_uses_one_advisory_question_and_stays_sensitive() {
        let containers = HashMap::new();
        let native = HashMap::from([(key(&control(1, None), "response"), HashSet::from([None]))]);
        let names = HashMap::new();
        let refs = HashMap::new();
        let mut projection = RadioProjection {
            radio_containers: &containers,
            native_radio_containers: &native,
            radio_container_names: &names,
            referenced: &refs,
            radio_group: &key,
            radio_groups: HashMap::new(),
        };
        let mut fields = Vec::new();
        let mut walls = Vec::new();
        let mut questions = 0;
        assert!(projection
            .project(
                &control(1, Some("response")),
                identity(1, "Yes", "group-1", false, false),
                &mut fields,
                &mut walls,
                &mut questions,
                |node| {
                    assert_eq!(node, 1);
                    Some("Observed question".into())
                }
            )
            .is_none());
        assert!(projection
            .project(
                &control(2, Some("response")),
                identity(2, "No", "group-1", true, false),
                &mut fields,
                &mut walls,
                &mut questions,
                |_| unreachable!()
            )
            .is_none());
        assert_eq!(questions, 1);
        assert_eq!(fields.len(), 1);
        assert!(fields[0].sensitive && fields[0].required);
        assert_eq!(
            fields[0].label,
            "Possible question (review): Observed question"
        );
        assert!(fields[0].context.sections.is_empty());
        assert!(walls.is_empty());
        let fallback = projection
            .project(
                &control(3, None),
                identity(3, "Unbound", "group-3", false, false),
                &mut fields,
                &mut walls,
                &mut questions,
                |_| unreachable!(),
            )
            .unwrap();
        assert_eq!(fallback.selector, "#radio-3");
        assert_eq!(fallback.label, "Unbound");
        assert_eq!(fields.len(), 1);
    }

    #[test]
    fn native_group_crossing_visual_containers_retains_manual_wall() {
        let containers = HashMap::from([
            (1, (10, "First".into(), None)),
            (2, (20, "Second".into(), None)),
        ]);
        let native = HashMap::from([(
            key(&control(1, None), "response"),
            HashSet::from([Some(10), Some(20)]),
        )]);
        let names = HashMap::new();
        let refs = HashMap::new();
        let mut projection = RadioProjection {
            radio_containers: &containers,
            native_radio_containers: &native,
            radio_container_names: &names,
            referenced: &refs,
            radio_group: &key,
            radio_groups: HashMap::new(),
        };
        let mut fields = Vec::new();
        let mut walls = Vec::new();
        let mut questions = 0;
        for node in 1..=2 {
            assert!(projection
                .project(
                    &control(node, Some("response")),
                    identity(node, "Option", "group", false, false),
                    &mut fields,
                    &mut walls,
                    &mut questions,
                    |_| unreachable!()
                )
                .is_none());
        }
        assert_eq!(questions, 0);
        assert_eq!(fields.len(), 1);
        assert!(fields[0].sensitive);
        assert_eq!(
            fields[0].label,
            "Radio question spans multiple visible groups"
        );
        assert_eq!(walls.len(), 1);
        assert!(walls[0].contains("spans multiple visible groups"));
    }
}

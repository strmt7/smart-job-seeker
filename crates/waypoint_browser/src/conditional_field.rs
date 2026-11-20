//! Read-only native proof for a same-document conditional field transition.
use super::*;
use waypoint_applications::form_mapping::FormFieldType;

impl CdpDriver {
    pub(super) fn recorded_field_backend(&mut self, selector: &str) -> Result<u64, DriverError> {
        let node = self
            .node_id(selector)?
            .ok_or_else(|| DriverError("The inspected field disappeared".into()))?;
        self.backend_node_id(node)
    }

    pub(super) fn backend_node_id(&mut self, node: u64) -> Result<u64, DriverError> {
        let described = self
            .cdp
            .call("DOM.describeNode", json!({"nodeId":node}))
            .map_err(derr)?;
        described
            .pointer("/node/backendNodeId")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or_else(|| DriverError("The control's native identity is unavailable".into()))
    }

    pub(super) fn recorded_empty_optional_fields<'a>(
        &mut self,
        form: &'a LiveForm,
    ) -> HashSet<&'a str> {
        form.schema
            .fields
            .iter()
            .filter(|field| {
                !field.required
                    && !field.sensitive
                    && matches!(
                        field.field_type,
                        FormFieldType::Text | FormFieldType::Email | FormFieldType::TextArea
                    )
            })
            .filter(|field| {
                self.native_text_snapshot(&field.selector)
                    .is_ok_and(|snapshot| snapshot.value.is_empty())
            })
            .map(|field| field.selector.as_str())
            .collect()
    }
}

pub(super) fn conditional_recorded_form(
    before: &LiveForm,
    after: &LiveForm,
    empty_optional: &HashSet<&str>,
) -> bool {
    use std::collections::BTreeMap;
    if !before.shares_inspected_native_scope(after)
        || before.walls != after.walls
        || before.schema.origin != after.schema.origin
        || before.schema.steps != after.schema.steps
        || before.schema.multi_step != after.schema.multi_step
    {
        return false;
    }
    let first: BTreeMap<_, _> = before
        .schema
        .fields
        .iter()
        .map(|field| (field.selector.as_str(), field))
        .collect();
    let next: BTreeMap<_, _> = after
        .schema
        .fields
        .iter()
        .map(|field| (field.selector.as_str(), field))
        .collect();
    first.len() == before.schema.fields.len()
        && next.len() == after.schema.fields.len()
        && next.keys().any(|selector| !first.contains_key(selector))
        && first
            .iter()
            .all(|(selector, field)| match next.get(selector) {
                Some(current) => current == field,
                None => empty_optional.contains(selector) && !field.required && !field.sensitive,
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_applications::form_mapping::{FormField, FormSchema};

    fn field(selector: &str) -> FormField {
        serde_json::from_value(json!({"selector":selector,"label":"Profile name",
            "field_type":"text","required":true,"sensitive":false}))
        .unwrap()
    }
    fn inspected(fields: Vec<FormField>, scope: Option<&str>) -> LiveForm {
        LiveForm::from_scoped_inspection(
            FormSchema {
                origin: "https://fixture.invalid".into(),
                fields,
                multi_step: false,
                steps: 1,
            },
            vec![],
            vec![],
            scope.map(str::to_owned),
        )
    }
    fn additive_recorded_form(before: &LiveForm, after: &LiveForm) -> bool {
        conditional_recorded_form(before, after, &HashSet::new())
    }

    #[test]
    fn replacement_needs_a_new_field_and_observed_empty_optional_input() {
        let required = field("#country");
        let optional = FormField {
            required: false,
            ..field("#routing")
        };
        let before = inspected(vec![required.clone(), optional.clone()], Some("scope"));
        let replacement = inspected(vec![required.clone(), field("#city")], Some("scope"));
        let empty = HashSet::from(["#routing"]);
        assert!(conditional_recorded_form(&before, &replacement, &empty));
        assert!(!conditional_recorded_form(
            &before,
            &replacement,
            &HashSet::new()
        ));
        let removal = inspected(vec![required.clone()], Some("scope"));
        assert!(!conditional_recorded_form(&before, &removal, &empty));
        let renamed = inspected(
            vec![
                required,
                FormField {
                    label: "City".into(),
                    ..optional
                },
            ],
            Some("scope"),
        );
        assert!(!conditional_recorded_form(&before, &renamed, &empty));
    }
    #[test]
    fn additions_preserve_all_existing_descriptors_and_current_scope() {
        let before = inspected(vec![field("#first")], Some("native-a"));
        let after = inspected(vec![field("#first"), field("#second")], Some("native-a"));
        assert!(additive_recorded_form(&before, &after));
        assert!(!additive_recorded_form(&before, &before));
        assert!(!additive_recorded_form(&after, &before));
        for changed in ["label", "selector", "required", "sensitive", "context"] {
            let mut value = serde_json::to_value(&after.schema.fields[0]).unwrap();
            value[changed] = match changed {
                "required" => json!(false),
                "sensitive" => json!(true),
                "context" => {
                    json!({"sections":[{"id":"other","label":"Another person","inferred":false}]})
                }
                _ => json!("different"),
            };
            let mut candidate = after.clone();
            candidate.schema.fields[0] = serde_json::from_value(value).unwrap();
            // Reconstruct inspection rather than credit stale manufactured evidence.
            let candidate = inspected(candidate.schema.fields, Some("native-a"));
            assert!(!additive_recorded_form(&before, &candidate), "{changed}");
        }
    }
    #[test]
    fn missing_stale_changed_or_duplicate_evidence_cannot_continue() {
        let before = inspected(vec![field("#first")], Some("native-a"));
        let after = inspected(vec![field("#first"), field("#second")], Some("native-a"));
        let changed = inspected(after.schema.fields.clone(), Some("native-b"));
        assert!(!additive_recorded_form(&before, &changed));
        assert!(!additive_recorded_form(
            &before,
            &inspected(after.schema.fields.clone(), None)
        ));
        let mut stale = after.clone();
        stale.schema.fields.push(field("#third"));
        assert!(!additive_recorded_form(&before, &stale));
        let mut duplicate = after.schema.fields.clone();
        duplicate.push(field("#first"));
        assert!(!additive_recorded_form(
            &before,
            &inspected(duplicate, Some("native-a"))
        ));
        let mut wall = after;
        wall.walls.push("Uninspected scope".into());
        assert!(!additive_recorded_form(&before, &wall));
    }
}

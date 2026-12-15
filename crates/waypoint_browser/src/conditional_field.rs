//! Read-only native proof for a same-document conditional field transition.
use super::*;
use waypoint_applications::form_mapping::{FormField, FormFieldType};

#[derive(Default)]
pub(super) struct RecordedChoiceState<'a> {
    empty_optional_text: HashSet<&'a str>,
    empty_selects: HashMap<&'a str, EmptyRecordedSelect>,
}

#[derive(Clone, Copy)]
enum EmptyRecordedSelect {
    Available(u64),
    Pending(u64),
}

impl EmptyRecordedSelect {
    fn backend(self) -> u64 {
        match self {
            Self::Available(backend) | Self::Pending(backend) => backend,
        }
    }

    fn has_options(self) -> bool {
        matches!(self, Self::Available(_))
    }
}

#[cfg(windows)]
#[derive(Default)]
pub(super) struct RequiredChoiceProgress {
    pub(super) refreshed: bool,
    pub(super) awaiting_refresh: bool,
    pub(super) awaiting_replacement_readback: bool,
}

#[cfg(windows)]
impl RecordedChoiceState<'_> {
    /// Iterates required fields whose exact selectors occur in the retained empty-choice
    /// observation, in form order.
    pub(super) fn watched_required_choices<'a>(
        &'a self,
        form: &'a LiveForm,
    ) -> impl Iterator<Item = &'a FormField> + 'a {
        form.schema.fields.iter().filter(|field| {
            field.required && self.empty_selects.contains_key(field.selector.as_str())
        })
    }
}

impl CdpDriver {
    #[cfg(windows)]
    /// Compares prior and current schemas and rechecks the watched empty dropdowns, returning
    /// refresh and replacement-readback progress flags.
    /// # Errors
    /// Reports an answer appearing unexpectedly or unavailable native empty-selection readback.
    pub(super) fn recorded_required_choice_progress(
        &mut self,
        before: &LiveForm,
        after: &LiveForm,
        choices: &RecordedChoiceState<'_>,
    ) -> Result<RequiredChoiceProgress, DriverError> {
        let mut progress = RequiredChoiceProgress::default();
        for field in choices.watched_required_choices(before) {
            let selector = field.selector.as_str();
            let initial = choices.empty_selects[selector];
            let changed = after
                .schema
                .fields
                .iter()
                .find(|current| current.selector == selector)
                .is_some_and(|current| option_refresh(field, current));
            let current = self.recorded_empty_select(selector).map_err(|_| DriverError(
                "An empty required dropdown gained an answer or could not be observed during catalog loading; review the dependent fields".into()
            ))?;
            let refreshed = changed && current.has_options();
            progress.refreshed |= refreshed;
            progress.awaiting_refresh |= !refreshed;
            // The schema and native selection observations are separate. A
            // remount between them needs another inspection within the deadline.
            progress.awaiting_replacement_readback |=
                current.backend() != initial.backend() && !refreshed;
        }
        Ok(progress)
    }

    #[cfg(windows)]
    /// Returns the current observed loading indicator state for the given native control. Does not
    /// change the field.
    /// # Errors
    /// Reports missing control, protocol failure or unavailable loading observation.
    pub(super) fn recorded_choice_loading(&mut self, backend: u64) -> Result<bool, DriverError> {
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"backendNodeId":backend}))
            .map_err(derr)?;
        let object = resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                DriverError("The saved control disappeared while checking loading state".into())
            })?;
        let observed = self.cdp.call("Runtime.callFunctionOn", json!({"objectId":object,"functionDeclaration":r#"function() {
            if (!this.isConnected) return null;
            const busy = '[aria-busy="true" i]';
            if (this.closest(busy)) return true;
            const root = this.form || this.closest('form,[role="form" i],main,[role="main" i]') || this.getRootNode();
            const controls = 'input:not([type="hidden" i]),select,textarea,[role="combobox" i],[role="listbox" i],[role="radiogroup" i],[contenteditable]';
            for (const element of root.querySelectorAll(busy)) {
                if (element.closest('[hidden],[aria-hidden="true" i]')) continue;
                if (element.matches(controls) || element.querySelector(controls)) return true;
            }
            return false;
        }"#,"returnByValue":true}));
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let observed = observed.map_err(derr)?;
        released.map_err(derr)?;
        observed
            .pointer("/result/value")
            .and_then(Value::as_bool)
            .filter(|_| observed.get("exceptionDetails").is_none())
            .ok_or_else(|| {
                DriverError("The saved form's loading state could not be verified".into())
            })
    }

    /// Resolves the exact field selector and returns its current positive backend node identity.
    /// # Errors
    /// Reports missing field or unavailable native identity.
    pub(super) fn recorded_field_backend(&mut self, selector: &str) -> Result<u64, DriverError> {
        let node = self
            .node_id(selector)?
            .ok_or_else(|| DriverError("The inspected field disappeared".into()))?;
        self.backend_node_id(node)
    }

    /// Returns the positive backend node identity for the current native node.
    /// # Errors
    /// Reports protocol or unavailable identity failure.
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

    /// Collects the current empty dropdown and optional text observations for the supplied form,
    /// excluding sensitive fields and the changing selector. Unavailable reads are omitted.
    pub(super) fn recorded_choice_state<'a>(
        &mut self,
        form: &'a LiveForm,
        changing: &str,
    ) -> RecordedChoiceState<'a> {
        let mut state = RecordedChoiceState::default();
        for field in &form.schema.fields {
            let selector = field.selector.as_str();
            if field.sensitive || selector == changing {
                continue;
            }
            match field.field_type {
                FormFieldType::Select { .. } => {
                    if let Ok(select) = self.recorded_empty_select(selector) {
                        state.empty_selects.insert(selector, select);
                    }
                }
                FormFieldType::Text | FormFieldType::Email | FormFieldType::TextArea
                    if !field.required
                        && self
                            .native_text_snapshot(selector)
                            .is_ok_and(|value| value.value.is_empty()) =>
                {
                    state.empty_optional_text.insert(selector);
                }
                _ => {}
            }
        }
        state
    }

    fn recorded_empty_select(
        &mut self,
        selector: &str,
    ) -> Result<EmptyRecordedSelect, DriverError> {
        let backend = self.recorded_field_backend(selector)?;
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"backendNodeId": backend}))
            .map_err(derr)?;
        let object = resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .ok_or_else(|| DriverError("Choice state is unavailable".into()))?;
        let result = self.cdp.call("Runtime.callFunctionOn", json!({"objectId":object,"functionDeclaration":r#"function() {
            if (!(this instanceof HTMLSelectElement) || !this.isConnected || this.multiple ||
                this.matches(':disabled') || !this.getClientRects().length ||
                getComputedStyle(this).visibility !== 'visible' ||
                this.closest('[inert],[aria-disabled="true" i],[aria-readonly="true" i],[aria-hidden="true" i]')) return null;
            if (this.selectedIndex !== -1 && !(this.required && this.validity.valueMissing)) return null;
            return Array.from(this.options).some(option =>
                option.value !== '' && option.label.trim() && !option.matches(':disabled') &&
                !option.closest('[hidden],[inert],[aria-disabled="true" i],[aria-readonly="true" i],[aria-hidden="true" i]'));
        }"#,"returnByValue":true}));
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let result = result.map_err(derr)?;
        released.map_err(derr)?;
        match result
            .pointer("/result/value")
            .and_then(Value::as_bool)
            .filter(|_| result.get("exceptionDetails").is_none())
        {
            Some(true) => Ok(EmptyRecordedSelect::Available(backend)),
            Some(false) => Ok(EmptyRecordedSelect::Pending(backend)),
            None => Err(DriverError(
                "Choice has a value or cannot be inspected".into(),
            )),
        }
    }

    /// Returns whether the new form satisfies the retained conditional-change contract against
    /// prior scope and empty-field observations, including the separately verified backed dropdown
    /// when supplied. Does not perform the edit.
    pub(super) fn recorded_conditional_form(
        &mut self,
        before: &LiveForm,
        after: &LiveForm,
        choice: &RecordedChoiceState<'_>,
        backed_dropdown: Option<&str>,
    ) -> bool {
        conditional_recorded_form(before, after, &choice.empty_optional_text, |field| {
            let selector = field.selector.as_str();
            if backed_dropdown == Some(selector) && after.schema.fields.iter().any(|field| {
                field.selector == selector
                    && matches!(&field.field_type, FormFieldType::Select { options } if options.is_empty())
            }) {
                // The edited dropdown replaced its mounted catalog with a
                // closed control whose selected code was read back separately.
                return true;
            }
            choice.empty_selects.get(selector).is_some_and(|initial| {
                self.recorded_empty_select(selector).is_ok_and(|current| {
                    // This branch is only for a changed catalog on the same
                    // question. An empty remount gets a fresh plan and target.
                    current.backend() == initial.backend()
                        || (field.required && current.has_options())
                })
            })
        })
    }
}

fn option_refresh(before: &FormField, after: &FormField) -> bool {
    if before.sensitive
        || !matches!(before.field_type, FormFieldType::Select { .. })
        || !matches!(after.field_type, FormFieldType::Select { .. })
        || before.field_type == after.field_type
    {
        return false;
    }
    FormField {
        field_type: after.field_type.clone(),
        ..before.clone()
    } == *after
}

/// Identify a strict addition and return the original hidden count for
/// independent native verification. If any required controls were hidden,
/// at least one must become visible. Only typed hidden warnings can remain.
pub fn review_addition(before: &LiveForm, after: &LiveForm) -> Option<usize> {
    let count = before.hidden_required_review_count()?;
    let revealed = count.checked_sub(after.hidden_required_review_count()?)?;
    if after.schema.fields.len() <= before.schema.fields.len() || (count > 0 && revealed == 0) {
        return None;
    }
    let required = |form: &LiveForm| form.schema.fields.iter().filter(|f| f.required).count();
    if required(after).checked_sub(required(before))? < revealed {
        return None;
    }
    conditional_controls(before, after, &HashSet::new(), |_| false).then_some(count)
}

fn conditional_recorded_form(
    before: &LiveForm,
    after: &LiveForm,
    empty_optional: &HashSet<&str>,
    rechecked_empty_select: impl FnMut(&FormField) -> bool,
) -> bool {
    before.walls == after.walls
        && conditional_controls(before, after, empty_optional, rechecked_empty_select)
}

fn conditional_controls(
    before: &LiveForm,
    after: &LiveForm,
    empty_optional: &HashSet<&str>,
    mut rechecked_empty_select: impl FnMut(&FormField) -> bool,
) -> bool {
    use std::collections::BTreeMap;
    if !before.shares_inspected_native_scope(after)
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
    if first.len() != before.schema.fields.len() || next.len() != after.schema.fields.len() {
        return false;
    }
    let mut progressed = next.keys().any(|selector| !first.contains_key(selector));
    for (selector, field) in first {
        match next.get(selector) {
            Some(current) if *current == field => (),
            Some(current) if option_refresh(field, current) && rechecked_empty_select(field) => {
                progressed = true;
            }
            None if empty_optional.contains(selector) && !field.required && !field.sensitive => (),
            _ => return false,
        }
    }
    progressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_applications::form_mapping::FormSchema;

    fn only_questions_added(before: &LiveForm, after: &LiveForm) -> bool {
        review_addition(before, after).is_some()
    }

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
        assert!(conditional_recorded_form(
            &before,
            &replacement,
            &empty,
            |_| false
        ));
        assert!(!conditional_recorded_form(
            &before,
            &replacement,
            &HashSet::new(),
            |_| false,
        ));
        let removal = inspected(vec![required.clone()], Some("scope"));
        assert!(!conditional_recorded_form(
            &before,
            &removal,
            &empty,
            |_| false
        ));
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
        assert!(!conditional_recorded_form(
            &before,
            &renamed,
            &empty,
            |_| false
        ));
    }

    #[test]
    fn only_option_changes_with_a_verified_empty_native_select_can_continue() {
        let parent = field("#country");
        let dependent = FormField {
            label: "City".into(),
            field_type: FormFieldType::Select {
                options: vec!["Old City".into()],
            },
            ..field("#city")
        };
        let before = inspected(vec![parent.clone(), dependent.clone()], Some("scope"));
        let refreshed = FormField {
            field_type: FormFieldType::Select {
                options: vec!["New City".into()],
            },
            ..dependent
        };
        let proof = |field: &FormField| field.selector == "#city";
        let after = inspected(vec![parent.clone(), refreshed.clone()], Some("scope"));
        assert!(conditional_recorded_form(
            &before,
            &after,
            &HashSet::new(),
            proof
        ));
        assert!(!conditional_recorded_form(
            &before,
            &after,
            &HashSet::new(),
            |_| false
        ));
        let relabelled = inspected(
            vec![
                parent,
                FormField {
                    label: "Citizenship".into(),
                    ..refreshed
                },
            ],
            Some("scope"),
        );
        assert!(!conditional_recorded_form(
            &before,
            &relabelled,
            &HashSet::new(),
            proof
        ));
    }
    #[test]
    fn additions_preserve_hidden_review_count_and_reject_other_barriers() {
        use waypoint_applications::driver::CompletionReview::{
            ChallengeSupportReference, HiddenRequiredControl,
        };
        let first = inspected(vec![field("#old")], None);
        let after = inspected(vec![field("#old"), field("#new")], None);
        let with =
            |barriers, reviews| LiveForm::from_inspection(first.schema.clone(), barriers, reviews);
        let before = with(vec![], vec![HiddenRequiredControl, HiddenRequiredControl]);
        assert_eq!(before.walls.len(), 1);
        assert_eq!(before.hidden_required_review_count(), Some(2));
        assert_eq!(review_addition(&before, &after), None);
        let remaining = |reviews| LiveForm::from_inspection(after.schema.clone(), vec![], reviews);
        let middle = remaining(vec![HiddenRequiredControl]);
        assert_eq!(review_addition(&before, &middle), Some(2));
        let end = inspected(vec![field("#old"), field("#new"), field("#last")], None);
        assert_eq!(review_addition(&middle, &end), Some(1));
        for blocked in [
            remaining(vec![HiddenRequiredControl, HiddenRequiredControl]),
            remaining(vec![ChallengeSupportReference]),
            remaining(vec![ChallengeSupportReference, HiddenRequiredControl]),
            LiveForm::from_inspection(after.schema.clone(), middle.walls.clone(), vec![]),
        ] {
            assert_eq!(review_addition(&before, &blocked), None);
        }
        assert_eq!(review_addition(&first, &middle), None);
        // Schema alone cannot prove which nodes were revealed.
        assert!(!conditional_recorded_form(
            &before,
            &after,
            &HashSet::new(),
            |_| false
        ));
        let before = with(vec![], vec![HiddenRequiredControl]);
        assert_eq!(review_addition(&before, &after), Some(1));
        let mut optional = field("#optional");
        optional.required = false;
        assert_eq!(
            review_addition(&before, &inspected(vec![field("#old"), optional], None)),
            None
        );
        for other in [
            with(
                vec![],
                vec![HiddenRequiredControl, ChallengeSupportReference],
            ),
            with(before.walls.clone(), vec![]),
            with(
                vec!["unexpected dialog".to_string()],
                vec![HiddenRequiredControl],
            ),
        ] {
            assert!(!only_questions_added(&other, &after));
        }
    }

    #[test]
    fn additions_preserve_all_existing_descriptors_and_current_scope() {
        let before = inspected(vec![field("#first")], Some("native-a"));
        let after = inspected(vec![field("#first"), field("#second")], Some("native-a"));
        assert!(only_questions_added(&before, &after));
        assert!(!only_questions_added(&before, &before));
        assert!(!only_questions_added(&after, &before));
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
            assert!(!only_questions_added(&before, &candidate), "{changed}");
        }
    }
    #[test]
    fn missing_stale_changed_or_duplicate_evidence_cannot_continue() {
        let before = inspected(vec![field("#first")], Some("native-a"));
        let after = inspected(vec![field("#first"), field("#second")], Some("native-a"));
        let changed = inspected(after.schema.fields.clone(), Some("native-b"));
        assert!(!only_questions_added(&before, &changed));
        assert!(!only_questions_added(
            &before,
            &inspected(after.schema.fields.clone(), None)
        ));
        let mut stale = after.clone();
        stale.schema.fields.push(field("#third"));
        assert!(!only_questions_added(&before, &stale));
        let mut duplicate = after.schema.fields.clone();
        duplicate.push(field("#first"));
        assert!(!only_questions_added(
            &before,
            &inspected(duplicate, Some("native-a"))
        ));
        let mut wall = after;
        wall.walls.push("Uninspected scope".into());
        assert!(!only_questions_added(&before, &wall));
    }
}

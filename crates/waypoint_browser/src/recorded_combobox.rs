//! A select-only control in a recorded form, with a same-document listbox.
use super::{derr, CdpDriver, ClickGuard, DriverError, RecordedChoiceTarget, CHOICE_LIST_RESOLVER};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use waypoint_applications::driver::SelectSnapshot;

/// Recognizes candidates in an owned replay. The rendered owner and list still need validation.
pub(super) fn select_only_combobox(tag: &str, attrs: &HashMap<String, String>) -> bool {
    let attr_eq = |key, value: &str| {
        attrs
            .get(key)
            .is_some_and(|attr| attr.eq_ignore_ascii_case(value))
    };
    let present = |key| attrs.get(key).is_some_and(|s| !s.trim().is_empty());
    attr_eq("role", "combobox")
        && (present("aria-labelledby") || present("aria-label"))
        && match tag {
            "button" => attr_eq("type", "button"),
            "div" | "span" => {
                attr_eq("tabindex", "0")
                    && present("aria-controls")
                    && matches!(
                        attrs.get("aria-expanded").map(String::as_str),
                        Some("true" | "false")
                    )
            }
            _ => false,
        }
}

// Shared by observation and both click guards. A button can mount its list on demand.
// A focusable non-button also needs the list itself to prove the relationship.
pub(super) const SELECT_OWNER: &str = r#"const selectOwner = owner => {
    if (!owner.isConnected || owner.isContentEditable || owner.matches(':disabled')
        || !owner.matches('[role="combobox" i]')
        || !(owner.getAttribute('aria-labelledby') || owner.getAttribute('aria-label') || '').trim()
        || owner.closest('[inert], [aria-disabled="true" i], [aria-readonly="true" i]')
        || ![null, 'listbox'].includes(owner.getAttribute('aria-haspopup'))
        || ![null, 'none'].includes(owner.getAttribute('aria-autocomplete'))) return false;
    const id = singleChoiceListId(owner);
    if (!id) return false;
    const root = owner.getRootNode(), ref = CSS.escape(id);
    const owners = root.querySelectorAll('[aria-controls~="' + ref + '"], [aria-owns~="' + ref + '"]');
    if (owners.length !== 1 || owners[0] !== owner) return false;
    if (owner.matches('button[type="button" i]')) return true;
    if (!owner.matches('div[tabindex="0"], span[tabindex="0"]') || owner.hasAttribute('disabled')
        || owner.hasAttribute('contenteditable') || owner.getAttribute('aria-controls')?.trim() !== id) return false;
    const list = resolveChoiceList(owner);
    if (!list || list.contains(owner) || owner.contains(list) || !list.querySelector('[role="option"]')
        || list.matches('[aria-multiselectable="true" i]')) return false;
    const labelled = owner.getAttribute('aria-labelledby');
    if (labelled !== null) {
        if (labelled.length > 512) return false;
        const refs = labelled.trim().split(/\s+/);
        if (refs.length > 16 || new Set(refs).size !== refs.length) return false;
        for (const id of refs) {
            if (!id) return false;
            const labels = root.querySelectorAll('#' + CSS.escape(id));
            if (labels.length !== 1 || owner.contains(labels[0]) || !labels[0].textContent.trim()) return false;
        }
    }
    const interactive = 'a[href], button, input, textarea, select, summary, label, [contenteditable], [role="button" i], [role="link" i], [role="combobox" i]';
    return !owner.parentElement?.closest(interactive) && !owner.querySelector(interactive + ', [tabindex]')
        && !list.closest(interactive) && !list.querySelector(interactive);
};
// A second row can acquire the requested code while the original row stays unchanged.
// Resolve the entire mounted catalog again at dispatch, including disabled aliases.
const recordedOptions = (list, expanded) => {
    if (list.closest('select') || list.matches('[aria-multiselectable="true" i]')) return null;
    const items = list.querySelectorAll('[role="option"]');
    if (items.length > 300) return null;
    const normalize = value => (value || '').trim().replace(/\s+/g, ' ');
    const options = [], labels = new Set(), values = new Set();
    for (const [index, option] of items.entries()) {
        const text = normalize(expanded ? option.innerText : option.textContent);
        const label = normalize(option.getAttribute('aria-label') || text);
        const value = option.getAttribute('data-value') ?? option.getAttribute('value') ?? label;
        if (option.closest('[role="listbox"]') !== list || !label || label !== text || label.length > 200
            || !value || value.length > 500 || labels.has(label.toLowerCase()) || values.has(value)) return null;
        labels.add(label.toLowerCase());
        values.add(value);
        const hidden = option.closest('[hidden],[inert],[aria-hidden="true" i]');
        options.push({selection:{index,label,value},
            disabled:option.matches(':disabled') || !!option.closest('[aria-disabled="true" i]')
                || (hidden !== list && list.contains(hidden)),
            selected:option.matches('[aria-selected="true" i]')});
    }
    return options;
};"#;

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(super) struct RecordedCombobox {
    popup: String,
    expanded: bool,
    display: String,
    busy: bool,
    list_visible: bool,
    backing: Option<ComboboxBacking>,
    options: Vec<RecordedComboboxOption>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ComboboxBacking {
    name: String,
    value: String,
}

pub(super) struct RecordedComboboxSelection {
    pub(super) option: SelectSnapshot,
    backend: u64,
    popup: String,
    backing_name: Option<String>,
}

impl RecordedComboboxSelection {
    /// Returns whether the stored selection proof includes a backing field identity.
    pub(super) fn has_backing(&self) -> bool {
        self.backing_name.is_some()
    }

    fn matches(&self, choice: &RecordedCombobox) -> bool {
        if choice.busy
            || choice.expanded
            || choice.popup != self.popup
            || choice.display != self.option.label
        {
            return false;
        }
        self.backing_matches(choice)
            && (choice.selected() == Some(&self.option)
                || (self.has_backing() && choice.needs_options()))
    }

    fn backing_matches(&self, choice: &RecordedCombobox) -> bool {
        self.backing_name.as_ref().is_none_or(|name| {
            choice
                .backing
                .as_ref()
                .is_some_and(|backing| &backing.name == name && backing.value == self.option.value)
        })
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct RecordedComboboxOption {
    selection: SelectSnapshot,
    selected: bool,
    disabled: bool,
}

impl RecordedCombobox {
    /// Returns whether the observed dropdown is closed, has no visible list and contains no
    /// observed options.
    pub(super) fn needs_options(&self) -> bool {
        !self.expanded && !self.list_visible && self.options.is_empty()
    }

    /// Returns enabled option labels in observation order; does not open the list.
    pub(super) fn labels(&self) -> Vec<String> {
        self.options
            .iter()
            .filter(|option| !option.disabled)
            .map(|option| option.selection.label.clone())
            .collect()
    }

    /// Borrows the uniquely selected enabled option of a closed dropdown only when its label
    /// matches the display and any observed backing value agrees.
    pub(super) fn selected(&self) -> Option<&SelectSnapshot> {
        if self.expanded {
            return None;
        }
        let mut selected = self.options.iter().filter(|option| option.selected);
        let option = selected.next()?;
        (selected.next().is_none()
            && !option.disabled
            && option.selection.label == self.display
            && self
                .backing
                .as_ref()
                .is_none_or(|backing| backing.value == option.selection.value))
        .then_some(&option.selection)
    }
}

/// Returns the shared manual-review error for an unverified recorded dropdown or selection.
pub(super) fn review_combobox() -> DriverError {
    DriverError(
        "The saved dropdown or its selection could not be verified; review it manually".into(),
    )
}

impl CdpDriver {
    /// Reads the bounded native observation for `node`, returning None when the element or list
    /// relationship does not qualify. Does not change a field.
    /// # Errors
    /// Reports native protocol, missing observation or decoding failure.
    pub(super) fn read_recorded_combobox(
        &mut self,
        node: u64,
    ) -> Result<Option<RecordedCombobox>, DriverError> {
        let result = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":node}))
            .map_err(derr)?;
        let object = result
            .pointer("/object/objectId")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(review_combobox)?;
        let observation = self.cdp.call("Runtime.callFunctionOn", json!({
            "objectId":object,
            "returnByValue":true,
            "functionDeclaration":r#"function() {
                /*CHOICE_LIST_RESOLVER*/
                /*RECORDED_SELECT_OWNER*/
                if (!selectOwner(this)) return null;
                const state = this.getAttribute('aria-expanded');
                if (!['true', 'false'].includes(state)) return null;
                const expanded = state === 'true', list = resolveChoiceList(this);
                const normalize = value => (value || '').trim().replace(/\s+/g, ' ');
                const display = normalize(this.innerText);
                if (display.length > 200) return null;
                // A same-form name explicitly links the select-only button
                // to one successful hidden input. A label match alone could
                // bind an unrelated value, especially with repeated questions.
                const owner = this instanceof HTMLButtonElement ? this.form : null, name = this.name;
                const named = owner && name && name.length <= 160 ? owner.elements.namedItem(name) : null;
                const peers = named instanceof RadioNodeList
                    ? Array.from(named).filter(peer => peer !== this && peer.name === name) : [];
                const input = peers.length === 1 ? peers[0] : null;
                const backing = input instanceof HTMLInputElement && input.type === 'hidden'
                    && input.form === owner && !input.matches(':disabled') && input.value.length <= 500
                    ? {name, value:input.value} : null;
                const loading = '[aria-busy="true" i]';
                const busy = !!(this.closest(loading) || list?.closest(loading));
                const related = singleChoiceListId(this);
                if (!list) {
                    if (!related || this.getRootNode().querySelectorAll('#' + CSS.escape(related)).length) return null;
                    return {popup:related, expanded, display, busy, list_visible:false, backing, options:[]};
                }
                const options = recordedOptions(list, expanded);
                if (!options || (!options.length && related !== list.id)) return null;
                const bounds = list.getBoundingClientRect(), style = getComputedStyle(list);
                const list_visible = bounds.width > 0 && bounds.height > 0 && style.visibility === 'visible'
                    && Number(style.opacity) > 0 && !list.closest('[aria-hidden="true" i],[hidden],[inert]');
                return {popup:list.id, expanded, display, busy, list_visible, backing, options};
            }"#.replace("/*CHOICE_LIST_RESOLVER*/", CHOICE_LIST_RESOLVER)
                .replace("/*RECORDED_SELECT_OWNER*/", SELECT_OWNER)
        }));
        let released = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
        let observation = observation.map_err(derr)?;
        released.map_err(derr)?;
        let value = observation
            .pointer("/result/value")
            .ok_or_else(review_combobox)?;
        serde_json::from_value(value.clone()).map_err(|_| review_combobox())
    }

    /// Resolves the supplied selector and reads its native recorded dropdown observation. None
    /// means the rendered observation did not qualify.
    /// # Errors
    /// Reports missing selector, native protocol or decoding failure.
    pub(super) fn recorded_combobox_at(
        &mut self,
        selector: &str,
    ) -> Result<Option<RecordedCombobox>, DriverError> {
        let node = self.node_id(selector)?.ok_or_else(review_combobox)?;
        self.read_recorded_combobox(node)
    }

    #[cfg(windows)]
    /// Reads options through the existing guarded toggle in an owned recorded form. Returns
    /// enabled labels and whether the list stays open; `stable` checks page stability during the
    /// operation.
    /// # Errors
    /// Refuses changed identity/state, an unqualified recorded form, failed guarded toggle,
    /// unstable observation or load timeout. May leave the list open on failure.
    pub(super) fn load_recorded_combobox_options(
        &mut self,
        target: RecordedChoiceTarget<'_>,
        original: &RecordedCombobox,
        mut stable: impl FnMut(&mut Self) -> Result<bool, DriverError>,
    ) -> Result<(Vec<String>, bool), DriverError> {
        self.require_recorded_frames()?;
        let selector = target.selector;
        let backend = target.question.control;
        let owner = |driver: &mut Self| {
            let node = driver.node_id(selector)?.ok_or_else(review_combobox)?;
            (driver.backend_node_id(node)? == backend)
                .then_some(node)
                .ok_or_else(review_combobox)
        };
        if !original.needs_options() || original.busy || !stable(self)? {
            return Err(review_combobox());
        }
        let node = owner(self)?;
        if self.read_recorded_combobox(node)?.as_ref() != Some(original) {
            return Err(review_combobox());
        }
        let mut toggle =
            |driver: &mut Self, expanded: bool| -> Result<RecordedCombobox, DriverError> {
                let node = owner(driver)?;
                driver.click_node_guarded(
                    node,
                    selector,
                    ClickGuard::RecordedCombobox {
                        popup: &original.popup,
                        expanded: !expanded,
                        target,
                    },
                )?;
                let deadline = Instant::now() + driver.load_wait;
                loop {
                    let settled = stable(driver)?;
                    let node = owner(driver)?;
                    let current = driver
                        .read_recorded_combobox(node)?
                        .ok_or_else(review_combobox)?;
                    if current.popup != original.popup
                        || current.display != original.display
                        || current.backing != original.backing
                        || current.options.iter().any(|option| option.selected)
                    {
                        return Err(review_combobox());
                    }
                    if settled
                        && !current.busy
                        && current.expanded == expanded
                        && current.list_visible == expanded
                    {
                        if current.options.iter().any(|option| !option.disabled) {
                            return Ok(current);
                        }
                        if !expanded {
                            return Err(review_combobox());
                        }
                    }
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(DriverError(
                        "The saved dropdown did not finish loading or closing; review it manually"
                            .into(),
                    ));
                    }
                    driver
                        .cdp
                        .pump_checked(remaining.min(Duration::from_millis(100)))
                        .map_err(derr)?;
                }
            };
        let opened = toggle(self, true)?;
        if original
            .backing
            .as_ref()
            .is_some_and(|backing| backing.value.is_empty())
        {
            return Ok((opened.labels(), true));
        }
        let closed = toggle(self, false)?;
        if opened.options != closed.options {
            return Err(review_combobox());
        }
        Ok((closed.labels(), false))
    }

    /// Selects the exact enabled label in the retained original observation through the existing
    /// recorded-form checks, returning its native selection proof. The callback checks ongoing
    /// form state.
    /// # Errors
    /// Refuses changed, ambiguous or unsupported selection/state, failed guarded action or
    /// readback timeout. An error does not establish that no selection occurred.
    pub(super) fn enter_recorded_combobox(
        &mut self,
        target: RecordedChoiceTarget<'_>,
        label: &str,
        original: &RecordedCombobox,
        mut check: impl FnMut(&mut Self, bool) -> Result<(), DriverError>,
    ) -> Result<RecordedComboboxSelection, DriverError> {
        self.require_recorded_frames()?;
        let selector = target.selector;
        let wanted = original
            .options
            .iter()
            .find(|option| !option.disabled && option.selection.label == label)
            .map(|option| &option.selection)
            .ok_or_else(review_combobox)?;
        let backing = original.backing.as_ref();
        if (original.expanded && (backing.is_none() || !original.list_visible))
            || backing.is_some_and(|control| {
                !control.value.is_empty()
                    || original
                        .options
                        .iter()
                        .filter(|option| !option.disabled && option.selection.value == wanted.value)
                        .count()
                        != 1
            })
            || original.busy
            || original.options.iter().any(|option| option.selected)
            || original
                .options
                .iter()
                .any(|option| option.selection.label == original.display)
            || self.recorded_combobox_at(selector)?.as_ref() != Some(original)
        {
            return Err(review_combobox());
        }
        let backend = self.recorded_field_backend(selector)?;
        if backend != target.question.control {
            return Err(review_combobox());
        }
        if !original.expanded {
            self.open_choice_guarded(
                selector,
                ClickGuard::RecordedCombobox {
                    popup: &original.popup,
                    expanded: false,
                    target,
                },
            )?;
        }
        check(self, true)?;
        let opened = self
            .recorded_combobox_at(selector)?
            .ok_or_else(review_combobox)?;
        if !opened.expanded
            || opened.busy
            || opened.popup != original.popup
            || opened.backing != original.backing
            || !opened
                .options
                .get(wanted.index)
                .is_some_and(|option| !option.disabled && option.selection == *wanted)
        {
            return Err(review_combobox());
        }
        let (node, popup) = self.custom_choice_option_node(selector, label)?;
        if popup != opened.popup {
            return Err(review_combobox());
        }
        self.click_node_guarded(
            node,
            "saved dropdown option",
            ClickGuard::ChoiceOption {
                label,
                list_id: &popup,
                owner_selector: selector,
                recorded_selection: Some((wanted, target)),
            },
        )?;
        let proof = RecordedComboboxSelection {
            option: wanted.clone(),
            backend,
            popup,
            backing_name: backing.map(|control| control.name.clone()),
        };
        let deadline = Instant::now() + self.load_wait;
        loop {
            check(self, false)?;
            let Some(after) = self.recorded_combobox_at(selector)? else {
                return Err(review_combobox());
            };
            if proof.matches(&after) {
                return Ok(proof);
            }
            if !after.expanded && !after.busy && !proof.backing_matches(&after) {
                return Err(DriverError(
                    "The saved dropdown's form value differs from the selected option. Review it manually".into(),
                ));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if (!after.expanded && !after.busy) || after.popup != proof.popup || remaining.is_zero()
            {
                return Err(review_combobox());
            }
            self.cdp
                .pump_checked(remaining.min(Duration::from_millis(100)))
                .map_err(derr)?;
        }
    }

    /// Checks current selector identity, visibility and selection against the supplied proof. Does
    /// not reselect the option.
    /// # Errors
    /// Rejects missing, changed or unverified current selection or native read failure.
    pub(super) fn require_recorded_combobox_selection(
        &mut self,
        selector: &str,
        proof: &RecordedComboboxSelection,
    ) -> Result<(), DriverError> {
        let node = self.node_id(selector)?.ok_or_else(review_combobox)?;
        if self.backend_node_id(node)? == proof.backend
            && self.control_visibility_and_path(node)?.0
            && self
                .read_recorded_combobox(node)?
                .is_some_and(|choice| proof.matches(&choice))
        {
            Ok(())
        } else {
            Err(review_combobox())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_select_only_candidates_need_a_name_and_a_non_submit_trigger() {
        let attrs = HashMap::from([
            ("role".into(), "combobox".into()),
            ("aria-label".into(), "Περιοχή".into()),
            ("aria-expanded".into(), "false".into()),
            ("aria-controls".into(), "regions".into()),
            ("tabindex".into(), "0".into()),
        ]);
        for tag in ["div", "span"] {
            assert!(select_only_combobox(tag, &attrs));
            for key in [
                "aria-label",
                "aria-expanded",
                "aria-controls",
                "tabindex",
                "role",
            ] {
                let mut missing = attrs.clone();
                missing.remove(key);
                assert!(!select_only_combobox(tag, &missing));
            }
        }
        for tag in ["button", "input", "select", "a", "label", "textarea"] {
            assert!(!select_only_combobox(tag, &attrs));
        }
        let mut button = attrs;
        button.insert("type".into(), "submit".into());
        assert!(!select_only_combobox("button", &button));
        button.insert("type".into(), "button".into());
        assert!(select_only_combobox("button", &button));
    }
}

//! A select-only control in a recorded form, with a same-document listbox.
use super::{derr, CdpDriver, ClickGuard, DriverError, CHOICE_LIST_RESOLVER};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use waypoint_applications::driver::SelectSnapshot;

pub(super) fn select_only_combobox(tag: &str, attrs: &HashMap<String, String>) -> bool {
    let attr_eq = |key, value: &str| {
        attrs
            .get(key)
            .is_some_and(|attr| attr.eq_ignore_ascii_case(value))
    };
    tag == "button"
        && attr_eq("type", "button")
        && attr_eq("role", "combobox")
        && (attrs.contains_key("aria-labelledby") || attrs.contains_key("aria-label"))
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(super) struct RecordedCombobox {
    popup: String,
    expanded: bool,
    display: String,
    busy: bool,
    list_visible: bool,
    options: Vec<RecordedComboboxOption>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct RecordedComboboxOption {
    selection: SelectSnapshot,
    selected: bool,
    disabled: bool,
}

impl RecordedCombobox {
    pub(super) fn needs_options(&self) -> bool {
        !self.expanded && !self.list_visible && self.options.is_empty()
    }

    pub(super) fn labels(&self) -> Vec<String> {
        self.options
            .iter()
            .filter(|option| !option.disabled)
            .map(|option| option.selection.label.clone())
            .collect()
    }

    pub(super) fn selected(&self) -> Option<&SelectSnapshot> {
        if self.expanded {
            return None;
        }
        let mut selected = self.options.iter().filter(|option| option.selected);
        let option = selected.next()?;
        (selected.next().is_none() && !option.disabled && option.selection.label == self.display)
            .then_some(&option.selection)
    }
}

pub(super) fn review_combobox() -> DriverError {
    DriverError(
        "The saved dropdown or its selection could not be verified; review it manually".into(),
    )
}

impl CdpDriver {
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
                if (!this.isConnected || !this.matches('button[type="button" i][role="combobox" i]')
                    || this.isContentEditable || this.matches(':disabled')
                    || this.closest('[aria-disabled="true" i], [aria-readonly="true" i]')
                    || ![null, 'listbox'].includes(this.getAttribute('aria-haspopup'))
                    || ![null, 'none'].includes(this.getAttribute('aria-autocomplete'))) return null;
                const state = this.getAttribute('aria-expanded');
                if (!['true', 'false'].includes(state)) return null;
                const expanded = state === 'true', list = resolveChoiceList(this);
                const normalize = value => (value || '').trim().replace(/\s+/g, ' ');
                const display = normalize(this.innerText);
                if (display.length > 200) return null;
                const loading = '[aria-busy="true" i]';
                const busy = !!(this.closest(loading) || list?.closest(loading));
                const related = singleChoiceListId(this);
                if (!list) {
                    if (!related || this.getRootNode().querySelectorAll('#' + CSS.escape(related)).length) return null;
                    return {popup:related, expanded, display, busy, list_visible:false, options:[]};
                }
                if (list.closest('select') || list.matches('[aria-multiselectable="true" i]')) return null;
                const items = list.querySelectorAll('[role="option"]');
                if (items.length > 300 || (!items.length && related !== list.id)) return null;
                const options = [], labels = new Set();
                for (const [index, option] of items.entries()) {
                    const text = normalize(state === 'false' ? option.textContent : option.innerText);
                    const label = normalize(option.getAttribute('aria-label') || text);
                    const value = option.getAttribute('data-value') ?? option.getAttribute('value') ?? label;
                    if (option.closest('[role="listbox"]') !== list || !label || label !== text || label.length > 200
                        || !value || value.length > 500 || labels.has(label.toLowerCase())) return null;
                    labels.add(label.toLowerCase());
                    options.push({selection:{index,label,value},
                        disabled:option.matches(':disabled') || !!option.closest('[aria-disabled="true" i]'),
                        selected:option.matches('[aria-selected="true" i]')});
                }
                const bounds = list.getBoundingClientRect(), style = getComputedStyle(list);
                const list_visible = bounds.width > 0 && bounds.height > 0 && style.visibility === 'visible'
                    && Number(style.opacity) > 0 && !list.closest('[aria-hidden="true" i],[hidden],[inert]');
                return {popup:list.id, expanded, display, busy, list_visible, options};
            }"#.replace("/*CHOICE_LIST_RESOLVER*/", CHOICE_LIST_RESOLVER)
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

    pub(super) fn recorded_combobox_at(
        &mut self,
        selector: &str,
    ) -> Result<Option<RecordedCombobox>, DriverError> {
        let node = self.node_id(selector)?.ok_or_else(review_combobox)?;
        self.read_recorded_combobox(node)
    }

    #[cfg(windows)]
    pub(super) fn load_recorded_combobox_options(
        &mut self,
        selector: &str,
        backend: u64,
        original: &RecordedCombobox,
        non_read_before: u64,
        mut stable: impl FnMut(&mut Self) -> Result<bool, DriverError>,
    ) -> Result<Vec<String>, DriverError> {
        self.require_recorded_frames()?;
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
                        non_read_before,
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
        let closed = toggle(self, false)?;
        if opened.options != closed.options {
            return Err(review_combobox());
        }
        Ok(closed.labels())
    }

    pub(super) fn enter_recorded_combobox(
        &mut self,
        selector: &str,
        label: &str,
        original: &RecordedCombobox,
        mut check: impl FnMut(&mut Self, bool) -> Result<(), DriverError>,
    ) -> Result<(), DriverError> {
        self.require_recorded_frames()?;
        let wanted = original
            .options
            .iter()
            .find(|option| !option.disabled && option.selection.label == label)
            .map(|option| &option.selection)
            .ok_or_else(review_combobox)?;
        if original.expanded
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
        self.open_custom_choice(selector)?;
        check(self, true)?;
        let opened = self
            .recorded_combobox_at(selector)?
            .ok_or_else(review_combobox)?;
        if !opened.expanded
            || opened.busy
            || opened.popup != original.popup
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
                recorded_selection: Some(wanted),
            },
        )?;
        let deadline = Instant::now() + self.load_wait;
        loop {
            check(self, false)?;
            let Some(after) = self.recorded_combobox_at(selector)? else {
                return Err(review_combobox());
            };
            if after.selected() == Some(wanted) && after.popup == popup {
                return Ok(());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if !after.expanded || after.popup != popup || remaining.is_zero() {
                return Err(review_combobox());
            }
            self.cdp
                .pump_checked(remaining.min(Duration::from_millis(100)))
                .map_err(derr)?;
        }
    }
}

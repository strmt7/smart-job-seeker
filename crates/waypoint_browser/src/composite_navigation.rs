//! Parent-owned navigation in an isolated saved form with one inline editor.
use super::*;

pub(crate) struct CompositeNavigation<'a> {
    scope: &'a InlineRecordedScope,
    controls: &'a PageControls,
    before: &'a LiveForm,
    verified: &'a [&'a RecordedFieldCapture],
    form: u64,
    pub(crate) button: u64,
}

impl<'a> CompositeNavigation<'a> {
    pub(super) fn bind(
        driver: &mut CdpDriver,
        scope: &'a InlineRecordedScope,
        controls: &'a PageControls,
        before: &'a LiveForm,
        verified: &'a [&'a RecordedFieldCapture],
    ) -> Result<Option<Self>, DriverError> {
        let [(_, frame)] = scope.frames.as_slice() else {
            return Ok(None);
        };
        let [control] = controls.controls.as_slice() else {
            return Ok(None);
        };
        let Some(button) = driver.recorded_section_option_backend(control)? else {
            return Ok(None);
        };
        let Some(form) = shared_form(&driver.document()?, *frame, button) else {
            return Ok(None);
        };
        Ok(Some(Self {
            scope,
            controls,
            before,
            verified,
            form,
            button,
        }))
    }

    /// Revalidate the original owners and answers after pointer movement.
    /// No replacement control can inherit the previous visual decision.
    pub(crate) fn recheck(&self, driver: &mut CdpDriver) -> Result<(), DriverError> {
        if driver.inspect_current()? != *self.before {
            return Err(review());
        }
        for field in self.verified {
            driver.verify_recorded_field(field)?;
        }
        let child = driver.recorded_section_controls(Some(self.scope))?;
        if child.incomplete
            || !child.controls.is_empty()
            || driver.recorded_section_controls(None)? != *self.controls
            || shared_form(&driver.document()?, self.scope.frames[0].1, self.button)
                != Some(self.form)
        {
            return Err(review());
        }
        Ok(())
    }
}

// Traverse only the containing document. Detached controls, explicit form
// overrides, extra editors and independent forms require manual review.
fn shared_form(root: &Value, frame: u64, button: u64) -> Option<u64> {
    let mut pending = vec![(root, None)];
    let mut form = None;
    let mut found_frame = false;
    let mut found_button = false;
    while let Some((node, mut owner)) = pending.pop() {
        let tag = node["nodeName"].as_str()?;
        match tag {
            "FORM" => {
                if form.is_some() {
                    return None;
                }
                form = Some(node["backendNodeId"].as_u64()?);
                owner = form;
            }
            "IFRAME" | "FRAME" => {
                if owner.is_none() || found_frame || node["backendNodeId"] != frame {
                    return None;
                }
                found_frame = true;
            }
            "BUTTON" | "INPUT" | "SELECT" | "TEXTAREA" => {
                let attrs = attributes(node);
                if owner.is_none() || attrs.contains_key("form") {
                    return None;
                }
                if node["backendNodeId"] == button {
                    if found_button
                        || tag != "BUTTON"
                        || !attrs
                            .get("type")
                            .is_some_and(|kind| kind.eq_ignore_ascii_case("button"))
                    {
                        return None;
                    }
                    found_button = true;
                }
            }
            _ => {}
        }
        if let Some(children) = node["children"].as_array() {
            pending.extend(children.iter().map(|child| (child, owner)));
        }
    }
    form.filter(|_| found_frame && found_button)
}

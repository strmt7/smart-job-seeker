//! Parent-owned navigation in an isolated saved form with one inline editor.
use super::*;

pub(crate) struct CompositeNavigation<'a> {
    scope: &'a InlineRecordedScope,
    controls: &'a PageControls,
    before: &'a LiveForm,
    verified: &'a [&'a RecordedFieldCapture],
    owners: Owners,
    pub(crate) button: u64,
}

#[derive(PartialEq, Eq)]
enum Owners {
    SharedForm(u64),
    ChildOnly(Option<u64>),
}

impl<'a> CompositeNavigation<'a> {
    pub(super) fn bind(
        root: &Value,
        scope: &'a InlineRecordedScope,
        controls: &'a PageControls,
        before: &'a LiveForm,
        verified: &'a [&'a RecordedFieldCapture],
        button: u64,
        child_only: bool,
    ) -> Option<Self> {
        let frame = scope.frames.first()?.1;
        if !child_only && (scope.frames.len() != 1 || controls.controls.len() != 1) {
            return None;
        }
        let owners = observe_owners(root, frame, button, child_only)?;
        Some(Self {
            scope,
            controls,
            before,
            verified,
            owners,
            button,
        })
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
        {
            return Err(review());
        }
        let root = driver.document()?;
        let frame = self.scope.frames[0].1;
        let current = observe_owners(
            &root,
            frame,
            self.button,
            matches!(self.owners, Owners::ChildOnly(_)),
        );
        if current.as_ref() != Some(&self.owners) {
            return Err(review());
        }
        Ok(())
    }
}

// The frame and button must have the same nearest form. Only child-only
// editors may have both outside a form. For mixed fields, require every
// containing-page control and a single frame inside the one shared form.
fn observe_owners(root: &Value, frame: u64, button: u64, child_only: bool) -> Option<Owners> {
    let mut pending = vec![(root, None)];
    let mut seen_form = false;
    let (mut frame_owner, mut button_owner) = (None, None);
    while let Some((node, mut owner)) = pending.pop() {
        let tag = node["nodeName"].as_str()?;
        if tag == "FORM" {
            if seen_form && !child_only {
                return None;
            }
            seen_form = true;
            owner = Some(node["backendNodeId"].as_u64()?);
        }
        if node["backendNodeId"] == frame {
            if !matches!(tag, "IFRAME" | "FRAME") || frame_owner.replace(owner).is_some() {
                return None;
            }
        } else if node["backendNodeId"] == button {
            let attrs = attributes(node);
            if button_owner.replace(owner).is_some()
                || attrs.contains_key("form")
                || (!child_only
                    && (tag != "BUTTON"
                        || !attrs
                            .get("type")
                            .is_some_and(|kind| kind.eq_ignore_ascii_case("button"))))
            {
                return None;
            }
        } else if !child_only
            && (matches!(tag, "IFRAME" | "FRAME")
                || (matches!(tag, "BUTTON" | "INPUT" | "SELECT" | "TEXTAREA")
                    && (owner.is_none() || attributes(node).contains_key("form"))))
        {
            return None;
        }
        if let Some(children) = node["children"].as_array() {
            pending.extend(children.iter().map(|child| (child, owner)));
        }
    }
    let form = frame_owner?;
    if button_owner? != form {
        return None;
    }
    if child_only {
        Some(Owners::ChildOnly(form))
    } else {
        Some(Owners::SharedForm(form?))
    }
}

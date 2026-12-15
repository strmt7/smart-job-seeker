//! Native identities used only inside one browser process. CDP frontend
//! node IDs can change on each DOM read. Backend IDs identify the nodes
//! themselves and stay out of the model prompt and portable form schema.
use super::{CdpDriver, Control};
use serde_json::Value;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Document {
    root: u64,
    controls: Vec<u64>,
}

impl Document {
    pub(super) fn new(root: &Value, controls: &[Control]) -> Option<Self> {
        let root = root["backendNodeId"].as_u64().filter(|id| *id != 0)?;
        let controls = controls
            .iter()
            .map(|c| c.backend.filter(|id| *id != 0))
            .collect::<Option<Vec<_>>>()?;
        Some(Self { root, controls })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Snapshot {
    frame: String,
    loader: String,
    documents: Vec<Document>,
    embedded: Option<String>,
}

impl Snapshot {
    pub(super) fn new(
        frame: Option<&str>,
        loader: Option<&str>,
        documents: Vec<Option<Document>>,
        embedded: Option<&str>,
    ) -> Option<Self> {
        if documents.is_empty() {
            return None;
        }
        Some(Self {
            frame: frame.filter(|id| !id.is_empty())?.to_owned(),
            loader: loader.filter(|id| !id.is_empty())?.to_owned(),
            documents: documents.into_iter().collect::<Option<Vec<_>>>()?,
            embedded: embedded.map(str::to_owned),
        })
    }
}

#[derive(Default)]
pub(super) struct Binding {
    pub(super) latest: Option<Snapshot>,
    pinned: Option<Snapshot>,
    active: bool,
}

impl Binding {
    fn pin(&mut self) {
        self.active = true;
        self.pinned.clone_from(&self.latest);
    }

    pub(super) fn changed(&self) -> bool {
        self.active && (self.pinned.is_none() || self.latest != self.pinned)
    }
}

impl CdpDriver {
    /// Pin the most recent inspection when publishing a fresh review.
    /// A missing identity blocks entry and verification until a new
    /// inspection is published. Ordinary rechecks never move the pin.
    pub fn bind_form_review(&mut self) {
        self.review_identity.pin();
    }

    /// Simulate a framework remounting an unfocused input. The fixture
    /// must preserve the native value without assigning an answer.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn replace_rehearsal_control(&mut self) -> Result<(), super::DriverError> {
        use super::{derr, BrowserOwner, DriverError};
        use serde_json::json;
        if !matches!(self.browser, BrowserOwner::Rehearsal(_))
            || self.current_url()? != "https://fixture.invalid/repeated-contacts.html"
        {
            return Err(DriverError("Expected the isolated contact fixture".into()));
        }
        let node = self
            .node_id("#q9")?
            .ok_or_else(|| DriverError("Missing contact input".into()))?;
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":node}))
            .map_err(derr)?;
        let object = resolved["object"]["objectId"]
            .as_str()
            .ok_or_else(|| DriverError("Missing input handle".into()))?;
        let result = self.cdp.call(
            "Runtime.callFunctionOn",
            json!({
                "objectId":object, "returnByValue":true,
                "functionDeclaration":r#"function() {
                if (!(this instanceof HTMLInputElement) || this === document.activeElement ||
                    !this.isConnected || this.form || this.id !== 'q9') return false;
                const next = this.cloneNode(true);
                if (next.value !== this.value) return false;
                this.replaceWith(next);
                return next.isConnected && !this.isConnected && next.value === this.value;
            }"#
            }),
        );
        self.cdp
            .call("Runtime.releaseObject", json!({"objectId":object}))
            .map_err(derr)?;
        if result.map_err(derr)?["result"]["value"] != true {
            return Err(DriverError("Contact replacement failed".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn document(front: u64, backend: u64) -> Option<Document> {
        let input = Control {
            backend: Some(backend),
            node_id: front,
            attrs: [("value".into(), front.to_string())].into(),
            tag: "input".into(),
            options: vec![],
            select_prompt: None,
        };
        Document::new(&json!({"backendNodeId":1}), &[input])
    }

    #[test]
    fn only_a_new_review_accepts_a_replacement() {
        let snapshot = |front, backend| {
            Snapshot::new(
                Some("frame"),
                Some("loader"),
                vec![document(front, backend), document(3, 10)],
                Some("owner"),
            )
            .unwrap()
        };
        let mut binding = Binding {
            latest: Some(snapshot(10, 7)),
            ..Default::default()
        };
        binding.pin();
        binding.latest = Some(snapshot(12, 7));
        assert!(!binding.changed(), "frontend handles and values may change");
        for change in 0..6 {
            let mut next = snapshot(12, 7);
            match change {
                0 => next.frame.push('2'),
                1 => next.loader.push('2'),
                2 => next.documents[0].root += 1,
                3 => next.documents[0].controls[0] += 1,
                4 => next.documents[1].controls[0] += 1,
                _ => next.embedded = None,
            }
            binding.latest = Some(next);
            assert!(binding.changed(), "change {change} must invalidate review");
        }
        binding.pin();
        assert!(!binding.changed());
    }

    #[test]
    fn missing_native_identity_cannot_certify_a_review() {
        assert!(Document::new(&json!({}), &[]).is_none());
        assert!(document(1, 0).is_none());
        assert!(Snapshot::new(Some("f"), None, vec![document(1, 2)], None).is_none());
        assert!(Snapshot::new(Some("f"), Some("l"), vec![document(1, 2), None], None).is_none());
        let mut binding = Binding::default();
        assert!(!binding.changed());
        binding.pin();
        assert!(binding.changed());
        binding.latest = Snapshot::new(Some("f"), Some("l"), vec![document(1, 2)], None);
        assert!(binding.changed());
        binding.pin();
        binding.latest = None;
        assert!(binding.changed());
    }
}

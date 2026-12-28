//! Native identities used only inside one browser process. CDP frontend
//! node IDs can change on each DOM read. Backend IDs identify the nodes
//! themselves and stay out of the model prompt and portable form schema.
use super::{CdpDriver, Control, LiveForm};
use serde_json::Value;
use waypoint_applications::driver::NativeQuestion;

/// Fixed mutation targets in the offline embedded review fixture.
#[cfg(all(windows, feature = "paired-ui-test"))]
pub enum FixtureRemount {
    Question,
    Sidebar,
    Frame,
    Form,
}

/// Short-lived native structure for checking a scan before publication.
/// Keep field values, presentation changes and unrelated siblings out of it.
#[derive(PartialEq, Eq)]
pub(super) struct FormStructure {
    nodes: Vec<BindingNode>,
    prompts: Vec<PromptSource>,
}

#[derive(PartialEq, Eq)]
struct PromptSource {
    tree: u64,
    backend: u64,
    id: Option<String>,
    text: String,
}

// Do not read text from editable descendants of wrapping labels. Nested
// prompt sources are compared independently, so each subtree is read once.
fn prompt_text(root: &Value, sources: &std::collections::HashSet<u64>) -> String {
    let mut text = String::new();
    super::walk(root, false, &mut |node, _| {
        if !std::ptr::eq(node, root)
            && node["backendNodeId"]
                .as_u64()
                .is_some_and(|id| sources.contains(&id))
        {
            return false;
        }
        let tag = node["nodeName"].as_str().unwrap_or("");
        if matches!(
            tag,
            "SCRIPT" | "STYLE" | "NOSCRIPT" | "TEMPLATE" | "INPUT" | "TEXTAREA" | "SELECT"
        ) {
            return false;
        }
        if node["attributes"].as_array().is_some_and(|attrs| {
            attrs.as_chunks::<2>().0.iter().any(|pair| {
                pair[0] == "contenteditable"
                    && !pair[1]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case("false"))
            })
        }) {
            return false;
        }
        if tag == "#text" {
            text.push_str(node["nodeValue"].as_str().unwrap_or(""));
        }
        true
    });
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(PartialEq, Eq)]
struct BindingNode {
    tree: u64,
    form: Option<u64>,
    backend: u64,
    attributes: Vec<(String, String)>,
}

impl FormStructure {
    pub(super) fn read(root: &Value) -> Option<Self> {
        let backend = |node: &Value| node["backendNodeId"].as_u64().filter(|id| *id != 0);
        let mut pending = vec![(root, backend(root)?, None)];
        let mut nodes = Vec::new();
        let mut references = std::collections::HashSet::new();
        let mut candidates = Vec::new();
        while let Some((node, tree, mut form)) = pending.pop() {
            let tag = node["nodeName"].as_str().unwrap_or("");
            let id = node["attributes"].as_array().and_then(|attrs| {
                attrs
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .find(|pair| pair[0] == "id")
                    .and_then(|pair| pair[1].as_str())
            });
            let direct = matches!(tag, "LABEL" | "LEGEND" | "OPTION");
            if direct || id.is_some() {
                candidates.push((tree, node, direct, id));
            }
            let native = matches!(
                tag,
                "FORM"
                    | "INPUT"
                    | "TEXTAREA"
                    | "SELECT"
                    | "FIELDSET"
                    | "LABEL"
                    | "LEGEND"
                    | "OPTION"
                    | "OPTGROUP"
            );
            if native
                || node["attributes"].as_array().is_some_and(|attrs| {
                    attrs.as_chunks::<2>().0.iter().any(|pair| {
                        match (pair[0].as_str(), pair[1].as_str()) {
                            (Some("contenteditable"), Some(value)) => {
                                !value.eq_ignore_ascii_case("false")
                            }
                            (Some("role"), Some(role)) => super::custom_question_role(role),
                            _ => false,
                        }
                    })
                })
            {
                let id = backend(node)?;
                let mut attributes = Vec::new();
                if let Some(attrs) = node["attributes"].as_array() {
                    for pair in attrs.chunks(2) {
                        let name = pair[0].as_str()?;
                        if (tag == "OPTION" && name == "value")
                            || matches!(
                                name,
                                "id" | "form"
                                    | "for"
                                    | "type"
                                    | "name"
                                    | "action"
                                    | "method"
                                    | "target"
                                    | "required"
                                    | "disabled"
                                    | "readonly"
                                    | "role"
                                    | "contenteditable"
                                    | "aria-label"
                                    | "aria-labelledby"
                                    | "aria-describedby"
                                    | "aria-required"
                                    | "placeholder"
                                    | "label"
                            )
                        {
                            let value = pair.get(1)?.as_str()?;
                            if matches!(name, "aria-labelledby" | "aria-describedby") {
                                references
                                    .extend(value.split_ascii_whitespace().map(|id| (tree, id)));
                            }
                            attributes.push((name.to_owned(), value.to_owned()));
                        }
                    }
                    attributes.sort_unstable();
                }
                nodes.push(BindingNode {
                    tree,
                    form,
                    backend: id,
                    attributes,
                });
                if tag == "FORM" {
                    form = Some(id);
                }
            }
            if let Some(child) = node.get("contentDocument").filter(|doc| doc.is_object()) {
                pending.push((child, backend(child)?, None));
            }
            if let Some(roots) = node["shadowRoots"].as_array() {
                for shadow in roots
                    .iter()
                    .rev()
                    .filter(|s| matches!(s["shadowRootType"].as_str(), Some("open" | "closed")))
                {
                    pending.push((shadow, backend(shadow)?, None));
                }
            }
            if let Some(children) = node["children"].as_array() {
                pending.extend(children.iter().rev().map(|child| (child, tree, form)));
            }
        }
        // Resolve forward and backward references within their own document
        // or shadow tree. Identical IDs in a different frame are unrelated.
        let mut sources = std::collections::HashSet::new();
        let mut selected = Vec::new();
        for (tree, node, direct, id) in candidates {
            if direct || id.is_some_and(|id| references.contains(&(tree, id))) {
                let key = backend(node)?;
                sources.insert(key);
                selected.push((tree, key, id, node));
            }
        }
        let prompts = selected
            .into_iter()
            .map(|(tree, backend, id, node)| PromptSource {
                tree,
                backend,
                id: id.map(str::to_owned),
                text: prompt_text(node, &sources),
            })
            .collect();
        Some(Self { nodes, prompts })
    }

    pub(super) fn has_controls(&self) -> bool {
        !self.nodes.is_empty()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Document {
    root: u64,
    pub(super) step: Option<waypoint_domain::Sha256Digest>,
    controls: Vec<u64>,
    owners: Vec<NativeQuestion>,
    fields: Vec<(String, u64, bool)>,
    pub(super) hidden_required: Vec<u64>,
}

impl Document {
    pub(super) fn new(
        root: &Value,
        controls: &[Control],
        form_indices: &std::collections::HashMap<u64, usize>,
    ) -> Option<Self> {
        // Resolve the browser's form association (including external form=)
        // to a native ID. An ordinal alone survives replacement and changes
        // when an unrelated form is inserted. Stay within this DOM root.
        let mut forms = Vec::new();
        if !form_indices.is_empty() {
            let mut pending = vec![root];
            while let Some(node) = pending.pop() {
                if node["nodeName"]
                    .as_str()
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("form"))
                {
                    forms.push(node["backendNodeId"].as_u64().filter(|id| *id != 0));
                }
                if let Some(children) = node["children"].as_array() {
                    pending.extend(children.iter().rev());
                }
            }
        }
        let root = root["backendNodeId"].as_u64().filter(|id| *id != 0)?;
        let mut owners = Vec::with_capacity(controls.len());
        let mut seen = std::collections::HashSet::new();
        for control in controls {
            let id = control.backend.filter(|id| *id != 0 && seen.insert(*id))?;
            let owner = match form_indices.get(&control.node_id) {
                Some(index) => Some((*forms.get(*index)?)?),
                None => None,
            };
            owners.push(NativeQuestion {
                root,
                control: id,
                form: owner,
                name_digest: control
                    .attrs
                    .get("name")
                    .map(|name| waypoint_domain::Sha256Digest::of(name)),
            });
        }
        let controls = owners.iter().map(|question| question.control).collect();
        Some(Self {
            root,
            step: None,
            controls,
            owners,
            fields: Vec::new(),
            hidden_required: Vec::new(),
        })
    }

    pub(super) fn bind_field(&mut self, selector: &str, backend: u64, required: bool) {
        self.fields.push((selector.to_owned(), backend, required));
    }

    pub(super) fn in_scope(mut self, prefix: &str) -> Self {
        for (selector, _, _) in &mut self.fields {
            selector.insert_str(0, prefix);
        }
        self
    }

    /// Account for every original hidden input exactly once. A remaining
    /// control stays in the same document, in order, and outside the visible
    /// controls. A revealed input must be bound to a visible required field.
    fn revealed_required(&self, next: &Self) -> bool {
        if self.hidden_required.is_empty() {
            return next.hidden_required.is_empty();
        }
        let mut hidden: std::collections::HashSet<_> =
            self.hidden_required.iter().copied().collect();
        if hidden.len() != self.hidden_required.len()
            || hidden.contains(&0)
            || self.controls.iter().any(|id| hidden.contains(id))
            || self.fields.iter().any(|(_, id, _)| hidden.contains(id))
        {
            return false;
        }
        let original = hidden.clone();
        let visible: std::collections::HashSet<_> = next.controls.iter().copied().collect();
        let mut retained = self.hidden_required.iter();
        for id in &next.hidden_required {
            if visible.contains(id) || !retained.any(|prior| prior == id) || !hidden.remove(id) {
                return false;
            }
        }
        for (_, id, required) in &next.fields {
            if original.contains(id) && (!required || !visible.contains(id) || !hidden.remove(id)) {
                return false;
            }
        }
        hidden.is_empty()
    }

    fn retained_in(&self, next: &Self) -> bool {
        // Preserve DOM order as well as identity. Inserting a new sibling
        // must not redirect an old path onto a different backend node.
        fn retained<T: PartialEq>(prior: &[T], next: &[T]) -> bool {
            let mut remaining = next.iter();
            prior
                .iter()
                .all(|item| remaining.any(|candidate| candidate == item))
        }
        self.root == next.root
            && self.revealed_required(next)
            && retained(&self.controls, &next.controls)
            && retained(&self.owners, &next.owners)
            && retained(&self.fields, &next.fields)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Snapshot {
    route: waypoint_domain::Sha256Digest,
    frame: String,
    loader: String,
    documents: Vec<Document>,
    embedded: Option<String>,
}

impl Snapshot {
    /// For an archived rehearsal only. A changed review count is insufficient:
    /// the original hidden nodes must become visible required questions in
    /// their original document. No live review grant is created or extended.
    pub(super) fn required_reveal(&self, before: &LiveForm, next: &Self, after: &LiveForm) -> bool {
        let Some(count) = crate::review_addition(before, after) else {
            return false;
        };
        let matches = |snapshot: &Self, form: &LiveForm| {
            let docs = &snapshot.documents;
            form.hidden_required_review_count()
                == Some(docs.iter().map(|d| d.hidden_required.len()).sum::<usize>())
                && form.schema.fields.len() == docs.iter().map(|d| d.fields.len()).sum::<usize>()
        };
        count > 0 && matches(self, before) && matches(next, after) && self.retained_in(next)
    }

    /// Project only actual questions, in the same order as the form schema.
    /// Several visible controls can represent one question (e.g. radios).
    pub(super) fn questions(&self) -> impl Iterator<Item = (&str, &NativeQuestion)> {
        self.documents.iter().flat_map(|doc| {
            // Fields are emitted in control order. Skip non-projected
            // controls without rescanning the entire document per field.
            let mut owners = doc.owners.iter();
            doc.fields.iter().filter_map(move |(selector, backend, _)| {
                owners
                    .find(|q| q.control == *backend)
                    .map(|question| (selector.as_str(), question))
            })
        })
    }

    fn retained_in(&self, next: &Self) -> bool {
        self.route == next.route
            && self.frame == next.frame
            && self.loader == next.loader
            && self.embedded == next.embedded
            && self.documents.len() == next.documents.len()
            && self
                .documents
                .iter()
                .zip(&next.documents)
                .all(|(a, b)| a.retained_in(b))
    }

    // A user-requested reinspection can accept a new observation of hidden
    // controls. Every visible control, root, frame and binding must survive.
    fn same_visible_page(&self, next: &Self) -> bool {
        self.route == next.route
            && self.frame == next.frame
            && self.loader == next.loader
            && self.embedded == next.embedded
            && self.documents.len() == next.documents.len()
            && self
                .documents
                .iter()
                .zip(&next.documents)
                .all(|(prior, fresh)| {
                    let mut hidden = std::collections::HashSet::new();
                    prior.root == fresh.root
                        && prior.controls == fresh.controls
                        && prior.owners == fresh.owners
                        && prior.fields == fresh.fields
                        && fresh
                            .hidden_required
                            .iter()
                            .all(|id| *id != 0 && hidden.insert(*id))
                        && !fresh.controls.iter().any(|id| hidden.contains(id))
                        && !fresh.fields.iter().any(|(_, id, _)| hidden.contains(id))
                })
    }

    pub(super) fn new(
        url: &str,
        frame: Option<&str>,
        loader: Option<&str>,
        documents: Vec<Option<Document>>,
        embedded: Option<&str>,
    ) -> Option<Self> {
        if url.is_empty() || documents.is_empty() {
            return None;
        }
        let documents = documents.into_iter().collect::<Option<Vec<_>>>()?;
        let steps: Vec<_> = documents
            .iter()
            .enumerate()
            .filter_map(|(index, doc)| doc.step.as_ref().map(|step| (index, step.as_str())))
            .collect();
        let route = waypoint_domain::Sha256Digest::of(&serde_json::to_string(&(url, steps)).ok()?);
        Some(Self {
            route,
            frame: frame.filter(|id| !id.is_empty())?.to_owned(),
            loader: loader.filter(|id| !id.is_empty())?.to_owned(),
            documents,
            embedded: embedded.map(str::to_owned),
        })
    }
}

#[derive(Default)]
pub(super) struct Binding {
    pub(super) latest: Option<Snapshot>,
    pinned: Option<Snapshot>,
    extension: Option<Box<ReviewExtension>>,
    active: bool,
}

impl Binding {
    fn pin(&mut self) {
        self.extension = None;
        self.active = true;
        self.pinned.clone_from(&self.latest);
    }

    /// A retry can recover a coherent scan but cannot reinstate old authority,
    /// even if the same nodes survive or a transient question reverts.
    pub(super) fn invalidate(&mut self) {
        self.pinned = None;
        self.extension = None;
    }

    pub(super) fn changed(&self) -> bool {
        self.active && (self.pinned.is_none() || self.latest != self.pinned)
    }
}

/// One observed extension of an already reviewed page. This is local to
/// the current browser and conveys no authority to edit any control.
pub struct ReviewExtension {
    native: Snapshot,
    live: LiveForm,
    url: String,
    network: u64,
}

impl ReviewExtension {
    /// Adopt a freshly inspected set of hidden questions only for an
    /// explicit same-page review. Never use this for automatic continuation
    /// or at entry. The caller must separately check earlier answers.
    pub fn reinspect_hidden(&mut self, driver: &mut CdpDriver, live: &LiveForm) -> bool {
        let Some(next) = driver.review_identity.latest.as_ref() else {
            return false;
        };
        if !self.native.same_visible_page(next)
            || self.live.schema != live.schema
            || !self.live.shares_inspected_native_scope(live)
            || live.hidden_required_review_count()
                != Some(next.documents.iter().map(|d| d.hidden_required.len()).sum())
        {
            return false;
        }
        let fresh = Self {
            native: next.clone(),
            live: live.clone(),
            url: self.url.clone(),
            network: self.network,
        };
        if !fresh.matches(driver, live) {
            return false;
        }
        *self = fresh;
        true
    }

    /// Compare the latest inspection, exact destination and request counter.
    /// The caller also checks answers using its retained reviewed mappings.
    pub fn matches(&self, driver: &mut CdpDriver, live: &LiveForm) -> bool {
        live == &self.live
            && driver.review_identity.latest.as_ref() == Some(&self.native)
            && driver.current_url().is_ok_and(|url| url == self.url)
            && driver.observed_non_read_requests().ok() == Some(self.network)
    }
}

impl CdpDriver {
    /// Remember a candidate solely for a fresh read-only plan. The caller
    /// must first establish a strict schema addition and verified edits.
    pub fn offer_review_extension(
        &mut self,
        live: LiveForm,
        hidden_required: usize,
        url: String,
        network: u64,
    ) -> bool {
        let binding = &mut self.review_identity;
        binding.extension = None;
        let (Some(old), Some(next)) = (&binding.pinned, &binding.latest) else {
            return false;
        };
        if old
            .documents
            .iter()
            .map(|d| d.hidden_required.len())
            .sum::<usize>()
            != hidden_required
            || !old.retained_in(next)
            || live.hidden_required_review_count()
                != Some(
                    next.documents
                        .iter()
                        .map(|d| d.hidden_required.len())
                        .sum::<usize>(),
                )
            || next.documents.iter().map(|d| d.fields.len()).sum::<usize>()
                != live.schema.fields.len()
        {
            return false;
        }
        let offered = ReviewExtension {
            native: next.clone(),
            live,
            url,
            network,
        };
        if !offered.matches(self, &offered.live) {
            return false;
        }
        self.review_identity.extension = Some(Box::new(offered));
        true
    }

    /// Whether a stopped batch retained a candidate for this browser.
    pub fn has_review_extension(&self) -> bool {
        self.review_identity.extension.is_some()
    }

    /// Take the single pending plan candidate before a new inspection.
    pub fn take_review_extension(&mut self) -> Option<Box<ReviewExtension>> {
        self.review_identity.extension.take()
    }

    /// Observe active steps without retaining raw instructions or field values.
    /// A failed read cannot establish that the current step is unchanged.
    pub(super) fn rendered_step_context(
        &mut self,
        root: &Value,
    ) -> Result<Option<waypoint_domain::Sha256Digest>, super::DriverError> {
        use super::{derr, DriverError, FORM_CONTROL_INSPECTION_LIMIT};
        use serde_json::json;
        let unavailable = || {
            DriverError(
                "The active application step could not be verified. Inspect the page again.".into(),
            )
        };
        let node = root["nodeId"]
            .as_u64()
            .filter(|id| *id != 0)
            .ok_or_else(unavailable)?;
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":node}))
            .map_err(derr)?;
        let handle = resolved["object"]["objectId"]
            .as_str()
            .ok_or_else(unavailable)?;
        let result = self.cdp.call(
            "Runtime.callFunctionOn",
            json!({
                "objectId":handle, "returnByValue":true,
                "functionDeclaration":include_str!("review_step_context.js"),
                "arguments":[{"value":FORM_CONTROL_INSPECTION_LIMIT}]
            }),
        );
        self.cdp
            .call("Runtime.releaseObject", json!({"objectId":handle}))
            .map_err(derr)?;
        let result = result.map_err(derr)?;
        let rows = result["result"]["value"]
            .as_array()
            .ok_or_else(unavailable)?;
        Ok((!rows.is_empty())
            .then(|| waypoint_domain::Sha256Digest::of(&result["result"]["value"].to_string())))
    }

    /// Digest of the exact address and active step instructions at review time.
    /// Use only for in-memory comparisons within this browser session.
    pub fn reviewed_route(&self) -> Option<waypoint_domain::Sha256Digest> {
        self.review_identity
            .pinned
            .as_ref()
            .map(|pin| pin.route.clone())
    }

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
        self.change_fixture_input("q9", false)
    }

    /// Replace the newly visible input in the isolated conditional fixture.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn replace_revealed_control(&mut self) -> Result<(), super::DriverError> {
        self.change_fixture_input("p2", false)
    }

    /// Change the still-hidden required input on the script-free address replay.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn change_hidden_address_input(&mut self, remove: bool) -> Result<(), super::DriverError> {
        self.change_fixture_input("r6", remove)
    }

    /// Reproduce a single remount after field reads, before committing the scan.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn inspect_during_fixture_remount(
        &mut self,
        target: FixtureRemount,
    ) -> Result<LiveForm, super::DriverError> {
        self.refresh_captured_form()?;
        let result = self
            .inspect_with_first_observation(|driver| driver.remount_fixture_frame_node(target))?;
        Ok(self.bind_captured_form(result))
    }

    /// Mutate a question or remount an offline fixture node. No caller-supplied markup is accepted.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn remount_fixture_frame_node(
        &mut self,
        target: FixtureRemount,
    ) -> Result<(), super::DriverError> {
        use super::{derr, BrowserOwner, DriverError};
        use serde_json::json;
        if !matches!(self.browser, BrowserOwner::Rehearsal(_))
            || self.current_url()? != "https://fixture.invalid/repeated-contacts.html"
        {
            return Err(DriverError("Expected the offline frame fixture".into()));
        }
        let root = self.document_with_frames(false)?;
        let selector = match target {
            FixtureRemount::Sidebar => "aside#sidebar",
            FixtureRemount::Question | FixtureRemount::Frame | FixtureRemount::Form => {
                "iframe#job[srcdoc]"
            }
        };
        let found = self
            .cdp
            .call(
                "DOM.querySelectorAll",
                json!({"nodeId":root["nodeId"],"selector":selector}),
            )
            .map_err(derr)?;
        let id = found["nodeIds"]
            .as_array()
            .filter(|nodes| nodes.len() == 1)
            .and_then(|nodes| nodes[0].as_u64())
            .ok_or_else(|| DriverError("Missing unique fixture element".into()))?;
        let resolved = self
            .cdp
            .call("DOM.resolveNode", json!({"nodeId":id}))
            .map_err(derr)?;
        let object = resolved["object"]["objectId"]
            .as_str()
            .ok_or_else(|| DriverError("Missing fixture node handle".into()))?;
        // Setting identical outerHTML may preserve the old node. Require
        // actual detachment and wait for the replacement srcdoc to load.
        let result = self.cdp.call("Runtime.callFunctionOn", json!({
            "objectId":object,"returnByValue":true,"awaitPromise":true,
            "functionDeclaration":r#"async function(formOnly, questionOnly) {
                if (!this.isConnected || !this.matches('iframe#job[srcdoc],aside#sidebar')) return false;
                if (questionOnly) {
                    const doc = this.contentDocument;
                    const label = doc?.querySelector('label[for=given]');
                    const input = doc?.getElementById('given');
                    if (!input || label?.control !== input || label.textContent !== 'First name') return false;
                    label.firstChild.data = 'Preferred name';
                    return label.control === input && input.isConnected && label.textContent === 'Preferred name';
                }
                if (formOnly) {
                    const old = this.contentDocument?.querySelector('form#contact');
                    const inputs = Array.from(old?.elements ?? []);
                    if (inputs.length !== 2 || !inputs.every(input => input.form === old)) return false;
                    const markup = old.outerHTML;
                    const next = old.cloneNode(false);
                    next.append(...old.childNodes);
                    old.replaceWith(next);
                    return !old.isConnected && next.isConnected && next.outerHTML === markup &&
                        inputs.every(input => input.isConnected && input.form === next);
                }
                const replacement = this.cloneNode(true);
                if (replacement instanceof HTMLIFrameElement) {
                    const loaded = new Promise(resolve => replacement.addEventListener('load', resolve, {once:true}));
                    this.replaceWith(replacement);
                    await loaded;
                    if (!replacement.contentDocument?.querySelector('input#given')) return false;
                } else {
                    this.replaceWith(replacement);
                }
                return !this.isConnected && replacement.isConnected && replacement.isEqualNode(this);
            }"#,
            "arguments":[{"value":matches!(target, FixtureRemount::Form)},{"value":matches!(target, FixtureRemount::Question)}]
        }));
        self.cdp
            .call("Runtime.releaseObject", json!({"objectId":object}))
            .map_err(derr)?;
        if result.map_err(derr)?["result"]["value"] != true {
            return Err(DriverError(
                "The fixture replacement could not be verified".into(),
            ));
        }
        Ok(())
    }

    /// Remount a complete blank employment row on the offline career fixture.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn replace_career_group(&mut self) -> Result<(), super::DriverError> {
        self.change_fixture_input("c1", false)
    }

    /// Relabel only the isolated employment row, preserving the original controls.
    #[cfg(all(windows, feature = "paired-ui-test"))]
    pub fn relabel_career_group(&mut self, restore: bool) -> Result<(), super::DriverError> {
        self.mutate_fixture("c1", false, Some(restore))
    }

    #[cfg(all(windows, feature = "paired-ui-test"))]
    fn change_fixture_input(&mut self, id: &str, remove: bool) -> Result<(), super::DriverError> {
        self.mutate_fixture(id, remove, None)
    }

    #[cfg(all(windows, feature = "paired-ui-test"))]
    fn mutate_fixture(
        &mut self,
        id: &str,
        remove: bool,
        restore: Option<bool>,
    ) -> Result<(), super::DriverError> {
        use super::{derr, BrowserOwner, DriverError};
        use serde_json::json;
        const PAIRED: &str = "https://fixture.invalid/repeated-contacts.html";
        const HANDLER: &str = "https://fixture.invalid/conditional.html";
        if !matches!(self.browser, BrowserOwner::Rehearsal(_))
            || !matches!(
                (id, remove, self.current_url()?.as_str()),
                ("q9" | "p2" | "c1", false, PAIRED)
                    | (
                        "c1",
                        false,
                        "https://fixture.invalid/repeated-contacts.html#first"
                    )
                    | ("r6", _, HANDLER | PAIRED)
            )
        {
            return Err(DriverError("Expected the isolated fixture".into()));
        }
        let node = self
            .node_id(&format!("#{id}"))?
            .ok_or_else(|| DriverError("Missing fixture input".into()))?;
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
                "arguments":[{"value":id},{"value":remove},{"value":restore}],
                "functionDeclaration":r#"function(id, remove, restore) {
                if (!(this instanceof HTMLInputElement) || this === document.activeElement ||
                    !this.isConnected || this.id !== id) return false;
                if (id === "c1") {
                    const row = this.closest("fieldset");
                    if (restore !== null) {
                        const legend = row?.querySelector(":scope > legend");
                        const original = "Most recent completed employment", other = "Earlier employment";
                        if (!legend || legend.textContent !== (restore ? other : original) ||
                            !row.querySelector("input#c5") || row.querySelectorAll("input").length !== 2)
                            return false;
                        legend.textContent = restore ? original : other;
                        return this.isConnected && this.closest("fieldset") === row;
                    }
                    if (!row || row.querySelector("input") !== this ||
                        row.querySelectorAll("input").length !== 2 || !row.querySelector("input#c5") ||
                        row.querySelector(":focus") || [...row.querySelectorAll("input")].some(input => input.value))
                        return false;
                    const replacement = row.cloneNode(true);
                    row.replaceWith(replacement);
                    return replacement.isConnected && !row.isConnected && !this.isConnected;
                }
                if (this.form) return false;
                if (id === "r6" && (!this.required || this.value || this.getClientRects().length)) return false;
                if (remove) {
                    this.remove();
                    return !this.isConnected && !document.getElementById(id);
                }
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
            return Err(DriverError("Fixture change failed".into()));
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
        Document::new(&json!({"backendNodeId":1}), &[input], &Default::default())
    }

    #[test]
    fn scan_structure_checks_native_bindings_without_recording_values_or_styles() {
        let root = json!({"backendNodeId":1,"children":[{"nodeName":"IFRAME","contentDocument":{
        "backendNodeId":2,"children":[{"nodeName":"FORM","backendNodeId":3,"children":[
            {"nodeName":"INPUT","backendNodeId":4,"attributes":["name","city","value","A","class","a"]}
        ]}]}}]});
        let before = FormStructure::read(&root).unwrap();
        let mut custom = root.clone();
        custom["children"].as_array_mut().unwrap().push(json!({
            "nodeName":"DIV","backendNodeId":7,"attributes":["role","combobox"]
        }));
        assert!(FormStructure::read(&custom).unwrap() != before);
        let mut next = root.clone();
        let field = &mut next["children"][0]["contentDocument"]["children"][0]["children"][0];
        field["attributes"] = json!(["class", "b", "value", "B", "name", "city"]);
        assert!(FormStructure::read(&next).unwrap() == before);
        for (path, replacement) in [
            ("/backendNodeId", json!(6)),
            ("/children/0/attributes/5", json!("country")),
            ("/children/0/backendNodeId", json!(5)),
            (
                "/children/0/attributes",
                json!(["name", "city", "form", "elsewhere"]),
            ),
        ] {
            let mut changed = next.clone();
            *changed["children"][0]["contentDocument"]["children"][0]
                .pointer_mut(path)
                .unwrap() = replacement;
            assert!(FormStructure::read(&changed).unwrap() != before);
        }
    }

    #[test]
    fn scan_structure_limits_question_text_to_the_owning_tree_and_excludes_answers() {
        let root = json!({"backendNodeId":1,"children":[
            {"nodeName":"SPAN","backendNodeId":2,"attributes":["id","what"],"children":[{"nodeName":"#text","nodeValue":"Sidebar"}]},
            {"nodeName":"IFRAME","contentDocument":{"backendNodeId":3,"children":[
                {"nodeName":"SPAN","backendNodeId":4,"attributes":["id","what"],"children":[{"nodeName":"#text","nodeValue":"Duration"}]},
                {"nodeName":"INPUT","backendNodeId":5,"attributes":["aria-labelledby","what units","aria-describedby","hint"]},
                {"nodeName":"SPAN","backendNodeId":6,"attributes":["id","units"],"children":[{"nodeName":"#text","nodeValue":"years"}]},
                {"nodeName":"DIV","backendNodeId":7,"attributes":["id","hint"],"children":[{"nodeName":"#text","nodeValue":"Round down"}]},
                {"nodeName":"LABEL","backendNodeId":8,"children":[
                    {"nodeName":"B","children":[{"nodeName":"#text","nodeValue":"Details"}]},
                    {"nodeName":"TEXTAREA","backendNodeId":9,"children":[{"nodeName":"#text","nodeValue":"Answer"}]}
                ]},
                {"nodeName":"LEGEND","backendNodeId":10,"children":[{"nodeName":"#text","nodeValue":"Applicant"}]},
                {"nodeName":"OPTION","backendNodeId":11,"attributes":["value","y"],"children":[{"nodeName":"#text","nodeValue":"Yes"}]}
            ]}}
        ]});
        let before = FormStructure::read(&root).unwrap();
        let mut next = root.clone();
        next["children"][0]["children"][0]["nodeValue"] = json!("New sidebar");
        let fields = &mut next["children"][1]["contentDocument"]["children"];
        fields[4]["children"][1]["children"][0]["nodeValue"] = json!("Other answer");
        fields[3]["children"][0]["nodeValue"] = json!(" Round   down ");
        assert!(FormStructure::read(&next).unwrap() == before);
        let mut swapped = next.clone();
        let fields = &mut swapped["children"][1]["contentDocument"]["children"];
        fields[0]["attributes"][1] = json!("units");
        fields[2]["attributes"][1] = json!("what");
        assert!(FormStructure::read(&swapped).unwrap() != before);
        for path in [
            "/0/children/0/nodeValue",
            "/2/children/0/nodeValue",
            "/3/children/0/nodeValue",
            "/4/children/0/children/0/nodeValue",
            "/5/children/0/nodeValue",
            "/6/children/0/nodeValue",
            "/6/attributes/1",
        ] {
            let mut changed = next.clone();
            *changed["children"][1]["contentDocument"]["children"]
                .pointer_mut(path)
                .unwrap() = json!("Changed");
            assert!(FormStructure::read(&changed).unwrap() != before, "{path}");
        }
    }

    #[test]
    fn native_owner_survives_ordinal_changes_but_not_replacement_or_detachment() {
        let observe = |index: Option<usize>, id| {
            let input = Control {
                backend: Some(12),
                node_id: 8,
                tag: "input".into(),
                attrs: [("form".into(), "external".into())].into(),
                options: vec![],
                select_prompt: None,
            };
            let mut children = vec![
                json!({"nodeName":"IFRAME","contentDocument":{"children":[{"nodeName":"FORM","backendNodeId":88}]}}),
                json!({"nodeName":"DIV","children":[{"nodeName":"FORM","backendNodeId":id}]}),
            ];
            if index == Some(1) {
                children.insert(0, json!({"nodeName":"FORM","backendNodeId":50}));
            }
            Document::new(
                &json!({"backendNodeId":1,"children":children}),
                &[input],
                &index.into_iter().map(|n| (8, n)).collect(),
            )
        };
        let snapshot = |doc| {
            Snapshot::new(
                "https://fixture.invalid/",
                Some("f"),
                Some("l"),
                vec![doc],
                None,
            )
            .unwrap()
        };
        let initial = snapshot(observe(Some(0), 21));
        let shifted = snapshot(observe(Some(1), 21));
        assert!(initial == shifted);
        for changed in [snapshot(observe(Some(0), 22)), snapshot(observe(None, 21))] {
            assert!(initial != changed);
            assert!(!initial.retained_in(&changed));
            assert!(!initial.same_visible_page(&changed));
            assert!(!changed.retained_in(&initial));
        }
        assert!(observe(Some(2), 21).is_none());
        assert!(observe(Some(0), 0).is_none());
    }

    #[test]
    fn additions_need_the_same_ordered_controls_and_field_bindings() {
        let mut original = document(2, 7).unwrap();
        original.controls.push(9);
        original.bind_field("#a", 7, false);
        original.bind_field("#b", 9, true);
        let mut expanded = original.clone();
        expanded.controls.insert(1, 8);
        expanded.fields.insert(1, ("#new".into(), 8, true));
        assert!(original.retained_in(&expanded));
        for change in 0..5 {
            let mut next = expanded.clone();
            match change {
                0 => next.root += 1,
                1 => next.controls[0] = 4,
                2 => next.fields[2].1 = 8,
                3 => next.controls.swap(0, 2),
                _ => next.fields[0].0 = "#other".into(),
            }
            assert!(!original.retained_in(&next));
        }
    }

    #[test]
    fn every_hidden_required_node_must_reappear_in_its_own_document() {
        let mut before = document(3, 10).unwrap();
        before.hidden_required = vec![40, 50];
        let mut after = document(4, 10).unwrap();
        after.controls.extend([40, 50]);
        after.bind_field("#one", 40, true);
        after.bind_field("#two", 50, true);
        assert!(before.retained_in(&after));
        for change in 0..6 {
            let (mut original, mut next) = (before.clone(), after.clone());
            match change {
                0 => next.fields[1].1 = 60,
                1 => next.fields[1].2 = false,
                2 => original.hidden_required[0] = 50,
                3 => original.hidden_required[0] = 0,
                4 => next.hidden_required.push(60),
                _ => original.controls.push(40),
            }
            assert!(!original.retained_in(&next));
        }
    }

    #[test]
    fn required_inputs_can_appear_one_at_a_time_without_losing_their_identity() {
        let mut before = document(1, 10).unwrap();
        before.hidden_required = vec![40, 50, 60];
        let mut middle = document(2, 10).unwrap();
        middle.controls.push(50);
        middle.bind_field("#city", 50, true);
        middle.hidden_required = vec![40, 60];
        assert!(before.retained_in(&middle));
        let mut end = middle.clone();
        end.hidden_required.clear();
        end.controls.extend([40, 60]);
        end.bind_field("#code", 40, true);
        end.bind_field("#country", 60, true);
        assert!(middle.retained_in(&end));
        for change in 0..10 {
            let mut next = middle.clone();
            match change {
                0 => next.hidden_required.clear(),
                1 => next.hidden_required[0] = 45,
                2 => next.hidden_required.reverse(),
                3 => next.hidden_required.push(60),
                4 => next.controls.push(40),
                5 => next.fields[0].2 = false,
                6 => next.bind_field("#alias", 50, true),
                7 => next.bind_field("#hidden", 40, true),
                8 => next.controls.retain(|id| *id != 50),
                _ => next.hidden_required.push(0),
            }
            assert!(!before.retained_in(&next), "change {change}");
        }
    }

    #[test]
    fn manual_reinspection_can_refresh_only_hidden_inputs() {
        let mut original = Snapshot::new(
            "https://fixture.invalid/#one",
            Some("f"),
            Some("l"),
            vec![document(1, 7)],
            Some("embed"),
        )
        .unwrap();
        original.documents[0].bind_field("#city", 7, true);
        original.documents[0].hidden_required.push(8);
        for ids in [vec![9], vec![], vec![8, 9]] {
            let mut next = original.clone();
            next.documents[0].hidden_required = ids;
            assert!(original.same_visible_page(&next));
            assert!(!original.retained_in(&next));
        }
        for change in 0..10 {
            let mut next = original.clone();
            match change {
                0 => next.frame.push('2'),
                1 => next.loader.push('2'),
                2 => next.embedded = None,
                3 => next.documents[0].root += 1,
                4 => next.documents[0].controls[0] += 10,
                5 => next.documents[0].fields[0].0 = "#other".into(),
                6 => next.documents[0].hidden_required.push(7),
                7 => next.documents[0].hidden_required.push(8),
                8 => next.documents[0].hidden_required.push(0),
                _ => next.documents.clear(),
            }
            assert!(!original.same_visible_page(&next), "change {change}");
        }
    }

    #[test]
    fn same_nodes_at_a_different_wizard_step_require_a_new_review() {
        let snapshot =
            |url| Snapshot::new(url, Some("f"), Some("l"), vec![document(1, 7)], None).unwrap();
        let original = snapshot("https://fixture.invalid/job?row=1#work");
        for url in [
            "https://fixture.invalid/job?row=2#work",
            "https://fixture.invalid/job?row=1#education",
        ] {
            let next = snapshot(url);
            assert!(next != original);
            assert!(!original.retained_in(&next));
            assert!(!original.same_visible_page(&next));
        }
    }

    #[test]
    fn only_a_new_review_accepts_a_replacement() {
        let snapshot = |front, backend| {
            Snapshot::new(
                "https://fixture.invalid/#one",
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
        assert!(Document::new(&json!({}), &[], &Default::default()).is_none());
        assert!(document(1, 0).is_none());
        assert!(Snapshot::new(
            "https://fixture.invalid/#one",
            Some("f"),
            None,
            vec![document(1, 2)],
            None
        )
        .is_none());
        assert!(Snapshot::new(
            "https://fixture.invalid/#one",
            Some("f"),
            Some("l"),
            vec![document(1, 2), None],
            None
        )
        .is_none());
        let mut binding = Binding::default();
        assert!(!binding.changed());
        binding.pin();
        assert!(binding.changed());
        binding.latest = Snapshot::new(
            "https://fixture.invalid/#one",
            Some("f"),
            Some("l"),
            vec![document(1, 2)],
            None,
        );
        assert!(binding.changed());
        binding.pin();
        binding.latest = None;
        assert!(binding.changed());
    }
}

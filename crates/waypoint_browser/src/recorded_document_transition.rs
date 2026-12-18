//! Bind a changed browser document to its acknowledged offline replay response.
use super::*;
use crate::rehearsal_capture::document_request_digest as request_digest;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
struct RecordedRedirectHop {
    url_sha256: String,
    archive_body_sha256: String,
    http_status: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RecordedDocumentTransition {
    from_url_sha256: String,
    url_sha256: String,
    archive_body_sha256: String,
    frame: String,
    loader: String,
    network_request: String,
    http_status: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    redirects: Vec<RecordedRedirectHop>,
    #[serde(skip_serializing_if = "Option::is_none")]
    embedded_source: Option<RecordedEmbeddedDocument>,
    #[serde(skip_serializing_if = "Option::is_none")]
    embedded_destination: Option<RecordedEmbeddedDocument>,
    #[serde(skip)]
    from_document: String,
    #[serde(skip)]
    to_document: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) struct RecordedEmbeddedDocument {
    url_sha256: String,
    document_sha256: String,
    container_url_sha256: String,
    container_document_sha256: String,
    backend_document: u64,
}

impl RecordedEmbeddedDocument {
    /// Returns the embedded document identity derived from its retained inline scope and
    /// container, or None if the container request identity cannot be formed.
    pub(super) fn new(container: &RecordedDocument, scope: &InlineRecordedScope) -> Option<Self> {
        let (_, container_url_sha256) = request_digest(&container.url)?;
        Some(Self {
            url_sha256: waypoint_domain::sha256_hex(scope.navigation.url.as_bytes()),
            document_sha256: document_identity(&scope.navigation),
            container_url_sha256,
            container_document_sha256: document_identity(container),
            backend_document: scope.document,
        })
    }
}

fn document_identity(document: &RecordedDocument) -> String {
    waypoint_domain::sha256_hex(
        json!([
            document.url,
            document.frame,
            document.loader,
            document.lease,
            document.owner_scope
        ])
        .to_string()
        .as_bytes(),
    )
}

impl RecordedDocumentTransition {
    /// Returns whether the supplied document identity equals this retained transition destination;
    /// does not re-read the document.
    pub(super) fn matches_destination(&self, document: &RecordedDocument) -> bool {
        self.to_document == document_identity(document)
    }

    /// When appropriate, retains the embedded destination identity and checks it against the
    /// supplied view. Returns whether the resulting destination matches.
    pub(super) fn bind_view_destination(&mut self, document: &RecordedViewDocument) -> bool {
        if let Some(scope) = document
            .inline
            .as_ref()
            .filter(|_| self.matches_destination(&document.container))
        {
            let Some(embedded) = RecordedEmbeddedDocument::new(&document.container, scope) else {
                return false;
            };
            self.embedded_destination = Some(embedded);
        }
        self.matches_view_destination(&document.container, document.inline.as_ref())
    }

    /// Checks the bound root or inline destination against the supplied view identities. A
    /// required embedded destination cannot match a root-only view.
    pub(super) fn matches_view_destination(
        &self,
        container: &RecordedDocument,
        inline: Option<&InlineRecordedScope>,
    ) -> bool {
        match (&self.embedded_destination, inline) {
            (Some(expected), Some(scope)) => {
                self.matches_destination(container)
                    && RecordedEmbeddedDocument::new(container, scope).as_ref() == Some(expected)
            }
            (None, Some(scope)) => self.matches_destination(&scope.navigation),
            (None, None) => self.matches_destination(container),
            (Some(_), None) => false,
        }
    }

    /// A repeated visit to the same archived URL cannot establish a new item.
    pub fn revisits(&self, history: &[Self]) -> bool {
        history.iter().any(|prior| {
            self.url_sha256 == prior.from_url_sha256 || self.url_sha256 == prior.url_sha256
        })
    }

    /// Returns whether the retained ordered transition history connects the supplied source and
    /// destination identities with the specified inline state. Does not establish a fresh
    /// transition.
    pub(super) fn connects(
        from: &RecordedDocument,
        from_inline: Option<u64>,
        to: &RecordedDocument,
        to_inline: bool,
        history: &[Self],
    ) -> bool {
        let start = document_identity(from);
        let end = document_identity(to);
        let mut current = start.as_str();
        let mut started = false;
        let mut inline = from_inline.is_some();
        for edge in history {
            // A verified enclosing navigation can continue the chain from
            // the embedded field document while retaining the response origin.
            if inline
                && edge.embedded_source.as_ref().is_some_and(|source| {
                    source.document_sha256 == current
                        && source.container_document_sha256 == edge.from_document
                        && (started || from_inline == Some(source.backend_document))
                })
            {
                inline = false;
            } else if edge.from_document != current {
                if started {
                    return false;
                }
                continue;
            }
            started = true;
            current = &edge.to_document;
        }
        started && current == end && inline == to_inline
    }
}

fn document_responses(report: &Value) -> Option<&[Value]> {
    if report["mode"] != "offline_response_replay" || report["omitted_document_responses"] != 0 {
        return None;
    }
    report["document_responses"]
        .as_array()
        .filter(|rows| rows.len() <= 64)
        .map(Vec::as_slice)
}

fn digest(value: &Value) -> Option<&str> {
    let digest = value.as_str()?;
    waypoint_domain::Sha256Digest::new(digest).ok()?;
    Some(digest)
}

fn child_responses(report: &Value, target: &str) -> Result<Vec<Value>, DriverError> {
    let rows = document_responses(report).ok_or_else(review)?;
    let receipts: Vec<_> = rows
        .iter()
        .filter(|row| row["frame"] == target)
        .cloned()
        .collect();
    if receipts.is_empty() {
        return Err(review());
    }
    Ok(receipts)
}

fn initial_document_matches(report: &Value, frame: &str, loader: &str, url: &str) -> bool {
    let Some(rows) = document_responses(report) else {
        return false;
    };
    let Some((origin, url_hash)) = request_digest(url) else {
        return false;
    };
    let mut scoped = rows.iter().filter(|row| row["frame"] == frame);
    let Some(row) = scoped.next() else {
        return false;
    };
    scoped.next().is_none()
        && !loader.is_empty()
        && row["network_request"] == loader
        && row["bodyless_get"] == true
        && row["status"] == 200
        && row["url_sha256"] == url_hash
        && row["origin_sha256"]
            == waypoint_domain::sha256_hex(origin.ascii_serialization().as_bytes())
        && digest(&row["body_sha256"]).is_some()
}

fn transition(
    before: &RecordedDocument,
    current: &RecordedDocument,
    checkpoint: &Value,
    report: &Value,
    events: &[(String, Value)],
) -> Option<RecordedDocumentTransition> {
    if before.frame != current.frame
        || before.loader == current.loader
        || before.lease.is_some() != current.lease.is_some()
        || before.owner_scope != current.owner_scope
    {
        return None;
    }
    let (prior_origin, prior_sha256) = request_digest(&before.url)?;
    let (origin, url_sha256) = request_digest(&current.url)?;
    if prior_origin != origin || prior_sha256 == url_sha256 {
        return None;
    }
    let origin_sha256 = waypoint_domain::sha256_hex(origin.ascii_serialization().as_bytes());
    let prior = document_responses(checkpoint)?;
    let success = |row: &Value| {
        row["bodyless_get"] == true
            && row["status"]
                .as_u64()
                .is_some_and(|code| (200..=299).contains(&code))
    };
    let in_scope = |row: &Value| row["frame"].as_str() == Some(current.frame.as_str());
    if !prior.iter().any(|row| {
        in_scope(row)
            && row["origin_sha256"] == origin_sha256
            && row["url_sha256"] == prior_sha256
            && success(row)
    }) {
        return None;
    }
    let new = document_responses(report)?.strip_prefix(prior)?;
    let response = new
        .iter()
        .find(|row| in_scope(row) && row["url_sha256"] == url_sha256)?;
    if !success(response) {
        return None;
    }
    let status = response["status"].as_u64()?;
    let archive_body_sha256 = digest(&response["body_sha256"])?;
    let network_request = response["network_request"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 512 && !id.chars().any(char::is_control))?;
    let mut visited_urls: HashSet<_> = prior
        .iter()
        .filter(|row| in_scope(row))
        .filter_map(|row| row["url_sha256"].as_str())
        .collect();
    let mut by_fetch = HashMap::new();
    for row in new.iter().filter(|row| in_scope(row)) {
        let request_url = digest(&row["url_sha256"])?;
        let fetch = digest(&row["fetch_request_sha256"])?;
        let body = digest(&row["body_sha256"])?;
        let status = row["status"].as_u64()?;
        if row["origin_sha256"] != origin_sha256
            || row["bodyless_get"] != true
            || row["network_request"] != network_request
            || !visited_urls.insert(request_url)
            || (request_url != url_sha256 && !matches!(status, 301 | 302 | 303 | 307 | 308))
        {
            return None;
        }
        let parent = match row["redirected"].as_bool()? {
            true => Some(digest(&row["redirected_from_fetch_sha256"])?),
            false if row.get("redirected_from_fetch_sha256") == Some(&Value::Null) => None,
            false => return None,
        };
        if by_fetch
            .insert(fetch, (parent, request_url, body, status))
            .is_some()
        {
            return None;
        }
    }
    // CDP links the actual follow-up request to its predecessor in the same
    // Fetch session. Walk that chain independently of response-ack order.
    let (mut parent, ..) = by_fetch.remove(digest(&response["fetch_request_sha256"])?)?;
    let mut redirects = Vec::new();
    while let Some(parent_fetch) = parent {
        let (ancestor, request_url, body, status) = by_fetch.remove(parent_fetch)?;
        redirects.push(RecordedRedirectHop {
            url_sha256: request_url.to_owned(),
            archive_body_sha256: body.to_owned(),
            http_status: status,
        });
        parent = ancestor;
    }
    if !by_fetch.is_empty() {
        return None;
    }
    redirects.reverse();
    // A Fetch acknowledgment only proves that the broker provided bytes. A
    // native response binds the final request and URL to the current loader.
    if !events.iter().any(|(method, event)| {
        let params = &event["params"];
        method == "Network.responseReceived"
            && params["frameId"] == current.frame
            && params["loaderId"] == current.loader
            && params["requestId"] == network_request
            && params["url_sha256"] == url_sha256
            && params["status"] == status
    }) {
        return None;
    }
    Some(RecordedDocumentTransition {
        from_url_sha256: prior_sha256,
        url_sha256,
        archive_body_sha256: archive_body_sha256.to_owned(),
        frame: current.frame.clone(),
        loader: current.loader.clone(),
        network_request: network_request.to_owned(),
        http_status: status,
        redirects,
        embedded_source: None,
        embedded_destination: None,
        from_document: document_identity(before),
        to_document: document_identity(current),
    })
}

impl CdpDriver {
    /// Identify an empty host eligible for separate child inspection.
    pub fn recorded_frame_host(form: &LiveForm) -> bool {
        form.schema.fields.is_empty() && Self::recorded_frame_candidate(form)
    }

    fn only_frame_walls(walls: &[String]) -> bool {
        walls
            .iter()
            .any(|wall| wall == INACCESSIBLE_FRAME_FORM_REVIEW)
            && walls.iter().all(|wall| {
                matches!(
                    wall.as_str(),
                    INACCESSIBLE_FRAME_FORM_REVIEW | UNINSPECTED_FRAME_REVIEW
                )
            })
    }

    /// Identify forms whose only unresolved barriers concern the child.
    /// This does not certify the owner or permit entry.
    pub fn recorded_frame_candidate(form: &LiveForm) -> bool {
        Self::only_frame_walls(&form.walls)
            && form
                .independent_field_barriers()
                .iter()
                .all(|wall| form.walls.contains(wall))
    }

    /// Check the sole visible owner and both original archive responses before
    /// delegating a saved rehearsal to the independently inspected child.
    /// # Errors
    /// Rejects changed hosts, ambiguous owners and incomplete replay evidence.
    pub fn verify_recorded_frame_host(&mut self, frame: &CapturedFrame) -> Result<(), DriverError> {
        self.require_recorded_frames()?;
        if self.captured_scope.is_some()
            || self.cdp.session != frame.parent_session
            || !Self::recorded_frame_host(&self.inspect_current()?)
        {
            return Err(review());
        }
        self.verify_frame_documents(frame).map(|_| ())
    }

    fn verify_frame_documents(&mut self, frame: &CapturedFrame) -> Result<Vec<Value>, DriverError> {
        self.parent_frame_owner(frame)?;
        let root = self.document_with_frames(true)?;
        let mut owners = Vec::new();
        walk_with_visibility(&root, false, false, &mut |node, _, hidden| {
            if matches!(node["nodeName"].as_str(), Some("IFRAME" | "FRAME")) {
                owners.push((node["backendNodeId"].as_u64(), hidden));
            }
            owners.len() < 2
        });
        let report = self.rehearsal_replay_report()?;
        if owners != [(Some(frame.owner), false)]
            || report["blocked"] != 0
            || !initial_document_matches(
                &report,
                &frame.parent_frame,
                &frame.parent_loader,
                &frame.parent_url,
            )
        {
            return Err(review());
        }
        let rows = child_responses(&report, &frame.target)?;
        match &self.mixed_frame {
            Some(pinned) if pinned.frame.id == frame.id && pinned.responses == rows => Ok(rows),
            None if initial_document_matches(&report, &frame.target, &frame.loader, &frame.url) => {
                Ok(rows)
            }
            _ => Err(review()),
        }
    }

    // Only the guarded navigation path can extend an inspected child's
    // response history. A fresh DOM inspection alone never authorizes it.
    pub(super) fn bind_mixed_transition(
        &mut self,
        before: &RecordedDocument,
        current: &RecordedDocument,
        checkpoint: &Value,
        proof: &RecordedDocumentTransition,
    ) -> Result<(), DriverError> {
        self.validate_captured_frame(false)?;
        let report = self.rehearsal_replay_report()?;
        let pinned = self.mixed_frame.as_mut().ok_or_else(review)?;
        let frame = &pinned.frame;
        let scope = self.captured_scope.as_ref().ok_or_else(review)?;
        if scope.frame.id != frame.id
            || scope.session != self.cdp.session
            || before.frame != frame.target
            || before.loader != frame.loader
            || before.url != frame.url
            || current.loader != scope.frame.loader
            || current.url != scope.frame.url
            || current.lease.as_ref() != Some(&scope.key)
            || current.owner_scope.as_ref() != Some(&scope.session)
            || report["blocked"] != 0
            || !initial_document_matches(
                &report,
                &frame.parent_frame,
                &frame.parent_loader,
                &frame.parent_url,
            )
            || child_responses(checkpoint, &frame.target)? != pinned.responses
            || transition(before, current, checkpoint, &report, &self.cdp.events).as_ref()
                != Some(proof)
        {
            return Err(review());
        }
        pinned.responses = child_responses(&report, &frame.target)?;
        pinned.frame = scope.frame.clone();
        Ok(())
    }

    /// Inspect a single separately archived child before enabling independent
    /// entry on its parent. The lease lasts only for this isolated rehearsal.
    /// # Errors
    /// Rejects incomplete inspections, other barriers and changed documents.
    pub fn prepare_mixed_parent(
        &mut self,
        frame: &CapturedFrame,
        parent: &LiveForm,
    ) -> Result<LiveForm, DriverError> {
        self.require_recorded_frames()?;
        if self.mixed_frame.is_some()
            || self.captured_scope.is_some()
            || parent.schema.fields.is_empty()
            || !Self::recorded_frame_candidate(parent)
            || self.inspect_current()? != *parent
        {
            return Err(review());
        }
        let responses = self.verify_frame_documents(frame)?;
        let child = self.enter_captured_frame(frame)?;
        let parent_again = self.leave_captured_frame()?;
        if child.schema.fields.is_empty()
            || !child.walls.is_empty()
            || child.independent_field_entry_blocked()
            || parent_again != *parent
        {
            return Err(review());
        }
        self.mixed_frame = Some(MixedFrame {
            frame: frame.clone(),
            responses,
        });
        match self.inspect_current() {
            Ok(form) if form.schema == parent.schema && !form.independent_field_entry_blocked() => {
                Ok(form)
            }
            _ => {
                self.mixed_frame = None;
                Err(review())
            }
        }
    }

    pub(super) fn verify_parent_for_navigation(
        &mut self,
        parent: RecordedParent<'_>,
    ) -> Result<(), DriverError> {
        if parent.form.independent_field_entry_blocked()
            || parent.form.schema.fields.is_empty()
            || parent
                .form
                .schema
                .fields
                .iter()
                .filter(|field| field.required)
                .any(|field| {
                    !parent
                        .entries
                        .iter()
                        .any(|capture| capture.matches_field(field))
                })
        {
            return Err(review());
        }
        self.with_mixed_parent(|driver| {
            if driver.inspect_current()? != *parent.form {
                return Err(review());
            }
            let controls = driver.recorded_section_controls(None)?;
            if controls.incomplete || !controls.controls.is_empty() {
                return Err(review());
            }
            for entry in parent.entries {
                driver.verify_recorded_field(entry)?;
            }
            Ok(())
        })
    }

    /// Inspect the admitted parent without invalidating the child's browser objects.
    /// Restore the child session and its inspector state even when the read fails.
    pub(super) fn with_mixed_parent<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, DriverError>,
    ) -> Result<T, DriverError> {
        let pinned = &self.mixed_frame.as_ref().ok_or_else(review)?.frame;
        let scope = self.captured_scope.as_ref().ok_or_else(review)?;
        if pinned.id != scope.frame.id || self.cdp.session != scope.session {
            return Err(review());
        }
        self.validate_captured_frame(false)?;
        // Keep the child attached so its field bindings survive the parent
        // read. Inspector state and frontend node IDs belong to one session.
        let child = self.captured_scope.take().ok_or_else(review)?;
        let root = self.root_node.take();
        let status = self.document_status.take();
        let identity = std::mem::take(&mut self.review_identity);
        let result = self.with_protocol_session(&child.frame.parent_session, read);
        self.captured_scope = Some(child);
        self.root_node = root;
        self.document_status = status;
        self.review_identity = identity;
        self.validate_captured_frame(false)?;
        result
    }

    pub(crate) fn verify_mixed_parent(
        &mut self,
        walls: &[String],
        prior: Option<&str>,
    ) -> Result<String, DriverError> {
        // A read-only child review can lose the form warning. Initial admission
        // still requires it. Revalidate the pinned owner and both documents below.
        if walls.iter().any(|wall| {
            !matches!(
                wall.as_str(),
                INACCESSIBLE_FRAME_FORM_REVIEW | UNINSPECTED_FRAME_REVIEW
            )
        }) {
            return Err(review());
        }
        let pinned = self.mixed_frame.as_ref().ok_or_else(review)?.frame.clone();
        let current = self.captured_frames()?;
        let [frame] = current.frames.as_slice() else {
            return Err(review());
        };
        if current.truncated
            || current.uninspected != 0
            || frame.target != pinned.target
            || frame.loader != pinned.loader
            || frame.url != pinned.url
            || frame.owner != pinned.owner
            || frame.parent_session != pinned.parent_session
        {
            return Err(review());
        }
        self.verify_frame_documents(&pinned)?;
        Ok(waypoint_domain::sha256_hex(
            format!("{}:{}", pinned.id, prior.unwrap_or_default()).as_bytes(),
        ))
    }

    /// Returns the recorded transition proof from the supplied prior and active documents, replay
    /// checkpoint and observed events, optionally binding the embedded source. None means the
    /// retained evidence is insufficient.
    /// # Errors
    /// Reports failure to read the replay report.
    pub(super) fn recorded_archive_transition(
        &mut self,
        before: &RecordedDocument,
        active: &RecordedDocument,
        checkpoint: &Value,
        embedded_source: Option<&InlineRecordedScope>,
    ) -> Result<Option<RecordedDocumentTransition>, DriverError> {
        let report = self.rehearsal_replay_report()?;
        let proof = transition(before, active, checkpoint, &report, &self.cdp.events);
        Ok(proof.and_then(|mut proof| {
            if let Some(scope) = embedded_source {
                proof.embedded_source = Some(RecordedEmbeddedDocument::new(before, scope)?);
            }
            Some(proof)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_archived_route_requires_a_fresh_matching_native_response() {
        let before = RecordedDocument {
            url: "https://work.invalid/start".into(),
            frame: "root".into(),
            loader: "first-loader".into(),
            lease: None,
            owner_scope: None,
        };
        let after = RecordedDocument {
            url: "https://work.invalid/next?job=17#questions".into(),
            loader: "next-loader".into(),
            ..before.clone()
        };
        let receipt = |url: &str, request: &str| {
            let (origin, url_sha256) = request_digest(url).unwrap();
            json!({
                "frame":"root", "network_request":request,"status":200,
                "url_sha256":url_sha256,"body_sha256":"a".repeat(64),
                "origin_sha256":waypoint_domain::sha256_hex(origin.ascii_serialization().as_bytes()),
                "fetch_request_sha256":url_sha256,"redirected_from_fetch_sha256":null,
                "bodyless_get":true,"redirected":false
            })
        };
        let first = receipt(&before.url, "first-request");
        let next = receipt("https://work.invalid/next?job=17", "next-request");
        let report = |responses: Vec<Value>| {
            json!({
                "mode":"offline_response_replay","document_responses":responses,"omitted_document_responses":0
            })
        };
        let checkpoint = report(vec![first.clone()]);
        let complete = report(vec![first.clone(), next.clone()]);
        let matches_host =
            |report: &Value| initial_document_matches(report, "root", "first-request", &before.url);
        assert!(matches_host(&checkpoint));
        assert!(!matches_host(&complete));
        assert!(!matches_host(&report(vec![first.clone(), first.clone()])));
        for (key, bad) in [
            ("network_request", json!("stale")),
            ("frame", json!("sibling")),
            ("url_sha256", json!("b".repeat(64))),
            ("body_sha256", Value::Null),
            ("bodyless_get", json!(false)),
            ("status", json!(404)),
        ] {
            let mut changed = first.clone();
            changed[key] = bad;
            assert!(!matches_host(&report(vec![changed])), "{key}");
        }
        let event = (
            "Network.responseReceived".to_owned(),
            json!({"params":{
                "requestId":"next-request","loaderId":"next-loader","frameId":"root","status":200,
                "url_sha256":next["url_sha256"]
            }}),
        );
        let events = [event];
        let admitted = transition(&before, &after, &checkpoint, &complete, &events).unwrap();
        assert!(admitted.matches_destination(&after));
        assert!(!admitted.matches_destination(&before));
        let fresh_loader = RecordedDocument {
            loader: "reopened-loader".into(),
            ..after.clone()
        };
        assert!(!admitted.matches_destination(&fresh_loader));
        assert!(transition(&before, &after, &checkpoint, &complete, &[]).is_none());
        let mut event_changed = events.clone();
        for key in ["requestId", "url_sha256", "loaderId", "frameId"] {
            event_changed[0].1["params"][key] = json!("different");
            assert!(transition(&before, &after, &checkpoint, &complete, &event_changed).is_none());
            event_changed[0].1["params"][key] = events[0].1["params"][key].clone();
        }
        for (key, value) in [
            ("status", json!(302)),
            ("redirected", json!(true)),
            ("bodyless_get", json!(false)),
            ("frame", json!("other")),
            ("url_sha256", json!("c".repeat(64))),
            ("body_sha256", json!("missing")),
        ] {
            let mut mismatched = complete.clone();
            mismatched["document_responses"][1][key] = value;
            assert!(
                transition(&before, &after, &checkpoint, &mismatched, &events).is_none(),
                "{key}"
            );
        }
        let mut incomplete = complete.clone();
        incomplete["omitted_document_responses"] = json!(1);
        assert!(transition(&before, &after, &checkpoint, &incomplete, &events).is_none());
        let twice = report(vec![first.clone(), next.clone(), next.clone()]);
        assert!(transition(&before, &after, &checkpoint, &twice, &events).is_none());
        assert!(transition(&before, &after, &complete, &twice, &events).is_none());
        let new_scope = RecordedDocument {
            url: "https://other.invalid/next".into(),
            ..after.clone()
        };
        let same_loader = RecordedDocument {
            loader: before.loader.clone(),
            ..after.clone()
        };
        let reloaded = RecordedDocument {
            url: before.url.clone(),
            ..after.clone()
        };
        let new_owner = RecordedDocument {
            owner_scope: Some("new owner".into()),
            ..after.clone()
        };
        for unadmitted in [new_scope, same_loader, reloaded, new_owner] {
            assert!(transition(&before, &unadmitted, &checkpoint, &complete, &events).is_none());
        }
        let mut redirect = receipt("https://work.invalid/route", "next-request");
        redirect["status"] = 302.into();
        let mut redirected = next.clone();
        redirected["redirected"] = true.into();
        redirected["redirected_from_fetch_sha256"] = redirect["fetch_request_sha256"].clone();
        // The acknowledgments can arrive out of order.
        let chain = report(vec![first.clone(), redirected.clone(), redirect.clone()]);
        let proof = transition(&before, &after, &checkpoint, &chain, &events).unwrap();
        assert_eq!(proof.redirects.len(), 1);
        assert_eq!(proof.redirects[0].http_status, 302);
        assert!(transition(
            &before,
            &after,
            &checkpoint,
            &report(vec![first, redirected.clone()]),
            &events
        )
        .is_none());
        for (index, key, value) in [
            (1, "redirected_from_fetch_sha256", json!("c".repeat(64))),
            (2, "origin_sha256", json!("c".repeat(64))),
            (2, "bodyless_get", json!(false)),
            (2, "status", json!(304)),
            (2, "network_request", json!("different-request")),
            (2, "url_sha256", next["url_sha256"].clone()),
            (
                2,
                "fetch_request_sha256",
                next["fetch_request_sha256"].clone(),
            ),
        ] {
            let mut changed = chain.clone();
            changed["document_responses"][index][key] = value;
            assert!(
                transition(&before, &after, &checkpoint, &changed, &events).is_none(),
                "{key}"
            );
        }
        let mut disconnected = chain.clone();
        disconnected["document_responses"][1]["redirected"] = false.into();
        disconnected["document_responses"][1]["redirected_from_fetch_sha256"] = Value::Null;
        assert!(transition(&before, &after, &checkpoint, &disconnected, &events).is_none());
        let mut cyclic = chain;
        cyclic["document_responses"][2]["redirected"] = true.into();
        cyclic["document_responses"][2]["redirected_from_fetch_sha256"] =
            redirected["fetch_request_sha256"].clone();
        assert!(transition(&before, &after, &checkpoint, &cyclic, &events).is_none());
    }
}

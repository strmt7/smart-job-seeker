//! Bind repeated action labels to the nearest semantic job entry in one DOM read.
//! This observation has no authority to open a URL.
use super::{
    anchor_label, anchor_references, application_label, text_prefix, walk_with_context, CdpDriver,
};
use serde_json::Value;
use std::collections::HashMap;
use url::Url;
use waypoint_applications::driver::{DriverError, PageLink, PAGE_LINK_LIMIT};
use waypoint_domain::posting_identity::same_identity_text;

/// Facts already saved for a listing. Never inferred from the candidate link.
#[derive(Clone, Copy)]
pub struct OpeningIdentity<'a> {
    pub title: &'a str,
    pub employer: &'a str,
    pub location: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
struct Label {
    backend: Option<u64>,
    text: String,
    matches: bool,
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Entry {
    backend: Option<u64>,
    heading: Option<Label>,
    level: u8,
    competing: bool,
    location: Option<Label>,
    employer: Option<Label>,
    // Unlabelled metadata is accepted only at the start of an entry.
    details: u8,
    unbound_location: bool,
    has_action: bool,
    prose: Vec<u64>,
}

#[derive(Clone, Copy, Default)]
struct Context {
    owner: usize,
    excluded: bool,
    parent: Option<u64>,
}

fn has_token(attrs: &HashMap<String, String>, name: &str, token: &str) -> bool {
    attrs
        .get(name)
        .is_some_and(|tokens| tokens.split_ascii_whitespace().any(|t| t == token))
}

impl Entry {
    fn observe(
        &mut self,
        node: &Value,
        tag: &str,
        attrs: &HashMap<String, String>,
        context: &mut Context,
        backend: Option<u64>,
        target: OpeningIdentity<'_>,
    ) {
        let prop = |token| has_token(attrs, "itemprop", token);
        // Keep only native references. Read the visible prose after resolving
        // the owner, never the text of an input, anchor or unrelated card.
        if tag == "p"
            && !context.excluded
            && !self.has_action
            && !self.competing
            && self.heading.as_ref().is_some_and(|h| h.matches)
            && !prop("jobLocation")
            && !prop("hiringOrganization")
            && self.prose.len() < 4
            && node["children"].as_array().is_some_and(|children| {
                children.len() == 1
                    && children[0]["nodeName"] == "#text"
                    && children[0]["nodeValue"]
                        .as_str()
                        .is_some_and(suitable_prose)
            })
        {
            if let Some(id) = backend {
                self.prose.push(id);
            }
        }
        let level = match tag.as_bytes() {
            [b'h', n @ b'1'..=b'6'] => Some(n - b'0'),
            _ if attrs.get("role").is_some_and(|r| r == "heading") => Some(
                attrs
                    .get("aria-level")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(2),
            ),
            _ if prop("title") => Some(2),
            _ => None,
        };
        let company = prop("hiringOrganization");
        let place = prop("jobLocation") || prop("addressLocality");
        if !context.excluded && (level.is_some() || company || place) {
            context.excluded = true;
            let (text, clipped) = text_prefix(node, 2048, false);
            self.competing |= clipped
                || text.trim().is_empty()
                || (company && place)
                || (level.is_some() && (company || place))
                || attrs.contains_key("itemref");
            let label = |expected: &str| Label {
                backend,
                text: text.clone(),
                matches: !expected.trim().is_empty() && same_identity_text(&text, expected),
            };
            if let Some(level) = level {
                let heading = label(target.title);
                if self.heading.is_some() {
                    self.competing |= level <= self.level || heading.matches;
                    self.details = 2;
                } else {
                    self.level = level;
                    self.heading = Some(heading);
                }
            } else if company {
                self.competing |= self.has_action || self.employer.is_some();
                self.employer = Some(label(target.employer));
            } else {
                self.competing |= self.has_action || self.location.is_some();
                self.location = Some(label(target.location));
            }
        }
        // In unstructured cards only accept adjacent whole values. Never
        // search past a description or use a word embedded in a sentence.
        if tag == "#text"
            && !context.excluded
            && self.heading.as_ref().is_some_and(|h| h.matches)
            && !self.has_action
            && (self.location.is_none() || self.employer.is_none() && self.details < 2)
        {
            if let Some(value) = node
                .get("nodeValue")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let detail = || Label {
                    backend: context.parent,
                    text: value.to_owned(),
                    matches: true,
                };
                let at_target = !target.location.trim().is_empty()
                    && same_identity_text(value, target.location);
                if self.details >= 2 {
                    // This later mention cannot establish a location, but it
                    // can keep a competing card from being silently excluded.
                    self.unbound_location |= at_target;
                } else if !target.employer.trim().is_empty()
                    && same_identity_text(value, target.employer)
                    && self.employer.is_none()
                {
                    self.employer = Some(detail());
                } else if at_target && self.location.is_none() {
                    self.location = Some(detail());
                } else {
                    self.details = 2;
                }
                self.details = self.details.saturating_add(1).min(2);
            }
        }
        context.parent = backend;
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Occurrence {
    link: PageLink,
    recognized: bool,
    entry: usize,
    backend: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
enum Scope {
    Page,
    Entry(usize),
    Unclear,
}

/// Ephemeral evidence for one destination check. Retain every occurrence until
/// after attribution, including duplicates of the same label and URL.
#[derive(Debug, PartialEq, Eq)]
pub struct JobLinkSnapshot {
    entries: Vec<Entry>,
    occurrences: Vec<Occurrence>,
    scope: Scope,
    visible_prose: Vec<String>,
}

fn suitable_prose(text: &str) -> bool {
    !text.trim().is_empty()
        && text.len() <= 384
        && !text.contains(['@', '?', '#', '/', '\\', '='])
        && !text.contains("<|")
        && !text.contains("|>")
        && !text.chars().any(char::is_control)
}

impl CdpDriver {
    /// Read anchors, native owners and heading evidence from a single document.
    /// Use the saved opening when available. The caller must
    /// recheck the complete snapshot and URL before following any destination.
    /// # Errors
    /// Reports an unavailable document.
    pub fn job_link_snapshot(
        &mut self,
        role: Option<OpeningIdentity<'_>>,
    ) -> Result<JobLinkSnapshot, DriverError> {
        let root = self.document()?;
        let mut snapshot = scan(&root, role, false);
        if snapshot.has_application_links() && !snapshot.verify_rendered(&node_ids(&root), self)? {
            snapshot.scope = Scope::Unclear;
        }
        Ok(snapshot)
    }

    /// Narrow previously vetted suggestions to visible links belonging to
    /// the saved opening. Never add a destination or promote one to an action.
    /// # Errors
    /// Refuses incomplete inventories, unclear ownership and failed native reads.
    pub fn job_link_suggestions(
        &mut self,
        role: OpeningIdentity<'_>,
        base: &Url,
        candidates: &[PageLink],
    ) -> Result<(JobLinkSnapshot, Vec<PageLink>), DriverError> {
        let root = self.document()?;
        let mut snapshot = scan(&root, Some(role), false);
        let nodes = node_ids(&root);
        if !snapshot.verify_rendered(&nodes, self)? {
            return Err(DriverError(
                "Check which opening these links belong to.".into(),
            ));
        }
        let eligible = snapshot.suggestion_nodes(base);
        let mut verified = Vec::new();
        for candidate in candidates {
            if let Some(id) = eligible
                .get(&candidate.url)
                .copied()
                .flatten()
                .filter(|item| item.link.label == candidate.label)
                .and_then(|item| nodes.get(&item.backend?))
            {
                if self
                    .rendered_link_text(*id)?
                    .is_some_and(|seen| same_identity_text(&seen, &candidate.label))
                {
                    verified.push(candidate.clone());
                }
            }
        }
        if !verified.is_empty() {
            if let Some(entry) = snapshot.prose_owner() {
                snapshot.visible_prose = self.opening_prose(entry, &nodes, role.title)?;
            }
        }
        Ok((snapshot, verified))
    }

    fn opening_prose(
        &mut self,
        entry: &Entry,
        nodes: &HashMap<u64, u64>,
        title: &str,
    ) -> Result<Vec<String>, DriverError> {
        let Some(id) = entry
            .heading
            .as_ref()
            .and_then(|h| h.backend)
            .and_then(|id| nodes.get(&id))
        else {
            return Ok(vec![]);
        };
        if entry.prose.is_empty()
            || !self
                .rendered_link_text(*id)?
                .is_some_and(|s| same_identity_text(&s, title))
        {
            return Ok(vec![]);
        }
        let mut visible = Vec::new();
        for node in entry.prose.iter().filter_map(|id| nodes.get(id)) {
            if let Some(text) = self
                .rendered_link_text(*node)?
                .filter(|s| suitable_prose(s))
            {
                visible.push(text);
            }
        }
        Ok(visible)
    }
}

// Only backend identifiers may participate in comparisons across reads.
fn node_ids(root: &Value) -> HashMap<u64, u64> {
    let mut nodes = HashMap::new();
    super::walk_with_visibility(root, false, false, &mut |node, _, hidden| {
        if hidden {
            return false;
        }
        if let (Some(key), Some(id)) = (node["backendNodeId"].as_u64(), node["nodeId"].as_u64()) {
            nodes.insert(key, id);
        }
        true
    });
    nodes
}

impl JobLinkSnapshot {
    /// Advisory context for this opening only. Included in snapshot equality.
    pub fn visible_prose(&self) -> &[String] {
        &self.visible_prose
    }

    fn prose_owner(&self) -> Option<&Entry> {
        let entry = match self.scope {
            Scope::Page if self.entries.iter().skip(1).all(|e| e.heading.is_none()) => {
                self.entries.first()?
            }
            Scope::Entry(index) => self.entries.get(index)?,
            _ => return None,
        };
        (!entry.competing
            && entry.heading.as_ref()?.matches
            && entry.location.as_ref().is_none_or(|v| v.matches)
            && entry.employer.as_ref().is_none_or(|v| v.matches))
        .then_some(entry)
    }
    // Index once. Every occurrence reserves its canonical URL, including
    // other openings and recognized actions. A second occurrence disqualifies it.
    fn suggestion_nodes(&self, base: &Url) -> HashMap<String, Option<&Occurrence>> {
        let mut by_url = HashMap::new();
        for item in &self.occurrences {
            let Ok(url) = base.join(&item.link.url) else {
                continue;
            };
            let eligible = !item.recognized
                && match self.scope {
                    Scope::Unclear => false,
                    Scope::Page => item.entry == 0 || self.entries[item.entry].heading.is_none(),
                    Scope::Entry(owner) => item.entry == owner,
                };
            by_url
                .entry(url.to_string())
                .and_modify(|slot| *slot = None)
                .or_insert(eligible.then_some(item));
        }
        by_url
    }

    // CDP node IDs are session-local and can change on each getDocument.
    // Never persist them or use them in the comparison between snapshots.
    fn verify_rendered(
        &self,
        nodes: &HashMap<u64, u64>,
        browser: &mut CdpDriver,
    ) -> Result<bool, DriverError> {
        if self.scope == Scope::Unclear || self.occurrences.len() >= PAGE_LINK_LIMIT {
            return Ok(false);
        }
        let mut evidence = Vec::new();
        if let Scope::Entry(owner) = self.scope {
            let entry = &self.entries[owner];
            // A company name used to exclude a same-city rival must be
            // rendered too. Hidden metadata alone cannot break a tie.
            for rival in self.entries.iter().filter(|e| {
                e.backend != entry.backend
                    && e.heading.as_ref().is_some_and(|h| h.matches)
                    && e.location.as_ref().is_some_and(|l| l.matches)
            }) {
                let Some(company) = &rival.employer else {
                    return Ok(false);
                };
                evidence.push((company.backend, company.text.as_str()));
            }
            for label in [&entry.heading, &entry.location, &entry.employer]
                .into_iter()
                .flatten()
            {
                evidence.push((label.backend, label.text.as_str()));
            }
        }
        for item in &self.occurrences {
            if item.recognized
                && (self.scope == Scope::Page || self.scope == Scope::Entry(item.entry))
            {
                evidence.push((item.backend, item.link.label.as_str()));
            }
        }
        if evidence.is_empty() {
            return Ok(true);
        }
        for (backend, expected) in evidence {
            let Some(id) = backend.and_then(|key| nodes.get(&key)) else {
                return Ok(false);
            };
            if !browser
                .rendered_link_text(*id)?
                .is_some_and(|seen| same_identity_text(&seen, expected))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether this page has any application links, including ambiguous ones.
    pub fn has_application_links(&self) -> bool {
        self.occurrences.iter().any(|a| a.recognized)
    }

    /// All anchor occurrences for the page-wide label and destination checks.
    pub fn inventory(&self) -> Vec<(PageLink, bool)> {
        self.occurrences
            .iter()
            .map(|anchor| (anchor.link.clone(), anchor.recognized))
            .collect()
    }

    /// Return raw candidate hrefs only. None means incomplete or conflicting
    /// ownership. All ordinary URL and action checks remain with the caller.
    pub fn application_hrefs(&self, base: &Url) -> Option<Vec<String>> {
        if self.occurrences.len() >= PAGE_LINK_LIMIT || self.scope == Scope::Unclear {
            return None;
        }
        let mut hrefs = Vec::new();
        for anchor in self.occurrences.iter().filter(|a| a.recognized) {
            if let Scope::Entry(owner) = self.scope {
                if anchor.entry != owner {
                    continue;
                }
                let target = base.join(&anchor.link.url).ok()?;
                if anchor.backend.is_none()
                    || self.occurrences.iter().any(|other| {
                        other.entry != owner
                            && base.join(&other.link.url).is_ok_and(|url| url == target)
                    })
                {
                    return None;
                }
            }
            if !hrefs.contains(&anchor.link.url) {
                hrefs.push(anchor.link.url.clone());
            }
        }
        Some(hrefs)
    }
}

/// Preserve the original first-occurrence behavior for generic form review.
pub(super) fn unique_anchors(root: &Value) -> Vec<(PageLink, bool)> {
    scan(root, None, true)
        .occurrences
        .into_iter()
        .map(|a| (a.link, a.recognized))
        .collect()
}

fn scan(root: &Value, role: Option<OpeningIdentity<'_>>, unique: bool) -> JobLinkSnapshot {
    let referenced = anchor_references(root);
    let mut entries = vec![Entry::default()];
    let mut occurrences: Vec<Occurrence> = Vec::new();
    let mut visit = |node: &Value,
                     attrs: &HashMap<String, String>,
                     control: bool,
                     hidden: bool,
                     mut context: Context| {
        if hidden || occurrences.len() >= PAGE_LINK_LIMIT {
            return None;
        }
        let tag = node
            .get("nodeName")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(tag.as_str(), "script" | "style" | "template" | "noscript") {
            return None;
        }
        let backend = node
            .get("backendNodeId")
            .and_then(Value::as_u64)
            .filter(|id| *id != 0);
        if let Some(target) = role {
            let posting = attrs.contains_key("itemscope")
                && [
                    "https://schema.org/JobPosting",
                    "http://schema.org/JobPosting",
                ]
                .iter()
                .any(|value| has_token(attrs, "itemtype", value));
            if posting
                || matches!(tag.as_str(), "article" | "section" | "li" | "tr")
                || matches!(
                    attrs.get("role").map(String::as_str),
                    Some("article" | "listitem" | "row")
                )
            {
                context.owner = entries.len();
                entries.push(Entry {
                    backend,
                    competing: attrs.contains_key("itemref"),
                    ..Entry::default()
                });
            }
            context.excluded |= control || matches!(tag.as_str(), "a" | "button" | "label");
            entries[context.owner].observe(node, &tag, attrs, &mut context, backend, target);
        }
        let owner = context.owner;
        if tag == "a" {
            if let Some(href) = attrs
                .get("href")
                .filter(|h| !h.trim().is_empty() && h.len() <= 2048)
            {
                let name = anchor_label(node, attrs, &referenced)
                    .filter(|text| !text.is_empty() && text.chars().count() <= 200);
                let recognized = name
                    .as_deref()
                    .is_some_and(|text| application_label(text, attrs));
                if recognized && role.is_some() {
                    let entry = &mut entries[owner];
                    entry.has_action = true;
                    entry.competing |= entry.heading.is_none();
                }
                let link = PageLink {
                    url: href.clone(),
                    label: name.unwrap_or_else(|| "Label unavailable".into()),
                };
                if !unique || !occurrences.iter().any(|a| a.link == link) {
                    occurrences.push(Occurrence {
                        link,
                        recognized,
                        entry: owner,
                        backend,
                    });
                }
            }
        }
        Some(context)
    };
    walk_with_context(root, false, false, Context::default(), &mut visit);
    let scope = role.map_or(Scope::Page, |target| {
        resolve_scope(root, target.title, &entries)
    });
    JobLinkSnapshot {
        entries,
        occurrences,
        scope,
        visible_prose: Vec::new(),
    }
}

fn resolve_scope(root: &Value, title: &str, entries: &[Entry]) -> Scope {
    let (text, truncated) = text_prefix(root, 32_000, true);
    let lines = text
        .lines()
        .filter(|line| same_identity_text(line, title))
        .count();
    let titled = || {
        entries
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, e)| e.heading.as_ref().is_some_and(|h| h.matches))
    };
    let count = titled().count();
    if truncated || title.trim().is_empty() || lines > count.max(1) {
        return Scope::Unclear;
    }
    if count == 0 {
        return if entries
            .iter()
            .skip(1)
            .any(|e| e.has_action && e.heading.is_some())
        {
            Scope::Unclear
        } else {
            Scope::Page
        };
    }
    if titled().any(|(_, e)| e.competing || e.backend.is_none() || e.unbound_location)
        || entries
            .iter()
            .any(|e| e.has_action && (e.heading.is_none() || e.competing))
    {
        return Scope::Unclear;
    }
    let multiple = count > 1 || entries.iter().filter(|e| e.has_action).nth(1).is_some();
    let mut matching = titled().filter(|(_, e)| match e.location.as_ref() {
        Some(location) => location.matches,
        None => !multiple,
    });
    let Some((index, entry)) = matching.next() else {
        return Scope::Unclear;
    };
    if matching.next().is_none() {
        return if entry
            .employer
            .as_ref()
            .is_none_or(|company| company.matches)
        {
            Scope::Entry(index)
        } else {
            Scope::Unclear
        };
    }
    // A missing company cannot eliminate a rival opening in the same city.
    // Disambiguate only when every tied entry states its employer.
    let mut selected = None;
    for (i, e) in titled().filter(|(_, e)| e.location.as_ref().is_some_and(|l| l.matches)) {
        let Some(company) = &e.employer else {
            return Scope::Unclear;
        };
        if company.matches && selected.replace(i).is_some() {
            return Scope::Unclear;
        }
    }
    selected.map_or(Scope::Unclear, Scope::Entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn card(id: u64, city: &str, href: &str) -> Value {
        json!({"nodeName":"ARTICLE","backendNodeId":id,"children":[
          {"nodeName":"H2","children":[{"nodeName":"#text","nodeValue":"Designer"}]},
          {"nodeName":"P","children":[{"nodeName":"#text","nodeValue":city,"backendNodeId":id+1}]},
          {"nodeName":"A","backendNodeId":id+2,"attributes":["href",href],"children":[{"nodeName":"#text","nodeValue":"Apply"}]}
        ]})
    }
    fn observe(a: Value, b: Value) -> JobLinkSnapshot {
        scan(
            &json!({"nodeName":"BODY","children":[a,b]}),
            Some(OpeningIdentity {
                title: "Designer",
                location: "Paris",
                employer: "Studio",
            }),
            false,
        )
    }
    #[test]
    fn opening_context_excludes_other_employers_and_sensitive_link_text() {
        let mut selected = card(8, "Paris", "/start");
        let children = selected["children"].as_array_mut().unwrap();
        for (id, value) in [
            (21, "Details of this position"),
            (22, "https://example.org/?id=123"),
            (23, "person@example.org"),
        ] {
            children.insert(
                2,
                json!({"nodeName":"P","backendNodeId":id,
                "children":[{"nodeName":"#text","nodeValue":value}]}),
            );
        }
        let mut other = card(3, "Berlin", "/elsewhere");
        other["children"][1]["backendNodeId"] = json!(77);
        let mut snapshot = observe(other.clone(), selected.clone());
        assert_eq!(snapshot.prose_owner().unwrap().prose, [21]);
        let fresh = observe(other, selected.clone());
        assert_eq!(snapshot, fresh);
        snapshot.visible_prose.push("Updated terms".into());
        assert_ne!(snapshot, fresh);
        assert!(observe(card(3, "Paris", "/elsewhere"), selected)
            .prose_owner()
            .is_none());
    }

    #[test]
    fn keep_aliases_until_ownership_is_established() {
        let base = Url::parse("https://example.org/jobs").unwrap();
        let other = card(1, "Berlin", "/open");
        let target = card(4, "Paris", "/open");
        let seen = observe(other.clone(), target.clone());
        assert_eq!(seen.inventory().len(), 2);
        assert!(seen.application_hrefs(&base).is_none());
        let seen = observe(other.clone(), card(4, "Paris", "/other"));
        assert_eq!(seen.application_hrefs(&base), Some(vec!["/other".into()]));
        assert_ne!(seen, observe(other, card(7, "Paris", "/other")));
    }
    #[test]
    fn require_unambiguous_preceding_evidence() {
        let other = card(1, "Berlin", "/de");
        let target = || card(4, "Paris", "/fr");
        let mut hidden = target();
        hidden["children"][1]["attributes"] = json!(["hidden", ""]);
        let mut prose = target();
        prose["children"]
            .as_array_mut()
            .unwrap()
            .insert(1, json!({"nodeName":"#text","nodeValue":"Other sites:"}));
        let mut early = target();
        early["children"].as_array_mut().unwrap().rotate_right(1);
        for bad in [hidden, prose, early] {
            assert_eq!(observe(other.clone(), bad).scope, Scope::Unclear);
        }
        assert_eq!(
            observe(target(), card(8, "Paris", "/other")).scope,
            Scope::Unclear
        );
        let many = (0..PAGE_LINK_LIMIT).map(|_| target()).collect::<Vec<_>>();
        let root = json!({"nodeName":"BODY","children":many});
        assert_eq!(unique_anchors(&root).len(), 1);
        assert!(scan(&root, None, false)
            .application_hrefs(&Url::parse("https://example.org/").unwrap())
            .is_none());
    }

    fn employer_card(id: u64, company: &str, href: &str) -> Value {
        let mut entry = card(id, "Paris", href);
        entry["children"].as_array_mut().unwrap().insert(
            1,
            json!({
                "nodeName":"SPAN","backendNodeId":id+3,
                "attributes":["itemprop","hiringOrganization"],
                "children":[{"nodeName":"#text","nodeValue":company}]
            }),
        );
        entry
    }

    #[test]
    fn only_a_unique_employer_can_break_a_location_tie() {
        let selected = || employer_card(1, "Studio", "/a");
        let competitor = || employer_card(8, "Atelier", "/b");
        assert_eq!(observe(selected(), competitor()).scope, Scope::Entry(1));
        assert_eq!(observe(competitor(), selected()).scope, Scope::Entry(2));
        for other in [employer_card(8, "Studio", "/b"), card(8, "Paris", "/b")] {
            assert_eq!(observe(selected(), other).scope, Scope::Unclear);
        }
        let mut unnamed = competitor();
        unnamed["children"][1]["attributes"] = json!([]);
        assert_eq!(observe(selected(), unnamed).scope, Scope::Unclear);
        assert_eq!(
            observe(card(1, "London", "/a"), competitor()).scope,
            Scope::Unclear
        );
    }
    #[test]
    fn a_label_or_destination_change_invalidates_the_original_observation() {
        let selected = || employer_card(1, "Studio", "/a");
        let competitor = || employer_card(8, "Atelier", "/b");
        let seen = observe(selected(), competitor());
        assert_ne!(seen, observe(selected(), employer_card(8, "Other", "/b")));
        assert_ne!(
            seen,
            observe(employer_card(1, "Studio", "/new"), competitor())
        );
        let mut changed = selected();
        changed["children"][1]["backendNodeId"] = json!(48);
        assert_ne!(seen, observe(changed, competitor()));
    }
}

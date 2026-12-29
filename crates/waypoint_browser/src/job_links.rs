//! Bind repeated action labels to the nearest semantic job entry in one DOM read.
//! This observation has no authority to open a URL.
use super::{
    anchor_label, anchor_references, application_label, text_prefix, walk_with_context, CdpDriver,
};
use serde_json::Value;
use url::Url;
use waypoint_applications::driver::{DriverError, PageLink, PAGE_LINK_LIMIT};
use waypoint_domain::posting_identity::same_identity_text;

#[derive(Default, Debug, PartialEq, Eq)]
struct Entry {
    backend: Option<u64>,
    heading: Option<(u8, bool)>,
    competing: bool,
    location: Option<u64>,
    saw_detail: bool,
    has_action: bool,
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
}

impl CdpDriver {
    /// Read anchors, native owners and heading evidence from a single document.
    /// The optional pair is the saved title and location. The caller must
    /// recheck the complete snapshot and URL before following any destination.
    /// # Errors
    /// Reports an unavailable document.
    pub fn job_link_snapshot(
        &mut self,
        role: Option<(&str, &str)>,
    ) -> Result<JobLinkSnapshot, DriverError> {
        Ok(scan(&self.document()?, role, false))
    }
}

impl JobLinkSnapshot {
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

fn scan(root: &Value, role: Option<(&str, &str)>, unique: bool) -> JobLinkSnapshot {
    let referenced = anchor_references(root);
    let mut entries = vec![Entry::default()];
    let mut occurrences: Vec<Occurrence> = Vec::new();
    let mut visit = |node: &Value,
                     attrs: &std::collections::HashMap<String, String>,
                     control: bool,
                     hidden: bool,
                     (mut owner, mut excluded): (usize, bool)| {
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
        if let Some((title, place)) = role {
            let aria = attrs.get("role").map(String::as_str);
            if matches!(tag.as_str(), "article" | "section" | "li" | "tr")
                || matches!(aria, Some("article" | "listitem" | "row"))
            {
                owner = entries.len();
                entries.push(Entry {
                    backend,
                    ..Entry::default()
                });
            }
            let entry = &mut entries[owner];
            excluded |= control || matches!(tag.as_str(), "a" | "button" | "label");
            let level = match tag.as_bytes() {
                [b'h', n @ b'1'..=b'6'] => Some(n - b'0'),
                _ if aria == Some("heading") => Some(
                    attrs
                        .get("aria-level")
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(2),
                ),
                _ => None,
            };
            if let Some(level) = level {
                excluded = true;
                let (heading, clipped) = text_prefix(node, 2048, true);
                let matches =
                    !clipped && !title.trim().is_empty() && same_identity_text(&heading, title);
                if let Some((primary, _)) = entry.heading {
                    entry.competing |= level <= primary || matches;
                } else {
                    entry.heading = Some((level, matches));
                }
            }
            // Only the first visible detail following a heading can identify the
            // region. A city mentioned later in the description is weak evidence.
            if tag == "#text"
                && !excluded
                && !entry.saw_detail
                && entry.heading.is_some()
                && !entry.has_action
            {
                if let Some(detail) = node
                    .get("nodeValue")
                    .and_then(Value::as_str)
                    .filter(|v| !v.trim().is_empty())
                {
                    entry.saw_detail = true;
                    if !place.trim().is_empty() && same_identity_text(detail, place) {
                        entry.location = backend;
                    }
                }
            }
        }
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
        Some((owner, excluded))
    };
    walk_with_context(root, false, false, (0, false), &mut visit);
    let scope = role.map_or(Scope::Page, |(title, _)| {
        resolve_scope(root, title, &entries, &occurrences)
    });
    JobLinkSnapshot {
        entries,
        occurrences,
        scope,
    }
}

fn resolve_scope(root: &Value, title: &str, entries: &[Entry], links: &[Occurrence]) -> Scope {
    if !links.iter().any(|a| a.recognized) {
        return Scope::Page;
    }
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
            .filter(|(_, e)| matches!(e.heading, Some((_, true))))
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
    if titled().any(|(_, e)| e.competing || e.backend.is_none())
        || entries
            .iter()
            .any(|e| e.has_action && (e.heading.is_none() || e.competing))
    {
        return Scope::Unclear;
    }
    let multiple = count > 1 || entries.iter().filter(|e| e.has_action).nth(1).is_some();
    let mut matching = titled().filter(|(_, e)| !multiple || e.location.is_some());
    match (matching.next(), matching.next()) {
        (Some((index, _)), None) => Scope::Entry(index),
        _ => Scope::Unclear,
    }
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
            Some(("Designer", "Paris")),
            false,
        )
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
}

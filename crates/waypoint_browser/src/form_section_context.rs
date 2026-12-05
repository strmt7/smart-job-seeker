//! Resolve bounded section paths without confusing advisory labels with identity.
use super::form_tree_scan::GroupContext;
use std::collections::HashMap;
use waypoint_applications::form_mapping::FormSection;

/// Retains section candidates and one bounded native heading cache per inspection.
pub(super) struct SectionContextResolver<'a> {
    field_containers: &'a HashMap<u64, Vec<GroupContext>>,
    referenced: &'a HashMap<String, Option<String>>,
    group_scan_incomplete: bool,
    checked_section_headings: HashMap<u64, Option<String>>,
}

impl<'a> SectionContextResolver<'a> {
    /// Binds one inspection's static group/reference observations.
    pub(super) fn new(
        field_containers: &'a HashMap<u64, Vec<GroupContext>>,
        referenced: &'a HashMap<String, Option<String>>,
        group_scan_incomplete: bool,
    ) -> Self {
        Self {
            field_containers,
            referenced,
            group_scan_incomplete,
            checked_section_headings: HashMap::new(),
        }
    }

    /// Returns the field display label and verified section path. The caller
    /// supplies the existing bounded native heading read; unavailable or
    /// ambiguous paths retain review walls and no partial selectable path.
    pub(super) fn resolve(
        &mut self,
        node_id: u64,
        input_type: &str,
        mut label: String,
        walls: &mut Vec<String>,
        mut rendered_heading: impl FnMut(u64) -> Option<String>,
    ) -> (String, Vec<FormSection>) {
        let mut section_path = Vec::new();
        let mut section_context_complete = !self.group_scan_incomplete;
        if let Some(groups) = self.field_containers.get(&node_id) {
            if groups.len() > 8 {
                section_context_complete = false;
                walls.push("field group nesting exceeds the inspection limit".into());
            }
            let mut context = Vec::new();
            for (group_id, legend, group_ref, heading, ambiguous, inferred) in groups.iter().take(8)
            {
                if *ambiguous {
                    section_context_complete = false;
                    walls.push("a section heading is ambiguous; review the form manually".into());
                    continue;
                }
                let verified_heading = if let Some(node) = heading {
                    let text = if let Some(text) = self.checked_section_headings.get(node) {
                        text.clone()
                    } else if self.checked_section_headings.len() < 32 {
                        let text = rendered_heading(*node);
                        self.checked_section_headings.insert(*node, text.clone());
                        text
                    } else {
                        None
                    };
                    if text.is_none() {
                        section_context_complete = false;
                        walls.push(
                            "a section heading could not be verified; review the form manually"
                                .into(),
                        );
                        continue;
                    }
                    text
                } else {
                    None
                };
                let group = if let Some(ids) = group_ref {
                    let parts: Vec<_> = ids.split_whitespace().collect();
                    if ids.len() <= 512 && !parts.is_empty() && parts.len() <= 16 {
                        parts
                            .iter()
                            .map(|id| self.referenced.get(*id).and_then(Option::as_ref))
                            .collect::<Option<Vec<_>>>()
                            .map(|parts| {
                                parts
                                    .into_iter()
                                    .map(String::as_str)
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            })
                    } else {
                        None
                    }
                } else {
                    verified_heading.or_else(|| Some(legend.clone()))
                };
                if let Some(group) =
                    group.filter(|group| !group.trim().is_empty() && group.len() <= 500)
                {
                    // Keep structural identity even when the display path deduplicates
                    // an equal legend. Repeated records may have identical labels.
                    section_path.push(waypoint_applications::form_mapping::FormSection {
                        id: format!("group:{group_id}"),
                        label: group.clone(),
                        inferred: *inferred,
                    });
                    if !label.eq_ignore_ascii_case(&group)
                        && !context.iter().any(|existing: &String| {
                            existing
                                .strip_prefix("Possible section: ")
                                .unwrap_or(existing)
                                .eq_ignore_ascii_case(&group)
                        })
                    {
                        context.push(if *inferred {
                            format!("Possible section: {group}")
                        } else {
                            group
                        });
                    }
                } else {
                    section_context_complete = false;
                    walls.push(
                        "a field group has an unresolved or ambiguous accessible label".into(),
                    );
                }
            }
            // Radio options keep their leaf labels. The aggregate field
            // carries the verified sections separately for final review.
            if input_type != "radio" && !context.is_empty() {
                context.push(label);
                label = context.join(" — ");
            }
        }

        // A verified parent cannot stand in for an unresolved child section.
        // Keep the inspection warning, but expose no selectable partial path.
        if !section_context_complete {
            section_path.clear();
        }
        (label, section_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_headings_reuse_native_observation_and_preserve_radio_leaf() {
        let group = (100, "Static".into(), None, Some(500), false, false);
        let groups = HashMap::from([(1, vec![group.clone()]), (2, vec![group])]);
        let refs = HashMap::new();
        let mut resolver = SectionContextResolver::new(&groups, &refs, false);
        let mut reads = 0;
        let mut walls = Vec::new();
        let (label, path) = resolver.resolve(1, "text", "Email".into(), &mut walls, |node| {
            assert_eq!(node, 500);
            reads += 1;
            Some("Rendered section".into())
        });
        assert_eq!(label, "Rendered section — Email");
        assert_eq!(path.len(), 1);
        assert_eq!(path[0].id, "group:100");
        let (label, radio_path) = resolver.resolve(2, "radio", "Option".into(), &mut walls, |_| {
            reads += 1;
            None
        });
        assert_eq!(label, "Option");
        assert_eq!(radio_path, path);
        assert_eq!(reads, 1);
        assert!(walls.is_empty());
    }

    #[test]
    fn incomplete_child_clears_partial_identity_and_heading_budget_is_shared() {
        let mut groups = HashMap::new();
        for node in 1..=33 {
            groups.insert(
                node,
                vec![(node, "Static".into(), None, Some(node + 500), false, false)],
            );
        }
        groups.insert(
            34,
            vec![
                (90, "Parent".into(), None, None, false, false),
                (91, "Child".into(), None, None, true, false),
            ],
        );
        let refs = HashMap::new();
        let mut resolver = SectionContextResolver::new(&groups, &refs, false);
        let mut reads = 0;
        let mut walls = Vec::new();
        for node in 1..=33 {
            let (_, path) = resolver.resolve(node, "text", "Field".into(), &mut walls, |_| {
                reads += 1;
                Some("Rendered".into())
            });
            assert_eq!(path.len(), usize::from(node <= 32));
        }
        assert_eq!(reads, 32);
        let (label, path) =
            resolver.resolve(34, "text", "Field".into(), &mut walls, |_| unreachable!());
        assert_eq!(label, "Parent — Field");
        assert!(path.is_empty());
        assert!(walls
            .iter()
            .any(|wall| wall.contains("could not be verified")));
        assert!(walls.iter().any(|wall| wall.contains("ambiguous")));
    }
}

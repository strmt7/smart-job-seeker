//! Validation messages and required-field observations from the current form inspection.
use super::{Control, DriverError, INVALID_FIELD_REVIEW_PREFIX};
/// Label observations needed to decide whether a nearby marker check is admissible.
pub(super) struct RequiredMarkerEvidence {
    pub(super) label_unverified: bool,
    pub(super) visible_label_required_marker: bool,
    pub(super) has_label_candidate: bool,
    pub(super) has_placeholder: bool,
}
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// Owns validation-message caching and the existing required-marker observation budgets.
pub(super) struct FieldValidationContext<'a> {
    error_nodes: &'a HashMap<String, Option<u64>>,
    radio_group_required: &'a HashMap<u64, bool>,
    checked_errors: HashMap<u64, Option<String>>,
    error_check_started: Instant,
    required_marker_checks: usize,
    marker_started: Instant,
}

impl<'a> FieldValidationContext<'a> {
    /// Starts the validation-message observation budget at the original inspection boundary.
    pub(super) fn new(
        error_nodes: &'a HashMap<String, Option<u64>>,
        radio_group_required: &'a HashMap<u64, bool>,
    ) -> Self {
        let error_check_started = Instant::now();
        Self {
            error_nodes,
            radio_group_required,
            checked_errors: HashMap::new(),
            error_check_started,
            required_marker_checks: 0,
            marker_started: error_check_started,
        }
    }
    /// Starts the independent required-marker observation budget.
    pub(super) fn start_marker_budget(&mut self) {
        self.marker_started = Instant::now();
    }
    /// Appends a review wall for a field reporting invalid state; the callback
    /// supplies the same bounded native error-text read and unavailable text remains explicit.
    pub(super) fn review_invalid(
        &mut self,
        control: &Control,
        label: &str,
        walls: &mut Vec<String>,
        mut rendered_error: impl FnMut(u64) -> Option<String>,
    ) {
        if control.attrs.get("aria-invalid").is_some_and(|value| {
            let value = value.trim();
            !value.is_empty() && !value.eq_ignore_ascii_case("false")
        }) {
            let short_label: String = label.chars().take(160).collect();
            let details = control.attrs.get("aria-errormessage").map(|ids| {
                let references: Vec<_> = ids.split_whitespace().collect();
                if ids.len() > 512 || references.is_empty() || references.len() > 4 {
                    return None;
                }
                references
                    .into_iter()
                    .map(|id| {
                        let node = self.error_nodes.get(id).copied().flatten()?;
                        if let Some(text) = self.checked_errors.get(&node) {
                            return text.clone();
                        }
                        if self.error_check_started.elapsed() > Duration::from_secs(2) {
                            return None;
                        }
                        let text = rendered_error(node);
                        self.checked_errors.insert(node, text.clone());
                        text
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(|parts| parts.join("; "))
            });
            let suffix = match details {
                Some(Some(text)) => format!(" — {text}"),
                Some(None) => " — site error detail unavailable".into(),
                None => String::new(),
            };
            walls.push(format!(
                "{INVALID_FIELD_REVIEW_PREFIX}{short_label}{suffix}"
            ));
        }
    }
    /// Returns the observed required state from native attributes, group
    /// requirements and bounded marker checks. Inferred and unavailable markers retain review walls.
    pub(super) fn required(
        &mut self,
        control: &Control,
        label_context: RequiredMarkerEvidence,
        walls: &mut Vec<String>,
        mut nearby_required_marker: impl FnMut(u64) -> Result<Option<bool>, DriverError>,
    ) -> bool {
        let mut required = control.attrs.contains_key("required")
            || control
                .attrs
                .get("aria-required")
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
            || self
                .radio_group_required
                .get(&control.node_id)
                .copied()
                .unwrap_or(false);
        if !required
            && !label_context.label_unverified
            && label_context.visible_label_required_marker
        {
            required = true;
            walls.push("a custom control needs manual review: A visible required marker was inferred from the label; verify the field requirement".into());
        }
        if !required
            && !label_context.label_unverified
            && !label_context.has_label_candidate
            && !control.attrs.contains_key("aria-labelledby")
            && !control.attrs.contains_key("aria-label")
            && label_context.has_placeholder
        {
            if self.required_marker_checks < 24
                && self.marker_started.elapsed() < Duration::from_secs(4)
            {
                self.required_marker_checks += 1;
                match nearby_required_marker(control.node_id) {
                    Ok(Some(true)) => {
                        required = true;
                        walls.push("a custom control needs manual review: A nearby visible required marker was inferred; verify the field requirement".into());
                    }
                    Ok(Some(false)) => {},
                    _ => walls.push("a custom control needs manual review: A nearby required marker could not be checked".into()),
                }
            } else {
                walls.push("a custom control needs manual review: Required marker checks reached their limit".into());
            }
        }
        required
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn control(node: u64, attrs: &[(&str, &str)]) -> Control {
        Control {
            backend: Some(node),
            node_id: node,
            tag: "input".into(),
            attrs: attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            options: Vec::new(),
            select_prompt: None,
        }
    }
    fn markers() -> RequiredMarkerEvidence {
        RequiredMarkerEvidence {
            label_unverified: false,
            visible_label_required_marker: false,
            has_label_candidate: false,
            has_placeholder: true,
        }
    }
    #[test]
    fn invalid_error_text_cache_preserves_unavailable_and_deadline() {
        let errors = HashMap::from([("error".into(), Some(9)), ("other".into(), Some(10))]);
        let required = HashMap::new();
        let mut ctx = FieldValidationContext::new(&errors, &required);
        let a = control(
            1,
            &[("aria-invalid", "true"), ("aria-errormessage", "error")],
        );
        let b = control(
            2,
            &[("aria-invalid", "true"), ("aria-errormessage", "other")],
        );
        let mut walls = Vec::new();
        let mut reads = 0;
        ctx.review_invalid(&a, "Name", &mut walls, |n| {
            assert_eq!(n, 9);
            reads += 1;
            Some("Please check".into())
        });
        ctx.error_check_started = Instant::now() - Duration::from_secs(3);
        ctx.review_invalid(&a, "Again", &mut walls, |_| unreachable!());
        ctx.review_invalid(&b, "Other", &mut walls, |_| unreachable!());
        assert_eq!(reads, 1);
        assert!(walls[0].ends_with("Name — Please check"));
        assert!(walls[1].ends_with("Again — Please check"));
        assert!(walls[2].ends_with("Other — site error detail unavailable"));
    }
    #[test]
    fn required_markers_keep_native_precedence_review_wall_and_shared_budget() {
        let errors = HashMap::new();
        let group_required = HashMap::from([(9, true)]);
        let mut ctx = FieldValidationContext::new(&errors, &group_required);
        ctx.start_marker_budget();
        let mut walls = Vec::new();
        let direct = control(1, &[("required", "")]);
        assert!(ctx.required(&direct, markers(), &mut walls, |_| unreachable!()));
        assert!(ctx.required(&control(9, &[]), markers(), &mut walls, |_| unreachable!()));
        let unlabelled = control(2, &[]);
        let mut reads = 0;
        for _ in 0..24 {
            assert!(ctx.required(&unlabelled, markers(), &mut walls, |_| {
                reads += 1;
                Ok(Some(true))
            }));
        }
        assert!(!ctx.required(&unlabelled, markers(), &mut walls, |_| unreachable!()));
        assert_eq!(reads, 24);
        assert!(walls.last().unwrap().contains("reached their limit"));
        let visible = RequiredMarkerEvidence {
            visible_label_required_marker: true,
            ..markers()
        };
        assert!(ctx.required(&unlabelled, visible, &mut walls, |_| unreachable!()));
        assert!(walls.last().unwrap().contains("inferred from the label"));
    }
}

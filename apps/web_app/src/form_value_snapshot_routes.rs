//! Exact live field snapshots used by a later reviewed replacement.
use crate::{
    form_answer_routes::check_answer_page, form_preview, json_reply, request_error::RequestError,
    ReviewSession,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_applications::{driver::BrowserDriver, form_mapping::FormFieldType};

#[derive(Clone, Copy)]
enum SnapshotRoute {
    Selection,
    Text,
    Choice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnapshotReader {
    Selection,
    Text,
    Choice(&'static str),
}

/// Handles one reviewed field snapshot at `path`, returning None for other routes.
/// The captured value and digest describe the exact current field; no value is changed.
/// # Errors
/// Rejects missing/expired review, absent or manual field, changed page or failed readback.
pub(crate) fn reply(
    stream: &mut impl Write,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let route = match path {
        "/api/form/selection-snapshot" => SnapshotRoute::Selection,
        "/api/form/text-snapshot" => SnapshotRoute::Text,
        "/api/form/choice-snapshot" => SnapshotRoute::Choice,
        _ => return None,
    };
    Some(read(session, route, body).map(|value| json_reply(stream, "200 OK", value)))
}

/// Selects the existing native reader only for a compatible inspected field type.
fn reader_for(route: SnapshotRoute, field: &FormFieldType) -> Option<SnapshotReader> {
    match (route, field) {
        (SnapshotRoute::Selection, FormFieldType::Select { .. }) => Some(SnapshotReader::Selection),
        (
            SnapshotRoute::Text,
            FormFieldType::Text
            | FormFieldType::Number { .. }
            | FormFieldType::Email
            | FormFieldType::TextArea
            | FormFieldType::Date
            | FormFieldType::Month
            | FormFieldType::Time
            | FormFieldType::DateTimeLocal,
        ) => Some(SnapshotReader::Text),
        (SnapshotRoute::Choice, FormFieldType::MultiSelect { .. }) => {
            Some(SnapshotReader::Choice("multi"))
        }
        (SnapshotRoute::Choice, FormFieldType::Radio { .. }) => {
            Some(SnapshotReader::Choice("radio"))
        }
        (SnapshotRoute::Choice, FormFieldType::Checkbox) => {
            Some(SnapshotReader::Choice("checkbox"))
        }
        _ => None,
    }
}

/// Validates the original session and field before reading the current value.
/// Returns the route-specific value and its prefill-bound digest for later review.
/// # Errors
/// Returns the original missing, expired, manual, page-change and driver errors.
fn read(
    session: &mut Option<ReviewSession>,
    route: SnapshotRoute,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"].as_str().ok_or("missing field")?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && !s.filled && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired or already filled")?;
    let field = current
        .preview
        .schema
        .fields
        .iter()
        .find(|f| f.selector == selector)
        .ok_or("Field is no longer present")?;
    if field.sensitive || current.preview.model_review_selectors.contains(selector) {
        return Err("This field requires manual handling".into());
    }
    let reader =
        reader_for(route, &field.field_type).ok_or("This field requires manual handling")?;
    check_answer_page(current)?;
    let prefill = format!("prefill-{}", current.id);
    Ok(match reader {
        SnapshotReader::Selection => {
            let snapshot = current
                .driver
                .selected_option_snapshot(selector)
                .map_err(|e| e.to_string())?;
            let digest = form_preview::selection_snapshot_digest(&prefill, selector, &snapshot);
            json!({"selection":snapshot,"digest":digest})
        }
        SnapshotReader::Text => {
            let snapshot = current
                .driver
                .text_value_snapshot(selector)
                .map_err(|e| e.to_string())?;
            let digest = form_preview::text_snapshot_digest(&prefill, selector, &snapshot);
            json!({"text":snapshot,"digest":digest})
        }
        SnapshotReader::Choice(kind) => {
            let snapshot = current
                .driver
                .choice_snapshot(selector, kind)
                .map_err(|e| e.to_string())?;
            let digest = form_preview::choice_snapshot_digest(&prefill, selector, &snapshot);
            json!({"choice":snapshot,"digest":digest})
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_field_type_has_only_its_original_snapshot_reader() {
        use FormFieldType::*;
        let cases = [
            (Text, Some(SnapshotReader::Text)),
            (
                Number {
                    min: None,
                    max: None,
                    step: None,
                },
                Some(SnapshotReader::Text),
            ),
            (Email, Some(SnapshotReader::Text)),
            (TextArea, Some(SnapshotReader::Text)),
            (Date, Some(SnapshotReader::Text)),
            (Month, Some(SnapshotReader::Text)),
            (Time, Some(SnapshotReader::Text)),
            (DateTimeLocal, Some(SnapshotReader::Text)),
            (Select { options: vec![] }, Some(SnapshotReader::Selection)),
            (
                MultiSelect { options: vec![] },
                Some(SnapshotReader::Choice("multi")),
            ),
            (
                Radio { options: vec![] },
                Some(SnapshotReader::Choice("radio")),
            ),
            (Checkbox, Some(SnapshotReader::Choice("checkbox"))),
            (File, None),
        ];
        for (field, expected) in cases {
            let actual: Vec<_> = [
                SnapshotRoute::Selection,
                SnapshotRoute::Text,
                SnapshotRoute::Choice,
            ]
            .into_iter()
            .filter_map(|route| reader_for(route, &field))
            .collect();
            assert_eq!(
                actual,
                expected.into_iter().collect::<Vec<_>>(),
                "{field:?}"
            );
        }
    }
}

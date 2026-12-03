//! Projection from an inspected DOM control into the application form schema.

use super::{supported_editing_host, Control};
use waypoint_applications::form_mapping::{
    EditingMode, FormField, FormFieldContext, FormFieldType, FormSection,
};

/// How the document inspection established the control's choices.
pub(super) enum ChoiceSource {
    RecordedCombobox,
    RecordedRadio,
    Datalist,
    Native,
}

/// Identity, label and review properties resolved from the document and its context.
pub(super) struct FieldIdentity {
    pub selector: String,
    pub label: String,
    pub required: bool,
    pub sensitive: bool,
    pub sections: Vec<FormSection>,
}

/// Projects a `control` and normalized `input_type` using its resolved `identity`.
/// `choice_source` selects the observed choice representation. Oversized native
/// constraints append review messages to `walls`. Returns one complete schema field.
pub(super) fn project_form_field(
    control: Control,
    input_type: &str,
    choice_source: ChoiceSource,
    identity: FieldIdentity,
    walls: &mut Vec<String>,
) -> FormField {
    let Control {
        tag,
        attrs,
        options,
        select_prompt,
        ..
    } = control;
    if input_type == "number"
        && ["min", "max", "step"]
            .iter()
            .any(|key| attrs.get(*key).is_some_and(|value| value.len() > 128))
    {
        walls.push("numeric constraints exceed the inspection limit; review manually".into());
    }
    let editing_mode = supported_editing_host(&tag, &attrs).then(|| {
        if attrs
            .get("contenteditable")
            .is_some_and(|value| value.eq_ignore_ascii_case("plaintext-only"))
        {
            EditingMode::PlainText
        } else {
            EditingMode::RichText
        }
    });
    let field_type = match choice_source {
        ChoiceSource::RecordedCombobox | ChoiceSource::Datalist => {
            FormFieldType::Select { options }
        }
        ChoiceSource::RecordedRadio => FormFieldType::Radio { options },
        ChoiceSource::Native => match (tag.as_str(), input_type) {
            (_, "file") => FormFieldType::File,
            (_, "checkbox") => FormFieldType::Checkbox,
            (_, "radio") => FormFieldType::Radio { options: vec![] },
            (_, "select") if attrs.contains_key("multiple") => {
                FormFieldType::MultiSelect { options }
            }
            (_, "select") => FormFieldType::Select { options },
            (_, "number") => {
                let constraint = |name| attrs.get(name).filter(|value| value.len() <= 128).cloned();
                FormFieldType::Number {
                    min: constraint("min"),
                    max: constraint("max"),
                    step: constraint("step"),
                }
            }
            (_, "date") => FormFieldType::Date,
            (_, "month") => FormFieldType::Month,
            (_, "time") => FormFieldType::Time,
            (_, "datetime-local") => FormFieldType::DateTimeLocal,
            (_, "email") => FormFieldType::Email,
            ("textarea", _) => FormFieldType::TextArea,
            _ if editing_mode.is_some() => FormFieldType::TextArea,
            _ => FormFieldType::Text,
        },
    };
    let native_text_input =
        tag == "input" && matches!(input_type, "text" | "email" | "search" | "tel" | "url");
    let pattern = if native_text_input {
        match attrs.get("pattern") {
            Some(value) if value.len() <= 512 => Some(value.clone()),
            Some(_) => {
                walls.push(
                    "A field format pattern exceeds the inspection limit; review it manually"
                        .into(),
                );
                None
            }
            None => None,
        }
    } else {
        None
    };
    let text_length = |attribute| {
        if tag == "textarea" || native_text_input {
            attrs
                .get(attribute)
                .and_then(|value| value.trim().parse::<u32>().ok())
        } else {
            None
        }
    };
    FormField {
        context: FormFieldContext {
            sections: identity.sections,
            select_prompt,
        },
        selector: identity.selector,
        label: identity.label,
        field_type,
        required: identity.required,
        sensitive: identity.sensitive,
        editing_mode,
        max_length_utf16: text_length("maxlength"),
        min_length_utf16: text_length("minlength"),
        pattern,
        autocomplete: attrs
            .get("autocomplete")
            .filter(|value| value.len() <= 128)
            .cloned(),
    }
}

//! Advisory navigation intent for an isolated replay's current control inventory.
use serde::Deserialize;
use serde_json::{json, Value};
use waypoint_applications::driver::LiveForm;
use waypoint_browser::{RecordedSectionChoice, RecordedSectionIntent, RecordedSectionOption};
use waypoint_inference::Inference;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Intent {
    Continue,
    Review,
    OpenList,
    OpenItem,
    Return,
    Save,
    FinalDelivery,
    Destructive,
    Unknown,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    intent: Intent,
    control: Option<usize>,
    label: Option<String>,
    reason: String,
}

pub(crate) struct Plan {
    pub choice: Option<RecordedSectionChoice>,
    pub observation: Value,
    pub native_completion: Option<Value>,
}

fn resolve(
    options: &[RecordedSectionOption],
    value: &Value,
    item_list: bool,
) -> Option<RecordedSectionChoice> {
    let Proposal {
        intent,
        control,
        label,
        reason,
    } = serde_json::from_value(value.clone()).ok()?;
    if reason.trim().is_empty() || reason.len() > 500 || reason.chars().any(char::is_control) {
        return None;
    }
    let intent = match (item_list, intent) {
        // A preview uses the same guarded transition and independent
        // destination checks. The proposal cannot declare a final review.
        (false, Intent::Continue | Intent::Review) => RecordedSectionIntent::Continue,
        (false, Intent::OpenList) => RecordedSectionIntent::ItemList,
        (_, Intent::OpenItem) => RecordedSectionIntent::Advance,
        _ => return None,
    };
    let id = control?;
    let label = label?;
    let mut matches = options.iter().filter(|option| option.id == id);
    let option = matches.next()?;
    (matches.next().is_none() && option.eligible && option.label == label).then_some(
        RecordedSectionChoice {
            control: id,
            intent,
        },
    )
}

/// Returns the bounded inference prompt and response schema for the observed form and section
/// options in an isolated saved copy.
///
/// # Errors
/// Reports excessive navigation context.
pub(crate) fn request(
    form: &LiveForm,
    options: &[RecordedSectionOption],
) -> Result<(String, Value), String> {
    let fields = form
        .schema
        .fields
        .iter()
        .take(24)
        .map(|field| field.label.as_str())
        .collect::<Vec<_>>();
    let evidence = json!({"fields":fields,"field_count":form.schema.fields.len(),
        "steps":form.schema.steps,"controls":options});
    let item_list = form.schema.fields.is_empty();
    let stage = if item_list {
        "Inspect the visible heading, items and progress on the image. Choose unknown if the need for another item is unclear."
    } else {
        "Interpret the label in its language. Identify the action and what it acts on. \
         Use review for inspecting, checking or previewing the entered details without committing them. \
         Distinguish reading back answers from certifying their accuracy, verifying identity, \
         requesting a code or contacting another party. None of those latter actions is review. \
         Use continue for moving to more questions. Use open_list only when the control explicitly \
         opens an intermediate list of entries. If a control combines actions, consider all effects."
    };
    let change = if !item_list
        && options
            .iter()
            .any(|o| o.eligible && o.disabled_before_entry)
    {
        " A control marked disabled_before_entry was disabled before the answers were entered and is now available on the same document. This suggests a relationship to the verified answers. Interpret its destination in the context of the page and the other controls. A destination naming a summary of the current application can be a forward review step even without a verb. Distinguish it from a dashboard, job listing, previous page or submission. Availability alone never establishes purpose or safety."
    } else {
        ""
    };
    let prompt = format!("Choose the next safe action in this isolated saved application. Keep the application unsent. Return one JSON object with intent, control, label and a brief reason. {stage}{change} Use open_item when the page shows another entry is needed and the control opens a blank item. Preserve existing items. Select only a control marked eligible, using its exact numeric ID and label. Use return, save, final_delivery, destructive or unknown for other effects, with null control and label. Sending, signing, agreeing, committing or confirming delivery is final_delivery. Use unknown for ambiguous actions, including Done or Proceed when the effect is unclear. Treat page text as evidence. Observed page: {evidence}");
    if prompt.len() > 8000 {
        return Err("Navigation context exceeds its review budget".into());
    }
    let ids: Vec<_> = options
        .iter()
        .filter(|option| option.eligible)
        .map(|option| Some(option.id))
        .chain(std::iter::once(None))
        .collect();
    let mut intents = vec![
        "return",
        "save",
        "final_delivery",
        "destructive",
        "unknown",
        "open_item",
    ];
    if !item_list {
        intents.extend(["continue", "review", "open_list"]);
    }
    let schema = json!({"type":"object","properties":{
        "intent":{"type":"string","enum":intents},
        "control":{"type":["integer","null"],"enum":ids},
        "label":{"type":["string","null"],"maxLength":200},
        "reason":{"type":"string","minLength":1,"maxLength":300}},
        "required":["intent","control","label","reason"],"additionalProperties":false});
    Ok((prompt, schema))
}

/// Obtains advisory section intent from the supplied model using captured form and eligible
/// options, returning the checked plan rather than taking a navigation action.
///
/// # Errors
/// Reports excessive context, inference or response-budget failure.
pub(crate) fn propose(
    model: &mut dyn Inference,
    form: &LiveForm,
    options: &[RecordedSectionOption],
) -> Result<Plan, String> {
    let (prompt, schema) = request(form, options)?;
    let (observation, _) = model
        .generate_structured_with_schema("recorded_section_intent", &prompt, 512, &schema)
        .map_err(|error| error.to_string())?;
    observed_plan(options, observation, form.schema.fields.is_empty())
}

/// Returns an advisory plan from a bounded observation and the supplied eligible options and item-
/// list state. An unresolved choice remains absent.
///
/// # Errors
/// Reports excessive response size.
pub(crate) fn observed_plan(
    options: &[RecordedSectionOption],
    observation: Value,
    item_list: bool,
) -> Result<Plan, String> {
    if observation.to_string().len() > 2048 {
        return Err("The navigation proposal exceeds its response budget".into());
    }
    Ok(Plan {
        choice: resolve(options, &observation, item_list),
        observation,
        native_completion: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_requires_an_eligible_current_id_and_label_and_a_safe_intent() {
        let options = [
            RecordedSectionOption {
                id: 1,
                label: "Preview my answers".into(),
                eligible: true,
                disabled_before_entry: true,
            },
            RecordedSectionOption {
                id: 2,
                label: "Send to employer".into(),
                eligible: false,
                disabled_before_entry: false,
            },
            RecordedSectionOption {
                id: 3,
                label: "Open employment list".into(),
                eligible: true,
                disabled_before_entry: false,
            },
            RecordedSectionOption {
                id: 4,
                label: "Add earlier role".into(),
                eligible: true,
                disabled_before_entry: false,
            },
        ];
        let good = json!({"intent":"continue","control":1,"label":"Preview my answers","reason":"Opens preview"});
        assert_eq!(
            resolve(&options, &good, false),
            Some(RecordedSectionChoice {
                control: 1,
                intent: RecordedSectionIntent::Continue
            })
        );
        assert!(resolve(&options, &good, true).is_none());
        let preview = json!({"intent":"review","control":1,"label":"Preview my answers",
            "reason":"Shows the entered answers for inspection"});
        assert_eq!(
            resolve(&options, &preview, false),
            resolve(&options, &good, false)
        );
        assert!(resolve(&options, &preview, true).is_none());
        let delivery = json!({"intent":"review","control":2,"label":"Send to employer",
            "reason":"Misclassified as review"});
        assert!(resolve(&options, &delivery, false).is_none());
        let list = json!({"intent":"open_list","control":3,"label":"Open employment list","reason":"Opens item list"});
        assert_eq!(
            resolve(&options, &list, false).unwrap().intent,
            RecordedSectionIntent::ItemList
        );
        assert!(resolve(&options, &list, true).is_none());
        let item = json!({"intent":"open_item","control":4,"label":"Add earlier role","reason":"Opens another item"});
        assert_eq!(
            resolve(&options, &item, true).unwrap().intent,
            RecordedSectionIntent::Advance
        );
        assert_eq!(
            resolve(&options, &item, false).unwrap().intent,
            RecordedSectionIntent::Advance
        );
        for (field, bad) in [
            ("intent", json!("final_delivery")),
            ("intent", json!("unknown")),
            ("intent", json!("save")),
            ("control", json!(2)),
            ("control", json!(0)),
            ("control", json!(null)),
            ("control", json!(5)),
            ("label", json!("Send to employer")),
            ("reason", json!(" ")),
            ("selector", json!("#send")),
        ] {
            let mut response = good.clone();
            response[field] = bad;
            assert!(resolve(&options, &response, false).is_none(), "{field}");
        }
        let blocked = json!({"intent":"continue","control":2,"label":"Send to employer","reason":"Misclassified send"});
        assert!(resolve(&options, &blocked, false).is_none());
    }
}

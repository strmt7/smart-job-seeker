use serde::{de::DeserializeOwned, Deserialize};
use serde_json::value::RawValue;
use waypoint_domain::compensation::{PayComponent, PayTier, TieredCompensation};

// The general board response may contain many jobs. Bound the evidence read
// and controls for one open job independently of the complete board.
const MAX_RECEIPT_BYTES: usize = 128 * 1024;
const MAX_TIERS: usize = 128;
const MAX_COMPONENTS: usize = 512;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Compensation {
    compensation_tier_summary: Option<String>,
    scrapeable_compensation_salary_summary: Option<String>,
    compensation_tiers: Option<Vec<Box<RawValue>>>,
    summary_components: Option<Vec<Box<RawValue>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tier {
    title: Option<String>,
    tier_summary: Option<String>,
    additional_information: Option<String>,
    components: Option<Vec<Box<RawValue>>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Component {
    compensation_type: Option<String>,
    summary: Option<String>,
    interval: Option<String>,
    currency_code: Option<String>,
    min_value: Option<Box<RawValue>>,
    max_value: Option<Box<RawValue>>,
}

fn decode<T: DeserializeOwned>(raw: &RawValue, incomplete: &mut bool) -> Option<T> {
    serde_json::from_str(raw.get())
        .map_err(|_| *incomplete = true)
        .ok()
}

fn text(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.trim().is_empty())
}

fn components(
    items: Option<Vec<Box<RawValue>>>,
    remaining: &mut usize,
    incomplete: &mut bool,
) -> Vec<PayComponent> {
    let items = items.unwrap_or_default();
    let count = items.len().min(*remaining);
    *remaining -= count;
    *incomplete |= count < items.len();
    items
        .into_iter()
        .take(count)
        .filter_map(|raw| {
            let c: Component = decode(&raw, incomplete)?;
            let (minimum, maximum) =
                super::published_salary::amounts(c.min_value.as_deref(), c.max_value.as_deref())
                    .unwrap_or_else(|()| {
                        *incomplete = true;
                        (None, None)
                    });
            let item = PayComponent {
                kind: text(c.compensation_type),
                summary: text(c.summary),
                interval: text(c.interval),
                currency: text(c.currency_code),
                minimum,
                maximum,
            };
            if item == PayComponent::default() {
                *incomplete = true;
                return None;
            }
            Some(item)
        })
        .collect()
}

/// Returns bounded published compensation tiers and summary components from
/// `raw`, preserving their own units and incomplete status. No disclosed content
/// returns None; unreadable or oversized disclosure remains incomplete evidence.
pub(super) fn parse(raw: &RawValue) -> Option<TieredCompensation> {
    let mut result = TieredCompensation::default();
    if raw.get().len() > MAX_RECEIPT_BYTES {
        result.incomplete = true;
        return Some(result);
    }
    let Some(c) = decode::<Compensation>(raw, &mut result.incomplete) else {
        return Some(result);
    };
    result.summary = text(c.compensation_tier_summary);
    result.salary_summary = text(c.scrapeable_compensation_salary_summary);
    let mut remaining = MAX_COMPONENTS;
    let tiers = c.compensation_tiers.unwrap_or_default();
    result.incomplete |= tiers.len() > MAX_TIERS;
    for raw in tiers.into_iter().take(MAX_TIERS) {
        if let Some(tier) = decode::<Tier>(&raw, &mut result.incomplete) {
            result.tiers.push(PayTier {
                title: text(tier.title),
                summary: text(tier.tier_summary),
                notes: text(tier.additional_information),
                components: components(tier.components, &mut remaining, &mut result.incomplete),
            });
        }
    }
    // Per-tier data has priority over the publisher's cross-tier summary.
    result.summary_components =
        components(c.summary_components, &mut remaining, &mut result.incomplete);
    (result != TieredCompensation::default()).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn amounts_and_units_stay_with_their_tier_and_malformed_components_remain_unresolved() {
        let c = r#"{"summaryComponents":[{"compensationType":"Bonus","summary":"Offers bonus"}],
            "compensationTiers":[{"title":"Local","components":[
            {"compensationType":"Salary","minValue":9007199254740993.125,"maxValue":9.1e15,"currencyCode":"KWD","interval":"1 YEAR"},
            {"compensationType":"EquityPercentage","minValue":0.0,"maxValue":1.75,"interval":"NONE"},
            {"compensationType":"Commission","minValue":10,"maxValue":2,"summary":"Review the published terms"},
            false]}, {"title":"Elsewhere","additionalInformation":"May vary","components":[{"compensationType":"Salary","maxValue":8000000,"currencyCode":"JPY"}]}]}"#;
        for body in [
            format!(r#"[{{"id":"job","title":"Role","compensation":{c}}}]"#),
            format!(r#"{{"jobs":[{{"id":"job","title":"Role","compensation":{c}}}]}}"#),
            format!(r#"{{"results":[{{"id":"job","title":"Role","compensation":{c}}}]}}"#),
        ] {
            let jobs = crate::parse_ashby("board", &body).unwrap();
            let pay = jobs[0].published_compensation.as_ref().unwrap();
            assert!(pay.incomplete);
            assert_eq!(
                pay.summary_components[0].summary.as_deref(),
                Some("Offers bonus")
            );
            let local = &pay.tiers[0].components;
            assert_eq!(local[0].minimum.as_deref(), Some("9007199254740993.125"));
            assert_eq!(local[0].maximum.as_deref(), Some("9.1e15"));
            assert_eq!(local[0].currency.as_deref(), Some("KWD"));
            assert_eq!(local[1].minimum.as_deref(), Some("0.0"));
            assert_eq!(local[2].minimum, None);
            assert_eq!(local[2].maximum, None);
            assert_eq!(local.len(), 3);
            assert_eq!(pay.tiers[1].notes.as_deref(), Some("May vary"));
            assert_eq!(
                pay.tiers[1].components[0].maximum.as_deref(),
                Some("8000000")
            );
        }
    }

    #[test]
    fn empty_board_pay_is_absent_and_over_limit_or_invalid_coverage_is_visible() {
        fn from_value(v: serde_json::Value) -> Option<TieredCompensation> {
            parse(&RawValue::from_string(v.to_string()).unwrap())
        }
        assert_eq!(
            from_value(
                json!({"compensationTiers":[],"summaryComponents":[],"compensationTierSummary":null})
            ),
            None
        );
        assert!(
            from_value(json!({"summaryComponents":false}))
                .unwrap()
                .incomplete
        );
        assert!(
            from_value(json!({"compensationTierSummary":"a".repeat(MAX_RECEIPT_BYTES)}))
                .unwrap()
                .incomplete
        );
        let sample = json!({"compensationType":"Bonus","summary":"Offers bonus"});
        let capped = from_value(json!({"compensationTiers":[{"title":"A","components":vec![sample.clone(); MAX_COMPONENTS]}],"summaryComponents":[sample]})).unwrap();
        assert_eq!(capped.tiers[0].components.len(), MAX_COMPONENTS);
        assert!(capped.summary_components.is_empty() && capped.incomplete);
        let capped =
            from_value(json!({"compensationTiers":vec![json!({"title":"B"}); MAX_TIERS+1]}))
                .unwrap();
        assert_eq!(capped.tiers.len(), MAX_TIERS);
        assert!(capped.incomplete);
    }
}

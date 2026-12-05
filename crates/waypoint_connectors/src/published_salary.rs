use super::{description_text, plain_description_text, LeverPosting};
use serde::Deserialize;
use serde_json::{value::RawValue, Map, Value};
use waypoint_domain::PublishedSalaryRange;

// A JSON number is already syntactically valid. Compare its significant digits
// and decimal-point position directly so the publisher's printed bounds never
// pass through a float. This also handles scientific notation and trailing zeroes.
struct Bound<'a> {
    text: &'a str,
    magnitude: (i64, String),
}

fn bound(raw: &RawValue) -> Result<Bound<'_>, ()> {
    let text = raw.get();
    if text.len() > 80 || !text.as_bytes()[0].is_ascii_digit() {
        return Err(());
    }
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let exponent: i64 = exponent.parse().map_err(|_| ())?;
    let whole = mantissa.find('.').unwrap_or(mantissa.len());
    let digits = mantissa.replace('.', "");
    let significant = digits.trim_start_matches('0');
    let position = if significant.is_empty() {
        i64::MIN
    } else {
        let leading = digits.len() - significant.len();
        exponent
            .checked_add(whole as i64 - leading as i64)
            .ok_or(())?
    };
    Ok(Bound {
        text,
        magnitude: (position, significant.trim_end_matches('0').to_owned()),
    })
}

/// Returns exact published number spellings for the optional `min` and `max`
/// bounds, without floating point conversion.
/// # Errors
/// Rejects invalid or unsupported numeric spellings and reversed bounds.
pub(super) fn amounts(
    min: Option<&RawValue>,
    max: Option<&RawValue>,
) -> Result<(Option<String>, Option<String>), ()> {
    let minimum = min.map(bound).transpose()?;
    let maximum = max.map(bound).transpose()?;
    if minimum
        .as_ref()
        .zip(maximum.as_ref())
        .is_some_and(|(lo, hi)| lo.magnitude > hi.magnitude)
    {
        return Err(());
    }
    Ok((
        minimum.map(|bound| bound.text.to_owned()),
        maximum.map(|bound| bound.text.to_owned()),
    ))
}

fn range(
    min: Option<&RawValue>,
    max: Option<&RawValue>,
    currency: &Value,
    period: &Value,
) -> Option<PublishedSalaryRange> {
    let (minimum, maximum) = amounts(min, max).ok()?;
    if minimum.is_none() && maximum.is_none() {
        return None;
    }
    let currency = currency
        .as_str()
        .map(str::trim)
        .filter(|s| s.len() == 3 && s.bytes().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase);
    let period = period
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 40 && !s.chars().any(char::is_control))
        .map(str::to_owned);
    Some(PublishedSalaryRange {
        minimum,
        maximum,
        currency,
        period,
        terms: None,
    })
}

#[derive(Deserialize)]
pub(super) struct JobicyPosting<'a> {
    #[serde(default, borrow, rename = "salaryMin")]
    minimum: Option<&'a RawValue>,
    #[serde(default, borrow, rename = "salaryMax")]
    maximum: Option<&'a RawValue>,
    #[serde(flatten)]
    pub fields: Map<String, Value>,
}

impl JobicyPosting<'_> {
    /// Returns the original Jobicy published range, retaining optional source
    /// currency and period. Missing/invalid bounds produce None.
    pub fn salary(&self) -> Option<PublishedSalaryRange> {
        range(
            self.minimum,
            self.maximum,
            self.fields.get("salaryCurrency").unwrap_or(&Value::Null),
            self.fields.get("salaryPeriod").unwrap_or(&Value::Null),
        )
    }
}

/// Returns the original Lever published range and available terms, or None
/// for absent or unreadable bounds. Does not estimate missing pay.
pub(super) fn lever(job: &LeverPosting) -> Option<PublishedSalaryRange> {
    #[derive(Deserialize)]
    struct Salary<'a> {
        #[serde(default, borrow)]
        min: Option<&'a RawValue>,
        #[serde(default, borrow)]
        max: Option<&'a RawValue>,
        #[serde(default)]
        currency: Value,
        #[serde(default)]
        interval: Value,
    }
    let data: Salary = serde_json::from_str(job.salary_range.as_ref()?.get()).ok()?;
    let mut salary = range(data.min, data.max, &data.currency, &data.interval)?;
    salary.terms = job
        .salary_description_plain
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(plain_description_text)
        .or_else(|| job.salary_description.as_str().map(description_text))
        .filter(|s| !s.is_empty())
        .map(|s| {
            let mut chars = s.chars();
            let mut excerpt: String = chars.by_ref().take(2000).collect();
            if chars.next().is_some() {
                excerpt.push('…');
            }
            excerpt
        });
    Some(salary)
}

#[cfg(test)]
mod tests {

    #[test]
    fn original_bounds_remain_exact_and_malformed_pay_does_not_drop_the_posting() {
        let parse = |fields: &str| {
            let feed = format!(
                r#"{{"success":true,"jobs":[{{"id":9,"jobTitle":"Editor","companyName":"Fixture","url":"https://jobicy.com/jobs/9-editor",{fields}}}]}}"#
            );
            crate::parse_jobicy(&feed)
                .unwrap()
                .remove(0)
                .published_salary
        };
        let raw = parse(r#""salaryMin":9007199254740993.125,"salaryMax":9.007199254740994e15,"salaryPeriod":"hourly","salaryCurrency":"kwd""#).unwrap();
        assert_eq!(raw.minimum.as_deref(), Some("9007199254740993.125"));
        assert_eq!(raw.maximum.as_deref(), Some("9.007199254740994e15"));
        assert_eq!(raw.currency.as_deref(), Some("KWD"));
        assert_eq!(raw.period.as_deref(), Some("hourly"));
        let zero = parse(r#""salaryMin":0,"salaryMax":0.00,"salaryCurrency":"JPY""#).unwrap();
        assert_eq!(zero.maximum.as_deref(), Some("0.00"));
        let upper = parse(r#""salaryMin":null,"salaryMax":12.5,"salaryCurrency":21"#).unwrap();
        assert_eq!(upper.minimum, None);
        assert_eq!(upper.currency, None);
        assert_eq!(upper.period, None);
        for fields in [
            r#""salaryMin":8999999999999999.01,"salaryMax":8999999999999999.001"#,
            r#""salaryMin":1e2,"salaryMax":99.99"#,
            r#""salaryMin":"negotiable","salaryMax":20"#,
            r#""salaryMin":-1"#,
            r#""salaryMax":null"#,
        ] {
            assert_eq!(parse(fields), None);
        }
    }

    #[test]
    fn lever_supplies_its_own_terms_and_keeps_malformed_rows_discoverable() {
        let parse = |fields: &str| {
            let body = format!(
                r#"[{{"id":"a","text":"Editor","hostedUrl":"https://jobs.lever.co/fixture/a",{fields}}}]"#
            );
            crate::parse_lever("fixture", &body)
                .unwrap()
                .remove(0)
                .published_salary
        };
        let pay = parse(r#""salaryRange":{"currency":"JPY","interval":"per-year","min":4000000},"salaryDescriptionPlain":"Tokyo only. Base < total.","salaryDescription":"Other""#).unwrap();
        assert_eq!(pay.terms.as_deref(), Some("Tokyo only. Base < total."));
        assert_eq!(pay.minimum.as_deref(), Some("4000000"));
        assert_eq!(pay.maximum, None);
        let html =
            parse(r#""salaryRange":{"max":145},"salaryDescription":"<p>Includes commission</p>""#)
                .unwrap();
        assert_eq!(html.terms.as_deref(), Some("Includes commission"));
        for fields in [
            r#""salaryRange":"undisclosed""#,
            r#""salaryRange":{"min": []}"#,
        ] {
            assert_eq!(parse(fields), None);
        }
    }
}

//! Selected-posting pay disclosures from the public Greenhouse Job Board API.
use crate::{description, published_salary, ConnectorError};
use serde::Deserialize;
use serde_json::value::RawValue;
use url::Url;
use waypoint_domain::compensation::{GreenhousePay, GreenhouseRange};
use waypoint_policy::{Operation, PermissionRegistry};

pub struct Listing {
    address: String,
    board: String,
    posting: u64,
}

/// Compare two listing addresses without changing the saved or visited URL.
/// Only one literal Greenhouse source token can differ. Keep role parameters,
/// their original encoding and order, and any client-side route intact.
/// This comparison is for public metadata, never navigation or approval.
pub fn same_listing(saved: &str, observed: &str) -> bool {
    fn without_tracking(mut url: Url) -> Option<Url> {
        let Some(query) = url.query() else {
            return Some(url);
        };
        let mut removed = false;
        let mut kept = Vec::new();
        for pair in query.split('&') {
            if let Some(token) = pair.strip_prefix("gh_src=") {
                if removed
                    || token.is_empty()
                    || !token
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                {
                    return None;
                }
                removed = true;
            } else {
                if pair.is_empty() || pair == "gh_src" {
                    return None;
                }
                kept.push(pair);
            }
        }
        if removed {
            let remaining = (!kept.is_empty()).then(|| kept.join("&"));
            url.set_query(remaining.as_deref());
        }
        Some(url)
    }
    let (Ok(a), Ok(b)) = (Url::parse(saved), Url::parse(observed)) else {
        return false;
    };
    if a == b {
        return true;
    }
    if a.scheme() != "https"
        || b.scheme() != "https"
        || !a.username().is_empty()
        || a.password().is_some()
    {
        return false;
    }
    without_tracking(a)
        .zip(without_tracking(b))
        .is_some_and(|(a, b)| a == b)
}

impl Listing {
    /// Returns whether the exact board and numeric posting identity match.
    pub(super) fn matches_posting(&self, board: &str, posting: u64) -> bool {
        self.board == board && self.posting == posting
    }

    /// Binds a saved Greenhouse `source` and `address` to one board and positive
    /// posting ID. Returns None for an incompatible source, URL or conflicting ID.
    pub fn from_saved(source: &str, address: &str) -> Option<Self> {
        if source != "greenhouse" {
            return None;
        }
        let (board, posting) = crate::greenhouse_posting(address)?;
        Some(Self {
            address: address.to_owned(),
            board,
            posting,
        })
    }

    /// Returns the permitted selected-posting pay disclosure address.
    /// Does not fetch it.
    /// # Errors
    /// Reports a refused public source read in `registry`.
    pub fn endpoint(&self, registry: &PermissionRegistry) -> Result<String, ConnectorError> {
        registry
            .check_public_route("greenhouse", Operation::Read)
            .map_err(|e| ConnectorError::NotPermitted(e.to_string()))?;
        Ok(format!(
            "https://boards-api.greenhouse.io/v1/boards/{}/jobs/{}?pay_transparency=true",
            self.board, self.posting
        ))
    }

    /// Parses the selected posting response `bytes` against this identity and
    /// saved `title`/`employer`, retaining published ranges and incomplete details.
    /// Does not convert or estimate undisclosed compensation.
    /// # Errors
    /// Rejects malformed/incomplete posting identity, mismatched listing/title/employer
    /// or missing, unreadable or oversized pay ranges.
    pub fn parse(
        &self,
        bytes: &[u8],
        title: &str,
        employer: &str,
    ) -> Result<GreenhousePay, ConnectorError> {
        use waypoint_domain::posting_identity::same_identity_text;
        #[derive(Deserialize)]
        struct Posting<'a> {
            id: u64,
            absolute_url: String,
            title: String,
            company_name: Option<String>,
            #[serde(borrow)]
            pay_input_ranges: &'a RawValue,
        }
        let detail: Posting = serde_json::from_slice(bytes).map_err(|_| {
            ConnectorError::Parse(
                "Greenhouse did not return complete posting and pay details".into(),
            )
        })?;
        if detail.id != self.posting || !same_listing(&self.address, &detail.absolute_url) {
            return Err(ConnectorError::Parse(
                "Greenhouse returned a different posting ID or listing address".into(),
            ));
        }
        let company = detail
            .company_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.board);
        if !same_identity_text(title, &detail.title) || !same_identity_text(employer, company) {
            return Err(ConnectorError::Parse(
                "Greenhouse returned a different job title or employer. Refresh the saved listing."
                    .into(),
            ));
        }
        // A single selected posting has a separate display budget from the
        // whole feed. An oversized response must not become an empty disclosure.
        let raw = detail.pay_input_ranges.get();
        if raw.len() > 128 * 1024 || !raw.starts_with('[') {
            return Err(ConnectorError::Parse(
                "Greenhouse pay ranges were missing or exceeded the display limit".into(),
            ));
        }
        let ranges: Vec<&RawValue> = serde_json::from_str(raw).map_err(|_| {
            ConnectorError::Parse("Greenhouse returned unreadable pay ranges".into())
        })?;
        let mut result = GreenhousePay::default();
        for raw in ranges {
            #[derive(Deserialize)]
            struct Range {
                title: Option<serde_json::Value>,
                currency_type: Option<serde_json::Value>,
                blurb: Option<serde_json::Value>,
                min_cents: Option<Box<RawValue>>,
                max_cents: Option<Box<RawValue>>,
            }
            let Ok(item) = serde_json::from_str::<Range>(raw.get()) else {
                result.incomplete = true;
                continue;
            };
            let (minimum_cents, maximum_cents) =
                published_salary::amounts(item.min_cents.as_deref(), item.max_cents.as_deref())
                    .ok()
                    .filter(|(min, max)| {
                        min.iter()
                            .chain(max)
                            .all(|s| s.bytes().all(|b| b.is_ascii_digit()))
                    })
                    .unwrap_or_default();
            let mut text = |value| match value {
                Some(serde_json::Value::String(s)) => (!s.trim().is_empty()).then_some(s),
                Some(_) => {
                    result.incomplete = true;
                    None
                }
                None => None,
            };
            let currency = text(item.currency_type);
            let title = text(item.title);
            let disclosure = text(item.blurb)
                .as_deref()
                .map(description::greenhouse_text)
                .filter(|s| !s.is_empty());
            result.incomplete |=
                (minimum_cents.is_none() && maximum_cents.is_none()) || currency.is_none();
            result.incomplete |= disclosure
                .as_ref()
                .is_some_and(|s| s.chars().count() >= description::TEXT_CHAR_LIMIT);
            if title.is_none()
                && currency.is_none()
                && minimum_cents.is_none()
                && maximum_cents.is_none()
                && disclosure.is_none()
            {
                continue;
            }
            result.ranges.push(GreenhouseRange {
                title,
                minimum_cents,
                maximum_cents,
                currency,
                disclosure,
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_saved_public_posting_can_supply_its_pay_disclosures() {
        let url = "https://job-boards.eu.greenhouse.io/example/jobs/502?gh_jid=502";
        let saved = Listing::from_saved("greenhouse", &format!("{url}&gh_src=campaign")).unwrap();
        let registry =
            PermissionRegistry::from_json(waypoint_policy::INITIAL_REGISTRY_JSON).unwrap();
        assert_eq!(
            saved.endpoint(&registry).unwrap(),
            "https://boards-api.greenhouse.io/v1/boards/example/jobs/502?pay_transparency=true"
        );
        for address in [
            url.replace("gh_jid=502", "gh_jid=51"),
            url.replace("/jobs/502", "/jobs/502/questions"),
            url.replace("/jobs/502", "/jobs/example"),
            url.replace("job-boards.eu.greenhouse.io", "careers.example.org"),
        ] {
            assert!(Listing::from_saved("greenhouse", &address).is_none());
        }
        assert!(Listing::from_saved("ashby", url).is_none());
        let original = serde_json::json!({"id":502,"absolute_url":url,"title":"Engineer","company_name":"Example Co","pay_input_ranges":[]});
        let parse = |value: &serde_json::Value| {
            saved.parse(
                &serde_json::to_vec(value).unwrap(),
                "Engineer",
                " example   CO ",
            )
        };
        assert_eq!(parse(&original).unwrap(), GreenhousePay::default());
        let mut localized = original.clone();
        localized["title"] = "INGÉNIEUR".into();
        localized["company_name"] = "Société fictive".into();
        let localized = serde_json::to_vec(&localized).unwrap();
        assert_eq!(
            saved
                .parse(
                    &localized,
                    "Inge\u{301}nieur",
                    "Socie\u{301}te\u{301} fictive"
                )
                .unwrap(),
            GreenhousePay::default()
        );
        assert!(saved
            .parse(&localized, "Ingenieur", "Société fictive")
            .is_err());
        for (field, other) in [
            ("id", 503.into()),
            (
                "absolute_url",
                url.replace("example/jobs", "other/jobs").into(),
            ),
            ("title", "Manager".into()),
            ("company_name", "Second Co".into()),
            ("pay_input_ranges", serde_json::Value::Null),
        ] {
            let mut changed = original.clone();
            changed[field] = other;
            assert!(parse(&changed).is_err());
        }
        let mut omitted = original;
        omitted.as_object_mut().unwrap().remove("pay_input_ranges");
        assert!(parse(&omitted).is_err());
    }

    #[test]
    fn pay_labels_disclosures_and_integer_cents_keep_their_published_meaning() {
        let url = "https://boards.greenhouse.io/example/jobs/42";
        let listing = Listing::from_saved("greenhouse", url).unwrap();
        let bytes = br#"{"id":42,"absolute_url":"https://boards.greenhouse.io/example/jobs/42","title":"Engineer","pay_input_ranges":[
            {"title":"On Target Earnings","currency_type":"USD","min_cents":900719925474099301,"max_cents":900719925474099309,"blurb":"<p>Includes <b>commission</b>.</p>"},
            {"title":"Base pay","currency_type":"EUR","max_cents":55},{"title":"Reversed","min_cents":100,"max_cents":20},
            {"title":"Fractional cents","min_cents":5.5},false]}"#;
        let pay = listing.parse(bytes, "Engineer", "example").unwrap();
        assert!(pay.incomplete);
        assert_eq!(pay.ranges.len(), 4);
        assert_eq!(
            pay.ranges[0].minimum_cents.as_deref(),
            Some("900719925474099301")
        );
        assert_eq!(
            pay.ranges[0].maximum_cents.as_deref(),
            Some("900719925474099309")
        );
        assert_eq!(pay.ranges[0].title.as_deref(), Some("On Target Earnings"));
        assert!(pay.ranges[0]
            .disclosure
            .as_ref()
            .unwrap()
            .contains("commission"));
        assert_eq!(pay.ranges[1].minimum_cents, None);
        assert_eq!(pay.ranges[1].maximum_cents.as_deref(), Some("55"));
        assert!(pay.ranges[2..]
            .iter()
            .all(|r| r.minimum_cents.is_none() && r.maximum_cents.is_none()));
    }
}

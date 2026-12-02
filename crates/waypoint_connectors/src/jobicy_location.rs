//! Compare Jobicy's published remote eligibility with requested locations.

/// A complete `jobGeo` label or list can support a match. Keep unknown labels
/// and ambiguous city/region strings out of the comparison. The supported labels
/// come from Jobicy's discovery filter at <https://jobicy.com/jobs-rss-feed>.
pub fn matches(job_geo: &str, requested: &[String]) -> bool {
    let geography = job_geo.trim();
    if geography.eq_ignore_ascii_case("Anywhere") {
        return requested.iter().any(|location| !location.trim().is_empty());
    }
    let Some(listed) = geography
        .split(',')
        .map(published_label)
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    requested
        .iter()
        .filter_map(|location| published_label(location))
        .any(|location| listed.contains(&location))
}

const PUBLISHED_LABELS: &[&str] = &[
    "apac",
    "argentina",
    "australia",
    "austria",
    "belgium",
    "brazil",
    "bulgaria",
    "canada",
    "china",
    "costa rica",
    "croatia",
    "cyprus",
    "czechia",
    "denmark",
    "emea",
    "estonia",
    "europe",
    "finland",
    "france",
    "germany",
    "greece",
    "hong kong",
    "hungary",
    "ireland",
    "israel",
    "italy",
    "japan",
    "latam",
    "latvia",
    "lithuania",
    "malaysia",
    "mexico",
    "netherlands",
    "new zealand",
    "norway",
    "philippines",
    "poland",
    "portugal",
    "romania",
    "serbia",
    "singapore",
    "slovakia",
    "slovenia",
    "south korea",
    "spain",
    "sweden",
    "switzerland",
    "thailand",
    "türkiye",
    "ukraine",
    "united arab emirates",
    "united kingdom",
    "united states",
    "vietnam",
];

fn published_label(input: &str) -> Option<&'static str> {
    let normalized = input.trim().to_lowercase();
    let label = match normalized.as_str() {
        "uk" => "united kingdom",
        "usa" => "united states",
        "türki\u{307}ye" => "türkiye",
        label => label,
    };
    PUBLISHED_LABELS
        .iter()
        .copied()
        .find(|known| *known == label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_eligibility_requires_complete_published_labels() {
        for (published, requested, expected) in [
            ("Germany,  UK,  USA", "United Kingdom", true),
            ("United States", " usa ", true),
            ("Canada, Germany", "germany", true),
            ("Türkiye", "TÜRKİYE", true),
            ("Anywhere", "Berlin, Germany", true),
            ("Anywhere", "", false),
            ("Anywhere, UK", "United Kingdom", false),
            ("New York, USA", "United States", false),
            ("Europe", "Germany", false),
            ("Germany", "Berlin, Germany", false),
            ("New Jersey, USA, Canada", "Canada", false),
        ] {
            assert_eq!(
                matches(published, &[requested.into()]),
                expected,
                "{published:?} / {requested:?}"
            );
        }
    }
}

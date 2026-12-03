//! Compensation as published for a particular tier and component.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TieredCompensation {
    pub summary: Option<String>,
    pub salary_summary: Option<String>,
    pub summary_components: Vec<PayComponent>,
    pub tiers: Vec<PayTier>,
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayTier {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub notes: Option<String>,
    pub components: Vec<PayComponent>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayComponent {
    pub kind: Option<String>,
    pub summary: Option<String>,
    pub interval: Option<String>,
    pub currency: Option<String>,
    /// Original JSON number spelling, in the publisher's units.
    pub minimum: Option<String>,
    pub maximum: Option<String>,
}

/// Ordered pay disclosures from a Greenhouse posting. An empty, complete
/// list means the publisher returned an empty pay_input_ranges array.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GreenhousePay {
    pub ranges: Vec<GreenhouseRange>,
    pub incomplete: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GreenhouseRange {
    pub title: Option<String>,
    pub minimum_cents: Option<String>,
    pub maximum_cents: Option<String>,
    pub currency: Option<String>,
    pub disclosure: Option<String>,
}

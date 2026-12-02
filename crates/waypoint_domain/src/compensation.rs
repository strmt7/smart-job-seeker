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

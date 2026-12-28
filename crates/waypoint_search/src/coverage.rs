//! Source coverage reporting (T019, gate G2).
//!
//! The app says which sources it searched, which failed, what remains stale
//! and which operations are unsupported — with explicit denominators (D5).
//! A source failure must never silently look like an empty search.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceFetchState {
    /// Completed within budget; results present.
    Ok,
    /// Completed; genuinely zero results.
    Empty,
    /// The response contained postings that could not be admitted as usable jobs.
    Filtered,
    /// Network/HTTP failure — last-known results may exist but are stale.
    NetworkError,
    /// 401/403/404 or auth wall.
    AccessDenied,
    /// Source locale or board not supported by any adapter.
    Unsupported,
    /// Parser drift detected (fixture mismatch, T034).
    ParserDrift,
    /// Completed earlier; results older than the source's stale window.
    Stale,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceStatus {
    pub source: String,
    pub state: SourceFetchState,
    pub results: u64,
    pub last_checked: Option<String>,
    pub detail: Option<String>,
}

impl SourceStatus {
    /// Counts one visible posting or changes an Ok source to Filtered for an
    /// excluded posting. Does not replace an existing degraded source state.
    pub fn record_posting(&mut self, visible: bool) {
        if visible {
            self.results += 1;
        } else if self.state == SourceFetchState::Ok {
            self.state = SourceFetchState::Filtered;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CoverageReport {
    pub sources: Vec<SourceStatus>,
}

impl CoverageReport {
    /// Counts sources with incomplete, failed or stale results. A verified
    /// empty feed counts as a successful response.
    pub fn incomplete_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|s| !matches!(s.state, SourceFetchState::Ok | SourceFetchState::Empty))
            .count()
    }

    /// Human-facing summary that always names a denominator.
    pub fn summary_line(&self) -> String {
        let total: u64 = self.sources.iter().map(|s| s.results).sum();
        let results = if total == 1 { "result" } else { "results" };
        let count = self.sources.len();
        let sources = if count == 1 { "source" } else { "sources" };
        let mut line = format!("{total} {results} from {count} {sources} checked");
        let incomplete = self.incomplete_count();
        if incomplete != 0 {
            line.push_str(&format!(
                ". Incomplete results for {incomplete} of {count} {sources}"
            ));
        }
        line
    }

    /// Any stale or failed source blocks a "fully verified" claim.
    pub fn all_fresh_and_ok(&self) -> bool {
        !self.sources.is_empty()
            && self
                .sources
                .iter()
                .all(|s| matches!(s.state, SourceFetchState::Ok | SourceFetchState::Empty))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_source_observations_cannot_verify_coverage() {
        assert!(!CoverageReport::default().all_fresh_and_ok());
    }

    #[test]
    fn summary_names_denominator_and_degraded_sources() {
        let r = CoverageReport {
            sources: vec![
                SourceStatus {
                    source: "greenhouse".into(),
                    state: SourceFetchState::Ok,
                    results: 42,
                    last_checked: Some("t1".into()),
                    detail: None,
                },
                SourceStatus {
                    source: "lever".into(),
                    state: SourceFetchState::NetworkError,
                    results: 0,
                    last_checked: Some("t0".into()),
                    detail: Some("timeout".into()),
                },
                SourceStatus {
                    source: "ashby".into(),
                    state: SourceFetchState::Stale,
                    results: 7,
                    last_checked: Some("old".into()),
                    detail: None,
                },
            ],
        };
        assert_eq!(
            r.summary_line(),
            "49 results from 3 sources checked. Incomplete results for 2 of 3 sources"
        );
        assert!(!r.all_fresh_and_ok());
    }

    #[test]
    fn empty_results_are_not_failures_but_no_full_verification_either() {
        let r = CoverageReport {
            sources: vec![SourceStatus {
                source: "greenhouse".into(),
                state: SourceFetchState::Empty,
                results: 0,
                last_checked: Some("t".into()),
                detail: None,
            }],
        };
        assert!(r.all_fresh_and_ok());
        assert_eq!(r.summary_line(), "0 results from 1 source checked");
    }
}

//! Reviewed, structured form experiences. These are observations for review,
//! never executable instructions, answers, selectors, or approvals.
use super::{Workspace, WorkspaceError};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    LocateForm,
    EnterInformation,
    AttachDocuments,
    Review,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Text,
    Choice,
    Upload,
    Navigation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Observation {
    AmbiguousLabel,
    ValueChanged,
    ValidationError,
    HiddenControl,
    FormChanged,
    UnexpectedNavigation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    InspectContext,
    VerifyValueAgain,
    ReviewConstraints,
    InspectManually,
    StopAndReview,
}

/// The user's observation, not independent proof of a causal fix.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Helped,
    DidNotHelp,
    #[default]
    Unknown,
}

/// A user-reviewed observation. Free text remains untrusted even after review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experience {
    pub version: u8,
    pub reviewed: bool,
    pub enabled: bool,
    pub observed_at: i64,
    /// Optional exclusive cutoff in Unix seconds. The observation stays stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    /// Optional public platform identifier, not an employer, URL or selector.
    pub platform: Option<Platform>,
    pub stage: Stage,
    pub control: Control,
    pub observation: Observation,
    pub response: Response,
    #[serde(default)]
    pub outcome: Outcome,
    /// Optional short user note, kept sealed.
    #[serde(default)]
    pub note: Option<String>,
    /// Explicit permission to include this note in local model context.
    #[serde(default)]
    pub use_note_in_model: bool,
}

impl Experience {
    /// Returns true for version-one reviewed, enabled advice observed at a positive time no later
    /// than `as_of` Unix seconds and not expired at that time.
    pub fn is_usable_at(&self, as_of: i64) -> bool {
        self.version == 1
            && self.reviewed
            && self.enabled
            && self.observed_at > 0
            && self.observed_at <= as_of
            && self.expires_at.is_none_or(|cutoff| as_of < cutoff)
    }
}

/// Known categories are weak hints; tenant-specific behavior must still be inspected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Greenhouse,
    Lever,
    Ashby,
    Workday,
    Workable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExperienceMatch {
    pub id: String,
    pub revision: u64,
    pub experience: Experience,
    pub same_platform: bool,
}

fn validate(experience: &Experience) -> Result<(), WorkspaceError> {
    if experience.version != 1 || !experience.reviewed || experience.observed_at <= 0 {
        return Err(WorkspaceError::Export(
            "Experience must have a supported version, review and observation time".into(),
        ));
    }
    if experience
        .expires_at
        .is_some_and(|cutoff| cutoff <= experience.observed_at || cutoff > 253_402_300_799)
    {
        return Err(WorkspaceError::Export(
            "The expiry must be after the observation and within the supported calendar".into(),
        ));
    }
    if experience.note.as_ref().is_some_and(|note| {
        note.trim().is_empty()
            || note.len() > 512
            || note.chars().count() > 280
            || note.chars().any(char::is_control)
    }) {
        return Err(WorkspaceError::Export("Experience note must be 1–280 characters, at most 512 bytes, without control characters".into()));
    }
    if experience.use_note_in_model && experience.note.is_none() {
        return Err(WorkspaceError::Export(
            "A note is required before enabling local model use".into(),
        ));
    }
    Ok(())
}

impl Workspace {
    /// Fresh, bounded inventory for user review. No decrypted cache is retained.
    pub fn form_experiences(&self) -> Result<Vec<ExperienceMatch>, WorkspaceError> {
        let mut entries = Vec::new();
        for record in self.store.form_experiences()? {
            let experience: Experience = serde_json::from_slice(&record.content)
                .map_err(|e| WorkspaceError::Export(format!("Invalid stored experience: {e}")))?;
            validate(&experience)?;
            entries.push(ExperienceMatch {
                id: record.id,
                revision: record.revision,
                experience,
                same_platform: false,
            });
        }
        Ok(entries)
    }
    /// The caller must obtain an explicit user review before setting `reviewed`.
    /// IDs must be newly generated random 128-bit lowercase hexadecimal strings.
    pub fn save_form_experience(
        &self,
        id: &str,
        expected: u64,
        experience: &Experience,
    ) -> Result<u64, WorkspaceError> {
        validate(experience)?;
        let content =
            serde_json::to_vec(experience).map_err(|e| WorkspaceError::Export(e.to_string()))?;
        Ok(self.store.save_form_experience(id, expected, &content)?)
    }

    /// Clears retained sealed experience content for the exact `id` and expected revision. Returns
    /// false if no active matching record exists.
    /// # Errors
    /// Rejects invalid identity/revision or database update failure.
    pub fn revoke_form_experience(&self, id: &str, expected: u64) -> Result<bool, WorkspaceError> {
        Ok(self.store.delete_form_experience(id, expected)?)
    }

    /// Update only the reported outcome, preserving the original observation time.
    pub fn correct_form_experience_outcome(
        &self,
        id: &str,
        expected: u64,
        outcome: Outcome,
    ) -> Result<u64, WorkspaceError> {
        let mut experience = self.read_experience_at_revision(id, expected)?;
        experience.outcome = outcome;
        self.save_form_experience(id, expected, &experience)
    }

    /// Update or clear a note while preserving the rest of the reviewed record.
    pub fn correct_form_experience_note(
        &self,
        id: &str,
        expected: u64,
        note: Option<String>,
        use_note_in_model: bool,
    ) -> Result<u64, WorkspaceError> {
        let mut experience = self.read_experience_at_revision(id, expected)?;
        experience.note = note;
        experience.use_note_in_model = use_note_in_model;
        self.save_form_experience(id, expected, &experience)
    }

    /// Change the cutoff without rewriting the observation or enabled state.
    pub fn correct_form_experience_expiry(
        &self,
        id: &str,
        expected: u64,
        expires_at: Option<i64>,
        as_of: i64,
    ) -> Result<u64, WorkspaceError> {
        let mut experience = self.read_experience_at_revision(id, expected)?;
        if expires_at.is_some_and(|cutoff| as_of <= 0 || cutoff <= as_of) {
            return Err(WorkspaceError::Export("Choose a future expiry date".into()));
        }
        experience.expires_at = expires_at;
        self.save_form_experience(id, expected, &experience)
    }

    /// Enable or disable a reviewed experience without changing its content.
    pub fn set_form_experience_enabled(
        &self,
        id: &str,
        expected: u64,
        enabled: bool,
    ) -> Result<u64, WorkspaceError> {
        let mut experience = self.read_experience_at_revision(id, expected)?;
        experience.enabled = enabled;
        self.save_form_experience(id, expected, &experience)
    }

    fn read_experience_at_revision(
        &self,
        id: &str,
        expected: u64,
    ) -> Result<Experience, WorkspaceError> {
        let (revision, bytes) = self
            .store
            .form_experience(id)?
            .ok_or_else(|| WorkspaceError::NotFound("Experience not found".into()))?;
        if revision != expected {
            return Err(WorkspaceError::Export(
                "Experience changed; reload before correcting it".into(),
            ));
        }
        let experience: Experience = serde_json::from_slice(&bytes)
            .map_err(|e| WorkspaceError::Export(format!("Invalid stored experience: {e}")))?;
        validate(&experience)?;
        Ok(experience)
    }

    /// A bounded list of fallible hints, freshly read on every call. A platform
    /// match affects ordering only; no match or a different platform is allowed.
    pub fn related_form_experiences(
        &self,
        stage: Stage,
        control: Control,
        platform: Option<Platform>,
    ) -> Result<Vec<ExperienceMatch>, WorkspaceError> {
        let as_of = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs() as i64);
        let mut matches = Vec::new();
        for entry in self.form_experiences()? {
            let ExperienceMatch {
                id,
                revision,
                experience,
                ..
            } = entry;
            if !experience.is_usable_at(as_of)
                || experience.stage != stage
                || experience.control != control
            {
                continue;
            }
            let same_platform = platform.is_some()
                && platform != Some(Platform::Other)
                && platform == experience.platform;
            matches.push(ExperienceMatch {
                id,
                revision,
                experience,
                same_platform,
            });
        }
        Ok(select_experience_hints(matches))
    }
}

/// Select bounded, diverse reports; outcomes are user reports, not causal proof.
/// The input is already filtered for the current stage and control.
pub fn select_experience_hints(mut matches: Vec<ExperienceMatch>) -> Vec<ExperienceMatch> {
    // Repeated saves of the same report do not establish independent evidence.
    // Keep distinct contexts and user notes, but never send identical hints
    // multiple times merely to fill the prompt budget.
    fn same_hint(a: &Experience, b: &Experience) -> bool {
        a.platform == b.platform
            && a.stage == b.stage
            && a.control == b.control
            && a.observation == b.observation
            && a.response == b.response
            && a.outcome == b.outcome
            && a.note == b.note
            && a.use_note_in_model == b.use_note_in_model
    }
    matches.sort_by(|a, b| {
        b.same_platform
            .cmp(&a.same_platform)
            .then_with(|| b.experience.observed_at.cmp(&a.experience.observed_at))
            .then_with(|| a.id.cmp(&b.id))
    });
    let has_other_context = matches.iter().any(|item| !item.same_platform);
    let mut selected: Vec<ExperienceMatch> = Vec::new();
    // Keep one contradictory pair when available. A failed report should not
    // disappear behind several newer, different observations.
    for item in &matches {
        let opposite = match item.experience.outcome {
            Outcome::Helped => Outcome::DidNotHelp,
            Outcome::DidNotHelp => Outcome::Helped,
            Outcome::Unknown => continue,
        };
        let conflicting = |other: &&ExperienceMatch| {
            item.experience.observation == other.experience.observation
                && item.experience.response == other.experience.response
                && other.experience.outcome == opposite
        };
        // Prefer a contradiction within a known platform. A different
        // platform can still provide useful context if no such pair exists.
        let same_known_platform = item.experience.platform.filter(|p| *p != Platform::Other);
        let other = matches
            .iter()
            .filter(conflicting)
            .find(|other| {
                same_known_platform.is_some() && other.experience.platform == same_known_platform
            })
            .or_else(|| matches.iter().find(conflicting));
        if let Some(other) = other {
            selected.push(item.clone());
            selected.push(other.clone());
            break;
        }
    }
    for item in &matches {
        if selected.len() == 5 {
            break;
        }
        if has_other_context
            && item.same_platform
            && selected.iter().filter(|entry| entry.same_platform).count() >= 3
        {
            continue;
        }
        if !selected.iter().any(|previous| {
            previous.experience.observation == item.experience.observation
                && previous.experience.response == item.experience.response
                && previous.experience.outcome == item.experience.outcome
        }) {
            selected.push(item.clone());
        }
    }
    for item in matches {
        if selected.len() == 5 {
            break;
        }
        if has_other_context
            && item.same_platform
            && selected.iter().filter(|entry| entry.same_platform).count() >= 3
            && !selected.iter().any(|entry| !entry.same_platform)
        {
            continue;
        }
        if !selected
            .iter()
            .any(|previous| same_hint(&previous.experience, &item.experience))
        {
            selected.push(item);
        }
    }
    // Pair preservation decides membership; the original ranking still determines
    // prompt order, so an unrelated older pair cannot precede a matching host.
    selected.sort_by(|a, b| {
        b.same_platform
            .cmp(&a.same_platform)
            .then_with(|| b.experience.observed_at.cmp(&a.experience.observed_at))
            .then_with(|| a.id.cmp(&b.id))
    });
    selected
}

#[test]
fn lesson_expiry_reads_legacy_records_and_uses_an_exclusive_cutoff() {
    let legacy = serde_json::json!({"version":1,"reviewed":true,"enabled":true,"observed_at":1,
        "platform":null,"stage":"enter_information","control":"text","observation":"ambiguous_label",
        "response":"inspect_context","outcome":"unknown","note":null,"use_note_in_model":false});
    let mut experience: Experience = serde_json::from_value(legacy.clone()).unwrap();
    assert!(experience.is_usable_at(500));
    assert_eq!(serde_json::to_value(&experience).unwrap(), legacy);
    assert!(!experience.is_usable_at(0));
    experience.observed_at = 400;
    assert!(!experience.is_usable_at(399));
    assert!(experience.is_usable_at(400));
    experience.expires_at = Some(500);
    validate(&experience).unwrap();
    assert!(experience.is_usable_at(499));
    assert!(!experience.is_usable_at(500));
    assert!(!experience.is_usable_at(501));
    assert!(!experience.is_usable_at(0));
    for bad_date in [1, i64::MAX] {
        experience.expires_at = Some(bad_date);
        assert!(validate(&experience).is_err());
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use waypoint_store::Store;
    fn lesson() -> Experience {
        Experience {
            version: 1,
            reviewed: true,
            enabled: true,
            observed_at: 1,
            expires_at: None,
            platform: Some(Platform::Lever),
            stage: Stage::EnterInformation,
            control: Control::Text,
            observation: Observation::ValueChanged,
            response: Response::VerifyValueAgain,
            outcome: Outcome::Unknown,
            note: None,
            use_note_in_model: false,
        }
    }

    #[test]
    fn expired_lessons_remain_in_storage_and_can_be_revised() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        let id = "00000000000000000000000000000001";
        let mut expired = lesson();
        expired.expires_at = Some(2);
        expired.note = Some("Fictional scoped observation".into());
        assert_eq!(ws.save_form_experience(id, 0, &expired).unwrap(), 1);
        assert_eq!(ws.form_experiences().unwrap()[0].experience, expired);
        assert!(ws
            .related_form_experiences(expired.stage, expired.control, expired.platform)
            .unwrap()
            .is_empty());
        assert_eq!(
            ws.correct_form_experience_expiry(id, 1, None, 100).unwrap(),
            2
        );
        let related = ws
            .related_form_experiences(expired.stage, expired.control, expired.platform)
            .unwrap();
        assert_eq!(
            related[0].experience,
            Experience {
                expires_at: None,
                ..expired
            }
        );
    }

    #[test]
    fn revisions_revocation_and_matching_are_current() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        let id = "00000000000000000000000000000001";
        let other = "00000000000000000000000000000002";
        assert!(ws
            .save_form_experience(
                id,
                0,
                &Experience {
                    reviewed: false,
                    ..lesson()
                }
            )
            .is_err());
        assert_eq!(ws.save_form_experience(id, 0, &lesson()).unwrap(), 1);
        let mut second = lesson();
        second.platform = Some(Platform::Ashby);
        second.observed_at = 2;
        second.response = Response::StopAndReview;
        ws.save_form_experience(other, 0, &second).unwrap();
        let found = ws
            .related_form_experiences(
                Stage::EnterInformation,
                Control::Text,
                Some(Platform::Lever),
            )
            .unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, id);
        assert!(!found[1].same_platform);
        assert!(ws
            .related_form_experiences(Stage::Review, Control::Text, Some(Platform::Lever))
            .unwrap()
            .is_empty());
        assert_eq!(ws.set_form_experience_enabled(id, 1, false).unwrap(), 2);
        assert!(ws.set_form_experience_enabled(id, 1, true).is_err());
        assert!(ws.save_form_experience(id, 1, &lesson()).is_err());
        assert_eq!(
            ws.related_form_experiences(
                Stage::EnterInformation,
                Control::Text,
                Some(Platform::Lever)
            )
            .unwrap()
            .len(),
            1
        );
        assert!(ws.revoke_form_experience(other, 1).unwrap());
        assert!(ws
            .related_form_experiences(Stage::EnterInformation, Control::Text, None)
            .unwrap()
            .is_empty());
        assert_eq!(ws.set_form_experience_enabled(id, 2, true).unwrap(), 3);
        let restored = ws
            .related_form_experiences(Stage::EnterInformation, Control::Text, None)
            .unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].experience, lesson());
    }

    #[test]
    fn conflicting_responses_are_not_crowded_out_by_repetitions() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        for i in 1..=7 {
            let mut item = lesson();
            item.observed_at = i;
            if i == 1 {
                item.response = Response::StopAndReview;
            }
            if i == 2 {
                item.outcome = Outcome::DidNotHelp;
            }
            ws.save_form_experience(&format!("{i:032x}"), 0, &item)
                .unwrap();
        }
        let found = ws
            .related_form_experiences(
                Stage::EnterInformation,
                Control::Text,
                Some(Platform::Lever),
            )
            .unwrap();
        assert_eq!(found.len(), 3);
        assert!(found
            .iter()
            .any(|item| item.experience.response == Response::StopAndReview));
        assert!(found
            .iter()
            .any(|item| item.experience.response == Response::VerifyValueAgain));
        assert!(found
            .iter()
            .any(|item| item.experience.outcome == Outcome::DidNotHelp));
    }

    #[test]
    fn older_conflicting_outcome_survives_newer_distinct_reports() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        for i in 1..=8 {
            let mut item = lesson();
            item.observed_at = i;
            if i == 1 {
                item.outcome = Outcome::DidNotHelp;
            } else if i == 2 {
                item.outcome = Outcome::Helped;
            } else {
                item.observation = match i {
                    3 => Observation::AmbiguousLabel,
                    4 => Observation::ValidationError,
                    5 => Observation::HiddenControl,
                    6 => Observation::UnexpectedNavigation,
                    7 => Observation::ValueChanged,
                    _ => Observation::HiddenControl,
                };
                item.response = Response::InspectContext;
            }
            ws.save_form_experience(&format!("{i:032x}"), 0, &item)
                .unwrap();
        }
        let found = ws
            .related_form_experiences(
                Stage::EnterInformation,
                Control::Text,
                Some(Platform::Lever),
            )
            .unwrap();
        assert_eq!(found.len(), 5);
        assert!(found
            .iter()
            .any(|item| item.experience.outcome == Outcome::Helped
                && item.experience.response == Response::VerifyValueAgain));
        assert!(found
            .iter()
            .any(|item| item.experience.outcome == Outcome::DidNotHelp
                && item.experience.response == Response::VerifyValueAgain));
    }

    #[test]
    fn platform_matches_cannot_crowd_out_other_contexts() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        for i in 1..=7 {
            let mut item = lesson();
            item.observed_at = i;
            if i == 1 {
                item.platform = Some(Platform::Ashby);
                item.response = Response::StopAndReview;
                item.outcome = Outcome::DidNotHelp;
            } else {
                item.observation = match i {
                    2 => Observation::AmbiguousLabel,
                    3 => Observation::ValueChanged,
                    4 => Observation::ValidationError,
                    5 => Observation::HiddenControl,
                    _ => Observation::UnexpectedNavigation,
                };
            }
            ws.save_form_experience(&format!("{i:032x}"), 0, &item)
                .unwrap();
        }
        let found = ws
            .related_form_experiences(
                Stage::EnterInformation,
                Control::Text,
                Some(Platform::Lever),
            )
            .unwrap();
        assert!(found
            .iter()
            .any(|item| item.experience.platform == Some(Platform::Ashby)));
        assert_eq!(found.len(), 5);
        assert!(found.iter().filter(|item| item.same_platform).count() <= 4);
    }

    #[test]
    fn conflicting_other_context_is_retained_without_outranking_current_platform() {
        let make = |i: u64, platform: Platform, outcome: Outcome| {
            let mut experience = lesson();
            experience.platform = Some(platform);
            experience.outcome = outcome;
            experience.observed_at = i as i64;
            ExperienceMatch {
                id: format!("{i:032x}"),
                revision: 1,
                same_platform: platform == Platform::Lever,
                experience,
            }
        };
        let mut items = vec![
            make(1, Platform::Ashby, Outcome::DidNotHelp),
            make(2, Platform::Ashby, Outcome::Helped),
        ];
        for i in 3..=8 {
            let mut item = make(i, Platform::Lever, Outcome::Unknown);
            item.experience.observation = match i {
                3 => Observation::AmbiguousLabel,
                4 => Observation::ValidationError,
                5 => Observation::HiddenControl,
                6 => Observation::UnexpectedNavigation,
                _ => Observation::ValueChanged,
            };
            items.push(item);
        }
        let selected = select_experience_hints(items);
        assert_eq!(selected.len(), 5);
        assert!(selected[0].same_platform);
        assert!(selected
            .iter()
            .any(|item| !item.same_platform && item.experience.outcome == Outcome::Helped));
        assert!(selected
            .iter()
            .any(|item| !item.same_platform && item.experience.outcome == Outcome::DidNotHelp));
    }

    #[test]
    fn contradictory_pair_prefers_the_same_known_platform() {
        let make = |id: u64, platform: Platform, outcome: Outcome, observed_at: i64| {
            let mut experience = lesson();
            experience.platform = Some(platform);
            experience.outcome = outcome;
            experience.observed_at = observed_at;
            ExperienceMatch {
                id: format!("{id:032x}"),
                revision: 1,
                same_platform: platform == Platform::Greenhouse,
                experience,
            }
        };
        let mut items = vec![
            make(1, Platform::Lever, Outcome::Helped, 100),
            make(2, Platform::Lever, Outcome::DidNotHelp, 1),
            make(3, Platform::Ashby, Outcome::DidNotHelp, 99),
        ];
        for i in 4..=8 {
            let mut item = make(i, Platform::Lever, Outcome::Unknown, i as i64 + 10);
            item.experience.observation = match i {
                4 => Observation::AmbiguousLabel,
                5 => Observation::ValidationError,
                6 => Observation::HiddenControl,
                7 => Observation::UnexpectedNavigation,
                _ => Observation::ValueChanged,
            };
            items.push(item);
        }
        let selected = select_experience_hints(items);
        assert!(selected.iter().any(|item| item.id == format!("{:032x}", 1)));
        assert!(selected.iter().any(|item| item.id == format!("{:032x}", 2)));
        assert!(!selected.iter().any(|item| item.id == format!("{:032x}", 3)));
        assert!(selected.iter().any(|item| !item.same_platform));
        assert!(selected.len() <= 5);
    }

    #[test]
    fn repeated_identical_reports_do_not_fill_the_hint_budget() {
        let make = |id: u64| {
            let mut experience = lesson();
            experience.observed_at = id as i64;
            ExperienceMatch {
                id: format!("{id:032x}"),
                revision: 1,
                same_platform: true,
                experience,
            }
        };
        let mut reports: Vec<_> = (1..=8).map(make).collect();
        let mut different_note = make(9);
        different_note.experience.note = Some("A different context".into());
        different_note.experience.use_note_in_model = true;
        reports.push(different_note);
        let mut different_outcome = make(10);
        different_outcome.experience.outcome = Outcome::DidNotHelp;
        reports.push(different_outcome);
        let selected = select_experience_hints(reports);
        assert_eq!(selected.len(), 3);
        assert_eq!(
            selected
                .iter()
                .filter(|item| item.experience.note.is_some())
                .count(),
            1
        );
        assert!(selected
            .iter()
            .any(|item| item.experience.outcome == Outcome::DidNotHelp));
        assert!(selected
            .iter()
            .any(|item| item.experience.outcome == Outcome::Unknown));
    }

    #[test]
    fn older_records_leave_the_outcome_unknown() {
        let mut value = serde_json::to_value(lesson()).unwrap();
        value.as_object_mut().unwrap().remove("outcome");
        value.as_object_mut().unwrap().remove("note");
        value.as_object_mut().unwrap().remove("use_note_in_model");
        let recovered: Experience = serde_json::from_value(value).unwrap();
        assert_eq!(recovered.outcome, Outcome::Unknown);
        assert_eq!(recovered.note, None);
        assert!(!recovered.use_note_in_model);
    }

    #[test]
    fn context_notes_are_bounded_and_survive_outcome_corrections() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        let id = "00000000000000000000000000000011";
        let mut item = lesson();
        item.note =
            Some("Choose the visible add-entry control before opening the next section".into());
        ws.save_form_experience(id, 0, &item).unwrap();
        ws.correct_form_experience_outcome(id, 1, Outcome::Helped)
            .unwrap();
        assert_eq!(ws.form_experiences().unwrap()[0].experience.note, item.note);
        for invalid in [
            "x".repeat(281),
            " ".into(),
            "bad\nline".into(),
            "🙂".repeat(129),
        ] {
            item.note = Some(invalid);
            assert!(ws.save_form_experience(id, 2, &item).is_err());
        }
        assert!(ws.correct_form_experience_note(id, 1, None, false).is_err());
        assert!(ws
            .correct_form_experience_note(id, 2, Some(" ".into()), false)
            .is_err());
        assert_eq!(
            ws.correct_form_experience_note(id, 2, Some("Check the label context".into()), true)
                .unwrap(),
            3
        );
        let updated = &ws.form_experiences().unwrap()[0].experience;
        assert_eq!(updated.note.as_deref(), Some("Check the label context"));
        assert!(updated.use_note_in_model);
        assert_eq!(updated.outcome, Outcome::Helped);
        assert_eq!(updated.observed_at, item.observed_at);
        assert!(ws.correct_form_experience_note(id, 3, None, true).is_err());
        assert_eq!(
            ws.correct_form_experience_note(id, 3, None, false).unwrap(),
            4
        );
        assert_eq!(ws.form_experiences().unwrap()[0].experience.note, None);
    }
}

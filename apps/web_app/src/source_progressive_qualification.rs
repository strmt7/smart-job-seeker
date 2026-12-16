//! Test a sequence of reveals with an independent, frozen address key.
use super::*;
use std::collections::BTreeMap;

pub(in super::super) fn enabled() -> bool {
    std::env::var("WAYPOINT_PROGRESSIVE_ADDRESS").as_deref() == Ok("1")
}

#[derive(serde::Deserialize)]
pub(in super::super) struct Key {
    profile: BTreeMap<String, String>,
    profile_keys: BTreeMap<String, String>,
    never_enter: Vec<String>,
    reviews: Vec<Stage>,
    incorrect_expected_postal_code: String,
}

#[derive(serde::Deserialize)]
struct Stage {
    visible: Vec<String>,
    hidden_required: Vec<String>,
    retain: Vec<String>,
    enter: Vec<String>,
}

pub(in super::super) fn key() -> &'static Key {
    static KEY: std::sync::OnceLock<Key> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../tests/fictional-form-vision/progressive-address-truth.json"
        ))
        .unwrap()
    })
}

impl Key {
    pub(in super::super) fn profile(&self) -> Value {
        json!(self.profile)
    }
    pub(super) fn incorrect_code(&self) -> &str {
        &self.incorrect_expected_postal_code
    }

    pub(super) fn edits(&self, stage: usize) -> &[String] {
        &self.reviews[stage].enter
    }

    pub(in super::super) fn truth(
        &'static self,
        stage: usize,
    ) -> super::super::ContactTruth<'static> {
        let row = &self.reviews[stage];
        let applicant = row
            .retain
            .iter()
            .chain(&row.enter)
            .map(|s| {
                let label = match self.profile_keys[s].as_str() {
                    "country" => "Current residence — Country",
                    "city" => "Current residence — City",
                    "postal_code" => "Current residence — Postal code",
                    _ => panic!("Missing fixture label"),
                };
                (s.as_str(), label, self.value(s))
            })
            .collect();
        super::super::ContactTruth {
            applicant,
            untouched: self.never_enter.iter().map(String::as_str).collect(),
            profile: None,
            counterexample: None,
        }
    }

    pub(super) fn verify_reveal(&self, driver: &mut CdpDriver, stage: usize) -> Result<(), String> {
        self.verify_address(driver, &self.reviews[stage + 1], false, false)
    }

    fn value(&self, selector: &str) -> &str {
        &self.profile[&self.profile_keys[selector]]
    }

    fn check_page(
        &self,
        current: &mut ReviewSession,
        stage: &Stage,
        complete: bool,
    ) -> Result<(), String> {
        self.verify_address(&mut current.driver, stage, complete, true)
    }

    fn verify_address(
        &self,
        driver: &mut CdpDriver,
        stage: &Stage,
        complete: bool,
        pinned: bool,
    ) -> Result<(), String> {
        let live = driver.inspect_current().map_err(|e| e.to_string())?;
        if live.hidden_required_review_count() != Some(stage.hidden_required.len())
            || !live
                .schema
                .fields
                .iter()
                .map(|f| &f.selector)
                .eq(&stage.visible)
            || (pinned && driver.review_binding_changed())
        {
            return Err("Unexpected page identity, warning or field sequence".into());
        }
        for selector in &stage.visible {
            if stage.retain.contains(selector) || (complete && stage.enter.contains(selector)) {
                driver
                    .verify_text_value(selector, self.value(selector))
                    .map_err(|e| e.to_string())?;
            } else if !driver
                .text_value_snapshot(selector)
                .map_err(|e| e.to_string())?
                .value
                .is_empty()
            {
                return Err("An unapproved address field changed".into());
            }
        }
        Ok(())
    }

    fn exercise(
        &self,
        review: &mut Review,
        mut runtime: Value,
        out: &mut Value,
    ) -> Result<(), String> {
        let mut record = None;
        for (index, stage) in self.reviews.iter().enumerate() {
            let current = review.current()?;
            let preview = &current.preview;
            let evidence = json!({"inspection":current.id,"runtime":runtime,"schema":preview.schema,
                "warnings":preview.manual_review,"suggestions":preview.suggestions});
            out["stages"].as_array_mut().unwrap().push(evidence);
            let row = &mut out["stages"][index];
            let expected: Vec<_> = stage.retain.iter().chain(&stage.enter).collect();
            if !preview
                .schema
                .fields
                .iter()
                .map(|f| &f.selector)
                .eq(&stage.visible)
                || preview.suggestions.len() != expected.len()
                || preview.suggestions.iter().zip(&expected).any(|(m, s)| {
                    &m.field_selector != *s
                        || m.value != PacketValue::Text(self.value(s).to_owned())
                        || preview.model_review_selectors.contains(*s)
                })
                || !self
                    .never_enter
                    .iter()
                    .all(|s| stage.visible.contains(s) && !expected.contains(&s))
            {
                return Err(format!(
                    "Address plan {} differs from the frozen key",
                    index + 1
                ));
            }
            self.check_page(current, stage, false)?;
            let last = index + 1 == self.reviews.len();
            // The middle approval deliberately omits an already filled answer.
            let selectors = if last {
                expected
            } else {
                stage.enter.iter().collect()
            };
            let request =
                json!({"session_id":current.id,"reviewed":true,"job_id":JOB,"selectors":selectors});
            let result = review.post("/api/form/fill", &request);
            row["result"] = json!(result);
            let current = review.current()?;
            let path = current
                .record
                .as_ref()
                .ok_or("Missing attempt")?
                .test_directory()
                .to_owned();
            if record.get_or_insert(path.clone()) != &path {
                return Err("Address review split across attempts".into());
            }
            if last {
                let filled = result?;
                if filled["filled"] != selectors.len()
                    || filled["entered"] != stage.enter.len()
                    || filled["already_matching"] != stage.retain.len()
                    || filled["non_read_request_observed"] != false
                    || filled["network_observation_unavailable"] != false
                {
                    return Err("Final address actions differ from the review".into());
                }
                self.check_page(current, stage, true)?;
            } else {
                if !result.is_err_and(|e| e.starts_with("questions_added: "))
                    || current.completed_selectors != stage.enter
                {
                    return Err("Entry did not stop at the next address question".into());
                }
                let rescan = review.task("/api/form/rescan-start", "/api/form/open-link-status")?;
                let id = review.current()?.id.clone();
                if request["session_id"] == id
                    || !review
                        .post("/api/form/fill", &request)
                        .is_err_and(|e| e.contains("does not match"))
                    || !review
                        .post("/api/form/fill", &json!({"session_id":id}))
                        .is_err_and(|e| e.contains("Explicit review"))
                {
                    return Err("A new question reused the previous approval".into());
                }
                runtime = rescan["inference"].clone();
            }
        }
        let dir = record.ok_or("Missing address archive")?;
        let attempt: Value =
            serde_json::from_slice(&fs::read(dir.join("attempt.json")).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        out["attempt_id"] = attempt["attempt_id"].clone();
        out["archive"] = json!(recorded_batches(&dir)?);
        self.visual(review, out)?;
        self.check_page(review.current()?, self.reviews.last().unwrap(), true)
    }

    fn visual(&self, review: &mut Review, out: &mut Value) -> Result<(), String> {
        let session = review.current()?.id.clone();
        let start=review.post("/api/form/visual-review-start",&json!({"session_id":session,
            "request_id":"b-00000000000000000000000000000077","segment":0,"half":null,"target_selector":null}))?;
        let poll = json!({"session_id":session,"task_id":start["task_id"],"segment":0,"half":null,"target_selector":null});
        let reply = loop {
            if Instant::now() >= review.deadline {
                return Err("Address visual review expired".into());
            }
            let status = review.post("/api/form/visual-review-status", &poll)?;
            if status["status"] != "running" {
                break status;
            }
            std::thread::sleep(Duration::from_millis(250));
        };
        out["visual"] = reply.clone();
        let observed = &reply["visual_review"];
        let rows = observed["comparisons"]
            .as_array()
            .ok_or("Missing address comparisons")?;
        if reply["status"] != "complete"
            || reply["visual_freshness"] != "same"
            || reply["form_identity_status"] != "same"
            || reply["final_signature_status"] != "same"
            || reply["record_saved"] != true
            || reply["freshness_record_saved"] != true
            || rows.len() != self.profile_keys.len()
        {
            return Err("Missing fresh address evidence".into());
        }
        let schema = &review.current()?.preview.schema;
        for (selector, key) in &self.profile_keys {
            let field = schema
                .fields
                .iter()
                .find(|f| &f.selector == selector)
                .ok_or("Missing address field")?;
            let label = crate::form_preview::field_review_label(schema, field);
            if !rows.iter().any(|r| {
                r["label"] == label
                    && r["expected"] == self.profile[key]
                    && r["status"] == "matches_transcription"
                    && r["dom_status"] == "matches"
            }) {
                return Err("Address transcription differs from the independent key".into());
            }
            if key == "postal_code" {
                out["negative"] = crate::visual_review::compare_saved_observations(
                    observed,
                    &[(label, self.incorrect_expected_postal_code.clone())],
                )?;
                if out["negative"]["comparisons"][0]["status"] != "differs_from_transcription" {
                    return Err("Incorrect postal code was not rejected".into());
                }
            }
        }
        Ok(())
    }
}

/// Prove that the still-hidden node matters even when its removal or
/// replacement is invisible. No planner receives the probe responses.
fn hidden_changes(
    driver: &mut CdpDriver,
    mut initial: LiveForm,
    root: &Path,
    out: &mut Value,
) -> Result<LiveForm, String> {
    use waypoint_applications::form_mapping::BrowserCommand;
    for (name, remove) in [("remount", false), ("drop", true)] {
        driver.bind_form_review();
        driver
            .execute(&BrowserCommand::Fill {
                selector: "#r4".into(),
                value: PacketValue::Text("Example".into()),
            })
            .map_err(|e| e.to_string())?;
        driver
            .verify_text_value("#r4", "Example")
            .map_err(|e| e.to_string())?;
        let middle = driver.inspect_current().map_err(|e| e.to_string())?;
        if waypoint_browser::review_addition(&initial, &middle) != Some(2)
            || middle.hidden_required_review_count() != Some(1)
            || !driver.offer_review_extension(middle.clone(), 2, ENTRY.to_owned(), 0)
        {
            return Err("Missing stable address extension".into());
        }
        let proof = driver
            .take_review_extension()
            .ok_or("Missing address proof")?;
        if !proof.matches(driver, &middle) {
            return Err("Stable address failed its identity check".into());
        }
        let (width, height) = driver.page_dimensions().map_err(|e| e.to_string())?;
        let image = |driver: &mut CdpDriver| {
            driver
                .screenshot_tile(0., 0., width, height)
                .map_err(|e| e.to_string())
        };
        let before = image(driver)?;
        driver
            .change_hidden_address_input(remove)
            .map_err(|e| e.to_string())?;
        let after = image(driver)?;
        save_image(&root.join(format!("{name}-before.png")), &before)?;
        save_image(&root.join(format!("{name}-after.png")), &after)?;
        let changed = driver.inspect_current().map_err(|e| e.to_string())?;
        if before != after
            || changed.schema != middle.schema
            || changed.hidden_required_review_count() != Some(usize::from(!remove))
            || (!remove && changed != middle)
            || proof.matches(driver, &changed)
            || driver.offer_review_extension(changed, 2, ENTRY.to_owned(), 0)
            || driver.has_review_extension()
            || !driver
                .text_value_snapshot("#r9")
                .map_err(|e| e.to_string())?
                .value
                .is_empty()
            || driver
                .observed_non_read_requests()
                .map_err(|e| e.to_string())?
                != 0
        {
            return Err(format!("Inconclusive hidden address {name}"));
        }
        out["hidden_changes"][name] = json!({"rejected":true,"remaining":usize::from(!remove)});
        initial = driver.open(ENTRY).map_err(|e| e.to_string())?;
        if initial.hidden_required_review_count() != Some(2)
            || !driver
                .text_value_snapshot("#r4")
                .map_err(|e| e.to_string())?
                .value
                .is_empty()
        {
            return Err("Address fixture did not reset".into());
        }
    }
    Ok(initial)
}

pub(in super::super) fn run(
    owner: &mut Option<CdpDriver>,
    entry: LiveForm,
    root: &Path,
    deadline: Instant,
    out: &mut Value,
) -> Result<(), String> {
    *out = json!({"passed":false,"stages":[]});
    let key = key();
    let entry = hidden_changes(
        owner.as_mut().ok_or("Missing address browser")?,
        entry,
        root,
        out,
    )?;
    let (ws, id) = fictional_workspace(&root.join("workspace"), JOB, ENTRY)?;
    let profile = json!(key.profile);
    ws.save_candidate_profile(&profile.to_string())
        .map_err(|e| e.to_string())?;
    let first = prepare_mapping(
        ModelSource::Native(None),
        entry,
        &profile,
        &[],
        &Default::default(),
    )?;
    let runtime = first.inference.ok_or("Missing initial inference")?;
    let revision = crate::form_task::begin_pending(&ws, &id, INSPECTION, crate::now())?;
    let live = session(
        owner.take().unwrap(),
        first.preview,
        id,
        ENTRY,
        &profile,
        revision,
        deadline,
    );
    let mut review = Review {
        ws,
        session: Some(live),
        deadline,
    };
    let result = key.exercise(&mut review, runtime, out);
    *owner = review.session.map(|s| s.driver);
    result
}

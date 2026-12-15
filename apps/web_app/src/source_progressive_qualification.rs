//! Test a sequence of reveals with an independent, frozen address key.
use super::*;
use std::collections::BTreeMap;

pub(in super::super) fn enabled() -> bool {
    std::env::var("WAYPOINT_PROGRESSIVE_ADDRESS").as_deref() == Ok("1")
}

#[derive(serde::Deserialize)]
struct Key {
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

impl Key {
    fn value(&self, selector: &str) -> &str {
        &self.profile[&self.profile_keys[selector]]
    }

    fn check_page(
        &self,
        current: &mut ReviewSession,
        stage: &Stage,
        complete: bool,
    ) -> Result<(), String> {
        let driver = &mut current.driver;
        let live = driver.inspect_current().map_err(|e| e.to_string())?;
        if live.hidden_required_review_count() != Some(stage.hidden_required.len())
            || !live
                .schema
                .fields
                .iter()
                .map(|f| &f.selector)
                .eq(&stage.visible)
            || driver.review_binding_changed()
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

pub(in super::super) fn run(
    owner: &mut Option<CdpDriver>,
    entry: LiveForm,
    root: &Path,
    deadline: Instant,
    out: &mut Value,
) -> Result<(), String> {
    *out = json!({"passed":false,"stages":[]});
    let key: Key = serde_json::from_str(include_str!(
        "../tests/fictional-form-vision/progressive-address-truth.json"
    ))
    .map_err(|e| e.to_string())?;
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

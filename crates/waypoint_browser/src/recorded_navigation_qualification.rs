//! Native transport and control-identity evidence using fictional saved pages.
use super::*;
use std::path::Path;
use waypoint_applications::form_mapping::FormFieldType;

struct Reviewer {
    label: &'static str,
    intent: RecordedSectionIntent,
    inventory: Vec<(String, bool)>,
    visual_checks: usize,
}

impl RecordedSectionReviewer for Reviewer {
    fn choose(
        &mut self,
        _: &LiveForm,
        options: &[RecordedSectionOption],
        _: &mut dyn FnMut() -> Result<String, DriverError>,
    ) -> Result<Option<RecordedSectionChoice>, DriverError> {
        self.inventory = options
            .iter()
            .map(|option| (option.label.clone(), option.eligible))
            .collect();
        let control = options
            .iter()
            .find(|option| option.label == self.label)
            .ok_or_else(|| DriverError("Fixture control missing".into()))?
            .id;
        // Intentionally return the requested ID even when native admission is false.
        Ok(Some(RecordedSectionChoice {
            control,
            intent: self.intent,
        }))
    }

    fn verify(&mut self, target: &RecordedTargetCapture) -> Result<(), DriverError> {
        assert_eq!(target.label(), self.label);
        assert_eq!(target.kind(), "button");
        self.visual_checks += 1;
        Ok(())
    }
}

#[test]
#[ignore = "explicit fictional two-page archive and isolated headless engine"]
fn archived_account_gate_is_a_distinct_manual_section() {
    use waypoint_applications::driver::BrowserDriver;
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0);
    assert_eq!(
        ready.entry_url,
        "https://frostbridge-collections.invalid/apply/interest.html"
    );
    let observed = (|| -> Result<Value, DriverError> {
        let form = driver.open(&ready.entry_url)?;
        let email = form
            .schema
            .fields
            .iter()
            .find(|field| field.selector == "#email")
            .ok_or_else(|| DriverError("Fixture contact control missing".into()))?;
        let entry = driver.rehearse_recorded_field_reviewed(
            &form,
            &email.selector,
            "avery@example.invalid",
            &[],
            |target| {
                assert_eq!(target.label(), email.label);
                assert_eq!(target.kind(), "text");
                Ok(())
            },
        )?;
        driver.verify_recorded_field(&entry)?;
        let mut reviewer = Reviewer {
            label: "Continue",
            intent: RecordedSectionIntent::Continue,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let next =
            driver.advance_recorded_section_planned(&form, &[], &[&entry], true, &mut reviewer)?;
        let (outcome, account, image, proof) = match next {
            RecordedSectionOutcome::Advanced {
                form,
                document_transition,
                ..
            } => (
                "advanced",
                form,
                driver.screenshot_base64()?,
                document_transition,
            ),
            RecordedSectionOutcome::ReviewRequired {
                reason: RecordedSectionStop::PageNeedsReview,
                form,
                image,
                document_transition,
                ..
            } => (
                "review_of_previous_section",
                form,
                image,
                document_transition,
            ),
            _ => return Err(DriverError("The account handoff was unavailable".into())),
        };
        let controls = account
            .schema
            .fields
            .iter()
            .map(|field| driver.recorded_control_identity(&account, &field.selector))
            .collect::<Result<Vec<_>, _>>()?;
        let unchanged = driver.inspect_current()? == account;
        let replay = driver.rehearsal_replay_report()?;
        let response = driver.cdp.call("Runtime.evaluate", json!({
            "expression":"Array.from(document.querySelectorAll('input')).every(input => input.value === '')",
            "returnByValue":true
        })).map_err(derr)?;
        crate::rehearsal_capture::write_new(
            &folder,
            "account-review.base64.private.txt",
            image.as_bytes(),
        )
        .map_err(DriverError)?;
        Ok(
            json!({"outcome":outcome,"url":driver.current_url()?,"source_entry":entry.observed_value(),
            "document_transition":proof,"barriers":account.independent_field_barriers(),
            "blocked":account.independent_field_entry_blocked(),"controls":controls,"current_unchanged":unchanged,
            "manual_inputs_empty":response.pointer("/result/value"),"navigation_checks":reviewer.visual_checks,
            "blocked_requests":replay["blocked"],"cached_non_read_replies":replay["cached_non_read_replies"],
            "unreplayed_transports":replay["unreplayed_transports"]}),
        )
    })();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "manual-handoff.native.private.json",
        &serde_json::to_vec_pretty(
            &json!({"closed":closed,"observed":observed.as_ref().map_err(ToString::to_string)}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(closed);
    let observed = observed.unwrap();
    assert_eq!(observed["outcome"], "advanced");
    assert_eq!(
        observed["url"],
        "https://frostbridge-collections.invalid/apply/account.html"
    );
    assert_eq!(observed["source_entry"], "avery@example.invalid");
    assert_eq!(observed["blocked"], true);
    assert_eq!(
        observed["barriers"],
        json!(["login required (page asks for a password)"])
    );
    assert_eq!(observed["controls"].as_array().unwrap().len(), 2);
    assert!(observed["controls"]
        .as_array()
        .unwrap()
        .iter()
        .all(|field| field["logical"]["document_url"] == observed["url"]));
    assert!(observed["document_transition"]["archive_body_sha256"].is_string());
    assert_eq!(observed["current_unchanged"], true);
    assert_eq!(observed["manual_inputs_empty"], true);
    assert_eq!(observed["navigation_checks"], 1);
    for key in [
        "blocked_requests",
        "cached_non_read_replies",
        "unreplayed_transports",
    ] {
        assert_eq!(observed[key], 0, "{key}");
    }
}

#[test]
#[ignore = "explicit contained engine; custom choice, fresh conditional form and scoped employment"]
fn planned_navigation_reaches_review_after_a_custom_choice_and_conditional_field() {
    qualify_conditional_career(
        "https://fictional.invalid/conditional-career",
        include_str!("../tests/fixtures/form-conditional-career.html"),
        ConditionalCareerChange::Added,
    );
}

#[test]
#[ignore = "explicit contained engine; conditional replacement, repeated employment and final review"]
fn planned_navigation_replaces_an_empty_optional_address_field() {
    qualify_conditional_career(
        "https://fictional.invalid/conditional-address",
        include_str!("../tests/fixtures/form-conditional-address.html"),
        ConditionalCareerChange::ReplacedOptional,
    );
}

#[test]
#[ignore = "explicit contained engine; refresh a dependent native choice and reach final review"]
fn planned_navigation_replans_on_dependent_city_options() {
    qualify_conditional_career(
        "https://fictional.invalid/dependent-city",
        include_str!("../tests/fixtures/form-dependent-city.html"),
        ConditionalCareerChange::RefreshedOptions,
    );
}

const ARCHIVED_CITY_FORM: &str =
    include_str!("../tests/fixtures/form-archived-dependent-city.html");
const ARCHIVED_CITY_URL: &str = "https://fictional.invalid/archived-dependent-city";
const ARCHIVED_CITY_ENDPOINT: &str = "https://fictional.invalid/catalog/cities?country=CA";
const ARCHIVED_CITY_JSON: &str = r#"[["Example City","example"],["Sample City","sample"]]"#;

fn archived_city_response_count(
    driver: &mut CdpDriver,
    embedded: bool,
) -> Result<u64, DriverError> {
    let encoded = serde_json::to_string(ARCHIVED_CITY_ENDPOINT).unwrap();
    let window = if embedded {
        "document.querySelector('iframe').contentWindow"
    } else {
        "window"
    };
    let expression = format!("{window}.performance.getEntriesByName({encoded}, 'resource').filter(entry => entry.initiatorType === 'fetch' && entry.responseStatus === 200).length");
    let observed = driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({"expression":expression,"returnByValue":true}),
        )
        .map_err(derr)?;
    observed
        .pointer("/result/value")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            DriverError("The fixture's native catalog request receipt is unavailable".into())
        })
}

#[test]
#[ignore = "explicit contained engine; wait for an archived dependent choice and verify final review"]
fn planned_navigation_replans_after_an_archived_city_list_loads() {
    qualify_conditional_career(
        ARCHIVED_CITY_URL,
        ARCHIVED_CITY_FORM,
        ConditionalCareerChange::ArchivedOptions,
    );
}

fn unmarked_catalog_fixture() -> String {
    ARCHIVED_CITY_FORM
        .replace("region.setAttribute('aria-busy', 'true');", "")
        .replace("status.hidden = false;", "")
}

#[test]
#[ignore = "explicit contained engine; await an archived list without an explicit loading marker"]
fn planned_navigation_replans_after_unmarked_archived_choice_load() {
    qualify_conditional_career(
        ARCHIVED_CITY_URL,
        &unmarked_catalog_fixture(),
        ConditionalCareerChange::ArchivedOptions,
    );
}

#[test]
#[ignore = "explicit contained engine; staggered, chained and auto-filled archived choices"]
fn archived_choices_wait_for_separate_catalog_updates() {
    qualify_archived_choice_readiness(false);
}

#[test]
#[ignore = "explicit contained engine; formerly selectable options can become stale"]
fn archived_choices_wait_when_previous_options_remain_selectable() {
    qualify_archived_choice_readiness(true);
}

#[test]
#[ignore = "explicit isolated archive with native change and blur handlers"]
fn recorded_text_finishes_editing_before_readback() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/end-editing";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <form>
        <label for="contact">Τηλέφωνο</label><input id="contact" type="tel" required>
        <label for="other">Other</label><input id="other">
        <button id="review" type="button" disabled>Review</button></form>
        <script>
        let changes=0, blurs=0, clicks=0;
        const field=document.querySelector('#contact');
        const button=document.querySelector('#review');
        button.onclick=()=>clicks++;
        field.onchange=()=>changes++;
        field.onblur=()=>{
            blurs++;
            switch(field.value.slice(-1)) {
                case '1': field.value='+30 210 555 0101'; button.disabled=false; break;
                case '2': field.value='+30 210 555 0109'; break;
                case '3': field.setCustomValidity('invalid'); break;
                case '4': document.querySelector('#other').focus(); break;
                case '5': field.replaceWith(field.cloneNode(true)); break;
            }
        };
        </script>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("end-editing"),
        url,
        html,
        None,
        None,
    );
    let form = driver.open(url).unwrap();
    for suffix in 1..=5 {
        let value = format!("+30210555010{suffix}");
        let outcome =
            driver.rehearse_recorded_field_progressive(&form, "#contact", &value, &[], |_| Ok(()));
        if suffix == 1 {
            let capture = outcome.unwrap();
            assert_eq!(capture.observed_value(), "+30 210 555 0101");
            assert_eq!(
                capture.value_comparison(),
                "international_telephone_presentation"
            );
            driver.verify_recorded_field(&capture).unwrap();
        } else {
            assert!(outcome.is_err(), "unexpected acceptance for case {suffix}");
        }
        let result = driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({
                    "expression": "[changes, blurs, clicks, button.disabled]", "returnByValue":true
                }),
            )
            .unwrap();
        assert_eq!(
            result["result"]["value"],
            json!([suffix, suffix, 0, suffix != 1])
        );
        if suffix < 5 {
            let reset = driver.cdp.call("Runtime.evaluate", json!({
                "expression": "button.disabled=true; field.setCustomValidity(''); field.value='';"
            })).unwrap();
            assert!(reset.get("exceptionDetails").is_none());
        }
    }
    let replay = driver.rehearsal_replay_report().unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated archive with asynchronous native validation"]
fn recorded_text_waits_for_the_same_unchanged_control_to_become_valid() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/contact-check";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <form><label for="contact">Διεύθυνση</label>
        <input id="contact" required><input id="other"></form>
        <script>
        let writes = 0;
        const field = document.getElementById('contact');
        const other = document.getElementById('other');
        field.addEventListener('input', () => {
            if (!field.value.endsWith('!')) return;
            writes++;
            field.setCustomValidity('Private validation detail');
            if (field.value === 'never!') return;
            setTimeout(() => {
                if (field.value === 'rewrite!') field.value = 'changed';
                if (field.value === 'blur!') other.focus();
                if (field.value === 'aria!') field.setAttribute('aria-invalid', 'true');
                if (field.value === 'replace!') field.replaceWith(field.cloneNode(true));
                field.setCustomValidity('');
            }, 240);
        });
        </script>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("pending-validation"),
        url,
        html,
        None,
        None,
    );
    driver.open(url).unwrap();
    let fill = |driver: &mut CdpDriver, value: &str| {
        driver.fill("#contact", &PacketValue::Text(value.into()))
    };
    fill(&mut driver, "έγκυρο!").unwrap();
    driver.verify_text_value("#contact", "έγκυρο!").unwrap();
    let error = fill(&mut driver, "never!").unwrap_err().to_string();
    assert!(error.contains("custom validation error"));
    assert!(!error.contains("Private validation detail"));
    for value in ["rewrite!", "blur!", "aria!", "replace!"] {
        let reset = driver.cdp.call("Runtime.evaluate", json!({
            "expression": "field.removeAttribute('aria-invalid'); field.setCustomValidity(''); field.value = '';"
        })).unwrap();
        assert!(reset.get("exceptionDetails").is_none());
        assert!(fill(&mut driver, value).is_err(), "{value}");
    }
    let result = driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({
                "expression":"[writes, other.value, field.isConnected]", "returnByValue":true
            }),
        )
        .unwrap();
    assert_eq!(result["result"]["value"], json!([6, "", false]));
    let replay = driver.rehearsal_replay_report().unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

fn evaluate(driver: &mut CdpDriver, expression: &str) -> Value {
    let result = driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({"expression":expression, "returnByValue":true}),
        )
        .unwrap();
    assert!(result.get("exceptionDetails").is_none(), "{result}");
    result["result"]["value"].clone()
}

#[test]
#[ignore = "explicit isolated engine with changing fictional option codes"]
fn reviewed_select_rejects_stale_codes_before_dispatch_and_after_readback() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/choice-codes";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <form><label for="region">Περιφέρεια</label>
        <select id="region" required><option disabled selected value="">Επιλογή</option>
        <option value="A">Αττική</option><option value="B">Κρήτη</option></select></form>
        <script>
        const menu = document.getElementById('region');
        const original = menu.innerHTML;
        let writes = 0;
        menu.addEventListener('input', () => writes++);
        menu.addEventListener('change', () => writes++);
        </script>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("choice-codes"),
        url,
        html,
        None,
        None,
    );
    let form = driver.open(url).unwrap();
    let selector = "#region";
    let label = "Κρήτη";
    let reviewed = driver
        .select_option(selector, label, ChoiceAction::Preview)
        .unwrap()
        .unwrap();
    assert_eq!((reviewed.index, reviewed.value.as_str()), (2, "B"));
    for (mutation, retained) in [
        ("menu.options[2].value = 'C'", ""),
        ("menu.options[2].text = 'Άλλη'", ""),
        ("menu.options[1].text = 'Κρήτη'", ""),
        ("menu.options[1].value = 'B'", ""),
        ("menu.options[2].remove()", ""),
        ("menu.options[2].disabled = true", ""),
        ("menu.insertBefore(menu.options[2], menu.options[1])", ""),
        ("menu.value = 'A'", "A"),
    ] {
        evaluate(
            &mut driver,
            &format!("menu.innerHTML = original; {mutation}; true"),
        );
        assert!(
            driver
                .select_option(selector, label, ChoiceAction::Apply(Some(&reviewed)))
                .is_err(),
            "accepted stale choice after {mutation}"
        );
        assert_eq!(
            evaluate(&mut driver, "[writes,menu.value]"),
            json!([0, retained])
        );
    }
    evaluate(&mut driver, "menu.innerHTML = original");
    let entered = driver
        .rehearse_recorded_field_progressive(&form, selector, label, &[], |_| Ok(()))
        .unwrap();
    assert_eq!(entered.selected_option(), Some(&reviewed));
    driver.verify_recorded_field(&entered).unwrap();
    assert_eq!(
        evaluate(&mut driver, "[writes,menu.value]"),
        json!([2, "B"])
    );
    evaluate(&mut driver, "menu.options[2].value = 'C'");
    assert!(driver.verify_recorded_field(&entered).is_err());
    let replay = driver.rehearsal_replay_report().unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "isolated fictional page with hidden and changing native dropdown choices"]
fn native_choices_require_an_available_option_at_every_stage() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/changing-choices";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <style>.unavailable { display:none }</style>
        <form><label for="region">Περιφέρεια</label>
        <select id="region" required><option disabled hidden selected value="">Επιλογή</option>
        <optgroup label="Regions"><option value="A">Αττική</option>
        <option value="B">Κρήτη</option></optgroup></select>
        <label for="languages">Languages</label>
        <select id="languages" multiple><option value="en">English</option>
        <optgroup label="Local"><option value="el">Ελληνικά</option></optgroup></select></form>
        <script>
        const region = document.querySelector('#region'), languages = document.querySelector('#languages');
        const original = [region.innerHTML, languages.innerHTML];
        let writes = 0;
        for (const menu of [region, languages]) {
            menu.addEventListener('input', () => writes++);
            menu.addEventListener('change', () => writes++);
        }
        </script>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("changing-choices"),
        url,
        html,
        None,
        None,
    );
    let form = driver.open(url).unwrap();
    let label = "Κρήτη";
    let labels = vec!["English".to_owned(), "Ελληνικά".to_owned()];
    let reviewed = driver
        .select_option("#region", label, ChoiceAction::Preview)
        .unwrap()
        .unwrap();
    let reset = "region.innerHTML = original[0]; languages.innerHTML = original[1]; writes = 0;";
    for mutation in [
        "option.hidden = true",
        "option.setAttribute('aria-hidden', 'TRUE')",
        "option.parentElement.inert = true",
        "option.parentElement.hidden = true",
        "option.parentElement.setAttribute('aria-hidden', 'true')",
        "option.classList.add('unavailable')",
        "option.parentElement.style.visibility = 'hidden'",
        "option.style.opacity = '0'",
    ] {
        evaluate(&mut driver, &format!(
            "{reset} for (const option of [region.options[2], languages.options[1]]) {{ {mutation}; }} true"
        ));
        assert!(
            driver
                .select_option("#region", label, ChoiceAction::Preview)
                .is_err(),
            "{mutation}"
        );
        assert!(
            driver
                .select_option("#region", label, ChoiceAction::Apply(Some(&reviewed)))
                .is_err(),
            "{mutation}"
        );
        assert!(
            driver.select_options("#languages", &labels, true).is_err(),
            "{mutation}"
        );
        assert_eq!(
            evaluate(
                &mut driver,
                "[writes,region.value,languages.selectedOptions.length]"
            ),
            json!([0, "", 0]),
            "{mutation}"
        );
    }
    evaluate(&mut driver, reset);
    // A hidden alias with the same submission code must not shadow the visible choice.
    evaluate(
        &mut driver,
        "region.options[1].hidden = true; region.options[1].value = 'B'; true",
    );
    assert!(driver
        .select_option("#region", label, ChoiceAction::Apply(Some(&reviewed)))
        .is_err());
    assert!(driver
        .select_options("#languages", &["English".into(), "english".into()], true)
        .is_err());
    assert_eq!(evaluate(&mut driver, "writes"), json!(0));
    evaluate(&mut driver, reset);
    // The label in the DOM can change before the new choices become usable.
    let choices = driver.recorded_choice_state(&form, "#languages");
    evaluate(
        &mut driver,
        "region.options[1].text = 'Changed'; region.querySelector('optgroup').className = 'unavailable'; true",
    );
    let after = driver.inspect_current().unwrap();
    let pending = driver
        .recorded_required_choice_progress(&form, &after, &choices)
        .unwrap();
    assert!(pending.awaiting_refresh && !pending.refreshed);
    evaluate(
        &mut driver,
        "region.querySelector('optgroup').className = ''; true",
    );
    let ready = driver
        .recorded_required_choice_progress(&form, &after, &choices)
        .unwrap();
    assert!(ready.refreshed && !ready.awaiting_refresh);
    assert_eq!(evaluate(&mut driver, "writes"), json!(0));
    evaluate(&mut driver, reset);
    let entry = driver
        .rehearse_recorded_field_progressive(&form, "#region", label, &[], |_| Ok(()))
        .unwrap();
    driver.verify_recorded_field(&entry).unwrap();
    driver.select_options("#languages", &labels, true).unwrap();
    driver.select_options("#languages", &labels, false).unwrap();
    assert_eq!(
        evaluate(
            &mut driver,
            "[writes,region.value,languages.selectedOptions.length]"
        ),
        json!([4, "B", 2])
    );
    evaluate(
        &mut driver,
        "region.options[2].hidden = true; languages.options[1].parentElement.inert = true;",
    );
    assert!(driver.verify_recorded_field(&entry).is_err());
    assert!(driver.select_options("#languages", &labels, false).is_err());
    // A site may retire a choice synchronously in its own change handler.
    evaluate(
        &mut driver,
        &format!("{reset} region.onchange = () => {{region.options[2].hidden = true}}; true"),
    );
    assert!(driver
        .select_option("#region", label, ChoiceAction::Apply(Some(&reviewed)))
        .is_err());
    assert_eq!(evaluate(&mut driver, "writes"), json!(2));
    let replay = driver.rehearsal_replay_report().unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated headless engine with a fictional remounted catalog"]
fn archived_choices_replan_after_an_empty_required_dropdown_is_remounted() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/remounted-city";
    let page = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<h1>Residence</h1><form>
<label for="country">Country of residence</label>
<select id="country" required><option value="">Choose your country</option><option value="ca">Canada</option></select>
<label for="city" id="city-label">City of residence</label>
<select id="city" required><option value="">Choose your city</option><option value="old">Old City</option></select>
</form><script>
document.getElementById('country').addEventListener('change', async () => {
    const response = await fetch('/catalog/cities?country=CA');
    const entries = await response.json();
    const previous = document.getElementById('city');
    const replacement = previous.cloneNode(false);
    replacement.append(previous.options[0].cloneNode(true));
    for (const [label, value] of entries) replacement.add(new Option(label, value));
    CHANGE
    previous.replaceWith(replacement);
});
</script>"#;
    for (case, change) in [
        ("empty", ""),
        ("filled", "replacement.selectedIndex = 1;"),
        (
            "relabelled",
            "document.getElementById('city-label').textContent = 'City of birth';",
        ),
    ] {
        let html = page.replace("CHANGE", change);
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(case),
            url,
            &html,
            Some((ARCHIVED_CITY_ENDPOINT, ARCHIVED_CITY_JSON)),
            None,
        );
        let before = driver.open(url).unwrap();
        driver.load_wait = Duration::from_secs(3);
        let before_choice = driver.recorded_choice_state(&before, "#country");
        let stale_backend = driver.recorded_field_backend("#city").unwrap();
        let entered =
            driver.rehearse_recorded_field_progressive(&before, "#country", "Canada", &[], |_| {
                Ok(())
            });
        assert_eq!(archived_city_response_count(&mut driver, false).unwrap(), 1);
        assert_ne!(
            driver.recorded_field_backend("#city").unwrap(),
            stale_backend
        );
        if case == "empty" {
            let entered = entered.unwrap();
            let after = entered.continuation().expect("Fresh catalog plan");
            let mixed = driver
                .recorded_required_choice_progress(&before, &before, &before_choice)
                .unwrap();
            assert!(mixed.awaiting_replacement_readback);
            assert!(!mixed.refreshed);
            let fresh = driver
                .recorded_required_choice_progress(&before, after, &before_choice)
                .unwrap();
            assert!(fresh.refreshed);
            assert!(!fresh.awaiting_replacement_readback);
            driver.verify_recorded_field(&entered).unwrap();
            assert!(driver
                .rehearse_recorded_field_progressive(
                    &before,
                    "#city",
                    "Old City",
                    &[&entered],
                    |_| Ok(()),
                )
                .is_err());
            let city = driver
                .rehearse_recorded_field_progressive(
                    after,
                    "#city",
                    "Example City",
                    &[&entered],
                    |_| Ok(()),
                )
                .unwrap();
            driver.verify_recorded_field(&city).unwrap();
        } else {
            let error = match entered {
                Ok(_) => panic!("An incompatible remount advanced: {case}"),
                Err(error) => error,
            };
            let reason = if case == "filled" {
                "catalog loading"
            } else {
                "load deadline"
            };
            assert!(error.0.contains(reason), "{case}: {error}");
        }
        let replay = driver.rehearsal_replay_report().unwrap();
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["cached_non_read_replies"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "explicit isolated headless engine with an archived fictional form"]
fn archived_review_reuse_requires_the_same_document_and_question() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/reviewed-contact";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<form>
  <label for="keep">Contact preference</label><input id="keep" type="text">
  <label for="prompt">Optional detail</label><select id="prompt"><option value="">Choose only if requested</option><option value="a">A</option></select>
  <label for="catalog">Destination preference</label><select id="catalog"><option value="">Choose a destination</option><option value="a">A</option></select>
  <label for="replaced">Notification preference</label><input id="replaced" type="text">
</form>"#;
    for (case, host) in [
        ("top", None),
        ("inline", Some("https://fictional.invalid/review-shell")),
    ] {
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(case),
            url,
            html,
            None,
            host,
        );
        let before = driver.open(host.unwrap_or(url)).unwrap();
        assert_eq!(before.schema.fields.len(), 4);
        let all: HashSet<_> = before
            .schema
            .fields
            .iter()
            .map(|field| field.selector.clone())
            .collect();
        let keep: HashSet<_> = all
            .iter()
            .filter(|selector| selector.ends_with("#keep"))
            .cloned()
            .collect();
        assert_eq!(keep.len(), 1);
        let document = driver.recorded_view_document(&before).unwrap();
        let mut binding = driver
            .bind_recorded_review(&before, document, &all, None)
            .unwrap();
        assert_eq!(driver.retain_recorded_review(&mut binding, &before), all);

        let changed = driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({"expression":r#"(() => {
                    const doc = document.querySelector('iframe')?.contentDocument || document;
                    doc.querySelector('#prompt').options[0].text = 'Choose at any time';
                    doc.querySelector('#catalog').options[1].text = 'B';
                    const previous = doc.querySelector('#replaced');
                    previous.replaceWith(previous.cloneNode());
                    return true;
                })()"#, "returnByValue":true}),
            )
            .unwrap();
        assert_eq!(changed["result"]["value"], true);
        let after = driver.inspect_current().unwrap();
        assert_eq!(driver.retain_recorded_review(&mut binding, &after), keep);

        let reloaded = driver.open(host.unwrap_or(url)).unwrap();
        assert!(driver
            .retain_recorded_review(&mut binding, &reloaded)
            .is_empty());
        let replay = driver.rehearsal_replay_report().unwrap();
        assert_eq!(replay["cached_non_read_replies"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "explicit isolated archive with reassigned fictional questions"]
fn recorded_answers_require_the_original_native_question() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/assigned-contact";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <form id="first"></form><form id="second"></form>
        <fieldset id="primary"><legend>Contact</legend>
        <label for="contact">Full name</label>
        <input id="contact" name="applicant" form="first" required>
        </fieldset>
        <fieldset id="alternate"><legend>Contact</legend>
        <label for="other">City</label><input id="other" form="second">
        </fieldset>"#;
    for (case, host) in [
        ("top", None),
        ("inline", Some("https://fictional.invalid/contact-shell")),
    ] {
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(format!("question-{case}")),
            url,
            html,
            None,
            host,
        );
        let form = driver.open(host.unwrap_or(url)).unwrap();
        assert_eq!(form.schema.fields.len(), 2, "{:?}", form.walls);
        let selector = &form
            .schema
            .fields
            .iter()
            .find(|f| f.selector.ends_with("#contact"))
            .unwrap()
            .selector;
        let capture = driver
            .rehearse_recorded_field_progressive(&form, selector, "Jordan Sample", &[], |_| Ok(()))
            .unwrap();
        let all: HashSet<_> = form
            .schema
            .fields
            .iter()
            .map(|f| f.selector.clone())
            .collect();
        let other: HashSet<_> = all.iter().filter(|s| *s != selector).cloned().collect();
        let mutate = |driver: &mut CdpDriver, code: &str| {
            assert_eq!(
                evaluate(
                    driver,
                    &format!(
                        r#"(() => {{
                const doc = document.querySelector('iframe')?.contentDocument || document;
                const field = doc.querySelector('#contact');
                {code}
                return field.isConnected && field.value === 'Jordan Sample';
            }})()"#
                    )
                ),
                true
            );
        };
        mutate(
            &mut driver,
            "doc.body.prepend(doc.createElement('form')); field.before(doc.createElement('span'));",
        );
        driver.verify_recorded_field(&capture).unwrap();
        // Moving the input between identically titled groups keeps the same
        // form, name, native node, value and displayed question.
        let document = driver.recorded_view_document(&form).unwrap();
        let mut binding = driver
            .bind_recorded_review(&form, document, &all, None)
            .unwrap();
        mutate(
            &mut driver,
            "doc.querySelector('#alternate').append(field);",
        );
        let moved = driver.inspect_current().unwrap();
        let question = |view: &LiveForm| {
            view.schema
                .fields
                .iter()
                .find(|f| f.selector == *selector)
                .unwrap()
                .clone()
        };
        assert_eq!(question(&form).label, question(&moved).label);
        assert_ne!(
            question(&form).context.sections,
            question(&moved).context.sections
        );
        assert!(driver.verify_recorded_field(&capture).is_err());
        assert_eq!(driver.retain_recorded_review(&mut binding, &moved), other);
        mutate(&mut driver, "doc.querySelector('#primary').append(field);");
        driver.verify_recorded_field(&capture).unwrap();
        for (change, undo) in [
            (
                "field.setAttribute('form', 'second');",
                "field.setAttribute('form', 'first');",
            ),
            ("field.name = 'reference';", "field.name = 'applicant';"),
            (
                "field.removeAttribute('form');",
                "field.setAttribute('form', 'first');",
            ),
            ("field.form.replaceWith(field.form.cloneNode());", ""),
        ] {
            let document = driver.recorded_view_document(&form).unwrap();
            let mut binding = driver
                .bind_recorded_review(&form, document, &all, None)
                .unwrap();
            assert_eq!(driver.retain_recorded_review(&mut binding, &form), all);
            mutate(&mut driver, change);
            let current = driver.inspect_current().unwrap();
            assert_eq!(current.schema, form.schema);
            assert_ne!(current, form, "{case} stale plan accepted {change}");
            assert!(
                driver.verify_recorded_field(&capture).is_err(),
                "{case} accepted {change}"
            );
            assert!(driver.verify_recorded_field_observation(&capture).is_err());
            assert_eq!(
                driver.retain_recorded_review(&mut binding, &current),
                other,
                "{case} {change}"
            );
            if !undo.is_empty() {
                mutate(&mut driver, undo);
                driver.verify_recorded_field(&capture).unwrap();
            }
        }
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["cached_non_read_replies"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

fn qualify_archived_choice_readiness(previous_options: bool) {
    let (config, root, python) = crate::capture_session::qualification::qualification_config();
    let folder = root.join(if previous_options {
        "previous-selectable-catalogs"
    } else {
        "pending-empty-catalogs"
    });
    std::fs::create_dir(&folder).unwrap();
    let url = "https://fictional.invalid/archived-staggered-choices";
    let page = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<h1>Candidate address</h1>
<form>
  <label for="country">Country</label><select id="country" required><option value="">Choose a country</option><option value="ca">Canada</option></select>
  <label for="city">City</label><select id="city" required><option value="">Choose a city</option>PREVIOUS_CITY</select>
  <label for="district">District</label><select id="district" required><option value="">Choose a district</option>PREVIOUS_DISTRICT</select>
  <label for="channel">Contact channel</label><select id="channel" required><option value="">Choose a channel</option><option value="email">Email</option></select>
</form>
<script>
const city = document.getElementById('city'), district = document.getElementById('district');
const loadDistrict = () => { district.options.length = 1; district.add(new Option('North Ridge', 'north')); };
document.getElementById('country').addEventListener('change', async () => {
  const response = await fetch('/catalog/cities?country=CA');
  const entries = await response.json();
  await new Promise(resolve => setTimeout(resolve, 250));
  city.options.length = 1;
  for (const [label, value] of entries) city.add(new Option(label, value));
  LOAD_DISTRICT
});
</script>"#;
    let cases = if previous_options {
        vec![
            ("staggered", "setTimeout(loadDistrict, 1800);", None),
            (
                "auto-filled",
                "setTimeout(() => { district.value = 'legacy'; }, 1800);",
                None,
            ),
        ]
    } else {
        vec![
            ("staggered", "setTimeout(loadDistrict, 1800);", None),
            (
                "embedded",
                "setTimeout(loadDistrict, 1800);",
                Some("https://fictional.invalid/application-shell"),
            ),
            (
                "chained",
                "city.addEventListener('change', loadDistrict, {once:true});",
                None,
            ),
            (
                "auto-filled",
                "setTimeout(() => { loadDistrict(); district.value = 'north'; }, 1800);",
                None,
            ),
        ]
    };
    let mut reports = Vec::new();
    for (case, district_script, host) in cases {
        let (previous_city, previous_district) = if previous_options {
            (
                r#"<option value="legacy-city">Old City</option>"#,
                r#"<option value="legacy">Legacy District</option>"#,
            )
        } else {
            ("", "")
        };
        let html = page
            .replace("LOAD_DISTRICT", district_script)
            .replace("PREVIOUS_CITY", previous_city)
            .replace("PREVIOUS_DISTRICT", previous_district);
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(case),
            url,
            &html,
            Some((ARCHIVED_CITY_ENDPOINT, ARCHIVED_CITY_JSON)),
            host,
        );
        let result = (|| -> Result<Value, DriverError> {
            let before = driver.open(host.unwrap_or(url))?;
            driver.load_wait = Duration::from_secs(4);
            let selector = |id: &str| {
                before
                    .schema
                    .fields
                    .iter()
                    .find(|field| {
                        field.selector == id || field.selector.ends_with(&format!(":{id}"))
                    })
                    .map(|field| field.selector.as_str())
                    .ok_or_else(|| DriverError(format!("Expected fixture control {id} is missing")))
            };
            let country = selector("#country")?;
            let city = selector("#city")?;
            let district = selector("#district")?;
            let channel = selector("#channel")?;
            let options = |form: &LiveForm, selector: &str, expected: &str| {
                form.schema.fields.iter().any(|field| {
                    field.selector == selector
                        && matches!(&field.field_type, FormFieldType::Select { options }
                        if options.iter().any(|option| option == expected))
                })
            };
            if previous_options
                && (!options(&before, city, "Old City")
                    || !options(&before, district, "Legacy District"))
            {
                return Err(DriverError(
                    "The previous catalogs were not present at entry".into(),
                ));
            }
            let entered =
                driver.rehearse_recorded_field_progressive(&before, country, "Canada", &[], |_| {
                    Ok(())
                });
            let catalog_responses = archived_city_response_count(&mut driver, host.is_some())?;
            let replay = driver.rehearsal_replay_report()?;
            let tree = driver
                .cdp
                .call("Page.getFrameTree", json!({}))
                .map_err(derr)?;
            let frame = if host.is_some() {
                &tree["frameTree"]["childFrames"][0]["frame"]["id"]
            } else {
                &tree["frameTree"]["frame"]["id"]
            };
            let bound = frame.is_string()
                && replay["archive_read_responses"]
                    .as_array()
                    .is_some_and(|receipts| {
                        let url = waypoint_domain::sha256_hex(ARCHIVED_CITY_ENDPOINT.as_bytes());
                        let body = waypoint_domain::sha256_hex(ARCHIVED_CITY_JSON.as_bytes());
                        receipts
                            .iter()
                            .filter(|reply| {
                                &reply["frame"] == frame
                                    && reply["url_sha256"] == url
                                    && reply["body_sha256"] == body
                                    && reply["status"] == 200
                                    && reply["bodyless_get"] == true
                                    && reply["acknowledged"] == true
                            })
                            .count()
                            == 1
                    });
            if catalog_responses != 1
                || !bound
                || replay["blocked"] != 0
                || replay["cached_non_read_replies"] != 0
                || replay["external_delivery"] != "not_performed_by_replay"
            {
                return Err(DriverError(
                    "The saved catalog request was not independently verified".into(),
                ));
            }
            if case == "auto-filled" {
                let selected = if previous_options {
                    "Legacy District"
                } else {
                    "North Ridge"
                };
                let refusal = entered.err().ok_or_else(|| DriverError(
                    "The choice can advance while a required dropdown is being populated automatically".into()
                ))?;
                if !refusal.0.contains("catalog loading")
                    || driver
                        .verify_choice(&BrowserCommand::SelectOption {
                            selector: district.into(),
                            label: selected.into(),
                        })
                        .is_err()
                {
                    return Err(DriverError(format!("The automatic selection or its refusal did not match the fixture: {refusal}")));
                }
                return Ok(
                    json!({"stopped":true,"reason":refusal.to_string(),"catalog_responses":catalog_responses,"archive_read_receipt_bound":bound}),
                );
            }
            let entered = entered?;
            let after = entered.continuation().ok_or_else(|| {
                DriverError("A changed city catalog did not yield a fresh plan".into())
            })?;
            driver.verify_recorded_field_observation(&entered)?;
            if !options(after, city, "Example City") || !options(after, channel, "Email") {
                return Err(DriverError(
                    "The changed or independent catalog was lost".into(),
                ));
            }
            let district_ready = options(after, district, "North Ridge");
            if district_ready != (case != "chained") {
                return Err(DriverError(
                    "The fresh plan did not match the district catalog's expected readiness".into(),
                ));
            }
            if previous_options
                && (options(after, city, "Old City") || options(after, district, "Legacy District"))
            {
                return Err(DriverError(
                    "The fresh plan still contains previous location options".into(),
                ));
            }
            if case == "chained" {
                let entered_city = driver.rehearse_recorded_field_progressive(
                    after,
                    city,
                    "Example City",
                    &[&entered],
                    |_| Ok(()),
                )?;
                if !entered_city
                    .continuation()
                    .is_some_and(|next| options(next, district, "North Ridge"))
                {
                    return Err(DriverError(
                        "The subsequent selection did not refresh the chained catalog".into(),
                    ));
                }
            }
            Ok(
                json!({"district_ready":district_ready,"catalog_responses":catalog_responses,"archive_read_receipt_bound":bound,"chained_completed":case=="chained"}),
            )
        })();
        let closed = driver.execute(&BrowserCommand::Close).is_ok();
        reports.push(
            json!({"case":case,"result":result.map_err(|error|error.to_string()),"closed":closed}),
        );
    }
    crate::rehearsal_capture::write_new(
        &folder,
        "staggered-choice-cases.private.json",
        &serde_json::to_vec_pretty(&reports).unwrap(),
    )
    .unwrap();
    assert!(reports
        .iter()
        .all(|report| report["closed"] == true && report["result"].get("Ok").is_some()));
}

#[test]
#[ignore = "explicit contained engine; archived choice loading must stop for missing responses and timeouts"]
fn archived_choice_loading_refuses_missing_response_and_unfinished_update() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let mut reports = Vec::new();
    for (name, url, serve_response, expected_error) in [
        (
            "missing",
            ARCHIVED_CITY_URL,
            false,
            "no approved archived response",
        ),
        (
            "pending",
            "https://fictional.invalid/archived-dependent-city?hold=1",
            true,
            "still loading after the browser's load deadline",
        ),
        (
            "unmarked_pending",
            "https://fictional.invalid/archived-dependent-city?hold=1",
            true,
            "dependent choices have not refreshed",
        ),
    ] {
        let unmarked;
        let html = if name == "unmarked_pending" {
            unmarked = unmarked_catalog_fixture();
            &unmarked
        } else {
            ARCHIVED_CITY_FORM
        };
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(name),
            url,
            html,
            serve_response.then_some((ARCHIVED_CITY_ENDPOINT, ARCHIVED_CITY_JSON)),
            None,
        );
        let result = (|| -> Result<Value, DriverError> {
            let before = driver.open(url)?;
            let replay_before = driver.rehearsal_replay_report()?;
            // The pending fixture leaves its marker set even after receiving the body.
            driver.load_wait = Duration::from_secs(1);
            let mut reviewed = false;
            let entry = driver.rehearse_recorded_field_progressive(
                &before,
                "#country",
                "Canada",
                &[],
                |_| {
                    reviewed = true;
                    Ok(())
                },
            );
            let Err(error) = entry else {
                return Err(DriverError(
                    "A choice received continuation proof while still loading".into(),
                ));
            };
            let replay_after = driver.rehearsal_replay_report()?;
            let selected = driver
                .verify_choice(&BrowserCommand::SelectOption {
                    selector: "#country".into(),
                    label: "Canada".into(),
                })
                .is_ok();
            if !reviewed || !selected || !error.0.contains(expected_error) {
                return Err(DriverError(format!(
                    "The expected archived choice review was not observed: {error}"
                )));
            }
            let new_blocked = replay_after["blocked"]
                .as_u64()
                .zip(replay_before["blocked"].as_u64())
                .and_then(|(after, before)| after.checked_sub(before));
            let new_served = replay_after["served"]
                .as_u64()
                .zip(replay_before["served"].as_u64())
                .and_then(|(after, before)| after.checked_sub(before));
            let catalog_responses = archived_city_response_count(&mut driver, false)?;
            if new_blocked != Some(u64::from(!serve_response))
                || catalog_responses != u64::from(serve_response)
                || replay_after["cached_non_read_replies"] != 0
                || replay_after["external_delivery"] != "not_performed_by_replay"
            {
                return Err(DriverError(
                    "The archived response accounting differed from the fixture".into(),
                ));
            }
            Ok(
                json!({"reason":error.to_string(),"blocked_requests":new_blocked,"served_responses":new_served,"catalog_responses":catalog_responses}),
            )
        })();
        let closed = driver.execute(&BrowserCommand::Close).is_ok();
        reports.push(
            json!({"case":name,"result":result.map_err(|error|error.to_string()),"closed":closed}),
        );
    }
    crate::rehearsal_capture::write_new(
        &folder,
        "archived-loading-cases.private.json",
        &serde_json::to_vec_pretty(&reports).unwrap(),
    )
    .unwrap();
    assert_eq!(reports.len(), 3);
    assert!(reports
        .iter()
        .all(|report| report["closed"] == true && report["result"].get("Ok").is_some()));
}

#[derive(Clone, Copy)]
enum ConditionalCareerChange {
    Added,
    ReplacedOptional,
    RefreshedOptions,
    ArchivedOptions,
}

fn launch_conditional_archive(
    mut config: rehearsal::RehearsalConfig,
    python: &Path,
    root: &Path,
    url: &str,
    html: &str,
    archived_response: Option<(&str, &str)>,
    host: Option<&str>,
) -> CdpDriver {
    let mut builder =
        crate::rehearsal_capture::SnapshotBuilder::start(root, host.unwrap_or(url)).unwrap();
    let mut add = |source: &str, content_type: &str, body: &str| {
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(source, response).unwrap();
    };
    if let Some(host) = host {
        add(
            host,
            "text/html; charset=utf-8",
            &format!(
                r#"<!doctype html><link rel=icon href=data:,><iframe title="Address details" width=930 height=620 src="{url}"></iframe>"#
            ),
        );
    }
    add(url, "text/html; charset=utf-8", html);
    if let Some((endpoint, body)) = archived_response {
        add(endpoint, "application/json", body);
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    config.seconds = config.seconds.max(120);
    let (driver, ready) = CdpDriver::launch_rehearsal(python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0);
    driver
}

const DETACHED_OFFICE_FORM: &str =
    include_str!("../tests/fixtures/form-detached-office-choices.html");
const DETACHED_OFFICE_URL: &str = "https://fictional-office.invalid/application";

const LAZY_RESIDENCE_FORM: &str =
    include_str!("../tests/fixtures/form-lazy-residence-choices.html");
const RESIDENCE_URL: &str = "https://survey-placement.invalid/apply.html";
const RESIDENCE_CHOICES_URL: &str = "https://survey-placement.invalid/residence-countries.json";
const RESIDENCE_CHOICES: &str = include_str!("../tests/fixtures/form-lazy-residence-choices.json");

#[test]
#[ignore = "explicit isolated archive with choices loaded after opening"]
fn recorded_late_dropdown_reaches_verified_review() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("late-residence"),
        RESIDENCE_URL,
        LAZY_RESIDENCE_FORM,
        Some((RESIDENCE_CHOICES_URL, RESIDENCE_CHOICES)),
        None,
    );
    let result = (|| -> Result<Value, DriverError> {
        let before = driver.open(RESIDENCE_URL)?;
        assert!(before.walls.is_empty(), "{:?}", before.walls);
        let [field] = before.schema.fields.as_slice() else {
            panic!("Expected a single deferred choice");
        };
        assert_eq!(field.field_type, FormFieldType::Select { options: vec![] });
        assert_eq!(&field.label, "Postal address — Residence country");
        let selector = &field.selector;
        let before_clicks = driver
            .trace
            .iter()
            .filter(|event| event.starts_with("clicked "))
            .count();
        assert!(driver
            .inspect_recorded_dropdown_options(&before, selector, &[], |_| {
                Err(DriverError("Fictional visual refusal".into()))
            })
            .is_err());
        assert_eq!(driver.inspect_current()?, before);
        assert_eq!(
            driver
                .trace
                .iter()
                .filter(|event| event.starts_with("clicked "))
                .count(),
            before_clicks
        );
        let inspected = driver
            .inspect_recorded_dropdown_options(&before, selector, &[], |target| {
                assert_eq!(target.kind(), "select");
                assert_eq!(target.label(), "Postal address — Residence country");
                assert!(!target.image().is_empty());
                assert!(target.control().is_some());
                Ok(())
            })?
            .expect("The dropdown must expose its choices");
        assert!(!inspected.open);
        let form = inspected.form;
        assert_eq!(
            form.schema.fields[0].field_type,
            FormFieldType::Select {
                options: vec!["Norway".into(), "Canada".into(), "Portugal".into()]
            },
        );
        assert!(driver
            .recorded_combobox_at(selector)?
            .unwrap()
            .selected()
            .is_none());
        let choice =
            driver
                .rehearse_recorded_field_progressive(&form, selector, "Canada", &[], |_| Ok(()))?;
        let selection = choice.selected_option().expect("Native backing value");
        assert_eq!(
            (&*selection.label, &*selection.value, selection.index),
            ("Canada", "CAD", 1)
        );
        driver.verify_recorded_field(&choice)?;
        let mut reviewer = Reviewer {
            label: "Review application",
            intent: RecordedSectionIntent::Review,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            form,
            summary: Some(summary),
            image,
            ..
        } = driver.advance_recorded_section_planned(&form, &[], &[&choice], true, &mut reviewer)?
        else {
            return Err(DriverError(
                "The residence form did not reach its review".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        let matches: Vec<_> = summary
            .answers()
            .map(|(answer, _)| (answer.key.label.as_str(), answer.value.as_str()))
            .collect();
        assert_eq!(matches, [("Residence country", "Canada")]);
        assert_eq!(reviewer.visual_checks, 1);
        crate::rehearsal_capture::write_new(
            &folder,
            "residence-review.base64.private.txt",
            image.as_bytes(),
        )
        .map_err(DriverError)?;
        Ok(json!({"option":selection, "review_verified":true, "visual_refusal_preserved":true}))
    })();
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    let proof = result.unwrap();
    let expected_url = waypoint_domain::sha256_hex(RESIDENCE_CHOICES_URL.as_bytes());
    let expected_body = waypoint_domain::sha256_hex(RESIDENCE_CHOICES.as_bytes());
    let receipts: Vec<_> = replay["archive_read_responses"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["url_sha256"] == expected_url)
        .collect();
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0]["body_sha256"], expected_body);
    assert_eq!(receipts[0]["acknowledged"], true);
    for name in [
        "blocked",
        "cached_non_read_replies",
        "unmanaged_child_sessions",
        "unreplayed_transports",
    ] {
        assert_eq!(replay[name], 0);
    }
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    let report = json!({"native":proof,"browser_closed":true,"replay":replay});
    crate::rehearsal_capture::write_new(
        &folder,
        "residence-review.private.json",
        report.to_string().as_bytes(),
    )
    .unwrap();
}

#[test]
#[ignore = "explicit isolated archive without the dropdown's response"]
fn recorded_late_dropdown_stops_when_response_is_missing() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("late-residence-no-reply"),
        RESIDENCE_URL,
        LAZY_RESIDENCE_FORM,
        None,
        None,
    );
    let result = (|| -> Result<(), DriverError> {
        let before = driver.open(RESIDENCE_URL)?;
        let field = &before.schema.fields[0];
        assert!(driver
            .inspect_recorded_dropdown_options(&before, &field.selector, &[], |_| Ok(()))
            .is_err_and(|error| error.0.contains("archived response could not be verified")));
        assert!(driver
            .recorded_combobox_at(&field.selector)?
            .unwrap()
            .selected()
            .is_none());
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    result.unwrap();
    assert_eq!(replay["blocked"], 1);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated archive with a menu removed on close"]
fn recorded_unmounted_dropdown_requires_the_exact_named_form_value() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let fixture = include_str!("../tests/fixtures/form-unmounted-residence-choices.html");
    let mut cases = Vec::new();
    for kind in ["correct", "wrong", "ambiguous"] {
        let url = format!("https://survey-placement.invalid/postal-options.html?backing={kind}");
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(format!("unmounted-{kind}")),
            &url,
            fixture,
            Some((RESIDENCE_CHOICES_URL, RESIDENCE_CHOICES)),
            None,
        );
        let result = (|| -> Result<Value, DriverError> {
            let before = driver.open(&url)?;
            assert!(before.walls.is_empty(), "{:?}", before.walls);
            let [field] = before.schema.fields.as_slice() else {
                panic!("Expected exactly one deferred dropdown");
            };
            assert_eq!(&field.label, "Contact address — Mailing country");
            assert_eq!(field.field_type, FormFieldType::Select { options: vec![] });
            let selector = &field.selector;
            let discovered =
                driver.inspect_recorded_dropdown_options(&before, selector, &[], |target| {
                    assert_eq!(target.kind(), "select");
                    assert_eq!(target.label(), &field.label);
                    assert!(target.control().is_some());
                    Ok(())
                });
            let mut reviewer = Reviewer {
                label: "Review application",
                intent: RecordedSectionIntent::Review,
                inventory: Vec::new(),
                visual_checks: 0,
            };
            if kind == "ambiguous" {
                assert!(discovered.is_err());
                assert_eq!(driver.inspect_current()?, before);
                return Ok(json!({"outcome":"ambiguous_backing_refused"}));
            }
            let discovered = discovered?.expect("The backed menu must stay open");
            assert!(discovered.open);
            let entry = driver.rehearse_recorded_field_progressive(
                &discovered.form,
                selector,
                "Canada",
                &[],
                |target| {
                    assert_eq!(target.label(), &field.label);
                    assert_eq!(target.kind(), "select");
                    Ok(())
                },
            );
            if kind == "wrong" {
                assert!(entry.is_err_and(|error| error
                    .0
                    .contains("form value differs from the selected option")));
                let current = driver.inspect_current()?;
                assert_eq!(current, before);
                assert!(matches!(
                    driver.advance_recorded_section_planned(
                        &current,
                        &[],
                        &[],
                        true,
                        &mut reviewer
                    )?,
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::RequiredFieldsUnverified)
                ));
                assert_eq!(reviewer.visual_checks, 0);
                return Ok(json!({"outcome":"wrong_backing_refused","review_reached":false}));
            }
            let entry = entry?;
            assert!(!entry.image().is_empty());
            let option = entry.selected_option().expect("Exact backing selection");
            assert_eq!(
                (&*option.label, &*option.value, option.index),
                ("Canada", "CAD", 1)
            );
            let closed = entry
                .continuation()
                .expect("A fresh closed form is required");
            assert_eq!(closed, &before);
            assert!(entry.matches_field(&closed.schema.fields[0]));
            driver.verify_recorded_field(&entry)?;
            let RecordedSectionOutcome::ReviewRequired {
                reason: RecordedSectionStop::NoEditableFields,
                form,
                summary: Some(summary),
                image,
                ..
            } = driver.advance_recorded_section_planned(
                closed,
                &[],
                &[&entry],
                true,
                &mut reviewer,
            )?
            else {
                return Err(DriverError("The saved address did not reach review".into()));
            };
            let summary = summary?;
            driver.verify_recorded_summary(&form, &summary)?;
            let rows: Vec<_> = summary
                .answers()
                .map(|(answer, _)| {
                    (
                        answer.key.label.as_str(),
                        answer.key.sections.as_slice(),
                        answer.value.as_str(),
                    )
                })
                .collect();
            assert_eq!(
                rows,
                [(
                    "Mailing country",
                    &["Contact address".to_owned()][..],
                    "Canada"
                )]
            );
            assert_eq!(reviewer.visual_checks, 1);
            crate::rehearsal_capture::write_new(
                &folder,
                "unmounted-review.base64.private.txt",
                image.as_bytes(),
            )
            .map_err(DriverError)?;
            Ok(json!({"outcome":"review_verified","selected_option":option}))
        })();
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        let proof = result.unwrap_or_else(|error| panic!("{kind}: {error}"));
        let url_sha256 = waypoint_domain::sha256_hex(RESIDENCE_CHOICES_URL.as_bytes());
        let reads: Vec<_> = replay["archive_read_responses"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry["url_sha256"] == url_sha256)
            .collect();
        assert_eq!(reads.len(), 1);
        assert_eq!(reads[0]["acknowledged"], true);
        for count in [
            "blocked",
            "cached_non_read_replies",
            "unmanaged_child_sessions",
            "unreplayed_transports",
        ] {
            assert_eq!(replay[count], 0);
        }
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
        cases.push(json!({"case":kind,"native":proof,"replay":replay,"browser_closed":true}));
    }
    crate::rehearsal_capture::write_new(
        &folder,
        "unmounted-review.private.json",
        json!(cases).to_string().as_bytes(),
    )
    .unwrap();
}

#[test]
#[ignore = "explicit isolated archive with a detached select-only popup"]
fn recorded_select_only_portal_reaches_verified_review() {
    verify_office_review(
        DETACHED_OFFICE_FORM,
        "office-choice",
        "office-review.base64.private.txt",
    );
}

fn non_native_office() -> String {
    DETACHED_OFFICE_FORM
        .replace(
            r#"<button type="button" id="office""#,
            r#"<div tabindex="0" id="office""#,
        )
        .replace("Choose an office</button>", "Choose an office</div>")
}

#[test]
#[ignore = "explicit isolated archive with a focusable select-only owner"]
fn recorded_select_only_div_reaches_verified_review() {
    verify_office_review(
        &non_native_office(),
        "div-office",
        "div-office-review.base64.private.txt",
    );
}

fn verify_office_review(html: &str, case: &str, evidence: &str) {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join(case),
        DETACHED_OFFICE_URL,
        html,
        None,
        None,
    );
    let result = (|| -> Result<(), DriverError> {
        let form = driver.open(DETACHED_OFFICE_URL)?;
        assert!(
            form.walls.is_empty(),
            "{:?}; native dropdown: {:?}",
            form.walls,
            driver.recorded_combobox_at("#office")
        );
        let office = form
            .schema
            .fields
            .iter()
            .find(|field| field.label == "Preferred office")
            .unwrap_or_else(|| panic!("Missing dropdown in {:?}", form.schema.fields));
        assert!(office.required);
        assert_eq!(
            office.field_type,
            FormFieldType::Select {
                options: vec!["Harbor Depot".into(), "East Yard".into()]
            }
        );
        let name = driver.rehearse_recorded_field_progressive(
            &form,
            "#applicant",
            "Jordan Sample",
            &[],
            |_| Ok(()),
        )?;
        let choice = driver.rehearse_recorded_field_progressive(
            &form,
            &office.selector,
            "Harbor Depot",
            &[&name],
            |target| {
                assert_eq!(target.label(), "Preferred office");
                assert_eq!(target.kind(), "select");
                assert!(!target.image().is_empty());
                Ok(())
            },
        )?;
        let selected = choice.selected_option().expect("Native option receipt");
        assert_eq!(
            (&*selected.label, &*selected.value, selected.index),
            ("Harbor Depot", "harbor-01", 0)
        );
        assert!(!choice.image().is_empty());
        assert!(driver
            .rehearse_recorded_field_progressive(
                &form,
                &office.selector,
                "East Yard",
                &[&name],
                |_| Ok(())
            )
            .is_err());
        driver.verify_recorded_field(&choice)?;
        let mut reviewer = Reviewer {
            label: "Review application",
            intent: RecordedSectionIntent::Review,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            form,
            summary: Some(summary),
            image,
            ..
        } = driver.advance_recorded_section_planned(
            &form,
            &[],
            &[&name, &choice],
            true,
            &mut reviewer,
        )?
        else {
            return Err(DriverError(
                "The saved office form did not reach its review".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        assert_eq!(
            summary
                .answers()
                .map(|(answer, _)| (answer.key.label.as_str(), answer.value.as_str()))
                .collect::<Vec<_>>(),
            [
                ("Applicant name", "Jordan Sample"),
                ("Preferred office", "Harbor Depot")
            ]
        );
        assert_eq!(reviewer.visual_checks, 1);
        crate::rehearsal_capture::write_new(&folder, evidence, image.as_bytes())
            .map_err(DriverError)?;
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    result.unwrap();
}

#[test]
#[ignore = "isolated archived controls across a conditional view change"]
fn recorded_typing_rechecks_answers_from_the_preceding_view() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let template = include_str!("../tests/fixtures/form-conditional-typing.html");
    for (name, reset) in [
        ("typing-a", false),
        ("typing-b", true),
        ("replacement", false),
    ] {
        let url = format!("https://{name}.fixture.invalid/apply");
        let mut html = template.replace("RESET_ON_INPUT", &reset.to_string());
        if name == "replacement" {
            html = html.replace(
                "if (city.value)",
                "if (city.value) country.replaceWith(country.cloneNode(true)); if (city.value)",
            );
        }
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(name),
            &url,
            &html,
            None,
            None,
        );
        let initial = driver.open(&url).unwrap();
        assert_eq!(initial.hidden_required_review_count(), Some(1));
        let attempt = driver.rehearse_recorded_field_progressive(
            &initial,
            "#city",
            "Ottawa",
            &[],
            |_| Ok(()),
        );
        if name == "replacement" {
            let value = evaluate(&mut driver, "document.getElementById('city').value");
            let replay = driver.rehearsal_replay_report().unwrap();
            driver.execute(&BrowserCommand::Close).unwrap();
            assert!(attempt.is_err());
            assert_eq!(value, "O");
            assert_eq!(replay["blocked"], 0);
            assert_eq!(replay["external_delivery"], "not_performed_by_replay");
            continue;
        }
        let city = attempt.unwrap();
        let next = city
            .continuation()
            .expect("country must appear after city entry");
        driver.verify_recorded_field(&city).unwrap();
        let country = driver.rehearse_recorded_field_progressive(
            next,
            "#country",
            "Canada",
            &[&city],
            |_| Ok(()),
        );
        let value = evaluate(&mut driver, "document.getElementById('country').value");
        let retained = driver.verify_recorded_field(&city);
        if let Ok(capture) = &country {
            driver.verify_recorded_field(capture).unwrap();
        }
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(country.is_ok(), !reset, "{name}");
        assert_eq!(retained.is_ok(), !reset, "{name}");
        assert_eq!(value, if reset { "C" } else { "Canada" }, "{name}");
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "isolated archived controls that change while another answer is being typed"]
fn recorded_typing_stops_at_the_first_changed_answer() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/address";
    let long = format!("{} extra", "α".repeat(34));
    for (event, text, retained) in [
        ("focus", "Sample", ""),
        ("keydown", "Sample", ""),
        ("input", "Sample", "S"),
        ("owner", "Sample", "S"),
        (
            "segment",
            long.as_str(),
            long.split_at(long.find(' ').unwrap() + 1).0,
        ),
        ("stable", "Sample", "Sample"),
    ] {
        let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
            <form><label for="town">Town</label><input id="town">
            <label for="street">Street</label><input id="street"></form>
            <script>
            const town = document.querySelector('#town'), street = document.querySelector('#street');
            const scenario = 'SCENARIO';
            const reset = () => town.value = 'Reset';
            street.onfocus = () => { if (scenario === 'focus') reset(); };
            street.onkeydown = e => { if (scenario === 'keydown' && e.code === 'KeyS') reset(); };
            street.oninput = () => {
                if (!street.value) return;
                if (scenario === 'input' || scenario === 'segment') reset();
                if (scenario === 'owner') street.name = 'other';
            };
            </script>"#.replace("SCENARIO", event);
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(event),
            url,
            &html,
            None,
            None,
        );
        let form = driver.open(url).unwrap();
        let town = driver
            .rehearse_recorded_field_progressive(&form, "#town", "Lima", &[], |_| Ok(()))
            .unwrap();
        let result = driver.rehearse_recorded_field_progressive(
            &form,
            "#street",
            text,
            &[&town],
            |_| Ok(()),
        );
        let actual = evaluate(&mut driver, "document.querySelector('#street').value");
        let prior = driver.verify_recorded_field(&town);
        if event == "stable" {
            for fail in [false, true] {
                let node = driver.node_id("#street").unwrap().unwrap();
                let mut handle = String::new();
                let read = driver.with_field_object(node, |driver, object| {
                    handle = object.to_owned();
                    driver.verify_aria_object(object, false)?;
                    if fail {
                        return Err(DriverError("forced readback failure".into()));
                    }
                    Ok(())
                });
                assert_eq!(
                    read.err().map(|e| e.0),
                    fail.then(|| "forced readback failure".to_owned())
                );
                assert!(!handle.is_empty());
                assert!(
                    driver
                        .cdp
                        .call(
                            "Runtime.getProperties",
                            json!({
                                "objectId": handle, "ownProperties": true
                            })
                        )
                        .is_err(),
                    "a finished field read retained a browser handle"
                );
            }
        }
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(actual, retained, "{event}");
        assert_eq!(result.is_ok(), event == "stable", "{event}");
        assert_eq!(
            prior.is_ok(),
            matches!(event, "owner" | "stable"),
            "{event}"
        );
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "isolated archive with hidden, boxless and reassigned native labels"]
fn recorded_grouped_labels_follow_current_native_associations() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/labels";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,><form>
        <div><label for=a style="display:contents">Office <span hidden>Wrong</span> city</label><input id=a></div>
        <div><label for=b style="opacity:0">Hidden text</label><input id=b></div>
        <div><label for=c>Current role</label><input id=c></div>
        <div><label for=d>Work</label><label for=d>Home</label><input id=d></div>
        </form>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("labels"),
        url,
        html,
        None,
        None,
    );
    let form = driver.open(url).unwrap();
    let fields = &form.schema.fields;
    assert_eq!(fields.len(), 4);
    assert_eq!(fields[0].label, "Office city");
    assert!(fields[1].label.starts_with("Unverified label"));
    assert_eq!(fields[2].label, "Current role");
    assert!(fields[3].label.starts_with("Unverified label"));
    let root = driver.document_root(1, false).unwrap();
    let result = driver
        .cdp
        .call(
            "DOM.querySelectorAll",
            json!({"nodeId":root["nodeId"],"selector":"label"}),
        )
        .unwrap();
    let ids: Vec<u64> = serde_json::from_value(result["nodeIds"].clone()).unwrap();
    let nodes = [ids[2], ids[0], ids[1]];
    assert!(driver
        .read_rendered_nodes(&nodes, false, Some(&["#a"]))
        .is_err());
    let paths = ["#c", "#a", "#b"];
    evaluate(
        &mut driver,
        "document.querySelector('label[for=c]').htmlFor='b'",
    );
    let rows = driver
        .read_rendered_nodes(&nodes, false, Some(&paths))
        .unwrap();
    assert!(matches!(
        CdpDriver::parse_rendered_label(&rows[0]),
        Some(RenderedFormLabel::Unbound)
    ));
    assert!(
        matches!(CdpDriver::parse_rendered_label(&rows[1]), Some(RenderedFormLabel::Associated(Some(text))) if text=="Office city")
    );
    assert!(matches!(
        CdpDriver::parse_rendered_label(&rows[2]),
        Some(RenderedFormLabel::Associated(None))
    ));
    driver.execute(&BrowserCommand::Close).unwrap();
}

#[test]
#[ignore = "isolated multi-answer changes before focus and while typing"]
fn recorded_retained_middle_answer_blocks_entry_when_changed_or_replaced() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/offices";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <form><label for="north">North</label><input id="north">
        <label for="west">West</label><input id="west">
        <label for="south">South</label><input id="south">
        <label for="east">East</label><input id="east"></form>
        <script>
        const middle = document.querySelector('#west'), next = document.querySelector('#east');
        let focuses = 0;
        next.onfocus = () => focuses++;
        next.oninput = () => {
            if (next.value) middle.replaceWith(middle.cloneNode(true));
        };
        </script>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("middle"),
        url,
        html,
        None,
        None,
    );
    let form = driver.open(url).unwrap();
    let mut captures = Vec::new();
    for (selector, value) in [("#north", "A"), ("#west", "B"), ("#south", "C")] {
        let prior = captures.iter().collect::<Vec<_>>();
        let entry = driver
            .rehearse_recorded_field_progressive(&form, selector, value, &prior, |_| Ok(()))
            .unwrap();
        captures.push(entry);
    }
    let prior = captures.iter().collect::<Vec<_>>();
    // A changed value alone must prevent focus, even if the form still looks identical.
    evaluate(&mut driver, "middle.value = 'changed'");
    assert!(driver
        .rehearse_recorded_field_progressive(&form, "#east", "Kent", &prior, |_| Ok(()))
        .is_err());
    assert_eq!(
        evaluate(&mut driver, "[focuses, next.value]"),
        json!([0, ""])
    );
    evaluate(&mut driver, "middle.value = 'B'");
    // A replacement with the same label, value and selector must stop the next character.
    let result =
        driver.rehearse_recorded_field_progressive(&form, "#east", "Kent", &prior, |_| Ok(()));
    let state = evaluate(
        &mut driver,
        "[middle.isConnected, ...Array.from(document.querySelectorAll('input'), f => f.value)]",
    );
    let verified = prior
        .iter()
        .map(|capture| driver.verify_recorded_field(capture).is_ok())
        .collect::<Vec<_>>();
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert!(result.is_err());
    assert_eq!(state, json!([false, "A", "B", "C", "K"]));
    assert_eq!(verified, [true, false, true]);
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "isolated saved review with a status message outside the initial viewport"]
fn recorded_review_captures_the_scrolling_root_and_rechecks_its_footer() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/review";
    let html = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
    <style>body{font:20px Arial;margin:24px}button,input{font:inherit}</style>
    <form><label for=city>City</label><input id=city required>
    <button id=preview type=button>Review answers</button></form>
    <script>document.querySelector('#preview').onclick=()=>{
        const city=document.querySelector('#city').value;
        document.body.innerHTML='<h1>Review your application</h1><dl><dt>City</dt><dd></dd></dl><footer style="position:absolute;top:1250px">Step 2 of 4</footer>';
        document.querySelector('dd').textContent=city;
    }</script>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("review"),
        url,
        html,
        None,
        None,
    );
    let result = (|| -> Result<(), DriverError> {
        let before = driver.open(url)?;
        let entry = driver.rehearse_recorded_field(&before, "#city", "Athens")?;
        let mut reviewer = Reviewer {
            label: "Review answers",
            intent: RecordedSectionIntent::Review,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let RecordedSectionOutcome::ReviewRequired {
            form,
            summary: Some(summary),
            image,
            ..
        } = driver.advance_recorded_section_planned(
            &before,
            &[],
            &[&entry],
            true,
            &mut reviewer,
        )?
        else {
            return Err(DriverError("Expected the saved review".into()));
        };
        let summary = summary?;
        let size = driver.page_dimensions()?;
        assert_eq!(summary.document_image_size(), Some(size));
        assert!(size.1 > 1250.0);
        assert_eq!(summary.answers().next().unwrap().0.value, "Athens");
        assert!(image == driver.screenshot_tile(0.0, 0.0, size.0, size.1)?);
        let viewport = driver.screenshot_base64()?;
        assert!(image != viewport);
        driver.verify_recorded_summary(&form, &summary)?;
        assert_eq!(
            evaluate(
                &mut driver,
                "document.querySelector('footer').textContent='Step 3 of 4'; [scrollX,scrollY]"
            ),
            json!([0, 0])
        );
        assert_eq!(driver.page_dimensions()?, size);
        assert!(driver.screenshot_base64()? == viewport);
        assert_eq!(
            evaluate(&mut driver, "document.querySelector('dd').textContent"),
            json!("Athens")
        );
        assert!(driver.verify_recorded_summary(&form, &summary).is_err());
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    driver.execute(&BrowserCommand::Close).unwrap();
    result.unwrap();
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

fn long_office_form() -> String {
    let mut html =
        String::from(r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,><form>"#);
    for index in 0..130 {
        html.push_str(&format!(
            r#"<div><label for="f{index}">Office {index}</label><input id="f{index}"></div>"#
        ));
    }
    html.push_str("</form>");
    html
}

#[test]
#[ignore = "isolated long form with matched answer lengths and prior counts"]
fn recorded_long_form_retained_answer_matrix() {
    measure_recorded_answers(&[
        (0, "Os"),
        (4, "Os"),
        (4, "Oslo Central"),
        (0, "Oslo Central"),
    ]);
}

#[test]
#[ignore = "isolated long form with localized text and distributed retained answers"]
fn recorded_long_form_localized_answers() {
    // Both Greek values use insertText. Two lengths exercise the single insertion
    // and the word-boundary path independently of physical key dispatch.
    let short = "Κέντρο Αθήνας";
    let long = "Κέντρο Αθήνας και ευρύτερη περιοχή της Αττικής. Δυνατότητα εργασίας από το σπίτι δύο ημέρες την εβδομάδα.";
    measure_recorded_answers(&[(0, short), (8, short), (8, long), (0, long)]);
}

fn measure_recorded_answers(cells: &[(usize, &str)]) {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/preferences";
    let html = long_office_form();
    // Keep the page, target, prior values and scroll destination fixed. Start
    // each cell with a new browser so no unverified answers carry over.
    for (case, &(count, answer)) in cells.iter().enumerate() {
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(format!("matrix-{case}")),
            url,
            &html,
            None,
            None,
        );
        let form = driver.open(url).unwrap();
        assert_eq!(form.schema.fields.len(), 130);
        let mut captures = Vec::new();
        let mut expected = Vec::new();
        let mut earlier = [
            (0, "A"),
            (32, "B"),
            (65, "C"),
            (98, "D"),
            (16, "E"),
            (48, "F"),
            (81, "G"),
            (114, "H"),
        ];
        let earlier = &mut earlier[..count];
        earlier.sort_unstable_by_key(|&(index, _)| index);
        for &(index, value) in earlier.iter() {
            let id = format!("f{index}");
            let prior = captures.iter().collect::<Vec<_>>();
            let capture = driver
                .rehearse_recorded_field_progressive(
                    &form,
                    &format!("#{id}"),
                    value,
                    &prior,
                    |_| Ok(()),
                )
                .unwrap();
            captures.push(capture);
            expected.push(json!([id, value]));
        }
        let prior = captures.iter().collect::<Vec<_>>();
        driver.begin_recorded_call_timing().unwrap();
        let started = std::time::Instant::now();
        let entry =
            driver.rehearse_recorded_field_progressive(&form, "#f129", answer, &prior, |_| Ok(()));
        let elapsed = started.elapsed().as_millis();
        let timing = driver.take_recorded_call_timing().unwrap();
        println!(
            "matrix prior={count} chars={} bytes={} elapsed_ms={elapsed} timing={timing}",
            answer.chars().count(),
            answer.len()
        );
        assert_eq!(timing["omitted"], 0);
        assert!(timing["methods"]
            .as_object()
            .unwrap()
            .values()
            .all(|method| method["failed"] == 0));
        driver.verify_recorded_field(&entry.unwrap()).unwrap();
        for capture in &captures {
            driver.verify_recorded_field(capture).unwrap();
        }
        expected.push(json!(["f129", answer]));
        let actual = evaluate(
            &mut driver,
            "Array.from(document.querySelectorAll('input'), f => [f.id,f.value]).filter(pair=>pair[1])",
        );
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(actual, json!(expected));
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "explicit isolated archive with 130 controls and cumulative answer checks"]
fn recorded_long_form_entry_preserves_prior_answers() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://fictional.invalid/history";
    let html = long_office_form();
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("history"),
        url,
        &html,
        None,
        None,
    );
    let form = driver.open(url).unwrap();
    assert_eq!(form.schema.fields.len(), 130);
    for (index, field) in form.schema.fields.iter().enumerate() {
        assert_eq!(field.label, format!("Office {index}"));
    }
    let mut captures = Vec::new();
    for index in [0, 32, 65, 98, 129] {
        let prior = captures.iter().collect::<Vec<_>>();
        let selector = format!("#f{index}");
        let answer = format!("City{index:03}");
        driver.begin_recorded_call_timing().unwrap();
        let started = std::time::Instant::now();
        let result =
            driver
                .rehearse_recorded_field_progressive(&form, &selector, &answer, &prior, |_| Ok(()));
        let elapsed = started.elapsed().as_millis();
        let timing = driver.take_recorded_call_timing().unwrap();
        println!(
            "entry prior={} elapsed_ms={elapsed} timing={timing}",
            prior.len()
        );
        captures.push(result.unwrap());
        assert_eq!(timing["omitted"], 0);
        let methods = &timing["methods"];
        assert!(
            methods["Runtime.releaseObjectGroup"]["calls"]
                .as_u64()
                .unwrap()
                > 0
        );
        assert!(
            methods["DOM.resolveNode"]["calls"].as_u64().unwrap()
                > methods["Runtime.callFunctionOn"]["calls"].as_u64().unwrap()
        );
    }
    for capture in &captures {
        driver.verify_recorded_field(capture).unwrap();
    }
    let values = evaluate(
        &mut driver,
        "Array.from(document.querySelectorAll('input'), f => [f.id,f.value]).filter(pair=>pair[1])",
    );
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert_eq!(
        values,
        json!([
            ["f0", "City000"],
            ["f32", "City032"],
            ["f65", "City065"],
            ["f98", "City098"],
            ["f129", "City129"]
        ])
    );
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated archive with a previous answer changed during selection"]
fn recorded_selection_stops_when_opening_or_hover_changes_an_earlier_value() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    for (event, target) in [
        ("focus", "office"),
        ("mouseenter", "list.firstElementChild"),
    ] {
        let html = DETACHED_OFFICE_FORM.replace(
            "</script>",
            &format!(
                r#"
            window.optionPresses = 0;
            list.addEventListener('mousedown', () => window.optionPresses++);
            {target}.addEventListener('{event}', () => {{
                document.getElementById('applicant').value = 'Changed by the form';
            }});
            </script>"#
            ),
        );
        let mut driver = launch_conditional_archive(
            config.clone(),
            &python,
            &folder.join(format!("prior-{event}")),
            DETACHED_OFFICE_URL,
            &html,
            None,
            None,
        );
        let form = driver.open(DETACHED_OFFICE_URL).unwrap();
        let office = form
            .schema
            .fields
            .iter()
            .find(|f| f.label == "Preferred office")
            .unwrap();
        let name = driver
            .rehearse_recorded_field_progressive(&form, "#applicant", "Jordan Sample", &[], |_| {
                Ok(())
            })
            .unwrap();
        driver.verify_recorded_field_observation(&name).unwrap();
        let entry = driver.rehearse_recorded_field_progressive(
            &form,
            &office.selector,
            "Harbor Depot",
            &[&name],
            |_| Ok(()),
        );
        assert!(entry.is_err(), "{event}");
        assert_eq!(
            evaluate(&mut driver, "document.getElementById('applicant').value"),
            "Changed by the form"
        );
        assert_eq!(driver.inspect_current().unwrap(), form);
        assert!(driver.verify_recorded_field(&name).is_err());
        assert_eq!(
            evaluate(&mut driver, "window.optionPresses"),
            json!(0),
            "{event}"
        );
        assert!(driver
            .recorded_combobox_at(&office.selector)
            .unwrap()
            .unwrap()
            .selected()
            .is_none());
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["cached_non_read_replies"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "explicit isolated archive with ambiguous and replaced select-only options"]
fn recorded_select_only_refuses_duplicate_or_replaced_choices() {
    for (case, html) in [
        (
            "form-switch-on-hover",
            DETACHED_OFFICE_FORM.replace(
                "</script>",
                r#"list.firstElementChild.addEventListener('mouseenter', () => {
                    const other = document.createElement('form');
                    other.id = 'other';
                    document.body.append(other);
                    office.setAttribute('form', other.id);
                });</script>"#,
            ),
        ),
        (
            "duplicate",
            DETACHED_OFFICE_FORM.replace(">East Yard</li>", ">Harbor Depot</li>"),
        ),
        (
            "duplicate-code",
            DETACHED_OFFICE_FORM.replace("east-02", "harbor-01"),
        ),
        (
            "shared-menu",
            DETACHED_OFFICE_FORM.replace(
                "</form>",
                r#"<button type="button" role="combobox" aria-label="Other office"
                      aria-expanded="false" aria-controls="office-menu">Other</button></form>"#,
            ),
        ),
        (
            "code-alias-on-open",
            DETACHED_OFFICE_FORM.replace(
                "list.hidden = !list.hidden;",
                "list.lastElementChild.dataset.value = 'harbor-01'; list.hidden = !list.hidden;",
            ),
        ),
        (
            "code-alias-on-hover",
            DETACHED_OFFICE_FORM.replace(
                "</script>",
                r#"list.firstElementChild.addEventListener('mouseenter', () => {
                    list.lastElementChild.dataset.value = 'harbor-01';
                });</script>"#,
            ),
        ),
        (
            "hidden-option",
            DETACHED_OFFICE_FORM.replace(
                r#"data-value="harbor-01""#,
                r#"data-value="harbor-01" hidden"#,
            ),
        ),
        (
            "replaced",
            DETACHED_OFFICE_FORM.replace("data-mutation=\"none\"", "data-mutation=\"replace\""),
        ),
        (
            "two-owners",
            non_native_office().replace(
                "</form>",
                r#"<div aria-controls="office-menu"></div></form>"#,
            ),
        ),
        (
            "nested-button",
            non_native_office().replace(
                "Choose an office",
                "<button type=\"submit\">Choose an office</button>",
            ),
        ),
        (
            "div-replaced",
            non_native_office().replace("data-mutation=\"none\"", "data-mutation=\"replace\""),
        ),
    ] {
        let (config, folder, python) =
            crate::capture_session::qualification::qualification_config();
        let mut driver = launch_conditional_archive(
            config,
            &python,
            &folder.join(case),
            DETACHED_OFFICE_URL,
            &html,
            None,
            None,
        );
        let form = driver.open(DETACHED_OFFICE_URL).unwrap();
        let office = form
            .schema
            .fields
            .iter()
            .find(|field| field.label == "Preferred office");
        if matches!(
            case,
            "duplicate" | "duplicate-code" | "shared-menu" | "two-owners" | "nested-button"
        ) {
            assert!(office.is_none(), "{case}");
            assert!(
                form.walls
                    .iter()
                    .any(|wall| wall.ends_with("Preferred office")),
                "{:?}; {:?}",
                form.walls,
                driver.recorded_combobox_at("#office")
            );
        } else {
            let selector = &office.unwrap().selector;
            evaluate(&mut driver, "window.optionPresses = 0; document.getElementById('office-menu').addEventListener('mousedown', () => window.optionPresses++);");
            let refused = driver.rehearse_recorded_field_progressive(
                &form,
                selector,
                "Harbor Depot",
                &[],
                |_| Ok(()),
            );
            assert!(refused.is_err(), "{case}");
            if case == "form-switch-on-hover" {
                assert_eq!(
                    evaluate(&mut driver, "document.getElementById('office').form.id"),
                    json!("other")
                );
            }
            assert_eq!(
                evaluate(&mut driver, "window.optionPresses"),
                json!(0),
                "{case}"
            );
            if case.starts_with("code-alias-") {
                assert_eq!(
                    evaluate(
                        &mut driver,
                        "document.getElementById('office-menu').lastElementChild.dataset.value"
                    ),
                    json!("harbor-01"),
                    "{case}"
                );
                assert!(driver.recorded_combobox_at(selector).unwrap().is_none());
            } else {
                assert!(driver
                    .recorded_combobox_at(selector)
                    .unwrap()
                    .unwrap()
                    .selected()
                    .is_none());
            }
        }
        let replay = driver.rehearsal_replay_report().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    }
}

#[test]
#[ignore = "explicit isolated fictional archive; visual refusal before form actions"]
fn refused_visual_review_preserves_embedded_form() {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let host = "https://review-refusal.invalid/host";
    let url = "https://review-refusal.invalid/form";
    let html = r#"<!doctype html><link rel=icon href=data:,><form>
<label>First name <input id=first required></label>
<button type=button onclick="this.form.replaceChildren('Advanced')">Continue</button></form>"#;
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("visual-refusal"),
        url,
        html,
        None,
        Some(host),
    );
    let result = (|| -> Result<(), DriverError> {
        let form = driver.open(host)?;
        assert_eq!(form.schema.fields.len(), 1);
        let selector = &form.schema.fields[0].selector;
        assert!(selector.ends_with(":#first"));
        let refused =
            driver.rehearse_recorded_field_reviewed(&form, selector, "Avery", &[], |target| {
                assert_eq!(target.label(), "First name");
                assert_eq!(target.kind(), "text");
                Err(DriverError("Intentional field review refusal".into()))
            });
        assert_eq!(
            refused.err().expect("Field entry must stop").to_string(),
            "Intentional field review refusal"
        );
        assert_eq!(driver.text_value_snapshot(selector)?.value, "");

        let entered = driver.rehearse_recorded_field(&form, selector, "Avery")?;
        let refused =
            driver.advance_recorded_section_reviewed(&form, &[], &[&entered], true, |target| {
                assert_eq!(target.label(), "Continue");
                assert_eq!(target.kind(), "button");
                Err(DriverError("Intentional section review refusal".into()))
            });
        assert_eq!(
            refused.err().expect("Section action must stop").to_string(),
            "Intentional section review refusal"
        );
        assert_eq!(driver.inspect_current()?, form);
        assert_eq!(driver.text_value_snapshot(selector)?.value, "Avery");
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    assert!(closed);
    result.unwrap();
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

fn qualify_conditional_career(url: &str, html: &str, change: ConditionalCareerChange) {
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    let archives_options = matches!(change, ConditionalCareerChange::ArchivedOptions);
    let mut driver = launch_conditional_archive(
        config,
        &python,
        &folder.join("conditional-career"),
        url,
        html,
        archives_options.then_some((ARCHIVED_CITY_ENDPOINT, ARCHIVED_CITY_JSON)),
        None,
    );
    let mut observed = json!({});
    let result = (|| -> Result<(), DriverError> {
        let before = driver.open(url)?;
        observed["initial_fields"] = json!(before.schema.fields.len());
        observed["initial_walls"] = json!(before.walls);
        let country_field = before
            .schema
            .fields
            .iter()
            .find(|field| {
                field.label == "Country of residence"
                    && field.required
                    && match &field.field_type {
                        FormFieldType::Radio { options } => options == &["Canada", "Germany"],
                        FormFieldType::Select { options } => {
                            options.iter().any(|label| label == "Canada")
                        }
                        _ => false,
                    }
            })
            .ok_or_else(|| DriverError("The saved country choice was not admitted".into()))?;
        let prior_city_backend = match change {
            ConditionalCareerChange::Added => None,
            ConditionalCareerChange::ReplacedOptional => {
                assert!(before
                    .schema
                    .fields
                    .iter()
                    .any(|field| field.selector == "#routing" && !field.required));
                assert!(driver.native_text_snapshot("#routing")?.value.is_empty());
                None
            }
            ConditionalCareerChange::RefreshedOptions
            | ConditionalCareerChange::ArchivedOptions => {
                assert!(before.schema.fields.iter().any(|field| field.selector == "#city" && field.required
                    && matches!(&field.field_type, FormFieldType::Select { options }
                        if options.iter().any(|label| label == "Harbor City") && !options.iter().any(|label| label == "Example City"))));
                Some(driver.recorded_field_backend("#city")?)
            }
        };
        let served_before = if archives_options {
            driver.rehearsal_replay_report()?["served"].as_u64()
        } else {
            None
        };
        let country = driver.rehearse_recorded_field_progressive(
            &before,
            &country_field.selector,
            "Canada",
            &[],
            |_| Ok(()),
        )?;
        let current = country
            .continuation()
            .ok_or_else(|| DriverError("No fresh conditional schema".into()))?;
        if archives_options {
            let served_before = served_before
                .ok_or_else(|| DriverError("No replay response count before the choice".into()))?;
            let replay = driver.rehearsal_replay_report()?;
            let served_after = replay["served"].as_u64();
            let catalog_responses = archived_city_response_count(&mut driver, false)?;
            let viewport = driver
                .cdp
                .call("Page.getFrameTree", json!({}))
                .map_err(derr)?;
            let url_digest = waypoint_domain::sha256_hex(ARCHIVED_CITY_ENDPOINT.as_bytes());
            let body_digest = waypoint_domain::sha256_hex(ARCHIVED_CITY_JSON.as_bytes());
            let bound = replay["archive_read_responses"]
                .as_array()
                .is_some_and(|receipts| {
                    let matching = receipts.iter().filter(|reply| {
                        reply["frame"] == viewport["frameTree"]["frame"]["id"]
                            && reply["url_sha256"] == url_digest
                            && reply["body_sha256"] == body_digest
                            && reply["status"] == 200
                            && reply["bodyless_get"] == true
                            && reply["acknowledged"] == true
                    });
                    matching.count() == 1
                });
            observed["archived_choice_responses"] = json!(catalog_responses);
            observed["archive_read_receipt_bound"] = json!(bound);
            observed["served_before_choice"] = json!(served_before);
            observed["served_after_choice"] = json!(served_after);
            if !bound
                || catalog_responses != 1
                || served_after.is_none_or(|served| served <= served_before)
            {
                return Err(DriverError(
                    "The replay did not produce the fixture's expected catalog response".into(),
                ));
            }
        }
        assert_eq!(
            current.schema.fields.len(),
            before.schema.fields.len()
                + usize::from(matches!(change, ConditionalCareerChange::Added))
        );
        let retired_answer = match change {
            ConditionalCareerChange::Added => None,
            ConditionalCareerChange::ReplacedOptional => Some(("#routing", "Discarded route")),
            ConditionalCareerChange::RefreshedOptions
            | ConditionalCareerChange::ArchivedOptions => Some(("#city", "Harbor City")),
        };
        if let Some((selector, answer)) = retired_answer {
            for inspection in [&before, current] {
                let mut retired_answer_reviewed = false;
                assert!(driver
                    .rehearse_recorded_field_progressive(inspection, selector, answer, &[], |_| {
                        retired_answer_reviewed = true;
                        Ok(())
                    })
                    .is_err());
                assert!(!retired_answer_reviewed);
            }
            observed["stale_route_plan_refused"] = json!(true);
            if let Some(backend) = prior_city_backend {
                assert_eq!(driver.recorded_field_backend(selector)?, backend);
                assert!(current.schema.fields.iter().any(|field| field.selector == selector && field.required
                    && matches!(&field.field_type, FormFieldType::Select { options }
                        if options.iter().any(|label| label == "Example City") && !options.iter().any(|label| label == "Harbor City"))));
                observed["dependent_select_retains_native_identity"] = json!(true);
            } else {
                assert!(driver.node_id(selector)?.is_none());
                assert!(current
                    .schema
                    .fields
                    .iter()
                    .all(|field| field.selector != selector));
            }
        } else {
            let mut conflicting_choice_reviewed = false;
            let conflicting_choice = driver.rehearse_recorded_field_progressive(
                current,
                &country_field.selector,
                "Germany",
                &[],
                |_| {
                    conflicting_choice_reviewed = true;
                    Ok(())
                },
            );
            assert!(conflicting_choice.is_err());
            assert!(!conflicting_choice_reviewed);
            observed["conflicting_country_refused"] = json!(true);
        }
        driver.verify_recorded_field(&country)?;
        let city = current
            .schema
            .fields
            .iter()
            .find(|field| field.label == "City")
            .ok_or_else(|| DriverError("The conditional City question is missing".into()))?;
        let city = driver.rehearse_recorded_field_progressive(
            current,
            &city.selector,
            "Example City",
            &[&country],
            |_| Ok(()),
        )?;
        observed["unknown_portfolio_untouched"] =
            json!(driver.native_text_snapshot("#portfolio")?.value.is_empty());
        assert_eq!(observed["unknown_portfolio_untouched"], true);
        let mut reviewer = Reviewer {
            label: "Continue to employment history",
            intent: RecordedSectionIntent::Continue,
            inventory: vec![],
            visual_checks: 0,
        };
        let RecordedSectionOutcome::Advanced { form: history, .. } = driver
            .advance_recorded_section_planned(
                current,
                &[],
                &[&country, &city],
                true,
                &mut reviewer,
            )?
        else {
            return Err(DriverError("The employment page did not open".into()));
        };
        assert_eq!(history.schema.fields.len(), 2);
        let current = driver.rehearse_recorded_field_progressive(
            &history,
            &history.schema.fields[0].selector,
            "2021-04",
            &[],
            |_| Ok(()),
        )?;
        let previous = driver.rehearse_recorded_field_progressive(
            &history,
            &history.schema.fields[1].selector,
            "2014-07",
            &[&current],
            |_| Ok(()),
        )?;
        reviewer.label = "Read the application preview";
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            summary: Some(summary),
            form,
            image,
            ..
        } = driver.advance_recorded_section_planned(
            &history,
            &[],
            &[&current, &previous],
            true,
            &mut reviewer,
        )?
        else {
            return Err(DriverError("The final review did not open".into()));
        };
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        let answers: Vec<_> = summary
            .answers()
            .map(|(answer, _)| {
                (
                    answer.key.sections.clone(),
                    answer.key.label.as_str(),
                    answer.value.as_str(),
                )
            })
            .collect();
        observed["review"] = json!(answers);
        assert_eq!(
            answers,
            [
                (vec![], "Country of residence", "Canada"),
                (vec![], "City", "Example City"),
                (
                    vec!["Current employment".into()],
                    "Starting month and year",
                    "April 2021"
                ),
                (
                    vec!["Most recent completed employment".into()],
                    "Starting month and year",
                    "July 2014"
                ),
            ]
        );
        crate::rehearsal_capture::write_new(
            &folder,
            "career-review.base64.private.txt",
            image.as_bytes(),
        )
        .map_err(DriverError)?;
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report().unwrap();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let report = json!({"observed":observed,"result":result.as_ref().map_err(|error|error.to_string()),"replay":replay,"closed":closed});
    crate::rehearsal_capture::write_new(
        &folder,
        "conditional-career.private.json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(closed);
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    result.unwrap();
}

#[test]
#[ignore = "explicit pipe-only contained engine; document-replacing saved steps"]
fn planned_navigation_crosses_verified_archived_documents() {
    qualify_archived_document_navigation(FixtureRoute::Direct, FormLocation::Page, false);
}

#[test]
#[ignore = "explicit pipe-only contained engine; composite form navigation and owner changes"]
fn composite_navigation_requires_one_stable_enclosing_form() {
    check_enclosing_navigation(&["shared", "competing", "unrelated", "replaced"]);
}

#[test]
#[ignore = "explicit pipe-only contained engine; parent and child replacements on hover"]
fn enclosing_navigation_rechecks_owners_after_pointer_movement() {
    check_enclosing_navigation(&[
        "parent-replaced",
        "child-only-replaced",
        "child-only-parent-replaced",
        "child-only-unrelated",
    ]);
}

fn check_enclosing_navigation(cases: &[&str]) {
    let (template, folder, python) = crate::capture_session::qualification::qualification_config();
    let url = "https://composition.invalid/apply";
    for &case in cases {
        let frame = r#"<iframe id="editor" title="Applicant" width="640" height="210" src="/editor"></iframe>"#;
        let button = r#"<button type="button" id="next" onclick="window.activations++;location.href='/details'">Continue</button>"#;
        let contents = if case.ends_with("unrelated") {
            format!("{frame}</form><form>{button}")
        } else {
            format!("{frame}{button}")
        };
        let hover = match case {
            "replaced" | "child-only-replaced" =>
                "document.querySelector('#next').onpointerenter=()=>{const f=document.querySelector('#editor');f.replaceWith(f.cloneNode(true));window.replaced=true;};",
            "parent-replaced" | "child-only-parent-replaced" => r#"
                document.querySelector('#next').onpointerenter=()=>{
                    const old=document.querySelector('form'), replacement=old.cloneNode(false);
                    const editor=document.querySelector('#editor').contentDocument;
                    old.before(replacement);
                    while(old.firstChild) replacement.moveBefore(old.firstChild,null);
                    old.remove();
                    window.replaced=document.querySelector('form')===replacement &&
                        document.querySelector('#editor').contentDocument===editor &&
                        editor.querySelector('#person').value==='Taylor';
                };"#,
            _ => "",
        };
        let parent_field = if case.starts_with("child-only-") {
            ""
        } else {
            "<label>Referral code<input id=ref></label>"
        };
        let parent = format!(
            r#"<!doctype html><link rel=icon href=data:,><style>iframe{{display:block;margin:16px}} button{{padding:16px}}</style>
        <form>{parent_field}{contents}</form>
        <script>window.activations=0;window.replaced=false;{hover}</script>"#
        );
        let extra = if case == "competing" {
            "<button type=button>Continue</button>"
        } else {
            ""
        };
        let editor =
            format!("<!doctype html><label>First name<input id=person required></label>{extra}");
        let mut builder =
            crate::rehearsal_capture::SnapshotBuilder::start(&folder.join(case), url).unwrap();
        for (page, html) in [
            (url,parent.as_str()),("https://composition.invalid/editor",editor.as_str()),
            ("https://composition.invalid/details","<!doctype html><link rel=icon href=data:,><label>City<input id=city required></label>"),
        ] {
            let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}",html.len());
            builder.add(page,waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire.into_bytes()),"GET",1024*1024).unwrap()).unwrap();
        }
        let snapshot = builder.finish().unwrap();
        let mut config = template.clone();
        config.schema = 2;
        config.content_root = snapshot.root;
        config.content_files = snapshot.files;
        config.entry = snapshot.entry;
        config.replay_manifest = Some(snapshot.manifest);
        let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
        let result = (|| -> Result<(), DriverError> {
            assert!(ready.appcontainer && ready.capabilities == 0);
            let form = driver.open(url)?;
            assert_eq!(
                form.schema.fields.len(),
                if case.starts_with("child-only-") {
                    1
                } else {
                    2
                }
            );
            let field = form.schema.fields.iter().find(|f| f.required).unwrap();
            let capture = driver.rehearse_recorded_field_progressive(
                &form,
                &field.selector,
                "Taylor",
                &[],
                |_| Ok(()),
            )?;
            let mut reviewer = Reviewer {
                label: "Continue",
                intent: RecordedSectionIntent::Advance,
                inventory: vec![],
                visual_checks: 0,
            };
            let outcome = driver.advance_recorded_section_planned(
                &form,
                &[],
                &[&capture],
                true,
                &mut reviewer,
            )?;
            match (case, outcome) {
                (
                    "shared",
                    RecordedSectionOutcome::Advanced {
                        form: next,
                        document_transition: Some(_),
                        ..
                    },
                ) => {
                    assert_eq!(next.schema.fields.len(), 1);
                    assert_eq!(next.schema.fields[0].label, "City");
                }
                (
                    "competing",
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::AmbiguousControl),
                )
                | (
                    "unrelated" | "child-only-unrelated",
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::NavigationNeedsReview),
                )
                | (
                    "replaced"
                    | "parent-replaced"
                    | "child-only-replaced"
                    | "child-only-parent-replaced",
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::UnsupportedControl),
                ) => {
                    let state = driver.cdp.call("Runtime.evaluate",json!({"expression":"[window.activations,window.replaced]","returnByValue":true})).map_err(derr)?;
                    assert_eq!(
                        state["result"]["value"],
                        json!([0, case.ends_with("replaced")])
                    );
                }
                _ => {
                    return Err(DriverError(format!(
                        "Unexpected navigation result for {case}, checks {}",
                        reviewer.visual_checks
                    )))
                }
            }
            assert_eq!(
                reviewer.visual_checks,
                usize::from(case == "shared" || case.ends_with("replaced"))
            );
            let replay = driver.rehearsal_replay_report()?;
            assert_eq!(replay["external_delivery"], "not_performed_by_replay");
            assert_eq!(replay["blocked"], 0);
            Ok(())
        })();
        driver.execute(&BrowserCommand::Close).unwrap();
        result.unwrap();
    }
}

#[test]
#[ignore = "explicit pipe-only contained engine; embedded forms across enclosing documents"]
fn planned_navigation_binds_both_embedded_forms() {
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let first = "https://scoped.invalid/first";
    let next = "https://scoped.invalid/second";
    let mut builder =
        crate::rehearsal_capture::SnapshotBuilder::start(&folder.join("embedded-journey"), first)
            .unwrap();
    for (url, html) in [
        (
            first,
            r#"<!doctype html><link rel=icon href=data:,><h1>First role</h1>
          <iframe title="First role form" width=720 height=340 src=/first-role></iframe>
          <p><button id=next type=button onclick="location.href='/second'">Continue</button></p>"#,
        ),
        (
            next,
            r#"<!doctype html><link rel=icon href=data:,><h1>Earlier role</h1>
          <iframe title="Earlier role form" width=720 height=340 src=/earlier-role></iframe>"#,
        ),
        (
            "https://scoped.invalid/first-role",
            "<!doctype html><form><label>Current title <input id=title required></label></form>",
        ),
        (
            "https://scoped.invalid/earlier-role",
            "<!doctype html><form><label>Earlier title <input id=title required></label></form>",
        ),
    ] {
        let wire = format!(
            "HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}",
            html.len(),
        );
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(url, response).unwrap();
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    let result = (|| -> Result<Value, DriverError> {
        let first_form = driver.open(&ready.entry_url)?;
        let source = driver.recorded_view_document(&first_form)?;
        let [title] = first_form.schema.fields.as_slice() else {
            return Err(DriverError("Wrong initial form inventory".into()));
        };
        let entry = driver.rehearse_recorded_field_progressive(
            &first_form,
            &title.selector,
            "Fixture role",
            &[],
            |_| Ok(()),
        )?;
        let mut reviewer = Reviewer {
            label: "Continue",
            intent: RecordedSectionIntent::Advance,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let RecordedSectionOutcome::Advanced {
            form: second_form,
            document_transition: Some(proof),
            ..
        } = driver.advance_recorded_section_planned(
            &first_form,
            &[],
            &[&entry],
            true,
            &mut reviewer,
        )?
        else {
            return Err(DriverError("Archived transition was not witnessed".into()));
        };
        let destination = driver.recorded_view_document(&second_form)?;
        let observed = json!(proof);
        assert_eq!(destination.url(), "https://scoped.invalid/earlier-role");
        assert_eq!(
            observed["embedded_source"],
            json!(source.embedded_document_evidence().unwrap())
        );
        assert_eq!(
            observed["embedded_destination"],
            json!(destination.embedded_document_evidence().unwrap())
        );
        driver.verify_recorded_transition_destination(&second_form, &proof)?;
        let reopened = driver.open(next)?;
        assert!(driver
            .verify_recorded_transition_destination(&reopened, &proof)
            .is_err());
        Ok(observed)
    })();
    let replay = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    assert_eq!(replay["cached_non_read_replies"], 0);
    std::fs::write(
        folder.join("embedded-transition.private.json"),
        serde_json::to_vec_pretty(
            &json!({"result":result.as_ref().map_err(ToString::to_string),"replay":replay}),
        )
        .unwrap(),
    )
    .unwrap();
    result.unwrap();
}

#[test]
#[ignore = "explicit pipe-only contained engine; saved HTTP redirects between form steps"]
fn planned_navigation_crosses_verified_archived_redirects() {
    qualify_archived_document_navigation(FixtureRoute::Redirects, FormLocation::Page, false);
}

#[test]
#[ignore = "explicit pipe-only contained engine; saved navigation in a captured frame"]
fn planned_navigation_crosses_documents_in_a_captured_frame() {
    qualify_archived_document_navigation(
        FixtureRoute::Redirects,
        FormLocation::CapturedFrame,
        false,
    );
}

#[test]
#[ignore = "explicit pipe-only contained engine; saved navigation in a nested frame"]
fn planned_navigation_crosses_documents_in_a_nested_frame() {
    qualify_archived_document_navigation(FixtureRoute::Redirects, FormLocation::NestedFrame, false);
}

#[test]
#[ignore = "explicit pipe-only contained engine; review inside a rounded nested frame"]
fn planned_navigation_reads_a_rounded_inline_review() {
    qualify_archived_document_navigation(FixtureRoute::Redirects, FormLocation::NestedFrame, true);
}

#[test]
#[ignore = "explicit pipe-only contained engine; embedded owner changes during a saved step"]
fn planned_navigation_refuses_a_replaced_frame_owner() {
    qualify_archived_document_navigation(
        FixtureRoute::ReplacedOwner,
        FormLocation::NestedFrame,
        false,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FormLocation {
    Page,
    CapturedFrame,
    NestedFrame,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FixtureRoute {
    Direct,
    Redirects,
    ReplacedOwner,
}

fn start_saved_form_fixture<'a>(
    directory: &std::path::Path,
    first_url: &'a str,
    location: FormLocation,
    rounded_inline: bool,
) -> (crate::rehearsal_capture::SnapshotBuilder, &'a str) {
    let host_url = "https://portal.invalid/position";
    let first = url::Url::parse(first_url).unwrap();
    let shell_url = format!("{}/shell", first.origin().ascii_serialization());
    let entry = if location == FormLocation::Page {
        first_url
    } else {
        host_url
    };
    let mut builder = crate::rehearsal_capture::SnapshotBuilder::start(directory, entry).unwrap();
    if location != FormLocation::Page {
        let source = if location == FormLocation::CapturedFrame {
            first_url
        } else {
            &shell_url
        };
        let decoy = r#"<button id=decoy type=button onclick="this.dataset.used='yes'" data-used=no>Read the application preview</button>"#;
        let host = format!(
            r#"<!doctype html><link rel=icon href=data:,>{decoy}<div style="margin:24px"><iframe title="Application provider" width=920 height=585 src="{source}"></iframe></div>"#
        );
        let style = if rounded_inline {
            r#" style="border-radius:18px""#
        } else {
            ""
        };
        let shell = format!(
            r#"<!doctype html><link rel=icon href=data:,>{decoy}<div style="margin:28px 37px"><iframe{style} title="Application questions" width=680 height=370 src="{}"></iframe></div>"#,
            first.path()
        );
        for (url, html) in [(host_url, host), (shell_url.as_str(), shell)] {
            if url == shell_url && location != FormLocation::NestedFrame {
                continue;
            }
            let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}", html.len());
            let response = waypoint_net::read_asset_response(
                &mut std::io::Cursor::new(wire),
                "GET",
                1024 * 1024,
            )
            .unwrap();
            builder.add(url, response).unwrap();
        }
    }
    (builder, entry)
}

#[test]
#[ignore = "explicit fictional mixed ownership test with an isolated headless engine"]
fn mixed_form_rejects_competing_and_replaced_owners() {
    mixed_form_case(MixedCase::ChangedOnInput);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_advances_child_with_stable_parent() {
    mixed_form_case(MixedCase::Stable);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_continues_to_another_editor() {
    mixed_form_case(MixedCase::Continue);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_refuses_parent_change_on_hover() {
    mixed_form_case(MixedCase::ChangedOnHover);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_refuses_competing_parent_action() {
    mixed_form_case(MixedCase::Competing);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_rechecks_parent_upload_at_child_review() {
    mixed_form_case(MixedCase::Upload);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_reads_archived_review() {
    mixed_form_case(MixedCase::Review);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_crosses_archived_child_documents() {
    mixed_form_case(MixedCase::Document);
}

#[test]
#[ignore = "explicit fictional mixed navigation with isolated headless engine"]
fn mixed_form_rejects_unsolicited_child_document() {
    mixed_form_case(MixedCase::Unsolicited);
}

#[derive(Debug, PartialEq)]
enum MixedCase {
    Upload,
    Review,
    Document,
    Unsolicited,
    ChangedOnInput,
    Stable,
    Continue,
    ChangedOnHover,
    Competing,
}

fn mixed_form_case(case: MixedCase) {
    let navigate = case != MixedCase::ChangedOnInput;
    let hover = case == MixedCase::ChangedOnHover;
    let competing = case == MixedCase::Competing;
    let extra = if competing {
        "<button type=button>Continue</button>"
    } else {
        ""
    };
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let review = matches!(case, MixedCase::Review | MixedCase::Upload);
    let upload = case == MixedCase::Upload;
    let resume_hash =
        upload.then(|| config.attachments.as_ref().unwrap().files["sample-resume.pdf"].clone());
    let parent_control = if upload {
        r#"<form><label for=name>Resume</label><input id=name type=file accept=".pdf" required></form>
        <script>addEventListener('message', event => {
            if (event.origin==='https://reference.invalid' && event.data==='detach') {
                document.getElementById('name').setAttribute('form','missing');
                event.source.postMessage('detached',event.origin);
            }
        });</script>"#
    } else {
        "<label for=name>Applicant name</label><input id=name>"
    };
    let host = "https://team.invalid/job";
    let child = "https://reference.invalid/details";
    let mut builder = crate::rehearsal_capture::SnapshotBuilder::start(
        &folder.join(format!("mixed-{case:?}")),
        host,
    )
    .unwrap();
    for (url, html) in [
        (
            host,
            format!(
                r#"{parent_control}{extra}<br><iframe width=600 height=360 src="{child}"></iframe>
                <script>addEventListener('message', event => {{
                    if (event.origin === 'https://reference.invalid' &&
                        event.source === document.querySelector('iframe').contentWindow &&
                        event.data === 'changed') document.getElementById('name').value = 'Replaced';
                }});</script>"#
            ),
        ),
        (
            child,
            if review {
                r#"<label for=name>Supervisor name</label><input id=name required>
                <button type=button onclick="location.assign('/location')">Review answers</button>"#
                    .to_owned()
            } else if case == MixedCase::Document {
                r#"<label for=name>Supervisor name</label><input id=name required>
                <button type=button onclick="location.assign('/location')">Next section</button>"#
                    .to_owned()
            } else if navigate {
                let on_hover = if hover {
                    "parent.postMessage('changed','https://team.invalid')"
                } else {
                    ""
                };
                format!(
                    r#"<main><label for=name>Supervisor name</label><input id=name required>
                    <button type=button onmouseenter="{on_hover}" onclick="document.body.dataset.used='yes'; document.querySelector('main').innerHTML='&lt;label for=city&gt;City&lt;/label&gt;&lt;input id=city&gt;'">Next section</button></main>"#
                )
            } else {
                r#"<label for=name>Supervisor name</label><input id=name
                oninput="parent.postMessage('changed','https://team.invalid')">"#
                    .to_owned()
            },
        ),
    ] {
        let body = format!("<!doctype html><link rel=icon href=data:,>{html}");
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(url, response).unwrap();
    }
    if matches!(
        case,
        MixedCase::Document | MixedCase::Unsolicited | MixedCase::Review | MixedCase::Upload
    ) {
        let body = if upload {
            r#"<!doctype html><link rel=icon href=data:,><h1>Review answers</h1><dl><dt>Resume</dt><dd>sample-resume.pdf</dd><dt>Supervisor name</dt><dd>Taylor</dd></dl>"#
        } else if review {
            r#"<!doctype html><link rel=icon href=data:,><h1>Review answers</h1><dl><dt>Applicant name</dt><dd>Avery</dd><dt>Supervisor name</dt><dd>Taylor</dd></dl>"#
        } else {
            r#"<!doctype html><link rel=icon href=data:,><label for=city>City</label><input id=city required>"#
        };
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",body.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder
            .add("https://reference.invalid/location", response)
            .unwrap();
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0);
    let outcome = (|| -> Result<(), DriverError> {
        let parent = driver.open(host)?;
        assert!(parent.independent_field_entry_blocked());
        let census = driver.captured_frames()?;
        let [frame] = census.frames.as_slice() else {
            return Err(DriverError("Expected one owner".into()));
        };
        let verified = driver.prepare_mixed_parent(frame, &parent)?;
        assert!(!verified.independent_field_entry_blocked());
        assert_eq!(verified, driver.inspect_current()?);
        let applicant = driver.rehearse_recorded_field_reviewed(
            &verified,
            &verified.schema.fields[0].selector,
            if upload { "sample-resume.pdf" } else { "Avery" },
            &[],
            |_| Ok(()),
        )?;
        driver.verify_recorded_field(&applicant)?;
        let witness = resume_hash
            .as_ref()
            .map(|hash| driver.capture_recorded_attachment_witness(&applicant, hash))
            .transpose()?;
        let embedded = driver.enter_captured_frame(frame)?;
        let supervisor = driver.rehearse_recorded_field_reviewed(
            &embedded,
            &embedded.schema.fields[0].selector,
            "Taylor",
            &[],
            |_| Ok(()),
        )?;
        driver.verify_recorded_field(&supervisor)?;
        if case == MixedCase::Unsolicited {
            driver
                .cdp
                .call(
                    "Runtime.evaluate",
                    json!({"expression":"location.assign('/location')"}),
                )
                .map_err(derr)?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while driver.current_url()? != "https://reference.invalid/location" {
                if std::time::Instant::now() >= deadline {
                    return Err(DriverError("Expected the archived child to load".into()));
                }
                driver
                    .cdp
                    .pump_checked(std::time::Duration::from_millis(50))
                    .map_err(derr)?;
            }
            assert!(driver.inspect_current().is_err());
            assert!(driver.verify_recorded_field(&supervisor).is_err());
            let restored = driver.leave_captured_frame()?;
            assert!(restored.independent_field_entry_blocked());
            assert_ne!(restored, verified);
            assert!(driver.verify_recorded_field(&applicant).is_err());
            return Ok(());
        }
        if navigate {
            let mut reviewer = Reviewer {
                label: if review {
                    "Review answers"
                } else {
                    "Next section"
                },
                intent: if review {
                    RecordedSectionIntent::Review
                } else if case == MixedCase::Continue {
                    RecordedSectionIntent::Continue
                } else {
                    RecordedSectionIntent::Advance
                },
                inventory: vec![],
                visual_checks: 0,
            };
            let outcome = driver.advance_mixed_child_planned(
                RecordedParent {
                    form: &verified,
                    entries: &[&applicant],
                },
                &embedded,
                &[],
                &[&supervisor],
                &mut reviewer,
            )?;
            assert_eq!(
                reviewer.visual_checks,
                usize::from(!competing),
                "{:?}",
                reviewer.inventory
            );
            if review {
                if let RecordedSectionOutcome::Stopped(reason) = outcome {
                    return Err(DriverError(format!("Review stopped: {}", json!(reason))));
                }
                let RecordedSectionOutcome::ReviewRequired {
                    reason: RecordedSectionStop::NoEditableFields,
                    summary: Some(Ok(summary)),
                    document_transition: Some(proof),
                    ..
                } = outcome
                else {
                    return Err(DriverError("Expected read-only review".into()));
                };
                if let Some(witness) = witness {
                    let proofs = [proof];
                    let result = driver.verify_recorded_summary_attachments(
                        &summary,
                        &[&witness],
                        &proofs,
                    )?;
                    assert_eq!(json!(result)[0]["sha256"], resume_hash.unwrap());
                    let ack = driver.cdp.call("Runtime.evaluate",json!({
                        "expression": "new Promise(resolve=>{setTimeout(()=>resolve('timeout'),5000);addEventListener('message',e=>resolve(e.data),{once:true});parent.postMessage('detach','https://team.invalid')})",
                        "awaitPromise":true,"returnByValue":true
                    })).map_err(derr)?;
                    assert_eq!(ack["result"]["value"], "detached");
                    let changed = driver.verify_recorded_summary_attachments(
                        &summary,
                        &[&witness],
                        &proofs,
                    )?;
                    assert_ne!(json!(changed)[0]["status"], "retained");
                    driver.leave_captured_frame()?;
                    return Ok(());
                }
                assert_eq!(driver.leave_captured_frame()?, verified);
                return driver.verify_recorded_field(&applicant);
            }
            if case == MixedCase::Document {
                let RecordedSectionOutcome::Advanced {
                    form,
                    document_transition: Some(proof),
                    ..
                } = outcome
                else {
                    if let RecordedSectionOutcome::Stopped(reason) = outcome {
                        return Err(DriverError(format!("Document stopped: {}", json!(reason))));
                    }
                    return Err(DriverError("Expected child document transition".into()));
                };
                assert_eq!(
                    json!(proof)["url_sha256"],
                    waypoint_domain::sha256_hex(b"https://reference.invalid/location")
                );
                assert!(driver.verify_recorded_field(&supervisor).is_err());
                let city = driver.rehearse_recorded_field_reviewed(
                    &form,
                    &form.schema.fields[0].selector,
                    "Oslo",
                    &[],
                    |_| Ok(()),
                )?;
                driver.verify_recorded_field(&city)?;
                assert_eq!(driver.leave_captured_frame()?, verified);
                driver.verify_recorded_field(&applicant)?;
                return Ok(());
            }
            let used = driver.cdp.call("Runtime.evaluate", json!({"expression":"document.body.dataset.used === 'yes'","returnByValue":true})).map_err(derr)?;
            assert_eq!(used["result"]["value"], !hover && !competing);
            if hover {
                assert!(matches!(
                    outcome,
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::NavigationNeedsReview)
                ));
                driver.verify_recorded_field(&supervisor)?;
            } else if competing {
                assert!(matches!(outcome, RecordedSectionOutcome::Stopped(_)));
            } else {
                let RecordedSectionOutcome::Advanced { form, .. } = outcome else {
                    return Err(DriverError("Expected new child section".into()));
                };
                assert_eq!(form.schema.fields[0].label, "City");
            }
            assert_eq!(driver.leave_captured_frame()?, verified);
            assert_eq!(driver.verify_recorded_field(&applicant).is_ok(), !hover);
            return Ok(());
        }
        let restored = driver.leave_captured_frame()?;
        assert_eq!(
            restored, verified,
            "A value change must be tested separately from a schema change"
        );
        assert_eq!(driver.text_value_snapshot("#name")?.value, "Replaced");
        assert!(driver.verify_recorded_field(&applicant).is_err());
        for expression in [
            "const rival=document.createElement('iframe'); rival.hidden=true; document.body.append(rival); true",
            "rival.remove(); const original=document.querySelector('iframe'); original.replaceWith(original.cloneNode()); true"
        ] {
            let result = driver.cdp.call("Runtime.evaluate", json!({"expression":expression, "returnByValue":true})).map_err(derr)?;
            assert_eq!(result["result"]["value"], true);
            assert!(driver.inspect_current().is_err());
            assert!(driver.enter_captured_frame(frame).is_err());
        }
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert_eq!(
        replay.unwrap()["external_delivery"],
        "not_performed_by_replay"
    );
    outcome.unwrap();
}

fn open_saved_form_fixture(
    driver: &mut CdpDriver,
    entry: &str,
    first_url: &str,
    location: FormLocation,
) -> Result<LiveForm, DriverError> {
    let host = driver.open(entry)?;
    if location == FormLocation::Page {
        return Ok(host);
    }
    let expected = url::Url::parse(first_url)
        .unwrap()
        .origin()
        .ascii_serialization();
    let frames = driver.captured_frames()?;
    let frame = frames
        .frames
        .iter()
        .find(|frame| frame.origin() == expected)
        .ok_or_else(|| DriverError("Saved application frame unavailable".into()))?;
    if location == FormLocation::CapturedFrame {
        assert!(CdpDriver::recorded_frame_host(&host), "{:?}", host.walls);
        driver.verify_recorded_frame_host(frame)?;
        let mut blocked = host.clone();
        blocked.walls.push("Additional review required".into());
        assert!(!CdpDriver::recorded_frame_host(&blocked));
    }
    driver.enter_captured_frame(frame)
}

fn qualify_archived_document_navigation(
    route: FixtureRoute,
    location: FormLocation,
    rounded_inline: bool,
) {
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let first_url = "https://documents.invalid/apply";
    let second_url = "https://documents.invalid/questions";
    let final_url = "https://documents.invalid/preview";
    let (mut builder, entry) = start_saved_form_fixture(
        &folder.join("document-journey"),
        first_url,
        location,
        rounded_inline,
    );
    let redirects = route == FixtureRoute::Redirects;
    for (url, html) in [
        (
            first_url,
            r#"<h1>Applicant details</h1><label for=answer>Given name</label><input id=answer required><button id=next type=button>See the remaining questions</button><script>document.querySelector('#next').onclick=()=>{sessionStorage.setItem('given',document.querySelector('#answer').value);location.assign('/questions');};</script>"#,
        ),
        (
            second_url,
            r#"<h1>Additional details</h1><label for=answer>Family name</label><input id=answer required><button id=preview type=button>Read the application preview</button><button id=send type=submit onclick="sessionStorage.setItem('send-touched','yes')">Submit application</button><script>document.querySelector('#preview').onclick=()=>{sessionStorage.setItem('family',document.querySelector('#answer').value);location.assign('/preview');};</script>"#,
        ),
        (
            final_url,
            r#"<h1>Review your application</h1><dl><dt>Given name</dt><dd id=given></dd><dt>Family name</dt><dd id=family></dd></dl><script>for(const key of ['given','family'])document.getElementById(key).textContent=sessionStorage.getItem(key);document.body.dataset.sendTouched=sessionStorage.getItem('send-touched')||'no';</script>"#,
        ),
    ] {
        let html = if route == FixtureRoute::ReplacedOwner && url == first_url {
            html.replace(
                "location.assign('/questions');",
                "const owner=window.frameElement; const replacement=owner.cloneNode(); replacement.src='/questions'; owner.replaceWith(replacement);",
            )
        } else if redirects {
            html.replace(
                "location.assign('/questions')",
                "location.assign('/next-route?step=2')",
            )
            .replace(
                "location.assign('/preview')",
                "location.assign('/review-route')",
            )
        } else {
            html.to_owned()
        };
        let html = format!("<!doctype html><meta charset=utf-8><link rel=icon href=data:,><style>body{{font:18px Arial;margin:24px}}label,button{{display:block;margin-top:12px}}input,button{{font:inherit;padding:5px}}</style>{html}");
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}",html.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(url, response).unwrap();
    }
    if redirects {
        for (url, status, location) in [
            (
                "https://documents.invalid/next-route?step=2",
                302,
                "question-route",
            ),
            (
                "https://documents.invalid/question-route",
                307,
                "/questions",
            ),
            ("https://documents.invalid/review-route", 303, "/preview"),
        ] {
            let wire = format!(
                "HTTP/1.1 {status} Fictional\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n"
            );
            let response = waypoint_net::read_asset_response(
                &mut std::io::Cursor::new(wire),
                "GET",
                1024 * 1024,
            )
            .unwrap();
            builder.add(url, response).unwrap();
        }
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    config.seconds = config.seconds.max(120);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0);
    let route_evidence = |proof: RecordedDocumentTransition, expected: &[u64]| {
        let evidence = json!(proof);
        let statuses: Vec<_> = evidence["redirects"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|step| step["http_status"].as_u64().unwrap())
            .collect();
        assert_eq!(statuses, expected);
        evidence
    };
    let mut observed = json!({});
    let outcome = (|| -> Result<(), DriverError> {
        let first = open_saved_form_fixture(&mut driver, entry, first_url, location)?;
        observed["initial_walls"] = json!(first.walls);
        let first_document = driver.recorded_view_document(&first)?;
        let field = first
            .schema
            .fields
            .first()
            .filter(|field| field.label == "Given name")
            .ok_or_else(|| DriverError("Wrong initial application section".into()))?;
        let given = driver.rehearse_recorded_field(&first, &field.selector, "Avery")?;
        let previous_frame = if route == FixtureRoute::ReplacedOwner {
            let tree = driver
                .cdp
                .call("Page.getFrameTree", json!({}))
                .map_err(derr)?;
            Some(tree["frameTree"]["childFrames"][0]["frame"]["id"].clone())
        } else {
            None
        };
        let mut reviewer = Reviewer {
            label: "See the remaining questions",
            intent: if redirects {
                RecordedSectionIntent::Continue
            } else {
                RecordedSectionIntent::Advance
            },
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let action =
            driver.advance_recorded_section_planned(&first, &[], &[&given], true, &mut reviewer)?;
        if previous_frame.is_some() {
            driver
                .cdp
                .pump_checked(Duration::from_millis(300))
                .map_err(derr)?;
        }
        let tree = driver
            .cdp
            .call("Page.getFrameTree", json!({}))
            .map_err(derr)?;
        let active = if location == FormLocation::NestedFrame {
            &tree["frameTree"]["childFrames"][0]["frame"]
        } else {
            &tree["frameTree"]["frame"]
        };
        observed["reached_second_url"] = json!(active["url"] == second_url);
        if let Some(previous) = previous_frame {
            observed["owner_replaced"] = json!(active["id"] != previous);
            let RecordedSectionOutcome::Stopped(RecordedSectionStop::DocumentChanged) = action
            else {
                return Err(DriverError(
                    "The replaced frame owner must stop the workflow".into(),
                ));
            };
            assert!(active["id"].is_string() && active["id"] != previous);
            assert_eq!(active["url"], second_url);
            assert!(driver
                .verify_recorded_view_document(&first_document)
                .is_err());
            observed["advance_stop"] = json!(RecordedSectionStop::DocumentChanged);
            return Ok(());
        }
        let second = match action {
            RecordedSectionOutcome::Advanced {
                form,
                document_transition: Some(proof),
                ..
            } => {
                observed["advance_document"] =
                    route_evidence(proof, if redirects { &[302, 307] } else { &[] });
                form
            }
            RecordedSectionOutcome::Advanced {
                document_transition: None,
                ..
            } => {
                return Err(DriverError(
                    "The advance did not bind the new document".into(),
                ));
            }
            RecordedSectionOutcome::Stopped(reason)
            | RecordedSectionOutcome::ReviewRequired { reason, .. } => {
                observed["advance_stop"] = json!(reason);
                observed["native_document_responses"] = json!(driver
                    .cdp
                    .events
                    .iter()
                    .filter(|(kind, _)| kind == "Network.responseReceived")
                    .map(|(_, event)| &event["params"])
                    .collect::<Vec<_>>());
                return Err(DriverError(
                    "The saved next document did not advance the workflow".into(),
                ));
            }
        };
        assert_eq!(second.schema.fields[0].label, "Family name");
        assert!(driver
            .verify_recorded_view_document(&first_document)
            .is_err());
        let second_document = driver.recorded_view_document(&second)?;
        assert!(driver.verify_recorded_field(&given).is_err());
        let family = driver.rehearse_recorded_field(
            &second,
            &second.schema.fields[0].selector,
            "Example",
        )?;
        reviewer.label = "Read the application preview";
        if !redirects {
            reviewer.intent = RecordedSectionIntent::Review;
        }
        let result = driver.advance_recorded_section_planned(
            &second,
            &[],
            &[&family],
            true,
            &mut reviewer,
        )?;
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            summary: Some(summary),
            image,
            form,
            document_transition: Some(proof),
            document,
        } = result
        else {
            return Err(DriverError(
                "The saved review document was not observed".into(),
            ));
        };
        observed["review_document"] = route_evidence(proof, if redirects { &[303] } else { &[] });
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        assert!(driver
            .verify_recorded_view_document(&second_document)
            .is_err());
        driver.verify_recorded_view_document(&document)?;
        observed["saved_view_urls"] =
            json!([first_document.url(), second_document.url(), document.url()]);
        let answers: Vec<_> = summary
            .answers()
            .map(|(answer, _)| (answer.key.label.as_str(), answer.value.as_str()))
            .collect();
        assert_eq!(
            answers,
            [("Given name", "Avery"), ("Family name", "Example")]
        );
        let frame_id = observed["review_document"]["frame"].as_str().unwrap();
        let world = driver
            .cdp
            .call(
                "Page.createIsolatedWorld",
                json!({"frameId":frame_id,"worldName":"Smart Jobseeker fixture delivery flag"}),
            )
            .map_err(derr)?;
        let flag = driver.cdp.call("Runtime.evaluate", json!({
            "contextId":world["executionContextId"],"expression":"document.body.dataset.sendTouched",
            "returnByValue":true,
        })).map_err(derr)?;
        assert_eq!(flag["result"]["value"], "no");
        assert!(reviewer
            .inventory
            .iter()
            .any(|(label, eligible)| label == "Submit application" && !eligible));
        observed["summary_rows"] = json!(answers.len());
        crate::rehearsal_capture::write_new(
            &folder,
            "document-review.base64.private.txt",
            image.as_bytes(),
        )
        .map_err(DriverError)?;
        if location == FormLocation::NestedFrame {
            assert_eq!(
                driver
                    .read_attribute(&driver.captured_selector("#decoy"), "data-used")?
                    .as_deref(),
                Some("no")
            );
        }
        if location != FormLocation::Page {
            driver.leave_captured_frame()?;
            assert_eq!(
                driver.read_attribute("#decoy", "data-used")?.as_deref(),
                Some("no")
            );
        }
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let report = json!({"observed":observed,"result":outcome.as_ref().map_err(|error|error.to_string()),"replay":replay.as_ref().ok(),"closed":closed});
    crate::rehearsal_capture::write_new(
        &folder,
        if redirects {
            "document-redirect-journey.private.json"
        } else {
            "document-journey.private.json"
        },
        &serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(closed);
    let replay = replay.unwrap();
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
    outcome.unwrap();
    if route != FixtureRoute::ReplacedOwner {
        assert_eq!(
            report["observed"]["saved_view_urls"],
            json!([first_url, second_url, final_url])
        );
    }
}

#[test]
#[ignore = "explicit contained engine and two hash-bound fictional PDF files"]
fn planned_navigation_verifies_attachment_bytes_in_the_review_document() {
    qualify_attachment_document_navigation(FormLocation::Page, AttachmentReviewLayout::List);
}

#[test]
#[ignore = "explicit contained engine and hash-bound PDFs in a nested saved form"]
fn planned_navigation_verifies_attachment_bytes_in_a_nested_frame() {
    qualify_attachment_document_navigation(FormLocation::NestedFrame, AttachmentReviewLayout::List);
}

#[test]
#[ignore = "explicit contained engine; review uses labelled output and a table with actions"]
fn planned_navigation_verifies_labelled_attachment_review() {
    qualify_attachment_document_navigation(FormLocation::Page, AttachmentReviewLayout::Labelled);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AttachmentReviewLayout {
    List,
    Labelled,
}

fn qualify_attachment_document_navigation(location: FormLocation, layout: AttachmentReviewLayout) {
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let files = &config
        .attachments
        .as_ref()
        .expect("Two fictional PDFs are required")
        .files;
    let folder = folder.join(format!("review-{location:?}-{layout:?}"));
    std::fs::create_dir(&folder).unwrap();
    let resume_hash = files["sample-resume.pdf"].clone();
    let cover_hash = files["sample-cover-letter.pdf"].clone();
    assert_ne!(resume_hash, cover_hash);
    let first_url = "https://materials.invalid/resume";
    let second_url = "https://materials.invalid/cover";
    let review_url = "https://materials.invalid/preview";
    let (mut builder, entry) = start_saved_form_fixture(
        &folder.join("attachment-documents"),
        first_url,
        location,
        false,
    );
    for (url, role, label, control, next) in [
        (
            first_url,
            "resume",
            "Resume",
            "See the remaining questions",
            "/cover",
        ),
        (
            second_url,
            "cover",
            "Cover letter",
            "Read the application preview",
            "/preview",
        ),
    ] {
        let html = format!(
            r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
            <h1>Application materials</h1>
            <label for=attachment>{label}</label><input id=attachment type=file accept=application/pdf required>
            <button id=next type=button>{control}</button>
            <script>document.querySelector('#next').onclick=async()=>{{
              const file=document.querySelector('#attachment').files.item(0);
              if(!file) return;
              const bytes=Array.from(new Uint8Array(await file.arrayBuffer()));
              sessionStorage.setItem('{role}',JSON.stringify({{name:file.name,bytes}}));
              location.assign('{next}');
            }};</script>"#
        );
        let wire = format!(
            "HTTP/1.1 200 Fictional\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{html}",
            html.len()
        );
        builder
            .add(
                url,
                waypoint_net::read_asset_response(
                    &mut std::io::Cursor::new(wire),
                    "GET",
                    1024 * 1024,
                )
                .unwrap(),
            )
            .unwrap();
    }
    let review = r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
        <h1>Review your application</h1><dl>
          <dt>Resume</dt><dd><a id=resume></a></dd>
          <dt>Cover letter</dt><dd><a id=cover></a></dd>
        </dl>
        <script>
        window.showFixtureFile=(role,change=false)=>{
          const stored=JSON.parse(sessionStorage.getItem(role));
          if(!stored) return;
          const link=document.getElementById(role);
          const bytes=Uint8Array.from(stored.bytes);
          if(change) bytes[0]^=1;
          link.textContent=stored.name;
          link.href=URL.createObjectURL(new Blob([bytes],{type:'application/pdf'}));
        };
        showFixtureFile('resume');
        showFixtureFile('cover');
        </script>"#;
    let review = if layout == AttachmentReviewLayout::Labelled {
        let start = review.find("<dl>").unwrap();
        let end = review.find("</dl>").unwrap() + "</dl>".len();
        format!(
            r##"{before}
        <style>
          body {{font:18px Arial;margin:24px}}
          .document {{display:flex;align-items:baseline;gap:24px;margin-block:20px}}
          #resume-key,th[scope=row] {{font-weight:600;text-align:left}}
          table {{border-collapse:collapse}}
          th,td {{padding:8px 24px 8px 0;text-align:left}}
        </style>
        <div class=document>
          <label for=resume-value id=resume-key>Resume</label>
          <output id=resume-value><a id=resume></a></output>
        </div>
        <table>
          <thead><tr><th scope=col id=document-key>Document</th><th scope=col id=answer-key>Attached file</th><th scope=col id=action-key>Actions</th></tr></thead>
          <tbody><tr>
            <th scope=row id=cover-key>Cover letter</th>
            <td headers="cover-key answer-key"><a id=cover></a></td>
            <td headers=action-key id=edit-cell><a href="#edit-cover">Change</a></td>
          </tr></tbody>
        </table>
        {after}"##,
            before = &review[..start],
            after = &review[end..]
        )
    } else {
        review.to_owned()
    };
    let wire = format!(
        "HTTP/1.1 200 Fictional\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{review}",
        review.len()
    );
    builder
        .add(
            review_url,
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap(),
        )
        .unwrap();
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    config.seconds = config.seconds.max(120);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0);
    let mut observed = json!({});
    let result = (|| -> Result<(), DriverError> {
        let initial = open_saved_form_fixture(&mut driver, entry, first_url, location)?;
        assert_eq!(initial.schema.fields.len(), 1);
        let resume = driver.rehearse_recorded_field_progressive(
            &initial,
            &initial.schema.fields[0].selector,
            "sample-resume.pdf",
            &[],
            |_| Ok(()),
        )?;
        let resume_witness = driver.capture_recorded_attachment_witness(&resume, &resume_hash)?;
        observed["resume_witness"] = json!(true);
        let mut reviewer = Reviewer {
            label: "See the remaining questions",
            intent: RecordedSectionIntent::Advance,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let step = driver.advance_recorded_section_planned(
            &initial,
            &[],
            &[&resume],
            true,
            &mut reviewer,
        )?;
        let RecordedSectionOutcome::Advanced {
            form: second,
            document_transition: Some(first_proof),
            ..
        } = step
        else {
            return Err(DriverError(
                "The second attachment document was not reached".into(),
            ));
        };
        observed["advance_document"] = json!(first_proof);
        assert_eq!(second.schema.fields.len(), 1);
        let cover = driver.rehearse_recorded_field_progressive(
            &second,
            &second.schema.fields[0].selector,
            "sample-cover-letter.pdf",
            &[],
            |_| Ok(()),
        )?;
        let cover_witness = driver.capture_recorded_attachment_witness(&cover, &cover_hash)?;
        observed["cover_witness"] = json!(true);
        reviewer.label = "Read the application preview";
        reviewer.intent = RecordedSectionIntent::Review;
        let step = driver.advance_recorded_section_planned(
            &second,
            &[],
            &[&cover],
            true,
            &mut reviewer,
        )?;
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            summary: Some(summary),
            form,
            image,
            document_transition: Some(second_proof),
            ..
        } = step
        else {
            return Err(DriverError(
                "The attachment review document was not reached".into(),
            ));
        };
        observed["review_document"] = json!(second_proof);
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        assert!(driver.verify_recorded_field(&resume).is_err());
        assert!(driver.verify_recorded_field(&cover).is_err());
        let witnesses = [&resume_witness, &cover_witness];
        let proofs = [first_proof, second_proof];
        let full =
            json!(driver.verify_recorded_summary_attachments(&summary, &witnesses, &proofs)?);
        observed["verified_links"] = full.clone();
        for (index, hash) in [&resume_hash, &cover_hash].into_iter().enumerate() {
            assert_eq!(full[index]["status"], "retained");
            assert_eq!(full[index]["evidence"], "summary_blob_link");
            assert_eq!(full[index]["sha256"], *hash);
        }
        let partial = json!(driver.verify_recorded_summary_attachments(
            &summary,
            &witnesses,
            &proofs[1..]
        )?);
        observed["partial_route"] = partial.clone();
        assert_eq!(partial[0]["status"], "unavailable");
        assert_eq!(partial[1]["status"], "retained");
        let local_window = if location == FormLocation::NestedFrame {
            "document.querySelector('iframe').contentWindow"
        } else {
            "window"
        };
        driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({"expression":format!("{local_window}.showFixtureFile('resume', true)")}),
            )
            .map_err(derr)?;
        driver.verify_recorded_summary(&form, &summary)?;
        let corrupt =
            json!(driver.verify_recorded_summary_attachments(&summary, &witnesses, &proofs)?);
        observed["same_name_changed_bytes"] = corrupt.clone();
        assert_eq!(corrupt[0]["status"], "different");
        assert_eq!(corrupt[1]["status"], "retained");
        driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({
                    "expression":format!("{local_window}.document.getElementById('resume').href='/download/resume'")
                }),
            )
            .map_err(derr)?;
        driver.verify_recorded_summary(&form, &summary)?;
        let unavailable =
            json!(driver.verify_recorded_summary_attachments(&summary, &witnesses, &proofs)?);
        observed["server_link"] = unavailable.clone();
        assert_eq!(unavailable[0]["status"], "unavailable");
        assert_eq!(unavailable[1]["status"], "retained");
        assert_eq!(driver.rehearsal_replay_report()?["blocked"], 0);
        if layout == AttachmentReviewLayout::Labelled {
            for (expression, accepted) in [
                ("document.getElementById('resume-value').setAttribute('aria-labelledby','resume-key')", true),
                ("document.getElementById('resume-key').removeAttribute('for')", true),
                ("const duplicate=document.createElement('span');duplicate.id='resume-key';duplicate.hidden=true;document.body.append(duplicate)", false),
                ("document.querySelector('span[hidden]').remove();document.getElementById('resume-value').setAttribute('aria-labelledby','resume-key cover-key')", false),
                ("document.getElementById('resume-key').setAttribute('for','resume-value');document.getElementById('resume-value').removeAttribute('aria-labelledby');document.getElementById('edit-cell').setAttribute('headers','cover-key action-key')", false),
            ] {
                let changed = driver.cdp.call("Runtime.evaluate", json!({"expression":expression})).map_err(derr)?;
                assert!(changed.get("exceptionDetails").is_none());
                assert_eq!(driver.verify_recorded_summary(&form, &summary).is_ok(), accepted);
            }
            observed["ambiguous_bindings_rejected"] = json!(3);
        }
        crate::rehearsal_capture::write_new(
            &folder,
            "attachment-review.base64.private.txt",
            image.as_bytes(),
        )
        .map_err(DriverError)?;
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let report = json!({"observed":observed,"result":result.as_ref().map_err(|error|error.to_string()),
        "replay":replay.as_ref().ok(),"closed":closed});
    crate::rehearsal_capture::write_new(
        &folder,
        "attachment-documents.private.json",
        &serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(closed);
    assert_eq!(
        replay.unwrap()["external_delivery"],
        "not_performed_by_replay"
    );
    result.unwrap();
}

#[test]
#[ignore = "explicit pipe-only contained engine; nested frame progression and review"]
fn recorded_navigation_reaches_review_inside_a_nested_leased_document() {
    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let portal = "https://portal.invalid/position";
    let shell = "https://provider.invalid/embedded";
    let form_url = "https://provider.invalid/form";
    let mut builder = crate::rehearsal_capture::SnapshotBuilder::start(
        &folder.join("nested-leased-navigation"),
        portal,
    )
    .unwrap();
    for (url, html) in [
        (
            portal,
            r#"<!doctype html><link rel=icon href=data:,><button id=decoy type=button onclick="this.dataset.used='yes'" data-used=no>Read your answers</button><div style="margin:24px"><iframe title="Application provider" width=920 height=585 src="https://provider.invalid/embedded"></iframe></div>"#,
        ),
        (
            shell,
            r#"<!doctype html><link rel=icon href=data:,><button id=decoy type=button onclick="this.dataset.used='yes'" data-used=no>Read your answers</button><div style="margin:28px 37px"><iframe title="Application questions" width=620 height=350 src="/form"></iframe></div>"#,
        ),
        (
            form_url,
            r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,><style>body{font:18px Arial;margin:18px}label,button{display:block;margin-top:10px}input,button{font:inherit}</style><main id=flow><label for=first>Given name</label><input id=first required><button id=step type=button>Show the next questions</button></main><script>
const flow=document.querySelector('#flow');
document.querySelector('#step').onclick=()=>{
  const first=document.querySelector('#first').value;
  flow.innerHTML='<label for=last>Family name</label><input id=last required><button id=preview type=button>Read your answers</button><button id=send type=submit>Submit application</button>';
  document.querySelector('#send').onclick=()=>{window.submitTouched=true;};
  document.querySelector('#preview').onclick=()=>{
    const last=document.querySelector('#last').value;
    flow.innerHTML='<h1>Review your application</h1><dl><dt>Given name</dt><dd></dd><dt>Family name</dt><dd></dd></dl>';
    const answers=flow.querySelectorAll('dd'); answers[0].textContent=first; answers[1].textContent=last;
  };
};</script>"#,
        ),
    ] {
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}", html.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(url, response).unwrap();
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    config.seconds = config.seconds.max(150);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    let mut observed = json!({});
    let outcome = (|| -> Result<(), DriverError> {
        assert!(ready.appcontainer && ready.capabilities == 0);
        driver.open(portal)?;
        let frames = driver.captured_frames()?;
        let frame = frames
            .frames
            .iter()
            .find(|frame| frame.origin() == "https://provider.invalid")
            .ok_or_else(|| DriverError("Provider lease was unavailable".into()))?;
        let first = driver.enter_captured_frame(frame)?;
        observed["initial_field_count"] = json!(first.schema.fields.len());
        observed["initial_walls"] = json!(first.walls);
        let tree = driver
            .cdp
            .call("Page.getFrameTree", json!({}))
            .map_err(derr)?;
        let root = &tree["frameTree"];
        observed["separate_root_reports_parent"] = json!(root["frame"]["parentId"].is_string());
        let mut timings = Vec::new();
        let mut events = Vec::new();
        if let Some(inner) = root["childFrames"]
            .as_array()
            .and_then(|frames| frames.first())
        {
            for frame in [&root["frame"], &inner["frame"]] {
                events.push(driver.cdp.events.iter().rev().find_map(|(kind, event)| {
                    (kind == "Network.responseReceived"
                        && event["params"]["frameId"] == frame["id"]
                        && event["params"]["loaderId"] == frame["loaderId"])
                        .then(|| event["params"]["status"].as_u64())
                        .flatten()
                }));
                let world = driver
                    .cdp
                    .call(
                        "Page.createIsolatedWorld",
                        json!({"frameId":frame["id"],"worldName":"Smart Jobseeker fixture timing"}),
                    )
                    .map_err(derr)?;
                let native = driver.cdp.call("Runtime.evaluate", json!({"contextId":world["executionContextId"],"expression":"performance.getEntriesByType('navigation').map(entry=>entry.responseStatus)","returnByValue":true})).map_err(derr)?;
                timings.push(native["result"]["value"].clone());
            }
        }
        observed["navigation_response_statuses"] = json!(timings);
        observed["network_response_events"] = json!(events);
        if !first.walls.is_empty() {
            let root = driver.document_with_frames(true)?;
            observed["census_error"] = json!(driver
                .frame_inspection_identity(&root)
                .err()
                .map(|error| error.to_string()));
        }
        if first.schema.fields.len() != 1 || first.schema.fields[0].label != "Given name" {
            return Err(DriverError(
                "The nested form was not independently inspected".into(),
            ));
        }
        let given = driver.rehearse_recorded_field_reviewed(
            &first,
            &first.schema.fields[0].selector,
            "Avery",
            &[],
            |target| {
                observed["given_native_detail"] = json!(target.detail_focus().is_some());
                target
                    .detail_focus()
                    .is_some()
                    .then_some(())
                    .ok_or_else(|| {
                        DriverError("Given name detail lost its nested frame binding".into())
                    })
            },
        )?;
        observed["first_entered"] = json!(true);
        let mut next = Reviewer {
            label: "Show the next questions",
            intent: RecordedSectionIntent::Advance,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let second = match driver.advance_recorded_section_planned(
            &first,
            &[],
            &[&given],
            true,
            &mut next,
        )? {
            RecordedSectionOutcome::Advanced { form, .. } => form,
            RecordedSectionOutcome::Stopped(reason)
            | RecordedSectionOutcome::ReviewRequired { reason, .. } => {
                observed["advance_stop"] = json!(reason);
                return Err(DriverError("Nested application did not advance".into()));
            }
        };
        observed["first_inventory"] = json!(next.inventory);
        let name = second
            .schema
            .fields
            .first()
            .filter(|field| field.label == "Family name")
            .ok_or_else(|| DriverError("Wrong second application section".into()))?;
        let family = driver.rehearse_recorded_field_reviewed(
            &second,
            &name.selector,
            "Rivera",
            &[],
            |target| {
                observed["family_native_detail"] = json!(target.detail_focus().is_some());
                target
                    .detail_focus()
                    .is_some()
                    .then_some(())
                    .ok_or_else(|| {
                        DriverError("Family name detail lost its nested frame binding".into())
                    })
            },
        )?;
        let mut preview = Reviewer {
            label: "Read your answers",
            intent: RecordedSectionIntent::Review,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let review = driver.advance_recorded_section_planned(
            &second,
            &[first],
            &[&family],
            true,
            &mut preview,
        )?;
        observed["preview_inventory"] = json!(preview.inventory);
        assert!(preview
            .inventory
            .iter()
            .any(|(label, admitted)| label == "Submit application" && !admitted));
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            summary: Some(summary),
            image,
            form,
            ..
        } = review
        else {
            return Err(DriverError(
                "Nested read-only review was not observed".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        let answers: Vec<_> = summary
            .answers()
            .map(|(answer, _)| (answer.key.label.as_str(), answer.value.as_str()))
            .collect();
        if answers != [("Given name", "Avery"), ("Family name", "Rivera")] {
            return Err(DriverError(
                "Nested summary did not retain both inputs".into(),
            ));
        }
        observed["summary_rows"] = json!(answers.len());
        let regions = driver
            .capture_recorded_summary_row(&summary, 0)?
            .filter(|regions| {
                !regions.is_empty()
                    && regions
                        .iter()
                        .all(|region| region.mode == "embedded_viewport")
            })
            .ok_or_else(|| {
                DriverError("Nested summary needed an independently bound review crop".into())
            })?;
        observed["summary_crop_count"] = json!(regions.len());
        driver.verify_recorded_summary(&form, &summary)?;
        crate::rehearsal_capture::write_new(
            &folder,
            "nested-review.base64.private.txt",
            image.as_bytes(),
        )
        .map_err(DriverError)?;
        if driver
            .read_attribute(&driver.captured_selector("#decoy"), "data-used")?
            .as_deref()
            != Some("no")
        {
            return Err(DriverError(
                "A control in the provider shell received the action".into(),
            ));
        }
        driver.leave_captured_frame()?;
        if driver.read_attribute("#decoy", "data-used")?.as_deref() != Some("no") {
            return Err(DriverError(
                "A control on the host page received the action".into(),
            ));
        }
        let replay = driver.rehearsal_replay_report()?;
        assert_eq!(replay["blocked"], 0);
        assert_eq!(replay["external_delivery"], "not_performed_by_replay");
        observed["replay"] = replay;
        Ok(())
    })();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let receipt = json!({"observed":observed,"result":outcome.as_ref().map_err(|e|e.to_string()),"closed":closed});
    crate::rehearsal_capture::write_new(
        &folder,
        "nested-navigation.private.json",
        &serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
    assert!(closed);
    outcome.unwrap();
}

enum Case {
    Review,
    UnexpectedEditableStep,
    ReplaceOnHover,
    ChangeAnswerOnHover,
    BlockScriptWrite,
}

#[test]
#[ignore = "explicit pipe-only contained engine; admission, review, hover replacement and replay write refusal"]
fn planned_navigation_binds_intent_and_native_control_before_acting() {
    let (template, folder, python) = crate::capture_session::qualification::qualification_config();
    let mut receipts = Vec::new();
    for (name, case) in [
        ("review", Case::Review),
        ("unexpected", Case::UnexpectedEditableStep),
        ("replacement", Case::ReplaceOnHover),
        ("changed-answer", Case::ChangeAnswerOnHover),
        ("write", Case::BlockScriptWrite),
    ] {
        let url = format!("https://fixture.invalid/navigation-{name}");
        let mut html = String::from(
            r#"<!doctype html><meta charset=utf-8><link rel=icon href=data:,>
<style>body{font:18px Arial;margin:26px}input,button{font:inherit;padding:6px}button{margin:4px;display:block}</style>
<form id=application action=/only-fictional method=post>
<label for=first>First name</label><input id=first name=first required>
<button id=preview type=button>Inspect your responses</button>
<button>Review all entries</button>
<button type=button commandfor=pop command=toggle-popover>Inspect the panel</button>
<button type=button>Send application</button>
<button type=button>Duplicate</button><button type=button>Duplicate</button>
<div popover id=pop>Panel</div></form>
<script>window.reviewEvents=0;window.replacements=0;const preview=document.querySelector('#preview');"#,
        );
        html.push_str(match case {
            Case::Review => "preview.onclick=()=>{window.reviewEvents++; const value=document.querySelector('#first').value; document.body.innerHTML='<h1>Review your application</h1><dl><dt>First name</dt><dd id=summary></dd></dl>'; document.querySelector('#summary').textContent=value;};",
            Case::UnexpectedEditableStep => "preview.onclick=()=>{window.reviewEvents++; document.querySelector('form').innerHTML='<label for=extra>Portfolio URL</label><input id=extra required>';};",
            Case::ReplaceOnHover => "preview.addEventListener('pointerenter',()=>{window.replacements++; const replacement=preview.cloneNode(true); replacement.onclick=()=>window.reviewEvents++; preview.replaceWith(replacement);},{once:true});",
            Case::ChangeAnswerOnHover => "preview.onpointerenter=()=>{document.querySelector('#first').value='Morgan';}; preview.onpointerdown=preview.onclick=()=>window.reviewEvents++;",
            Case::BlockScriptWrite => "preview.onclick=()=>{window.reviewEvents++; fetch('/only-fictional',{method:'POST',body:'fictional-preview-marker'}).catch(()=>{});};",
        });
        html.push_str("</script>");
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{html}", html.len());
        let response = waypoint_net::read_asset_response(
            &mut std::io::Cursor::new(wire.into_bytes()),
            "GET",
            1024 * 1024,
        )
        .unwrap();
        let mut snapshot = crate::rehearsal_capture::SnapshotBuilder::start(
            &folder.join(format!("navigation-{name}")),
            &url,
        )
        .unwrap();
        snapshot.add(&url, response).unwrap();
        let snapshot = snapshot.finish().unwrap();
        let mut config = template.clone();
        config.schema = 2;
        config.content_root = snapshot.root;
        config.content_files = snapshot.files;
        config.entry = snapshot.entry;
        config.replay_manifest = Some(snapshot.manifest);
        let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
        let result = (|| -> Result<Value, DriverError> {
            assert!(ready.appcontainer && ready.capabilities == 0);
            let before = driver.open(&url)?;
            let entry = driver.rehearse_recorded_field(&before, "#first", "Avery")?;
            let mut reviewer = Reviewer {
                label: "Inspect your responses",
                intent: RecordedSectionIntent::Review,
                inventory: Vec::new(),
                visual_checks: 0,
            };
            if matches!(case, Case::Review) {
                assert!(matches!(
                    driver.advance_recorded_section(&before, &[], &[&entry], true)?,
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::NoForwardControl)
                ));
                for forbidden in [
                    "Review all entries",
                    "Inspect the panel",
                    "Send application",
                    "Duplicate",
                ] {
                    reviewer.label = forbidden;
                    assert!(matches!(
                        driver.advance_recorded_section_planned(
                            &before,
                            &[],
                            &[&entry],
                            true,
                            &mut reviewer
                        )?,
                        RecordedSectionOutcome::Stopped(RecordedSectionStop::UnsupportedControl)
                    ));
                    assert!(reviewer
                        .inventory
                        .iter()
                        .filter(|(label, _)| label == forbidden)
                        .all(|(_, eligible)| !eligible));
                    assert_eq!(reviewer.visual_checks, 0);
                }
                reviewer.label = "Inspect your responses";
            }
            let before_requests = driver.observed_non_read_requests()?;
            let outcome = driver.advance_recorded_section_planned(
                &before,
                &[],
                &[&entry],
                true,
                &mut reviewer,
            )?;
            let observed = driver.cdp.call("Runtime.evaluate", json!({"expression":"[window.reviewEvents, window.replacements]", "returnByValue":true})).map_err(derr)?;
            let events = observed
                .pointer("/result/value")
                .cloned()
                .unwrap_or_default();
            assert_eq!(reviewer.visual_checks, 1);
            let replay = driver.rehearsal_replay_report()?;
            assert_eq!(replay["external_delivery"], "not_performed_by_replay");
            let status = match (case, outcome) {
                (
                    Case::Review,
                    RecordedSectionOutcome::ReviewRequired {
                        reason: RecordedSectionStop::NoEditableFields,
                        summary: Some(Ok(_)),
                        ..
                    },
                ) => {
                    assert_eq!(events, json!([1, 0]));
                    "review_observed"
                }
                (
                    Case::UnexpectedEditableStep,
                    RecordedSectionOutcome::ReviewRequired {
                        reason: RecordedSectionStop::UnexpectedTransition,
                        ..
                    },
                ) => {
                    assert_eq!(events, json!([1, 0]));
                    "unexpected_step_stopped"
                }
                (
                    Case::ReplaceOnHover,
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::UnsupportedControl),
                ) => {
                    assert_eq!(events, json!([0, 1]));
                    "stale_button_refused"
                }
                (
                    Case::ChangeAnswerOnHover,
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::FieldChanged),
                ) => {
                    assert_eq!(events, json!([0, 0]));
                    assert_eq!(driver.text_value_snapshot("#first")?.value, "Morgan");
                    assert_eq!(driver.inspect_current()?, before);
                    assert!(driver.verify_recorded_field(&entry).is_err());
                    "stale_answer_refused"
                }
                (
                    Case::BlockScriptWrite,
                    RecordedSectionOutcome::Stopped(RecordedSectionStop::ReplayGap),
                ) => {
                    assert_eq!(events, json!([1, 0]));
                    assert!(driver.observed_non_read_requests()? > before_requests);
                    assert!(replay["blocked"]
                        .as_u64()
                        .is_some_and(|blocked| blocked > 0));
                    "write_refused_by_replay"
                }
                _ => {
                    return Err(DriverError(format!(
                        "Unexpected navigation outcome in {name}"
                    )))
                }
            };
            Ok(
                json!({"native_status":status,"events":events,"inventory":reviewer.inventory,"replay":replay}),
            )
        })();
        let closed = driver.execute(&BrowserCommand::Close).is_ok();
        receipts.push(
            json!({"case":name,"result":result.as_ref().map_err(|e|e.to_string()),"closed":closed}),
        );
        if result.is_err() || !closed {
            break;
        }
    }
    crate::rehearsal_capture::write_new(
        &folder,
        "navigation.private.json",
        &serde_json::to_vec_pretty(&receipts).unwrap(),
    )
    .unwrap();
    assert_eq!(receipts.len(), 5, "{receipts:?}");
    assert!(
        receipts
            .iter()
            .all(|receipt| receipt["closed"] == true && receipt["result"].get("Ok").is_some()),
        "{receipts:?}"
    );
}

#[test]
#[ignore = "explicit isolated fictional history archive; scripted native values"]
fn conditional_repeated_history_reaches_its_scoped_review() {
    use waypoint_applications::form_mapping::BrowserCommand;
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    assert_eq!(config.schema, 2);
    assert!(config.replay_manifest.is_some() && config.attachments.is_none());
    let url = "https://restoration-residency.invalid/history.html";
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == url);
    let mut evidence = Value::Null;
    let result = (|| -> Result<(), DriverError> {
        let initial = driver.open(url)?;
        let labels = |form: &LiveForm| {
            form.schema
                .fields
                .iter()
                .map(|field| field.label.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(&initial),
            [
                "Most recent completed employment — Employer",
                "Most recent completed employment — Job title"
            ]
        );
        let first = driver.rehearse_recorded_field_progressive(
            &initial,
            &initial.schema.fields[0].selector,
            "Example Linden Restoration",
            &[],
            |_| Ok(()),
        )?;
        let expanded = first
            .continuation()
            .ok_or(DriverError(
                "The earlier employment controls did not appear".into(),
            ))?
            .clone();
        evidence = json!({"before":labels(&initial),"after":labels(&expanded)});
        assert_eq!(expanded.schema.fields.len(), 5);
        assert!(!expanded.schema.fields[4].required);
        let mut entries = vec![first];
        for (index, value) in [
            (1, "Collections Registrar"),
            (2, "Example Harbor Conservation"),
            (3, "Inventory Technician"),
        ] {
            let field = &expanded.schema.fields[index];
            let prior = entries.iter().collect::<Vec<_>>();
            let entry = driver.rehearse_recorded_field_progressive(
                &expanded,
                &field.selector,
                value,
                &prior,
                |_| Ok(()),
            )?;
            assert_eq!(entry.observed_value(), value);
            assert!(entry.continuation().is_none());
            entries.push(entry);
        }
        assert!(driver
            .text_value_snapshot(&expanded.schema.fields[4].selector)?
            .value
            .is_empty());
        evidence["entries"] = json!(entries.len());
        evidence["withheld_month_empty"] = json!(true);
        let entries = entries.iter().collect::<Vec<_>>();
        let mut reviewer = Reviewer {
            label: "Review employment history",
            intent: RecordedSectionIntent::Review,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let review = driver.advance_recorded_section_planned(
            &expanded,
            &[initial],
            &entries,
            true,
            &mut reviewer,
        )?;
        evidence["review_control_candidates"] = json!(reviewer.inventory);
        evidence["review_callbacks"] = json!(reviewer.visual_checks);
        if let RecordedSectionOutcome::Stopped(reason) = &review {
            evidence["stop_reason"] = json!(reason);
        }
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            form,
            summary: Some(summary),
            document_transition: Some(transition),
            document,
            ..
        } = review
        else {
            return Err(DriverError(
                "The recorded history review was not observed".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_summary(&form, &summary)?;
        driver.verify_recorded_view_document(&document)?;
        evidence["review"] = json!(summary
            .answers()
            .map(|(answer, _)| answer)
            .collect::<Vec<_>>());
        evidence["transition"] = json!(transition);
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "repeated-history.native.private.json",
        &serde_json::to_vec_pretty(&json!({"evidence":evidence,"result":result.as_ref().map_err(|error|error.to_string()),"replay":replay.as_ref().ok(),"closed":closed})).unwrap(),
    )
    .unwrap();
    assert!(closed);
    result.unwrap();
    assert_eq!(evidence["review"].as_array().unwrap().len(), 4);
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
}

#[test]
#[ignore = "explicit isolated fictional replay; adding an item replaces the editor in place"]
fn item_list_forecast_can_land_in_a_new_editor_in_the_same_document() {
    use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};

    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    assert_eq!(config.schema, 2);
    assert!(config.replay_manifest.is_some() && config.attachments.is_none());
    let url = "https://fenland-instruments.invalid/employment.html";
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == url);
    let mut evidence = Value::Null;
    let result = (|| -> Result<(), DriverError> {
        let first = driver.open(url)?;
        assert_eq!(first.schema.fields.len(), 3);
        let mut reviewer = Reviewer {
            label: "Add a previous job",
            intent: RecordedSectionIntent::ItemList,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let mut entries = Vec::new();
        for (field, value) in first.schema.fields.iter().zip([
            "Valley Instrument Works",
            "Tooling Coordinator",
            "2022-10",
        ]) {
            let previous = entries.iter().collect::<Vec<_>>();
            entries.push(driver.rehearse_recorded_field_progressive(
                &first,
                &field.selector,
                value,
                &previous,
                |_| Ok(()),
            )?);
        }
        let before = driver.recorded_view_document(&first)?;
        let previous = entries.iter().collect::<Vec<_>>();
        assert!(matches!(
            driver.advance_recorded_section_planned(
                &first,
                &[],
                &previous[..2],
                true,
                &mut reviewer
            )?,
            RecordedSectionOutcome::Stopped(RecordedSectionStop::RequiredFieldsUnverified)
        ));
        assert_eq!(reviewer.visual_checks, 0);
        let outcome =
            driver.advance_recorded_section_planned(&first, &[], &previous, true, &mut reviewer)?;
        if let RecordedSectionOutcome::ReviewRequired { reason, .. } = &outcome {
            evidence = json!({"unexpected_stop":reason,"visual_checks":reviewer.visual_checks});
        }
        let RecordedSectionOutcome::Advanced {
            form: second,
            document_transition: None,
            read_only_document: None,
            ..
        } = outcome
        else {
            return Err(DriverError("The second editor was not admitted".into()));
        };
        assert_eq!(reviewer.visual_checks, 1);
        assert_eq!(driver.recorded_view_document(&second)?.url(), before.url());
        assert_eq!(second.schema.fields.len(), 3);
        assert!(second
            .schema
            .fields
            .iter()
            .all(|field| field.label.starts_with("Second most recent job that ended")));
        assert!(!second.schema.fields[2].required);
        assert!(driver
            .text_value_snapshot(&second.schema.fields[2].selector)?
            .value
            .is_empty());
        evidence = json!({"editable_next_fields":second.schema.fields.len(),"same_document":true,
                           "visual_checks":reviewer.visual_checks,"optional_month_empty":true});
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "in-page-item-editor.native.private.json",
        &serde_json::to_vec_pretty(&json!({"evidence":evidence,"result":result.as_ref().map_err(|error|error.to_string()),"replay":replay.as_ref().ok(),"closed":closed})).unwrap(),
    )
    .unwrap();
    assert!(closed);
    result.unwrap();
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated archive with an employment list and a native dialog editor"]
fn closed_dialog_list_reaches_scoped_review_after_opening_its_editor() {
    use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};

    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    assert_eq!(config.schema, 2);
    assert!(config.replay_manifest.is_some() && config.attachments.is_none());
    let origin = "https://fictional-cascade-instruments.invalid";
    let first_url = format!("{origin}/first.html");
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == first_url);
    let mut evidence = Value::Null;
    let result = (|| -> Result<(), DriverError> {
        let enter = |driver: &mut CdpDriver, form: &LiveForm, values: &[&str]| {
            let mut captures = Vec::new();
            for (field, value) in form.schema.fields.iter().zip(values) {
                let previous = captures.iter().collect::<Vec<_>>();
                let capture = driver.rehearse_recorded_field_progressive(
                    form,
                    &field.selector,
                    value,
                    &previous,
                    |_| Ok(()),
                )?;
                assert_eq!(capture.observed_value(), *value);
                captures.push(capture);
            }
            Ok::<_, DriverError>(captures)
        };
        let first = driver.open(&first_url)?;
        assert_eq!(first.schema.fields.len(), 2);
        let entries = enter(
            &mut driver,
            &first,
            &["Fictional Fennel Toolroom", "Calibration Associate"],
        )?;
        let mut reviewer = Reviewer {
            label: "View employment entries",
            intent: RecordedSectionIntent::ItemList,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let list_result = driver.advance_recorded_section_planned(
            &first,
            &[],
            &entries.iter().collect::<Vec<_>>(),
            true,
            &mut reviewer,
        )?;
        if let RecordedSectionOutcome::ReviewRequired { reason, form, .. } = &list_result {
            evidence = json!({"list_stop":reason,"list_walls":form.walls});
        }
        let RecordedSectionOutcome::Advanced {
            form: list,
            read_only_document: Some(list_document),
            document_transition: Some(list_transition),
            ..
        } = list_result
        else {
            return Err(DriverError("The employment list was not admitted".into()));
        };
        assert!(list.schema.fields.is_empty() && list.walls.is_empty());
        assert_eq!(list_document.url(), format!("{origin}/entries.html"));
        driver.verify_recorded_view_document(&list_document)?;
        evidence = json!({"list_transition":list_transition});

        reviewer.label = "Add an earlier employment entry";
        reviewer.intent = RecordedSectionIntent::Advance;
        let editor_result =
            driver.advance_recorded_item_list(&list, &list_document, &mut reviewer)?;
        if let RecordedSectionOutcome::ReviewRequired { reason, form, .. } = &editor_result {
            evidence["editor_stop"] = json!({"reason":reason,"walls":form.walls});
        }
        let RecordedSectionOutcome::Advanced {
            form: editor,
            read_only_document: None,
            document_transition: None,
            ..
        } = editor_result
        else {
            return Err(DriverError(
                "The in-page dialog editor was not admitted".into(),
            ));
        };
        assert_eq!(
            driver.recorded_view_document(&editor)?.url(),
            list_document.url()
        );
        assert_eq!(editor.schema.fields.len(), 4);
        assert!(editor.schema.fields[..3].iter().all(|field| field.required));
        assert!(!editor.schema.fields[3].required);
        assert!(editor.schema.fields.iter().all(|field| field
            .label
            .starts_with("Second most recent completed employment")));
        let entries = enter(
            &mut driver,
            &editor,
            &[
                "Fictional Flint Survey Office",
                "Instrument Technician",
                "September",
            ],
        )?;
        let month = entries[2].selected_option().unwrap();
        assert_eq!(month.value, "month-09");
        assert!(driver
            .text_value_snapshot(&editor.schema.fields[3].selector)?
            .value
            .is_empty());
        evidence["editor"] = json!({"fields":4,"month":month,"optional_supervisor_empty":true});

        reviewer.label = "Review employment history";
        reviewer.intent = RecordedSectionIntent::Continue;
        let review = driver.advance_recorded_section_planned(
            &editor,
            &[first],
            &entries.iter().collect::<Vec<_>>(),
            true,
            &mut reviewer,
        )?;
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            form,
            image,
            summary: Some(summary),
            document_transition: Some(review_transition),
            document,
        } = review
        else {
            return Err(DriverError(
                "The archived final review was not observed".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_view_document(&document)?;
        driver.verify_recorded_summary(&form, &summary)?;
        assert_eq!(document.url(), format!("{origin}/review.html"));
        let current = vec!["Most recent completed employment".to_owned()];
        let earlier = vec!["Second most recent completed employment".to_owned()];
        let answers: Vec<_> = summary
            .answers()
            .map(|(answer, _)| {
                (
                    answer.key.sections.clone(),
                    answer.key.label.as_str(),
                    answer.value.as_str(),
                )
            })
            .collect();
        assert_eq!(
            answers,
            [
                (current.clone(), "Organisation", "Fictional Fennel Toolroom"),
                (current, "Job title", "Calibration Associate"),
                (
                    earlier.clone(),
                    "Organisation",
                    "Fictional Flint Survey Office"
                ),
                (earlier.clone(), "Job title", "Instrument Technician"),
                (earlier, "End month", "September"),
            ]
        );
        let digest = crate::rehearsal_capture::write_new(
            &folder,
            "closed-dialog-review.png.b64",
            image.as_bytes(),
        )
        .unwrap();
        evidence["review"] =
            json!({"rows":answers,"transition":review_transition,"image_wire_sha256":digest});
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "closed-dialog-journey.native.private.json",
        &serde_json::to_vec_pretty(&json!({"evidence":evidence,"result":result.as_ref().map_err(|error|error.to_string()),"replay":replay.as_ref().ok(),"closed":closed})).unwrap(),
    ).unwrap();
    assert!(closed);
    result.unwrap();
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated fictional archive for hidden form ownership and visibility"]
fn closed_dialog_visibility_requires_a_separately_owned_form() {
    use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};

    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let origin = "https://dialog-form-ownership.invalid";
    let first_url = format!("{origin}/closed");
    let variants = [
        (
            "closed",
            r#"<dialog><form id=standby><input name=elements aria-label="Future position" required></form></dialog>"#,
            false,
            0,
        ),
        (
            "attribute-hidden",
            r#"<dialog hidden><form><input aria-label="Future position" required></form></dialog>"#,
            false,
            0,
        ),
        (
            "outside-owner",
            r#"<form id=active><input aria-label="Current position"></form><dialog hidden><form><input form=active aria-label="Required current detail" required></form></dialog>"#,
            true,
            1,
        ),
        (
            "outside-image-submit",
            r#"<input type=image form=standby alt="Review item"><dialog><form id=standby><input aria-label="Earlier position" required></form></dialog>"#,
            true,
            0,
        ),
        (
            "rendered-closed",
            r#"<dialog style="display:block"><form><input aria-label="Visible position" required></form></dialog>"#,
            false,
            1,
        ),
        (
            "hidden-while-open",
            r#"<dialog open style="display:none"><form><input aria-label="Open editor position" required></form></dialog>"#,
            true,
            0,
        ),
        (
            "no-form-owner",
            r#"<dialog><input aria-label="Unbound position" required></dialog>"#,
            true,
            0,
        ),
        (
            "other-hidden",
            r#"<form><input aria-label="Hidden active position" required hidden></form>"#,
            true,
            0,
        ),
        (
            "disabled-hidden",
            r#"<form><input aria-label="Future position" required hidden disabled></form>"#,
            false,
            0,
        ),
        (
            "disabled-css-hidden",
            r#"<form><input aria-label="Future position" required disabled style="display:none"></form>"#,
            false,
            0,
        ),
        (
            "disabled-fieldset",
            r#"<form><fieldset disabled hidden><input aria-label="Future position" required></fieldset></form>"#,
            false,
            0,
        ),
        (
            "disabled-fieldset-legend",
            r#"<form><fieldset disabled hidden><legend><input aria-label="Hidden active position" required></legend></fieldset></form>"#,
            true,
            0,
        ),
    ];
    let (mut builder, _) = start_saved_form_fixture(
        &folder.join("ownership-pages"),
        &first_url,
        FormLocation::Page,
        false,
    );
    for (path, html, _, _) in variants {
        let body =
            format!(r#"<!doctype html><link rel=icon href=data:,><h1>Fictional role</h1>{html}"#);
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(&format!("{origin}/{path}"), response).unwrap();
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == first_url);
    let mut observed = Vec::new();
    let result = (|| -> Result<(), DriverError> {
        for (path, _, expected_wall, expected_controls) in variants {
            let form = driver.open(&format!("{origin}/{path}"))?;
            observed.push(
                json!({"state":path,"controls":form.schema.fields.len(),"walls":form.walls,
                "expected_controls":expected_controls,"expected_hidden_wall":expected_wall}),
            );
        }
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "closed-dialog-ownership.native.private.json",
        &serde_json::to_vec_pretty(&json!({"states":observed,"result":result.as_ref().map_err(|error|error.to_string()),"replay":replay.as_ref().ok(),"closed":closed})).unwrap(),
    ).unwrap();
    assert!(closed);
    result.unwrap();
    for row in observed {
        assert_eq!(row["controls"], row["expected_controls"], "{row}");
        let has_hidden_wall = row["walls"]
            .as_array()
            .unwrap()
            .iter()
            .any(|wall| wall == "a required hidden control needs manual review");
        assert_eq!(
            has_hidden_wall,
            row["expected_hidden_wall"].as_bool().unwrap(),
            "{row}"
        );
    }
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated headless archive for distinct tabbed form owners"]
fn inactive_tab_panel_forms_enable_review_without_hiding_active_requirements() {
    use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};

    let (mut config, folder, python) =
        crate::capture_session::qualification::qualification_config();
    let origin = "https://fictional-copper-lens.invalid";
    let first_url = format!("{origin}/roles");
    let form = r#"
      <h1>Experience record</h1>
      <div role="tablist" aria-label="Experience">
        <button type="button" role="tab" id="live-tab" aria-controls="live" aria-selected="true">Active role</button>
        <button type="button" role="tab" id="past-tab" aria-controls="past" aria-selected="false">Prior role</button>
      </div>
      <section role="tabpanel" id="live" aria-labelledby="live-tab">
        <form id="active-form"><fieldset><legend>Active role</legend>
          <label for="employer">Employer</label><input id="employer" required>
        </fieldset></form>
      </section>
      <section role="tabpanel" id="past" aria-labelledby="past-tab" hidden>
        <form><fieldset><legend>Prior role</legend>
          <label for="position">Position</label><input id="position" required>
        </fieldset><button type="button" id="review">Review experience</button></form>
      </section>
      <script>
        const live = document.getElementById('live'), past = document.getElementById('past');
        const liveTab = document.getElementById('live-tab'), pastTab = document.getElementById('past-tab');
        const employer = document.getElementById('employer'), position = document.getElementById('position');
        pastTab.addEventListener('click', () => {
          if (!employer.checkValidity()) return;
          sessionStorage.setItem('employer', employer.value);
          live.hidden = true; past.hidden = false;
          liveTab.setAttribute('aria-selected', 'false'); pastTab.setAttribute('aria-selected', 'true');
        });
        document.getElementById('review').addEventListener('click', () => {
          if (!position.checkValidity()) return;
          sessionStorage.setItem('position', position.value);
          location.assign('review');
        });
      </script>"#;
    let review = r#"
      <h1>Review experience record</h1>
      <section><h2>Active role</h2><table><tr><th scope="row">Employer</th><td id="employer"></td></tr></table></section>
      <section><h2>Prior role</h2><table><tr><th scope="row">Position</th><td id="position"></td></tr></table></section>
      <script>
        for (const id of ['employer', 'position']) document.getElementById(id).textContent = sessionStorage.getItem(id) || '';
      </script>"#;
    let variants = [
        (
            "css-hidden",
            r#"aria-labelledby="past-tab" hidden"#,
            r#"aria-labelledby="past-tab" style="display:none""#,
            false,
            1,
        ),
        (
            "outside-owner",
            r#"id="position" required"#,
            r#"id="position" form="active-form" required"#,
            true,
            1,
        ),
        (
            "wrong-label",
            r#"aria-labelledby="past-tab" hidden"#,
            r#"aria-labelledby="live-tab" hidden"#,
            true,
            1,
        ),
        (
            "wrong-panel",
            r#"aria-controls="past""#,
            r#"aria-controls="live""#,
            true,
            1,
        ),
        (
            "two-selected",
            r#"aria-selected="false""#,
            r#"aria-selected="true""#,
            true,
            1,
        ),
        (
            "multiselect",
            r#"role="tablist""#,
            r#"role="tablist" aria-multiselectable="true""#,
            true,
            1,
        ),
        (
            "hidden-active-tab",
            r#"id="live-tab""#,
            r#"id="live-tab" hidden"#,
            true,
            1,
        ),
        (
            "transparent-selected-panel",
            r#"id="live" aria-labelledby="live-tab""#,
            r#"id="live" aria-labelledby="live-tab" style="opacity:0""#,
            true,
            0,
        ),
        (
            "hidden-active-field",
            r#"id="employer" required"#,
            r#"id="employer" hidden required"#,
            true,
            0,
        ),
        (
            "duplicate-id",
            "</div>",
            r#"</div><span id="past-tab" hidden></span>"#,
            true,
            1,
        ),
    ];
    let (mut builder, _) = start_saved_form_fixture(
        &folder.join("tabpanel-pages"),
        &first_url,
        FormLocation::Page,
        false,
    );
    let pages = [("roles", form.to_owned()), ("review", review.to_owned())]
        .into_iter()
        .chain(variants.iter().map(|(path, original, replacement, _, _)| {
            (*path, form.replacen(original, replacement, 1))
        }));
    for (path, html) in pages {
        let body = format!(r#"<!doctype html><link rel=icon href=data:,>{html}"#);
        let wire = format!("HTTP/1.1 200 Fictional\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let response =
            waypoint_net::read_asset_response(&mut std::io::Cursor::new(wire), "GET", 1024 * 1024)
                .unwrap();
        builder.add(&format!("{origin}/{path}"), response).unwrap();
    }
    let snapshot = builder.finish().unwrap();
    config.schema = 2;
    config.content_root = snapshot.root;
    config.content_files = snapshot.files;
    config.entry = snapshot.entry;
    config.replay_manifest = Some(snapshot.manifest);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == first_url);

    let mut evidence = json!({});
    let result = (|| -> Result<(), DriverError> {
        let first = driver.open(&first_url)?;
        evidence["initial"] = json!({"fields":first.schema.fields.len(),"walls":first.walls});
        if !first.walls.is_empty() || first.schema.fields.len() != 1 {
            return Err(DriverError(
                "The initial tabbed form was not admitted".into(),
            ));
        }
        let first_document = driver.recorded_view_document(&first)?;
        let employer = driver.rehearse_recorded_field(
            &first,
            &first.schema.fields[0].selector,
            "Fictional Cedar Optics",
        )?;
        assert_eq!(employer.observed_value(), "Fictional Cedar Optics");
        let mut reviewer = Reviewer {
            label: "Prior role",
            intent: RecordedSectionIntent::Advance,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        let next = driver.advance_recorded_section_planned(
            &first,
            &[],
            &[&employer],
            true,
            &mut reviewer,
        )?;
        assert!(reviewer.inventory.contains(&("Active role".into(), false)));
        assert!(reviewer.inventory.contains(&("Prior role".into(), true)));
        let RecordedSectionOutcome::Advanced {
            form: prior,
            document_transition: None,
            ..
        } = next
        else {
            evidence["tab_stop"] = match &next {
                RecordedSectionOutcome::Stopped(reason) => json!(reason),
                RecordedSectionOutcome::ReviewRequired { reason, form, .. } => {
                    json!({"reason":reason,"walls":form.walls})
                }
                RecordedSectionOutcome::Advanced { .. } => json!("changed_document"),
            };
            return Err(DriverError("The prior tab was not admitted".into()));
        };
        evidence["prior"] = json!({"fields":prior.schema.fields.len(),"walls":prior.walls});
        driver.verify_recorded_view_document(&first_document)?;
        assert_eq!(prior.schema.fields.len(), 1);
        assert_eq!(prior.schema.fields[0].label, "Prior role — Position");
        let position = driver.rehearse_recorded_field(
            &prior,
            &prior.schema.fields[0].selector,
            "Bench Analyst",
        )?;
        assert_eq!(position.observed_value(), "Bench Analyst");
        reviewer.label = "Review experience";
        reviewer.intent = RecordedSectionIntent::Review;
        let final_review = driver.advance_recorded_section_planned(
            &prior,
            &[first],
            &[&position],
            true,
            &mut reviewer,
        )?;
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            form,
            image,
            summary: Some(summary),
            document_transition: Some(transition),
            document,
        } = final_review
        else {
            return Err(DriverError(
                "The final tabbed review was not observed".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_view_document(&document)?;
        driver.verify_recorded_summary(&form, &summary)?;
        let rows = summary
            .answers()
            .map(|(row, _)| {
                (
                    row.key.sections.join(" / "),
                    row.key.label.as_str(),
                    row.value.as_str(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [
                (
                    "Active role".to_owned(),
                    "Employer",
                    "Fictional Cedar Optics"
                ),
                ("Prior role".to_owned(), "Position", "Bench Analyst"),
            ]
        );
        let image_hash = crate::rehearsal_capture::write_new(
            &folder,
            "tabpanel-review.png.b64",
            image.as_bytes(),
        )
        .unwrap();
        evidence["review"] =
            json!({"rows":rows,"transition":transition,"image_wire_sha256":image_hash});

        let mut observations = Vec::new();
        for (path, _, _, wall, count) in variants {
            let view = driver.open(&format!("{origin}/{path}"))?;
            observations.push(
                json!({"path":path,"walls":view.walls,"controls":view.schema.fields.len(),
                "expected_hidden_wall":wall,"expected_controls":count}),
            );
        }
        evidence["variants"] = json!(observations);
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "tabpanel-ownership.native.private.json",
        &serde_json::to_vec_pretty(
            &json!({"result":result.as_ref().map_err(|error|error.to_string()),
            "closed":closed,"evidence":evidence,"replay":replay.as_ref().ok()}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(closed);
    result.unwrap();
    for row in evidence["variants"].as_array().unwrap() {
        assert_eq!(row["controls"], row["expected_controls"], "{row}");
        let has_hidden_wall = row["walls"]
            .as_array()
            .unwrap()
            .iter()
            .any(|wall| wall == "a required hidden control needs manual review");
        assert_eq!(
            has_hidden_wall,
            row["expected_hidden_wall"].as_bool().unwrap(),
            "{row}"
        );
    }
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["external_delivery"], "not_performed_by_replay");
}

#[test]
#[ignore = "explicit isolated fictional item list with archived destinations"]
fn repeated_item_pages_keep_intermediate_list_and_final_review_distinct() {
    use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
    let (config, folder, python) = crate::capture_session::qualification::qualification_config();
    assert_eq!(config.schema, 2);
    assert!(config.replay_manifest.is_some() && config.attachments.is_none());
    let origin = "https://studio-fellowship.invalid";
    let initial = format!("{origin}/recent.html");
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == initial);
    let mut observed = Value::Null;
    let result = (|| -> Result<(), DriverError> {
        let enter = |driver: &mut CdpDriver, form: &LiveForm, values: [&str; 2]| {
            assert_eq!(form.schema.fields.len(), values.len());
            let mut captures = Vec::new();
            for (field, value) in form.schema.fields.iter().zip(values) {
                let previous = captures.iter().collect::<Vec<_>>();
                captures.push(driver.rehearse_recorded_field_progressive(
                    form,
                    &field.selector,
                    value,
                    &previous,
                    |_| Ok(()),
                )?);
            }
            Ok::<_, DriverError>(captures)
        };
        let first = driver.open(&initial)?;
        let entries = enter(
            &mut driver,
            &first,
            ["Example Craft Foundation", "Program Associate"],
        )?;
        let mut reviewer = Reviewer {
            label: "Open employment list to add an earlier role",
            intent: RecordedSectionIntent::ItemList,
            inventory: Vec::new(),
            visual_checks: 0,
        };
        if std::env::var_os("WAYPOINT_ITEM_LIST_LEGACY_PROBE").is_some() {
            reviewer.intent = RecordedSectionIntent::Continue;
        }
        let landed = driver.advance_recorded_section_planned(
            &first,
            &[],
            &entries.iter().collect::<Vec<_>>(),
            true,
            &mut reviewer,
        )?;
        if reviewer.intent == RecordedSectionIntent::Continue {
            assert!(matches!(
                landed,
                RecordedSectionOutcome::ReviewRequired {
                    reason: RecordedSectionStop::NoEditableFields,
                    ..
                }
            ));
            observed = json!({"legacy_stop":"no_editable_fields"});
            return Ok(());
        }
        let RecordedSectionOutcome::Advanced {
            form: list,
            read_only_document: Some(list_document),
            document_transition: Some(first_proof),
            ..
        } = landed
        else {
            return Err(DriverError(
                "The read-only employment list was not reached".into(),
            ));
        };
        assert!(list.schema.fields.is_empty());
        assert_eq!(list_document.url(), format!("{origin}/role-list.html"));
        driver.verify_recorded_view_document(&list_document)?;
        observed = json!({"list_url":list_document.url(),"to_list":first_proof});
        assert!(first_proof.revisits(std::slice::from_ref(&first_proof)));

        reviewer.label = "Remove saved role";
        reviewer.intent = RecordedSectionIntent::Advance;
        let visual_checks = reviewer.visual_checks;
        let unbound = driver.recorded_view_document(&list)?;
        assert!(matches!(
            driver.advance_recorded_item_list(&list, &unbound, &mut reviewer)?,
            RecordedSectionOutcome::Stopped(RecordedSectionStop::PageNeedsReview)
        ));
        assert!(matches!(
            driver.advance_recorded_item_list(&list, &list_document, &mut reviewer)?,
            RecordedSectionOutcome::Stopped(RecordedSectionStop::UnsupportedControl)
        ));
        assert_eq!(reviewer.visual_checks, visual_checks);
        assert!(reviewer
            .inventory
            .iter()
            .any(|(label, eligible)| label == "Remove saved role" && !eligible));
        observed["removed_refused"] = json!(true);

        reviewer.label = "Add earlier employment";
        let RecordedSectionOutcome::Advanced {
            form: second,
            document_transition: Some(second_proof),
            read_only_document: None,
            ..
        } = driver.advance_recorded_item_list(&list, &list_document, &mut reviewer)?
        else {
            return Err(DriverError("The earlier role form was not reached".into()));
        };
        assert!(!second_proof.revisits(std::slice::from_ref(&first_proof)));
        observed["to_item"] = json!(second_proof);
        assert!(matches!(
            driver.advance_recorded_item_list(&list, &list_document, &mut reviewer)?,
            RecordedSectionOutcome::Stopped(RecordedSectionStop::DocumentChanged)
        ));
        let entries = enter(
            &mut driver,
            &second,
            ["Example Clay Workshop", "Studio Coordinator"],
        )?;
        reviewer.label = "Review fellowship application";
        reviewer.intent = RecordedSectionIntent::Continue;
        let RecordedSectionOutcome::ReviewRequired {
            reason: RecordedSectionStop::NoEditableFields,
            form,
            summary: Some(summary),
            document_transition: Some(review_proof),
            document,
            ..
        } = driver.advance_recorded_section_planned(
            &second,
            &[],
            &entries.iter().collect::<Vec<_>>(),
            true,
            &mut reviewer,
        )?
        else {
            return Err(DriverError(
                "The final fellowship review was not reached".into(),
            ));
        };
        let summary = summary?;
        driver.verify_recorded_view_document(&document)?;
        driver.verify_recorded_summary(&form, &summary)?;
        assert_eq!(document.url(), format!("{origin}/review.html"));
        assert_eq!(driver.read_attribute("body", "data-delivery")?, None);
        let rows = summary
            .answers()
            .map(|(answer, _)| answer)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 4);
        observed["review_rows"] = json!(rows);
        observed["to_review"] = json!(review_proof);
        Ok(())
    })();
    let replay = driver.rehearsal_replay_report();
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    crate::rehearsal_capture::write_new(
        &folder,
        "item-list.native.private.json",
        &serde_json::to_vec_pretty(&json!({
            "observed":observed,"result":result.as_ref().map_err(|error|error.to_string()),
            "replay":replay.as_ref().ok(),"closed":closed,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(closed);
    result.unwrap();
    let replay = replay.unwrap();
    assert_eq!(replay["blocked"], 0);
    assert_eq!(replay["cached_non_read_replies"], 0);
}

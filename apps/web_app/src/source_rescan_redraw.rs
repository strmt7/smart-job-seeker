//! Offline-only mutation between collecting evidence and publishing a proposal.
//! No sleeps, live origins, or modifications to the HTTP response.
use super::{conditional, json, BrowserCommand, BrowserDriver, PacketValue, Value};
use crate::{form_links::CompletedNavigation, form_review_context::CompletedReviewPage};
use waypoint_domain::Sha256Digest;

thread_local! {
    static PENDING: std::cell::Cell<Option<Value>> = const { std::cell::Cell::new(None) };
}

fn scenario() -> Option<String> {
    if !conditional::live_ui::progressive()
        || std::env::var("WAYPOINT_LIVE_REVIEW_UI").as_deref() != Ok("1")
    {
        return None;
    }
    std::env::var("WAYPOINT_PENDING_CHANGE").ok()
}

pub(super) fn stage() -> Option<usize> {
    match scenario().as_deref() {
        Some("remove" | "replace") => Some(1),
        Some("earlier") => Some(2),
        _ => None,
    }
}

pub(super) fn recover() -> bool {
    scenario().as_deref() == Some("replace")
        && std::env::var("WAYPOINT_RECOVER_RESCAN").as_deref() == Ok("1")
}

pub(super) fn terminal_stage() -> Option<usize> {
    stage().filter(|_| !recover())
}

pub(super) fn receipt() -> Option<Value> {
    PENDING.take()
}

/// Change only the selected replay, once its real mapper has proposed
/// the newly revealed field. The normal publication checks run next.
pub(crate) fn after_capture(
    completed: &mut CompletedNavigation,
    page: &CompletedReviewPage,
) -> Result<(), String> {
    let Some(step) = stage() else { return Ok(()) };
    let current = &mut completed.session;
    if current.job_id.as_str() != "grouped-ui"
        || current.url != conditional::live_ui::ENTRY
        || current.visible
        || current.rescan.is_none()
    {
        return Err("Not the isolated progressive review".into());
    }
    let key = conditional::progressive::key();
    let target = key.truth(step);
    if recover()
        && (current
            .rescan
            .as_ref()
            .is_some_and(|guard| guard.requires_selection())
            || current
                .preview
                .schema
                .fields
                .iter()
                .any(|f| f.selector == "#r6"))
    {
        return Ok(());
    }
    if step == 2
        && !current
            .preview
            .schema
            .fields
            .iter()
            .any(|f| f.selector == "#r6")
    {
        return Ok(());
    }
    if !crate::form_links::page_is_current(current, Some(conditional::live_ui::ENTRY)) {
        return Err("Page changed before the scheduled redraw".into());
    }
    let change = scenario().unwrap();
    let mut report = json!({"change":change,"step":step});
    let exact = crate::suggestions::suggest_exact(&current.preview.schema, &key.profile())?;
    report["exact_candidates"] = json!(exact.len());
    super::check_contact_mapping(
        &current.preview,
        &exact,
        page.inference.as_ref(),
        &mut report,
        Some(&target),
    )?;
    let driver = &mut current.driver;
    let before = driver.inspect_current().map_err(|e| e.to_string())?;
    let (width, height) = driver.page_dimensions().map_err(|e| e.to_string())?;
    let image = |driver: &mut waypoint_browser::CdpDriver| {
        driver
            .screenshot_tile(0., 0., width, height)
            .map_err(|e| e.to_string())
    };
    let original = image(driver)?;
    if step == 1 {
        driver
            .change_hidden_address_input(change == "remove")
            .map_err(|e| e.to_string())?;
    } else {
        driver
            .execute(&BrowserCommand::Fill {
                selector: "#r4".into(),
                value: PacketValue::Text("Estonia".into()),
            })
            .map_err(|e| e.to_string())?;
    }
    let changed = image(driver)?;
    let after = driver.inspect_current().map_err(|e| e.to_string())?;
    if (original == changed) != (step == 1)
        || before.schema != after.schema
        || before.hidden_required_review_count() != Some(usize::from(step == 1))
        || after.hidden_required_review_count() != Some(usize::from(change == "replace"))
        || (change == "replace" && before != after)
    {
        return Err("Uncontrolled change during pending review".into());
    }
    report["before"] = json!(Sha256Digest::of(&original).as_str());
    report["after"] = json!(Sha256Digest::of(&changed).as_str());
    PENDING.set(Some(report));
    Ok(())
}

pub(super) fn verify_remaining(
    current: &mut crate::ReviewSession,
    step: usize,
) -> Result<(), String> {
    let target = conditional::progressive::key().truth(step);
    target.verify_untouched(&mut current.driver)?;
    for (selector, _, value) in target.applicant {
        let expected = match (step, selector) {
            (1, "#r9") | (2, "#r6") => "",
            (2, "#r4") => "Estonia",
            _ => value,
        };
        if expected.is_empty() {
            // The unreached question is required. Its blank native value
            // must be observed without asserting that it passes validation.
            if !current
                .driver
                .text_value_snapshot(selector)
                .map_err(|e| e.to_string())?
                .value
                .is_empty()
            {
                return Err("The invalidated proposal reached the next field".into());
            }
        } else {
            current
                .driver
                .verify_text_value(selector, expected)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

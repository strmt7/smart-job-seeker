//! Windows notification-area controller; no application window is created.
use std::{
    sync::atomic::AtomicBool,
    thread::JoinHandle,
    time::{Duration, Instant},
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use winit::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoop},
};

/// Builds the notification-area icon and preserves the actual construction error.
/// # Errors
/// Reports invalid icon pixels or a failure to create the native tray icon.
fn create_tray_icon(menu: &Menu, browser_failed: bool) -> Result<TrayIcon, String> {
    let mut pixels = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let i = (y * 32 + x) * 4;
            let mark = (7..25).contains(&x) && (8..24).contains(&y) && ((x + y) % 10 < 3);
            pixels[i..i + 4].copy_from_slice(if mark {
                &[255, 255, 255, 255]
            } else {
                &[22, 93, 82, 255]
            });
        }
    }
    let image = Icon::from_rgba(pixels, 32, 32)
        .map_err(|error| format!("Could not prepare the notification-area icon: {error}"))?;
    TrayIconBuilder::new()
        .with_tooltip(browser_feedback(browser_failed).1)
        .with_icon(image)
        .with_menu(Box::new((*menu).clone()))
        .build()
        .map_err(|error| format!("Could not create the notification-area icon: {error}"))
}

/// Selects the notification-area action label and tooltip for the most recent browser handoff.
fn browser_feedback(failed: bool) -> (&'static str, &'static str) {
    if failed {
        (
            "Retry opening Smart Jobseeker",
            "Smart Jobseeker — browser could not open; check the default browser and retry",
        )
    } else {
        (
            "Open Smart Jobseeker",
            "Smart Jobseeker — local job workspace",
        )
    }
}

/// Retries opening the workspace and updates the existing notification-area feedback.
fn reopen_browser(url: &str, open: &MenuItem, icon: Option<&TrayIcon>) {
    let (label, tooltip) = browser_feedback(!crate::open_workspace_browser(url));
    open.set_text(label);
    if icon.is_some_and(|icon| icon.set_tooltip(Some(tooltip)).is_err()) {
        eprintln!("Could not update the Smart Jobseeker notification-area tooltip.");
    }
}

/// Returns retained tray initialization and event-loop failures after the loop exits.
/// # Errors
/// Retains a startup failure even when the subsequent event-loop exit succeeds.
fn finish_tray_run(
    initialization_error: Option<String>,
    event_loop_result: Result<(), String>,
) -> Result<(), String> {
    match (initialization_error, event_loop_result) {
        (Some(error), Ok(())) => Err(error),
        (Some(error), Err(loop_error)) => {
            Err(format!("{error}; notification-area loop: {loop_error}"))
        }
        (None, result) => result,
    }
}

/// Runs the desktop tray event loop for the supplied workspace URL and worker, requesting shared
/// shutdown on exit and ending when the worker finishes. A failed initial browser handoff
/// makes the existing Open action a visible retry.
///
/// # Errors
/// Reports event loop, menu or native icon initialization or execution failure.
pub fn run(
    url: String,
    stop: &AtomicBool,
    worker: &JoinHandle<()>,
    browser_failed: bool,
) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let menu = Menu::new();
    let open = MenuItem::new(browser_feedback(browser_failed).0, true, None);
    let quit = MenuItem::new("Exit", true, None);
    menu.append(&open).map_err(|e| e.to_string())?;
    menu.append(&quit).map_err(|e| e.to_string())?;
    let mut icon: Option<TrayIcon> = None;
    let mut shutting_down = false;
    let mut initialization_error = None;
    #[allow(deprecated)]
    let event_loop_result = event_loop
        .run(|event, event_loop| {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(250),
            ));
            if matches!(event, Event::NewEvents(StartCause::Init)) {
                match create_tray_icon(&menu, browser_failed) {
                    Ok(created) => icon = Some(created),
                    Err(error) => {
                        initialization_error = Some(error);
                        crate::request_workspace_stop(stop);
                        shutting_down = true;
                    }
                }
            }
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if event.id == *open.id() && !shutting_down {
                    reopen_browser(&url, &open, icon.as_ref());
                }
                if event.id == *quit.id() {
                    crate::request_workspace_stop(stop);
                    shutting_down = true;
                    quit.set_text("Closing…");
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if !shutting_down
                    && matches!(
                        event,
                        TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    )
                {
                    reopen_browser(&url, &open, icon.as_ref());
                }
            }
            if worker.is_finished() {
                event_loop.exit();
            }
        })
        .map_err(|e| e.to_string());
    drop(icon);
    finish_tray_run(initialization_error, event_loop_result)
}

#[cfg(test)]
mod tests {
    use super::{browser_feedback, finish_tray_run};

    #[test]
    fn browser_handoff_feedback_restores_normal_action_after_retry() {
        let (retry, failure) = browser_feedback(true);
        assert_eq!(retry, "Retry opening Smart Jobseeker");
        assert!(failure.contains("default browser"));
        assert_eq!(browser_feedback(false).0, "Open Smart Jobseeker");
        assert!(!browser_feedback(false).1.contains("retry"));
    }

    #[test]
    fn tray_initialization_failure_survives_clean_worker_shutdown() {
        assert_eq!(finish_tray_run(None, Ok(())), Ok(()));
        assert_eq!(
            finish_tray_run(Some("icon could not be created".into()), Ok(())),
            Err("icon could not be created".into())
        );
        assert_eq!(
            finish_tray_run(None, Err("loop stopped".into())),
            Err("loop stopped".into())
        );
        assert_eq!(
            finish_tray_run(
                Some("icon could not be created".into()),
                Err("loop stopped".into())
            ),
            Err("icon could not be created; notification-area loop: loop stopped".into())
        );
    }
}

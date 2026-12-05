//! Fallible launch for short-lived detached task-slot workers.
use std::{io, thread};

#[cfg(test)]
thread_local! {
    static REJECT_NEXT_LAUNCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn reject_next_launch_for_test() {
    REJECT_NEXT_LAUNCH.with(|flag| flag.set(true));
}

fn reserve_and_launch<T>(
    slot: &mut Option<T>,
    registered: T,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let previous = slot.replace(registered);
    match launch() {
        Ok(()) => Ok(()),
        Err(error) => {
            *slot = previous;
            Err(error)
        }
    }
}

/// Replaces the caller-admitted slot and launches a named detached worker.
/// The caller holds the slot lock and has already checked eligibility.
/// A failed launch restores the previous entry, including a retained result.
///
/// # Errors
/// Returns the OS thread creation error; the new reservation is rolled back.
pub(crate) fn spawn<T>(
    slot: &mut Option<T>,
    registered: T,
    name: &'static str,
    run: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    reserve_and_launch(slot, registered, || launch_named(name, run).map(drop))
}

/// Creates a named worker and returns its join handle.
/// The caller remains responsible for ownership and draining.
///
/// # Errors
/// Returns OS thread creation failure without running the callback.
pub(crate) fn launch_named<R: Send + 'static>(
    name: &'static str,
    run: impl FnOnce() -> R + Send + 'static,
) -> io::Result<thread::JoinHandle<R>> {
    #[cfg(test)]
    if REJECT_NEXT_LAUNCH.with(|flag| flag.replace(false)) {
        return Err(io::Error::other("fixture thread startup refusal"));
    }
    thread::Builder::new().name(name.into()).spawn(run)
}

/// Launches an owned input on a named worker without losing ownership if
/// OS thread creation fails. The accepted worker receives the original input.
///
/// # Errors
/// Returns the unchanged input and thread creation error when no worker started.
pub(crate) fn spawn_with_input<T: Send + 'static, R: Send + 'static>(
    input: T,
    name: &'static str,
    run: impl FnOnce(T) -> R + Send + 'static,
) -> Result<thread::JoinHandle<R>, (T, io::Error)> {
    use std::sync::{Arc, Mutex};
    let input = Arc::new(Mutex::new(Some(input)));
    let worker_input = input.clone();
    match launch_named(name, move || {
        let input = worker_input
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
            .expect("reserved worker input");
        run(input)
    }) {
        Ok(worker) => Ok(worker),
        Err(error) => {
            let input = input
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .take()
                .expect("unstarted worker input");
            Err((input, error))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_worker_returns_original_owned_input_without_running_callback() {
        let input = Box::new(String::from("fictional session"));
        let identity = (&*input) as *const String;
        reject_next_launch_for_test();
        let (recovered, error) =
            spawn_with_input(input, "fixture-session", |_: Box<String>| -> () {
                panic!("unstarted callback")
            })
            .unwrap_err();
        assert_eq!((&*recovered) as *const String, identity);
        assert_eq!(*recovered, "fictional session");
        assert_eq!(error.to_string(), "fixture thread startup refusal");
    }

    #[test]
    fn accepted_worker_receives_owned_input_once() {
        let worker = spawn_with_input(Box::new(9), "fixture-session", |input| *input + 1).unwrap();
        assert_eq!(worker.join().unwrap(), 10);
    }

    #[test]
    fn failed_admission_restores_empty_and_retained_slots() {
        for prior in [None, Some("previous receipt")] {
            let mut slot = prior;
            let result = reserve_and_launch(&mut slot, "new", || {
                Err(io::Error::other("fixture spawn failure"))
            });
            assert!(result.is_err());
            assert_eq!(slot, prior);
        }
    }

    #[test]
    fn successful_admission_replaces_retained_slot() {
        let mut slot = Some("old");
        reserve_and_launch(&mut slot, "new", || Ok(())).unwrap();
        assert_eq!(slot, Some("new"));
    }

    #[test]
    fn named_worker_observes_admission_after_slot_lock() {
        use std::sync::{mpsc, Arc, Mutex};
        let slot = Arc::new(Mutex::new(None));
        let worker_slot = slot.clone();
        let (tx, rx) = mpsc::channel();
        let mut guard = slot.lock().unwrap();
        spawn(&mut guard, "admitted", "fixture-task", move || {
            let mut slot = worker_slot.lock().unwrap();
            assert_eq!(*slot, Some("admitted"));
            *slot = Some("complete");
            tx.send(()).unwrap();
        })
        .unwrap();
        assert_eq!(*guard, Some("admitted"));
        drop(guard);
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(*slot.lock().unwrap(), Some("complete"));
    }
}

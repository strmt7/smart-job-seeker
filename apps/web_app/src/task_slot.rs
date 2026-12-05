//! Fallible launch for short-lived detached task-slot workers.
use std::{io, thread};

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
    reserve_and_launch(slot, registered, || {
        thread::Builder::new()
            .name(name.into())
            .spawn(run)
            .map(drop)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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

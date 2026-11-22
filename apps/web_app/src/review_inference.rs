//! A model task can only serve the review session that started it.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

pub(crate) const ENDED: &str = "The review session ended or changed; inspect the page again";

#[derive(Clone, Default)]
pub(crate) struct Lifetime {
    ended: Arc<AtomicBool>,
}

impl Lifetime {
    pub(crate) fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    pub(crate) fn end_if_orphaned(&self, session: &str, active: Option<&str>) -> bool {
        if Some(session) != active {
            self.ended.store(true, Ordering::Release);
        }
        self.ended()
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if self.ended() {
            return Err(ENDED.into());
        }
        Ok(())
    }

    pub(crate) fn request_guard(&self) -> crate::visual_review::RequestGuard {
        let started = Instant::now();
        let control = self.clone();
        Arc::new(move || {
            control.check()?;
            if started.elapsed() >= Duration::from_secs(15 * 60) {
                return Err("The review model task reached its time limit".into());
            }
            Ok(())
        })
    }
}

//! Bounded, single-result background slot for local advisory inference.
use crate::model_preferences::NativeSelection;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use waypoint_inference::Inference;

/// Select the requested backend once at admission. A failed Strata request
/// never loads a second engine or changes the user's saved model.
pub(crate) enum Backend {
    Native(Option<NativeSelection>),
    Strata,
}

pub const RUN_BUDGET: Duration = Duration::from_secs(600);
const CANCELLED: &str = "History advice was cancelled";

#[derive(Default)]
pub struct Control {
    cancelled: AtomicBool,
    #[cfg(test)]
    transport: Mutex<Option<Arc<AtomicBool>>>,
    progress: Mutex<Value>,
}
impl Control {
    /// Returns whether this advice control has a requested cancellation.
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
    /// Sets this advice control’s cancellation flag and the linked test transport flag when
    /// applicable. Does not join a worker.
    ///
    /// # Errors
    /// Reports unavailable linked test transport state.
    pub fn cancel(&self) -> Result<(), String> {
        self.cancelled.store(true, Ordering::Relaxed);
        #[cfg(test)]
        if let Some(flag) = self
            .transport
            .lock()
            .map_err(|_| "Advice cancellation unavailable")?
            .as_ref()
        {
            flag.store(true, Ordering::Relaxed);
        }
        Ok(())
    }
    #[cfg(test)]
    fn connect(&self, flag: Arc<AtomicBool>) -> Result<(), String> {
        let mut transport = self
            .transport
            .lock()
            .map_err(|_| "Advice cancellation unavailable")?;
        if self.cancelled() {
            flag.store(true, Ordering::Relaxed);
        }
        *transport = Some(flag);
        Ok(())
    }

    #[cfg(any(windows, test))]
    fn request_guard(self: &Arc<Self>, deadline: Instant) -> crate::visual_review::RequestGuard {
        let control = self.clone();
        Arc::new(move || {
            if control.cancelled() {
                return Err(CANCELLED.into());
            }
            if Instant::now() >= deadline {
                return Err("History advice reached its time limit".into());
            }
            Ok(())
        })
    }

    fn finish(&self, result: Result<Value, String>) -> Result<Value, String> {
        result.and_then(|mut advice| {
            if self.cancelled() {
                // Form-wide planning can retain work that has already passed
                // its independent answer check. Single-entry advice is atomic.
                if advice["mode"] != "form" {
                    return Err(CANCELLED.into());
                }
                advice["cancelled"] = json!(true);
            }
            Ok(advice)
        })
    }
    /// Stores the validated processed, total, proposal, manual-review and model-call counters for
    /// this advice operation.
    ///
    /// # Errors
    /// Rejects inconsistent or excessive counters or unavailable progress state.
    pub fn report(
        &self,
        processed: usize,
        total: usize,
        proposals: usize,
        manual: usize,
        calls: usize,
    ) -> Result<(), String> {
        if processed > total
            || total > 200
            || proposals.checked_add(manual) != Some(processed)
            || calls > 32
        {
            return Err("Invalid advice progress counters".into());
        }
        *self
            .progress
            .lock()
            .map_err(|_| "Advice progress unavailable")? = json!({"processed_fields":processed,"total_fields":total,"proposed_fields":proposals,"manual_fields":manual,"model_calls":calls});
        Ok(())
    }
    fn snapshot(&self) -> Result<Value, String> {
        self.progress
            .lock()
            .map(|value| value.clone())
            .map_err(|_| "Advice progress unavailable".into())
    }
}

struct Work {
    id: String,
    binding: Value,
    result: Option<Result<Value, String>>,
    completed: Option<Instant>,
    control: Arc<Control>,
    invalidated: Option<String>,
}
#[derive(Default)]
struct State {
    active: Option<Work>,
    cached: Option<(String, Value, Instant)>,
}
pub struct Slot(Mutex<State>);
impl Slot {
    #[cfg(test)]
    pub(crate) fn set_completed_fixture(&self, id: &str, binding: Value, value: Value) {
        let mut state = self.0.lock().unwrap();
        state.cached = None;
        state.active = Some(Work {
            id: id.into(),
            binding,
            result: Some(Ok(value)),
            completed: Some(Instant::now()),
            control: Arc::new(Control::default()),
            invalidated: None,
        });
    }
    /// Creates an empty advice slot with no active or cached task.
    pub const fn new() -> Self {
        Self(Mutex::new(State {
            active: None,
            cached: None,
        }))
    }
    fn expire(state: &mut State) {
        if state
            .active
            .as_ref()
            .is_some_and(|work| work.invalidated.is_some() && work.result.is_some())
        {
            if let Some(work) = state.active.take() {
                state.cached = Some((
                    work.id,
                    json!({"status":"failed","binding":work.binding,"error":work.invalidated}),
                    Instant::now(),
                ));
            }
        }

        if state
            .active
            .as_ref()
            .and_then(|work| work.completed)
            .is_some_and(|at| at.elapsed() > Duration::from_secs(600))
        {
            state.active = None;
        }
        if state
            .cached
            .as_ref()
            .is_some_and(|(_, _, at)| at.elapsed() > Duration::from_secs(600))
        {
            state.cached = None;
        }
    }
    /// Returns the exact admission binding for `id`, without cloning advice.
    /// # Errors
    /// Returns an error if the slot is unavailable.
    pub fn binding(&self, id: &str) -> Result<Option<Value>, String> {
        let mut state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        Self::expire(&mut state);
        if let Some(work) = state.active.as_ref().filter(|work| work.id == id) {
            return Ok(Some(work.binding.clone()));
        }
        Ok(state
            .cached
            .as_ref()
            .filter(|(key, _, _)| key == id)
            .map(|(_, value, _)| value["binding"].clone()))
    }

    /// Verifies a supplied session and small original admission digest.
    fn check_scope(binding: &Value, scope: Option<(&str, &str)>) -> Result<(), String> {
        if let Some((session, digest)) = scope {
            if binding["session_id"].as_str() != Some(session)
                || binding["request_digest"].as_str() != Some(digest)
            {
                return Err("History advice belongs to a different request".into());
            }
        }
        Ok(())
    }

    /// Returns the active advice task and retained binding after expiring old or invalidated
    /// state. Does not start a task.
    ///
    /// # Errors
    /// Reports unavailable slot state.
    pub fn pending(&self) -> Result<Value, String> {
        let mut state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        Self::expire(&mut state);
        Ok(state.active.as_ref().map_or_else(
            || json!({"active":false}),
            |work| json!({"active":true,"task_id":work.id,"binding":work.binding}),
        ))
    }
    /// Admits the supplied advice action and binding with its existing local model lease, starting
    /// the worker. Does not collect the result.
    ///
    /// # Errors
    /// Rejects unavailable lease, active slot or worker admission failure.
    pub fn start(
        &'static self,
        id: String,
        binding: Value,
        model: Backend,
        action: impl FnOnce(&mut dyn Inference, &Control) -> Result<Value, String> + Send + 'static,
    ) -> Result<(), String> {
        let lease = crate::doc_suggest::lease()?;
        let mut state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        Self::expire(&mut state);
        if state.active.is_some() {
            return Err("Local advice is running or awaiting collection".into());
        }
        let control = Arc::new(Control::default());
        #[cfg(windows)]
        let guard = control.request_guard(Instant::now() + RUN_BUDGET);
        state.active = Some(Work {
            id: id.clone(),
            binding,
            result: None,
            completed: None,
            control: control.clone(),
            invalidated: None,
        });
        drop(state);
        let failed_id = id.clone();
        if std::thread::Builder::new()
            .name("waypoint-history-advice".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    #[cfg(windows)]
                    {
                        let (mut advice, receipt) = match model {
                            Backend::Strata => crate::strata_runtime::history(&*guard, |client| {
                                action(client, &control)
                            }),
                            Backend::Native(choice) => {
                                crate::llama_cpp_runtime::run_guarded(choice, guard, |client| {
                                    action(client, &control)
                                })
                            }
                        }?;
                        advice["inference"] = receipt;
                        Ok(advice)
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = (model, action);
                        Err("Native history advice is available on Windows".into())
                    }
                }))
                .unwrap_or_else(|_| Err("Local advice stopped unexpectedly".into()));
                if let Ok(mut state) = self.0.lock() {
                    drop(lease);
                    if let Some(work) = state.active.as_mut().filter(|work| work.id == id) {
                        work.result = Some(control.finish(result));
                        work.completed = Some(Instant::now());
                    }
                }
            })
            .is_err()
        {
            if let Ok(mut state) = self.0.lock() {
                if state
                    .active
                    .as_ref()
                    .is_some_and(|work| work.id == failed_id)
                {
                    state.active = None;
                }
            }
            return Err("Could not start local advice".into());
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn poll(&self, id: &str) -> Result<Value, String> {
        self.poll_scoped(id, None)
    }

    /// Returns matching active or cached advice for `id` and original scope.
    /// # Errors
    /// Refuses a different request, unavailable work or unavailable slot.
    pub fn poll_scoped(&self, id: &str, scope: Option<(&str, &str)>) -> Result<Value, String> {
        let mut state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        Self::expire(&mut state);
        if let Some(work) = state.active.as_ref().filter(|work| work.id == id) {
            Self::check_scope(&work.binding, scope)?;
            return Ok(match &work.result {
                None => {
                    json!({"status":"running","binding":work.binding,"progress":work.control.snapshot()?,"cancel_requested":work.control.cancelled()})
                }
                Some(Ok(value)) => {
                    json!({"status":"complete","binding":work.binding,"advice":value})
                }
                Some(Err(error)) => json!({"status":"failed","binding":work.binding,"error":error}),
            });
        }
        let (_, value, _) = state
            .cached
            .as_ref()
            .filter(|(key, _, _)| key == id)
            .ok_or("Local advice not found")?;
        Self::check_scope(&value["binding"], scope)?;
        Ok(value.clone())
    }
    /// Marks matching active advice invalidated and requests cancellation; replaces matching
    /// cached success with a bounded failure reason.
    ///
    /// # Errors
    /// Reports unavailable slot or cancellation state.
    pub fn invalidate_session(&self, session: &str, reason: &str) -> Result<(), String> {
        let mut state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        if let Some(work) = state
            .active
            .as_mut()
            .filter(|work| work.binding["session_id"].as_str() == Some(session))
        {
            work.invalidated = Some(reason.chars().take(240).collect());
            work.control.cancel()?;
        }
        if let Some((_, value, _)) = state
            .cached
            .as_mut()
            .filter(|(_, value, _)| value["binding"]["session_id"].as_str() == Some(session))
        {
            *value = json!({"status":"failed","binding":value["binding"],"error":reason.chars().take(240).collect::<String>()});
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn cancel(&self, id: &str) -> Result<(), String> {
        self.cancel_scoped(id, None)
    }
    /// Requests cancellation for the matching active `id` and original scope.
    /// # Errors
    /// Refuses mismatched, settled or unavailable work.
    pub fn cancel_scoped(&self, id: &str, scope: Option<(&str, &str)>) -> Result<(), String> {
        let state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        let work = state
            .active
            .as_ref()
            .filter(|work| work.id == id && work.result.is_none())
            .ok_or("This advice task is no longer running")?;
        Self::check_scope(&work.binding, scope)?;
        work.control.cancel()
    }
    /// Publishes the supplied terminal response for the exact completed or cached task. Refuses
    /// restoration of an invalidated failed result.
    ///
    /// # Errors
    /// Rejects unavailable, unknown or uncollected task or invalidated-result restoration.
    pub fn complete(&self, id: &str, value: Value) -> Result<Value, String> {
        let mut state = self.0.lock().map_err(|_| "Local advice unavailable")?;
        Self::expire(&mut state);
        if state
            .active
            .as_ref()
            .is_some_and(|work| work.id == id && work.result.is_some())
        {
            state.active = None;
            state.cached = Some((id.into(), value.clone(), Instant::now()));
        } else if let Some((_, cached, _)) = state.cached.as_mut().filter(|(key, _, _)| key == id) {
            if cached["status"] == "failed" && value["status"] != "failed" {
                return Err("Invalidated advice cannot be restored".into());
            }
            *cached = value.clone();
        } else {
            return Err("Local advice is not ready for collection".into());
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_errors_and_stale_tasks_cannot_resurrect_private_results() {
        let slot = Slot::new();
        slot.0.lock().unwrap().active = Some(Work {
            id: "old".into(),
            binding: json!({"session":"original"}),
            result: Some(Err("fixture failure".into())),
            completed: Some(Instant::now()),
            control: Arc::new(Control::default()),
            invalidated: None,
        });
        assert_eq!(slot.poll("old").unwrap()["status"], "failed");
        slot.complete("old", json!({"status":"failed","error":"stale context"}))
            .unwrap();
        assert_eq!(slot.poll("old").unwrap()["error"], "stale context");
        assert_eq!(slot.pending().unwrap()["active"], false);
        assert!(slot
            .complete("unknown", json!({"private":"must not persist"}))
            .is_err());
        slot.0.lock().unwrap().cached.as_mut().unwrap().2 =
            Instant::now() - Duration::from_secs(601);
        assert!(slot.poll("old").is_err());
    }
    #[test]
    fn exact_scope_precedes_result_collection_and_cancellation() {
        let slot = Slot::new();
        let control = Arc::new(Control::default());
        let binding =
            json!({"session_id":"original","request_digest":"digest","selectors":["#field"]});
        slot.0.lock().unwrap().active = Some(Work {
            id: "task".into(),
            binding: binding.clone(),
            result: None,
            completed: None,
            control: control.clone(),
            invalidated: None,
        });
        assert_eq!(slot.binding("task").unwrap(), Some(binding.clone()));
        assert_eq!(slot.binding("other").unwrap(), None);
        for wrong in [Some(("other", "digest")), Some(("original", "wrong"))] {
            assert!(slot.poll_scoped("task", wrong).is_err());
            assert!(slot.cancel_scoped("task", wrong).is_err());
            assert!(!control.cancelled());
            assert_eq!(slot.pending().unwrap()["active"], true);
        }
        let scope = Some(("original", "digest"));
        assert_eq!(
            slot.poll_scoped("task", scope).unwrap()["status"],
            "running"
        );
        slot.cancel_scoped("task", scope).unwrap();
        assert!(control.cancelled());
        slot.0.lock().unwrap().active.as_mut().unwrap().result = Some(Ok(json!({"proposals":[]})));
        let result = slot.poll_scoped("task", scope).unwrap();
        assert!(slot
            .poll_scoped("task", Some(("original", "wrong")))
            .is_err());
        assert_eq!(slot.pending().unwrap()["active"], true);
        assert_eq!(slot.complete("task", result.clone()).unwrap(), result);
        assert_eq!(slot.binding("task").unwrap(), Some(binding));
        assert!(slot.poll_scoped("task", Some(("other", "digest"))).is_err());
        assert_eq!(slot.poll_scoped("task", scope).unwrap(), result);
    }

    #[test]
    fn running_task_cannot_be_collected_as_complete() {
        let slot = Slot::new();
        slot.0.lock().unwrap().active = Some(Work {
            id: "current".into(),
            binding: json!({}),
            result: None,
            completed: None,
            control: Arc::new(Control::default()),
            invalidated: None,
        });
        assert_eq!(slot.poll("current").unwrap()["status"], "running");
        assert!(slot
            .complete("current", json!({"status":"complete"}))
            .is_err());
        assert_eq!(slot.pending().unwrap()["active"], true);
    }
    #[test]
    fn cancellation_reaches_transport_and_invalidated_work_cannot_resurrect() {
        let control = Arc::new(Control::default());
        control.cancel().unwrap();
        let transport = Arc::new(AtomicBool::new(false));
        control.connect(transport.clone()).unwrap();
        assert!(transport.load(Ordering::Relaxed));
        assert_eq!(
            control.request_guard(Instant::now() + RUN_BUDGET)().unwrap_err(),
            CANCELLED
        );
        assert!(control.report(1, 1, usize::MAX, 1, 0).is_err());
        let slot = Slot::new();
        let active = Arc::new(Control::default());
        slot.0.lock().unwrap().active = Some(Work {
            id: "running".into(),
            binding: json!({"session_id":"original"}),
            result: None,
            completed: None,
            control: active.clone(),
            invalidated: None,
        });
        assert!(slot.cancel("other").is_err());
        assert!(!active.cancelled());
        slot.invalidate_session("other", "Wrong session").unwrap();
        assert!(!active.cancelled());
        slot.invalidate_session("original", "Profile changed")
            .unwrap();
        assert!(active.cancelled());
        assert_eq!(slot.poll("running").unwrap()["status"], "running");
        {
            let mut state = slot.0.lock().unwrap();
            let work = state.active.as_mut().unwrap();
            work.result = Some(Ok(json!({"private":"must never reappear"})));
            work.completed = Some(Instant::now());
        }
        let result = slot.poll("running").unwrap();
        assert_eq!(result["status"], "failed");
        assert!(!result.to_string().contains("must never"));
        assert_eq!(slot.pending().unwrap()["active"], false);
        assert!(slot
            .complete(
                "running",
                json!({"status":"complete","advice":{"private":"must never"}})
            )
            .is_err());
    }

    #[test]
    fn late_cancellation_keeps_checked_batch_work_and_refuses_single_entry_advice() {
        let control = Arc::new(Control::default());
        assert!(control.request_guard(Instant::now())().is_err());
        assert!(control.request_guard(Instant::now() + RUN_BUDGET)().is_ok());
        control.cancel().unwrap();
        assert_eq!(
            control.finish(Ok(json!({"proposals":[]}))).unwrap_err(),
            CANCELLED
        );
        let checked = json!([{"selector":"#example","semantic_check":{"status":"supported"}}]);
        let partial = control
            .finish(Ok(json!({"mode":"form","proposals":checked})))
            .unwrap();
        assert_eq!(partial["cancelled"], true);
        assert_eq!(partial["proposals"], checked);
        assert_eq!(
            control
                .finish(Err("Cleanup could not be verified".into()))
                .unwrap_err(),
            "Cleanup could not be verified"
        );
    }
}

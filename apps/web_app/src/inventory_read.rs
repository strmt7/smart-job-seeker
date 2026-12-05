//! Owned, cancellable GPU observations for Settings.
use serde_json::Value;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::JoinHandle;

const GPU_PATH: &str = "/api/gpu-status";
const WAITERS: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    Gpu,
}

/// Returns the Settings observation selected by the exact method and path, or None for other
/// requests.
pub fn select(method: &str, path: &str) -> Option<Probe> {
    (method == "GET" && path == GPU_PATH).then_some(Probe::Gpu)
}

/// Returns the selected Settings probe observation using the cancellation flag. The report may
/// represent an unavailable or unsupported observation.
pub fn read_probe(probe: Probe, cancelled: &AtomicBool) -> Result<Value, String> {
    let check = || {
        if cancelled.load(Ordering::Acquire) {
            Err("The Settings check was stopped".into())
        } else {
            Ok(())
        }
    };
    match probe {
        Probe::Gpu => Ok(crate::gpu_resources::probe_status(&check)),
    }
}

struct Job {
    probe: Probe,
    waiters: Vec<usize>,
    cancelled: Arc<AtomicBool>,
    worker: JoinHandle<Result<Value, String>>,
}

#[cfg(test)]
type TestReader = Arc<dyn Fn(&AtomicBool) -> Result<Value, String> + Send + Sync>;

#[derive(Default)]
pub struct Pending {
    #[cfg(test)]
    reader: Option<TestReader>,
    jobs: Vec<Job>,
}

impl Pending {
    #[cfg(test)]
    fn with_reader(reader: TestReader) -> Self {
        Self {
            reader: Some(reader),
            jobs: Vec::new(),
        }
    }

    /// Registers a connection as a waiter for the selected probe, sharing an existing noncancelled
    /// worker when possible and avoiding duplicate waiters.
    ///
    /// # Errors
    /// Reports invalid connection identity, cancelled or full waiter capacity, or worker startup
    /// failure.
    pub fn request(&mut self, probe: Probe, connection: usize) -> Result<(), String> {
        if connection == 0 {
            return Err("Settings connection identity is unavailable".into());
        }
        if let Some(job) = self.jobs.iter_mut().find(|job| job.probe == probe) {
            if job.waiters.contains(&connection) {
                return Ok(());
            }
            if job.cancelled.load(Ordering::Acquire) || job.waiters.len() >= WAITERS {
                return Err("This Settings check is busy. Try again shortly.".into());
            }
            job.waiters.push(connection);
            return Ok(());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        #[cfg(test)]
        let reader = self.reader.clone();
        let worker = std::thread::Builder::new()
            .name("local-settings-check".into())
            .spawn(move || {
                #[cfg(test)]
                if let Some(reader) = reader {
                    return reader(&flag);
                }
                read_probe(probe, &flag)
            })
            .map_err(|_| "The Settings check could not start")?;
        self.jobs.push(Job {
            probe,
            waiters: vec![connection],
            cancelled,
            worker,
        });
        Ok(())
    }

    /// Removes waiters for which the supplied activity predicate is false and requests
    /// cancellation of workers that have no waiters. Does not join workers.
    pub fn retain(&mut self, active: impl Fn(usize) -> bool) {
        for job in &mut self.jobs {
            job.waiters.retain(|id| active(*id));
            if job.waiters.is_empty() {
                job.cancelled.store(true, Ordering::Release);
            }
        }
    }

    /// Joins one finished probe worker and returns its remaining waiter IDs and result. Returns
    /// None when no worker has finished; a worker panic becomes an error result.
    pub fn collect(&mut self) -> Option<(Vec<usize>, Result<Value, String>)> {
        let ready = self.jobs.iter().position(|job| job.worker.is_finished())?;
        let job = self.jobs.swap_remove(ready);
        let result = job
            .worker
            .join()
            .unwrap_or_else(|_| Err("The Settings check stopped unexpectedly".into()));
        Some((job.waiters, result))
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        for job in &self.jobs {
            job.cancelled.store(true, Ordering::Release);
        }
        for job in self.jobs.drain(..) {
            if job.worker.join().is_err() {
                eprintln!("Settings worker stopped unexpectedly during shutdown");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{atomic::AtomicUsize, mpsc};
    use std::time::{Duration, Instant};

    const DEVICE: &str = "Fictional GPU";

    fn collect(pending: &mut Pending) -> (Vec<usize>, Result<Value, String>) {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(result) = pending.collect() {
                return result;
            }
            assert!(
                Instant::now() < end,
                "GPU observation completion deadline exceeded"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    struct Release(Arc<AtomicBool>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }

    #[test]
    fn failed_gpu_observation_is_not_an_empty_success() {
        let mut pending =
            Pending::with_reader(Arc::new(|_| Err("Fictional GPU unavailable".into())));
        pending.request(Probe::Gpu, 1).unwrap();
        let (waiters, outcome) = collect(&mut pending);
        assert_eq!(waiters, [1]);
        assert_eq!(outcome.unwrap_err(), "Fictional GPU unavailable");
    }

    #[test]
    fn one_gpu_observation_serves_bounded_waiters_without_caching_later_reads() {
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let release = Arc::new(AtomicBool::new(false));
        let flag = release.clone();
        let (started, ready) = mpsc::channel();
        let mut pending = Pending::with_reader(Arc::new(move |cancelled| {
            count.fetch_add(1, Ordering::AcqRel);
            let _ = started.send(());
            let end = Instant::now() + Duration::from_secs(2);
            while !flag.load(Ordering::Acquire)
                && !cancelled.load(Ordering::Acquire)
                && Instant::now() < end
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(serde_json::json!({"device": DEVICE}))
        }));
        let _release = Release(release.clone());
        pending.request(Probe::Gpu, 1).unwrap();
        ready.recv_timeout(Duration::from_secs(1)).unwrap();
        pending.request(Probe::Gpu, 1).unwrap();
        for id in 2..=WAITERS {
            pending.request(Probe::Gpu, id).unwrap();
        }
        assert!(pending.request(Probe::Gpu, WAITERS + 1).is_err());
        assert_eq!(calls.load(Ordering::Acquire), 1);
        release.store(true, Ordering::Release);
        let (waiters, result) = collect(&mut pending);
        assert_eq!(waiters, vec![1, 2, 3, 4]);
        assert_eq!(result.unwrap()["device"], DEVICE);
        pending.request(Probe::Gpu, 9).unwrap();
        assert_eq!(collect(&mut pending).0, vec![9]);
        assert_eq!(
            calls.load(Ordering::Acquire),
            2,
            "A completed observation is not a permanent cache"
        );
    }

    #[test]
    fn dropping_settings_owner_cancels_and_joins_the_reader() {
        let (started, ready) = mpsc::channel();
        let (stopped, observed) = mpsc::channel();
        let mut pending = Pending::with_reader(Arc::new(move |cancelled| {
            started.send(()).unwrap();
            let deadline = Instant::now() + Duration::from_secs(4);
            while !cancelled.load(Ordering::Acquire) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            stopped.send(cancelled.load(Ordering::Acquire)).unwrap();
            Err("Settings observation stopped".into())
        }));
        pending.request(Probe::Gpu, 1).unwrap();
        ready.recv_timeout(Duration::from_secs(1)).unwrap();
        let start = Instant::now();
        drop(pending);
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(observed.try_recv().unwrap());
    }

    struct Owner {
        stop: Arc<AtomicBool>,
        release: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }
    impl Drop for Owner {
        fn drop(&mut self) {
            self.release.store(true, Ordering::Release);
            self.stop.store(true, Ordering::Release);
            if let Some(worker) = self.worker.take() {
                let result = worker.join();
                if !std::thread::panicking() {
                    assert!(result.is_ok());
                }
            }
        }
    }
    fn request(port: u16, path: &str) -> TcpStream {
        request_with_body(port, path, None)
    }

    fn request_with_body(port: u16, path: &str, body: Option<&str>) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let method = if body.is_some() { "POST" } else { "GET" };
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fictional-control-token\r\n"
        )
        .unwrap();
        if let Some(body) = body {
            write!(
                stream,
                "Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        } else {
            stream.write_all(b"\r\n").unwrap();
        }
        stream
    }

    fn owner(pending: Pending, release: Arc<AtomicBool>) -> (u16, Owner) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let worker = std::thread::spawn(move || {
            crate::serve_loop_with_fixtures(
                ws,
                listener,
                "fictional-control-token".into(),
                port,
                worker_stop,
                None,
                pending,
            )
        });
        (
            port,
            Owner {
                stop,
                release,
                worker: Some(worker),
            },
        )
    }

    #[test]
    #[ignore = "isolated full owner loop and held GPU observation; no model or browser"]
    fn deferred_gpu_check_keeps_real_control_requests_responsive() {
        let release = Arc::new(AtomicBool::new(false));
        let flag = release.clone();
        let (started, ready) = mpsc::channel();
        let pending = Pending::with_reader(Arc::new(move |cancelled| {
            let _ = started.send(());
            let deadline = Instant::now() + Duration::from_secs(5);
            while !flag.load(Ordering::Acquire)
                && !cancelled.load(Ordering::Acquire)
                && Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(serde_json::json!({"device": DEVICE}))
        }));
        let (port, _owner) = owner(pending, release.clone());
        let mut inventories = vec![request(port, GPU_PATH)];
        ready.recv_timeout(Duration::from_secs(2)).unwrap();
        for _ in 1..WAITERS {
            inventories.push(request(port, GPU_PATH));
        }
        inventories.push(request(port, GPU_PATH));
        for stream in &inventories {
            stream.set_nonblocking(true).unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        // Concurrent arrivals have no guaranteed TCP ordering. Exactly one
        // overflow must be refused before the held metadata can complete.
        let (index, first) = loop {
            assert!(
                Instant::now() < deadline,
                "GPU observation saturation did not return a response"
            );
            let mut found = None;
            for (i, stream) in inventories.iter_mut().enumerate() {
                let mut byte = [0];
                match stream.read(&mut byte) {
                    Ok(1) => {
                        found = Some((i, byte[0]));
                        break;
                    }
                    Ok(_) => panic!("GPU observation connection closed without a refusal"),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => (),
                    Err(error) => panic!("GPU observation read failed: {error}"),
                }
            }
            if let Some(found) = found {
                break found;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let mut refused = inventories.remove(index);
        refused.set_nonblocking(false).unwrap();
        let mut bytes = vec![first];
        refused.read_to_end(&mut bytes).unwrap();
        assert!(bytes.starts_with(b"HTTP/1.1 503"));
        for stream in &inventories {
            stream.set_nonblocking(false).unwrap();
        }
        let mut body = String::new();
        for (path, expected_status, payload, expected_body) in [
            ("/api/model-status", "200", None, "requested_context_tokens"),
            (
                "/api/runtime-start/active",
                "200",
                None,
                r#""task_id":null"#,
            ),
            (
                "/api/runtime-start/cancel",
                "400",
                Some(r#"{"task_id":"fictional-stopped-task"}"#),
                "Native model check not found",
            ),
        ] {
            let start = Instant::now();
            body.clear();
            request_with_body(port, path, payload)
                .read_to_string(&mut body)
                .unwrap();
            assert!(
                start.elapsed() < Duration::from_millis(500),
                "{path} waited for the GPU read"
            );
            assert!(
                body.starts_with(&format!("HTTP/1.1 {expected_status}"))
                    && body.contains(expected_body),
                "Unexpected response at {path}: {body}"
            );
        }
        assert!(!release.load(Ordering::Acquire));
        inventories[0].set_nonblocking(true).unwrap();
        assert!(
            matches!(inventories[0].read(&mut [0;1]),Err(error) if error.kind()==std::io::ErrorKind::WouldBlock)
        );
        inventories[0].set_nonblocking(false).unwrap();
        release.store(true, Ordering::Release);
        for mut inventory in inventories {
            body.clear();
            inventory.read_to_string(&mut body).unwrap();
            assert!(body.starts_with("HTTP/1.1 200"));
            assert!(body.contains(DEVICE));
        }
    }
}

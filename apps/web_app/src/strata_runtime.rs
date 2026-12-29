//! Explicit Windows HIP profile for structured local inference and screenshot review.
use crate::owned_runtime::{launch_piped as launch, WorkerPipes};
use processkit::{Command, ProcessGroup, ProcessGroupOptions, ProcessStdin};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader, DuplexStream};
use waypoint_inference::{CapabilityReport, Inference, InferenceError, UsageReport};

pub(crate) const CONTEXT_TOKENS: u32 = 262_144;
const GIB: u64 = 1024u64.pow(3);
const MIB: u64 = 1024u64.pow(2);

/// Expose only the owned temporary directory to isolated generation tests.
#[cfg(test)]
pub(crate) static OBSERVED_MAPPING: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

#[cfg(test)]
#[path = "strata_exit_qualification.rs"]
pub(crate) mod exit_test;

fn path(key: &str) -> Result<PathBuf, String> {
    let path = std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| format!("Set {key} to an absolute local path"))?;
    if !matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return Err("Use a local Windows drive for Strata".into());
    }
    Ok(path)
}

fn device(sample: &Value, native_placement: bool) -> Result<(u64, u64), String> {
    let card = &sample["adapters"][0];
    if sample["state"] != "sampled"
        || sample["reported_adapters"] != 1
        || card["name"] != "AMD Radeon RX 9070 XT"
    {
        return Err("This Strata profile needs one verified RX 9070 XT adapter".into());
    }
    let used = card["used_bytes"]
        .as_u64()
        .ok_or("Missing dedicated memory usage")?;
    let total = card["total_bytes"]
        .as_u64()
        .ok_or("Missing dedicated memory capacity")?
        .min(16 * GIB);
    if used > total || total == 0 {
        return Err("Invalid dedicated memory measurement".into());
    }
    if !native_placement && used.saturating_add(GIB) > total {
        return Err(format!(
            "Strata requires 1 GiB of dedicated memory in reserve ({} MiB available)",
            total.saturating_sub(used) / MIB
        ));
    }
    Ok((used, total))
}

const WORKER: &str = include_str!("strata_runtime.py");
const CONTROL: &str = include_str!("installed_strata.py");
const CONTROL_PYTHON: &str = "5d4228a6447fbd60653132ca692fbcf1da95c8229b05ad50176f5046b2401e90";
const MUSE_BUILDS: &str = include_str!("../data/muse-builds.json");

/// Match the server before running any code. Only a complete, reviewed
/// Control and engine pair can reach the worker over the private input pipe.
fn verified_control(server: &std::path::Path) -> Result<(Value, std::fs::File), String> {
    let builds: Vec<Value> =
        serde_json::from_str(MUSE_BUILDS).map_err(|_| "The embedded Muse build list is invalid")?;
    for build in builds {
        let digest = build["server_sha256"]
            .as_str()
            .ok_or("Missing Control identity")?;
        if let Ok(file) = crate::llama_cpp_runtime::hold_verified(server, digest) {
            return Ok((build, file));
        }
    }
    Err(
        "Cannot verify this Strata Control build. Check the installation and supported versions."
            .into(),
    )
}

fn matches_build(receipt: &Value, build: &Value) -> bool {
    ["version", "control_version", "engine_sha256"]
        .iter()
        .all(|&key| build[key].is_string() && receipt[key] == build[key])
}

// A UTF-8 prompt and its JSON envelope can be much larger than the answer.
// Match the Python turn reader. The live tokenizer still decides model fit.
const TURN_FRAME_BYTES: usize = CONTEXT_TOKENS as usize * 8;
const RESPONSE_FRAME_BYTES: u64 = 256 * 1024;

struct WorkerSource {
    python: PathBuf,
    config: Value,
    // Keep Control's entry points read-only through Job teardown.
    _held: Option<[std::fs::File; 2]>,
}

fn worker_source(task: &str) -> Result<WorkerSource, String> {
    if let Some(profile) = crate::strata_profile::installed_config()? {
        use crate::llama_cpp_runtime::{canonical_local_dir, hold_verified};
        use std::io::Read;
        if !profile.is_absolute()
            || !profile.has_root()
            || !matches!(profile.components().next(), Some(std::path::Component::Prefix(p))
                if matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
        {
            return Err("Select a local Strata install directory".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&profile)
            .and_then(|f| f.take(65537).read_to_end(&mut bytes))
            .map_err(|_| "Cannot open the selected Strata profile")?;
        let settings: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "Cannot read the selected Strata profile")?;
        let family = crate::strata_profile::family()?;
        if settings["model_name"] != family.registration() {
            return Err("The installed Strata profile identifies a different model".into());
        }
        let control = canonical_local_dir(std::path::Path::new(
            settings["cwd"]
                .as_str()
                .ok_or("Missing Strata Control folder")?,
        ))?;
        let python = control.join("python/python.exe");
        let (build, server) = verified_control(&control.join("serve/server.py"))?;
        let held = [hold_verified(&python, CONTROL_PYTHON)?, server];
        return Ok(WorkerSource {
            python,
            config: json!({"installed":profile, "registration":family.registration(), "build":build,
                "config_sha256":waypoint_domain::sha256_hex(&bytes)}),
            _held: Some(held),
        });
    }
    let python = path("SJS_STRATA_PYTHON")?;
    let engine = path("SJS_STRATA_ENGINE")?;
    let pack = path("SJS_STRATA_PACK")?;
    let vision = if matches!(task, "vision" | "rehearsal" | "workspace")
        && std::env::var_os("SJS_STRATA_VISION_DIR").is_some()
    {
        path("SJS_STRATA_VISION_DIR")?
    } else {
        pack.clone()
    };
    Ok(WorkerSource {
        python,
        config: json!({"engine":engine,"pack":pack,"vision_dir":vision}),
        _held: None,
    })
}

// Windows may briefly retain a child's working directory after its Job drains.
// Retry only inside the task-bound namespace. Never recursively remove the
// outer directory, especially after an ownership check fails.
fn remove_scratch(root: &std::path::Path, task: &str, budget: Duration) -> Result<(), String> {
    let deadline = Instant::now() + budget;
    loop {
        let result = crate::private_inference::cleanup_namespace(root, task).and_then(|()| {
            match std::fs::remove_dir(root) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!(
                    "Strata temporary folder removal failed ({})",
                    e.kind()
                )),
            }
        });
        if result.is_ok() || Instant::now() >= deadline {
            return result;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}
const SCHEMA_HEADER:&str="Return exactly one JSON object conforming to this JSON Schema. Preserve the property names and enum values exactly.";

fn structured_prompt(prompt: &str, schema: &Value) -> String {
    format!("{prompt}\n{SCHEMA_HEADER}\n{schema}")
}

fn turn_line(data: &Value) -> Result<String, String> {
    let line = data.to_string();
    // write_line adds a newline to the serialized request.
    if line.len() >= TURN_FRAME_BYTES {
        return Err("The complete local request exceeds the worker frame".into());
    }
    Ok(line)
}

struct Session<'a> {
    task: &'a str,
    installed: bool,
    allow_image_recovery: bool,
    directory: &'a std::path::Path,
    frames: Vec<Value>,
    runtime: &'a tokio::runtime::Runtime,
    input: ProcessStdin,
    output: BufReader<DuplexStream>,
    check: &'a dyn Fn() -> Result<(), String>,
    count: u64,
    invalid: u64,
    failed: Option<String>,
    observe: &'a dyn Fn(&str, &UsageReport),
}

impl Session<'_> {
    fn image(&mut self, prompt: &str, image: &str, schema: &Value) -> Result<Value, String> {
        use std::io::Write;
        if self.failed.is_some() {
            return Err("The visual session already failed".into());
        }
        (self.check)()?;
        let bytes = screenshot(image)?;
        let digest = waypoint_domain::sha256_hex(&bytes);
        let sequence = self.count + 1;
        let path = self.directory.join(format!("frame-{sequence}.png"));
        std::fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(&bytes))
            .map_err(|_| "Could not stage the local screenshot")?;
        let start = Instant::now();
        let prompt = structured_prompt(prompt, schema);
        let reply = self.exchange(&json!({
            "sequence": sequence, "prompt": prompt, "png_sha256": digest, "png_bytes": bytes.len()
        }));
        if reply.is_ok() {
            std::fs::remove_file(&path).map_err(|_| "Could not release the local screenshot")?;
        }
        let mut reply = reply?;
        let usage = verify_generation(&reply, sequence, start.elapsed(), true, self.installed)?;
        let image_tokens = reply["timing"]["image_tokens"].as_u64().unwrap_or_default();
        if reply["png_sha256"] != digest
            || !is_digest(&reply["rendered_sha256"])
            || reply["invalid_answer"] != false
        {
            return Err("Strata did not confirm the requested image".into());
        }
        let mut frame = json!({"sequence":sequence,"png_sha256":digest,
            "image_base64_sha256":waypoint_domain::sha256_hex(image.as_bytes()),
            "rendered_sha256":reply["rendered_sha256"],
            "image_tokens":image_tokens,"reasoning_tokens":reply["timing"]["reasoning_tokens"],"usage":usage});
        if let Some(count) = reply["timing"].get("continued_prompt_tokens") {
            frame["continued_prompt_tokens"] = count.clone();
        }
        if let Some(recovery) = reply.get("recovery") {
            if !self.allow_image_recovery || !valid_recovery(recovery, &frame) {
                return Err("Invalid Strata image recovery".into());
            }
            frame["recovery"] = recovery.clone();
        }
        self.frames.push(frame);
        self.count = sequence;
        Ok(reply["response"].take())
    }

    fn exchange(&mut self, data: &Value) -> Result<Value, String> {
        #[cfg(debug_assertions)]
        crate::recovery_observation::STRATA_REQUEST
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        (self.check)()?;
        let line = turn_line(data)?;
        let io = async {
            self.input
                .write_line(&line)
                .await
                .map_err(|_| "Cannot write to the Strata worker")?;
            let mut raw = Vec::new();
            (&mut self.output)
                .take(RESPONSE_FRAME_BYTES)
                .read_until(b'\n', &mut raw)
                .await
                .map_err(|_| "Cannot read the Strata worker")?;
            if !raw.ends_with(b"\n") {
                return Err("Strata response missing or incomplete".to_string());
            }
            let reply: Value =
                serde_json::from_slice(&raw).map_err(|_| "Malformed Strata frame")?;
            if let Some(error) = reply["error"].as_str() {
                return Err(error.to_string());
            }
            Ok(reply)
        };
        self.runtime.block_on(async {
            tokio::pin!(io);
            loop {
                tokio::select! {
                    result = &mut io => return result,
                    _ = tokio::time::sleep(Duration::from_millis(100)) => (self.check)()?,
                }
            }
        })
    }

    fn complete_text(
        &mut self,
        schema: &str,
        prompt: &str,
    ) -> Result<(Value, UsageReport), InferenceError> {
        let pair = self.generate(schema, prompt).map_err(|error| {
            self.failed = Some(error.clone());
            InferenceError::RuntimeUnreachable(error)
        })?;
        if pair.0.is_null() {
            return Err(InferenceError::StructuredOutputFailed(
                "Expected one complete JSON object".into(),
            ));
        }
        Ok(pair)
    }

    fn generate(&mut self, schema: &str, prompt: &str) -> Result<(Value, UsageReport), String> {
        let start = Instant::now();
        let reply = self.exchange(&json!({"sequence":self.count+1, "prompt":prompt}))?;
        let usage = verify_generation(
            &reply,
            self.count + 1,
            start.elapsed(),
            false,
            self.installed,
        )?;
        if matches!(self.task, "rehearsal" | "workspace" | "workspace_text") {
            if reply.get("png_sha256").is_some() || reply["timing"].get("image_tokens").is_some() {
                return Err("Unexpected image acknowledgment on a text request".into());
            }
            self.frames
                .push(json!({"sequence":self.count+1,"task":schema,
                "reasoning_tokens":reply["timing"]["reasoning_tokens"],"usage":usage}));
        }
        self.count += 1;
        if reply["invalid_answer"] == true {
            self.invalid += 1;
        }
        (self.observe)(schema, &usage);
        Ok((reply["response"].clone(), usage))
    }
}

fn is_digest(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn screenshot(image: &str) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    if image.is_empty() || image.len() > 4 * 1024 * 1024 {
        return Err("Screenshot missing or too large".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(image)
        .map_err(|_| "Invalid screenshot encoding")?;
    let reader = png::Decoder::new(std::io::Cursor::new(&bytes))
        .read_info()
        .map_err(|_| "Invalid PNG screenshot")?;
    let info = reader.info();
    if info.animation_control.is_some()
        || u64::from(info.width) * u64::from(info.height) > 16_777_216
    {
        return Err("Expected one bounded screenshot".into());
    }
    Ok(bytes)
}

// Called only after the prompt and expanded image counts have been admitted.
fn valid_recovery(recovery: &Value, frame: &Value) -> bool {
    let prompt = frame["usage"]["prompt_tokens"].as_u64().unwrap_or_default();
    let image = frame["image_tokens"].as_u64().unwrap_or_default();
    if !(1..=1024).contains(&image)
        || !(image + 1..=u64::from(CONTEXT_TOKENS) - 4096 - (1024 - image)).contains(&prompt)
    {
        return false;
    }
    let limit = (u64::from(CONTEXT_TOKENS) - prompt - (1024 - image)).min(8192);
    let span = recovery["repeated_tail"].as_u64().unwrap_or_default();
    let period = recovery["period"].as_u64().unwrap_or_default();
    recovery.as_object().is_some_and(|obj| obj.len() == 11)
        && ["sequence", "png_sha256", "rendered_sha256", "image_tokens"]
            .iter()
            .all(|&key| recovery[key] == frame[key])
        && recovery["prompt_tokens"] == prompt
        && recovery["tokens"] == limit
        && (limit / 2 + 1..=limit).contains(&span)
        && (1..=span / 3).contains(&period)
        && ["prefill_ms", "elapsed_ms"].iter().all(|&key| {
            recovery[key]
                .as_f64()
                .is_some_and(|n| n.is_finite() && n > 0.0)
        })
        && recovery["retry_sampling"]
            == json!({"temperature":1,"top_k":20,"top_p":0.95,
            "min_p":0,"penalty_repeat":1,"penalty_present":0,"seed":137})
}

fn verify_generation(
    reply: &Value,
    sequence: u64,
    elapsed: Duration,
    vision: bool,
    installed: bool,
) -> Result<UsageReport, String> {
    let prompt = reply["prompt_tokens"].as_u64().unwrap_or_default();
    let completion = reply["timing"]["tokens"].as_u64().unwrap_or_default();
    let reasoning = reply["timing"]["reasoning_tokens"]
        .as_u64()
        .unwrap_or_default();
    // Control reports the fully expanded image and reserves CTX_SLACK on
    // both supported builds. The earlier Lite pipe reserves a full grid.
    let spare_image_slots = if vision {
        let image = reply["timing"]["image_tokens"].as_u64().unwrap_or_default();
        if !(1..=1024).contains(&image) || image >= prompt {
            return Err("Invalid Strata image token count".into());
        }
        1024 - image
    } else {
        0
    };
    let room = u64::from(CONTEXT_TOKENS).saturating_sub(prompt);
    let limit = if installed {
        room.saturating_sub(8)
    } else {
        let remaining = room.saturating_sub(spare_image_slots);
        if remaining < 4096 {
            return Err("Incomplete Strata output window".into());
        }
        remaining.min(if vision { 8192 } else { 4096 })
    };
    if ((!vision || installed) && reply.get("recovery").is_some())
        || reply["sequence"] != sequence
        || !matches!(
            (reply.get("response"), reply["invalid_answer"].as_bool()),
            (Some(Value::Object(_)), Some(false)) | (Some(Value::Null), Some(true))
        )
        || reply["reasoning_present"] != true
        || prompt == 0
        || !(1..=limit).contains(&completion)
        // Leave room for the closing think token, final response and stop.
        || reasoning == 0 || reasoning > completion.saturating_sub(3)
    {
        return Err("Incomplete or out-of-order Strata generation".into());
    }
    if let Some(native) = reply["timing"].get("continued_prompt_tokens") {
        // A Muse image continuation includes the answer boundary and the
        // reasoning prefix in its second prefill. Do not charge them twice.
        let reserve = (limit / 4).max(512).min(limit / 2);
        if !vision
            || reply.get("recovery").is_some()
            || limit < 1024
            || reasoning != limit - reserve
            || native.as_u64() != Some(prompt + reasoning + 6)
            || completion < reasoning + 9
        {
            return Err("Invalid Muse image continuation".into());
        }
    }
    Ok(UsageReport {
        prompt_tokens: prompt,
        completion_tokens: completion,
        wall_time_ms: elapsed.as_millis() as u64,
    })
}

impl Inference for Session<'_> {
    fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
        Err(InferenceError::ReasoningUnavailable)
    }
    fn generate_structured(
        &mut self,
        schema: &str,
        prompt: &str,
        _tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        if let Some(error) = &self.failed {
            return Err(InferenceError::RuntimeUnreachable(error.clone()));
        }
        let bound;
        let prompt = if matches!(self.task, "workspace" | "workspace_text") {
            if let Some(contract) = waypoint_inference::registered_schema(schema)? {
                bound = structured_prompt(prompt, &contract);
                &bound
            } else {
                prompt
            }
        } else if self.task == "history"
            || (self.task == "rehearsal" && schema.starts_with("history_"))
        {
            bound = history_prompt(schema, prompt)?;
            &bound
        } else {
            prompt
        };
        self.complete_text(schema, prompt)
    }

    fn generate_advice(
        &mut self,
        purpose: &str,
        prompt: &str,
        tokens: u32,
    ) -> Result<Option<(String, UsageReport)>, InferenceError> {
        if !matches!(self.task, "history" | "rehearsal")
            || purpose != "history_classification_recheck"
        {
            return Ok(None);
        }
        let (value, usage) = self.generate_structured("history_form_mapping", prompt, tokens)?;
        Ok(Some((value.to_string(), usage)))
    }

    fn generate_structured_with_schema(
        &mut self,
        name: &str,
        prompt: &str,
        tokens: u32,
        schema: &Value,
    ) -> Result<(Value, UsageReport), InferenceError> {
        // Strata accepts token IDs, not an out-of-band JSON grammar. The
        // caller still validates the object and its citations independently.
        if self.task == "rehearsal" && name.starts_with("history_") {
            if waypoint_inference::registered_schema(name)?.as_ref() != Some(schema) {
                return Err(InferenceError::StructuredOutputFailed(
                    "Unexpected history contract".into(),
                ));
            }
            return self.generate_structured(name, prompt, tokens);
        }
        if matches!(self.task, "workspace" | "workspace_text") {
            if let Some(error) = &self.failed {
                return Err(InferenceError::RuntimeUnreachable(error.clone()));
            }
            return self.complete_text(name, &structured_prompt(prompt, schema));
        }
        self.generate_structured(name, &structured_prompt(prompt, schema), tokens)
    }
}

fn history_prompt(name: &str, prompt: &str) -> Result<String, InferenceError> {
    let schema = waypoint_inference::registered_schema(name)?
        .filter(|_| name.starts_with("history_"))
        .ok_or_else(|| InferenceError::StructuredOutputFailed("Unknown history task".into()))?;
    Ok(structured_prompt(prompt, &schema))
}

/// Share one model load across intent, field mapping, rechecks and answer audits.
/// # Errors
/// Rejects an interrupted session or an incomplete generation or shutdown receipt.
pub(crate) fn history(
    guard: &dyn Fn() -> Result<(), String>,
    operation: impl FnOnce(&mut dyn Inference) -> Result<Value, String>,
) -> Result<(Value, Value), String> {
    let requests = std::cell::RefCell::new(Vec::new());
    let observe = |name: &str, usage: &UsageReport| {
        requests
            .borrow_mut()
            .push(json!({"schema":name,"usage":usage}));
    };
    let (value, mut receipt) = run_session("history", None, guard, &observe, |session| {
        operation(session)
    })?;
    receipt["requests"] = Value::Array(requests.into_inner());
    Ok((value, receipt))
}

/// Generate a single search plan without changing the saved model selection.
pub(crate) fn search(
    prompt: &str,
    cancelled: &AtomicBool,
    stopped: &str,
) -> Result<(Value, Value), String> {
    run("search", cancelled, stopped, &|_, _| {}, |model| {
        model
            .generate_structured("job_search_queries", prompt, 800)
            .map(|pair| pair.0)
            .map_err(|e| e.to_string())
    })
}

/// Keep one verified pack resident for one workflow. No state crosses tasks.
/// # Errors
/// A failed frame, resource guard or shutdown invalidates the entire operation.
pub(crate) fn run<T>(
    task: &str,
    cancelled: &AtomicBool,
    stopped: &str,
    observe: &dyn Fn(&str, &UsageReport),
    operation: impl FnOnce(&mut dyn Inference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    if !matches!(task, "search" | "fit" | "mapping") {
        return Err("Expected a text task".into());
    }
    run_session(
        task,
        None,
        &|| {
            if cancelled.load(Ordering::Acquire) {
                Err(stopped.into())
            } else {
                Ok(())
            }
        },
        observe,
        |session| operation(session),
    )
}

pub(crate) type Transcribe<'a> = dyn FnMut(&str, &str, &Value) -> Result<Value, String> + 'a;

/// One owned worker for alternating form planning and screenshot inspection.
pub(crate) trait FormSession: Inference {
    fn transcribe(&mut self, prompt: &str, image: &str, schema: &Value) -> Result<Value, String>;
}

impl FormSession for Session<'_> {
    fn transcribe(&mut self, prompt: &str, image: &str, schema: &Value) -> Result<Value, String> {
        let result = self.image(prompt, image, schema);
        if let Err(error) = &result {
            self.failed.get_or_insert_with(|| error.clone());
        }
        result
    }
}

impl crate::workspace_inference::WorkspaceModel for Session<'_> {
    fn context(&mut self) -> Result<u32, String> {
        (self.check)()?;
        Ok(CONTEXT_TOKENS)
    }

    fn read_png(
        &mut self,
        prompt: &str,
        image: &str,
        schema: &Value,
        _limit: u32,
    ) -> Result<Value, String> {
        // The worker reserves the complete reasoning and image budget, then
        // the originating consumer verifies the extracted fields independently.
        self.transcribe(prompt, image, schema)
    }
}

/// Keep evidence selection, page reads and factual checks in one bounded
/// session. Text-only jobs verify the saved projector without encoding an image.
pub(crate) fn workspace<T>(
    vision: bool,
    guard: &dyn Fn() -> Result<(), String>,
    operation: impl FnOnce(&mut dyn crate::workspace_inference::WorkspaceModel) -> Result<T, String>,
) -> Result<(T, Value), String> {
    guard()?;
    let task = if vision {
        "workspace"
    } else {
        "workspace_text"
    };
    run_session(task, None, guard, &|_, _| {}, |session| operation(session))
}

/// Verify independent text and visual responses in the same private worker.
/// The result is session evidence only. It cannot certify a saved GGUF pair.
pub(crate) fn check_workspace(guard: &dyn Fn() -> Result<(), String>) -> Result<Value, String> {
    let ((), mut receipt) = workspace(true, guard, |client| {
        let schema = json!({"type":"object","properties":{"reference":{"type":"string"}},
            "required":["reference"],"additionalProperties":false});
        let (value, _) = client.generate_structured_with_schema(
            "workspace_probe", "Copy only the application reference from this fictional record into reference. Postal code 23456. Application reference F-318. Desk 712.", 128, &schema
        ).map_err(|error| error.to_string())?;
        if value != json!({"reference":"F-318"}) {
            return Err(
                "The model did not read the fictional application reference correctly".into(),
            );
        }
        crate::workspace_inference::probe_image(client)
    })?;
    receipt["vision_verified"] = json!(true);
    Ok(receipt)
}

#[cfg(test)]
#[test]
#[ignore = "Requires the explicit Windows HIP workspace profile and the pinned model pack"]
fn workspace_text_and_image_check() {
    assert!(crate::strata_profile::selected(None).unwrap());
    let receipt = check_workspace(&|| Ok(())).unwrap();
    assert_eq!(receipt["engine"], "Strata");
    assert_eq!(receipt["context_tokens"], CONTEXT_TOKENS);
    assert_eq!(receipt["verified_completions"], 2);
    assert_eq!(receipt["frames"][0]["task"], "workspace_probe");
    assert!(is_digest(&receipt["frames"][1]["png_sha256"]));
    assert_eq!(receipt["vision_verified"], true);
    assert_eq!(receipt["stopped"], true);
    println!(
        "Workspace check {} {} {} {}",
        receipt["model"], receipt["version"], receipt["decode_timing"], receipt["profile_sha256"]
    );
}

pub(crate) fn rehearsal<T>(
    attempt: &std::path::Path,
    task: &str,
    guard: &dyn Fn() -> Result<(), String>,
    operation: impl FnOnce(&mut dyn FormSession) -> Result<T, String>,
) -> Result<(T, Value), String> {
    let namespace = crate::private_inference::checked_namespace(attempt, task)?;
    run_session(
        "rehearsal",
        Some(&namespace),
        guard,
        &|_, _| {},
        |session| operation(session),
    )
}

/// Run a screenshot-only workflow under the originating review's lifetime.
/// A lost frame or transport failure invalidates the entire visual result.
pub(crate) fn vision<T>(
    guard: &dyn Fn() -> Result<(), String>,
    operation: impl FnOnce(&mut Transcribe<'_>) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_session("vision", None, guard, &|_, _| {}, |session| {
        operation(&mut |prompt, image, schema| session.transcribe(prompt, image, schema))
    })
}

fn valid_memory_receipt(receipt: &Value, total: u64) -> bool {
    let reserve = crate::runtime_memory::reserve_bytes(total);
    total > 0
        && receipt["total_physical_bytes"] == total
        && receipt["ram_reserve_bytes"] == reserve
        && receipt["minimum_free_ram"]
            .as_u64()
            .is_some_and(|free| crate::runtime_memory::headroom(free, total).is_ok())
}

/// Keep the large worker ceiling when it fits. A text-only workspace
/// session can instead run under the existing 16 GiB Job tier. The worker
/// still checks cold-load headroom, commit and live pressure independently.
/// A warm shared listener is outside this Job and retains its own limits.
fn installed_budget_gib(task: &str, available: u64, total: u64) -> u64 {
    let room = available.saturating_sub(crate::runtime_memory::reserve_bytes(total));
    if task == "workspace_text" && room < 22 * GIB {
        16
    } else {
        22
    }
}

fn rehearsal_budget_gib(available: u64, total: u64, job_cap: u64) -> u64 {
    let room = available
        .saturating_sub(crate::runtime_memory::reserve_bytes(total))
        .min(job_cap);
    if room >= 17 * GIB {
        16
    } else if room >= 13 * GIB {
        12
    } else {
        10
    }
}

fn worker_budget_gib(task: &str) -> Result<u64, String> {
    // The qualification job includes the browser and the build wrapper.
    // Keep their allowance separate from the nested inference job and
    // sample actual host headroom at worker launch, just as the app does.
    #[cfg(test)]
    let job_cap = if task == "rehearsal" {
        std::env::var_os("WAYPOINT_REHEARSAL_JOB_BYTES")
            .map(|cap| {
                cap.to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|&bytes| bytes >= 11 * GIB)
                    .ok_or("Insufficient rehearsal Job capacity")
            })
            .transpose()?
    } else {
        None
    };
    #[cfg(test)]
    if job_cap.is_none() && matches!(task, "mapping" | "vision" | "history" | "rehearsal") {
        match std::env::var("WAYPOINT_STRATA_FORM_BUDGET_GIB").as_deref() {
            Ok("10") => return Ok(10),
            Ok("12") => return Ok(12),
            Ok("16") => return Ok(16),
            _ => {}
        }
    }
    if task != "rehearsal" {
        return Ok(16);
    }
    #[cfg(test)]
    let job_cap = job_cap.unwrap_or(u64::MAX);
    #[cfg(not(test))]
    let job_cap = u64::MAX;
    let mut system = sysinfo::System::new().map_err(|_| "Cannot sample rehearsal memory")?;
    system.refresh_memory();
    Ok(rehearsal_budget_gib(
        system.available_memory(),
        system.total_memory(),
        job_cap,
    ))
}

fn run_session<T>(
    task: &str,
    parent: Option<&std::path::Path>,
    guard: &dyn Fn() -> Result<(), String>,
    observe: &dyn Fn(&str, &UsageReport),
    operation: impl FnOnce(&mut Session<'_>) -> Result<T, String>,
) -> Result<(T, Value), String> {
    #[cfg(debug_assertions)]
    crate::recovery_observation::STRATA_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let deadline = Instant::now()
        + Duration::from_secs(match task {
            "search" | "vision" | "history" => 600,
            "mapping" => 900,
            "workspace" | "workspace_text" => {
                crate::llama_cpp_runtime::DOCUMENT_WORKFLOW_TIMEOUT.as_secs()
            }
            "rehearsal" => crate::recorded_preview::REHEARSAL_SECONDS,
            "fit" => 1440,
            _ => return Err("Unsupported Strata task".into()),
        });
    let source = worker_source(task)?;
    let installed = source.config.get("installed").is_some();
    let python = source.python;
    #[cfg(test)]
    let vision_seed = if matches!(task, "vision" | "rehearsal") {
        let key = if task == "vision" {
            "WAYPOINT_STRATA_VISION_SEED"
        } else {
            "WAYPOINT_STRATA_REHEARSAL_SEED"
        };
        std::env::var_os(key)
            .map(|value| {
                value
                    .to_str()
                    .and_then(|text| text.parse::<std::num::NonZeroU32>().ok())
                    .ok_or("Expected a positive 32-bit vision sampling seed")
            })
            .transpose()?
    } else {
        None
    };
    #[cfg(not(test))]
    let vision_seed: Option<std::num::NonZeroU32> = None;
    let (baseline, total) = device(&crate::gpu_resources::sample(), installed)?;
    // Installed Strata placement accounts for display use. Monitor physical RAM separately.
    let family = crate::strata_profile::family()?;
    // Only the historical standalone pipe needs a client-computed reserve.
    let reserve = (!installed)
        .then(|| baseline.div_ceil(MIB) + if task == "rehearsal" { 3072 } else { 2304 });
    if installed && vision_seed.is_some() {
        return Err("Use the sampler saved in Strata. Remove the trial seed.".into());
    }
    let last = Cell::new(Instant::now());
    let peak = Cell::new(baseline);
    // Keep a shared server outside this Job. Drop our own client on pressure
    // even if its HTTP read is still waiting for a different project's turn.
    let mut system = sysinfo::System::new().map_err(|_| "Cannot read total RAM")?;
    system.refresh_memory();
    let host_total = system.total_memory();
    if crate::runtime_memory::headroom(system.available_memory(), host_total).is_err() {
        return Err("Insufficient RAM to keep 10% of physical memory available".into());
    }
    let system = std::cell::RefCell::new(system);
    let check = || {
        crate::runtime_start::check_shutting_down()?;
        guard()?;
        if Instant::now() >= deadline {
            return Err("Strata workflow deadline reached".into());
        }
        if last.get().elapsed() >= Duration::from_millis(500) {
            let mut sample = system.borrow_mut();
            sample.refresh_memory();
            if sample.total_memory() != host_total
                || crate::runtime_memory::headroom(sample.available_memory(), host_total).is_err()
            {
                return Err("Strata client stopped at the 90% physical RAM ceiling or a change in total RAM".into());
            }
            let (used, capacity) = device(&crate::gpu_resources::sample(), installed)?;
            if total != capacity {
                return Err("GPU capacity changed during inference".into());
            }
            peak.set(peak.get().max(used));
            last.set(Instant::now());
        }
        Ok(())
    };
    // The parent worker can reclaim a rehearsal's private frames even
    // after an abrupt exit. Other workflows own their standalone scratch.
    let mut builder = tempfile::Builder::new();
    builder.prefix("sjs-strata-");
    let root = match parent {
        Some(parent) => builder.tempdir_in(parent),
        None => builder.tempdir(),
    }
    .map_err(|_| "Cannot create the Strata work folder")?;
    let identity = root
        .path()
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Missing Strata work folder identity")?
        .to_owned();
    crate::private_inference::create_namespace(root.path(), &identity)?;
    let scratch = root.path().join("model-runtime");
    let script = scratch.join("strata_runtime.py");
    std::fs::write(&script, WORKER)
        .and_then(|()| std::fs::write(scratch.join("installed_strata.py"), CONTROL))
        .and_then(|_| {
            std::fs::write(
                scratch.join("local_model_worker.py"),
                include_bytes!("local_model_worker.py"),
            )
        })
        .map_err(|_| "Cannot stage the private Strata worker")?;
    check()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let ram_gib = if installed {
        installed_budget_gib(task, system.borrow().available_memory(), host_total)
    } else {
        worker_budget_gib(task)?
    };
    let group =
        ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(ram_gib * GIB))
            .map_err(|e| e.to_string())?;
    let command = Command::new(&python).args(["-I", "-B"]);
    #[cfg(test)]
    let inject = task == "vision" && exit_test::take_request();
    #[cfg(test)]
    let command = if inject {
        command.args(["-c", exit_test::EXIT_AFTER_TOKEN])
    } else {
        command
    };
    let command = command.arg(&script);
    #[cfg(test)]
    let command = if (task == "mapping"
        && std::env::var("WAYPOINT_CANCEL_RESCAN").as_deref() == Ok("1"))
        || (task == "history" && std::env::var("WAYPOINT_DURING_HISTORY").as_deref() == Ok("1"))
    {
        *OBSERVED_MAPPING.lock().unwrap() = Some(root.path().to_owned());
        command.arg("--observe-first-token")
    } else {
        command
    };
    let WorkerPipes {
        input,
        reader,
        terminal,
    } = launch(&runtime, &group, command)?;
    let mut ownership = None;
    let result = (|| {
        let mut input = input.ok_or("Missing Strata input pipe")?;
        // The worker is waiting for configuration. No engine child can exist yet.
        if let Some(namespace) = parent {
            // A Windows virtual environment may already have a Python child.
            let members: Vec<_> = group
                .members_info()
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|member| member.ppid() == Some(std::process::id()))
                .collect();
            let [owner] = members.as_slice() else {
                return Err("Missing unique rehearsal worker".into());
            };
            if owner.exe_name().is_none_or(|name| {
                python
                    .file_name()
                    .is_none_or(|file| !name.eq_ignore_ascii_case(&file.to_string_lossy()))
            }) {
                return Err("Unexpected rehearsal worker identity".into());
            }
            let record = namespace
                .parent()
                .ok_or("Missing rehearsal attempt")?
                .join("model-session.json");
            let created = owner
                .start_time()
                .filter(|v| *v > 0)
                .ok_or("Missing rehearsal creation time")?;
            let metadata = json!({"engine":"Strata","mode":"private","session_state":"starting",
                "pid":owner.pid(),"parent_pid":owner.ppid(),"creation_token":created});
            crate::private_inference::begin_session(&record, &metadata)?;
            ownership = Some((record, metadata));
        }
        let mut config = source.config;
        config["task"] = json!(task);
        config["ram_budget_gib"] = json!(ram_gib);
        if let Some(reserve) = reserve {
            config["reserve_mib"] = json!(reserve);
            config["vision_seed"] = json!(vision_seed);
        }
        runtime
            .block_on(input.write_line(&config.to_string()))
            .map_err(|_| "Cannot start Strata worker")?;
        let mut session = Session {
            installed,
            allow_image_recovery: !installed && task == "rehearsal" && vision_seed.is_none(),
            task,
            directory: &scratch,
            frames: Vec::new(),
            runtime: &runtime,
            input,
            output: BufReader::new(reader),
            check: &check,
            count: 0,
            invalid: 0,
            failed: None,
            observe,
        };
        let result = operation(&mut session);
        if let Some(error) = session.failed {
            return Err(error);
        }
        // A setup failure must survive worker teardown, even with no turns.
        let value = result?;
        let reply = session.exchange(&json!({"finish":true}))?;
        if matches!(task, "rehearsal" | "workspace" | "workspace_text") && session.count == 0 {
            if reply != json!({"unused":true}) {
                return Err("Unexpected unused rehearsal acknowledgment".into());
            }
            return Ok((value, Value::Null));
        }
        let mut receipt = reply["inference"].clone();
        if matches!(task, "vision" | "rehearsal" | "workspace") {
            let recovered: Vec<_> = session
                .frames
                .iter()
                .filter_map(|f| f.get("recovery"))
                .collect();
            if receipt.get("recoveries")
                != (!recovered.is_empty()).then(|| json!(recovered)).as_ref()
            {
                return Err("Strata image recovery record changed".into());
            }
            let total: u64 = session
                .frames
                .iter()
                .filter_map(|frame| frame["image_tokens"].as_u64())
                .sum();
            if session.frames.len() as u64 != session.count
                || receipt["image_tokens"] != total
                || !is_digest(&receipt["vision_sha256"])
                || receipt["vision_device"] != "cpu"
            {
                return Err("Visual generation evidence is incomplete".into());
            }
            receipt["frames"] = Value::Array(session.frames);
        } else if task == "workspace_text" {
            if session.frames.len() as u64 != session.count
                || receipt.get("image_tokens").is_some()
                || receipt.get("vision_sha256").is_some()
            {
                return Err("Unexpected Strata text session evidence".into());
            }
            receipt["frames"] = Value::Array(session.frames);
        }
        let sampling = match vision_seed {
            None if installed => json!({"temperature":1,"top_p":0.95,"top_k":64}),
            None => json!({"temperature":0}),
            Some(seed) => json!({"temperature":1,"top_k":20,"top_p":0.95,"min_p":0,
                "penalty_repeat":1,"penalty_present":0,"seed":seed}),
        };
        if installed
            && (!matches_build(&receipt, &config["build"])
                || receipt["admission_limit"] != 3
                || receipt["connection"] != "shared"
                || receipt["listener_closed"] != false
                || receipt["settings_source"] != "strata"
                || receipt["kv"] != "q8_0"
                || receipt["draft_k"] != 15
                || receipt["backend"] != "HIP"
                || receipt["model"] != family.name()
                || !is_digest(&receipt["draft_sha256"])
                || !is_digest(&receipt["template_sha256"]))
        {
            return Err("Installed Strata session evidence was incomplete".into());
        }
        if receipt["sampling"] != sampling
            || session.count == session.invalid
            || receipt["invalid_completions"] != session.invalid
            || receipt["verified_completions"] != session.count - session.invalid
            || receipt["stopped"] != true
            || receipt["engine"] != "Strata"
            || receipt["ram_budget_gib"] != ram_gib
            || receipt.get("vram_reserve_mib").and_then(Value::as_u64) != reserve
            || !valid_memory_receipt(&receipt, host_total)
            || receipt["context_tokens"] != CONTEXT_TOKENS
            || receipt["reasoning_effort"] != "xhigh"
            || receipt["reasoning_present"] != true
        {
            return Err("Strata inference evidence was incomplete".into());
        }
        Ok((value, receipt))
    })();
    let teardown = || {
        check()?;
        if let Err(error) = &result {
            return Err(error.clone());
        }
        Ok(())
    };
    let output = runtime.block_on(crate::owned_runtime::complete_guarded(
        &group,
        async { Ok(terminal.await) },
        &teardown,
    ));
    #[cfg(test)]
    let exit_image = inject.then(|| std::fs::read_to_string(scratch.join("first-token.sha256")));
    let root = root.keep();
    let drained = crate::owned_runtime::wait_until_drained(&group);
    drop(group);
    drop(runtime);
    let cleanup = drained.and_then(|()| remove_scratch(&root, &identity, Duration::from_secs(3)));
    let evidence = if let Some((path, mut metadata)) = ownership {
        metadata["session_state"] = json!(if cleanup.is_ok() {
            "runtime_closed"
        } else {
            "cleanup_unverified"
        });
        crate::private_inference::persist_session(&path, &metadata)
    } else {
        Ok(())
    };
    if let Err(cleanup) = match (cleanup, evidence) {
        (Err(a), Err(b)) => Err(format!("{a}. {b}")),
        (a, b) => a.and(b),
    } {
        return Err(match output {
            Err(error) => format!("{error}. Strata cleanup: {cleanup}"),
            Ok(_) => cleanup,
        });
    }
    #[cfg(test)]
    if let Some(Ok(digest)) = exit_image {
        exit_test::confirm_drained(digest, &root)?;
    }
    let output = output?
        .map_err(|_| "Strata output reader failed")?
        .map_err(|e| e.to_string())?;
    let (value, mut receipt) = result?;
    if output.code() != Some(0) || output.truncated() || output.timed_out() {
        return Err("Strata worker exit could not be verified".into());
    }
    if receipt.is_null() {
        return Ok((value, json!({"mode":"unused","session_closed":true})));
    }
    let mut identity = json!({"worker":waypoint_domain::Sha256Digest::of(WORKER).as_str(),
        "task":task,"sampling":receipt["sampling"],"schema_header":SCHEMA_HEADER,"engine":receipt["engine_sha256"],"model":receipt["weights_sha256"],
        "ple":receipt["ple_sha256"],"tokenizer":receipt["tokenizer_sha256"],"vision":receipt["vision_sha256"]});
    if installed {
        identity["control"] = json!(waypoint_domain::Sha256Digest::of(CONTROL).as_str());
        identity["template"] = receipt["template_sha256"].clone();
        identity["draft"] = receipt["draft_sha256"].clone();
        for key in [
            "context_tokens",
            "reasoning_effort",
            "draft_k",
            "kv",
            "settings_source",
        ] {
            identity[key] = receipt[key].clone();
        }
    }
    receipt["profile_sha256"] =
        json!(waypoint_domain::Sha256Digest::of(&identity.to_string()).as_str());
    receipt["baseline_gpu_bytes"] = json!(baseline);
    receipt["peak_sampled_gpu_bytes"] = json!(peak.get());
    Ok((value, receipt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muse_build_rejects_mixed_engine_and_control_receipts() {
        let builds: Vec<Value> = serde_json::from_str(MUSE_BUILDS).unwrap();
        assert!(builds.len() >= 2);
        for build in &builds {
            assert!(matches_build(build, build));
            for key in ["engine_sha256", "manifest_sha256", "server_sha256"] {
                assert!(is_digest(&build[key]));
            }
            for key in ["engine_sha256", "control_version", "version"] {
                let mut mismatch = build.clone();
                mismatch[key] = json!("unknown");
                assert!(!matches_build(&mismatch, build));
            }
        }
        assert!(!matches_build(&builds[0], &builds[1]));
        assert!(!matches_build(&Value::Null, &Value::Null));
    }

    #[test]
    fn text_job_tier_uses_headroom_after_the_physical_reserve() {
        let total = 64 * GIB + 3;
        let threshold = total.div_ceil(10) + 22 * GIB;
        assert_eq!(installed_budget_gib("workspace_text", threshold, total), 22);
        assert_eq!(
            installed_budget_gib("workspace_text", threshold - 1, total),
            16
        );
        assert_eq!(installed_budget_gib("workspace", threshold - 1, total), 22);
        assert_eq!(installed_budget_gib("rehearsal", threshold - 1, total), 22);
    }

    #[test]
    fn memory_evidence_is_bound_to_the_actual_host_and_rounds_up() {
        let mut receipt =
            json!({"total_physical_bytes":101,"ram_reserve_bytes":11,"minimum_free_ram":11});
        assert!(valid_memory_receipt(&receipt, 101));
        assert!(!valid_memory_receipt(&receipt, 100));
        receipt["minimum_free_ram"] = json!(10);
        assert!(!valid_memory_receipt(&receipt, 101));
    }

    #[test]
    fn rehearsal_budget_tracks_available_memory_without_changing_other_workflows() {
        for (free, expected) in [
            (0, 10),
            (21 * GIB - 1, 10),
            (21 * GIB, 12),
            (25 * GIB - 1, 12),
            (25 * GIB, 16),
            (u64::MAX, 16),
        ] {
            assert_eq!(rehearsal_budget_gib(free, 80 * GIB, u64::MAX), expected);
        }
        for (cap, expected) in [(11, 10), (12, 10), (13, 12), (16, 12), (17, 16)] {
            assert_eq!(
                rehearsal_budget_gib(36 * GIB, 80 * GIB, cap * GIB),
                expected
            );
        }
        assert_eq!(rehearsal_budget_gib(20 * GIB, 80 * GIB, 17 * GIB), 10);
        assert_eq!(worker_budget_gib("search").unwrap(), 16);
        assert_eq!(worker_budget_gib("fit").unwrap(), 16);
    }

    #[test]
    fn scratch_retries_locked_files_but_retains_unowned_data() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = tempfile::Builder::new()
            .prefix("sjs-strata-")
            .tempdir()
            .unwrap();
        let task = root.path().file_name().unwrap().to_str().unwrap();
        crate::private_inference::create_namespace(root.path(), task).unwrap();
        let data = root.path().join("model-runtime").join("fixture");
        std::fs::write(&data, b"fictional").unwrap();
        assert!(remove_scratch(root.path(), "another-task", Duration::ZERO).is_err());
        assert!(data.exists());
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&data)
            .unwrap();
        assert!(remove_scratch(root.path(), task, Duration::ZERO).is_err());
        assert!(data.exists());
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            drop(lock);
        });
        let result = remove_scratch(root.path(), task, Duration::from_secs(2));
        release.join().unwrap();
        result.unwrap();
        assert!(!root.path().exists());
    }

    #[test]
    #[ignore = "uses the configured private Strata worker without loading the model"]
    fn unused_rehearsal_preserves_the_browser_result_and_releases_the_worker() {
        let parent = tempfile::tempdir().unwrap();
        let attempt = parent.path().join("manual");
        std::fs::create_dir(&attempt).unwrap();
        crate::private_inference::create_namespace(&attempt, "manual").unwrap();
        let read = || -> Value {
            serde_json::from_slice(&std::fs::read(attempt.join("model-session.json")).unwrap())
                .unwrap()
        };
        let (result, receipt) = rehearsal(&attempt, "manual", &|| Ok(()), |_| {
            let owner = read();
            assert_eq!(owner["engine"], "Strata");
            assert_eq!(owner["mode"], "private");
            assert_eq!(owner["session_state"], "starting");
            assert_eq!(owner["parent_pid"], std::process::id());
            assert!(processkit::process_is_alive(
                owner["pid"].as_u64().unwrap() as u32,
                owner["creation_token"].as_u64()
            )
            .unwrap());
            Ok("manual")
        })
        .unwrap();
        assert_eq!(result, "manual");
        assert_eq!(receipt, json!({"mode":"unused","session_closed":true}));
        let closed = read();
        assert_eq!(closed["session_state"], "runtime_closed");
        assert!(!processkit::process_is_alive(
            closed["pid"].as_u64().unwrap() as u32,
            closed["creation_token"].as_u64()
        )
        .unwrap());
        assert!(rehearsal(&attempt, "manual", &|| Ok(()), |_| Ok(())).is_err());
        assert_eq!(read(), closed);
        crate::private_inference::cleanup_namespace(&attempt, "manual").unwrap();
        let failed = parent.path().join("failed");
        std::fs::create_dir(&failed).unwrap();
        crate::private_inference::create_namespace(&failed, "failed").unwrap();
        let error = rehearsal::<()>(&failed, "failed", &|| Ok(()), |_| {
            Err("fictional archive unavailable".into())
        })
        .unwrap_err();
        assert_eq!(error, "fictional archive unavailable");
        let state: Value =
            serde_json::from_slice(&std::fs::read(failed.join("model-session.json")).unwrap())
                .unwrap();
        assert_eq!(state["session_state"], "runtime_closed");
        crate::private_inference::cleanup_namespace(&failed, "failed").unwrap();
    }

    #[test]
    fn history_uses_the_registered_decision_contracts_only() {
        for name in [
            "history_section_intent",
            "history_field_mapping",
            "history_form_mapping",
            "history_form_answer_check",
        ] {
            let prompt = history_prompt(name, "two roles").unwrap();
            let schema: Value = serde_json::from_str(prompt.lines().last().unwrap()).unwrap();
            assert_eq!(schema["type"], "object");
            assert_eq!(schema["additionalProperties"], false);
        }
        assert!(history_prompt("history_unknown", "").is_err());
        assert!(history_prompt("cover_letter_draft", "").is_err());
    }

    #[test]
    fn caller_schema_preserves_nested_constraints_and_source_text() {
        let schema = json!({"type":"object","properties":{"evidence":{"type":["string","null"]},
            "basis":{"enum":["direct","unknown"]}},"required":["basis","evidence"],"additionalProperties":false});
        let text = "Compare two excerpts.\nQuoted text: {\"example\":true}";
        let prompt = structured_prompt(text, &schema);
        let (source, tail) = prompt.split_once(SCHEMA_HEADER).unwrap();
        assert_eq!(source.trim_end(), text);
        assert_eq!(serde_json::from_str::<Value>(tail).unwrap(), schema);
    }

    #[test]
    fn prompt_transport_accounts_for_serialization_and_line_terminator() {
        let overhead = json!({"prompt":""}).to_string().len();
        let mut frame = json!({"prompt":"a".repeat(TURN_FRAME_BYTES - overhead - 1)});
        assert_eq!(turn_line(&frame).unwrap().len() + 1, TURN_FRAME_BYTES);
        frame["prompt"] = json!("a".repeat(TURN_FRAME_BYTES - overhead));
        assert!(turn_line(&frame).is_err());
    }

    fn pipe_test_frames() -> [Value; 2] {
        [
            json!({"sequence":1,"prompt":"Αθήνα 東京\n".repeat(20_000)}),
            json!({"sequence":2,"prompt":"second"}),
        ]
    }

    #[test]
    #[ignore = "private child for the two-way pipe regression"]
    fn pipe_child() {
        use std::io::Write;
        assert_eq!(std::env::var("SJS_STRATA_PIPE_TEST").as_deref(), Ok("1"));
        for expected in pipe_test_frames() {
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).unwrap();
            let value: Value = serde_json::from_str(&line).unwrap();
            assert!(value == expected);
            println!("\nreceived-{}", value["sequence"]);
            std::io::stdout().flush().unwrap();
        }
    }

    #[test]
    fn worker_replies_before_input_closes() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let group =
            ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(512 * MIB))
                .unwrap();
        let command = Command::new(std::env::current_exe().unwrap())
            .args([
                "strata_runtime::tests::pipe_child",
                "--ignored",
                "--exact",
                "--nocapture",
            ])
            .env("SJS_STRATA_PIPE_TEST", "1");
        let WorkerPipes {
            input,
            reader,
            terminal,
        } = launch(&runtime, &group, command).unwrap();
        let mut writer = input.unwrap();
        let mut lines = BufReader::new(reader).lines();
        let deadline = Instant::now() + Duration::from_secs(10);
        let result = runtime.block_on(crate::owned_runtime::complete_guarded(
            &group,
            async {
                for value in pipe_test_frames() {
                    writer
                        .write_line(&turn_line(&value).unwrap())
                        .await
                        .unwrap();
                    loop {
                        let line = lines
                            .next_line()
                            .await
                            .unwrap()
                            .expect("worker ended early");
                        if line == format!("received-{}", value["sequence"]) {
                            break;
                        }
                    }
                }
                drop(writer);
                terminal.await.unwrap()
            },
            &|| {
                if Instant::now() < deadline {
                    Ok(())
                } else {
                    Err("No interactive reply".into())
                }
            },
        ));
        assert_eq!(result.unwrap().code(), Some(0));
    }

    #[test]
    fn image_requires_a_bounded_png_and_well_formed_evidence() {
        use base64::Engine as _;
        let bytes = include_bytes!("../tests/fictional-form-vision/baseline.png");
        let encoder = base64::engine::general_purpose::STANDARD;
        assert_eq!(screenshot(&encoder.encode(bytes)).unwrap(), bytes);
        for value in [
            String::new(),
            "??".into(),
            encoder.encode(b"image"),
            "A".repeat(4 * 1024 * 1024 + 1),
        ] {
            assert!(screenshot(&value).is_err());
        }
        assert!(is_digest(&json!(waypoint_domain::sha256_hex(bytes))));
        for value in [Value::Null, json!("0".repeat(63)), json!("z".repeat(64))] {
            assert!(!is_digest(&value));
        }
    }

    #[test]
    fn recovery_requires_the_same_image_prompt_and_a_repeated_length_stop() {
        let frame = json!({"sequence":6,"png_sha256":"a","rendered_sha256":"b",
            "image_tokens":243,"usage":{"prompt_tokens":558}});
        let mut recovery = json!({"sequence":6,"png_sha256":"a","rendered_sha256":"b",
            "image_tokens":243,"prompt_tokens":558,"tokens":8192,"elapsed_ms":20,"prefill_ms":10,
            "repeated_tail":5091,"period":721,"retry_sampling":{"temperature":1,"top_k":20,
            "top_p":0.95,"min_p":0,"penalty_repeat":1,"penalty_present":0,"seed":137}});
        assert!(valid_recovery(&recovery, &frame));
        for (key, value) in [
            ("sequence", json!(5)),
            ("png_sha256", json!("x")),
            ("rendered_sha256", json!("x")),
            ("image_tokens", json!(244)),
            ("prompt_tokens", json!(559)),
            ("tokens", json!(8191)),
            ("period", json!(0)),
            ("period", json!(2000)),
            ("repeated_tail", json!(4096)),
            ("elapsed_ms", json!(0)),
            ("retry_sampling", json!({})),
            ("extra", Value::Null),
        ] {
            let mut changed = recovery.clone();
            changed[key] = value;
            assert!(!valid_recovery(&changed, &frame), "{key}");
        }
        let mut expanded = frame;
        expanded["usage"]["prompt_tokens"] = json!(CONTEXT_TOKENS - 4096 - (1024 - 243));
        recovery["prompt_tokens"] = json!(CONTEXT_TOKENS - 4096 - (1024 - 243));
        recovery["tokens"] = json!(4096);
        recovery["repeated_tail"] = json!(3000);
        assert!(valid_recovery(&recovery, &expanded));
    }

    #[test]
    fn installed_turns_use_the_actual_expanded_prompt_and_strata_slack() {
        let mut reply = json!({"sequence":1,"response":{},"invalid_answer":false,
            "reasoning_present":true,"prompt_tokens":1635,
            "timing":{"tokens":9200,"reasoning_tokens":9000}});
        let check = |frame: &Value, image| verify_generation(frame, 1, Duration::ZERO, image, true);
        assert!(check(&reply, false).is_ok());
        reply["timing"]["image_tokens"] = json!(988);
        reply["prompt_tokens"] = json!(CONTEXT_TOKENS - 9208);
        assert!(check(&reply, true).is_ok());
        reply["prompt_tokens"] = json!(CONTEXT_TOKENS - 9207);
        assert!(check(&reply, true).is_err());
        reply["prompt_tokens"] = json!(CONTEXT_TOKENS - 8200);
        reply["timing"] = json!({"tokens":6181,"image_tokens":988,"reasoning_tokens":6144,
            "continued_prompt_tokens":CONTEXT_TOKENS - 8200 + 6150});
        assert!(check(&reply, true).is_ok());
        reply["timing"]["continued_prompt_tokens"] = json!(CONTEXT_TOKENS - 8200 + 6151);
        assert!(check(&reply, true).is_err());
        reply["prompt_tokens"] = json!(u64::MAX);
        assert!(check(&reply, true).is_err());
    }

    #[test]
    fn legacy_continuation_is_bound_to_the_image_and_answer_budget() {
        let mut reply = json!({"sequence":1,"response":{},"invalid_answer":false,
            "reasoning_present":true,"prompt_tokens":1635,
            "timing":{"tokens":6181,"image_tokens":988,"reasoning_tokens":6144,"continued_prompt_tokens":7785}});
        let check = |frame: &Value| verify_generation(frame, 1, Duration::ZERO, true, false);
        assert_eq!(check(&reply).unwrap().prompt_tokens, 1635);
        for (key, wrong) in [
            ("reasoning_tokens", 6143),
            ("tokens", 6150),
            ("continued_prompt_tokens", 7784),
        ] {
            let mut changed = reply.clone();
            changed["timing"][key] = json!(wrong);
            assert!(check(&changed).is_err());
        }
        reply["timing"] =
            json!({"tokens":3100,"reasoning_tokens":3072,"continued_prompt_tokens":4713});
        assert!(verify_generation(&reply, 1, Duration::ZERO, false, false).is_err());
        reply["timing"]["image_tokens"] = json!(1024);
        reply["prompt_tokens"] = json!(CONTEXT_TOKENS - 4096);
        reply["timing"]["continued_prompt_tokens"] = json!(CONTEXT_TOKENS - 4096 + 3078);
        assert!(check(&reply).is_ok());
        reply["prompt_tokens"] = json!(CONTEXT_TOKENS - 4095);
        assert!(check(&reply).is_err());
    }

    #[test]
    fn generation_rejects_replayed_missing_and_oversized_evidence() {
        let reply = json!({"sequence":2,"response":{},"invalid_answer":false,"reasoning_present":true,"prompt_tokens":12,"timing":{"tokens":128,"reasoning_tokens":90}});
        assert!(verify_generation(&reply, 2, Duration::ZERO, false, false).is_ok());
        for (key, value) in [
            ("sequence", json!(1)),
            ("response", Value::Null),
            ("reasoning_present", json!(false)),
            ("prompt_tokens", json!(CONTEXT_TOKENS - 4095)),
            ("timing", json!({"tokens":4097,"reasoning_tokens":90})),
            ("timing", json!({"tokens":128})),
            ("timing", json!({"tokens":128,"reasoning_tokens":0})),
            ("timing", json!({"tokens":128,"reasoning_tokens":126})),
        ] {
            let mut invalid = reply.clone();
            invalid[key] = value;
            assert!(verify_generation(&invalid, 2, Duration::ZERO, false, false).is_err());
        }
        let mut visual = reply;
        visual["timing"] = json!({"tokens":8192,"image_tokens":512,"reasoning_tokens":8000});
        visual["prompt_tokens"] = json!(CONTEXT_TOKENS - 8192 - 512);
        assert!(verify_generation(&visual, 2, Duration::ZERO, true, false).is_ok());
        visual["prompt_tokens"] = json!(CONTEXT_TOKENS - 8192 - 511);
        assert!(verify_generation(&visual, 2, Duration::ZERO, true, false).is_err());
        visual["prompt_tokens"] = json!(1024);
        visual["timing"]["tokens"] = json!(8193);
        assert!(verify_generation(&visual, 2, Duration::ZERO, true, false).is_err());
    }
    #[test]
    fn device_requires_a_known_single_adapter_and_headroom() {
        let mut sample = json!({"state":"sampled","reported_adapters":1,"adapters":[{"name":"AMD Radeon RX 9070 XT","total_bytes":16*GIB,"used_bytes":15*GIB}]});
        assert!(device(&sample, false).is_ok());
        sample["adapters"][0]["used_bytes"] = json!(15 * GIB + 1);
        assert!(device(&sample, false).is_err());
        assert!(device(&sample, true).is_ok());
        sample["adapters"][0]["used_bytes"] = json!(0);
        sample["reported_adapters"] = json!(2);
        assert!(device(&sample, false).is_err());
    }
}

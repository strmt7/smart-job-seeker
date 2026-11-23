# Fit assessment progress and native call evidence

23 November 2026 · R08 · Windows x64

The job assessment shows its current stage in the existing workspace panel.
The stages include selecting evidence, reading the requirements, checking
qualifications and preferences, checking grouped requirements, auditing the
rubric and finishing after inference. Stop remains available while a model
request is active.

Each fit status response includes the elapsed task time, the active call and
up to 32 completed calls. A sequence number and the omitted count expose gaps
in polling. The wrapper measures elapsed wall time from entry to return. The
native observer records the finish reason, effective context, token counts
and whether reasoning appeared in the response. A call can retain a native
reply and still have an error if output validation fails. The trace retains
these outcomes separately and uses the existing inference guards.

The progress response contains task labels, timings, counters and failure
categories. Model input, generated text and reasoning text are excluded.
The final trace is available through the status endpoint and stays outside
the persisted assessment. The product keeps the most recent terminal result
under the existing collection rules.

The operation boundaries follow the start and end timestamp distinction in the
tracing specification. Native response fields are read through the existing
observer for the pinned server. [OpenTelemetry tracing API](https://opentelemetry.io/docs/specs/otel/trace/api/)
· [llama.cpp b12631 server contract](https://github.com/ggml-org/llama.cpp/blob/b12631/tools/server/README.md)

## Validation

- The Windows app passed 1,000 tests with 439 ignored. Clippy and the canonical
  debug build passed.
- The 21 fit interface tests passed, including stage labels and Stop while a
  check is in progress.
- The bounded trace tests distinguish a native length stop from a successful
  JSON response and verify that prompts and reasoning text are excluded. The
  separate [trace summarizer](../../tools/summarize_fit_progress.py) rejects
  inconsistent chronology and retains work still open in the final sample.
- The headless assessment panel displayed the live status and functional Stop
  control at widths of 1,200, 390 and 320 pixels and browser zoom up to 150%.
  The visual review used settled native viewport captures and the app's two
  stylesheets. The test fixture served only local synthetic content.

## Complete native replay

The unchanged fictional listing and candidate went through the compiled
app's full assessment route. The independent oracle stayed outside the
app. The controller allowed the prior 1,200-second observation budget plus
two admitted 600-second native calls. The task finished in 1,051.98 s.
It saved 55% with a 40–70% range and matched all four criterion judgments,
including the linked work. Both grouped requirements completed on their
first attempts. The result kept the possible conflict visible.

Eight native calls returned with observed reasoning, natural stops and
65,536 context tokens. The owned llama.cpp `b12631` session used
`xhigh` on Vulkan. The trace contained all eight call records.

| Stage | Calls | Elapsed seconds |
| --- | ---: | ---: |
| Build rubric | 1 | 366.27 |
| Audit listed requirements | 1 | 26.42 |
| Search for evidence of unknown requirements | 1 | 22.00 |
| Check qualifications | 1 | 191.52 |
| Check quoted evidence | 1 | 111.31 |
| Check grouped requirements | 2 | 237.89 |
| Audit overlapping criteria | 1 | 58.68 |

The app shut down gracefully and its listener closed. The process tree
peaked at 16.69 GiB of Job commit, and the native monitor sampled at least
7.85 GiB of available RAM under the 6 GiB reserve. A fresh app launch
retained the same current assessment and found an empty task queue. The
earlier timed-out trial remains part of the record. Repeated assessment
runs are needed to characterize completion time.

## Retained comparison

The comparison and native replay used the same frozen input, oracle and
source snapshot before the comparison harness cleanup change. The isolated
comparison profile rebuilt its Rust dependencies as part of setup. The
owned Ollama session stopped during admission with 7,586 MiB of
available RAM. Its existing floor is 8,192 MiB. The session recorded
process exit and listener release before the fit worker started. This
trial produced no score. The source-bound native result qualifies one
complete case. A matched score and broader parity remain open.

The comparison fixture now records an admission failure before returning
it. It removes an owned namespace after admission has confirmed cleanup
and retains it when process exit is unverified. A focused regression
exercised both branches. Keep the 8 GiB legacy floor for the next replay.
The failed trial's observed physical footprint and a 512 MiB allowance
give a local test preflight of approximately 27.24 GiB of free RAM for
that same configuration. This is a measurement for this host and trial.

The closing audit found zero matching processes, scheduled tasks, startup
entries and resident comparison models. Available physical RAM was
26.12 GiB. CIM service inventory was unavailable. The readable service
registry and new monitored firewall records contained zero matching
entries. The app and browser qualification profiles were removed.

| Private receipt | SHA-256 |
| --- | --- |
| Windows app validation | `44191b95d76c22ae8679c7c467c9b4f635fc50e0ccb4e509e613ab9a84ed47b2` |
| Native controller and stage trace | `28b7b79064109bf4a45151b6a355611062f31e6c643de6495b19919844c2c604` · `a57354397ca314dac7a4f9863aab2f403a72b823d46308af3bb674e2ccac7fa7` |
| Independent grade and app restart | `8fc35971b339f55de9469b592d1251b7e8375094b00fd8e0ddc40e019dca3959` · `08136d7f9cdac490efbc3839b3f946380b76da573fad60817612610353324971` |
| Matched comparison attempt and admission evidence | `425b5405341c390d7b87ee35e4c3a8e6eb3ab81dbef19f85aab2db007d923cd5` · `2905748b2d665255bec0dbe9ab804933ce37485bed16d7573dc8d29249360cf8` |
| Comparison cleanup regression and Clippy | `f9b0c923bda7dd5d771076ca0d46eae6cd497497f3074de50c7ed17e394bc0b3` |
| Headless status layout and process containment | `67e96ff277a51b6baca4cfed478713f38b31c7e93eb695d0221c5c6028936dd4` · `58e80cfb17bd1b9300e9174a1c9a9b0cde7597502727ff045fe3211706d18c14` |
| Final host observations | `2a14b420a246d5f8e0ae57637bae9dd7929ffaff39cd7d777751c02988bc5c56` · `ad2b936b3b50c199fb06d663e05b6753a7000dbb31a0d85d8fa0d7a4d5b6a447` |
| Native research captures | `b76f0b9ed16a8d450b2d2cc4154b50b122dea347f2d38ebe66c7ccf199ffcb6e` · `6a29efd713ded4746023bd2060d244131e240b7e5b3480c74ba9bc8809f8f5b3` |

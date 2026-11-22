# Native model mapping during form inspection

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Form inspection now selects the saved native profile through the normal
workspace route. It inspects the page first and takes the model lease only
when there are controls eligible for mapping. The existing field rules and
reviewed lessons run inside the same owned 64K model session. The worker
rechecks the current form and destination before transferring the browser
and preview to the workspace owner.

An unavailable model produces the existing exact-label review with a reason.
A teardown failure stops the inspection and surfaces the cleanup error.
Requests recheck the Stop signal and the mapping deadline. The final receipt
records the effective profile and the count of responses with validated
native reasoning, token accounting and stop status. Those counts track
responses at the transport layer. The form planner separately checks the
meaning of each result and its candidate facts.

The previous adapter and its fixture entry points remain available for
comparison. The migration covers the read-only planning stage. Page-level
visual advice, controls after handoff and saved multi-step rehearsals have
their own runtime callers that still need migration and qualification.

## Headless qualification

An isolated AppContainer browser opened a hash-bound fictional page with
four blank controls. The two email inputs had identical labels in separate
applicant and referee sections. The independent oracle expected the
provided given name and applicant email to be proposed. The referee email
and portfolio URL had no supporting facts.

The shared production mapping stage used llama.cpp `b12631` with the Qwen
3.8 27B `UD-Q3_K_XL` model on `Vulkan0`. The receipt verified 65,536 tokens,
`xhigh` effort, one native completion and runtime teardown. The test found
the two expected suggestions and no other mappings. A fresh DOM inspection
matched the earlier schema and warnings. Native readback found all four
values still empty. The same fixture also checked a blocked inspection and
a Stop received before model admission. The browser closed explicitly.

The first run stopped at `profile_folder_mismatch` before the browser or
model started. The test controller had redirected `LOCALAPPDATA` away from
the actual Windows AppContainer location. The repeat retained that Windows
path and passed with the same compiled test executable and HTML bytes. Zero
applications and emails were sent during either run.

This run exercised actual browser observations, the shared mapping stage
and final DOM readback on one fixture. Public route coverage, visual
transcription, model cancellation during this workflow and matched legacy
and native results remain open.

## Build and host measurements

The Windows build, formatting, warnings-denied Clippy and 21 focused form
tests passed. The full workspace passed 1,538 tests with 660 ignored. The
explicit native qualification passed separately. The compiled sources and
test execution were bound to the same 758 source files. Scoped source
navigation initially picked the system's Python 3.15, which lacked the
indexed tool installation. The searches succeeded with the existing pinned
Python 3.13 environment.

The passing fixture took 69.473 seconds. Its 137 RAM samples reached a low
of 14.38 GiB available host RAM. Peak test Job commit was 16.77 GiB. The
closing snapshot showed 31.11 GiB available, zero matching processes,
scheduled tasks and startup entries, and zero resident Ollama models. No
isolated browser recovery receipts or temporary model profile directories
remained from these tests. Windows service inventory was unavailable. The
registry fallback found no matches among 889 service image entries and 241
DLL paths, with four service keys inaccessible. The firewall log recorded no
new event 2099 entries.

| Checked artifact | SHA-256 |
| --- | --- |
| Compiled Windows app | `52dc9a9243bf4103755e6026a979886eb1ffaf6b79ef9c177339529a5569b903` |
| Compiled qualification test | `103933a756ff6af418cbc18c3824e0e288e620a1448b41759ef124ba453e54fc` |
| Frozen form HTML | `3378ca3e1df503d95c53567268a46013287eac8598c964b22923fd8d79c75c41` |
| Independent oracle | `6426cee6c72114a8d805eb3aa8e0930b01a5b825dfb955cf2824409b3ab55955` |
| Passing native test output | `8637350eef32e44f97cd8129a813447af6bffbdc480df57108c3f8325daeeade` |

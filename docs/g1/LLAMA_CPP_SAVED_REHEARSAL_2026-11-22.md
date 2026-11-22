# Saved-form rehearsal with llama.cpp

The normal saved-form API starts one app-owned llama.cpp session for the whole
rehearsal. Field mapping, dialog and section planning, screenshot transcription
and final review use that session. Native DOM checks, independent screenshot
comparisons and the archived browser's isolation still govern each action.
The worker can retain a read-only preview if model admission fails before the
actor starts. A failure after it starts yields that run's result and evidence.

The model's runtime files live inside the attempt's verified ownership
directory. The worker records the PID, creation identity and parent before
using the listener. The completion receipt follows verified process exit, port
release and profile removal. The existing saved-run recovery verifies ownership
before removing remaining scratch after an interruption.

## Windows qualification

The compiled app opened a frozen Spanish fictional application through the
normal saved-form endpoint. It used the archived page, its existing independent
answer oracle, the reviewed Qwen 3.8 27B GGUF and matching vision projector.
The owned Vulkan session used 65,536 context tokens, an 8,192-token completion
allowance and verified `xhigh` reasoning. Fifteen completions passed native
accounting. Both entered values matched native and screenshot readback. The
final review verified 2 of 2 answers and revalidated the native rows. The
isolated archive served two requests, recorded zero blocked requests and
performed no external delivery. Employer server validation remains unqualified.

The earlier Ollama run completed the same archive with the same expected
answers. This comparison covers one frozen case across two application
checkpoints. Broader parity and matched latency measurements remain open. The
earlier baseline, source and fixtures remain available.
[Ollama baseline](RECORDED_NAVIGATION_2026-11-18.md#local-model-runs)

In a second run, Stop preserved the first verified entry and its screenshot
checkpoint. Both the completed and cancelled outcomes survived reopening the
same workspace. The restart check was rerun with a 6 GiB job limit after its
first attempt requested the 22 GiB allowance used for active inference.
Both model PIDs and listeners were gone afterward, and both attempt directories
had cleared their runtime and capture scratch. The combined application job
peaked at 16.96 GiB committed. The lowest sampled available host RAM was
14.93 GiB. The final audit observed 32.58 GiB available and zero matching
processes, scheduled tasks or startup entries. The service registry fallback
found no matches in readable entries and could not inspect four entries.
No new firewall permission events were recorded.

The canonical Windows build, Clippy and workspace suite passed. The suite ran
1,543 tests with 665 ignored. The native workflow was exercised separately by
the compiled Windows application with private runtime dependencies and with
desktop browser launch and the tray disabled. Private source, result, restart
and cleanup receipts are under `target/native-rehearsal-c750bd19/`.

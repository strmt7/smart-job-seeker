# Reviewed 64K native memory admission

2026-11-23 · R01 and R11 · Windows x64 · Radeon RX 9070 XT

The reviewed Qwen profile now uses available physical memory immediately before the Windows Job is created. The launcher requires 17 GiB for the model Job, rounded up from the prior 16.88 GiB measured peak, and reserves 6 GiB for the host. The commit limit grows to at most 20 GiB as more memory becomes free. The owned process still stops when sampled host RAM falls below the reserve. The existing 20 GiB launch budget remains in use for custom choices. [Prior 64K measurement](LLAMA_CPP_SERVER_64K_2026-11-22.md)

The Job caps committed memory across the owned process tree. When a qualification worker applies an outer Job, the tighter cap also constrains the model. Physical RAM observations give a separate view of host headroom. [Extended Windows Job limits](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information) · [Nested Job limits](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information)

## Live Settings check

The current Windows build ran through the regular local Settings API in a fresh private profile. The test reused the verified packaged llama.cpp runtime and reviewed Qwen weight and projector files. The check used llama.cpp `b12631`, Vulkan and 65,536 effective context tokens with `xhigh` effort. Text and vision passed and the saved result survived reopening the app.

| Observation | Result |
| --- | --- |
| Start admission | 24.039 GiB free physical RAM at the outer preflight. The outer Job had a 17.25 GiB commit limit and a 6 GiB reserve. The model Job selected 19,147,669,504 bytes from the live sample. |
| Active workload | Peak model Job commit was 6,485,602,304 bytes. Peak outer Job commit was 6,515,605,504 bytes. The lowest physical RAM sample over the test was 7.54 GiB. |
| Process GPU snapshot | 509,386,752 dedicated bytes and 1,077,665,792 shared bytes in the live server process after inference. |
| Completion | Both verified model completions passed. The controller took 240.967 seconds including both app launches. The model and application Jobs drained, listeners closed and temporary model profiles were removed. |
| Regression checks | All 995 executed app tests passed, with 438 ignored. Formatting, Windows Clippy and the canonical debug build passed. The new tests cover admission boundaries, fresh budget selection and refusal before process start. |

After teardown, the pinned Vulkan probe reported 2,315 MiB free out of 16,304 MiB. The independent Windows adapter counter showed 13.63 GiB of dedicated memory in use during the existing desktop workload. The low dedicated model sample and longer check are consistent with that pressure. Exact layer placement remains unmeasured. The full frozen grouped fit run remains pending comparative GPU headroom. The next run should record device availability and compare the complete fit output with the same independent oracle. These results establish native startup and basic text and vision correctness under the measured budget.

The closing snapshot reported 23.955 GiB of free host RAM, zero matching processes, scheduled tasks or startup entries, and zero resident Ollama models. CIM service inventory was unavailable. The registry check found no matching readable service paths and four inaccessible entries. The firewall log showed zero new records of the monitored kind. No application or email was sent.

| Private receipt | SHA-256 |
| --- | --- |
| Source-bound application checks | `ee02284289c4bd9010e97bc59eaf978e256424864f8dd6bb9c4da9b4a9ccde76` |
| Owned Settings controller | `639764500a9a40afbd61fe11b256f75648e209141394156eb95c8acf4330ce70` |
| Settings results and teardown | `2afc78b83ae3460b9206f5a56b2d98a63fb70c0658407f3fd742a640eb02a5f4` |
| Vulkan inventory | `deab041a2f6bfdb75f22b2b59fc3ec23e591fd76eb057c40f190255acd1a87bb` |
| Windows GPU usage | `2660b1313af57267f34e948202fa410501bba99825c6804a5c4a49737248d0b2` |
| Closing host snapshot | `e9189781ed18e031712841af0376738372b54443c98629e862bc6f7747c491c5` |
| Extended and nested Job documentation | `b23d988662eb6d944ade650df639296d93081c914db5c4e72b219e735243938d` · `988f364db64eb35613cf177db8d8ac91b580d060a17eb6be1d4a2904953c47fb` |

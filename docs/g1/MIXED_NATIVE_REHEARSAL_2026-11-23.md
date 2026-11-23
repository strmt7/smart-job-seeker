# Saved-form rehearsal under simultaneous workspace activity

23 November 2026 · Windows x64 · Radeon RX 9070 XT 16 GiB

The compiled app opened an encrypted 530-job workspace and added the same
fictional Spanish form used in the earlier engine comparison. The fixture
contained reviewed answers and an independent oracle. The run used the packaged
isolated browser and an owned llama.cpp Vulkan session. It used the reviewed
Qwen 3.8 27B weights and BF16 projector, with 65,536 effective context tokens,
a completion budget of 8,192 tokens, and native `xhigh` reasoning.
[Earlier paired rehearsal](LLAMA_CPP_SAVED_REHEARSAL_2026-11-22.md)

| Observation | Result |
| --- | --- |
| Concurrent workspace operations | Ten waves over 137.741 s made 30 successful dashboard, duplicate-page and file requests. The model was live before and after each status request. |
| Workspace responsiveness | Status responses ranged from 1.086 to 19.873 ms. Search Stop returned in 18.478 ms. |
| Rehearsal outcome | All 15 native completions passed accounting. Native and screenshot checks matched 2 of 2 frozen answers. Final review verified both answers. The archive served 2 requests and blocked 0. |
| Stop during rehearsal | A second run saved a verified entry before Stop. The request returned in 0.869 ms and terminal cancellation was observed 3.789 s later, including polling. The checkpoint hash remained intact. |
| Reopen | Complete and cancelled results reopened as saved. The 10 MiB document matched byte for byte. Search retained two pages and retried only the unfinished page. |
| Resource observations | The full run took 427.464 s. Minimum sampled host free RAM was 13.74 GiB and peak app Job commit was 16.98 GiB. Both app Jobs drained. The native model listeners and capture scratch were gone. |

The mixed run used `145137f9`, which fixed a native browser startup mismatch
under redirected `LOCALAPPDATA`. The earlier failed run and the subsequent
observation harness failure remain in private evidence. The successful run
committed its result and exited after native teardown. A trailing console
encoding failure was in the development wrapper and occurred after that receipt.
The cancelled worker's model-session file retained its startup stamp. Its
creation identity and listener were checked for actual exit, and the workspace
record shows cancellation. [Browser startup comparison](WINDOWS_CONTAINER_PROFILE_2026-11-23.md)

## Recovery after forced owner exit

The app records browser admission before starting the isolated browser. A new
run that fails during dependency setup can clear scratch without Python. Runs
that could have created a Windows profile hand reconciliation to the same worker
that creates profiles. It resolves the signed-in user's Local AppData and
checks only the authorized capture scope. It retains corrupt ownership records
for review. Pending status reflects the recovery worker until the app collects
it, including after the cleanup transaction commits.

With `LOCALAPPDATA` redirected, the test terminated the exact test-owned app
process while its isolated browser profile existed. The contained children
exited within 0.046 s of the termination call. The real Windows profile and
scoped ownership receipt were still present before reopen. A second app process
reopened the same workspace and reported `interrupted`. It removed the profile,
receipt and scratch, and left the run's interrupted status visible. Recovery
was acknowledged 1.042 s after the new listener became available. A fresh
preview served both archived requests and finished. The tested browser preview
used neither a model nor an external destination.

The earlier probe recovered the profile but exposed an interval when the pending
API showed cleanup finished while the start gate still held the finished worker.
The final probe verified that new preview admission follows the end of the
recovering status.

The next forced-exit case had Qwen and the isolated browser active. The first
field already matched its independent answer in both the DOM and screenshot.
The model's creation identity, listener and browser process handles showed
exit within 1.588 s of terminating the app owner. The restarted app kept the
byte-identical checkpoint and screenshot and recovered the Windows profile,
ownership record and private runtime directories. The interrupted outcome was
visible and admission resumed 1.048 s after the new listener became available.
A fresh preview served both archived requests. The case took 110.05 s, with
13.43 GiB minimum sampled free RAM and 16.84 GiB peak app Job commit. The
shared runtime's observed state matched before and after.

The first model interruption exposed a test observation race. Job membership
emptied before a native worker's exit handle was signaled. Identity checks later
confirmed its exit, and reopening that workspace recovered its profile and
preserved the saved checkpoint. The repeat waits for both membership and native
exit and independently grades the preserved value and image.

Isolated lifecycle checks passed two native Rust cases and eight Python cases,
including scope isolation, corrupt receipt preservation and interrupted browser
startup. The final status fix passed the Windows build, warnings-denied Clippy,
24 focused capture tests and 1,558 workspace tests with 666 ignored. An initial
focused test compilation reached its Job memory cap. The repeat used a larger
Job after available host RAM recovered.

The closing snapshot recorded 30.66 GiB free RAM, no surviving task processes,
no scoped recovery records or browser profiles, and no matching startup entries
or scheduled tasks. The three PowerShell snapshot matches had all exited when
their creation identities were rechecked. Four new firewall events followed the
baseline, with zero matching the app or test runtimes. The service inventory
was unavailable. The read-only registry fallback found zero matches in 889
readable image paths and 241 DLL paths, with four keys inaccessible.

These measurements cover one frozen rehearsal across simultaneous work, Stop and
forced owner exit. Held-out paired engine comparisons and clean-host install
remain release gates. The cases used archived content and sent zero applications.
Employer validation was outside the fixture.

| Private receipt | SHA-256 |
| --- | --- |
| Mixed rehearsal and Stop | `3ee7ade3578cfdb0dee1b32a5060b1c442e9cb85047e668b4b5f4ae9d7b9ccaa` |
| Isolated native lifecycle | `dc754fe6adc19f3226d6c579e7a583ab2c185bf6fdffd8267c9d4cac735b44d1` |
| Final compiled forced-exit probe | `59a81000dd38f05bcb6073359e378080020f1dbf3c3dd6874104d13ba345f7b9` |
| Forced exit with the owned model and browser live | `4db6d1dbcbf5e454183c10a3d2ef7fa06cca097a2adab720fd74281b4744def2` |
| Reopened initial model interruption | `e5f1795430b516ce921e0221838a2e2769271cee9b546f207b2ac4208ccde5a3` |
| Focused capture tests | `42793eba603fc43847c1327477cb073d1d032f35cc6d24171ea9f39a82b4392b` |
| Final Windows workspace tests | `61a1a37a81688ce9eda8c7af7e5d84e487de39d4555e67e16d295502d1763a3b` |

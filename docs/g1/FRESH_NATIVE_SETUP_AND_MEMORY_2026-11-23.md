# Fresh Windows app profile and native memory observations

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The Windows packager and per-user installer created a local test package
from `d3bb53e3`. The package contained 37 verified llama.cpp files and
1,721 verified Python files with PDF support. Ollama, Chromium and
LibreOffice were omitted from this development package. The installed app
ran headless with a new workspace, new profile directories and Windows
system directories on `PATH`. The shared comparison service stayed idle.
This exercises a fresh app installation on the existing Windows host.
A clean Windows VM and the full release bundle remain acceptance gates.

## First launch, download and repair

| Step | Observed result |
| --- | --- |
| Initial launch | The workspace opened under its new profile, used the bundled Python and selected the native model with 65,536 tokens. The model cache was empty. |
| Download pause | Setup retained 96,468,992 bytes of the real weights download after 2.062 seconds. The model remained staged. |
| Relocation and resume | After the app exited, the installed folder was moved and the app reopened from the new location. Setup resumed over the network and verified both pinned SHA-256 digests before activation. The total was 14,077,539,936 bytes. The resumed transfer and independent rehash took 214.174 seconds. |
| Runtime repair | With the bundled server preserved outside the moved install, the production repair action provisioned 50 private files. The verifier confirmed every digest against the activated inventory. |
| Repaired launch | The app used the managed GGUF pair with Vulkan and llama.cpp `b12631`. Text and vision passed at 65,536 effective tokens with `xhigh`. The process and listener closed. The check took 59.514 seconds. |

The first harness read the repair inventory one directory above its `app`
root. The corrected verifier checked the existing activation and resumed
from the completed download. Both original app sessions had already closed.
The follow-up reused the installed package and verified model cache.

A separate profile staged a same-size corrupted copy of the projector
alongside the verified weight file. The installed app rejected the
projector's digest in 10.713 seconds, cleared the bad partial and preserved
the verified weights. A second request downloaded the 931,146,432-byte
projector and activated the exact pair in 24.506 seconds. The original cache
retained its verified files throughout.

## Settings memory observations

The owned runtime keeps the minimum of the same host-memory samples already
used to enforce headroom. After the process tree drains, the live Windows Job
handle supplies its peak committed bytes. These measurements are attached
to the native receipt after the profile fingerprint is computed. Settings
shows them for the last verified check of the current model selection. Early
checks without measurements remain readable. A missing Job counter leaves the
peak unreported. GPU allocation accounting remains separate work.

The updated package read the previous check, completed the same native
profile again and preserved both measurements through close and reopen.
The check took 44.719 seconds. Its 27 host samples gave a minimum of
14.42 GiB available physical RAM. The native process tree reached 16.36 GiB
of committed memory under its 20 GiB limit. The configured host reserve was
6 GiB. The independent outer Job, which also contained the application,
recorded 17,573,978,112 bytes of peak commit.

The Windows build, warnings-denied Clippy and 1,561 workspace tests passed
with 667 ignored. The Settings status test covered old checks, new measures
and an unavailable Job peak. The privately rendered page displayed the
actual saved readings at widths of 320 and 1,440 pixels and at 200% and 400%
browser zoom. A locator capture was blank at 400%. The native viewport
capture verified the rendered status text and its wrapping.

## Teardown

All six API-driven app sessions closed their listeners and drained their
Jobs. The two headless rendering runs also exited. The closing audit found
zero surviving scoped processes, browser profiles, startup entries or
scheduled tasks. Free host RAM was 29.53 GiB and the shared service reported
zero resident models. Windows logged no firewall event 2099 after the
rendering baseline. The ordinary service inventory was unavailable. The
read-only registry fallback checked 889 service image paths and 241 DLL
paths, with zero matches and four inaccessible keys. These checks used
fictional inference inputs. Zero applications were sent.

## Evidence

Private evidence remains under `target/native-setup-d3bb53e3/`.

| Receipt | SHA-256 |
| --- | --- |
| Package and per-user install | `34cabdc7a596effaf319a1e453c14aa41c5ca3a96ae2cd4776f273683103cac5` |
| Fresh profile, pause and real download | `a1c34846911fa5bb27a6fb43e391cfa1107e8f24ade9fd12ea7513f0848b29fe` |
| Verified repair and native launch | `4ec3fc6d52aa1dda54e1ea77d8a723bc77dcc863bae91e8330eb0b1ea14250f2` |
| Updated Windows build and workspace checks | `29042f3e21e5d909bc5560fe2dcdff1f3dfa4d01b41ac8ab5781fd3ae4f07303` |
| Native measurements and reopen | `09e04f5c4a1a61402a305f46f66ced9aa029fb432c01f5c76f6ae293e746c56b` |
| Headless Settings render with native viewport capture | `e589fb427114fb3c5dc3b924cc618804cd8151f2ed052f626f8890abed5c30c7` |
| Corrupt projector refusal and verified retry | `94a9e397cff47abbbcee9ad80aa6e2b2cb776dd5a968bf87e5663b13b7636840` |

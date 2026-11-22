# Moving the reviewed Qwen model into the native cache

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Settings can copy the reviewed Qwen 3.8 27B weights and BF16 projector from an
existing model store. The app streams them to private staging files, verifies
both pinned SHA-256 digests and activates the pair together. A paused copy can
resume after the app restarts. The installed native pair takes precedence over
the previously saved source path for this reviewed model, and the saved choice
and original files are preserved. [Settings instructions](../RUNTIME_SETUP.md#native-model-installation)

## Windows qualification

The compiled app opened an encrypted fictional workspace with a saved custom
model-store path. Its environment pointed to a separate, nonexistent default
store. Only the saved path contained the reviewed pair. The run used the
authenticated Settings endpoints and verified the packaged native runtime files
before starting the app.

| Check | Observed outcome |
| --- | --- |
| Pause | The matching task paused in 0.765 seconds from start and retained 192 MiB. A different task ID was refused. The staging directory remained private and no pair was activated. |
| Restart and resume | A new app process retained the original sealed choice and verified and activated the 14,077,539,936-byte pair in 131.241 seconds. Independent rehashing afterward matched both pins on source and destination. The copied files were separate from the source files. |
| Load after detaching the source | After the fictional source path became unavailable, the app still reported the original saved choice. The managed pair passed the native 65,536-token context and `xhigh` reasoning check on Vulkan in 61.402 seconds. The receipt recorded one verified generation and a stopped runtime. [Pinned llama.cpp server](https://github.com/ggml-org/llama.cpp/blob/b12631/tools/server/README.md) |
| Containment | Minimum sampled host free RAM was 16.43 GiB. Peak app Job commit was 16.44 GiB. The app Jobs and listeners drained, and native setup and inference scratch folders closed. Test-owned copies were reclaimed after verification. |

The initial fixture stopped because it sent GET to a POST-only storage control.
Its owned app Job drained. The repeat corrected the request method and retained
both runs in the evidence. The shared Ollama service had zero loaded models
before and after qualification. All interactions used a fictional local profile.

The contained Windows build, warnings-denied Clippy and workspace suite passed
with 1,548 Rust tests passed and 666 ignored. The native installer and file-worker
suites passed 26 cases, including corrupted same-size sources, partial-file hard
links and independent native copies. The 172 `*-ui.test.js` scripts and the
separate form-navigation JS check passed. The final HTML and CSS pass adjusted
the Settings spacing and wording and rebuilt the native app. Headless Chrome
156.0.8078.80 reached the selected copy action at widths 320, 390, 768 and
1,440 px and at actual browser zoom of 80%, 125%, 200% and 400%. The 390 px and
400% captures confirmed readable labels and spacing between the picker and action.

The closing snapshot recorded 33.63 GiB free RAM, zero matching scheduled tasks
or startup entries, and zero new firewall prompt events. The single PowerShell
process match had exited when rechecked. The service query was unavailable. A
read-only registry review found zero matches among 889 readable service image
paths and 241 service DLL paths, with four registry keys inaccessible.

## Remaining before retirement

This checkpoint covers the reviewed Qwen pair and a saved custom source folder.
Compatible custom model selection, an empty-cache download and install on clean
Windows, and broader repeated paired workflow qualification remain open. The
earlier runner and evidence remain available for those comparisons.
[Retirement gate](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Private evidence | SHA-256 |
| --- | --- |
| Windows build and checks | `f9192658b567fd179ac0d4ddef1788fbf31cdb1b8e871c8438140ca0532b2ecb` |
| Initial interrupted fixture | `fc1eceffdf6909b668daca3e4ddd3378da1960f76ff6c8082682b1b0f8ff7fc7` |
| Full copy and native load | `a6bad93799a8d871ae1a38dcd5df830abbbce1fa6f75ba2621978b6a15c73b48` |
| Native test containment | `a90d9d9eea67b345a220996e95b8d882b1d95eb17ffe4185079c9ed608b40cfb` |
| Final Settings build | `ea36f18f717854c9ec1cb0cfee0b8035b2c523d38d1e0c52f290a4fb22a20702` |
| Final 390 px capture | `0bcf182b7575491ae3c5d095bb1efb959bff88cd972f4d198d98f45b410ea925` |
| Final 400% capture | `829c8999abe14506f43888d68178f65215a172d4d49e8f25c12e5d0a75b32043` |
| Closing host snapshot | `c84b1d6ad9ae8e1d76ac570fe9a48386ef2048fcf696e3ea6e791f4eed9069ce` |
| Firewall and service registry observations | `4b9bdfeb0dadc6e0a3b30490c1188963ea51466609dc11e67f384b0fdce256c2` |
| Pinned server documentation capture | `747fd68cc641d7a5d895b4babae0b9a9f0b2188b620dcec7b8f2d9f37b77cb2b` |

Receipts stay in ignored `target/` under `native-cache-migration-c557ff09`.
The initial semantic lookup refused a stale index. The refreshed index matched
the 1,120 tracked inputs before the successful lookup.

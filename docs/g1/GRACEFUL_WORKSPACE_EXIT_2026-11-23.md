# Graceful workspace exit during blocked work

23 November 2026 · Windows x64

Tray **Exit** and EOF on the `--headless` lifetime pipe request the same
workspace stop. The app signals the pending file lanes and model startup
before joining workers. It stops admitting HTTP work, releases the listener
and joins the workspace thread. The runtime controller retains its startup
worker until normal result collection or bounded shutdown.

## Compiled app qualification

The supervisor used the current Windows binary in a private Job and an
encrypted copy of a fictional workspace. It held Windows file locks, observed
the assigned worker identities and closed only the stdin writer. The fixture
Job and the locks stayed open while the app and its workers exited.

| State at exit | Time from pipe close | Observed outcome |
| --- | ---: | --- |
| Workspace database held during opening | 0.150 s | The opening status remained available. The app exited before publishing Ready, and the encrypted database hash matched the original. |
| Screenshot, report and draft workers held together | 0.161 s | Three distinct file workers exited before the held files were released. Storage status responded in 28.06 ms while all three requests were pending. |
| Owned llama.cpp server starting | 0.141 s | The observed native process exited, and the app verified shutdown and removed its runtime scratch. |

The app returned exit code zero for these cases. The closing checks observed
empty fixture Jobs and released listeners. Data written to the lifetime stream
had no effect on the open workspace. Only closing the writer requested exit.

The reopened workspace returned the same committed report and verified
screenshot bytes. It identified the interrupted email draft as incomplete.
After the interrupted llama.cpp startup, the same workspace retained its
model settings and had no active runtime task. A new Gemma 4 12B activation
verified text and vision at 65,536 tokens in 31.894 seconds. Repeated status
requests returned the same result, and the saved comparison choice survived.

The first run verified the two held-file exits and stopped at a harness
assertion that treated the screenshot's JSON envelope as raw PNG. The repeat
decoded the envelope and compared the PNG digest independently. The planning
and verification inputs stayed inside fictional local profiles.

## Build and host observations

The Windows build, warnings-denied Clippy and workspace test suite passed
with 1,550 tests passed and 666 ignored. Minimum sampled free RAM was 33.05 GiB
in the shutdown run and 26.06 GiB during the subsequent Gemma activation.
The activation Job peaked at 8.36 GiB committed memory. The closing snapshot
measured 32.21 GiB free RAM, with zero matching processes, startup entries,
scheduled tasks, resident Ollama models or new firewall prompt events. The
service query was unavailable. A read-only registry check found zero matches
among 889 readable image paths and 241 service DLL paths, with four keys
inaccessible.

Stalled package provisioning and other native launchers still need lifecycle
qualification. Mixed controls during database write contention also remain
open. [Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Windows build and checks | `02ff54efda3ed81aade20bd8cb8ae8b2cd79bee193778604c5a4fe900b0da44f` |
| Initial fixture with screenshot assertion failure | `6039ddd9c42c77682c74dbbbe20d68e4e09382ae7b9ace8b4b03971014f18464` |
| Held-file and native startup exit observations | `cd7fb9afde777415065f701ac05b0679aca56bf12947262de17cb2bb26d0e36f` |
| New activation after reopening | `1f493a48e435e50473609f8f688bb3609275f148e2a17872b08aa69c5bda7175` |
| Main test containment | `e9efd2cc1b1f8dc929b52e035f3b363c0eac669c25cc8b20e15fb86f9aa9df7e` |
| Activation test containment | `77671a6a3acb274514eb5f18d913c474f379709c4d13cf9117ea07c819c72ec3` |
| Closing host snapshot | `b0f9c65071aa23ff464170151bd34ab119ac589a6abbb6e5f05b95536f18f6b1` |
| Firewall and registry observations | `4de158544a633ee658d77b62b5a37941269247b23475777bc2c6cb5a8e359de9` |

Detailed receipts remain under ignored `target/graceful-exit-460cb4db/`.

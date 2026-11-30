# Cloud validation checkpoint

30 November 2026 · Linux x64 · Rust 1.99.1 · Python 3.13.5 · Node 26.13.1

The cloud checkpoint began at `22b4aeda`. It includes the fictional form
panel, local HTTP admission and saved report recovery changes, and a shared
PDF stream-limit configuration for extraction, rendering and editing.
[Form evaluation evidence](../g1/FORM_DEVELOPMENT_PANEL_2026-11-30.md)

| Check | Observed result |
|---|---|
| Locked Rust workspace tests with loopback enabled | 1,413 passed, 324 opt-in tests ignored |
| Rust formatting and warnings-denied Clippy for library crates | Passed |
| Optimized Linux web binary | Built successfully with unused-code warnings for platform-specific paths |
| Headless app lifecycle | Two starts and exits with a fictional saved listing preserved across reopen. Both local listeners closed. |
| JavaScript workspace checks | All 170 UI test scripts passed |
| Python agent tool and browser contracts | 140 tests collected with 19 skipped, 17 worker tests with one skipped, and 89 replay tests |
| PDF workers | Five Python suites and six opt-in compiled Rust tests passed with pypdf 7.0.0, pypdfium2 5.15.0 and Pillow 13.0.0 |
| PDF extraction with multiple locales | Exact English and French text from a two-page fictional PDF verified in normal and layout modes |
| Packaging and inventory | SQLCipher vendor verification, locked license inventory, and the fictional Python packaging and runtime-repair contracts passed |
| Rust supply chain | RustSec passed after the `url` upgrade. Cargo Deny passed license, ban and source checks with duplicate-version warnings. |

The original lockfile resolved `url 2.5.8` for the browser, connectors,
web app and their shared transitives. RustSec flagged RUSTSEC-2026-0592.
The workspace now requires `url 2.5.9` or a compatible patched version,
and the lockfile resolves one copy at 2.5.9. Cargo also advanced
`form_urlencoded` from 1.2.2 to 1.2.3. The same RustSec database
revision `8cfccd2c20916f01964332b40623bc7cb8e1f211` scanned all 392
locked packages before and after the upgrade. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0592)

The original cloud compile exposed platform guards on shared browser
helpers and a missing result type on the non-Windows capture branch.
Three tests use DPAPI-backed persistence and run on Windows. Their
assertions remain in the Windows suite. The Linux fixture sockets needed
the cloud runner's loopback access.

The upload test verified immediate refusal when declared request bodies
would exhaust the space reserved for work replies. The workspace status
request still completed and capacity reopened after a client disconnected.
The report-publication test recovered a byte-identical file and refused a
different result for the same attempt.

The headless smoke check ran the optimized binary in a fresh workspace.
It confirmed the ready state, rejected an invalid local session token,
created a fictional public listing and retrieved the same listing after
reopening the workspace. The test closed each app through its stdin
lifetime pipe and confirmed that both local ports were closed.
The closing host sample showed about 16 GiB of available RAM. The
remaining Chromium and interrupted tooling entries were exited processes
awaiting reaping by the cloud process supervisor.

| Artifact | SHA-256 |
|---|---|
| Original Cargo.lock at `22b4aeda` | `0c55d64c8085e3a47e71be228a2594866019131a1877ae1c0b57ab2f67efa1b8` |
| Updated Cargo.lock | `c3b559088ac469bbdce4cff2a9424179df8abae4ce3460915ef6d04ea5ae3671` |
| Optimized Linux app with the updated lockfile | `f7765359b2c25ae3c1651ea5f9abd4cb298a80832ea98d5bb2baef3ac561d8cb` |
| Headless lifecycle receipt for the updated build | `c66d82842095a5674a5bd7bee42a8818a17884d3d4031d9dd8d7ac9e3b4f48e9` |
| Fictional bilingual PDF | `5c54d9a1cd87c43c0a7b76d73ed57ceca6c48ab15cd4940c5825da8252001ab0` |

Windows installation, AppContainer containment, the reviewed
llama.cpp model and the larger held-out panel require their own
qualification. [Active development queue](../ACTIVE_DEVELOPMENT_PLAN.json)

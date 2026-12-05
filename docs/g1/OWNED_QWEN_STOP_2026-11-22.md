# Stopping a saved-form rehearsal with Qwen loaded

22 November 2026 · [Saved-form cutover](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

Each native capture now has an attempt-owned scratch folder and an ID on its Windows browser ownership records. After the capture process tree drains, the supervisor recovers profiles for that ID. The terminal outcome is committed after the profile, scratch files and private model namespace clear. The native recovery regression also exercised three legacy interruption points and a scoped forced exit. A request for a different scope left its receipt in place. [Capture supervisor](https://github.com/strmt7/smart-job-seeker/blob/bb7b433dc8f29ade5f450ed0a5dfc681a2c83e04/apps/web_app/src/job_capture.rs#L1304) · [Scoped recovery](https://github.com/strmt7/smart-job-seeker/blob/bb7b433dc8f29ade5f450ed0a5dfc681a2c83e04/crates/waypoint_browser/src/rehearsal.rs#L325)

## Compiled Windows qualification

The normal local API opened one fictional saved-form rehearsal with the default Qwen 3.8 27B model, a private Ollama process and an isolated headless browser. Before Stop, the check bound the runtime's port and creation identity to the app process tree and verified the active browser's ownership receipt. The runtime reported a 65,536-token context and 15,133,468,261 bytes of VRAM use. The selected profile requests Q8 caches. [Native context measurements](QWEN_64K_CONTEXT_2026-11-21.md)

| Measurement | Observed result |
| --- | ---: |
| Time from start request to the observed loaded model and live browser | 43.88 s |
| Status requests with the model loaded | 6 requests, 1.0–16.0 ms |
| Stop acknowledgement | 7.1 ms |
| Stop to persisted `cancelled`, including status polling | 1.312 s |
| Peak job commit | 13,499,617,280 bytes |
| Minimum sampled available host RAM | 14.90 GiB across 92 samples |

The first loaded run recovered the profile but reported a failed stop because Windows still listed a recovery job member immediately after the helper returned. Its partial artifacts and failure receipt are retained. The revised supervisor waits for verified recovery-process exit within the bounded drain budget. The repeated run committed a cancelled report. Its model listener, owned runtime and browser identities, scoped profile receipt and folders had cleared when the terminal record was read. Reopening the encrypted workspace returned the same cancelled outcome. The shared Ollama service reported zero resident models before and after the run.

The compiled preview regression also passed ordinary completion, Stop after native startup, no-tab collection, corrupted-report refusal, an obstructed summary, owner interruption and encrypted migration. The workspace passed 1,525 tests, with 656 ignored. Formatting, warnings-denied Clippy and the Windows build passed. The verified Windows executable SHA-256 is `64491adf92c224d937da5c937ce05cd739e73e3326f1ed28b09cd213ef70d479`.

All six app trees from the compiled comparisons drained. The host audit found zero matching processes, zero browser recovery receipts and zero matching new firewall events. Available host RAM was 32.18 GiB and boot time stayed unchanged. Windows service enumeration timed out. A read-only check found no matches in 970 service image entries or the readable service DLL entries. Four service parameter keys were inaccessible.

This qualification covers controls and teardown with a loaded model. The run was deliberately stopped before a complete workflow could be scored. Sustained storage pressure and owner loss during model work remain open. Zero applications were submitted.

| Private receipt | SHA-256 |
| --- | --- |
| First loaded run and retained failure | `e425ffbf39a4849899970710266b5f35689b987db702ed5625dd5d84e75a67f3` |
| Verified loaded run and reopening | `3b8a801d52764f5f5e1f30db765bd2afa67870f5985d59287e8f7b6019a8fbcd` |
| Compiled preview regression | `96f8e40ca4317c797baf0708742209b9072d0d34615739f1c927c699d3a9f1a4` |
| Native legacy and scoped recovery | `9a8dedb34f1346b1926c04f7ec79a1817102bc9ef8ee9b8d3dcf7d45d05c07da` |
| Source-bound Windows checks | `f637d3873a2066763a40c27e2097b115debdf9b8ea0ed007b238a1bd727efde0` |

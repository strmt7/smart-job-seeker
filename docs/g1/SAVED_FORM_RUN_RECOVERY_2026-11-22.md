# Saved-form run recovery on Windows

22 November 2026 · [Cutover plan](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

The encrypted workspace ledger now records source copies, previews and isolated rehearsals. The owner collects the worker result without a tab and commits a receipt for the finalized report. The worker receipt binds the exact request and result. Status, attempt details and new-format replay admission verify the committed report. A reopened workspace exposes completed records and marks a lost active run interrupted. Repeating a start with the same operation key recovers the original run. [Migration](https://github.com/strmt7/smart-job-seeker/blob/2f3945d565a6f2963dedd24f0be1fc7e47182c42/crates/waypoint_store/src/lib.rs#L441) · [Owner collection](https://github.com/strmt7/smart-job-seeker/blob/2f3945d565a6f2963dedd24f0be1fc7e47182c42/apps/web_app/src/job_capture.rs#L721) · [Attempt projection](https://github.com/strmt7/smart-job-seeker/blob/2f3945d565a6f2963dedd24f0be1fc7e47182c42/apps/web_app/src/attempt_record.rs#L1114)

## Normal-entry-point comparison

Both compiled Windows builds used the same fictional HTTPS-origin archive, the normal authenticated local API and SQLCipher. The fixture's entry was named `index.html` to match the public capture format. The archive was rendered in the isolated headless worker. The test made zero live form interactions and zero submissions. It started neither a model nor a workspace tab.

| Check | Baseline `df25a566` | Revised build |
| --- | --- | --- |
| Render finishes without a status request | Worker file present, no committed summary, task still active | Verified summary and terminal outcome available from pending |
| Stop with no status polling | Summary absent | Cancelled report retained |
| Reopen after both operations | Both task IDs unavailable | Earlier task complete and stopped task cancelled |
| Lose the owner while a new run is active | Outside this baseline comparison | Interrupted after reopen |
| Repeat a start or change its command under the same key | Outside this baseline comparison | Same run for repeated intent and conflict for changed intent |
| Change the committed summary file | Outside this baseline comparison | Status shows unavailable evidence and selected details refuse the file |
| Open the copied pre-migration encrypted workspace | Seeded legacy record from this build | Existing attempt details readable after migration |

The first baseline attempt exposed a fixture mismatch. Its archived entry had a non-production filename and the worker refused it. The table uses the corrected, hash-bound fixture for both builds. Store and application tests also check exclusive admission, stop and completion ordering, mismatched generations, an uncommitted report surviving interruption, and manifest changes.

## Checks and boundaries

The Windows workspace passed 1,522 tests, with 656 ignored. Warnings-denied Clippy, formatting and the canonical Windows build passed. Nine relevant interface scripts passed. The revised binary SHA-256 is `e5abb4077e73cb5365b34b2bba3f1a375b7211e261ed38c7cec5f7d504600041`. The matched fixture manifest SHA-256 is `2e56ae75ee5155d01276d613d35e8275869cb508338cf23fd0c0d3561ba94ca9`.

The five owned app trees drained. The revised three-run comparison peaked at 174,415,872 bytes of job commit. No matching new firewall events or retained rehearsal recovery receipts were observed. The host boot time stayed unchanged. The checkpoint snapshot recorded 33.07 GiB available RAM, zero matching processes and zero resident Ollama models. Windows service enumeration timed out. A read-only registry check found no matches in 970 service image entries and the readable service DLL entries. Four service parameter keys were inaccessible. Execution policy rejected recursive cleanup of the copied test runtime, which remains in the ignored qualification folder.

The comparison covers one recorded preview and its lifecycle faults. It leaves large-file staging and report publication responsiveness, store contention under disk pressure, and full failure recovery across browser and model workloads open. The Qwen runtime profile was unchanged. [Existing context measurement](QWEN_64K_CONTEXT_2026-11-21.md)

| Private receipt | SHA-256 |
| --- | --- |
| Matched baseline | `606f23fe134d7345c46cadc28d3cbae9083708ec7454fb9f6b73c1bd8c56ee47` |
| Compiled candidate comparison | `3bb48684adb029022207399660ba9a99e089fc3928f65ba8a4fa1ca497edab8f` |
| Source-bound Windows checks | `2acd4be9cee8c5ba39cc55fd7036ce6a7426bb2f626abc89be144c94c2e74ae7` |

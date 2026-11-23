# Owned document uploads

23 November 2026 · Windows x64

An authenticated upload transfers its validated name and complete file to the
existing contained file worker. The worker seals and commits a single document
on the current workspace database under the live owner's lock. The same
queue bounds it to one active worker and two waiting requests. The parent
checks the committed document ID before returning success. A competing writer
returns `workspace_busy`. A lost or invalid commit receipt returns
`upload_unconfirmed`, and the app tells the user to refresh Documents before
retrying. Accepted uploads never replay automatically.

## Compiled headless checks

Both builds opened copies of the populated encrypted workspace from the
[dashboard and download comparison](WORKSPACE_READS_2026-11-23.md). Four 10 MiB
uploads each ran alongside a workspace-status request. Status took 587–1,100 ms
on the synchronous baseline and 1.1–20.0 ms on the candidate. All four
candidate status replies arrived before the upload response headers. Total
upload time was 0.80–1.30 s on the candidate and 0.63–1.13 s on the baseline.
Dashboard and download controls also remained responsive in the mixed run.
Full dashboard responses still took 3.66–4.19 s with 59,900 duplicate proposals.

| Case | Observed result |
| --- | --- |
| Exclusive SQLCipher writer | Upload returned `503 workspace_busy` in 110 ms. Reopening showed no document from the refused request. |
| Held workspace key file | Status returned in 22 ms. The upload returned `503 upload_unconfirmed` after 5.06 s and its worker exited while the key remained held. |
| Explicit retry after the timeout | The app committed one document. Its download matched the original SHA-256 digest. |
| Full file queue with one held writer and two waiting | Another upload returned 503 in 1.3 ms. Status returned in 23 ms. |
| Shutdown with the held writer and two waiting uploads | The app exited in 0.221 s without sending a late upload reply. Reopening confirmed no document from the held, waiting or refused requests. |

The checks used fictional material and local endpoints. The shutdown case held
the worker before the database write. It demonstrates teardown and refusal of
late work at that point. An unconfirmed commit remains a distinct outcome in
production.

## Build and host observations

The Windows build, warnings-denied Clippy and workspace suite passed with
1,555 tests passed and 666 ignored. A focused regression also refused incomplete
and surplus input, preserved the unchanged workspace during contention, verified
the stored bytes and refused a repeat insert using the same operation ID.

All five app Jobs and listeners drained. The largest Job commit was 144.99 MiB,
and sampled available host RAM stayed at or above 28.08 GiB. The closing audit
recorded 30.22 GiB available RAM with zero matching processes, startup entries,
scheduled tasks, loaded Ollama models or new firewall event 2099 records. The
service query was unavailable. The registry fallback found no match in 889
readable image paths and 241 DLL paths, with four keys inaccessible.

The next dashboard work is to page duplicate proposals while preserving the
same reviewed decisions and job ranking. [Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Source-bound Windows build and tests | `00f40598acc860804bd378942e75f57759769c0ce98a089ba5dbaf155d93b2c0` |
| Compiled file admission, commit and teardown | `a4e5c5728dfd3ea977ea625cd6989abf9c69ed3098c50535d8a32592f5d6e657` |
| Candidate containment | `daec816cc3cc537537a6338c85f92321145ffd720ce29e54e9f25d5e0f85f3ab` |
| Closing host audit | `6fc7a8669de5987b8a8e7bd8874a2575bc18ff7b1e5fc2341bee012912c690c0` |
| Firewall and registry observation | `769629dada94013bca63dfe0f520971d10b8aab795b7da7ce13b00b033137d1e` |

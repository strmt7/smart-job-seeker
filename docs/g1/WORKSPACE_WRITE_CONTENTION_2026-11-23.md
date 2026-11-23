# Workspace controls during encrypted database contention

23 November 2026 · Windows x64

The live workspace owner uses a no-wait SQLite connection once recovery is
complete. A write lock can delay background work on another connection while
the owner continues serving workspace status, storage status and Pause. The
workspace state read, manual listing add, profile save and native model
settings routes carry the SQLite busy or locked result to HTTP 503 with
`workspace_busy`. The user can retry once the database is available. Source
run admission respects an existing shorter wait allowance.

## Compiled Windows comparison

The supervisor opened a fresh encrypted workspace in the headless app and
held a native model installer at a fixture file before it read any model
weights. A separate owned process used SQLCipher 4.20.0 to hold a write
transaction on the same encrypted database. The fixture used rollback
journaling and exercised both immediate and exclusive transactions.

The test issued the manual job add first. After 200 ms it issued six more
requests while the write reservation remained in effect. The table records
one run per condition.

| Observation | Baseline `8d5bf851` · immediate | Candidate · immediate | Candidate · exclusive |
| --- | ---: | ---: | ---: |
| Write transaction held | 3.303 s | 3.305 s | 3.317 s |
| Responses received while the writer held the lock | 0 of 7 | 7 of 7 | 7 of 7 |
| Pause response | 3,171.630 ms | 70.543 ms | 94.826 ms |
| Storage status response | 3,171.223 ms | 72.144 ms | 82.003 ms |
| Workspace state read | 200 in 3,131.608 ms | 200 in 38.056 ms | 503 in 49.207 ms |
| Job add, profile save and model settings | Returned after release | 503 during contention | 503 during contention |

During the immediate transaction, the candidate read the original profile
revision and confirmed the pending job was absent. During the exclusive
transaction, it reported that the database was busy. In both runs it
acknowledged Pause and verified the installer process and scratch directory
were gone before the transaction ended. The supervisor verified that the
three rejected writes had left the old values intact. Explicit retries
after release persisted the profile and model preference changes and exactly
one job. Those changes were present after reopening.

The exclusive case acquired a second transaction and held it through app
exit. The app closed in 0.197 s with an empty Job and a released local
listener. The independent writer remained available for its own rollback.
The tests used fictional data and recorded no submission.

The first probe used a lock fixture that correctly refused the newer
database schema. The refreshed fixture read schema 54. An intermediate probe
sent the profile save first and observed its immediate read-to-write
contention failure. It independently found that job add and native settings
could wait until release. The final comparison put the waiting job add first
to measure its effect on the other requests.

## Build and host observations

The Windows build, warnings-denied Clippy and workspace tests passed with
1,552 passed and 666 ignored. Both candidate runs had at least 33.41 GiB
available RAM. The closing audit found no matching process, startup entry,
scheduled task, resident Ollama model or new firewall record, with 33.46 GiB
available RAM. The service query was unavailable. The read-only registry
fallback found no matches in 889 readable image paths and 241 service DLL
paths, with four inaccessible keys.

Long-running queries, other handlers that open additional database
connections, and sustained mixed workspace load still need qualification.
[Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Original fixture schema refusal | `dc77735cbbbf873c1de062705889e0694dc3d8a5157052172dcc70cf5998b4b4` |
| Intermediate profile-first probe | `b870ea64a82a399cdd186823b5d88379d6401067ebb1b9d421cd633507e14a8b` |
| Baseline mixed requests | `927eae3edc36dcaedfedc06c779e973b833122095b0f34769cfca81b67eb1062` |
| Source-bound Windows checks | `a33e39ca65b57c8f69de461e31371a9bd63d59b0fccd5b2d03567e4f7a8ab4e3` |
| Candidate immediate transaction | `7c3521107ce9c9e80a3a3f4629d13849bd96cecaff07712f0e0c4aa7d24c4ded` |
| Candidate exclusive transactions | `d251d66deda4fdb8cf33a6aa65da92d5b43344edb6cab159f6d870f95a7bc080` |
| Baseline containment | `b0e8c88741e6caa535ee810fb06f5a955c90832cda0fa04259717b3a4f9b1ff2` |
| Immediate case containment | `b49cda2999f79b1f56eda11618ddc67f506b57426d81b9c72e3ab23cbd9f6dc6` |
| Exclusive case containment | `001cbabad7dc68ce7bc4b24e0bcfc27e9d5e97a6644fb743f94870a02f73dda4` |
| Closing host audit | `6d369b14ae5b10a89b86a18cd17cd3ba8375ccf4b61de0c062607d28cf7a68a5` |
| Firewall and registry observations | `bf2e21f286095a0889391cd8680afd62189dd881618bdf52214a9b47d3242e6e` |

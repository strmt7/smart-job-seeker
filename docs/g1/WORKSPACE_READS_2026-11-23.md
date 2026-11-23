# Workspace dashboard and document reads

23 November 2026 · Windows x64

The Windows web server uses its existing contained file worker for dashboard
projection and document downloads. The worker opens the current database
read-only and takes a consistent snapshot for `/api/state`. It preserves the
workspace owner's encryption notice. The worker forms the HTTP reply and the
server validates its framing before relaying the bytes. The same bounded
queue, deadline and teardown checks cover these reads and application records.

## Compiled comparison

Both builds opened copies of the same encrypted fictional workspace with 400
jobs, 12 reviewed facts, 41 documents and 59,900 duplicate proposals. The
dashboard returned 23.9 MB. The download used a 10 MiB fixture. Each request
started before status was sent. The first dashboard run also paused a model
import worker held on its catalogue, without loading any model weights.

| Control response | Baseline `77cd30e7` | Candidate |
| --- | ---: | ---: |
| Workspace status during dashboard projection, 5 trials | 2,317–2,700 ms | 1.3–23.6 ms |
| Model import Pause during dashboard projection | 2,482.7 ms | 1.6 ms |
| Workspace status during a 10 MiB download, 4 trials | 425–442 ms | 1.2–1.3 ms |
| Workspace status during a 10 MiB upload, 4 trials | 587–1,100 ms | 587–1,071 ms |

The dashboard's total completion time changed from 2.46–2.83 s to 2.69–2.92 s.
The candidate download took 0.57–0.69 s versus 0.45–0.48 s. In all nine
candidate read trials, status arrived before the read's response headers.
The dashboard preserved job ordering, qualification facts, document metadata
and profile revision. Each download matched the original SHA-256 digest.
Uploads still execute on the owner and remain a measured source of delay.

An exclusive SQLCipher writer caused both read routes to return
`503 workspace_busy` in 108–120 ms. Workspace status returned in 11 ms while
the writer held the lock. A separate test held the worker on the workspace
key file, received status in 1.5 ms and closed the app in 0.185 s with no
late download reply. The owned worker and listener exited before the file
hold was released. No application forms were opened.

## Host and build observations

The Windows build, warnings-denied Clippy and workspace suite passed with
1,554 tests passed and 666 ignored. The first baseline population attempt
encountered retryable database contention. The next populated the workspace
but its 16 MiB fixture reader could not hold the dashboard response. The
comparison reused the persisted fixture with the production 32 MiB limit.

The candidate recorded at least 26.69 GiB of sampled available RAM. Its
largest Job commit was 144.92 MiB and its process trees drained. The closing
audit observed 27.07 GiB available RAM and zero matching processes, startup
entries, scheduled tasks, loaded Ollama models or new firewall event 2099
records. The service query was unavailable. The registry fallback found no
match in 889 readable image paths and 241 DLL paths, with four keys inaccessible.

This comparison covers the measured workload. Larger dashboard payloads
still need paginated projection, and uploads still need a bounded writer.
[Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Baseline comparison | `f1ab61578e46634ba23ddccb9fcd452c8e1e35d954cfa4dcaa904e755fd1ecc8` |
| Baseline containment | `041ac639b5c3bdc8ffd0107c5b60847e521155d3445cfea2fc326e3b59a9b24d` |
| Source-bound Windows build and tests | `3d9319cdbc13922ae874f53a8587477b12cfdb31866e81ab0506d70f98a3df7d` |
| Candidate outcome and locked-file cases | `791bf30b5a3081fce4485a3404f53bbfa52c520fe633a1de7686eec7752fa449` |
| Candidate containment | `034e92a03fbe48a906814c5e2d6f24a0c8de74ffbe31035db23cea102d4a55f7` |
| Closing host audit | `e4f63dfd28d29c544a815bc2cffbbf1d5c4fd8a98b6f8c3684f241ac007b43e3` |
| Firewall and registry observation | `701dec7a8ff93af4fc2c529745beb5dfcb05ba214a7ba910a5f94afb17b230de` |

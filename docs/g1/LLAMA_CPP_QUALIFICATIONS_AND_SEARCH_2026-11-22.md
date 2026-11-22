# Native qualification review and search planning

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The selected llama.cpp runtime now generates document qualification
suggestions and search phrases. Document review retains exact verified
excerpts, extraction coverage, the input document SHA-256 and the model
profile. The candidate reviews suggestions before saving qualifications.
The search planner reads reviewed qualifications and current instructions,
filters the query proposals and binds them to the input digest. A correction
makes the earlier query plan stale before it can be used for discovery.

The two workflows retain their existing validation and legacy comparison
paths. They use the owned native context and `xhigh` reasoning. The document
worker uses 8,192 completion tokens and 600 seconds per request with a
15-minute native workflow deadline. The search worker uses 4,096 completion
tokens and 300 seconds. A single model lease covers each active worker.

```mermaid
flowchart LR
    U[Uploaded document] --> X[Exact excerpt suggestions]
    X --> R[Candidate reviews and saves qualifications]
    R --> P[Generate relevant search phrases]
    S[Current search instructions] --> P
    P --> V[Validate phrases and bind current inputs]
    V --> C[Candidate reviews the search plan]
    T[Stop] --> M[Owned model request and teardown]
    M --> X
    M --> P
```

## Stop and recovery

The first controller reached the native process but misread the shape of
the slot token counter. That run stopped before the first cancellation
verdict and drained its app Job. The corrected controller reopened the
same workspace and verified the exact DOCX and unchanged binary before
continuing. It now requests Stop through the app when an observation fails
during an active task.

The document and search requests had decoded 55 and 17 tokens respectively
when the controller observed active generation. Each refused a Stop request
with the wrong task identity. The correct requests completed their teardown
in 2.883 and 2.447 seconds, respectively. Both terminal results replayed
after collection. The returned cancellation contained no suggestions.
The test verified runtime exit and profile removal before it accepted the
terminal result. The document worker can also return previously accepted
sections when a later section is interrupted.

## Reviewed qualifications to search phrases

One fictional DOCX contained English and German qualifications, unfinished
study, a negative experience statement and synthetic contact details. The
model reviewed all 406 available text bytes in one section. In 62.652 seconds
it returned three exact excerpts, including the German sentence. Independent
inspection of the source XML matched all three. The workspace had zero facts
until the controller used the review action to save two selected excerpts.

The search worker used both reviewed qualifications and all 144 characters
of the active instructions. It proposed ten distinct phrases in 194.462
seconds. The phrases covered backend, measurement systems, database and
data engineering work. Three included remote work and four included Berlin.
The grade found zero synthetic contact identifiers and zero unsupported
seniority, management or front-end terms. The controller corrected one
saved qualification and the earlier plan returned `stale`. Status no
longer returned the earlier phrases as a current plan.

This run exercised local query planning through the normal app routes.
The controller made no public search requests. The measured roles and
query counts apply to this frozen fixture.

## Build and host observations

The canonical Windows build, formatting and warnings-denied Clippy passed.
The focused suites passed six document-review and two search-planner tests.
The workspace passed 1,538 tests with 659 ignored. All 180 web UI tests
passed, including the selected task's Stop action and cancelled display.
Both live runs used the same compiled app. Its build receipt covers 755
scoped source paths.

Each of workspace state, storage status and application-record history
answered 20 times during model work, with maximum sampled times of 25.53,
26.44 and 23.13 ms respectively. The lowest sampled available host RAM was
14.90 GiB. All owned processes and listeners exited. The closing snapshot
showed 32.99 GiB available, no matching processes, tasks or startup entries,
and zero resident models in the borrowed Ollama service. The Windows
service query was unavailable. The read-only registry check found zero
matches among 889 service image paths and 241 service DLL paths, with four
inaccessible keys. None of the four new firewall event 2099 records matched
the app or owned runtime.

The first controller interruption left one inactive profile in the ignored
test directory. Automatic approval review blocked removal of its expired
loopback key under its policy. The corrected run released every model
profile. The test sent zero applications or emails.

## Remaining qualification

Use more source documents and profiles, including held-out long and scanned
materials and queries with conflicting preferences. Pair the native and
legacy runs on frozen inputs and connect the accepted plans to separately
qualified public discovery. Listing contacts, semantic duplication and
application workflows still have migration work.
[Runtime retirement criteria](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

## Evidence identifiers

The app SHA-256 is
`77864f0eebcf7a3ef3b2e96c1e9cdaacba44dcd79805ad00fc7287b3e5373f72`.
The receipts are under `target/native-qualifications-a23cbd23/`.

| Receipt | SHA-256 |
| --- | --- |
| `checked-fixed/build-receipt.private.json` | `9d2b0a881a5245db7353f6674a3370230e423032fc70f3cfadd4c0fadc92e82a` |
| `ui-check.private.log` | `e652d7de1b1b5da0294ef66cbc911fe0664ffd3544141de63428ccf72043fe68` |
| `live/result.private.json` | `b27c03e44b150a82057fbc31587aa87383b99ac9d4d25e75fc1de13c446f7d84` |
| `live-resumed/result.private.json` | `ce8d3b272f3fc95db5ae4665a8385640c62bf9f8abc29098d02a494085e3d7cf` |
| `live-resumed-containment.private.json` | `4dda790de7f328deb4ea5280a8fdb1a937bd63e21b216f1b2fcb47c8e175c593` |
| `independent-grade.private.json` | `9ba88579893bd141a05d28ed52b9222a360ae23eeff21ccbd74bde7cbd5b9507` |
| `closing-observations.private.json` | `4ded71bdc9ca1f9ffd110a19b58f17e25c8d30c140f0a5f92d45d5471753ab27` |

The closing host snapshot is `target/native-qualifications-a23cbd23-final.private.json`
with SHA-256 `0398f1d08871a6b81b40d7599761868d59b522761c11f76313c1f101fdba9984`.

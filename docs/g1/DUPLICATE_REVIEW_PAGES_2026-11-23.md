# Paged duplicate review on large workspaces

23 November 2026 · Windows x64

The dashboard reads ranking, profile, documents and index coverage through its
usual snapshot. Duplicate review requests a page only when opened for a
listing. The page returns up to 15 links, the current count and a cursor from
the other listing's ID. Both orientations of a pair use the same saved identity,
revision and history. Confirmed matches still identify the kept listing.
Different-job decisions remove the pair from review. SQLite migration 55 adds
an index for seeking from the second listing. The existing worker reads the
page and count in one snapshot.

## Compiled comparison

Both builds used the same encrypted fictional workspace. A larger copy added
130 jobs through the normal add-listing endpoint and migrated from schema 54
when the candidate opened it.

| Dashboard case | Baseline `57f6a756` | Candidate |
| --- | --- | --- |
| 400 jobs and 59,900 duplicate proposals | HTTP 200, 23,909,443 bytes, 3.16–3.84 s | HTTP 200, 248,928 bytes, 1.69 s |
| 530 jobs | HTTP 500 response-budget error after 3.77 s | HTTP 200, 327,708 bytes, 2.16 s |

The 400-job comparison matched the original ranking, job order, facts, documents
and profile revision. It compared all 399 pairs for one listing, in order and
with complete record equality across 27 pages. A store regression verified
seeking in both orientations and continued correctly from a cursor whose pair
was subsequently marked different.

The 530-job fixture exercised Next, revision-bound confirmation and a
different-job decision. A stale revision and a repeated decision were refused.
Reopening kept the confirmed record visible from either listing, removed the
pair marked different and retained the same job order. During its dashboard
read, workspace status returned in 16.0 ms and Pause in 15.9 ms. The owned
model-import worker exited while its catalogue was still held. During a 10 MiB
upload, status returned in 1.3 ms. Downloading the uploaded file matched the
original SHA-256 digest.

## Rendered and host checks

Headless Chromium 156.0.8078.80 loaded the 530-job workspace over its private
debugging pipe. Opening general job details made no duplicate review request.
Opening Duplicate review showed 15 of 529 links. Next and Previous returned
the expected pages. A committed Different jobs action reopened the review with
528 links. The pager was checked at 1,440 px, 390 px and actual 200% browser zoom.
The retained captures show the control labels and wrapping. The first renderer
attempt needed an explicit automation flag to observe its native launch
arguments. The first zoom screenshot was recaptured from the browser surface
after layout settled.

The canonical Windows build, warnings-denied Clippy and 1,556 workspace tests
passed, with 666 tests ignored. All 172 UI checks passed once the two duplicate
checks targeted the extracted controls and verified their actual bound payloads.
The two test-only edits were verified separately from the production build.

The app Jobs, renderer and temporary browser profile were released. Sampled RAM
remained at or above 30.06 GiB during the compiled comparison and 28.70 GiB during
the UI run. The closing audit recorded 29.81 GiB available and zero matching
processes, startup entries, scheduled tasks, resident Ollama models or new
firewall event 2099 records. The service query was unavailable. The read-only
registry fallback found no match among 889 readable image paths and 241 DLL
paths, with four inaccessible keys.

Pagination bounds the duplicate payload. Large job ranking snapshots and
sustained concurrency across the whole application workflow still need further
qualification. [Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Baseline and reproduced response-limit failure | `3cf79c4ad9c702c86fa48358b72812e1ac0eebee2c4ff9f5ac6c241aa98e8b7b` |
| Baseline stable ranking and review comparison | `1003979c413554f5b9d8b64411a7d5e4e7fec96089fc41d1b83beb0cb2bafcf6` |
| Source-bound Windows build and tests | `da2ef59cc028f74cda4bb52e645338201ca9fbb44a38711bd01c94e254be52d5` |
| Compiled dashboard, review and mixed controls | `05065f187b5986a22c826df42a896d69eab8f61ee624a0546af9f69875a96983` |
| Candidate containment | `f9d3d95fbe7732e447a48ba2fb63c38c9b27981b6b12957b7debbc4455e8dfb4` |
| Headless review and browser zoom | `ae30205b988f79351a563a4740a60bf6d2bf939765e5ada753013aec4dc8e94f` |
| Renderer containment | `c7f53f10b4432c37f0c8644fff7a62c928e1435c7e73ab44035ce5c42024d8a0` |
| 390 px capture | `cd444354ae7a896d3c2dbb0440031c18de7f6d080fc8127f124fa3de48f71689` |
| 200% zoom capture | `2e831b1d33df155c5de0eac13afa938b7c22d6c072ff436ffe022c08c2b9fbee` |
| Closing host audit | `6b6a2c79f3d39f26ee5ee25f0e0515d2d3485c6dac0643f24f9737459e427d83` |
| Firewall and registry observation | `3781df1845d65eebd7bd26d806e24e3968fb9b9098fe56454589135fd2b196eb` |

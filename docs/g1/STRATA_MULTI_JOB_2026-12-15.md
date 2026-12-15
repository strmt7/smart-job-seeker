# Switching saved jobs during form review

[Reproduce the two-job exercise](../LOCAL_VISION_QUALIFICATION.md#automatic-review-in-the-rendered-workspace)
with `contact-sections`. Use the same frozen profile and form for the
ordinary run and the `--stale-listing` run. These are isolated Windows
development checks. No request goes to an employer.

## What must remain bound

```mermaid
sequenceDiagram
    participant UI as Workspace
    participant API as Form routes
    participant DB as Encrypted store
    participant Browser as Isolated browser
    participant Files as Attempt folder
    UI->>API: Inspect saved job A
    API->>DB: Bind job, description, route and candidate profile
    API->>Browser: Capture document and controls
    API->>Files: Save original ad and inspected fields
    API-->>UI: Return review for A and session S
    UI->>UI: Uncheck one answer, switch to B, hide A and make it inert
    UI->>UI: Return to A, verify same unchecked answer, restore it
    UI->>API: Fill with A and S after explicit review
    API->>DB: Check activity, stage, revision and route in one snapshot
    alt Saved description changed
        API-->>UI: 409 listing_changed
        UI->>UI: Disable the outdated plan
    else Current listing
        API->>Files: Save reviewed requests after preflight
        API->>Browser: Recheck destination, document, controls and values
        Browser-->>API: Report completed actions and readbacks
        API->>Files: Preserve entry and visual evidence
        API-->>UI: Report native and visual comparisons separately
    end
```

The public workspace sends `job_id` alongside `session_id` and
`reviewed` to `POST /api/form/fill`. A stale client that omits the job
must reload. The server requires an explicit close before replacing a
live inspection. Switching jobs keeps edits only in the current page.
A browser reload can lose unsaved edits.

The [qualification controller](../../apps/web_app/src/source_review_http.rs)
also gives the real fill handler the correct session with a missing job
and then job B. Both must fail before entry. The test only allows one
attempt folder. After shutdown a fresh process reads the saved roles,
description and pending inspection revision. Job B must remain shortlisted
without any review reasons. A refusal requires blank native controls,
zero visual follow-ups, no requested answers and no fill events.

## Scheduler comparison

The [installed server](../../apps/web_app/src/main.rs) runs
`serve_open_workspace`. It expires sessions, collects orphaned work,
advances duplicate indexing and schedules Windows report, archive,
ranking, email preparation and inventory workers. It dispatches the
remaining operations through `serve_request`. The rehearsal uses the
same HTTP parser, response writer and form routes. Its private loop
drains only admitted requests, pre-indexes both jobs and supplies an
isolated browser at launch. Its controlled description replacement
happens just before the fill handler. It cannot establish behavior
under concurrent scheduler writes, restarts or expiry during entry.
The initial snapshot does not lock the database across browser work.

## Windows development evidence, 15 December 2026

The paired development runs used Strata 0.1.79 HIP, Qwen4-35B-A3B-Unbound-Compact,
32,768 tokens, xhigh reasoning and the pinned projector for image checks.
The native times include test compilation. Peak commit covers the owned
Windows Job, and minimum headroom is sampled available system RAM.
Neither number measures VRAM.

Before consolidating eligibility checks, both the changed and unchanged
cases passed. One initial launch deferred before inference because the
host already had model activity. The changed case took 79.764 seconds
with 3.41 GiB peak commit and 27.68 GiB minimum headroom. It produced
one inspection answer file. The unchanged case took 141.991 seconds
with 5.05 GiB peak commit and 26.83 GiB minimum headroom. Both applicant
fields matched native readback and the full-page transcription. No
referee field changed. The native report digests were
`5478d973d8971b6db8558eed2fb45e2dc66114aa122c289ecbcda72f4da1fa94`
and `104e93d4173f032dfa8a2fc5414ec011b283db84d43c6b1c96967270522a23a0`
respectively.

### Rerun after consolidation

The final two runs exercised the shared `form_review_current` check.
Both rejected the missing and mismatched job IDs. The second job had no
attempt or pending reason. The encrypted store reopened successfully
after each run. Both first-job attempts remained in manual review.
Both form browsers closed with zero observed non-read requests.

| Saved description | Outcome | Answer files | Screenshots | Native seconds | Peak commit GiB | Minimum free RAM GiB |
|---|---|---:|---:|---:|---:|---:|
| Changed | HTTP 409, zero edits, inspection only | 1 | 2 | 60.702 | 3.41 | 27.75 |
| Unchanged | Both applicant fields verified, both reference fields blank | 3 | 5 | 116.658 | 5.04 | 26.24 |

The UI counts one fill **request** in each case. Only the unchanged
case reached entry. The 988-token image was read without close-ups or
presence hints. The form planner decoded at 59.7 and 57.4 tokens/s,
and the image reviewer at 58.1 tokens/s. These short calls use
`(tokens - 1) * 1000 / decode_ms` and exclude prefill, startup and
image processing. Peak sampled dedicated GPU usage was 14.13 GiB.
These measurements do not establish sustained throughput or a rate of
complete autonomous applications.

Native report SHA-256 digests in table order are
`2f69e99f07d044f9774b9bbfbc8f3969550ca59d53975df5526a2d25a051b5b8`
and `2a80865d29175a891722cec8596287bd4b3b491aefea19a48f751d8dde3fe395`.

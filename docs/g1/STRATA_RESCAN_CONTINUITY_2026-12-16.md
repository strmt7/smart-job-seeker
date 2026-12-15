# Expanded forms after capture and before entry

The [earlier rendered exercise](STRATA_RENDERED_RESCAN_2026-12-16.md)
established that a required field can appear while typing. The subsequent
review still depended on a live page. A form could change while the
application gathered evidence or after a proposal was displayed.

## Lifecycle

```mermaid
sequenceDiagram
    participant H as Fill handler
    participant B as Isolated browser
    participant W as Navigation worker
    participant R as Review route
    participant A as Attempt record
    H->>B: Retain native identity after verified partial edit
    W->>B: Check retained answers, page, URL and request counter
    W->>W: Prepare a fresh proposal
    W->>R: Return browser, proposal and retained evidence
    R->>B: Read links and capture page segments
    R->>A: Archive inspection evidence
    R->>B: Recheck live form and earlier answers
    alt Page changed
        R->>A: navigation_invalidated
        R-->>H: Informational preview only
    else Page current
        R->>A: Record mapping when present
        R-->>H: Require a new explicit review
        H->>B: Check retained answers even if omitted from selection
        alt Changed since publication
            H->>A: rescan_invalidated
            H-->>H: Retire suggestions before creating a grant
        else Unchanged
            H->>H: Continue existing approval and per-field checks
        end
    end
```

The active rescan retains the latest native proof and the completed
answers from consecutive additions. Only an actually completed correction
can supersede a retained answer. The previous section must still match
its inspection ID. An absent mapping, ambiguous selector or incomplete
readback stops the transition. A manual inspection or a new destination
ends this chain. The ordinary prior-section history remains independent.
The checks are sequential. A site may still mutate between observations.

## Negative controls

The [rendered completion procedure](../LOCAL_VISION_QUALIFICATION.md#run-both-decisions-in-the-workspace)
runs two model-free checks before loading the workspace. Each uses a
fresh fictional document and a separate encrypted workspace. The grader
supplies reviewed values for these checks and calls the compiled fill,
capture and publication paths. They measure browser and application
behavior only. The subsequent positive run uses the actual mapper and
visual reviewer.

- Replace the required city input after capturing the new page. The
  screenshot and schema must be unchanged. The native identity must
  differ. The app must withhold suggestions and record one invalidation.
- Publish a stable review, then change the name in the isolated form.
  Request only city and email. Reject the attempt and reject the same
  request after restoring the old name. The two remaining fields and
  the emergency contact must stay blank. The first request to fill the
  name must be the only requested batch in each archive.

The first development run failed before either mutation because the
test preview omitted the initial hidden-control warning. The product
refused the inconsistent inspection. The corrected probe keeps the
browser's original warnings.

## Windows headless observations, 16 December 2026

Both model-free checks passed after the fixture fix. Each journal contained
one requested batch, a partial fill and exactly one invalidation for its
task. Neither recorded a completed fill. The two images across input
replacement had SHA-256
`4a82157017f7f9fc671dd28418931889105377de4364ad3c923d17b6806a2e30`.

The stable case used the same Qwen4 Strata profile as the previous
exercise. Both inspection images and the final rendered verification
screenshot were identical to the earlier run. The first approval entered
the name only. The second retained that name and entered the city and
applicant email. All three raw visual readings and native values agreed.
A deliberately different expected email was rejected. The emergency
contact stayed blank. The workstation reported zero non-read employer
requests and both isolated browsers closed. A new process reopened
six answer files and nine screenshots from the positive case.

| Run | Outcome | Native report SHA-256 |
| --- | --- | --- |
| Missing initial warning | Stopped before the first edit | `5b43c77ffc7afbc2be7249cb8e8d8e82c86d4ba3fa0cedafc4d43073b032e36b` |
| Corrected probes and rendered workflow | Passed both refusals and the stable review | `28322c6f2b9717834d1ecc9b6ba645221952c15ac29ac6b44b214dde02e2b8f8` |

The successful launcher recorded 261.453 seconds including compilation
and the additional cases. Peak Job commit was 5.07 GiB. Minimum sampled
available host RAM was 20.52 GiB. Timing is unsuitable for a model speed
comparison. These are regressions on a known fictional layout. No
application was submitted. Multiple required fields appearing one at a
time, network changes during planning, and the same mutations on a live
unfamiliar site remain outside the evidence.

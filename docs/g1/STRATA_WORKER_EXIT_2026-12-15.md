# Recovering from a visual worker exit

The workspace needs to distinguish two events. A [user stop](STRATA_STOP_CLOSEUPS_2026-12-15.md)
lets the current field finish and prevents the next reading. A missing
worker response cannot establish anything about the field. The initial
native readback still describes what was entered. It supplies no visual
confirmation.

## Recording the failure

```mermaid
sequenceDiagram
    participant U as Workspace
    participant R as Form review
    participant W as Private Strata worker
    participant A as Attempt folder
    participant D as Encrypted review queue
    R->>D: Mark the capture pending with a revision
    R->>A: Save the image and task identity
    R->>W: Request a focused reading
    W--xR: Exit after image acknowledgment and first token
    R->>R: Drain owned processes and remove scratch
    R->>A: Save failed result without a transcription
    U->>R: Collect the scoped status
    R->>D: Replace the exact pending revision with a manual reason
    alt Transaction committed
        R->>R: Cache failed status and retire task
        R-->>U: Return saved status and image hash
        U->>U: End the sequence and show unchecked fields
    else Queue write failed
        R->>R: Retain the terminal task
        R-->>U: Report persistence failure
    end
```

The two queue writes share a transaction. Removing the exact pending
revision first frees a slot even when all 20 slots are occupied.
A newer pending revision survives an older completion. When recording the
outcome fails, a later status request can retry storage without launching
inference. Collecting an orphan uses the same transaction. Replaying a
cached failure leaves the database alone, including after a user clears
the reason. The file write and database transaction remain separate.

## Headless Windows observation

The [interruption test](../LOCAL_VISION_QUALIFICATION.md#unexpected-exit-during-a-close-up)
used the fictional `contact-regions` workspace with two shortlisted
jobs. The production server dispatched the review through a restricted
test loop. Two isolated browsers rendered the workspace and form.
Strata 0.1.79 HIP ran Qwen4-35B-A3B-Unbound-Compact at 32,768 tokens
with the same projector and reasoning configuration as the earlier
contact trials.

The page reading used 988 image tokens. The model transcribed the
applicant caption as “Candiate” and neither field earned a match. The
workspace then selected the applicant email. The test worker exited
after its first native token on that image. The test verified that the
worker's image hash matched both the failed receipt and archived PNG,
that the process group drained and that the private directory was gone.
The corresponding screenshot remained available with the warning.
No second close-up started and no stop event was recorded.

The workspace reported 0 of 2 checked and offered explicit recovery
after reload. A fresh process without model configuration reopened the
encrypted store. It found the manual failure reason and no outstanding
pending reason for the failed task. The attempt retained the failed
result and no visual follow-up for that image. The other job remained
untouched. No application was sent.

The interrupted run took 177.942 seconds. Peak Job commit was 5.04 GiB
and the minimum sampled available host memory was 25.90 GiB.
Native report SHA-256
`74c3b6739be8519f393bfcf4cc17eed2e295df63d44b6c8911663c677566c4db`.

## Uninterrupted reference

The reference used the same 950 source inputs, launcher, engine files,
runtime profile, fixture, browser, UI inputs, selected fields and initial
inspection image. Page observations and comparisons were identical.
The first focused PNG also matched. Its base64 SHA-256 was
`466117fd8103aae7cbb0464d00c8f011b80ce37cf9e21592b8178ad6a6519874`.
Only the reference returned focused readings. The 405-token email and
675-token name images both matched the reviewed answers and browser
readback. The second image included the preceding email field. Only
the intended name was graded.

| Recorded outcome | Interrupted | Uninterrupted |
|---|---:|---:|
| Applicant fields entered | 2 | 2 |
| Reliable page matches | 0 | 0 |
| Focused results completed | 0 | 2 |
| Failed focused tasks | 1 | 0 |
| Emergency contact edits | 0 | 0 |
| Archived screenshots | 7 | 9 |
| Non-read requests from the form browser | 0 | 0 |

The reference took 227.468 seconds with 5.04 GiB peak Job commit and
25.90 GiB minimum sampled available host memory. The encrypted store
reopened successfully in both cases. Both browsers closed.
Reference report SHA-256
`7d93cea775e84494173b92cb51d049f9fedc9d294f72b2ebc3c611ff8c7b9327`.

This checks recovery on one familiar layout. It does not measure
unseen form coverage, installed scheduler behavior, or a full process
crash between the file write and the database commit.

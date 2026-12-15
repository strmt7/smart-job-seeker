# Stopping automatic visual checks

The [rendered test](../LOCAL_VISION_QUALIFICATION.md#stopping-automatic-close-ups)
uses a fictional application with an applicant and an emergency contact. Both have
name and email fields. The first page reading can misidentify the
applicant caption. The application keeps that reading and schedules
closer views of unresolved fields.

## What the stop controls

The workspace owns the queue. **Stop remaining close-ups** prevents the
next field from starting immediately. The current task can finish its
image reading, browser readback and archive writes. Stopping does not
undo edits, close the review, submit an application or change a value.

```mermaid
sequenceDiagram
    participant UI as Workspace
    participant API as Form routes
    participant Worker as Strata
    participant Store as Review history
    UI->>API: Focus one completed field and start image review
    API->>Worker: Read the focused image
    API-->>UI: Running with task and field identity
    UI->>UI: Stop scheduling remaining fields
    UI->>API: Record stop for job, session, task and selector
    API->>API: Check the latest saved capture and scope digest
    API->>Store: Append event and flag manual review
    API-->>UI: Return original stop receipt or error
    Worker-->>API: Finish the current transcription
    API->>Store: Retain the observation and freshness check
    API-->>UI: Return the current comparison
    UI->>UI: Count checked and unchecked fields
    UI->>API: Reload and recover session status
    API-->>UI: Offer explicit resume or close
```

`POST /api/form/visual-followup-stop` records the decision. It accepts
`job_id`, `session_id`, `task_id` and `target_selector`. The current
session must contain the selected field among its completed controls.
The server uses the same capture digest as admission. The latest
admission retains the first persistence result, including errors, so a
repeated request cannot append another event or advance the stored
review revision again. The event names the visual task and carries
no answer text. The archive associates it with the original screenshot
separately from later freshness evidence.

The journal and database are separate writes. The workspace warns if it
cannot confirm the save. An unsuccessful save never restarts the queue.
This mechanism stops subsequent checks. Killing a worker in the middle
of image processing, abrupt power loss and conflicting edits in another
tab are outside the measured scenario.

## Windows evidence, 15 December 2026

The stopped run used Strata HIP 0.1.79 and Qwen4-35B-A3B-Unbound-Compact
with 32,768 context tokens and xhigh reasoning on the RX 9070 XT.
The controller waited for a running targeted status before clicking
the real stop control. The journal order was focused capture, stop
request and freshness check. The initial reading misspelled “Candidate”
as “Candiate” twice and identified neither field reliably. The 405-token
close-up read the applicant email correctly. The independent browser
readback agreed. The unchecked name received no visual credit. Both
emergency contact fields stayed blank.

The UI recorded one inspection, one reviewed entry, two visual starts
and one focus. No additional poll, focus, entry or inspection started
on reload. It offered **Resume current review** and **Close current
review**. After browser and worker shutdown, a fresh process verified
the pending inspection, the manual-review reason and the single marked
screenshot. Three answer files and seven screenshots remained.
Native time was 173.647 seconds, peak Windows Job commit was 5.05 GiB
and minimum sampled available RAM was 26.06 GiB. Native report SHA-256
`12d5e436ec1a22239ad02c6af474f79954f8ac217696b08d905b5061aa41e81a`.

### Matched uninterrupted run

The two reports matched on the source inventory, launcher, engine,
runtime profile, browser binary, UI inputs, fixture, selected controls
and initial inspection image. The full-page and first focused image
hashes, model observations and comparisons matched exactly. Only the
uninterrupted run started the second close-up. Its 675-token image
also showed the preceding email field. Only the selected name was
graded. Both focused results matched the reviewed values and the
browser readback. The second job had no attempt in either run.

| Evidence | Stop during first close-up | Continue |
|---|---:|---:|
| Full-page fields identified reliably | 0/2 | 0/2 |
| Focused results matched | 1/1 | 2/2 |
| Applicant fields with visual and native agreement | 1/2 | 2/2 |
| Emergency contact fields changed | 0/2 | 0/2 |
| Stop events | 1 | 0 |
| Archived screenshots | 7 | 9 |
| Non-read requests from the form browser | 0 | 0 |

The uninterrupted case took 215.720 seconds with 5.04 GiB peak Job
commit and 26.12 GiB minimum sampled available RAM. Both runs retained
manual-review status and three answer files. Both form browsers closed.
Native report SHA-256
`42fe54717a3985f96d63d8ec58d5bc9d2029eaed587cce9f2443aeba1cbbd502`.

These two observations qualify one scheduling decision on one familiar
layout. They cannot establish accuracy on unseen forms, delivery or
the rate of complete autonomous applications.

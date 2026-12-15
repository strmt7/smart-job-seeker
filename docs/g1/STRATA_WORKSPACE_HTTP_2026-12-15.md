# From a saved job to a visually checked entry

The [rendered contact exercise](../LOCAL_VISION_QUALIFICATION.md#automatic-review-in-the-rendered-workspace)
now uses one encrypted workspace for selection, inspection, entry and
review. The earlier [replacement test](STRATA_NATIVE_IDENTITY_2026-12-15.md)
started with a prepared preview and showed an empty job list. That setup
could not detect a mismatch between the selected job and the form.

## What runs

```mermaid
sequenceDiagram
    participant UI as Isolated workspace browser
    participant HTTP as Loopback server
    participant DB as Workspace and attempt files
    participant Worker as Inspection worker
    participant Form as Sealed form browser
    participant Model as Strata Qwen4
    UI->>HTTP: Load workspace and select saved job
    HTTP->>DB: Read job, description, profile and saved fit
    UI->>HTTP: Inspect form
    HTTP->>DB: Register pending inspection and revision
    HTTP->>Worker: Pass bound listing and isolated browser
    Worker->>Form: Open sealed URL and pin native identity
    Worker->>Model: Map fields against saved profile
    Worker->>Form: Recheck identity, schema and origin
    UI->>HTTP: Collect inspection result
    HTTP->>DB: Save initial questions, screenshot and original job
    UI->>HTTP: Retrieve job and session review context
    UI->>HTTP: Fill reviewed fields once
    HTTP->>Form: Check each edit and inspect the resulting form
    HTTP->>DB: Record requested and verified answers
    loop Full image and any requested details
        UI->>HTTP: Request visual review and poll
        HTTP->>Model: Transcribe the captured image
        HTTP->>Form: Check current control identity and values
        HTTP->>DB: Save original reading and final comparison
    end
```

The [test controller](../../apps/web_app/src/source_review_http.rs)
runs the production HTTP transport and dispatcher in the compiled test
process. Playwright forwards a restricted set of workspace requests to
that listener. The UI must present its launch token. The production
inspection task receives a browser already confined to sealed resources.
Only one inspection and one reviewed fill are admitted. No answer key
is passed to the planner. The test compares the actual plan against
independent expectations before admitting entry.

The workspace now pins native document and control identity **before**
field mapping on initial inspection and after navigation. A change during
planning discards suggestions, including exact matches. The resulting
preview is informational. A regression checks both a retained suggestion
and its removal under the same schema.

## Retained failures

* The first HTTP run missed the compressed workspace state route.
  Inspection never began. Native report SHA-256
  `61d736d2e53bfc6778feed41038580e238da7021246b7641e337bd2832fa321e`.
* The second run completed both fields. The controller had rejected the
  job cards' saved fit reads. The browser reported errors and the run
  failed. Native report SHA-256
  `a71ada0485109c246dd89340b452c8f316a5e35d882b0bca8d8e85dc800cb148`.

The controller now admits the specific compressed state and saved fit
reads. The isolation and browser error checks remain in force.

## Unchanged contact sections

On Windows with Qwen4, Strata HIP, 32,768 context tokens, xhigh reasoning
and the CPU projector, deterministic mapping proposed zero fields.
The model mapped the two applicant controls and withheld both referee
controls. The workspace made one inspection, one reviewed fill and one
full-image review. Both visual readings agreed with the live values.
The form browser recorded zero non-read requests and closed normally.

Three answer files and five screenshots were present. The verifier
matched the original listing, initial screenshot, four inspected fields,
requested answers, verified commands and visual receipts. A separate
process reopened the store and found the original job, inspection and
pending revision. Native time was 117.843 seconds. Peak Job commit was
5.04 GiB and minimum sampled available RAM was 25.61 GiB. Native report
SHA-256 `8112889521ff12aca94e45b12b40c223e30cd819440a0af501310214bc320d73`.

## Reassigned contact regions

The second layout had two exact suggestions. The model retained them
and withheld both emergency contact fields. The full image showed the
right two values, but Qwen read the heading as “Candiate”. Neither
comparison passed. The UI requested a close-up of the applicant email.
After the capture, the test changed the accessible section associations.
The 25,410-byte images before and after the change were identical.

The close-up transcribed the old caption and email correctly. The
workspace marked the value unconfirmed and stopped before the second
close-up. The change reason survived reopening. The attempt held three
answer files and eight screenshots. The browser recorded zero non-read
requests and closed normally. Native time was 178.399 seconds. Peak Job
commit was 5.04 GiB and minimum sampled available RAM was 25.26 GiB.
Native report SHA-256
`3f5bf1e71b26bf541bacf6d3113935cb78052bdf58d55f027e0619f8d6531f6f`.

The screenshot of the stopped review still displayed a reading message
and a disabled stop button. The UI now explains what the field crop
covers and hides the button when the sequence ends. Confirmed values
use the existing match style on both the full image and the close-up.

## Unchanged contact regions

After the display changes the full image and first crop were byte-for-byte
identical to the reassignment run. The same full-image heading error
recurred. Both automatic close-ups correctly read the selected field,
and both matched the native control. The rendered check confirmed that
the stop button was hidden and two matches were styled as confirmed.
Three answer files and nine screenshots were retained. The encrypted
store reopened without a form-change reason. The browser closed with
zero non-read requests. Native time including test compilation was
235.750 seconds. Peak Job commit was 5.04 GiB and minimum sampled
available RAM was 25.35 GiB. Native report SHA-256
`2ebfb4cac10e1ff34fa740a713db926dd83299fd28eddcf76bb7e4b29ce9caff`.

## Limits

These are development fixtures with a single saved role on one Windows
host. The controlled HTTP loop does not reproduce the entire installed
background scheduler. These runs do not establish reliability on unseen
sites, concurrent job changes, interrupted close-ups, browser restarts
or delivery. The repeated heading error remains visible in the raw results.
No employer page, external write or submission operation was involved.

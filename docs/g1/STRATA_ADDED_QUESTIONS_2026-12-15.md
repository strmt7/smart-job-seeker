# New questions during reviewed entry

When an answer reveals another question, the workspace can now start a
read-only inspection automatically. It uses the same cancellable task as
**Inspect current page**. Each new batch of edits still needs a fresh review.

## Decision and handoff

```mermaid
sequenceDiagram
    participant UI as Workspace
    participant F as Fill route
    participant B as Browser
    participant A as Attempt folder
    participant N as Rescan task
    participant M as Local mapper
    UI->>F: Reviewed answers for one job and session
    F->>F: Consume the grant before any edit
    F->>B: Enter and verify one answer
    B-->>F: New question is visible
    F->>F: End the batch and compare original fields
    F->>B: Check native identities, destination and requests
    F->>A: Retain partial commands and screenshots
    F->>B: Recheck completed answers
    alt Verified addition and saved evidence
        F-->>UI: 409 questions_added
        UI->>N: Rescan original session and job, after_addition=true
        N->>N: Check listing, profile and single-use candidate
        N->>B: Inspect the page and recheck saved answers
        N->>M: Propose answers for the new form
        M-->>N: New mappings
        N->>B: Recheck identity, network and earlier answers
        N-->>UI: New review or manual attention
    else Other change, uncertain activity or missing evidence
        F-->>UI: Stop for manual review
    end
```

The classifier shares the [recorded-form checks](CONDITIONAL_FORM_CONTINUATION_2026-11-14.md)
for native scope, unique selectors, unchanged descriptors and an added
question. The workspace allows no optional removals or catalog refreshes
on this path. It also requires no review barriers, an unchanged document
and loader, and ordered retention of native controls. Selector and backend
node pairs prevent a new sibling from taking over an old field's path.

The candidate belongs to one browser. The workspace checks the active job
and session before scheduling it. The server independently checks both,
the saved listing and the profile. A manual rescan discards the candidate.
The automatic path compares the new inspection with the retained page and
checks earlier values before inference and again before publishing the plan.
If those checks fail, no actionable proposal is available from the rescan.
The model never receives native node identities or authority to write.

## Windows headless exercise

The [procedure](../LOCAL_VISION_QUALIFICATION.md#a-field-appears-during-entry)
used the earlier fictional country and city layout with a sealed HTTPS
replay and a private encrypted workspace. The same Qwen4 Strata profile
provided the initial plan, second plan and visual reading. The native
test called the compiled route handlers directly. The UI test used
those request and response contracts in a separate JavaScript context.

The `--conditional-entry --check-reload` run rejected the original
document after a same-URL reload with identical pixels. A fresh review
proposed country and email. Selecting the country exposed the city.
The response was `questions_added` and both text inputs remained empty.
A wrong job could not start the conditional rescan. Recapture checked the
country but did not accept the changed page as the original.

The new session proposed all three answers. It refused reuse of the
automatic request, the old approval and a fill without explicit review.
After the second simulated approval it retained the country without
typing it again and entered the city and email. All three raw readings
matched. All three live values matched. A deliberately different expected
email failed the comparison against the same transcription.

The fresh process recovered five answer files and seven screenshots.
Elapsed time was 175.412 seconds including the build in the runner.
Peak Job commit was 4.77 GiB and sampled available RAM stayed at or above
20.82 GiB. Native report SHA-256
`20d465f666ca942e28cd01ed069ad234453a64ac8396f47aafe87ebde7c39ee7`.

## Interrupting the proposal

The `--cancel-rescan` run used the same source, launcher and browser.
Both initial images and both expanded images were byte-identical.
The runtime profiles differed in the vision device entry. Cancellation
does not invoke the final vision task.

The test stopped the new inspection on its first observed generation
token. The measured settlement interval was 801 ms. The worker scratch
directory was removed and the browser closed. A new process recovered
two answer files and three screenshots. The failed batch remained marked
for review. Neither run observed a non-read request from the form browser.

The cancelled run took 72.076 seconds with peak Job commit of 3.15 GiB
and minimum sampled available RAM of 22.41 GiB. Native report SHA-256
`586cff00af0348852cae36fe73893bf6b0543e0f8d9ebe33385cf2d61fe29854`.

## Remaining work

These runs qualify one familiar conditional layout and two handler
paths. They do not prove that the rendered workspace can drive the
entire live sequence. The handler test adds a diagnostic recapture
before the rescan. The UI requests the rescan directly. Pair an
independent layout with the running workspace and record false
stops, rejected answers and edits after a late change. Keep live
employer pages read-only. Point-in-time observations cannot exclude
a script changing the page between two checks.

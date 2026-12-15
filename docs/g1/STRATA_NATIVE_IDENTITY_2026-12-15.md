# Recognizing a replaced input during review

The [caption tests](STRATA_SECTION_CHANGES_2026-12-15.md) covered a
question moving between people. A site can also replace a control and
restore the exact same label and answer. A correct transcription then
describes the earlier input. It cannot certify the replacement.

## What the workspace compares

```mermaid
sequenceDiagram
    participant UI as Workspace
    participant R as Review session
    participant D as Browser driver
    participant Q as Strata vision
    UI->>R: Publish a reviewed inspection
    R->>D: Pin the last native inspection
    UI->>R: Request selected entries
    loop Before each edit and at batch end
        R->>D: Inspect and compare to the pinned form
        D-->>R: Native identity, schema, origin and barriers
    end
    R->>Q: Read the captured image
    Q-->>R: Return a literal transcription
    R->>D: Check the live form again
    alt Identity changed or unavailable
        R-->>UI: Preserve the reading, withdraw verification and stop
    else Identity still matches
        R-->>UI: Report the separate visual and native checks
    end
```

The [browser binding](../../crates/waypoint_browser/src/review_identity.rs)
compares the main frame and loader, document roots, ordered native control
IDs from the rendered inventory and the existing embedded scope identity.
The new snapshot stays in the driver. Ordinary reads update only the last
observation. Publishing a new review sets a new baseline. A missing ID
cannot establish a match. Frontend handles and input values are deliberately
excluded. Answers still need their own readback.

The [entry checks](../../apps/web_app/src/form_preview.rs) retain their
before and after distinction so the workspace can preserve partial work.
The [visual check](../../apps/web_app/src/form_visual_routes.rs) retains the
original image and reading while changing stale native matches to
unconfirmed. Reusing the existing inventory avoids another DOM traversal.

## Experiment design

The first same-URL reload of the repeated contact page failed preflight.
Both PNGs were 20,938 bytes with the same digest. The named groups use
document-specific backend IDs, so the existing schema already distinguishes
those sections on reload. The browser closed before a model call. The
[revised pair](../LOCAL_VISION_QUALIFICATION.md#identical-replacement-controls)
uses a flat conditional page for the document reload and keeps both named
sections intact when replacing the applicant name input.

## Replaced input

On Windows, the isolated workspace used Qwen4 with Strata HIP, 32,768
context tokens, xhigh reasoning and the CPU projector. The empty input
replacement passed before the model started. The runner then replaced
the filled but unfocused name input after the full image was saved.
It did not assign the answer. The full inspected form stayed equal.
Both filled PNGs were 26,628 bytes with SHA-256
`1e728446684ada75cebfc2b274e24d2fda811b04063b4f82623a8e6fbd4d34cb`.

Qwen correctly transcribed both applicant answers using 988 image
tokens. The UI showed a changed form and the historical entry count.
It retained zero verified values and started no follow-up. Both
reference inputs remained empty. The encrypted store reopened in a
fresh process with the form-change reason. The browser closed with
zero non-read requests. Native time including test compilation was
142.846 seconds. Peak Job commit was 5.02 GiB and minimum sampled
available RAM was 26.23 GiB. Native report SHA-256
`8626d9151359a90e9708406e1b056c9a41ae8f828e84e4bcebab0f5f216d001e`.

## Unchanged input

The separate run with no mutation used the same browser and launcher
digests. Both runs had the same full-page screenshot key
`63b84042001e5dc2cbde3b98907ac4f985c534018882eafa5561d8b1abc8c1f1`.
The image key hashes the encoded screenshot. The PNG digest above hashes
the decoded file. Both answers matched visually and natively in the
unchanged run. No close-up was needed. The reopened store had no change
reason. The browser closed with zero non-read requests. Native time was
111.636 seconds. Peak Job commit was 5.04 GiB and minimum sampled
available RAM was 26.26 GiB. Native report SHA-256
`cdc2f5960cd4a263f9621bf2d4df929b3fd4fbb3d3b64eabaf1f50170275d3dd`.

## Same-URL reload and conditional entry

Before any answers were entered, the browser loaded the same sealed
response twice. The full inspected forms matched and both 17,391-byte
PNGs had SHA-256
`638ad5d5578edcb721828e0c803bbf8d3d2881776ce6c623feef6e1657fbfc93`.
The original review detected the replacement. With a new baseline, the
[conditional workflow](STRATA_CONDITIONAL_2026-12-15.md) stopped after
the country change, retained the partial record and required a new
inspection. The reviewed second batch entered the city and email.
The full-page read and deliberately incorrect answer check passed without
a close-up. The archive reopened in a fresh process. The browser closed
with zero non-read requests. Native time was 137.724 seconds. Peak Job
commit was 4.77 GiB and minimum sampled available RAM was 25.87 GiB.
Native report SHA-256
`4ce0b01612d5ab0bd2b514081a2c67c61bcf70c6b7cb51da095132d197da06de`.

## Limits

These are development fixtures on one Windows machine. The document
reload happened before entry. The filled input replacement happened
during review. Unit tests cover embedded identity changes, but a live
embedded owner replacement remains unmeasured. Changes between reads can
escape observation. Replacing an unrelated inventoried control can also
stop the whole batch. The rendered pair starts with a prepared preview
and bridges form requests to native handlers. It does not qualify the
complete HTTP workflow or any real employer interaction.

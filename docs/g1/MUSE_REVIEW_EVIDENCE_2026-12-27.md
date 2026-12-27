# Repeated labels and saved review evidence, 27 December 2026

## What the model did

The [address study](MUSE_ADDRESS_ORDER_2026-12-27.md) showed that a second
read can help on a crowded image. Two controls check what happens when
there is no unique text to isolate. In one, only the outer address group
identifies the right City. In the other, two sections have the same
email label and the same answer.

[W3C's grouping example](https://www.w3.org/WAI/tutorials/forms/grouping/)
uses similar address labels. Reports about [missing group ownership](https://github.com/woocommerce/woocommerce/issues/58343)
and [wrapping labels](https://github.com/mui/base-ui/issues/4122)
show why a repeated caption alone cannot establish identity. The
[locator strictness guidance](https://playwright.dev/docs/locators#strictness)
also distinguishes a unique control from simply choosing the first match.

Each fictional case ran twice in the compiled headless Windows workspace
at `4b515474`. Both sides used Muse Glimmer 1.5 30B through Strata, xhigh,
a 524,288 token ceiling, model entry order and automatic summary overviews.
Only the grouped text readback setting changed. Detail zoom stayed off.
Each run used 13 completed generations, verified the final review and
closed its model session. External delivery was disabled.

| Case | Grouped readback | Verified fields | Unknown entered | Strip reads | UI seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| Nested address | Off | 2/2 | 0/1 | 0 | 434.862 |
| Nested address | On | 2/2 | 0/1 | 0 | 469.388 |
| Confirm email | Off | 2/2 | 0/0 | 0 | 680.892 |
| Confirm email | On | 2/2 | 0/0 | 0 | 312.316 |

Both address runs left the previous city empty. Both email entries
retained their own section. All four runs used ordinary image reads.
There was no incorrect value, unexpected entry or unbound identity.
The dedicated strip comparison for the nested case was **inconclusive**
because neither arm used strips. The ordinary email comparison scoped to
one of 20 development cases scored both sides. The other 19 were outside
this comparison. Shared host load varied. Do not infer a speed or accuracy
advantage or update the default panel from these results.

| Private input or result | SHA-256 |
| --- | --- |
| App before review changes | `a990f1588be72ecbfe894b7f87ba08fff3a2d9170408b5fb9d46fd974727ec20` |
| Build sources | `5b927efcf8f0818a41428afc001faee97432d75a40efc8f89e33b7167e5b6f8e` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Nested off | `9299f452a30b7e7e3558de05109a591351ceecc80257c5b3dce9fce440855928` |
| Nested on | `260fef87a64f887c383e6e11d3df03033e09e3965ae6213af429583b059e8638` |
| Email off | `883d7887fa386074504e84fc78710a982feeb6f1427a622f4428dc2db27838a2` |
| Email on | `37d3c8ca85ed7b8ab4d22de59fff80a27cf92a4183812d75458b6d768db632a0` |
| Nested strip comparison | `de7127fb9230646d2d2fd9ac6468bd5fad11055c5d2c3b0eca6597d8c2ac18a0` |
| Email workflow comparison | `f5d9b51df025b59300a78ff236259f292dab1dce00cd2970f8be452393f37031` |

## Reopening a saved review

A normal page could retain a verified final summary after a screenshot
from an earlier step disappeared. The old reader checked more images for
mixed frames and grouped readback than for the default path. Pre-entry
images were outside those checks. [Playwright snapshots](https://playwright.dev/docs/trace-viewer#snapshots)
distinguish the before and after states. Reports of [a trace linked to
another run](https://github.com/microsoft/playwright/issues/41281) and
[missing attachment previews](https://github.com/allure-framework/allure3/issues/171)
informed the checks for wrong and unavailable images.

On reopen, current recordings now check the page or frame, each field,
its pre-entry target, navigation targets and retained image variants
under the original screenshot budget. The browser and saved reader share
the native-to-visual control type mapping. A failed check withdraws the
verification message. When the failure identifies an entry, the saved
view opens there with the section and field label. The original report
remains unchanged. Older recordings without the layout setting keep
their previous evidence requirements.

A separate read-only inventory of 28 successful development records
checked 493 references against the files on disk. They comprised 68 views,
63 entries, 62 entry details, 92 targets, 91 target details, 87 focused
images, 28 enlarged overviews and two input panes. The entries paired
with 63 ordered targets. The other 29 targets preceded section changes.
This inventory checked retained data independently of the Rust reader.
It did not rerun inference.

The [saved handoff check](../LOCAL_VISION_QUALIFICATION.md#saved-handoffs-across-frames)
passed 12 scenarios at each of 390 and 1440 pixels in a headless
AppContainer with zero capabilities and no loopback exemption. After
the first rendering, repeated warnings were consolidated. One rerun
was refused before launch for insufficient available RAM. The next
run passed after headroom recovered. Its 24-image receipt has SHA-256
`c3f9beb51885419b718a6ca766b37c3b3d5c9b65acc0fc9d8d96131651728773`.

The Windows test run passed 49 attempt-record tests, one mixed-frame
review, one linked-PDF history test and seven summary tests. Six separate
opt-in browser tests stayed ignored. The source-copy UI suite and three
review harness tests passed. These checks cover saved evidence and
rendering. Requalify the new binary on complete matched development
panels before considering a default change. Preserve prior failures
and use separate, untouched inputs for held-out qualification.

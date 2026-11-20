# Dropdowns loaded from saved responses

The fictional form requests a saved JSON representation after the country
choice. The page marks the city group busy, reads the response and applies its
options after a 2.8-second delay. The original driver received the archived
response but inspected the former option list and returned no fresh schema.

After an actual choice, the driver now checks whether the active form marks a
control or its enclosing group as busy. It observes that state under the
browser's existing load deadline and verifies the document, control and
replay evidence while waiting. A newly blocked request or a loading state that
outlasts the deadline requires review. The browser reads the final schema only
after the loading marker clears, and the existing choice and visual checks
still apply. [WAI-ARIA busy state](https://www.w3.org/TR/wai-aria/#aria-busy)

The manifest SHA-256 is
`1eefc252706bfa95bbcedfabfd808a3d6215c2341cb507d35e6941b4342459ff`.
The baseline, source capture and native receipts are under
`target/archived-choice-loading-0cfbd6b5/`.

## Matched native replay

The unchanged archive reached final review. The browser observed one successful
fetch for the catalog URL in its resource timing records. The broker's total
served count changed from one to three, so that aggregate alone did not identify
the catalog request. The archive's catalog body SHA-256 is
`019949a3a664b5656cd14ef0b6959181a1dc216ae2a3054e8827aa466adc2390`.

The city dropdown retained its native identity. The prior plan and the retired
option stopped before visual review. The browser left the optional portfolio
blank and checked all four final answers. The replay closed with zero blocked
requests, zero archived non-read responses and no delivery.

Omitting the catalog body caused one blocked request and stopped the attempt.
Keeping the form busy after its successful catalog response stopped the second
attempt at the load deadline. Both sessions closed. The earlier synchronous
dropdown also reached final review under the new loading checks.

## Local model rehearsal

Qwen 3.8 27B and the browser verified all four entries on the frozen archive.
The app recorded one replan after the response, preserved the two employment
scopes, and matched all four rows with fresh native validation at final review.
There were zero extra rows and the optional portfolio stayed blank. Its review
image was byte-identical to the independent native review.

All 20 image requests finished normally. Seven used `xhigh` and returned
separate thinking under Ollama 0.40.16 with 16,384 context tokens. The run took
402.322 seconds, sampled at least 19,542,511,616 available RAM bytes and reached
14,438,612,992 bytes of peak job commit. The model exited and its port had no
listener. The replay logged three served responses, zero blocked requests,
zero recorded non-read responses and no delivery. All 44 checked source
digests match. The report is under `target/private-rehearsal-qualification-29tr8gbl/`.

## Workspace and cleanup

The Windows workspace passed 1,496 tests with 641 opt-in cases ignored.
Warnings-denied Clippy and the debug build passed. An initial workspace run
reported Windows access denied while persisting attempt history. The isolated
test and the full rerun passed. The cause of the first error remains unknown,
and its log is retained alongside the passing check under
`target/archived-choice-loading-0cfbd6b5/`.

The closing audit found no matching processes, browser profiles, resident
models or background registrations. None of the 48 new firewall records
matched the browser or model executables.

This result covers an explicit loading marker and one saved server-dependent
workflow. Unmarked loading, other kinds of delayed transition and live
provider execution remain open.

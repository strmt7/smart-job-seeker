# Redirects between saved application steps

Saved form navigation now verifies HTTP redirects between documents in the
same top-level origin. Each response must come from the archive and be
acknowledged by Chromium. The broker records digests of the URL and origin
and links the request to its native Fetch predecessor in the same session.
The driver follows those links back from the final response. It checks the
origin and uniqueness of each request and retains each archived body digest.
The terminal URL, request, frame and loader must match Chromium's independent
document response. The driver revalidates current isolation before returning
the new form.
[CDP Fetch](https://chromedevtools.github.io/devtools-protocol/tot/Fetch/#event-requestPaused)
[CDP Network](https://chromedevtools.github.io/devtools-protocol/tot/Network/#event-responseReceived)
[HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html#name-redirection-3xx)

Redirects, including the relative location in the qualification fixture, are
resolved by Chromium from the archived response headers. The broker and
driver retain hashes instead of the full addresses or headers. Repeated
addresses, missing links, cross-origin hops, non-GET requests and an
unmatched native final response withhold the transition.

## Matched native qualification

The same frozen archive was used before and after the change. In the baseline
Chromium received a 302 and a 307 before opening the next document. The old
driver stopped at `document_changed` even though the next page had loaded.
With the change, it verified that chain and a 303 before the final review.
Both fields were entered and both review rows read back correctly. The later
workflow also verified that the send control remained untouched. Both replay
reports recorded zero blocked requests and no external delivery.

The archived manifest SHA-256 is
`327944220e8d007e1007da6c6ac38da2a0f50a5636cccaa34bfc51d95ecd3f2d`.
Both results and archive inventories are retained under
`target/recorded-redirect-transition-2f4dec38/`. The broker suite passed all
88 tests, including distinct Fetch session identities and malformed redirect
links.

## Model decision and observed destination

The first app-level run with the new redirect proof reached the second
document and retained a valid redirect receipt. Qwen 3.8 27B selected the
forward button and predicted an answer preview. When the browser instead
found more editable questions, the app stopped at `unexpected_transition`.
Only the first answer was verified. The original result, native model
configuration and screenshot receipts are under
`target/private-rehearsal-qualification-4g9hlcgx/`.

The app now asks the model to identify a safe way to continue to either more
questions or a preview. The outcome comes from the observed destination.
The browser still checks the selected button and verified answers before the
click. It checks the document, fields, isolation and review evidence after
the click. An explicit review-only intent still requires a review outcome.

On the unchanged archive the revised app verified both answers and both final
review rows with a fresh native check. The first decision traversed the 302 and
307 before the second editable step. The second traversed the 303 before the
final summary. Both decisions used `xhigh` at 16,384 context tokens and returned
separate thinking and complete answers. All nine image calls ended naturally.
The replay recorded zero blocked requests, zero archived non-read replies and
no external delivery.

The initial attempt took 273.181 seconds including setup. The successful
repeat took 193.022 seconds, with a sampled minimum of 18,230,214,656 available
RAM bytes and a peak job commit of 14,440,685,568 bytes. The native process
exited and its private listener was gone. The successful report is under
`target/private-rehearsal-qualification-np24a1u1/`.

The single-session guard refused an overlapping browser test while the model
rehearsal was active. The failed launch is retained. The serial rerun passed
with the new intent, and the navigation guard regression passed separately.
Direct document transitions and attachment review also passed.

The Windows workspace passed 1,493 tests with 631 opt-in cases ignored.
Warnings-denied Clippy and the canonical debug build passed. The closing
host audit found no matching processes, browser profiles, resident models
or background registrations. None of the 48 new firewall records matched
the browser or model executables.

This covers one fictional same-origin workflow on the isolated Windows engine.
Replacement of embedded documents, cross-origin redirects and held-out
workflows remain open.

# Document changes inside saved application frames

The saved form driver can continue when the same frame loads another
document. A separately attached frame keeps the same native owner in the
same parent document. For a nested frame, the driver binds the new
document to the previous frame ID, owner node, ancestry and surrounding
frame census. The current owner must still be visible and inspectable.
[Page frame tree](https://chromedevtools.github.io/devtools-protocol/tot/Page/#method-getFrameTree)
[DOM frame owner](https://chromedevtools.github.io/devtools-protocol/tot/DOM/#method-getFrameOwner)

The transition also requires the same origin, a fresh loader, a new
archived bodyless GET chain and matching native response. Once verified,
the current fields get the new document binding. The final review is read
and captured in that frame. Earlier control bindings lose their authority.

## Matched native rehearsals

Two fictional archives each had two editable documents and a final review.
One form used a separately attached frame. The other used a child document
inside that frame. With the original driver, both browsers loaded the
second document and stopped at `document_changed`.

With the new binding, both runs verified two answers at final review. They
followed a 302 and 307 before the second step, then a 303 before the review.
The same-caption controls outside the active form stayed untouched. Both
runs recorded zero blocked requests or archived non-read replies and no
external delivery.

The archive digests stayed identical across the matched runs.

- Captured frame `5ddd1a5556028eabc8a0c73cf57b65c88bb66faca2956732fd5a5cff4e3d1fec`
- Nested frame `951e0177dfa79642fce700c6d9d2578266694fcf0ef575745a3dafa1793a047f`

The baseline and passing receipts are under
`target/recorded-frame-transitions-7654f823/`.

An additional fixture replaced the iframe element with a new owner that
loaded the expected next URL. The native frame ID changed. The driver
stopped at `document_changed` before entering the next field. Its replay
closed with zero blocked requests.

## Attachment review

The nested fixture used two separate document pages to attach a résumé and
cover letter. At final review, the browser checked both browser-local links
inside the newly bound document and verified the original PDF sizes and
SHA-256 digests. Neither original file input persisted.

Removing the first transition proof withheld the résumé and preserved the
cover letter verification. Changing one byte under the same résumé filename
and size produced a difference. Replacing its link with a server path left
that attachment unverified and made no request to the path. The cover letter
remained verified in each negative control. The replay closed with zero
blocked requests. Its receipt is under
`target/recorded-frame-transitions-7654f823/attachment-nested/`.

## Local model rehearsal

The unchanged nested archive passed through the app with Qwen 3.8 27B.
The model verified both entries and both final review rows. Each navigation
decision used `xhigh` at 16,384 context tokens, returned separate thinking
and completed naturally. All eleven image calls completed naturally as
well. The replay performed no external delivery.

The owned run took 256.721 seconds, sampled a minimum of 18,120,601,600
available RAM bytes and reached 14,465,462,272 bytes of peak job commit.
The model process exited and its private listener closed. The result and
image receipts are under `target/private-rehearsal-qualification-p8tr2683/`.

The unchanged-document nested rehearsal and the top-level attachment
regression passed. The Windows workspace passed 1,494 tests with 635 opt-in
cases ignored. Warnings-denied Clippy and the debug build passed.

The closing host audit found no matching processes, isolated profiles,
resident models or background registrations. None of the 36 new Windows
firewall records matched the browser or model executables.

These rehearsals verify stable frame owners in the measured same-origin
archives. Cross-origin steps, changes in the surrounding frame census and
held-out workflows remain to be qualified.

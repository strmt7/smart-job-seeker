# Review pages with labelled outputs and action columns

The saved-form driver now reads displayed answers from explicitly labelled
`output` elements. It checks that the label is visible and belongs to the
same section. A native label and an accessible label reference must agree
when both exist. [HTML output element](https://html.spec.whatwg.org/multipage/form-elements.html#the-output-element)

For a table with extra cells, the driver follows the row and column header
references. A row needs one visible cell bound to its row heading. A cell
bound solely to other column headers stays outside that answer. Duplicate,
unresolved or conflicting references leave the review incomplete. The local
model still reads the rendered page independently.
[W3C table header associations](https://www.w3.org/WAI/WCAG22/Techniques/html/H43.html)

## Matched browser rehearsal

The fictional form attached two PDFs on separate pages. Its final review
rendered the résumé in a labelled output and the cover letter in a table
with a separate action column. The previous driver returned unavailable
for the résumé. The baseline assertion stopped before grading the cover
letter.

On the same archive, the driver read both answers and verified both sizes
and SHA-256 digests from their browser-local links. Adding an agreeing
accessible label kept the check valid, including when the native label
association was then removed. A duplicate label ID, two accessible label
references and two cells bound to the same row each prevented verification.

The existing file controls also passed. Removing the first navigation proof
left the résumé unverified. Changing its bytes under the same name and
size produced a difference. Replacing its link with a server path left it
unverified without requesting the path. The cover letter remained verified
in each case. The replay closed with zero blocked requests and no external
delivery.

The unchanged manifest digest is
`5c4bba7728391f4ebc58e362a25b82e4e32b5e8ac3d03f4aa362ce0980284498`.
The native fixture, original failure, passing receipts and public reference
captures are under `target/labelled-review-f6fec8c3/`.

## Visual phase and exact readback

The first app rehearsal with the new native inspector reached review.
Qwen copied both filenames correctly and returned `other_screen` for the
phase. The app withheld both attachment checks. The result is retained
under `target/private-rehearsal-qualification-257j9g0_/`.

The overview prompt now distinguishes an edit link from an answer that
can be edited directly on the displayed page. It uses the review title
and visible answers to establish the phase. Explicit intermediate steps
or already-delivered status prevent final review credit. The phase,
native rows, image text and PDF proof all still have to agree.
[GOV.UK check answers pattern](https://design-system.service.gov.uk/patterns/check-answers/)

The paired check used the same model, inference options and two frozen
screenshots. The review screenshot was byte-bound to the original
production vision request. Both prompts transcribed its two filenames.
The previous prompt returned `other_screen` again, and the revised prompt
returned `final_review`. Both returned `other_screen` on the editable upload
page. All four native requests ended normally. Receipts are under
`target/labelled-review-f6fec8c3/phase-probe/`.

The revised app then passed the unchanged full journey. It matched both
filenames at final review and verified both PDF digests through the
browser-local links. There were zero extra native or visual rows. Native
revalidation passed, and the replay recorded zero blocked requests and no
external delivery.

All eleven image calls ended naturally, including four deliberate calls
with separate `xhigh` thinking. The full run took 157.163 seconds and sampled
a minimum of 17,717,145,600 bytes of available RAM. Its peak job commit was
14,460,092,416 bytes. The owned model process exited and its private port
had no listener. The report is under
`target/private-rehearsal-qualification-vd2z8fgf/`.

The description-list attachment regression passed. The Windows workspace
passed 1,494 tests with 636 opt-in cases ignored. JavaScript syntax checks,
warnings-denied Clippy and the debug build passed. The closing host audit
found no matching processes, browser profiles, resident models or
background registrations. None of the 20 new Windows firewall records
matched the browser or model executables.

The fixtures cover two labelled representations and one editable screen.
Broader provider layouts and held-out whole workflows remain to be measured.

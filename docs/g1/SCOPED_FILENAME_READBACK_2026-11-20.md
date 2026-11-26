# Scoped filename readback at maximum reasoning effort

20 November 2026 · [Form evaluation](../FORM_EVALUATION.md) · [Release execution plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

The previous profile verified all three entered values and both final PDF
digests in the fictional materials-first museum journey. Replaying the same
archive, model weights, profile and answer key at maximum effort verified
the résumé. Qwen copied the cover-letter filename correctly in the viewport
and the associated detail. In the detail it added an unsupported heading
from the clipped page-title area. The scope check withheld the field and
stopped the rehearsal before applicant details.
[Original journey qualification](INDEPENDENT_JOURNEY_SCORING_2026-11-20.md)

The revised detail request supplies native rectangles for the chooser and its
fieldset captions. It asks for a separate transcription of the captions,
field label and filename. This follows the distinction between a form group's
caption and surrounding page text. The browser verifies identical geometry
on both sides of the screenshot. Native identity, file bytes, scoped label
and the visual filename still have to agree. The detail request contains
pixels and coordinates, with the expected text held by the verifier.
[HTML form groups](https://html.spec.whatwg.org/dev/form-elements.html#the-fieldset-element) · [OmniParser research](https://www.microsoft.com/en-us/research/articles/omniparser-for-pure-vision-based-gui-agent/)

The maximum-effort miss is retained under
`target/private-rehearsal-qualification-qwy1rvfa/`. It verified one of three
eligible controls and left the correctly named cover letter visually
unverified. Its native result SHA-256 is
`96d45f6a76a769fe6b550a0c9798056bf5e491b137559df2cdd11021a901baa0`.
All eight image calls used `xhigh` and reached a natural stop. The run closed
its private runtime after 386.478 seconds, with a minimum sampled
19,371,302,912 bytes of available host RAM.

## Frozen image comparison

The first structured readback reported the correct label and filename without
the actual group heading. The whole rehearsal again verified one of three
controls. Its result is retained under
`target/private-rehearsal-qualification-8e_ekgdx/`
with native report SHA-256
`4d21dab2d15a38dd525716b08e41da3cc6de8e62927f4a81e21f3e9728df3041`.
Both attempts captured byte-identical before and after images of the affected
chooser. The after image has SHA-256
`0691b14748c6aba1c3c729e2484d3a1e55f9a09f366820fa84632be03237abeb`.

Two prompts were compared on that same screenshot and on the earlier detail
with the targeted chooser empty and a neighboring filename visible. Both
used `xhigh`, the same model, images, coordinates, output schema and
deterministic sampling. Describing the group boundary after the label
instruction still missed the required scope on the selected control.
Explicitly asking the model to read the legend first returned the correct
group, field and filename. Both prompts withheld an answer for the empty
chooser. Four requests ran to a natural stop. The preserved comparison and
runtime receipts are under `target/max-effort-8aec857c/file-probe-r2/`.

The museum layout is a development case for these changes. The new corpus
revision preserves its expected answers and changes its partition and tuning
flag. The original frozen manifest and incomplete rehearsals remain
available.

## Native caption geometry

The legend-first prompt still omitted the résumé's scope when used for the
whole journey. The app stopped at the first file despite a correct native
filename. The failed run is retained under
`target/private-rehearsal-qualification-bsf398oe/` with native report SHA-256
`60dea2a725a0210760ca3b38d8aaf84e0c538f3991e7892c6dbefb6263c0ea5a`.

The browser now returns the rendered fieldset caption regions in the
existing associated detail capture. Captions that also serve as the
chooser's label retain the original readback path. With distinct,
native-associated captions, the model copies directly from their coordinates
and must return every observed heading in order. Extra or missing captions
withhold verification.

The headless native matrix accepted eight detail captures and refused seven
hidden, clipped or unsupported variants. It verified one separate caption,
two ordered nested captions, and the caption-as-label case. All 15 sessions
closed. The wide-label fixture measured the oversized native element and
verified the supported text-range capture inside the existing limit.
The private results are under `target/max-effort-8aec857c/caption-capture-r3/`.

## Whole attachment journey

With the caption regions, the same saved application verified the résumé,
cover letter and email, then reached the declared review. Both file entries
retained one caption region and a verified filename. The independent grader
matched all three final rows and both PDF SHA-256 digests from browser-local
review links. Native revalidation passed, with zero unexpected rows and zero
false-ready outcomes.

All 15 recorded image calls requested `xhigh`, returned separate reasoning
and reached a natural stop. The runtime closed after 430.371 seconds. The
owned job's peak commit was 14,457,311,232 bytes, with a minimum sampled
21,441,122,304 bytes of available physical RAM. The native result is under
`target/private-rehearsal-qualification-aluiw5of/` with SHA-256
`8828bed8987367b2812bc2e9eabba3da2c4649a1934e16b35b019a7f4b4fa3ff`.
This result covers one development layout with fieldset captions and two
native upload controls. Attachment workflows with other presentations need
separate qualification.

## Saved candidate binding

The delayed-city form uses a contact projection and two checked employment
records. Its schema 6 answer key freezes the archive, both ordered sections,
four supported answers, one withheld control, and the exact saved candidate
snapshot. The parent keeps the answer key outside the rehearsing actor. The
actor receives the checked history and snapshot digest. The grader checks
the retained candidate bytes separately after execution.

A deliberate mismatch changed the candidate's contact projection while
keeping the expected snapshot and archive unchanged. The compiled Windows
actor refused it during staging, before browser or model admission. The
negative run is retained under
`target/private-rehearsal-qualification-j792sye0/`.

The `xhigh` replay staged the exact frozen candidate, entered the country
and observed one conditional reinspection after the delayed catalog. It
verified one of four eligible answers. The focused city inspection produced
an observation but its final runtime or identity check stopped entry.
Sampled free RAM fell to 6,960,287,744 bytes. The original receipt lacks the
guard's exact reason, so resource pressure is an observation and the cause
of that stop remains unconfirmed. The runtime closed after 508.909 seconds.
The report is under `target/private-rehearsal-qualification-9r6_amqs/`, with
SHA-256
`c82f9b4f65bbf1f7e3973ec0c9c04f52a4ff23654b23c5b9d99cbf04d38b8c65`.
The typed candidate binding succeeded. The declared final review remains
unqualified.

The visual review now retains the bounded stop reason and propagates it to
the field's review record. The existing tests exercise both a failed first
observation and a stopped associated-detail check. Requalify the delayed
journey on an idle host with the new diagnostics.

The Windows workspace passed 1,501 tests with 642 opt-in cases excluded.
Warnings-denied Clippy, the Windows debug build, formatting, JavaScript
syntax and 37 focused Python checks passed. The successful attachment run
precedes the two Rust source changes that retain and display stop reasons.

The closing host audit found zero matching processes, resident models,
services, tasks, startup entries, rehearsal profiles or AppContainer
mappings. It recorded 28,590,510,080 bytes of available RAM. The Windows
firewall log recorded 42 temporary rule creations and 42 removals, with
four prompt events from an unrelated service and zero matching the browser
or model runtimes.

## Repeated labels on a saved form, 26 November 2026

A new fictional fixture used two required `Upload PDF` controls in separate
sections and an optional third control with the same label. The independent
key also required a clipped email and a same-document final review. The
compiled replay entered the correct résumé and cover-letter bytes and left
the optional license empty. Visual review verified the résumé, then withheld
the cover letter. The grade was one of three eligible controls verified and
no final review or delivery. The archived run used nine native `xhigh`
completions, took 1,104.232 seconds and closed its owned model and browser.

The overview reported `Cover letter` as `unchecked` and `Upload PDF` as
`cover-letter.pdf`. The latter did not name a section. An unrelated widget
state under the caption had therefore become a supposed filename conflict.
The comparison now treats the standalone caption as filename evidence only
when it reports a PDF filename. The ambiguous overview still requires an
independent, same-control detail. A wrong scoped filename or a conflicting
PDF under the caption still withholds verification.

The focused test replays the original overview and checks correct and wrong
same-control details. The Windows app passed 48 tests with four opt-in
checks excluded. Warnings-denied Clippy passed.

| Private result | SHA-256 |
| --- | --- |
| Frozen fixture manifest | `4874fa6d52acf5db4a3c567c50553ef567206c0d07cbcdb7a279da5451f150b2` |
| Independent key | `62ccfc66c8c7449cde059e34ba20051542ef9fc38e4d441e1f9f9ac0738b856a` |
| Compiled terminal result | `2200fcc715c75d784cd2da1fadacca10583100adf3981a928ad27e9c3f29d56c` |
| Cover-letter detail image | `735ddf7c4c9ad3ff4c44a8927c5d5e3a42b900f65a317a772424ac54c91aca1a` |

Private originals are in `target/repeated-uploads-holdout-oukhi031/` and
`target/preparation-ui-_gsdxoad/`. The reported run used parent `2877db80`.

The rerun on `c918bd72` verified both exact PDFs in their respective upload
controls. It left the optional license empty and reached the contact section.
The native email value also matched. The visual model misread a clipped glyph
in the ending viewport and the workflow stopped before final review. The
independent grader recorded two of three answerable fields verified, one
unverified entry, zero incorrect entries and zero unknown entries. The
runtime completed 17 native `xhigh` requests and exited. The compiled UI
stage took 1,697.774 seconds, with 13,591,130,112 bytes minimum observed free
RAM and zero external delivery. This is a regression run on the original
frozen inputs.

| Rerun evidence | SHA-256 |
| --- | --- |
| Qualification receipt | `d7e1004e5bfd94e76bef6b31e44b622a16b443bb12e6fcdf1394040b217819fd` |
| Terminal result | `01273f27c8b1ea1ed0fc778e37349925e6ecddf175310232904f4998a25a4a3a` |
| Start viewport | `f8ea95247ad5d26d9d7bf31de059fdec192d0c1d756fb0817c341e607368785c` |
| End viewport | `590e1897831c2e5458e9ede3acef51799331b078b46e3c96c1130ff6620736b9` |

Private originals are in `target/preparation-ui-nf2o0t6v/`.

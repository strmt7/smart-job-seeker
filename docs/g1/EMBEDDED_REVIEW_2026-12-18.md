# Embedded application review

On 18 December 2026 a Windows rehearsal used Smart Jobseeker’s native
browser and application routes with a fictional, script-free inline frame.
The test ran with zero AppContainer capabilities, no loopback exemption,
no model and no delivery operation. The link pointed to a fictional role.
The check stopped before opening it.

## Replacement and readback

The first test set the iframe’s outer HTML to the same markup and assumed
a new frame. The first name survived and visual focus reported the same
form. That run did not demonstrate replacement. The revised test cloned
the node, confirmed that its predecessor was detached, waited for the
new document and checked the native field selectors. It tested the same
operation on an unrelated sidebar.

| Case | Expected and observed result |
|---|---|
| Original frame | The final navigation check passed. The reviewed first name was entered, the second field stayed empty and a fresh focus capture verified one value. A replacement after entry blocked a second focus request for the old field. |
| Sidebar replaced | Both field identities remained unchanged. The final navigation check passed and one reviewed value was entered. |
| Frame replaced during capture | The URL, application link, field labels, types and rendered image matched the original. Both native selectors changed. The navigation check stopped and two fill requests failed before an attempt was created. Both fields stayed blank. |

All three before and after screenshot pairs were byte-identical.
The browser observed zero non-read requests. These checks cover one
same-origin inline frame. They do not measure employer completion rates,
cross-origin frame handling or the quality of a model transcription.

## Shadow DOM

A separate page placed a city field and its instructions inside an open
shadow root. The browser now uses the owning document to walk text while
resolving instruction references inside the root. A stable inspection
preserved the review. Switching from current to preferred location changed
the review binding despite an identical field schema. The city stayed blank.
The existing manual review rules for shadow content remain in effect.

## Evidence

The private results file has SHA-256
`fdbac57c36ccb1e1c57f4226ddb53e032a44622d08a600a55314b3ad7041613d`.
All six PNGs have SHA-256
`4a0ab87c93f7f9c4552221e2a142e8e04d30675925afdb5eeca3d2de01a2345b`.
The employment wizard regression also passed with the shared fixture setup.

## Identical schema with a different form owner

On 18 December the extended fixture moved both original inputs into a
clone of their enclosing form. It verified that the old form detached,
the new form owned both nodes and the markup stayed identical. The first
run accepted the navigation check despite the replacement. It stopped
at that assertion before navigating or trying to fill the changed form.

The browser now reads the native form association during control inspection.
It maps the form position in that DOM root to a browser backend node ID.
The review compares each available control and its owner together. This
also applies when new fields appear or a hidden field is reinspected.
The temporary IDs stay out of the model input and portable schema.

On rerun, both replacement cases refused navigation and two consecutive
fill requests each. All four fields across the two cases stayed blank.
The unchanged and sidebar cases each filled only the requested first name.
The form-only case retained byte-identical serialized schema. All eight
screenshots matched the earlier PNG digest. The results SHA-256 was
`2415f2e0168f00294a4584bdb63e27ddb6f340a17447a2813afe7ac576499a0c`.
The browser observed zero non-read requests.

The seven employment wizard cases reproduced the [prior result digest](LIVE_CAREER_REDRAW_2026-12-18.md).

A unit test covered a shifted form position, detachment, invalid owner IDs
and a nested frame. This evidence covers replacement between observations.
It does not establish atomicity during a DOM read, changes to attributes
on the same node or coverage across origins.

## Separate-origin frame classification

The Windows replay served an employer page and an application subdomain
from two local responses. Each browser had zero AppContainer capabilities
and no loopback exemption. Each screenshot showed the parent first-name
input above the expected embedded content.

The first run recognized the native question but reported only the generic
frame warning for a visible custom combobox. The shared DOM scan now checks
standard controls, editable regions and ARIA question roles in one pass.
A nested frame by itself does not count as a detected question.

| Embedded content | Specific form warning | Manual review | Fields exposed to parent |
| --- | --- | --- | --- |
| City input | Yes | Yes | 1 |
| Opening hours | No | Yes | 1 |
| City combobox | Yes | Yes | 1 |

All three parent fields remained empty. The browser recorded zero non-read
requests. The SHA-256 of the private results was
`aa641c4e914149cd4fa5f96b97e12c37909b00f66753dc31b30612fb601c27ef`.
This tests different origins on the same site. It does not demonstrate
separate renderer processes, cross-origin entry or completion. Even a
passive panel still incurs a review obligation without a complete frame
inspection.

## Changes during inspection

The offline fixture replaced a form after the browser read its fields,
before the application published the observation. The inputs, DOM selectors
and serialized schema stayed identical. The driver discarded that scan
and retried through the existing bounded read path. The refreshed result
contained the inspection warning, the previous review no longer matched
and both inputs remained empty. An unrelated sidebar replacement at the
same point preserved the original result and review. Neither case
generated a non-read request.

The driver compares ordered native nodes, tree and form ancestry, and
selected binding attributes. It uses the closing frame snapshot when
available and adds a closing DOM read on ordinary forms. The browser
response now transfers ownership of the DOM tree without cloning it.
The comparison excludes field values, classes and styles. Separate
readback and visual checks still apply.

The extended results SHA-256 was
`779d1f6e4741f25c5acf37ca9c254d72b5eef9590452d3610b93a529637c1974`.
This check cannot detect every transient change between observations,
edits to a text node in place, or changes after the final snapshot.
The extra read on large application pages still needs timing measurements.

## Recorded cross-site entry

On 18 December the extended origin run served a fictional parent and
a child on a different site through isolated response replay. The browser
found one distinct child target and no uninspected targets. Both pages
used the label First name and selector `#first`. The rehearsal selected
the child by its recorded identity and verified its URL and origin. It
refused the unscoped parent selector, entered Avery using the progressive
recorded field path and read the value back. After leaving the child,
the driver rejected the child selector and confirmed that the parent
field was empty. Both saved images showed the expected values. There
were zero observed non-read requests.

The four-case results SHA-256 was
`c90cbc510f9b9a7cce89ec9bcdf6cbac3fe0505b010167059d16520b59f4ba8d`.
The other three cases still required manual review. This run used a
fixed fictional answer and a label assertion. It demonstrates browser
entry and readback on a recorded target. Model planning, independent
model vision and live employer entry remain unverified here.

The saved preview now lists frame origins, distinguishes multiple
embedded forms and links to the stopped view. The automated UI tests
exercise local view selection only. No button in this flow navigates
to the employer.

## Model-directed entry across sites

The two offline contact layouts repeated all four controls in a separate
HTTPS child and its parent. The browser entered the child under a fresh
identity. Strata Qwen4 35B A3B used HIP, xhigh reasoning, a 32,768-token
context and CPU vision. Neither image prompt supplied the answer key.

| Layout | Correct native entries | Blind overview | After close-ups | Complete |
| --- | --- | --- | --- | --- |
| Sections | 2/2 | 2/2 | 2/2 without retry | Yes |
| Regions | 2/2 | 0/2 | 2/2 | No |

Across both runs all four reference controls and eight parent controls
remained empty. Both final screenshots matched their earlier capture
byte for byte. Neither run observed a non-read request. Both browsers
closed. No live employer interaction or delivery was tested.

The regions overview read Candidate as Candide. The wrong email test
returned `unobserved` where `differs_from_transcription` was required.
Both individual crops rejected wrong answers. Rechecking headings,
increasing render resolution and separately extracting headings still
lost letters. Those experimental changes were reverted. Test independent
heading crops on unseen layouts before considering wider use. Keep
ambiguous labels unresolved.

Earlier sections captures differed by one intensity level at eight
rounded-corner pixels. Full-tile rendering with one raster thread kept
these two captures stable. This small sample cannot establish stability
across browser versions. Exact image comparison remains required.

Native results SHA-256 in table order

- `b0d08df285e997a883971bc687992c4d02560ffaf7645a4de3814b98eab19b6d`
- `b7116d1b4a169179f0fa6dc79139faa7ab5b44aed2f8e4a0ded046d6345b2b64`

## In-place question changes during inspection

The offline fixture changed First name to Preferred name by editing a
text node after the field reads. Both input elements, the label element
and its association stayed in place. The original scan missed the change.
Comparing prompts caught the edit, but the prior review still appeared
current after retry because the browser identities had survived.

The browser now discards the previous binding and pending extension
when the closing structure differs. A retry supplies a fresh observation.
The final run reported the new label and the inspection warning, retired
the old review and verified both original selectors were still blank.
The unrelated sidebar case preserved review. The browser observed zero
non-read requests during the question edit.

The nine-phase results SHA-256 was
`f913ef27385e7a4537e54dca2f2581ff2891bc14e606724e000a2fc4889610e4`.
All eight images in the four existing replacement pairs were identical.
The question edit itself was checked through the native schema and field
readback. This is a scan consistency check. It does not establish that
every visual instruction is reflected in the DOM or that a page cannot
change again after inspection.

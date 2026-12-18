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

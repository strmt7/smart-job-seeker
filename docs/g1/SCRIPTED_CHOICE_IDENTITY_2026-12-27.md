# Scripted dropdown identity | 27 December 2026

The [native dropdown checks](NATIVE_CHOICE_AVAILABILITY_2026-12-27.md)
apply to HTML select elements. A scripted control can instead display a
button, mount a separate list and store an answer in a hidden input.

## Reproduction and change

An isolated Windows Chromium replay used the fictional office form in
`crates/waypoint_browser/tests/fixtures/form-detached-office-choices.html`.
On `d43f08bb` with the expanded test alone, the form still offered the
question when two different offices shared a code. The regression failed
on the duplicate-code assertion. This demonstrated an ambiguous catalog.
It did not demonstrate a wrong submission.

The recorded select-only reader now requires a single explicit owner for
the popup, including button triggers. The reader and the last check before
an option press use the same mounted catalog. The catalog pairs each
visible name with its exact code and refuses repeated names or codes. A
hidden, inert or disabled option remains unavailable. A closed popup can
hide its contents without disabling the whole catalog.

These are conservative automation decisions. The
[W3C combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/)
describes the popup relationship. It allows pages that expose the
relationship only while open. Smart Jobseeker needs evidence before
opening a control in an offline rehearsal. Some legitimate widgets with
multiple controllers or ambiguous codes will require review. The
[W3C discussion of control references](https://github.com/w3c/aria/issues/716)
and [React Spectrum listbox discussion](https://github.com/adobe/react-spectrum/issues/5837)
informed the test cases. The checks apply to recorded select-only controls.
Editable autocomplete, recycled options in virtual lists and changing
frame ownership need separate evidence.

## Isolated controls

The revised rejection test passed ten variants. The initial ambiguous
controls included repeated labels, repeated codes, shared popup references
and a nested button. Other controls changed a sibling's code on open or
hover, hid the requested option or replaced the requested value. The
test observed the changed sibling in both timing cases. It recorded zero
option mouse presses across all attempted refusals. The archived replay
reported no external delivery.

Six additional isolated tests passed. They covered two valid detached
menus, exact hidden-input readback after unmounting, a late catalog, a
missing response and navigation after a custom choice revealed another
question. The browser library's ordinary run passed 181 tests and skipped
91 opt-in checks. The seven isolated tests were selected from those 91,
leaving 84 outside this focused run. Workspace Clippy passed. These were
browser checks without model inference.

The nine guarded stages ran sequentially, removed their scratch folders
and recorded a peak Windows job commit of 2,408,984,576 bytes. The private
receipt SHA-256 was
`ccaf6bae8e64bc92f771244d8913a5a7239767b4755894d7e70345808dece35f`.
The SHA-256 of its sorted compact source map was
`6640f2b379cdddb12d5575be3ef1003ce8bbb75d1c21ebc1fa073fc881345a55`.

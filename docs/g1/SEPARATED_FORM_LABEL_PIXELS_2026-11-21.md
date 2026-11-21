# Separated form label pixels, 2026-11-21

The saved catalog rehearsal identified the country dropdown in its overview.
During the mandatory detail check, Qwen copied `Country of residence` into
both the field label and the section path. The saved detail still showed
`Residential details` and the native heading bounds included its pixels. The
required comparison stopped entry. The original image and raw read remain in
the [earlier qualification](HELD_OUT_REMOUNT_AND_APPLICATION_JOURNEYS_2026-11-21.md).

## Capture and review

The browser can now record rendered text bounds for the printed field label
alongside the existing caption and widget bounds. The geometry is checked
before and after one PNG capture. Explicit fieldset legends have a native
relationship to their controls, including controls with a separate label.
[W3C fieldset and legend technique](https://www.w3.org/WAI/WCAG22/Techniques/html/H71)

When the caption, label and widget occupy distinct pixels, the app copies
those regions into one bounded PNG with neutral gaps. The crops are ordered by
the native section path, followed by the label and widget. The app retains
both the browser image and the exact input sent to the model. If the geometry
overlaps or a separate label cannot be bounded, the existing spatial detail
check applies.

Qwen reads the separated view in the existing mandatory detail request. It
receives no expected heading, label, control type or answer. The app checks
captions individually against the native section path before accepting the
label and type. Existing overview, entry, readback and final review checks
still apply. Image processing is bounded by the vision request budget and a
separate decoded pixel budget.

## Matched replay

The same saved catalog case reached its declared final review with all three
answerable entries verified and its optional question left blank. The browser
PNG for the country dropdown was byte-identical to the image in the original
misread. Qwen returned `Residential details` as the caption, `Country of
residence` as the label and `select` as the widget. All three editable targets
passed the section-path check. An independent pixel comparison checked 232,106
copied pixels against their original source rectangles. The controller took
902.573 seconds under the original 1,200-second rehearsal deadline.

## New frozen layout

A second fictional form used two nested fieldsets and a label beside its
input. The expected field, section path, answer and final-review row were
frozen and checked independently before model inference. Qwen read both
captions in order, classified the input, and verified the one answer and its
final-review row in 355.949 seconds. The pixel check confirmed all 98,036
copied pixels. Both replays had zero incorrect, unexpected, unverified or
unbound entries and zero false-ready outcomes. They cover two specific
layouts and one newly frozen family.

The managed profile was Qwen 3.8 27B on Ollama 0.40.17, with 65,536 context
tokens, Q8 cache and `xhigh` reasoning. The validation used recorded fictional
forms and an isolated headless browser. The workspace passed 1,518 tests with
656 ignored. Formatting, warnings-denied Clippy, the Windows build, and the
license, ban and source checks passed.

The minimum available physical RAM across the two replays was 12.49 GiB. The
larger owned process tree peaked at 13.36 GiB of committed memory. A final
inventory found no matching processes, services, scheduled tasks, startup
registrations or shared resident models. Two new firewall events were tied
to an unrelated executable before model launch. Windows boot time stayed
the same. Both runs used saved pages with external research off and reached
review without delivering an application.

| Private evidence | SHA-256 |
| --- | --- |
| Original and repeated dropdown detail PNG | `1c09e4234e080d7ba021c48dd9df639d1b8457cb6c56de1933cdaca5fc26bc47` |
| Actual separated dropdown input | `4a2f4d7513e7cfb0fb782c9507a10b05479971cbba06d7d86c369bd9757e1cc7` |
| Matched case model result and grade | `ddbb24e338c6cec10dba2c17dbaaf9bb6e06685587f42b80914333907f48edad` |
| Matched case independent pixel check | `d5d3c6f9dacc94cb6d8a59a27be93d6a0d0f9ec6b892ec3049c6ad6265401f50` |
| New frozen layout and answer key | `a0156e6662f21762243e9471221949e9ede8ec6bd4099756913efcc3fc86fe61` |
| New layout native inventory | `af802fe3d45977815ba12f0cd78da9336724600359665932a0500dbb7efe170d` |
| New layout model result and grade | `779126492356253771c012b11e04721adf1cd0fec2e1a0e476267c337b43d4ec` |
| New layout independent pixel check | `09b6ba0f4e25d571493b90e1ad2f9d73d7e7326b96b551ffa288708a1cff43a9` |
| Windows workspace checks | `5422ced35b55d17a99865bc3027eb614b9b8d65f2739cd7f2a4610f09a789b10` |
| Final host snapshot | `4fa8aec060a2e407b7af426cdfb9b55cd7fa7a8cae8f3f6fa75c02069d1da1fd` |
| W3C fieldset and legend page extraction | `10cb98ae49d138513ec19c13fb00b657bf5fc43e285fb9e5859f19549b02f2fa` |

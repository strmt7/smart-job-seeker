# Rendered dropdown captions in saved applications

21 November 2026. A headless Chromium regression reproduced two dropdowns whose
native labels reported complete captions even though the page clipped their text.
One caption overflowed its padding box. An ancestor clip path obscured the other.

Caption inference now uses the rendered text fragments that supply the detail
image. It verifies the caption and control against their ancestor clips before
accepting the pair. Overflow checks use the clip's client rectangle. A scaled
or rotated clip needs a separate projection, so an unprojected clip leaves the
inferred caption unresolved. Explicit labels retain their existing precedence.
[CSSOM View geometry](https://www.w3.org/TR/cssom-view/#extensions-to-the-range-interface)
[CSS Overflow clipping](https://www.w3.org/TR/css-overflow-3/#overflow-properties)

## Qualification

The primary document test checked all ten dropdowns. Native inspection and the
focused screenshot agreed on the caption in the translated, scaled row. The two
clipped captions stayed unresolved, and the obscured required marker did not
change the control's requiredness. Explicit, stacked, wide and table-cell labels
retained their expected behavior.

The second isolated test opened a cross-origin archived frame. It used a
frame-bound selector for the dropdown that shared its ID with a parent control.
The detail image showed the full child caption and its dropdown. The clipped
child caption stayed unresolved and the driver declined an associated crop.

The rebuilt Windows app reopened the earlier Apply Digital copy offline. It
kept the same required location question, 23 first-view fields, three review
barriers and six blocked requests. Its screenshot digest matched the earlier
preview. Neither the fixtures nor this preview entered applicant data or sent
an application. Later steps and held-out local-model behavior remain open.

The Windows workspace passed 1,513 tests with 654 ignored. Both explicitly
selected browser tests, warnings-denied Clippy and the Windows build passed.
Available physical RAM stayed above 31 GiB during the employer preview. The
owned app job drained. The final audit found zero matching processes, resident
models or rehearsal profiles. Two firewall events followed the baseline. Both
came from an unrelated firewall process.

| Private receipt | SHA-256 |
| --- | --- |
| Native test before repair | `71e2460ec45c95e118b84bed0659d2d32d988a7cea6686d62ac35e0e616529e3` |
| Native tests after repair | `b1f6c4f518a2c07d909fbdc143d03fa0f929be778a4a15c8534000473663fd8b` |
| Transformed row screenshot | `343971e610c79b2e182a4fe653caff2d26ea85c93ee0e8784ed1d8a8deb6951e` |
| Embedded frame screenshot | `d28be5106e0838369eab992de07acbf3c8ef814aa07a6b18e2dd7144d78e1850` |
| Offline employer preview run | `f0f0baf206e34b8bede4982acbfa76317b53d6495433fe6e3e39c93a46d5fbb2` |
| CSSOM View extracted text | `9a4e703b0410847cb370b7f968047d017311ecdb95aa020483cecf4fb8ce2be6` |
| CSS Overflow extracted text | `f219da653bdae55ab8fa67c9e647f46eeb73a3f8e004feaf8673c0e9d0c8e65f` |

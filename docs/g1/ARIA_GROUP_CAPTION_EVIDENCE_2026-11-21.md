# Visible captions in ARIA groups, 2026-11-21

The browser could identify a field's named ARIA group while returning zero
caption regions for the same field in its native detail capture. An isolated
browser reproduced this on a file input under a group whose heading was
referenced from outside the group. The missing region kept that heading out of
the focused visual transcription.

## Capture behavior

The detail capture now resolves the visible text of `aria-labelledby` for
named groups. A list of references supplies one section caption. Nested
fieldsets and ARIA groups keep their outer-to-inner order. The app uses a
structured visual caption read when the captured caption count covers the
native section path. Incomplete caption geometry uses the full detail view
and its existing exact field comparison.

W3C documents `aria-labelledby` as a way to name a group of controls. The
accessible name can draw on hidden content. The capture needs rendered pixels
for a caption region, so a hidden reference or an attribute-only name does
not produce that evidence.
[W3C grouping technique](https://www.w3.org/WAI/WCAG22/Techniques/aria/ARIA17) · [W3C accessible name computation](https://www.w3.org/TR/accname-1.2/)

The browser matrix passed 21 cases. The new cases covered a reference outside
the group, a two-part reference inside a fieldset, an attribute-only name, a
shared caption and field label, a hidden caption, and duplicate IDs. The valid
groups produced one and two caption regions respectively. The hidden and
ambiguous references could not produce a detail crop, and names without
separate visible evidence did not produce caption regions. Every owned
browser closed. The initial failure remains in the native report.

## New frozen layout

The independently authored employment layout has three inputs labelled
`Employer`. Two groups explicitly request the latest and third-most-recent
completed roles. A third group named `Job 2` does not establish a date or a
rank. The independent answer key requires both explicitly specified employers
and leaves the optional third input blank. It also declares the two exact
answer rows on the following review page. The native inventory matched all
three logical controls and their section paths before model inference.

Qwen identified both expected roles in the first classification. It left
`Job 2` ambiguous in that classification and again on recheck. Both allowed
entries passed the independent answer audit. Each focused visual read matched
the two native captions in order. The second group combined text from two
referenced spans outside the group container. An independent comparison
matched 202,716 copied pixels to their original screenshot rectangles.

The 882.203-second run reached the declared final review with both answers
verified, the optional field blank and zero incorrect, unexpected, unverified
or unbound entries. There was no false-ready outcome. The model was the
managed Qwen 3.8 27B on Ollama 0.40.17 with 65,536 context tokens, Q8 cache and
advertised `xhigh` reasoning. The rehearsal used the app's 2,700-second
deadline. The minimum sampled available RAM was 13.54 GiB and the owned
process tree peaked at 13.33 GiB of committed memory. The host audit between
runs found no matching processes, persistent registrations or shared
resident models.

The Windows workspace passed 1,518 tests with 656 ignored. Formatting,
warnings-denied Clippy and the Windows build passed.

## Original four-field wizard

The same archived wizard and candidate inputs ran at the baseline's
2,700-second deadline. The first classification recognized both latest-role
questions and both questions about employment before that verified role. The
four answer audits returned `supported`. Each focused image matched the
native section path. The pixel comparison checked 346,032 copied pixels.

| Measure | Earlier run | Current run |
| --- | ---: | ---: |
| Correct first classifications | 2/4 | 4/4 |
| Classification rechecks | 1 | 0 |
| History model calls, including audits | 5 | 4 |
| Verified entries | 4/4 | 4/4 |
| Controller seconds | 1,551.153 | 1,444.252 |

Both runs reached the declared final review. The earlier short-deadline
failure remains in the [cross-page history report](VERIFIED_HISTORY_ACROSS_APPLICATION_PAGES_2026-11-21.md).
This pair measured one configuration and layout. A general latency gain still
needs evidence.

There were zero incorrect, unexpected, unverified or unbound entries, and no
false-ready outcome. Across the two current runs the lowest sampled available
RAM was 13.54 GiB. The larger owned process tree peaked at 13.40 GiB of
committed memory. Both replays ran headlessly using saved fictional pages and
ended at review without submitting an application. Windows boot time stayed
the same. The final audit found no matching processes, persistent registrations
or shared resident models. No new firewall event matched the tested runtime.

| Private evidence | SHA-256 |
| --- | --- |
| Native caption matrix before the change | `d264a63e054338a9be307344730448e94ad8f77699a2adc975430976f92d332f` |
| Native caption matrix after the change | `69221baf654601b385cafa234daf93a3855864779519ec1cf3496f413162309d` |
| Frozen layout and answer key | `0284c64caf01345dc8a290c42ee712e7b6ae88842e9a402a34d53fccb5cd2df7` |
| Independent native inventory | `8eb150dab89c2592f73851950e924b8fde2645a98a8d0a5087793557c020ced4` |
| Model run and independent grade | `4ff0ec7ac620034fbd9a1705e6c9bb043f0c1a8c7f7c60f3ad5b88bd2c10ab3a` |
| Independent pixel comparison | `ef2ffd790d79ebd9dc5a144a7cac220117dae07057b0a542157a92a150418f84` |
| Windows workspace checks | `fa67e75ec13ababe45e35c79ccfcf03249af9f6bc2c3304c6e2cdffa91e82aae` |
| Host inventory after holdout | `232c0137be73e834ec4ea9b54e2871af9587c7280ff0b6e2caa4ad87193c658d` |
| Earlier four-field wizard grade at the app deadline | `b5ac339b9a0c6dd52037fca4347c93f7867ee0d17a013d1ac340164948f5dfa6` |
| Current four-field wizard grade | `8fe24ffd1c94b0a67ef62377feb35dc906847659be5f9deee8bd426716e0b20f` |
| Current four-field wizard pixel comparison | `2f67c771124cdb5940edf568f867be0b093bad0eca71e935e5a95305fa869771` |
| Final host inventory | `428bfd1b0c9c28d1d9587dc031ca16d8a72a16576e4149e3792d30dc02e399e1` |
| W3C ARIA grouping page extraction | `96989bd8b8d478a63c503804a6f4d02ded0fc4b4621fd458a11b5e6468e350d6` |
| W3C accessible name page extraction | `4670d33df9eaa6400801efbff928c78e85b011b5a3bb41ea611d7735d7cc704e` |

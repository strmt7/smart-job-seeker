# Calendar month precision in saved employment forms

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The development replay from [Employment dates across saved forms](HELD_OUT_CAREER_DATE_REHEARSAL_2026-11-23.md)
ran on `d4b25241` with the same archive, candidate and answer key. The
shared rehearsal budget was raised from 40 to 60 minutes. The app moved from
one embedded form to the other and verified the previous-section reference.
The independent transition checker accepted the recorded source and destination bindings
and refused a receipt paired with a different embedded destination identity.

Qwen correctly chose the second completed role for all three fields on the
second page. It asked for a complete year-month on the month-only dropdown.
The saved year-month did not match any of the displayed choices, so the app
withheld the answer and stopped before review. The other four supported
answers were verified, and the unknown optional month stayed blank.

| Observation | Development replay |
| --- | ---: |
| Verified answers | 4 of 5 |
| Unknown fields entered | 0 of 1 |
| Verified final reviews | 0 of 1 |
| False-ready results | 0 |
| Verified native completions | 24 |
| Effective context and thinking effort | 65,536 tokens · `xhigh` |
| Elapsed time including startup and cleanup | 2,604.260 s |
| Minimum sampled available system RAM | 6.871 GiB |
| Peak Windows Job commit | 16.746 GiB |

The actor and model exited, and the shared runtime's observed state was
restored. The isolated replay recorded zero external deliveries, blocked
requests or cached non-read replies.

## Repair

The planner now recognizes a complete set of standalone calendar months from
the observed dropdown or radio labels. The set must resolve to twelve
distinct Gregorian months and include a named month. Numeric-only ranges,
duplicate options and combined year-month labels keep their existing
interpretation. For a recognized month-only control, the planner offers the
start-month and end-month components. If the classifier still selects a
complete year-month, the app can resolve the corresponding checked month
and retain the original classification in the answer record. The separate
semantic answer check still applies. A stored date with year precision
produces no month answer.

The targeted regression exercised a localized dropdown, a year-only checked
date, a numeric range, a genuine year-month list, and a changed option
inventory. The app history suite passed 65 tests with 10 ignored.

## Focused native replay

A separate one-field development fixture presented French month labels for the
second completed role. The local model selected the checked month component
directly, and the independent semantic check approved it. The browser
verified the displayed choice `juin` and the backing value `mo-06` after
entry. The result then passed native and visual review against the frozen
answer key. The unit regression exercises projection when the classifier
still selects a complete year-month.

| Observation | Focused development fixture |
| --- | ---: |
| Verified answers | 1 of 1 |
| Verified final reviews | 1 of 1 |
| False-ready results | 0 |
| Verified native completions | 10 |
| Effective context and thinking effort | 65,536 tokens · `xhigh` |
| Elapsed time including startup and cleanup | 551.675 s |
| Minimum sampled available system RAM | 6.930 GiB |
| Peak Windows Job commit | 16.708 GiB |

The full two-section application awaits a new run with the repair. The
retained scoring comparison also awaits sufficient headroom. Its measured
preflight is 27.24 GiB.

## Next independent layout

A separate fictional application starts with one completed role and creates
an earlier role's form in the same document when the user chooses to add it.
The frozen answer key binds five supported answers and one unknown optional
date, including a native month control. Isolated read-only inspections
confirmed all three controls in each editable layout and zero editable
controls on the saved review page. Each inspection retained a screenshot
and recorded zero omitted fields or walls. The post-add inspection renders
the authored state separately. This case has no dynamic-journey model result.

## Final checks

The Windows workspace passed 1,577 tests, with 673 ignored accounted for
separately. Warnings-denied Clippy passed. The closing audit recorded
25.82 GiB of free RAM and zero matching development processes, scheduled
tasks, startup entries, rehearsal profiles or resident comparison models.
No new firewall records matched the owned runtimes. CIM service enumeration
was unavailable, and the separate registry inspection found no matching
entries among the readable keys.

## Evidence

| Private receipt | SHA-256 |
| --- | --- |
| Longer rehearsal controller | `988e7c18a42d37ce43f661ebc325b4b140e09a345d5feecd571dbcfa0c1ed10e` |
| Longer rehearsal native report | `84bdc2a4ad7f9d4796d79effa1a25ad98b5f0a42ddb44c0de927a8d42e0407a6` |
| Verified embedded transition | `526f74245bb69810238d8d439bad04b1071fc019192f22fc38e6d4d54f7659e1` |
| Added-role archive and frozen answer key | `8775d39e3c96ae1eeebc497276c7ea91f1b94b171cb3bfe884e59e3080cc345f` · `e66f1f7ea1c5ddf42d194e16d7a1866a285e357f1a304ab353cfc4c8e20cd952` |
| Focused archive and frozen answer key | `f6d00d3852f3f1e73b43f99df2455a62d4721c34401614d014529d50b6a62c4e` · `5ff1047e7f98ab521fa99f11860d07334fc60cdf8b2cd2b6d1729767fd8b160c` |
| Focused controller and native report | `bbb2b6e9994619dc4a9d5e76efcca485c7f54bf0aee6085114c89b37b144cc67` · `4cd87310af5bbaf52d44d0dcdff9cd255678dcc39a2420247006ac08ecf0f82a` |
| Independent focused grade | `ec1798cfdb199ceb0440a7b6b4d27b8dc0e39e92df370590791ae077db528e1e` |
| Workspace tests and Clippy | `d4e3e5b296b01bb314bd327c20e3dab2e54a55d5b0ce86aae198b708b795f8f2` · `15b213ac09c238d63353d1e9df8d1afd93590f9a83f724a9930882da9e5198c0` |
| Closing host observations | `56b57444ce45e4be6b1b0b8de97595f5235df9733daff9630157b412fdf4f32a` · `4b40442d448a1ba9bbfe7e565315eb291e0745bad328e70827a1ac936415f006` |

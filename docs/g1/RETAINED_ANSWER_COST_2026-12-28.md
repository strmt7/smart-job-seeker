# Checking earlier answers during entry · 28 December 2026

The saved-form driver checks earlier answers before and after editing,
while typing, when a dropdown opens and before advancing to another
section. Eight call sites previously scanned the entire page once per
answer at the same checkpoint. They now use the same check as typing.
Read every value, inspect the current form once, then check every answer
against that inspection. Each new checkpoint starts over. The driver
still checks control ownership, document identity, native values,
required file grouping and browser activity. There is no cross-action cache.

An element with the same label and selector may be a replacement.
[Playwright describes how locators resolve again after a redraw](https://playwright.dev/docs/locators).
[Puppeteer's backend identity discussion](https://github.com/puppeteer/puppeteer/issues/9284)
and [its implementation](https://github.com/puppeteer/puppeteer/blob/main/packages/puppeteer-core/src/cdp/IsolatedWorld.ts)
illustrate the distinction between node identity and a JavaScript handle.
Here, a replacement requires another review even if the visible text agrees.

## What changed on a 130-field page

Each cell opened its own isolated Windows browser with the same fictional
page. Four earlier values, when present, occupied positions 0, 32, 65
and 98. Only the entry in position 129 was timed. After each entry,
the test separately rechecked all captures, read every populated input
and checked replay for delivery or blocked requests. Every cell passed.

| Earlier answers | Characters | Browser calls before | After | Before (s) | After (s) |
|---:|---:|---:|---:|---:|---:|
| 0 | 2 | 3,078 | 3,078 | 2.273 | 2.468 |
| 4 | 2 | 6,032 | 4,328 | 4.886 | 3.917 |
| 4 | 12 | 13,482 | 11,778 | 11.148 | 11.147 |
| 0 | 12 | 9,008 | 9,008 | 6.239 | 6.583 |

With four earlier answers the two checkpoints saved six page scans,
including 1,560 node resolutions. Total calls fell by 1,704 in each
case. The short and long inputs retained 10 and 40 key events
respectively. Call counts sum the instrumented methods. All methods
reported zero failures and timing reported zero omissions. These were
single passes on a shared host. The longer input showed no meaningful
wall-clock change. The two logs have SHA-256 prefixes
`598a979f821c81c4` and `f6614074e64d62b9`.

The mutation case changed the middle of three earlier answers before
entry. The next field received no focus. After restoring that value,
the fixture replaced the same middle control with a clone on the next
field's first input. Typing stopped after one character. Both untouched
controls still verified, and the replacement failed verification.

## Repeat on Windows

Use the existing private, verified headless browser directory under
`target` and the Python runtime used by the rehearsal worker. Run
one case at a time. Each invocation creates a separate configuration,
checks the selected test name and count, and records the source inventory,
engine, log digest, job observations and scratch cleanup under `target`.

```powershell
python -B tools/qualify_rehearsal.py --engine $engine --recorded-case retained-answers
python -B tools/qualify_rehearsal.py --engine $engine --recorded-case changed-answer
python -B tools/qualify_rehearsal.py --engine $engine --recorded-case nested-attachments
python -B tools/qualify_rehearsal.py --engine $engine --recorded-case parent-change
```

In the initial manual setup, the attachment test rejected a missing
pair of PDFs. An attempted setup also applied the engine inventory
check to the PDF directory. A later parent case rejected a stale
configuration digest. Those failures occurred before browser entry.
The attachment test passed with the two app sample PDFs. The named
runner creates two distinct fictional PDFs for that case alone.

All four named invocations passed with one expected test each and
scratch removed. In command order above, their log SHA-256 prefixes
were `c8181655b4913d5b`, `85139d6b955b454a`, `b856d7f556ef809a` and
`64d7327fc9e089b5`. The sorted source digest maps matched. The
matrix repeated the revised call counts exactly. In table order it
took 2.236, 3.737, 10.057 and 5.579 seconds per timed entry.

The default browser suite passed 182 tests with 99 opt-in cases excluded.
Ten distinct opt-in cases passed separately, including typing changes on
the current and previous views, altered selections, navigation intent,
conditional choices, nested attachment bytes, parent changes and a
replaced frame owner. Workspace Clippy passed. These checks cover saved
forms without inference. They do not measure autonomous completion,
model accuracy, full 130-answer entry or live employer interactions.

The existing application-level `--long-form-only` check passed separately
with one selected test. The launcher suite passed 18 tests, including
case isolation, attachment inventory and refusal of network controls.

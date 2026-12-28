# Rechecking answers on long forms · 28 December 2026

The browser finished the same five entries twice within the original
120-second session. Before the changes it ran out of time during the
second entry. Earlier answers still undergo fresh checks during typing.

## What ran

The Windows debug test `recorded_long_form_entry_preserves_prior_answers`
uses the native saved-page driver on a fictional 130-input form. It enters
seven characters at indices 0, 32, 65, 98 and 129. Each operation receives
all earlier captures. The final version checks every label, verifies each
capture again, independently reads the populated inputs and checks the
replay report. No model or employer service took part.

| Implementation | First answer | Browser calls for first answer | Outcome |
|---|---:|---:|---|
| Before changes | 76.404 s | 23,843 | Timeout on second |
| Adaptive pipe polling | 37.139 s | 23,843 | Timeout on third |
| Grouped visibility and labels | 10.805 s | 6,043 | Passed in 83.69 s |
| Overlapping native lookups | 4.517 s | 6,043 | Passed in 42.06 s |
| Same build repeated | 4.494 s | 6,043 | Passed in 41.47 s |

First-answer timing excludes setup. Passing totals include browser startup,
final checks and shutdown, excluding compilation. The five individual
entries on the last run took 4.494, 5.634, 6.439, 7.788 and 8.684 seconds.
Calls rose to 9,757 on the fifth. The machine was shared. These are
development observations, with no controlled estimate of host noise.
Five entries on a long page do not establish the cost of filling 130 answers.

## Why it changed

The worker slept after transferring data. It now checks immediately for
a reply during a command burst and backs off on empty reads. Browser
events alone cannot extend that burst. See the [Python timing contract](https://docs.python.org/3/library/time.html#time.sleep)
and [Windows scheduling notes](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-sleep).

Every native control still resolves by browser ID. Passive reads share a
single function call and object group for up to 32 nodes at a time.
The driver checks document membership and result count, validates each
label against its control and releases the group even after partial
failure. A group never persists across edits. Custom choice inventory
that may interact with the form retains individual visibility checks.
See Chrome's [node resolution](https://chromedevtools.github.io/devtools-protocol/tot/DOM/#method-resolveNode)
and [function arguments](https://chromedevtools.github.io/devtools-protocol/tot/Runtime/#method-callFunctionOn).

Only the owned replay pipe can overlap lookups. Each reply must match
the current session and an outstanding request ID exactly once. Interleaved
events use the ordinary retention and request accounting path. Failure
marks interception evidence incomplete. Individual response latencies
overlap, so adding the per-method microseconds overstates wall time.
Compare [Puppeteer session routing](https://github.com/puppeteer/puppeteer/blob/main/packages/puppeteer-core/src/cdp/CdpSession.ts)
and [chromedp target handling](https://github.com/chromedp/chromedp/blob/master/target.go).

## Evidence and limits

Both passing final runs used the same selected source and engine inventories
on the checkout based on `fc76cccd`. SHA-256 prefixes of the sorted private
JSON maps were `5cd33e3e23d99ff8` and `e0f584b878665e77` respectively.
The five entry logs in table order have SHA-256 prefixes `b15ef60d38ca`,
`bbfcbff9cfbc`, `948fa1e3a293`, `25a5bd75b847` and `27e483a80c69`.
The first two exhausted sessions could not confirm cleanup inside the
browser driver. The outer Windows jobs ended and their scratch was removed.

The browser library passed 182 tests with 97 opt-in cases excluded.
Separate native runs covered the long form, reassigned and hidden labels,
duplicate captions, boxless text, typing interruptions on this and an
earlier page, selects, closed dialogs and repeated owner shutdown.
The custom choice and conditional reveal, nested navigation and replaced
frame owner tests also passed. There were ten distinct opt-in tests in all.
The first replaced-owner invocation reused the nested test's destination
and stopped before launch. The rerun used a new configuration directory.
Keep a separate configuration directory for each document journey since
both its snapshot and report require a new destination.
The portable worker and replay suites passed 108 tests. Workspace Clippy passed.

The [compiled preview check](FIELD_INSPECTION_STOP_2026-12-28.md) covers
stopping during the reported inspection phase and reopening the same copy.
The [matched entry experiment](RETAINED_ANSWER_COST_2026-12-28.md)
varied answer length and retained answer count independently.
Next, include cancellation inside an outstanding browser request
and a captured frame replacement. Keep the matched refusal
cases and verify the compiled Muse journey separately. A page may still
change between reads. No result here establishes prevention of external
writes on a live employer page.

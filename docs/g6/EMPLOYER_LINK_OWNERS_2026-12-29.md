# Checking a link against the saved employer · 29 December 2026

## What changed

Two employers can advertise the same title in the same city. The read-only
application check now brings the saved employer into the comparison. It
retains the document's anchor occurrences, their nearest semantic entry and
the native identity of each piece of evidence. A same-city tie needs evidence
for every employer involved. If a company is missing, hidden or repeated,
the check leaves the choice for review. A new document invalidates the old
observation even when its visible text and destinations look identical.

The [JobPosting vocabulary](https://schema.org/JobPosting) and
[HTML microdata rules](https://html.spec.whatwg.org/multipage/microdata.html)
help identify titles, locations and employers. This reader supports a subset
of inline properties. It also checks adjacent plain values in either order,
without inferring a competitor's name from an arbitrary paragraph. Consistent
with [Google's guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting),
visible content matters. [innerText](https://developer.mozilla.org/en-US/docs/Web/API/HTMLElement/innerText)
can include raw text for unrendered elements. We check geometry,
[visibility](https://developer.mozilla.org/en-US/docs/Web/API/Element/checkVisibility)
and text-bearing descendants before comparing a label with the native read.
[Playwright's text matching discussion](https://github.com/microsoft/playwright/issues/17625)
illustrates the risks of matching a label without its enclosing context.

The existing URL policy, form checks and final-action exclusions apply first
to optional suggestions. Only surviving labels with a unique, visible anchor
can reach the ranker for a saved job. After inference the workspace checks
the URL, form and link digest, ownership snapshot and eligible list again.
Suggestions never authorize navigation. An unstructured page can still
have only page-level evidence. Visibility checks do not prove an unobscured
view of every pixel or detect every layout and language.

## What ran

Use the isolated Windows launcher in [local qualification](../LOCAL_VISION_QUALIFICATION.md)
with `--native-link-owners`. Run `career-native-vx6myd0_` used five fictional
pages and no model. The first four supplied 21 destination decisions.

| Observation | Result |
| --- | --- |
| Expected destinations, including reordered details and Greek titles | 9 of 9 |
| Required review stops, including shared links and hidden or conflicting evidence | 12 of 12 |
| Same-content reload invalidated the previous snapshot | 1 of 1 |
| Fifth page, eligible Greek and Spanish labels for different employers | 2 of 2 |
| Fifth page, ambiguous plain company names withheld | 1 of 1 |
| Non-read requests or followed destinations | 0 |

The first suggestion run stopped on unmarked company names. We retained
that negative case and tested labeled employers separately. The rendered
form and capture controls passed seven cases in `career-native-d7g_fqx9`.
The browser library passed 189 tests with 102 ignored. The focused web
tests passed 59 with 32 ignored. Seven launcher tests and Clippy on both
packages passed. These checks cover inputs to Muse. They do not measure
how well it ranks the labels or completes an application.

## Reading the result

[Teal](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications),
[Huntr](https://help.huntr.co/en/articles/10042702-activities) and
[Simplify](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker)
organize work around saved jobs and their history. We kept each past check
with its job and separate from the application stage. Following the
[Carbon status guidance](https://www.carbondesignsystem.com/building-blocks/core/patterns/status-indicators),
the outcome is readable with the marker switched off. **Job list → Link
checks** now offers emphasis for issues and a 24-hour clock. Both work with
stacking, local or UTC time, reset and the existing motion preferences.

The first render put dates at different heights. The revised cards align
their timestamps. The comparison test had omitted the View menu and other
reset sections, so it failed before the settings could be restored. The
test now includes the shipped controls. Run `review-ui-4ef4jopp` with
`--comparison-order` passed eight widths from 246 to 1,440 CSS pixels,
with no page errors or network requests. Reviewed images at 320 and 1,440.
All 206 UI test files passed. Installed-browser zoom, live destination
accuracy, model decisions and end-to-end outcomes remain separate checks.

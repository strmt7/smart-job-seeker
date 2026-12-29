# Same title, different cities · 29 December 2026

**Result.** With the same saved job and page text, the full-page
reading identified both below-fold outcomes. The viewport reading
deferred both to review. These are two fictional pages designed to
test a specific failure. They do not estimate general accuracy.

## Why this matters

The [Greenhouse job board](https://developers.greenhouse.io/job-board.html)
exposes location separately from title. [Google's posting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
also allows one job to have several locations. A repeated title can
therefore signal different jobs, a shared posting or a repeated page
heading. It does not by itself establish identity or closure.

The link check now passes the title, employer and location from the same
saved snapshot. The existing [revision binding](../../apps/web_app/src/saved_listing_binding.rs)
already includes the location. For repeated title lines the model needs
a location and a status quote. The visual and text judgments must agree
on the category. Both must cite the selected role. The location must
occur under a single matching heading and the evidence must occur in
that section. A quotation under a different matching heading cannot
stand in for it. A page-wide list of links cannot tell us which city
a link belongs to, even when it contains only one likely Apply link.
The check skips unbound suggestions and automatic following in this case.

These are normalized text boundaries, not complete DOM relationships.
A location embedded in longer prose, a translated title or a single
repeated banner can require review. The collection covers the first
32,000 bytes. Other titles, nested regions and ambiguous locations
within a single section need separate tests. Do not equate any advisory
reading with a confirmed destination, automatic eligibility or approval.

## Browser behavior

The first regional run stopped before inference because the layout
changed. A separate isolated CDP run on the identical English page
measured the [layout metrics](https://chromedevtools.github.io/devtools-protocol/tot/Page/#method-getLayoutMetrics)
before and after each of four captures. Document width went from 1,265
to 1,280 pixels during the first capture. Height stayed at 2,434.
Viewport width made the same change. The last three captures kept the
new dimensions. This is consistent with a disappearing scrollbar.
[Playwright](https://github.com/microsoft/playwright/issues/20859)
and [Puppeteer](https://github.com/puppeteer/puppeteer/issues/5080)
discuss broader capture and viewport problems. They cannot establish
the cause on this computer.

The browser discards a raster when the bounds change. It permits one
new capture at the measured size, with fresh origin, scale and size
checks. A further size change fails the overview. The job check also
re-reads page text, truncation and URL after capture. The production
path still rechecks the full observation after inference.

## Reproduce the comparison

Run `python -B tools/qualify_review_ui.py --native-regional-pages --browser-bundle <engine>`
on the registered Windows Muse installation. Use the private browser
directory under target. The two [fictional HTML files](../../apps/web_app/tests/regional-pages)
have no scripts or submission controls. The harness freezes their
digests and the browser inventory. It collects both observations, checks
stability and closes the isolated browser before grading the frozen
images. Each pair uses a single owned Strata worker. Each visual prompt
receives only its image and job context. A separate text prompt can
corroborate the result without seeing the visual answer.

| Page | Visible first | Selected job below the fold | Viewport | Document |
|---|---|---|---|---|
| English, viewport first | Leeds accepting applications | Cardiff closed | Review | Correct closure with exact quote |
| Greek, document first | Athens closed | Patras accepting applications | Review | Correct listing with exact quote |

The test took 206.38 seconds and recorded zero non-read requests.
Both sessions used Muse Glimmer 1.5 30B through Strata with xhigh
reasoning. The two viewport readings used 988 image tokens each.
The document readings used 1,012 and 990 respectively. Both full-page
readings triggered a text check. Six responses passed verification,
with zero invalid completions and both owned listeners closed.
An earlier launch lacked sufficient free RAM. We retried once capacity
returned without changing the model or the host reserve.

## Checks on the updated source

The three original page controls passed in 168.20 seconds. The browser
suite passed all seven owner and size cases in 79.92 seconds with zero
non-read requests. The focused route and binding suite passed 31 tests
with 25 separate opt-in tests skipped. Seven Python launcher tests,
formatting and Clippy on the two affected packages passed.

The local host audit found zero project processes, scheduled tasks,
services or startup entries after the runs. The Windows firewall log
contained 28 matching additions and 28 removals. The previous revision's
[hosted browser test](https://github.com/strmt7/smart-job-seeker/actions/runs/52517647064/job/162478792540)
passed 144 cases but timed out in Page.navigate on a fictional 404.
The timeout preceded inspection of the status. Its cause is unresolved.
The offline tests above do not cover the separate HTTP test.

## Next evidence

Freeze pages where the correct answer is **above** the fold, repeat
the same city under two headings, place a status in an adjacent role
and vary title order, script and layout. Include misleading visual
proximity and absent location text. Track false associations separately
from correct review stops. Preserve the [single-role controls](ROLE_PAGE_REVIEW_2026-12-29.md)
and repeat the hosted HTTP checks on the same revision.

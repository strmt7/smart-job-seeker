# Salary evidence from public job boards

2 December 2026 · Compiled Linux workspace and headless Chromium

Opening **Pay and match details** now shows the saved Jobicy or Lever fields
for the selected vacancy. The app preserves the original numeric units,
one-sided bounds, pay period, currency and available Lever terms. It shows
the observation date and keeps a separately captured listing's salary and
date independently identifiable. A board range can omit gross/net basis,
compensation category or geographic applicability. It cannot by itself
satisfy a strict salary constraint.

## Matched public inputs

The importer replayed four retained public responses through its ordinary
discovery transaction. An independent reader compared every saved job's
evidence with the same source row after reopening the workspace. The three
Lever captures requested up to 24 jobs from each board. These are counts
within the observed responses.

| Source response | Jobs examined | Published ranges | Exact ranges recovered |
| --- | ---: | ---: | ---: |
| Jobicy | 5 | 1 | 1 |
| Zoox on Lever | 24 | 13 | 13 |
| OLX on Lever EU | 24 | 0 | 0 |
| Sport Alliance on Lever EU | 8 | 0 | 0 |

Before the change the same Jobicy input produced zero saved ranges. After
the change the app returned its original 132948–189927 USD yearly range.
The 13 Lever results retained both amounts, currency, interval and the
publisher's accompanying text. A second Lever import left all 56 job
identities unchanged. The other 47 postings across the four responses
acquired no salary. At 1,280 and 412 pixels the Jobicy detail offered the
correct evidence by keyboard and preserved the empty state for another
job. The narrow Lever view reopened the corresponding published terms.
Five app listeners and both candidate browser sessions closed.
[Jobicy public API](https://jobicy.com/jobs-rss-feed) · [Lever Postings API](https://github.com/lever/postings-api) · [Zoox sample](https://api.lever.co/v0/postings/zoox?mode=json&limit=24) · [OLX sample](https://api.eu.lever.co/v0/postings/olx?mode=json&limit=24) · [Sport Alliance sample](https://api.eu.lever.co/v0/postings/sportalliance?mode=json&limit=24)

Linux executable SHA-256 values were
`61b28e594006771444f197c9c276edbd2719ea294142e2d23e195d5631734348`
for the Jobicy baseline and
`12886bdfffcef3ac44d6df03dcf923efdebeb9f63dcdc094c4ed01d7883e21de`
for the candidate. The tests used local copies and read-only public data.

## Refresh and source boundaries

A pay or terms revision changes the posting digest. The same import
transaction stores the revised salary against its job, source, listing URL
and digest. A later response that removes the range clears it. An older
observation cannot reintroduce it. Existing jobs with no published range
retain their previous digest. The workspace regression also verified the
saved shortlist stage, archive decision and reviewed description after
refresh and restart. Parser cases cover JPY integer values, decimal rates,
scientific notation, exact values beyond JavaScript integer precision,
missing fields, inverted bounds and malformed optional data.

## Reading a job while another session updates it

The compiled baseline returned the revised CAD 102000 minimum under an open
“Production Editor” row after a second import renamed the same posting
“Senior Production Editor”. The older listing had advertised CAD 74000.
The detail request now carries the title, employer, source, canonical URL
and content digest that the user opened. The server compares all five
fields and reads the evidence in one SQLite snapshot. A mismatch returns
HTTP 409 and offers **Refresh saved jobs**. Loading a contact into a draft
uses the same check. A caller requesting only a job ID can still read its
current saved evidence.

At widths of 1280 and 412 pixels, a keyboard user opened the older row,
received the refresh action, returned to the same job with focus restored,
and opened the revised salary under the revised title. Five separate API
checks each changed one field and received a conflict without salary data.
The browser and all four workspace listeners closed. The compiled candidate
SHA-256 was `055184c9e9d82afb9b17cfec56f5bea819861d64255da2aa597ec54a8a5ae70d`.

## Additional board coverage

Ashby's public API has location-specific tiers and separate salary, bonus
and equity components. The importer now requests these terms and preserves
their individual scope. Greenhouse documents pay ranges on an individual
posting and exposes fields in cents. Verify units and location applicability
using a fresh permitted detail response. Google's `baseSalary` describes
employer-provided base pay. Preserve that distinction when comparing a page
capture with a board whose pay category is unspecified.
[Ashby public posting API](https://developers.ashbyhq.com/docs/public-job-posting-api) · [Greenhouse job board](https://docs.greenhouse.io/job-board.html) · [Google JobPosting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)

## Public compensation tiers on three Ashby boards

Anonymous reads of Ashby's documented public posting endpoint with
`includeCompensation=true` on 2 December returned the following listed
jobs. The counts use the structured tier and component arrays. Every row
included a compensation object, including vacancies with empty arrays and
null summaries.

| Public board | Listed jobs | Jobs with tiers | Jobs with several tiers | Tiers | Components |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ashby | 74 | 74 | 61 | 225 | 490 |
| Linear | 31 | 10 | 0 | 10 | 20 |
| PostHog | 9 | 0 | 0 | 0 | 0 |

Ashby's own board distinguished salary, commission, bonus and equity
percentage. Linear also published equity cash value. A component can say
“Offers Equity” with both numeric bounds absent. A tier label such as EU
does not by itself establish that an applicant is eligible there. Retain
the publisher's tier label, notes, currency, interval, component type,
exact available bounds and summary. Show aggregate summaries separately.
An empty object cannot establish either pay or the absence of an offer.

The API host returned HTTP 401 for its robots file. The three documented
public job-board endpoints returned HTTP 200 without credentials. The app
registry permits public Ashby discovery and reading. The retained original
payloads were 3,095,394, 451,506 and 178,786 bytes, respectively. These
are the original responses used in the matched importer qualification.
[Ashby API documentation](https://developers.ashbyhq.com/docs/public-job-posting-api) · [Ashby board](https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true) · [Linear board](https://api.ashbyhq.com/posting-api/job-board/linear?includeCompensation=true) · [PostHog board](https://api.ashbyhq.com/posting-api/job-board/posthog?includeCompensation=true)

### Import, revision and display

The original binary imported the same 114 jobs without any structured
Ashby pay. After the change, reopening the compiled workspace returned
all 235 tiers, 510 tier-specific components and 180 publisher summary
components on the 84 populated jobs. An independent reader compared every
tier title, note, component type, summary, interval, currency and numeric
bound against the corresponding source JSON. The remaining 30 jobs had
no pay observation. Repeating the import kept all 114 saved identities.

At widths of 1280 and 412 pixels, a keyboard user opened one tier without
mixing its amounts with another tier, then opened a job without pay. A
fictional precision test retained `9007199254740993.125` KWD and scientific
notation as published. An inverted bound or malformed component leaves
the other readable data available with an incomplete-evidence notice. The
per-job receipt allows 128 KiB of input, 128 tiers and 512 components
across tiers and summaries. A larger or incomplete receipt directs the
user to the original listing. The complete board still uses the normal
board response limit. The largest observed receipt was about 5 KiB and
one listing published eight tiers.

The workspace binds the terms to the job, source URL and content digest in
the import transaction. A pay-only revision changes the digest. A newer
empty response clears the current terms and a late older revision cannot
bring them back. The candidate kept the reviewed description, shortlist
and archived state. On an existing schema-62 workspace, the upgrade to
schema 63 preserved all 56 Lever job identities, URLs and content digests,
the 13 saved pay observations and the chosen archived shortlist entry.
A second reopen returned the same records.

The optimized Linux candidate SHA-256 was
`f59ba2d011b805e7d63bfe55ac08096fcd8d2be5256e87bf17c8bf6ca9ea5a0d`.
The original public fetch and the compiled replay used separate transports.
On this Linux host the compiled app's direct live connections reported
network errors for all three boards. The text-matching and salary
constraints continue to require their own evidence.

### Native Windows discovery and cold reopen

The optimized Windows executable read the public Ashby, Linear and PostHog
boards through its ordinary discovery worker. The three feeds returned 74,
31 and nine jobs. The workspace reopened all 114 after a process restart,
with identical pay evidence and 30 absent records. It preserved 235 tiers
and 510 tier-specific components across 84 jobs. Sixty-one jobs had
multiple tiers. Both app listeners closed. The executable SHA-256 was
`a823ec584233a71a8b3df46640d21fa0ea4aa25ec5dfe21dd7d340c32ec011ee`.
[Hosted native discovery](https://github.com/strmt7/smart-job-seeker/actions/runs/46937908505/job/143664292558) · [Qualification implementation](../../tools/qualify_board_pay.py)

## Greenhouse pay on individual postings

The public Job Board API documents `pay_transparency=true` on an individual
posting. The American and European employer samples were fetched on
2 December. The API host’s robots response permitted these unauthenticated
GETs. Four evenly spaced postings in each published job list were selected
before inspecting pay. Every returned posting ID and listing address
matched the corresponding board row.

| Employer board | Listed jobs | Details sampled | Published pay ranges | Empty range lists |
| --- | ---: | ---: | ---: | ---: |
| Figma | 136 | 4 | 3 | 1 |
| Discord | 30 | 4 | 4 | 0 |
| HR Wallingford | 6 | 4 | 0 | 4 |

All twelve bulk rows omitted the structured range field. All twelve detail
responses contained it. The three populated Figma labels said “Annual Base
Salary Range”. Two Discord labels said “On Target Earnings” and two said
“Base Salary”. The amounts used `min_cents`, `max_cents` and currency
`USD`. The detail also carried employer disclosure text. Location, period
and pay category need evidence from that particular published range.

[Greenhouse Job Board API](https://docs.greenhouse.io/job-board.html) · [Figma posting](https://boards-api.greenhouse.io/v1/boards/figma/jobs/5426468004?pay_transparency=true) · [Discord on-target earnings](https://boards-api.greenhouse.io/v1/boards/discord/jobs/8945798002?pay_transparency=true) · [HR Wallingford posting](https://boards-api.greenhouse.io/v1/boards/hrwallingford/jobs/5048532101?pay_transparency=true)

### Selected-posting check · 3 December 2026

Open Pay and match details and choose **Check Greenhouse pay**. Opening
the panel only reads saved evidence. The button requests one posting's
documented pay details. It is available for supported Greenhouse-hosted
addresses with a numeric posting ID. The response must match the saved ID,
URL, title and employer. Published range titles, currencies, integer cents
and disclosure text are stored separately from any listing capture or rank.
The panel displays the time in UTC and preserves the publisher's pay labels.

The compiled Rust parser matched all twelve captured responses. It returned
seven published ranges and five empty lists. Both on-target earnings labels
and all seven disclosure texts survived. Separate fixture tests exercised an
amount above JavaScript's safe integer range, a one-sided range, malformed
data, two requests completing out of order and a changed listing. An empty
array replaced the earlier evidence. A failed check kept the last successful
observation.

Three saved roles created by a previous executable survived the schema 63
to 64 migration and a restart with matching rows. The compiled Linux build
returned three explicit reachability failures at the Greenhouse endpoint.
Reopening those roles still showed no saved observation. All three local
listeners closed. The supported Windows native transport has a separate
opt-in qualification that checks Ashby and selected Greenhouse postings,
then compares the saved observations after closing and reopening each
workspace.
[Native qualification tool](../../tools/qualify_board_pay.py) · [Connector](../../crates/waypoint_connectors/src/greenhouse_pay.rs)

The optimized Windows executable completed that live check on 3 December.
The three Greenhouse boards listed 173 jobs. The app checked three postings
per board. All nine reopened with the same pay evidence, including five
with published ranges and four with an explicit empty list. The titles
included annual base salary, base salary and internship pay. All 115 jobs
from the three Ashby boards also reopened, including 85 with published
compensation. All four listeners closed and all five CI jobs passed.
The executable SHA-256 was
`ab5444add693dd8f908cd7fb8d6a16784631903dd51bdd2cc2f8e36df13d6e2a`.
[Hosted Windows receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47065058081/job/144109834776)

### Recovering a selected-posting check · 4 December 2026

The browser can replay its local admission once after an interrupted start
reply. The task owner compares the saved job ID, source, address, title,
employer and content revision before returning the original task ID. A
replay leaves the in-flight provider operation alone. Status reads reuse that
task across interrupted local replies and temporary workspace contention.
An explicit HTTP refusal ends the action, even when its body is unreadable.
The browser stops waiting after 60 status reads and lets the workspace finish
saving the result. Reopen Pay and match details to read the saved observation.

In compiled Chromium, the earlier build stopped after the interrupted
start. The candidate at 1,280 and 412 pixels repeated the same admission,
recovered an interrupted status reply and an HTTP 503, and displayed the
exact range `9007199254740993.01–9007199254740993.09` with its publisher
disclosure. A later plain-text HTTP 429 produced one local attempt, kept the
disclosure and left keyboard focus on the check button. The browser fixtures
made zero public requests and closed four owned listeners. A separate Rust
fixture recorded one provider callback across repeated admission, refused
the same request identity for a different saved job, and retained the last
successful pay during a later provider failure. The optimized candidate
SHA-256 was `a55a252fefd3169c3ab5ac654fd2811d0da7c96b1cfe500357cdc0e9afc5d0be`.
[Task owner](../../apps/web_app/src/greenhouse_pay_task.rs) · [Greenhouse individual posting contract](https://docs.greenhouse.io/job-board.html#retrieve-a-job)

### Reopening publisher pay beside an unreadable capture

The saved publisher pay and archived page capture have independent sources.
When a capture cannot be read, **Pay and match details** still shows the
range bound to the saved listing revision. It marks the capture as unreadable
and holds its dates, contacts and extraction evidence for review. A changed
saved role still requires refreshing the selection before showing the pay.

With one unreadable capture record, the earlier compiled Linux endpoint
returned HTTP 400. The revised endpoint returned HTTP 200 and retained the
exact stored range, timestamp and disclosure. Both real Chromium views,
at 1,280 and 412 pixels, rendered that result and its unreadable-capture
notice from the application endpoint. A stale title returned HTTP 409.
Six local listeners closed across the comparison and neither browser made
external requests. The candidate executable SHA-256 was
`b7828e0464136b3b2433f36fbc10f6a80bef01071f9b177e167055e8ef23ae7c`.
[Saved listing evidence owner](../../apps/web_app/src/saved_listing_evidence.rs)

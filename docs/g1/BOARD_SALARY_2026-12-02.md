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
and equity components. Extend its representation with that scope before
requesting compensation. Greenhouse documents pay ranges on an individual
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
are observed source records for the next implementation and grading round.
[Ashby API documentation](https://developers.ashbyhq.com/docs/public-job-posting-api) · [Ashby board](https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true) · [Linear board](https://api.ashbyhq.com/posting-api/job-board/linear?includeCompensation=true) · [PostHog board](https://api.ashbyhq.com/posting-api/job-board/posthog?includeCompensation=true)

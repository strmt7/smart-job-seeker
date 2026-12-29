# Reviewing similar job titles · 29 December 2026

## What the reviewer sees

**Similar titles first** moves suggestions on the current page. An exact
title after trimming takes priority. Next comes the existing title word
overlap, including Unicode normalization, abbreviations, role levels and
a separately recorded location suffix. Ties keep their original order.
The server computes overlap from both saved listings in one read. A
requisition, a shared URL or a model assessment may explain a review
suggestion but cannot boost this title sort.

A second click restores the page. Saved outcomes, missing records and
decisions that need another look stay in place. Expanded comparisons keep
their content. The button appears only when there are different ranks.
The indicator reserves its width before selection and follows the same
short transitions and reduced motion preferences as the other controls.
No click to change order writes data or creates an approval.

### Why these choices

- [Teal bookmarking](https://help.tealhq.com/en/articles/9524931-bookmarking-a-job)
  and [Simplify tracking](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker)
  separate keeping a listing from recording an application. In our
  [review of tracker and editor menus](SETTINGS_NAVIGATION_2026-12-29.md),
  the shortest useful actions also named their effect. The sort describes
  a view change. It never labels a pair as the same job.
- [JobTrack](https://github.com/CuplexUser/JobTrack) leaves similar titles
  for judgment. [SeenDisJob](https://github.com/UprightCode-hub/SeenDisJob)
  describes a local alert for repeats. We kept both saved sources visible
  and tested whether ordering brings a known copy closer to the top.
  These are published descriptions, not an audit of those implementations.
- [Fluent buttons](https://fluent2.microsoft.design/components/web/react/core/button/usage)
  and [Carbon motion](https://www.carbondesignsystem.com/building-blocks/foundations/motion/overview)
  informed the selected state. Use an indicator in addition to color
  and keep the pager still while the selection changes.
- [Eurostat's comparison](https://cros.ec.europa.eu/book-page/issue-23-lessons-learned-eurostats-deduplication-challenge)
  separates semantic, temporal and partial copies.
  [Greenhouse](https://developers.greenhouse.io/job-board.html) distinguishes
  a posting from its internal job. [OpenRefine](https://openrefine.org/docs/technical-reference/clustering-in-depth)
  explains why normalized terms can group reordered text. A
  [location report](https://github.com/aaron-seq/CareerAgent/issues/67)
  and [applicant discussion](https://www.reddit.com/r/jobs/comments/uhuwaq)
  illustrate why similar words alone cannot determine identity.

## Retrieval before ranking

The initial controlled replay missed 10 of 33 targets with boards first
and six with catalog links first. All misses were on the two boards with
more than 200 postings. A title prefixed with a city changed the employer
and role lookup key. Ordinary employer comparisons could run out before
reaching the original.

Schema 80 keeps the existing key and adds a [partial index](https://www.sqlite.org/partialindex.html)
for titles with an explicit location before a spaced dash or vertical bar.
The prefix must agree with the location or its first comma or semicolon
component after case normalization and Unicode composition. At least two
distinct normalized role terms must remain. Only a bounded employer
search with a usable role key consults this extra page of up to 200 IDs.
A prefixed title can find a plain one and vice versa. Both retain the
original scoring rules. An address or job title never authorizes delivery.

An upgrade inspects potential prefixes in batches of 64 in the migration
transaction. Matching records return to the ordinary indexer. A title,
location or employer edit invalidates both keys. A regression upgrades
70 prefixed rows and a control from v79 with a prior decision. Measure
upgrade time on large workspaces before deployment.

## Pinned catalog comparison

[Headcount Labs](https://github.com/HeadcountLabs) publishes the catalog
under [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/)
and [DbCL 1.0](https://opendatacommons.org/licenses/dbcl/1-0/).
Location credits include OpenStreetMap contributors and Overture Maps.
These are the Git blobs of the eight `data/jobs.csv` inputs. No source
dumps, applicant data or private workspaces are included.

| Repository | Blob | Non-header lines |
|---|---|---:|
| [engineering-internships](https://github.com/HeadcountLabs/engineering-internships) | `9f57def7f1bd36dd5bc559ebfa27dbc278069bb3` | 400 |
| [software-engineering-internships](https://github.com/HeadcountLabs/software-engineering-internships) | `97ae85f22e63ce0c44cc692e90967791405e8334` | 105 |
| [tech-jobs](https://github.com/HeadcountLabs/tech-jobs) | `561f7dfe8b7c01c026bd388f3cef3910b89c060f` | 306 |
| [remote-software-engineer-jobs](https://github.com/HeadcountLabs/remote-software-engineer-jobs) | `c4b7d24ad7f958c0dedf96fc5329efe3eaa60d2d` | 219 |
| [new-grad-software-engineer-jobs](https://github.com/HeadcountLabs/new-grad-software-engineer-jobs) | `cf46d89b93b6b88043aa7c8c3b62faed029cd07b` | 76 |
| [bay-area-tech-jobs](https://github.com/HeadcountLabs/bay-area-tech-jobs) | `9d44434bf8f0c8bb45374b31a37993cd829ccea3` | 400 |
| [new-york-tech-jobs](https://github.com/HeadcountLabs/new-york-tech-jobs) | `018f8d8b3a64c79f681869d2a11414a8eb0f1c79` | 400 |
| [high-paying-software-jobs](https://github.com/HeadcountLabs/high-paying-software-jobs) | `09924a0671a3de56e6c065a79c090d4cced4ec03` | 189 |

Of 2,095 non-header lines, 43 linked to postings on available boards.
Keeping one record per catalog address left 33 linked copies. The
publisher's address supplied the label and was withheld from the catalog
input. The catalog address may itself contain a job number. We did not
infer a match from words alone. All 33 original titles matched after
trimming, 32 before trimming.

Replay all nine board feeds (3,790 postings) against those 33 links,
each employer separately, in both import orders. Reopen encrypted storage,
repeat the imports and inspect every page of pending comparisons. For a
separate stress test prepend the first component of each catalog location
and a spaced en dash. These are controlled edits, not naturally different
titles. Compare the same review pages in server order, with the old
exact-title sort and with the production sort in a Node DOM fixture.
Include page offsets and verify restoration. A missing target counts as
a failure even if its page has no suggestions.

| Titles | Imported first | Found | First page | First by server order | First by exact sort | First by similar sort |
|---|---|---:|---:|---:|---:|---:|
| Original | Board | 33 | 32 | 12 | 31 | 31 |
| Original | Catalog | 33 | 32 | 14 | 31 | 31 |
| Location added | Board | 33 | 33 | 15 | 15 | 28 |
| Location added | Catalog | 33 | 33 | 16 | 16 | 28 |

The original titles and the seven smaller boards use the initial run.
For the controlled edits we replaced only the two affected large board
results with the v80 replay. On those boards the cases found went from
0/10 to 10/10 with boards first and 4/10 to 10/10 with links first.
This is development data. The earlier failures informed the change.
The seven smaller boards have fewer than 200 postings each.

The revised sort moved the controlled target up in 17 comparisons with
boards first and 16 with links first. It moved none down. Five did not
reach first place per order, including a tie. The original pages also
contained 96 and 107 other appearances, respectively, and the edited
ones contained 62 and 66. These are counts of appearances, including
comparisons between catalog links. They still need labels. They cannot
establish precision or the risk of a wrong choice.

### Repeating the retrieval study

Use the ignored `application_destination_sample::syndication::replay_linked_listings`
test with the board name, directory and verified feed digest described in
the [earlier study](COMPARING_LISTINGS_2026-12-29.md). For
`WAYPOINT_LINK_DIGESTS` supply the SHA-256 of a private selection file
named `links-<digest>.private.json`. Its jobs use the same schema as the
earlier inputs. Leave `WAYPOINT_LINK_VARIATION` unset for real titles.
Use `place` only for the separate control. Each `rank` line has a page
offset, zero-based target index and ordered pairs of trimmed equality
and normalized overlap. Include the summary counts for missing targets.
The test emits measurements even with zero matches. Its exit status
alone does not grade recall.

## Independent pages with real title differences

Search by quoted posting number and verify the link on the independent
page before grading. The selected [YubHub](https://yubhub.co/) pages
linked to four Reddit, seven Figma, six Discord, two Cloudflare and one
Databricks posting. Match the issuer and public number to a pinned board
response. Use the publisher URL from that response, including the custom
Databricks destination. Use the independent page URL for the other record.
The sample is deliberately selected by known links and does not measure
search coverage or whether a vacancy remains open.

The Windows development executable received 40 Add job requests in an
empty encrypted workspace. After closing and reopening it, repeating
the requests returned the original IDs. Both passes found 20/20 target
pairs, all pending, with identical comparison signals. The sort was
graded separately in the Node fixture. The linked target came first
16/20 times before sorting and 18/20 times under either sort.

Fourteen titles were identical after trimming, three differed by
punctuation and three changed wording. The [Discord specialty](https://yubhub.co/job/staff-data-engineer-data-infrastructure-1c22084a-44e/)
had a single suggestion. The [Figma segment](https://yubhub.co/job/account-executive-emerging-enterprise-berlin-3149daf1-841/)
tied two alternatives. The [shortened Reddit title](https://yubhub.co/job/software-engineer-fc23dcd4-30e/)
omitted seniority and specialty. Its true target moved from fourth to
fifth, behind four suggestions with greater word overlap. Keep server
order as the default. Do not infer identity or boost a particular
employer based on these cases.

### What remains

Freeze a separate sample of shortened titles, translated listings,
distinct locations, shared application forms, changing destinations
and reissued IDs. Label all suggestions, including ties and unmatched
pages. Compare how often reviewers choose correctly and how long it
takes with and without sorting. Grade location and specialty as separate
signals before changing any default. Keep the original decision and
compare evidence after editing either saved job.

## Windows checks and limitations

Run `python -B tools/qualify_review_ui.py --comparison-order --browser-bundle <engine>`.
The isolated browser loads the actual toolbar, summary renderer and styles.
It uses four fictional suggestions, a local response and a placeholder for
the decision body. There is no workspace server or external request in
this check. It verifies a single read, stable order for equal ranks,
position restoration, unchanged toolbar bounds, overflow and the open
item across eight viewport widths from 246 through 1,440 CSS pixels.

A separate script injection initially timed out. Loading the renderer
with the document as in the other offline review checks resolved it.
We inspected 320 and 1,440 pixel screenshots twice. The first repeated
**Compare jobs** in every row. The second keeps only evidence labels,
makes the open item distinct and uses the existing section transition.
The final run reported seven browser processes audited and complete
cleanup. The three attempts had six temporary firewall entries and six
removals. The 205 JavaScript UI files passed.

The [previous settings revision](https://github.com/strmt7/smart-job-seeker/actions/runs/52497600470)
passed 364 layout observations with browser zoom and ten accessibility
checks. That matrix predates this sort. Current component checks do not
establish packaged layout, screen reader behavior or end-to-end accuracy.

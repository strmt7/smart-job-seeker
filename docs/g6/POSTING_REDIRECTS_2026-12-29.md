# Posting redirects and shared forms · 29 December 2026

## What a saved link tells us

A publisher may change the address of one posting. Several jobs can
also lead to one application page. These call for different advice.
Both stay separate saved records until the user decides what to do.

[Greenhouse’s URL guide](https://support.greenhouse.io/hc/en-us/articles/360020561392-Job-post-URL-for-Greenhouse-hosted-job-posts)
and [board API](https://developers.greenhouse.io/job-board.html) distinguish
a board, a post number and a job. A [source tag](https://support.greenhouse.io/hc/en-us/articles/216902526-Tracking-a-candidate-s-source)
can also appear. The new comparison accepts the same exact hosted path
on the two global Greenhouse hosts. EU stays separate. Only a matching
`gh_jid` and a validated `gh_src` may appear once each. Other queries,
conflicting numbers, custom domains and fragments get no such inference.
It uses the saved URL index, without following a link or changing the
original destination. Existing board evidence takes precedence.
[SQLite query planning](https://www.sqlite.org/optoverview.html) informed
the exact lookup plus bounded range for query strings.

[Ashby's public feed](https://developers.ashbyhq.com/docs/public-job-posting-api)
distinguishes the job and application addresses. We count current saved
routes to the same destination, regardless of board. When more than one
valid route points there, the job details and comparison explain why that
address is ambiguous. A new copy starts from the individual listing.
The direct link stays available. A previously saved copy can still be
read against its original digest while the binding holds. A controlled
two-listing test changed the second destination and checked both the
selected job and the full list. No prevalence estimate follows from it.

## Offline Windows checks

We verified two 28 December snapshots by SHA-256. The Figma feed prefix
was `835e35d93edc` and the response log prefix was `520b290ec14b`.
Each of 20 recorded 301 redirects ended with HTTP 200 and a title match.
The web test `application_destination_sample::replay_redirected_copies`
requires the original digest for each file. We saved each final URL
manually with an unrelated title and employer, imported the board,
reopened the encrypted workspace and imported it again. The reverse order
used a fresh workspace. All original and final addresses survived.

| Pending matches on manual records | Feed first | Manual first |
|---|---:|---:|
| Product baseline `9ca6b92e` with the replay added | 0/20 | 0/20 |
| Revised comparison | 20/20 | 20/20 |

There were no extra matches on those manual records. These are 20 unique
public redirects tested twice, with manufactured saved copies. They
establish neither cross-provider recall nor the presence of a usable form.
No live form interaction, model generation or delivery occurred.

Migration 79 adds missing pairs within the upgrade transaction and keeps
earlier decisions. In the ignored SQLCipher store test
`duplicates::tests::measure_hosted_post_upgrade`, 30,000 synthetic rows
included 10,000 conflicting IDs. Exactly 10,000 expected pending pairs
survived reopen. One local migration took 1.39 seconds. The database file
went from 8,773,632 to 10,543,104 bytes. The entire test took 28.22 seconds.
Test large real distributions and interrupted upgrades separately.

## Job menu and settings

We reviewed the retained [15-demo comparison](WORKSPACE_PREFERENCES_2026-12-28.md),
including the rendered action labels for Remote Job Tracker and the
column-based Job Tracker. [Huntr](https://help.huntr.co/en/articles/12640406-understanding-the-job-card)
keeps details together on one job. [Simplify](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker)
distinguishes saving a job from applying. [Teal](https://help.tealhq.com/en/articles/9524944-exploring-the-dashboard)
and [Careerflow](https://help.careerflow.ai/en/articles/11188383-adding-a-custom-column-on-the-job-tracker)
surface tracker customization. [Feedback about saved views](https://github.com/orgs/community/discussions/200164)
and [manual tracking](https://www.reddit.com/r/jobsearchhacks/comments/1urpouq)
suggested checking space and repeated work. We used public guides and
retained local renders. We did not test signed-in commercial accounts.

1. At 320 CSS pixels, one menu mixed page checks, copies, search and
   recovery. We separated the original listing from the application page
   and gave checking for changes and looking for a form distinct actions.
2. The first change still left copy controls above other tools. Four
   sections now share disclosure styling, with independent defaults under
   **Settings → Job list → More options**. Shared links, interrupted checks,
   active scans and copy errors surface as needed. [Fluent guidance](https://fluent2.microsoft.design/components/web/react/core/accordion/usage)
   informed the short headings. Motion follows [reduced motion preferences](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html).
3. When a search identifies one display control within a section, its
   menu entry names that control and focuses it on selection. Search uses
   static labels and topics. It never reads profile values. Following a
   result leaves the value unchanged.

The final isolated Chromium pass used source assets and fictional records.
We checked four settings, reset, navigation within and between sections,
reduced motion, an interrupted copy lookup, shared links and comparison
paging. Comparison widths were 1376, 1060, 920, 851, 390, 320 and 246 CSS
pixels. The menu was checked at 1376, 851, 390, 320 and 246. Captures and
private receipts are in `target/interface-review-fq1pl_uo/link-review-s7ztlnvy`.
All 204 UI test files passed after restoring a missing publisher warning
and exercising the reorganized controls. Packaged zoom and installation
require their own evidence on this revision.

# Reviewing possible duplicates · 29 December 2026

## What the reviewer needs

Two postings can have the same title, company and location but different
job IDs. Applicants describe that ambiguity in [r/jobs](https://www.reddit.com/r/jobs/comments/1g9lhj3)
and [r/biotech](https://www.reddit.com/r/biotech/comments/1azyczg).
[Greenhouse distinguishes a job from a job post](https://developers.greenhouse.io/job-board.html).
Neither a similar title nor a second post number decides how many
applications are appropriate.

We reread the menu and control text of the retained [tracker and editor
examples](WORKSPACE_PREFERENCES_2026-12-28.md). The most useful short labels
named the object, the action or both. **Add job**, **Stage** and **Import**
were understandable without promotional copy. We also checked the published
workflows below. We did not access signed-in commercial accounts.

| Reference | What we used |
|---|---|
| [Huntr job card](https://help.huntr.co/en/articles/12640406-understanding-the-job-card) | Keep both role names and employers in view while comparing details. |
| [Teal tracker](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications) | Give each job its own location and link. Make the saved site easy to identify. |
| [Simplify tracker](https://help.simplify.jobs/help/articles/2140179-use-the-job-tracker) | Keep a saved listing, a decision and an application distinct. |
| [Baymard comparison research](https://baymard.com/research-articles/user-friendly-comparison-tools) | Try hiding repeated details and marking differences independently. Test this with jobs before drawing conclusions about usability. |
| [Fluent motion](https://fluent2.microsoft.design/motion) and [W3C guidance](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html) | Reuse the workspace transition for new rows. Give a difference a visible edge and weight as well as color. |

## Comparing two jobs

**Settings → Comparisons** lets you highlight differences, show website
names, hide matching details and hide empty rows. Preferences stay in the
current browser tab. They work with the settings search, have their own
reset and remain separate from list views. Only the four switches are
stored for comparisons. The browser reads the hostname locally without
following a link. The full saved addresses remain in **Saved links and
match details**.

The table compares the displayed strings, including UTC calendar days.
One missing value is never a difference or a match. Keep the title, company,
source and any job ID visible even if both listings agree. **Show all rows**
reveals what the preferences hid for this pair only. **Use my settings**
restores that view. No new decision, search or inference request is needed.
The existing decision controls still require a pending pair and its revision.

## Testing with independent listings

The private study uses two Apply Guy feeds, [2027 Internships](https://github.com/ApplyGuy/2027-Internships/blob/main/data/internships.json)
and [2027 New Grad Jobs](https://github.com/ApplyGuy/2027-New-Grad-Jobs/blob/main/data/new-grad-jobs.json)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). We selected
linked records, separated their publisher addresses from the inputs and
aggregated the results. No source dumps are included here.

The feeds contained 275 and 165 jobs. Eight employer boards with multiple
links supplied 491 publisher postings. We matched 27 publisher addresses
and verified their board and post numbers. All 27 pairs had identical raw
titles. Fifteen had different location strings. Differences in formatting
and level of detail count here. This is a deliberately small, selected
sample of syndication, with limited evidence for changed titles.

For each board, the [offline replay](../../apps/web_app/src/application_destination_sample/syndication.rs)
imported the entire feed into an encrypted workspace and supplied each
separate saved link with its own title, employer and location. The matcher
never received the feed's `listingUrl` as part of the manual input.
We repeated each import after reopening the database, checked the saved
identities and walked all comparison pages for every independent link.
We repeated the study with the links first. Import order did not change
the counts. We never accepted or rejected a suggestion.

| Observation from the independent links | Board first | Links first |
|---|---:|---:|
| Linked publisher posting found on page one | 27/27 | 27/27 |
| Additional posting for the same underlying publisher job | 2 | 2 |
| Other publisher job record | 171 | 171 |
| Other independent link | 92 | 92 |
| Most suggestions for one link | 26 | 26 |

The 292 appearances per order are directional. A pair of saved links can
appear in both directions. The 265 additional appearances measure review
work, not confirmed errors. Different publisher records can refer to
related roles. We have no independent judgment for all of them.

For 25 of the 27 links the exact title occurred once in the corresponding
employer feed. The other two shared a title. **Matching titles first** is
an optional sort within the visible page. It preserves ties and open
panels. It leaves reviewed pairs and changed decisions in place and keeps
every suggestion. It never advances the cursor or dismisses a listing.
Measure review time and mistakes on unseen changed titles and same-title
openings before changing the default order.

### Repeating the study

Use private capture directory `cross-source-qf9ac2rv` under `target`,
or take a new sample and label it separately. The two source files use
the names `source0.private.json` and `source1.private.json`. Their Git
blob IDs are `127efc2e8b61c355c77203dc8ad962c5c9f70ac8` and
`2da86f519592be8753f827e25e7f615fa04ad41b`. Verify those before setting
`WAYPOINT_LINK_DIGESTS` to the two SHA-256 digests in order, comma separated.
Set `WAYPOINT_SAMPLE_DIR`, `WAYPOINT_BOARD` and `WAYPOINT_SAMPLE_SHA256`
as in the [publisher replay](POSTING_REPLAY_2026-12-28.md). Run only
`application_destination_sample::syndication::replay_linked_listings`
with `--ignored --exact --nocapture` on the Windows SQLCipher web test
binary. Use a private temporary directory. The private test receipts
are in `synd-n3jaakuz`, executable digest prefix `a9cdd3c4789d6bf4`.

| Board | SHA-256 prefix |
|---|---|
| dmcengineering_campus | 54da81eed68721 |
| elementbiosciences | 4b132562fdd935 |
| figureai | 890092a687c56f |
| gofundme | 3a7c73f4bfb63e |
| moloco | bb8a4d209d070a |
| planetlabs | 4975dd04acab3e |
| tactilemedical | 172410f4651ce9 |
| twitch | 13b5d12c3ac5db |

## Visual checks

The first design repeated a label down each highlighted row. The second
used a margin marker with a text alternative. A text range check then
caught a split menu word at 320 pixels. One column corrected it but took
too much space. We moved icons above labels at intermediate widths and
kept a single column for the smallest panes. Finally we grouped the two
decision buttons below the comparison action where three did not fit.

The final isolated Chromium run `pairs-9p_1sz11` under
`target/interface-review-fq1pl_uo` used current web sources, a private
local workspace and fictional review responses. It covered settings search,
focus, reset, reload, sorting and restoring order with an open comparison,
revealing hidden rows, reduced motion and a Greek location. We checked
labels and table geometry with larger text at 246, 288, 308, 320, 330, 350,
390, 420, 768, 851, 920, 1060 and 1376 CSS pixels. Both children exited
successfully and the browser reported cleanup of seven processes. Twelve
temporary firewall rules across six passes each had a matching removal.
All 204 UI test files passed.

The [previous list view revision](https://github.com/strmt7/smart-job-seeker/actions/runs/52483917850)
passed 363 hosted layout and ten accessibility observations. That run
predates this comparison design. The present checks do not establish
packaged zoom, spoken feedback, live application readiness or any change
in model accuracy.

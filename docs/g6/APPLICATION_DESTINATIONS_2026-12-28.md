# Where a saved job leads · 28 December 2026

Revised implementation at `4e545f93`.

## Which job does the link belong to?

The [Ashby feed](https://developers.ashbyhq.com/docs/public-job-posting-api)
and [Lever feed](https://github.com/lever/postings-api) publish separate
listing and application addresses. A shared origin can contain many
employers and jobs. An older Ashby import accepted a different job on
the same origin. The regression uses fictional URLs. We have no evidence
that a publisher sent this particular mismatch to a user.

The importer and both database readers now require the same board and
posting path on the supported shared hosts. Existing rows stay intact.
A mismatched shortcut is unavailable and the listing remains accessible.
The check does not guess an application URL. An unfamiliar route structure
can require manual review.

Automatic link selection and application checks also compare the destination
against the original posting on recognized hosts. An opted-in external
handoff still needs public read permission. In particular, changing from
a legacy Greenhouse origin to the current host must keep the board and
posting ID. See [Greenhouse job post URLs](https://support.greenhouse.io/hc/en-us/articles/360020561392-Job-post-URL-for-Greenhouse-hosted-job-posts).
A redirect check after navigation can reject the resulting evidence.
It cannot undo an earlier request.

## Read-only sample design

Take the first 20 unique addresses per board in ascending SHA-256 order
from the [retained metadata](POSTING_REPLAY_2026-12-28.md) for Discord,
Canonical, Reddit, Vercel and Figma. The first four boards supplied current
host names and the last supplied the older host. This deliberately samples
one platform. Two posts can represent the same opening.

The Windows test uses the workspace discovery pipeline with a local feed
subset, SQLCipher and DPAPI. It closes the workspace and checks the
saved listing revision and destination after reopening. It reads through
the project's anonymous public reader. Each target and redirect must name
the same board and post. The only permitted query is the matching
`gh_jid`. Each batch checks robots directives and stops on rate limiting.
Raw HTTP files live only in the temporary workspace. The private journal
records timestamps, public response receipts, digests and observations.
No scripts, credentials, application actions, model requests or mail.

A positive static observation requires both a matching heading and email
and file inputs inside one eligible form. We exclude explicitly hidden,
disabled and inert containers and skip inputs with an explicit
[form owner](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/form).
A positive result cannot establish that the form renders, is operable,
or accepts submissions. Scripts may add controls later or block access.
An absent signal cannot establish closure.

## First pass

All 100 distinct postings reopened with their saved revisions and reached
HTML with matching headings. Eighty returned HTTP 200 directly. All 20
Figma addresses returned 301 then 200 on the new host with the same board,
path and matching `gh_jid`. The previous browser rule rejected every query
on an external redirect. The revised check allows this particular host
change for inspection when external inspection is enabled. Conflicting
post IDs, extra parameters, different employers and unapproved external
inspection remain excluded.

The first static test counted **zero** forms with both a native email input
and file input. The title alone was insufficient. A second local HTML parser
examined control attributes while temporary files were available. All 50
responses it matched by SHA-256 (19 Canonical, 18 Reddit, 13 Vercel) each
had a form with a text field declaring `autocomplete=email` and at least
one file input. This convenience subset was limited by capture timing.
It cannot establish the remaining 50 results. The live checker already
recognized the email hint. Static observation now shares its field purpose
reader, including the optional trailing [webauthn token](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/autocomplete).

These five batches used binary digest prefix `7a66e9046e8d`, 206.694 s
combined and a maximum observed Windows Job commit of 14,270,464 bytes.
The initial reader validated each hop with the sample's explicit address
check. It did not run the live browser or its external redirect decision.
The comparison with the previous rule is from code inspection.

## Fresh employer with the revised checker

Cloudflare supplied another 20 distinct posting addresses, chosen by
the same ordering. All 20 returned a permanent redirect followed by
HTML with the matching heading and one form containing both control
signals. The revised sample also applied the app's external redirect
decision before following each migration, with public external inspection
enabled. Negative tests denied the same migration with permission off,
changed employers, different IDs, extra parameters and changed ports.
Binary digest prefix `4680aa5437c4` identifies this second run.

Across both passes there were 120 distinct listings, 120 distinct saved
revisions, 80 direct responses and 40 redirects to the matching post.
All 120 titles matched. Only the fresh 20 used the revised control
detector. Neither the 100 initial observations nor the 20 fresh ones
are complete application journeys. Do not pool the form results across
these versions. We still need unrelated platforms, negative controls
from real links, independent labels, rendered and installed checks.

## Separate application pages on Lever

[Lever's published fields](https://github.com/Lever/postings-api) identify
the listing and the application page separately. All 1,195 rows from the
three retained nonempty feeds supplied both addresses. For each employer
we sorted by the SHA-256 of the listing URL, independently of the response.
The first 20 rows, or all rows on a smaller board, went through the normal
importer into a temporary encrypted workspace. After closing and reopening
it we checked the saved listing, revision, description and application route
against the expected posting. We requested only the published application
URL. The test allows the exact provider region, employer and posting path
with the application suffix. It refuses to guess absent links, follow
redirects on these routes or send a form.

| Board | Available in capture | Selected | Direct 200 | Matching heading and both input types |
|---|---:|---:|---:|---:|
| CoinsPaid · EU | 11 | 11 | 11 | 11 |
| Palantir · global | 315 | 20 | 20 | 20 |
| Veeva · global | 869 | 20 | 20 | 20 |

All 51 application URLs and saved revisions were distinct. Each response
had exactly one eligible form with both contact and file input signals.
This is a convenience sample from two hosting regions of one provider.
There were no negative responses in this sample. It cannot measure false
positives, dynamic readiness, employer acceptance or form completion.
The "global" label refers to Lever hosting, not the location of the job.

The three isolated Windows runs on test binary `99f9d9147471` took 152.468
seconds in total. Peak Windows Job commit was 50,966,528 bytes. Public
response receipts, hashes and logs remain under the previous sample
directory, prefixed with the provider and board. All scratch directories
were removed. This run preceded the v77 duplicate lookup migration.

## Repeating a batch

On Windows use the normal verified build environment with `waypoint_web`
and SQLCipher. Supply a private sample directory below the checkout's
`target`, a board name and the original full SHA-256 using
the [import study variables](POSTING_REPLAY_2026-12-28.md#repeating-the-checks).
Set `WAYPOINT_PROVIDER` to `greenhouse`, `lever` or `lever-eu`.
Set `WAYPOINT_ROUTE_COUNT` to an integer from 1 through 20, no greater
than the number of postings. Inspect the selected board's origin, terms
and access rules before testing. Only the recognized public URL shapes
are eligible. The opt-in test is
`application_destination_sample::observe_saved_destinations`.
Run it once per board using the isolated Windows test worker with
`--ignored --exact` and a private scratch directory. The test refuses
to overwrite previous results. A passing test means the batch finished.
Inspect every observation, including gaps and deferred rows.

The six original runs kept only private receipts, digests and control
counts alongside the existing captures in `target/page-check-8epjd4i0`.
No raw destination bodies or test databases remained there. Their
combined elapsed time was 255.313 s. The shipped code does not perform
this batch automatically.

# Reading and comparing job descriptions · 28 December 2026

## One matching pair

The [earlier observation](STRUCTURED_DISCOVERY_2026-12-28.md) found a
structured job on the employer website and no job metadata on its board
page. We read both again with the anonymous public reader. The employer
page supplied a 5,281-byte description from structured data. The board
returned the same HTML digest in both text runs. Its normalized text had
15,383 UTF-8 bytes and SHA-256 prefix `73650c1023d3`. Both tests used all
of that text for the initial identity pass.

| Result on the board page | Before | Revised |
|---|---:|---:|
| Exact source excerpt saved, bytes | 189 | 3,286 |
| Title and employer match, encrypted reopen, repeat identity | All passed | All passed |
| Classification used excerpts | Yes | No |
| Closure check warning | Yes | No |
| Total warnings | 4 | 2 |
| Verified generations | 9 | 7 |
| Closure calls | 5 | 1 |
| Prompt / completion tokens | 15,603 / 12,299 | 20,665 / 12,098 |
| Sum of reported generation wall times | 118.666 s | 105.895 s |
| Test process elapsed | 157.344 s | 126.183 s |

The first run included cold startup and the second reused the shared
model. One pair cannot establish a speedup or an accuracy rate. Both
results classified the page as a vacancy and supported the employer.
No closure warning does not establish that the job is open.

The employer description had 810 distinct five-word spans, the new
excerpt 490, and 471 were common to both. That covers **58.1%** of the
reference and **96.1%** of the excerpt. The test lowercases text, splits on
non-alphanumeric characters and compares sets of 16-digit SHA-256 prefixes
of space-joined five-word windows. The scores are approximate overlap.
They cannot tell us whether all essential qualifications survived. We
did not collect spans for the old excerpt. The board text was a static
HTML observation. We never opened a live form or sent candidate data.

## Changes and limits

- Normalize whitespace before allocating the leading, trailing and
  selected section text. Preserve UTF-8 boundaries. The main model sample
  now matches the 32,000-byte archive limit. A clipped page keeps its
  separate 16,000-byte tail check. Text outside those windows can be lost.
- Classify the full available sample and check closures in context. A
  long negative classification needs a second check across overlapping
  sections. A budget refusal can trigger smaller closure checks. A split
  negative stays uncertain. A cancellation or invalid reply is not a
  reason to start more closure calls.
- A short literal quote may just introduce the company. For eligible
  single-role text, Muse can select a longer contiguous range. It must
  include the original quote and pass a separate role association check.
  Invalid or unrelated selections leave the old quote intact. This is
  still an excerpt. [Google’s description guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
  includes duties and qualifications. The [fragmentation report](https://github.com/google/langextract/issues/308)
  and [long-context research](https://arxiv.org/abs/2307.03172) motivate
  checking both whole inputs and local evidence.
- A separate isolated headless browser test checked two fictional pages,
  including recovery of the missing employer from the page text. It
  verified five generations and retained review warnings and a screenshot.
  This tested rendered capture separately from the real static comparison.

## Comparing changes in the workspace

[Teal](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications)
emphasizes keeping the original description when postings disappear.
[Huntr](https://help.huntr.co/en/articles/11479680-saving-jobs-to-huntr)
and [Simplify](https://help.simplify.jobs/help/articles/2140179-use-the-job-tracker)
also organize work around saved jobs. Here, finding different text leaves
the saved description in place. Readers can compare the versions, check
the page section separately and confirm a replacement. Both options
share a pending-write state within a comparison.

Two isolated browser runs used fictional jobs and current source assets.
The first exposed excessive spacing and an ambiguous order of actions.
The second added character counts and placed the main action directly
after the comparison. At 1,376 and 1,060 CSS pixels the versions appeared
side by side. At 920, 851, 390, 320 and 246 with enlarged root text they
stacked. Both versions scrolled to their ends. The second check confirmed
that reduced motion disables the reveal. All 204 UI test files passed.
These tests exercised the component with fictional data, not a live write.
Private runs were `versions-6wrxg6wh` and `versions-dhutp47l` under
`target/interface-review-fq1pl_uo`.

## Reproduction and resource limits

Repeat the [public observation](STRUCTURED_DISCOVERY_2026-12-28.md#repeating-the-observation)
once per URL with `WAYPOINT_OBSERVE_TEXT=1` and no peer digest. Confirm
permission, URL digest and expected identity independently. Run the exact
ignored test in a fresh private folder with the installed Muse profile.
Check for gaps before comparing the two private `spans=` lines. Keep
source, spans and receipts out of version control. The local baseline and
revised runs were `target/routes-64yy98dt` and `target/routes-dly5ju26`,
test executable SHA-256 prefixes `148855948379` and `918df56ccb5f`.
The focused Rust group passed 64 tests with 18 ignored. Browser traversal
passed 22 with one ignored. Explicit observations above ran separately.

An initial launcher demanded more available RAM than this host had and
stopped before inference. The measured runs used one shared Strata Glimmer
0.1.94 listener with Muse Glimmer 1.5 30B GSQ-RCO-IQ3_XXS, xhigh reasoning
and a 524,288-token ceiling. Workspace text can now use the existing
16 GiB Job tier when 22 GiB would exceed physical headroom after reserve.
The ceiling applies to owned processes. It does not cap the shared model.
See [runtime checks](../RUNTIME_SETUP.md) and Microsoft's separate definitions
of [Job limits](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information)
and [available memory](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex).
Minimum sampled available RAM was 12,201,783,296 and 24,833,720,320 bytes
respectively against a 6,830,538,752-byte reserve. A private cold engine
was not qualified here.

Keep R07 open. Compare duties, requirements and unrelated text on labeled
multilingual postings and nearby roles. Trace the same identity through
rendered capture, encrypted restart and comparison. Include changed URLs,
denials and closed listings before estimating transfer.

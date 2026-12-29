# When long listings lose requirements · 29 December 2026

## A selection problem and a model problem

The earlier [text comparison](TEXT_LISTING_2026-12-28.md) measured overlap
on one pair of pages. A more direct question is whether the job description
can retain an opening quotation and the entire requirements section.
A correct selection could still be rejected. The resolver accepted at most
12 segments and 6,000 bytes. Segmentation dropped pieces under 30 characters,
including the end of a posting. The input held 32,000 bytes.

We used the [frozen Lever feeds](POSTING_REPLAY_2026-12-28.md), checking
their full digests before each run. [Lever](https://github.com/lever/postings-api)
supplies an introduction and labeled sections. Following the [description
guidance](https://developers.google.com/search/blog/2021/11/improve-job-posting-description),
we graded complete requirements. We normalized the introduction and lists
in order, stopping at the first nonempty section headed Requirements or
What We Require, allowing a trailing colon. These labels exist only in
the test. Eighty rows lacked qualifying inputs. We gave the resolver the
first 100 bytes at a UTF-8 boundary and the best possible full range.
The test requires both that quote and the complete final section verbatim.

| Feed | Labeled / total | Previously possible | Previously lost end | Now possible |
|---|---:|---:|---:|---:|
| CoinsPaid | 7 / 11 | 6 | 0 | 7 |
| Palantir | 301 / 315 | 277 | 5 | 301 |
| Veeva | 807 / 869 | 764 | 21 | 807 |
| Total | 1,115 / 1,195 | 1,047 | 26 | 1,115 |

These are reachability checks. No model chose the ranges for this table.
The 26 lost endings are included in the 68 previously unreachable cases.
Repeated descriptions at different locations can appear more than once.
The test does not measure rendered text extraction, world coverage or the
proportion of jobs with genuinely complete descriptions.

We now use the existing locked Unicode segmentation library to locate
[sentence boundaries](https://www.unicode.org/reports/tr29/) and keep
byte offsets into the original text. We group short sentences to limit
prompt overhead. Long runs still split within the 500-byte segment size.
[Reports about text loss](https://github.com/langchain-ai/langchain/issues/7181)
and [separator handling](https://github.com/langchain-ai/langchainjs/issues/5151)
motivated exact readback checks. Offsets, the 30,000-byte save limit,
the original quote and a separate model judgment of the role association
all apply. The selected text stays marked as a partial excerpt. Arabic,
Greek, English and Japanese fixtures check the final short condition.

## Independent measurements

The opt-in Windows tests in [structured_sample.rs](../../apps/web_app/src/candidate_task/structured_sample.rs)
use the raw feed directory under the checkout target, board slug, provider
and SHA-256 from the original capture. The private baseline and revised
runs for `measure_requirement_reach` are `require-fzod0xqa` and
`require-eu5rcjfu`. Raw listings never enter the repository.

For `native_requirement_reach` we selected Veeva row 285 by length, starting
at zero. The first attempt stopped on a host memory guard. It provides no
model baseline. The revised on-demand worker ran Muse Glimmer 1.5 30B
GSQ-RCO-IQ3_XXS through Strata 0.1.94 with xhigh reasoning and the 524,288
token ceiling. The 6,233-byte sample ended with its requirements section.
We ran the same selector again after appending an unrelated fictional role
with spaces as in a normalized capture. Both selections returned the
exact 6,233 bytes. The second excluded the added 109 bytes. This exercises
the selector and association check only, with the title, employer and
initial quote supplied. Four completions were verified. The process took
57.6 seconds and terminated with the listener closed.

## Host limits

The failed attempt (`require-f2azizof`) reported a drop of more than
16 GiB in **system-wide** available memory. Peak Windows Job commit was
3,948,707,840 bytes. These measure different things. Windows reports
[available pages](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information)
across the system and [Job limits](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information)
bound committed memory for the process group. The observations cannot
attribute every byte to the model. [Community reports](https://github.com/ggml-org/llama.cpp/discussions/19883)
concern a different engine and provide no Strata measurements.

We removed the use of the Job budget as a second ceiling on changes in
whole-host physical memory. The Job cap, cold admission, free commit
checks, shared queue checks and minimum 10% physical reserve still apply.
The Python supervisor checks every 100 ms. Its private worker test covers
a large fall above the reserve, equality and one byte below the reserve.
In `require-jeaae5x0`, available physical RAM started at 28,520,734,720
bytes and reached a sampled minimum of 10,332,270,592 bytes. The reserve
was 6,830,538,752 bytes. Peak Job commit was 3,946,614,784 bytes. Sampling
cannot guarantee against spikes between measurements.


## Whole text through encrypted storage

Both cases call the production interpretation path with a normalized
employer and title header followed by the body. They supply neither a
section boundary nor a starting quote. They measure text processing,
not retrieval or browser capture. Paragraph indices are zero-based.

| Source | Required paragraphs retained | Identity | Encrypted reopen and repeat add |
|---|---:|---|---|
| French public posting | 0 / 5 | Failed | Not attempted |
| Greek fictional posting | 4 / 4 | Passed | Passed, one record |

* `native_text_sections` used Palantir snapshot row 104, hosted URL
  SHA-256 `29c149f78af645152ecaea10177a20c300b88b72d7ed1cf6eccc5ebef2a231fa`,
  employer Palantir, and lines 9, 11, 26, 27 and 28 of descriptionPlain.
  In `require-gf5bjlzu`, Muse classified a vacancy and supported the
  employer, but the joint title and employer comparison failed. No
  description survived from 7,761 bytes. There were four warnings,
  six verified completions, 165.22 seconds and 10,380,185,600 bytes
  minimum sampled free RAM. The combined assertion cannot distinguish
  which part of identity failed. Keep the case open. Record each
  identity check, range selection, association and omission separately
  before changing extraction or attributing a cause.
* `native_greek_sections` in `require-qgc0qj9s` retained all 1,040 bytes,
  including duties and the final short language requirement. There were
  two warnings, seven verified completions, 156.78 seconds and
  8,760,348,672 bytes minimum sampled free RAM. The encrypted record
  preserved the URL, title, employer and description. Adding it again
  returned the same identity.

Both workers stopped, listeners closed and temporary workspaces were
removed. The two samples have different lengths and provenance. They
cannot establish a language ranking or deployment readiness. Neither
case visited or submitted an application.

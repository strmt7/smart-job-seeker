# Finding the right application link on a crowded page

29 December 2026 · R07 · Windows development cases

The generic link menu used to trim the page before checking which links
belonged to the saved opening. Thirty unrelated links could hide every
candidate. A separate problem appeared when different batches each
proposed a choice. The first batch's first choice could outrank a better
one without a direct comparison.

The saved-job check now uses the [same inventory](../../apps/web_app/src/form_links.rs)
as the form menu, including exclusions for final actions. It checks
[ownership](EMPLOYER_LINK_OWNERS_2026-12-29.md) before the 30-link
ranking limit. A repeated destination cannot identify a unique anchor.
The [ranker](../../apps/web_app/src/link_rank.rs) compares nominees across
groups even when only two remain. The full inventory still has to fit
the browser's scan limit. The advice reports incomplete coverage.
Suggestions do not open links, change eligibility or authorize delivery.

## What ran

The [isolated check](../LOCAL_VISION_QUALIFICATION.md) uses
`--native-link-ranking` on [two fictional pages](../../apps/web_app/tests/link-ranking/).
Each contains two employers advertising the same title in different
cities. The other opening is closed. The expected URLs, target, status
phrase and sole correct suggestion are fixed outside the model. The test
checks the exact URL sequence before ranking and grades the returned
label. It compares a fresh read of the unchanged page with a reload at
the same URL. It never navigates to a suggestion.

| Private run | English, correct link 11 of 12 | Greek, correct link 1 of 3 |
|---|---|---|
| `career-native-wah2008b` | Correct status, but also suggested the general vacancy list. Failed. | Insufficient RAM for a second cold start. Unscored. |
| `career-native-6s731h75` | After clarifying what advances the application, correct status and only the intended link. | Correct link. The status check deferred to review. Failed. |
| `career-native-1rublpda` | Both readings agreed after the regional prompt change. Only the intended link. | Cold start refused again. Unscored. |
| `career-native-_ia3girr` | Correct status, only the intended link, unchanged page accepted and reload rejected. | Correct status, only the intended link, unchanged page accepted and reload rejected. |

The second run had eight valid structured responses. That did not
establish that all eight judgments were correct. The original trace did
not identify which regional condition failed. The revised test logs each
pass's category and evidence checks without logging the page text.
The instructions now distinguish a link from visible application fields
and preserve the original language of each quote. The two readings still
have to agree and cite the selected opening. Both use the same local
model, so they can share a mistake.

The fourth run reused the registered shared Strata listener with Muse
Glimmer 1.5 30B, HIP, xhigh and 524,288 maximum context. It had eight
verified responses and zero invalid responses. Both visual and text
readings agreed about the selected opening and supplied matching evidence
in both languages. The two image hashes matched the previous completed
pair. No non-read browser request was observed. This comparison changed
both the instructions and the serving session. It does not isolate a
cause for the prior Greek result or establish repeatability.

The separate `--native-link-owners` check (`career-native-xvg5upfe`)
passed 21 destination and two suggestion checks without a model.
The sparse cross-batch comparison has a deterministic regression test.

## Resource checks

The interrupted `career-native-fipg_re8` attempt was stopped when a
separate Strata process appeared during compilation. The owned tree
exited. The rehearsal worker recovered one interrupted browser profile
and retained none. The other project was left running. The registered
server proved suitable for reuse, but `career-native-dqrdoczl` was refused
before launch with 31,208,312,832 available bytes. The old launcher
always required 31,526,600,704 bytes on this host even for a warm server.
Neither attempt is a model result.

The launcher now accounts separately for the [Windows Job](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)
and [physical availability](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information).
When the 23 GiB private allocation would not fit above the 10% reserve,
it uses the existing 8 GiB browser and build limit only with the verified
shared service. The worker refuses private startup in this mode. The
receipt must also show a shared connection and an unclosed listener.
After an owned cold run the next test can wait for measured recovery.
No inference request is retried and no server setting changes.

## Matched controls on the same build

The [regional cases](REGIONAL_PAGE_EVIDENCE_2026-12-29.md) passed in
`career-native-dnvkfhzn`. Both below-fold openings were assessed
correctly with the complete root image. Both viewport readings were
uncertain. Six responses passed verification. The smaller client Job
peaked at 257,527,808 committed bytes. The separately owned server is
outside that number. The lowest available physical RAM reported by
the model clients was 20,984,541,184 bytes. Both cases used the same
verified shared listener and neither issued a non-read browser request.

The [single-opening controls](ROLE_PAGE_REVIEW_2026-12-29.md) caught a
regression in `career-native-q9wl0lxy`. The form passed. The listing
was identified correctly but its indirect application link was missed.
The test stopped before the closed vacancy. The stricter ranking prompt
only saw labels, addresses and form metadata. The employer's explanation
of how to apply was absent even though the separate page check could
see it. No model parameters changed.

### Reading the opening's own instructions

The revised browser observation retains native references to up to four
plain paragraphs under the matching heading. It reads the rendered text
after assigning ownership. For an ungrouped page the root heading must
match and there must be no other headed entries. For a card the selected
owner must be unambiguous. Marked location and employer fields are not
intended as prose. Anchors, form fields and nested markup are excluded
from paragraph extraction. The ranker receives this local context only
when the page has no detected fields. It is untrusted evidence. A changed
observation invalidates the suggestion. These restrictions sacrifice
coverage on richly formatted pages. They are not a general redaction
mechanism or proof of destination availability.

In `career-native-q_bzp501` the browser supplied the recruitment sentence
to the ranker but the indirect suggestion was still missing. The revised
prompt asks for plausible next steps, including preliminary stages, and
omits the example empty response. The structured response contract, URL
exclusions and all three existing grading criteria remain in force.

In `career-native-3bmrjefq` all three controls passed, including an
additional assertion on the presence of that sentence. The listing
suggested only the registration route among three candidates. The form
and closed vacancy each had a corroborating text check. Six responses
were verified on the existing shared server under the smaller Job limit.

The two crowded pages passed again in `career-native-rk_2cgx6` after
the change. All 15 eligible links were examined, the suggestions were
exact, both independent text checks agreed with the images, both reloads
invalidated old suggestions and no non-read request was observed. Eight
responses were verified on shared Muse. The client Job peaked at
279,535,616 committed bytes. The engine is outside that Job.
The earlier regional comparison exercised the unchanged status reader
before the extra link context was added. It does not evaluate links.

The final `--native-link-owners` run (`career-native-pxk1a54n`) passed
all 23 checks. Five browser ownership unit tests and 72 focused web
tests passed, with 35 opt-in web tests outside the focused run. The
model, UI launcher and private rehearsal memory selections passed
80, 10 and one Python test respectively. Formatting and Clippy with
warnings denied passed on the affected packages. These are targeted
results, not the full workspace or installed release matrix.

The closing host audit found no project processes, startup entries,
services or scheduled tasks. Windows recorded 60 matching AppContainer
rule additions and 60 removals over the session. The shared server
remained available. Telemetry showed one serving slot, up to two
waiting requests and zero total reservations at that check. This was
reuse of an external listener, not a simultaneous multi-client load test.

## Limits and next comparison

The [W3C guidance](https://www.w3.org/WAI/WCAG21/Understanding/link-purpose-in-context)
links a destination's meaning to its context. [Mind2Web](https://arxiv.org/abs/2306.06070)
motivates filtering before model selection and testing unseen sites.
[Research on order effects](https://arxiv.org/abs/2608.03091) in another
ranking task motivates reversing the candidate order. It does not measure
Muse on job applications. Freeze new employers, ties within one city,
multiple plausible starts, no correct answer, reversed order, mixed
scripts and changed destinations before measuring transfer. Score the
page, destination, human intervention and resulting packet separately.

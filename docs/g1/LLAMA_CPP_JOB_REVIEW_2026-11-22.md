# Native duplicate review and listing contact advice

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The selected llama.cpp runtime now reviews potential duplicate vacancies,
compares a selected pair and classifies email addresses found in a saved
listing. These workers use the standard 65,536-token context, 4,096-token
completion budget and 300-second request deadline. The duplicate search has
a 15-minute workflow deadline and supports Stop during an active request.
The legacy engine and its comparison fixtures remain available.

Duplicate search still chooses candidates from the existing index or the
explicit all-jobs page. It checks the current listing evidence before
writing each pending pair. The source digest covers the complete listing
text, canonical URL and remote flag. AI comparison is advisory. An explicit
decision at the current pair revision controls which listing can proceed.

Typed responses constrain the duplicate and contact tasks. The application
checks model-selected candidate identities and quotes against the exact inputs.
Contact advice checks a decisive first classification with a separate prompt
on the same model. Missing or conflicting evidence goes to review. The result
carries the runtime receipt after verified cleanup.

## Fixture results

The owned Windows app used llama.cpp `b12631`, the reviewed Qwen 3.8 27B
`UD-Q3_K_XL` weights, `Vulkan0` and the advertised `xhigh` effort. The
adapter requires a separate native reasoning response and checks token usage
and the stop reason before accepting structured output.

Four fictional listings supplied three candidates for one target. The model
flagged the recruiter mirror with a changed title and employer. Both ads
shared a requisition and described the same instrument and work. The model
examined all three candidates and left the two different jobs separate. All
four excerpts from search and comparison matched the frozen descriptions.
Search took 67.112 seconds and comparison took 77.984 seconds.

The pending pair held both listings at the local application-preparation
gate. Comparison kept the decision pending. The app rejected a decision
with the wrong revision, accepted the fixture's explicit review decision
and made the earlier comparison stale. After restart, the preferred listing
passed the duplicate check and the alternate remained held. The reopen
check used the same app binary and started zero model processes.

A separate fictional listing contained three contact addresses. The result
identified the application and accessibility addresses with exact supporting
quotes and agreement on the second prompt. The address without a stated
purpose remained uncertain. The address-free listing refused the contact
task before model startup. The three-contact check took 216.053 seconds.

Stop was requested after the duplicate search had generated 20 tokens. A
request for the wrong task was rejected. The correct request returned a
terminal result in 2.945 seconds after the owned runtime exited. All three
candidates remained unexamined and no duplicate flags were saved.

## Build and host observations

The Windows build, formatting and warnings-denied Clippy passed. Focused
tests passed 45 duplicate tests and four contact tests, with 13 and two
ignored respectively. The workspace passed 1,538 tests with 659 ignored.
The build receipt and the independent grade covered the same 758 source
paths. The tested app SHA-256 was
`def2cbf23f98345721818f908ae8a00ccf59056771246712c0dd7da6e775b7ee`.

Workspace state, storage status and history each returned 26 responses
during model work. Their maximum sampled times were 30.67, 26.01 and
25.15 ms. The lowest sampled available host RAM was 12.23 GiB and peak
app Job commit was 16.62 GiB. Both owned process trees drained, their
listeners closed and their temporary runtime profiles were removed. After
the controllers and observers exited, the closing snapshot showed 30.76 GiB
available, no matching processes, startup entries or scheduled tasks, and
no resident models in the shared Ollama service. The Windows service query
was unavailable. A read-only registry check found zero matches among 889
service image paths and 241 service DLL paths, with four inaccessible keys.
The firewall log recorded zero new event 2099 entries during the check.

The fixture used the local workspace and fictional records. It sent zero
applications or emails. The result covers one successful search and compare
pair, one contact fixture and one interrupted search. Broader duplicates
and contact accuracy, long-context quality, sustained host behavior and
matched workflow equivalence with Ollama remain open.

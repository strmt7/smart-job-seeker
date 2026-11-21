# Structured history role choices, 2026-11-21

The career-history prompt and evaluator both supported explicit completed
ranks and questions about a verified role on a preceding page. The JSON schema
sent to the local runner for the first classification allowed only current,
latest completed, generic and null record roles. The schema for classifying a
whole history section likewise omitted completed ranks. Ollama uses the schema
passed in `format` to constrain the response.
[Ollama structured output documentation](https://docs.ollama.com/capabilities/structured-outputs)

Both schemas now allow the completed ranks from 2 through 40 for employment
and education. The per-field schema also allows the two verified-relative role
choices. The existing resolver still requires a matching verified section and
checked dates for a relative answer. Every value still needs its independent
semantic audit, current native control identity, visual checks and readback.

## Baseline and format checks

On the earlier frozen two-page rehearsal, Qwen first classified the
second-most-recent completed role as current. On the next page it classified
the role before that one as latest completed. The answer audit withheld both
initial proposals. Classification rechecks recovered both questions and
repeated the audits. The full run took 1,164.304 seconds, with eight history
model calls across the two pages and two verified entries at final review.

The revised formats passed 160 vocabulary and boundary checks, including both
history types, legacy choices, nullability, the limits on completed ranks,
and rejection of malformed ranks. The workspace passed 1,518 tests with 656
ignored. Warnings-denied Clippy and the Windows build passed.

## Matched replay

The same frozen two-page case ran against Qwen 3.8 27B, Ollama 0.40.17,
65,536 context tokens, Q8 cache and `xhigh` at the original 1,200-second
deadline. The first classification on each page returned the supported role.
The first page used `employment_completed_rank_2`. The second used
`employment_before_previous_section` after the destination bound the verified
earlier role. Both independent answer audits returned `supported`.

| Measure | Original | Revised |
| --- | ---: | ---: |
| Correct first classifications | 0/2 | 2/2 |
| Classification rechecks | 2 | 0 |
| History model calls, including audits | 8 | 4 |
| Verified entries | 2/2 | 2/2 |
| Declared final review reached | Yes | Yes |
| Controller seconds | 1,164.304 | 1,147.694 |

The history model calls took 654.633 seconds in the repeat and 629.230 seconds
in the baseline. Longer reasoning offset the reduction in calls. A latency
improvement remains unqualified.
The separate section classifier was covered by the vocabulary and workspace
checks. The two-page replay exercised the per-field classifier. The prior
four-field wizard's short-deadline failure and normal-deadline pass remain in
the [original verification](VERIFIED_HISTORY_ACROSS_APPLICATION_PAGES_2026-11-21.md).

The changed run had zero incorrect, unverified, unexpected or unbound
entries and no false-ready result. The isolated headless workload reached
review without an external application submission. The minimum sampled
available RAM was 12.62 GiB. The owned process tree peaked at
13.37 GiB of committed memory. Windows boot time stayed the same. The final
audit found no matching processes or persistent registrations and no shared
resident model. No new firewall event matched the tested runtime.

| Private evidence | SHA-256 |
| --- | --- |
| Original matched-case grade | `c43667140ac95afb549dd804859bbc407448f4c6db5ba0cb3039780b4ce507ab` |
| Revised matched-case grade | `f81ac717d657a9bdd8a6888e798502508d72e80f1355bac64d5bb047b2e4ee61` |
| Revised native result | `82b89649e4ac8e2f008c50e95468311a7b38762e2489a47ea647580899157e08` |
| Schema vocabulary checks | `fd68a57d496e9a4a8d87bdd22883a9c7dd38185c1933826620b6a4a4ece0c319` |
| Windows workspace checks | `ca1aa3e149bfb8cabf49f5e469861cb24632d999fc0a9190b3c6985910a912b1` |
| Final host snapshot | `94c829aa5662948185f3bc6757b4cba81f3d40611554a74b98ef369feaa59865` |
| Ollama structured output page extraction | `59b28cc9ede779f07bf3c85dff1536d36240a4f5bbb2df9febb08ff0f65b6afe` |

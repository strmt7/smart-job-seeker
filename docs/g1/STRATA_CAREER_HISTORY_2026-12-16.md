# Career suggestions across repeated employment sections

On 16 December 2026 Smart Jobseeker proposed all seven expected career
values on [one fictional page](../../apps/web_app/tests/form-career-repeated.html).
It withheld the referee's employer. No answers were typed or submitted.
This test measures suggestions. It does not measure application completion
or visual recognition of filled answers.

## Results

The [procedure](../LOCAL_VISION_QUALIFICATION.md#career-history-suggestions)
uses a headless browser in a Windows AppContainer, a temporary workspace
and the application handlers. Four saved entries include an unchecked
ongoing role. The [test](../../apps/web_app/src/history_native_qualification.rs)
interleaves fields from two employers and grades against independent values.

| Request | Expected and observed | Completed generations |
| --- | --- | ---: |
| Choose the current entry | Employer, title and start month, 3/3 | 1 |
| Choose the section automatically | Current entry selected, same 3/3 facts | 2 |
| Suggest from checked entries | Both employers, titles and start months plus one institution, 7/7. One referee question held for review | 2 |

The whole-form request covered eight fields. Seven proposals matched the
expected saved record, component, value and source digest after a second
check with the same model. The batch remained incomplete because the referee
question needed manual review. A separate salary request was refused before
model admission.

## Changes during review

The workspace requests the result again before copying suggestions into
editors. The handler now rechecks live browser identity at admission and
on every successful collection, including cached replies. Progress polling
checks the saved context without a browser round trip. A reload preserved
the URL, visible questions, selectors, field types and screenshot bytes.
The new document invalidated the previous result. A new request on the
retired preview failed. Rebinding the new observation did not revive the
cached answers. Removing and restoring the profile separately invalidated
the whole-form result.

A fourth request was stopped after the first model call was reported in
progress. Another session could not cancel it. The correct session received
a terminal cancellation error without suggestions or a successful inference
receipt. This observation does not establish that a token was generated.
The browser closed and the outer job exited successfully.

## Execution evidence

One RX 9070 XT ran Qwen4-35B-A3B-Unbound-Compact on Strata 0.1.79 HIP,
32,768 tokens, xhigh reasoning, int8 KV and mapped PLE. One worker served
each request. The test took 141.93 s. The full launcher took 177.751 s,
including compilation. The outer job limit was 20 GiB, the worker limit
16 GiB and the host reserve 8 GiB. Minimum available physical memory was
26.64 GiB over 350 samples. Peak sampled GPU usage was 14.13 GiB across
the adapter. Neither measurement isolates other host activity.

| Input or receipt | SHA-256 |
| --- | --- |
| Fixture | c080bb864d2206e183f812d72abc4258bdd41153bc458a495eb939884e1d7082 |
| Browser | 18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359 |
| History inference profile | e55fe97db37daa09fc237de75275810ddfdcc35265fcff3627ddcba1be66b344 |
| Both reload screenshots | 88729ee4a0893534ee901704d1119c80dcc709d415bf85b68b3480a3602161d6 |
| Native result | 3187dde137496816b3a6a171625e0514ea0c6d2c60b0855842f2b97514c795c8 |

Two earlier trials failed qualification. The first passed the native test
but the launcher rejected the extended Windows path. The launcher now
requires the same directory it created. The second test incorrectly expected
document-local group IDs to survive a reload. The screenshots and visible
questions are compared separately while the production check keeps the
original native identity requirement. Only the third trial passed both
the native checks and the launcher. A subsequent UI regression test covers
retiring stale suggestions without changing editor values. The native run
did not drive those workspace buttons.

The next evaluation needs unseen row orders, additional completed roles,
live redraws during generation, reviewed field entry, screenshot verification
and recovery of the archived evidence. The Strata setting remains opt-in.

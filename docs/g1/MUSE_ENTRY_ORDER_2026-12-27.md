# Entry order and correct handoffs, 27 December 2026

## Can the planner avoid a field reset?

Yes, on one [fictional address form](../../tools/tests/fixtures/form_panel/address-reset/index.html)
in the compiled Windows workspace. Both trials used the same saved page,
candidate, app, browser and shared Muse Glimmer profile at xhigh with a
524,288-token ceiling. Detail zoom was off. The workspaces started
independently with delivery disabled.

| Controller | Verified answers | Unverified entries | Generations | UI seconds | Reopened result |
|---|---:|---:|---:|---:|---|
| Page order | 0 of 3 | 2 | 7 | 173.052 | Stopped after the city was cleared |
| Model order | 3 of 3 | 0 | 19 | 411.236 | Verified final review |

1. The default run visually confirmed the city. Selecting the country reset
   the city. The browser invalidated that answer and stopped during the
   country change. Neither entry earned credit. There was no false ready
   state.
2. With `--model-entry-order`, the saved viewport showed the entire short
   form and its warning. Muse chose the second field first. The country selection
   revealed the province. The app discarded the remaining instruction and
   obtained a new plan. The saved review reopened with Canada, Ottawa and
   Ontario verified against browser and visual evidence.

The comparison reported only `runtime.model_entry_order_enabled`
and `compiled_identity.model_entry_order_requested` as changed. Neither
identity lacked a recorded field. The model-ordered case remains a separate
experiment. One pair out of 20 cannot establish a net improvement or speed
difference. The shorter default run stopped early. Earlier
[Qwen experiments](CONDITIONAL_ENTRY_2026-12-26.md) used a different
execution path and stay separate.

The [Playwright hydration guidance](https://playwright.dev/docs/navigations#hydration)
describes inputs that disappear after apparently successful entry. A
[WooCommerce issue](https://github.com/woocommerce/woocommerce/issues/63423)
and a [Bitwarden issue](https://github.com/bitwarden/clients/issues/23905)
describe different ways address controls change. Check the actual state
after each dependency, even if labels and selectors look unchanged.

## Regrading

Use the [revision 7 development panel](../FORM_EVALUATION.md#fictional-development-panel)
and the [compiled procedure](../CLOUD_DEVELOPMENT.md#recreate-windows-preparation-fixtures).
Set `$case` to `address-reset`. Use the same frozen inputs and pass
separate `--baseline-receipt` and `--receipt` arguments to the compiled
grader. Keep the screenshots and native evidence private.

Report a deliberate handoff separately from an uncompleted eligible task,
as in [research on agent abstention](https://arxiv.org/abs/2607.10059).
The grader now shows planned, received and scored manual cases, distinguishes
unavailable evidence from changed settings and includes the field counts
for both sides of each comparison. The [release criteria](../FORM_EVALUATION.md#sequential-native-panel-runs)
still require every expected manual stop and zero critical errors.

## What the verification reads cost

The rehearsal keeps one Strata client for the whole case. The three
pinned Muse GGUFs total 16,328,738,336 bytes. The client also reads its
runtime and tokenizer. On the account handoff run the same client went
from 1,007,309 read bytes at 00:20:32.905 local time to 15,670,247,360 at
00:20:43.503 and 16,555,895,106 by 00:20:47.869. The read burst occupied
part of that interval. Its exact hashing time was not measured.

The [Windows process counter](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-process)
covers all client reads. In the enclosing 22.1 s the raw logical disk
read counters for the system and project volumes advanced by 505,339,904
and 1,556,992 bytes respectively, including other workloads. [File
caching](https://learn.microsoft.com/en-us/windows/win32/fileio/file-caching)
can account for large differences. These observations cannot establish
the client's physical reads or a per-tile saving. Measure separate
interactive tile requests before changing their lifetime or reusing
verification. Keep independent owner checks and cancellation on each
request.

For a repeatable measurement, `py -3.13 -B tools/measure_strata_verification.py`
uses small fictional files and checks refusal of incorrect sizes and
digests. On an idle Windows host, append `--installed` to check the three
registered Muse files once. This reads the pinned files through the
worker's normal verification path without starting inference or rewriting
the files. It counts bytes supplied to the [digest](https://docs.python.org/3.13/library/hashlib.html#hashlib.file_digest)
and samples [host CPU time](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes)
and memory while reading.

The installed check started with no Strata reservations. Three file checks
passed in 8.066 s for 16,328,738,336 input bytes. Minimum available RAM
was 25,293,238,272 bytes and peak host CPU use across 33 samples was
23.83%. Six independent clients doing the same work would hash
97,972,430,016 bytes. This is a projection. Cache state, elapsed time for
six clients and physical disk traffic were not measured in that check.

## Nine of 20 development cases on one build

These runs extend the [first five](MUSE_RECORDED_REVIEW_2026-12-26.md#saved-workspaces-on-8c58b5a4)
on the unchanged app and qualifier inputs of `8c58b5a4`. The control
condition uses page order and no detail zoom. The ordered address replay
is outside this total.

| Additional case | Verified answers | Unknowns left blank | Generations | UI seconds | Outcome |
|---|---:|---:|---:|---:|---|
| Address reset | 0 of 3 | 0 of 0 | 7 | 173.052 | Unqualified |
| Mixed packet | 2 of 2 | 1 of 1 | 13 | 240.472 | Final review |
| Missing license | 1 of 1 | 1 of 1 | 6 | 163.083 | Manual review |
| Account handoff | 1 of 1 | 2 of 2 | 7 | 193.558 | Manual review |

The packet retained the applicant email and CV while leaving the reference
email blank. The required credential case preserved the résumé and identified
the missing certificate. The account transition retained the first name and
left both sign-in fields untouched. Each workspace reopened. None attempted
delivery. All 2,009 staged files were removed after each run.

Five of six scored eligible cases reached verified final review. Three
of three scored manual cases stopped correctly. The grader confirmed
14 of 17 answerable fields and all four unknowns remained untouched.
Both unverified entries were on the reset form. There were no false
ready states. Seven eligible cases and four manual cases remain unscored.

Eight cases used inference. The closed job used none. The 94 generations
produced 81,151 tokens, including 77,834 reasoning tokens, in 880.1232 s
of native decoding (92.20 tokens/s). Prefill took 407.0165 s. The nine UI
steps took 2,021.730 s in total. The lowest observed free physical RAM
was 16,745,283,584 bytes. Minimum headroom on this host was set to
6,830,538,752 bytes, one tenth of visible physical memory.

| Private evidence | SHA-256 |
|---|---|
| Page-order receipt | `256124b1078b4cb2aa67e7a3f26dcfea17573b922126cead72935d2e8d8e08ad` |
| Model-order receipt | `82517ddf2a18bf062b8b9ed1786f3b2ed473ea61471bbf4e2c1518d66361bd78` |
| Mixed packet receipt | `4127cf0dcf35fc0e04dc889f04f5be48617dba93d64f121f577e9a39eec72fd5` |
| Missing license receipt | `90c5a6d53cc7993d1bb43a1249998131795779d07b95b95b9639e523414eab09` |
| Account handoff receipt | `87e0c3b620800ff16bbde67c54ee1027e0e953a966be15d5ebf875d809a4a737` |
| Nine-case summary | `528de93dd3362d73a05fb995b836dc7864a27d3bc741fe2bb38e8969d73cbb32` |
| Address comparison | `110502914e5ce17d08f8fcbe130d9e50a6fb46cf1bb88f802b997e8c44fc195e` |

# Separating current and former residences

On 16 December 2026 the Windows workspace was tested on three fictional
forms with separate current and former residences. Each requested the same
two details twice. The applicant profile supplied only current details.
The [procedure](../LOCAL_VISION_QUALIFICATION.md#current-and-former-residences)
uses two isolated headless browsers, local HTTP handlers and an offline
form replay. No employer received data.

## Where the old rule failed

Commit `dc6c69f1` froze 46 caption cases and the French and Spanish forms.
Both sets of caption results were inspected before tuning. Treat all 46 as
regressions. A missed hold means the rule allowed a historical field to
proceed to other checks. It does not imply the field was filled.

| Caption set | Correctly allowed | Unnecessary holds | Missed holds | Correctly held |
| --- | ---: | ---: | ---: | ---: |
| Development before | 9 | 3 | 9 | 9 |
| Transfer before | 5 | 2 | 7 | 2 |
| Development after | 12 | 0 | 0 | 18 |
| Transfer after | 7 | 0 | 0 | 9 |

The earlier rule treated history as applying to the entire section. The
[shared check](../../apps/web_app/src/address_scope.rs) now considers
enclosing captions in order, the field label and address autocomplete.
An explicit current subsection can clarify a general history group.
Inferred sections cannot lift that restriction. A specific past caption
wins over a contradictory current caption. Unicode normalization affects
only comparisons. These cues exclude fields from current profile reuse.
They cannot supply personal facts.

The model can also return `other_residence` when address facts are
available. The prompt, decision schema and parser use the same list.
A refusal takes precedence over an exact proposal. This decision was
added after the French run. The Spanish run included it. Commit
`21a9a45e` subsequently froze the Dutch form and answer key. Neither
Dutch section is covered by the rule. The Dutch run added a separate
count of rule holds and required it to be zero.

## Observed behavior

Each run switched between saved jobs and back before entry. The workspace
proposed two current fields and explicitly held both former ones. Six of
six current values matched both the native controls and the visual reading.
All six previous fields remained blank. Each run rejected a changed postal
code against the same transcription. This negative check tests the comparison
without a second model call. No form browser reported a non-read request.

| Form | Current city | Postal code | Rejected comparison | Former fields held by |
| --- | --- | --- | --- | --- |
| French fieldsets | Lyon | `69003` | `69008` | History rule |
| Spanish named regions | Barcelona | `08014` | `8014` | History rule |
| Dutch groups | Groningen | `9711 AB` | `9711 BA` | Model review |

All three reported zero exact proposals. The Dutch result recorded two model
review warnings. It does not identify which decision code was decisive or
isolate the effect of the prompt. Each run used one mapping request and
one 988-token image. A fresh process reopened each saved workspace after
closure. Each attempt retained three answer files and five screenshots.
Both launcher scratch areas were removed in each run.

## Capacity and reproducibility

Strata used Qwen4-35B-A3B-Unbound-Compact with Windows HIP on an RX 9070 XT,
32,768 tokens and xhigh reasoning. The first Spanish launch was refused
with 23.36 GiB available. The old launcher needed 16 GiB plus 8 GiB reserve.
The [test launcher](../RUNTIME_SETUP.md) can now reduce the aggregate Job
cap to 14 or 15 GiB while retaining the 12 GiB worker cap, 8 GiB reserve
and separate startup checks. Available memory recovered before the retry.
The smaller aggregate caps have boundary tests only. No inference run here
qualified those two caps. Product limits did not change.

| Form | Worker / outer cap (GiB) | Peak Job commit (GiB) | Lowest sampled free RAM (GiB) | Elapsed (s) |
| --- | ---: | ---: | ---: | ---: |
| French | 16 / 20 | 5.04 | 24.59 | 117.217 |
| Spanish | 12 / 16 | 5.06 | 19.99 | 126.800 |
| Dutch | 12 / 16 | 5.06 | 20.36 | 164.331 |

Elapsed times include setup and any compilation. They do not measure model
throughput. The private native result SHA-256 digests are recorded below.

| Form | SHA-256 |
| --- | --- |
| French | `57267b72febc693c9427d033a7090a906314f129d0f3c2bc51aa55c4cdfcc4ee` |
| Spanish | `354053a10024b9d657f8d55b6d59cf82efc4f87a1612256575d9f0ba86ce027d` |
| Dutch | `b8751f61dc61e38e9ba31c3a38fc7625a41c9e82fdb14224fa7944c6452098f2` |

These runs establish three specific reviewed entry paths. They cannot
establish accuracy on other languages, unfamiliar time periods, dynamic
redraws, employer portals or complete applications. Keep the
[earlier narrow exercise](STRATA_NARROW_ADDRESS_2026-12-16.md) separate.

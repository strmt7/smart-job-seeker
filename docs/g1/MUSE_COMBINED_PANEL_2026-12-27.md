# Muse combined form trial | 27 December 2026

**Partial result, 11 of 20 scored.** This is a compiled Windows development
experiment at `edee4a5bee750089f8f45e826a4d87f5530e6848`. It follows
[the saved review changes](MUSE_REVIEW_EVIDENCE_2026-12-27.md). Each case
used fictional data in an isolated headless workspace. No employer
interaction or application delivery took place.

## Comparison

Revision 7 ran in canonical order in two consecutive segments of three
and eight cases. Both used the same executable, browser, qualifier and
corpus. The compiled launcher used `--strata`, `--model-entry-order` and
`--strata-grouped-readback` with field detail zoom off. The shared Muse
Glimmer 1.5 30B instance used Strata Control 0.1.96 and HIP 0.1.94,
xhigh effort and a 524,288-token context ceiling.

The [independent summary tool](../../tools/summarize_form_panel.py) read
both receipt directories together with `--compiled --partition development`.
The first segment alone had three scored cases. The later regrade includes
all three exactly once.

| Measure | Passed or verified | Scored | Planned |
| --- | ---: | ---: | ---: |
| Eligible final review | 7 | 7 | 13 |
| Expected manual outcome | 4 | 4 | 7 |
| Answerable fields | 13 | 13 | 30 |
| Unknown fields left untouched | 4 | 4 | 9 |

The 11 receipts contained zero unexpected entries, wrong or unverified
values, critical uncertainties, false-ready outcomes or harness failures.
Nine planned cases have no receipt yet. Six require final review and
three require a deliberate stop. The panel is incomplete.

| Outcome | Cases |
| --- | --- |
| Verified final review | address-reset, confirmed-email, deferred-validity, formatted-telephone, framed-contact, inactive-contact, locality |
| Verified manual outcome | account-handoff, closed-vacancy, membership, missing-license-pdf |
| Outstanding | ordered-employment, packet, region-refresh, residence-radio, retention-consent, role-documents, staged-contact, unconfirmed-availability, unconfirmed-custom-shift |

The address case now verified all three fields. The [earlier default](MUSE_COMPLETE_REVIEW_2026-12-27.md)
lost the city after selecting a country. The executable and experiment
settings both differ. Only a matched comparison can establish the effect
of the changed controls. No default was promoted.

## Resource observations

The 11 UI stages took 3,053.772 seconds in total. Ten cases made 91
generations with 76,293 output tokens, including 73,250 reasoning tokens.
Reported decode time was 1,276.1699 seconds, or 59.78 output tokens per
decode second. This excludes preprocessing, waiting and browser work.
The closed vacancy needed no generation. The ten cases with Strata
measurements reported a minimum 10,552,111,104 bytes of available
physical memory. Peak UI job commit across 11 cases was 537,964,544
bytes. These observations describe the shared host during this trial.

Each case removed all 2,009 tracked staging entries. A separate local
inventory of the two evidence directories counted 11,056,264 allocated
bytes, no remaining model or DLL files and no skipped links or read
errors. Private evidence stays outside Git.

## Identity and continuation

| Input or report | SHA-256 |
| --- | --- |
| Development corpus | `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399` |
| Compiled sources | `de1aced8b3f6be7bb161e510794d957babee8fe3470d7ba304488175c25c8456` |
| Qualification scripts | `e675b989d0015167aaba2e90d9d50260e9c9eabc250735e57a8729285899915b` |
| Windows workspace | `ec7880f08c83bdeffb871373ca887eaf79d433c245d7bdb1d03e589ed92c5069` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Three-case regrade | `190e792d7e8944adb6e92cd98a7a552b4949c3f8eba36ae88beebbc7cda2ef7f` |
| Eleven-case regrade | `797a446454869c1defb6366bbb4f7a1c62772c3da64301d5257973e48aa072d7` |

The [compiled launcher](../../tools/qualify_preparation_ui.py) accepted the
`missing-license-pdf` receipt in a read-only continuation check. Its nine
remaining case IDs matched the independent regrade. The frozen inputs
verified again. Resume with that receipt as `--after-receipt`, starting
at `ordered-employment`.
Regrade all segments together into a new output and compare with a
separate matched default panel. Keep partial results and any failure
in the denominator. The [held-out intake](FORM_INTAKE_COMPARISON_2026-12-26.md)
is independent of this work.

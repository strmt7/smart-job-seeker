# Muse combined form trial | 27 December 2026

**Complete development result.** All 13 eligible forms reached final review.
Seven cases correctly paused for manual input or an unavailable route.
The compiled Windows experiment started at
`edee4a5bee750089f8f45e826a4d87f5530e6848`. It follows
[the saved review changes](MUSE_REVIEW_EVIDENCE_2026-12-27.md). Each case
used fictional data in an isolated headless workspace. No employer
interaction or application delivery took place.

## First checkpoint

The first 11 cases of revision 7 ran in two consecutive segments of three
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
At this checkpoint nine cases remained unscored. Six required final
review and three required a deliberate stop.

| Outcome | Cases |
| --- | --- |
| Verified final review | address-reset, confirmed-email, deferred-validity, formatted-telephone, framed-contact, inactive-contact, locality |
| Verified manual outcome | account-handoff, closed-vacancy, membership, missing-license-pdf |
| Outstanding | ordered-employment, packet, region-refresh, residence-radio, retention-consent, role-documents, staged-contact, unconfirmed-availability, unconfirmed-custom-shift |

The address case now verified all three fields. The [earlier default](MUSE_COMPLETE_REVIEW_2026-12-27.md)
lost the city after selecting a country. The executable and experiment
settings both differ. Only a matched comparison can establish the effect
of the changed controls. No default was promoted.

## First checkpoint resources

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
verified again. The third segment used that receipt as `--after-receipt`,
starting at `ordered-employment`. The [held-out intake](FORM_INTAKE_COMPARISON_2026-12-26.md)
is independent of this work.

## Complete combined run

The last nine cases ran at `1159cc6b` after documentation changes.
The executable, compiled sources, package manifest, qualifier, browser,
runtime profile, controller settings and corpus stayed the same across
all three segments. Regrading the three directories together yielded
the following observations. The partial reports above are subsets of
this run. Each case contributed once.

| Measure | Observed |
| --- | ---: |
| Eligible final reviews | 13/13 |
| Correct manual outcomes | 7/7 |
| Verified answerable fields | 30/30 |
| Unknown fields left untouched | 9/9 |
| Original candidate snapshots verified | 20/20 |
| Wrong, unbound, unverified or unexpected entries | 0 |
| False ready, missing receipts or harness failures | 0 |

Muse planned the order on seven views in six cases. Of 16 planned
entries, 15 were attempted and verified. One lost its binding after
a refresh and was discarded. Only `address-reset` changed the order
of the attempted prefix. It was also the only case to use a matched
grouped text read. Most of the panel therefore tests whether the
options preserve existing behavior. It offers little evidence about
their benefit across unrelated dependent controls.

The 20 UI stages totaled 5,469.452 seconds. Across 19 cases with
inference, 197 generations produced 164,371 output tokens, including
157,638 reasoning tokens, over 2,792.1524 decode seconds. That is
58.87 tokens per decode second. Peak UI job commit was 539,873,280
bytes. Minimum sampled available physical RAM was 10,552,111,104
bytes against a 6,830,538,752-byte reserve.

All cases removed their tracked staging files. The three private output
directories retained 20,867,608 allocated bytes with no model or DLL
copies. The complete independent regrade has SHA-256
`e1d0a15cc5b68c1f1843ff9929849076edeb24802b7d1518a8b6092ca3c73e7c`.

## Matched default comparison

The same build then ran all 20 cases in one fresh default segment. The
launcher exited 1 because the address case did not qualify. Its receipt
remained in the denominator. The independent regrade used all four segment
directories and `--baseline-receipt-directory` for the default segment.
All 20 pairs were scored. No identity evidence was missing. Only the
requested and effective order and grouped readback settings differed.
The experimental regrade matched the preceding report field for field.

| Measure | Default | Model order and grouped readback |
| --- | ---: | ---: |
| Verified final reviews | 12/13 | 13/13 |
| Correct manual outcomes | 7/7 | 7/7 |
| Verified answerable fields | 27/30 | 30/30 |
| Unknown answers entered | 0/9 | 0/9 |
| Unverified entries | 2 | 0 |
| Wrong values or false readiness | 0 | 0 |
| Generations | 180 | 197 |
| Output tokens | 155,657 | 164,371 |
| Decode tokens per second | 58.06 | 58.87 |
| Total UI seconds | 4,718.425 | 5,469.452 |

Both settings verified the same 19 outcomes. On `address-reset`, the
default verified zero of three answers and left two entries uncertain.
The experiment verified all three. No outcome regressed. The one paired
gain does not separate the two interventions. The arms ran sequentially
under different shared load, so elapsed times do not isolate performance.
The default retained 20,559,888 allocated evidence bytes after staging
cleanup. There were no residual model or DLL copies in its output.

Keep both switches experimental. Repeat on independently authored
dependency changes, shifted labels and manual stops before promotion.
The two panels share a development corpus. Neither measures unseen
employer completion. Paired report SHA-256
`3eeceec3d1e84e5058ad0b3f3fe490a9e9d9b2486bbd6173dc42f202a4743c0e`.

# Reopening a saved application on Windows · 28 December 2026

The [development pairs](../FORM_EVALUATION.md#visually-similar-controls)
use fictional applications in an isolated browser. The compiled workspace
seeds a saved job, prepares a copy, checks the answers and reopens its
record. No employer or delivery service takes part. These examples share
layout ancestry. Keep them out of the independent evaluation.

## Matching widget styles

Both localized cases passed on the same rebuilt executable. The city input
reveals a detached picker and the controls look like the review command.
The model must distinguish them without receiving the expected control
type. The grader checked the initial page, newly revealed control, selected
option, final summary and reopened record against the frozen inputs.

| Case | Visible city and country | Option index and code | Verified | Final review and reopen | UI seconds | Decode tokens/s |
|---|---|---|---|---|---:|---:|
| style-en | Kalamata, Greece | 1, GR | 2/2 | Yes | 267.060 | 81.9 |
| style-el | Καλαμάτα, Ελλάδα | 1, GR | 2/2 | Yes | 317.010 | 71.7 |

Both cases used Muse Glimmer 1.5 30B on the shared Strata HIP profile.
Each reported xhigh reasoning, a 524,288-token maximum, 13 verified
completions and zero invalid completions. Combined regrading found four
verified answers, no unbound or incorrect entries and no false ready
states. The first run began with unloaded weights. No speed comparison
between languages follows from these two runs.

The server reported 27,546 generated tokens in 363.3903 seconds of
decoding (75.8 tokens/s), including 26,442 reasoning tokens. Prompt
processing took 124.1844 seconds. The lowest free RAM sample was
13,914,050,560 bytes against a reserve of 6,830,538,752 bytes. The highest
GPU memory sample was 16,445,173,760 bytes, including concurrent desktop
use. Both clients closed and each removed 2,009 staged items. The
shared service controls its own idle lifetime.

## Reproduction

Use the existing pinned development panels, the package and the
[compiled launcher](../FORM_EVALUATION.md#sequential-native-panel-runs).
We selected the previously unmeasured English case first, then Greek.
Use the same frozen panel directory for both and pass both receipts to
`tools/summarize_form_panel.py --compiled` with the original corpus,
archive root and development partition.

| Input or local receipt | SHA-256 |
|---|---|
| Source at 7fbf93fd | `fc5d88cb01ddad0155168cea0e2c525950bf2b749c15038464c7de0a4a00a454` |
| Windows debug executable | `f822f03e0b1ce9c13eabe264b7213ebc90f4f335d6e9815c04f73ab3a63aaedd` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Package manifest | `be2b688b945d48a059163de499e5ddcec6d85daa97500ccc6ed9717ae1b33fa5` |
| Strata profile | `56ffd08d2b09061e433b88a47ae4e4c1fc29363f437ba3388c0d39f671f015cf` |
| Style corpus | `088b364d63a2e2e1f9afbba8da8b9ee837d8eab4b50c7d9db8d0480c57b023ec` |
| English · hgumj5xc | `74b5d4fe44febe7f48974f08cf47345e0b2374d2fc2743b8bca8a931677fc3c3` |
| Greek · f9i6h5oe | `8bf2cd01f7c853f46bdcdd71a26ca056d3fca4fb9920f3c4e39f4959ed80a0fa` |
| Combined regrade | `5654e7d53fde3c9ef3545e23ac30043287487465e2a45fd1731932ad6785f034` |

## What survives a change of focus or the first keystroke?

Four more cases ran with the same executable, profile, package and
browser. Each pair asks for Ottawa and Canada. The second version clears
the city either when focus moves to the picker or when the first country
character arrives. We ran typing-b first and focus-a first. Strata shared
the computer with other work. These are individual timings, unsuitable
for ranking the cases or estimating throughput.

| Case | Verified answers | Reopened result | UI seconds | Verified model calls | Decode tokens/s |
|---|---:|---|---:|---:|---:|
| typing-a | 2/2 | Final review | 237.557 | 13 | 81.6 |
| typing-b | 0/2 | City needs checking | 206.323 | 8 | 83.4 |
| focus-a | 2/2 | Final review | 284.013 | 13 | 80.3 |
| focus-b | 0/2 | City needs checking | 234.460 | 8 | 58.2 |

All four browser runs finished and reopened. Each adverse case identified
the first entry from view 1 while stopping in view 2. In typing-b the
last recorded screenshot showed a blank city and only C in the country
field. Native observation also returned C. In focus-b the picker had no
verified selection. Neither case claimed readiness. Each pair still
reports two unverified entries, a lost trigger for the conditional step
and an incomplete journey. The launcher reported an unqualified outcome
for each reset. Keep these failures in the denominator. The four clean
journeys out of six development examples do not predict performance on
new employer forms.

The original reopen check bound the warning to the earlier screenshot.
It did not test a shortcut to the last screenshot. That UI change came
after these runs.

| Input or local receipt | SHA-256 |
|---|---|
| Typing corpus | `0900524eb0fae03a03887fbbc1a2863c95029a240a23d49ab3f7c82dac69d5c1` |
| typing-a · 9simwd7p | `55f7ed3e8bcfa40c42f79aa5fe6424a15f02c9cf1fdeba106a584b52123fa965` |
| typing-b · hsjml3g_ | `7654bcdc71a62b242d51b3ae7df4e506d794f3eeb714866af7b10bd6bf88f80d` |
| Typing regrade | `e74ebccad3a92481515b209ed60c576d943ec3284d1aa0fa0f5d4a832118f044` |
| Focus corpus | `4b89348034e84a391458b9927846e69731cd4b3516668d0578859eaca59f0c4d` |
| focus-a · p_glil_i | `f08ccf958528d539380c6c3c7e796566f2f8670512dc0a4600f467fe5e23ae24` |
| focus-b · p_glil_i | `96d75245f8d9994be755218ccbbf3ab8b1e36a2750da89894ea4040d180192e4` |
| Focus regrade | `339cd437386e0cf99fb5802281ea631026bc704c5f37d8eaae8c80cf8033efa2` |

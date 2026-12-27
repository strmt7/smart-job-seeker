# Enlarging complete final reviews, 27 December 2026

The [earlier trials](MUSE_DEFAULT_PANEL_2026-12-27.md) found repeated
answers on two sparse final screens. Changing how Muse was asked to
count did not resolve them. This comparison varies the image instead.
It uses only fictional inputs. All new readings used the existing shared
Strata instance with Muse Glimmer 1.5 30B at xhigh and a 524,288 token
context ceiling. No employer contact or delivery was involved.

## Two compiled trials

The existing detail zoom trial changed the presentation of eligible
field details and the final summary. In each pair the compiled app and
browser, original final screenshot bytes, native rows and rendered
final prompt tokens matched. The enlarged view retained all nonwhite
samples, including the title and action area. The reviewer received no
expected answers. Both workspaces reopened with a verified review.

| Case | Expected rows | Original reported rows | Enlarged reported rows | Original → enlarged final reasoning tokens |
| --- | ---: | ---: | ---: | ---: |
| Formatted telephone | 1 | 2 | 1 | 1,551 → 588 |
| Confirmation email | 2 | 4 | 2 | 2,550 → 649 |

The runs at `4e18fe6d` used the same binaries as the two supplemental
runs at `2cc37a12`. Telephone image inputs changed for generations 3
and 8. Email inputs changed for generations 3, 7 and 12. This is not a
controlled change to only the final image. The regrader verified three
answerable fields and both final reviews. Regrading after independent
pixel verification reproduced the identical summary digest.

## Ten other saved screens

The original panel had ten verified final reviews. For each, the worker
read a separate enlargement of the original saved image. The input
used the same complete viewport prompt and schema as the two compiled
trials above. Each rendered prompt hash matched those trials. No name,
native section, value or count was supplied outside the image. All ten
responses matched the previous phase and every observation exactly,
including all 19 field labels, section paths and values. The previous
panel predates the new prompt. This is a check for lost matches on
known images, not ten new compiled journeys.

The ten checks covered the German frame, repeated employment history,
both document workflows, locality, residence, region refresh, staged
contact, inactive contact and deferred validation. Minimum sampled
available physical RAM during the ten readings was 14,575,906,816
bytes. One existing Strata reservation was visible at launch. Separate
wall times under shared load do not measure speed differences.

## What changed

The candidate chooses one overview before seeing a model response.
It retains the original page. Only pure white outer margins may be
removed. If an enlarged canvas fits, every retained pixel contributes
an identical 2 by 2 block. Entry and filled-field zoom stay experimental
and separate. The [saved viewer](../../apps/web_app/src/attempt_record.rs)
and [independent grader](../../tools/verify_grouped_pixels.py) check
the enlarged screenshot against the original. The grader compares all
channels, including alpha, because the default [bounding box](https://pillow.readthedocs.io/en/stable/reference/Image.html#PIL.Image.Image.getbbox)
can otherwise omit color differences. No inference runs when a saved
image is reopened.

The [Strata image discussion](https://github.com/Niko1221/Strata/issues/11109)
concerns another revision. Its report about aspect ratio does not
establish why Muse repeated rows here. [OmniParser](https://microsoft.github.io/OmniParser/)
uses spatial information for visual grounding. This change uses no
additional detector or model. The observed benefit concerns two small
summaries. The phase check, every native and visual comparison, attachment
evidence and rejection of duplicate or conflicting rows remain required.

The 159 focused Python tests passed with the pinned decoder. Without the
decoder, 150 passed and nine optional checks were skipped. The three
focused Rust suites passed 61 checks with six opt-in tests skipped.
The checks include altered samples with updated file hashes and preserve
the refusal of an offscreen native duplicate.

| Evidence | SHA-256 |
| --- | --- |
| Compiled phone receipt | `6d2c4c446bb3f2855de91e4d0115c2fa61479bd9d58c03a34471faff7f22f1c7` |
| Compiled email receipt | `deed7d76f28f40e40ba1f2433a05f452c05988e65d906090d9408b7209718603` |
| Two-case summary | `48615a89661df8ef127a10858a2daaeb51ab0f8c58cea493d07374a3331600a4` |
| Ten-screen probe | `24c0d188bf06b52b56edc6dc6025d610ff6d7872fff4d7112f0713a31150b6bb` |
| Rendered summary prompt | `abe171c0095af13d2401f1db3a5efd08d355e9b79f00f73a31de65e909daff7d` |
| Focused Rust tests | `d8395a57453dd043ae73156df4d68b84d052f14f3f5b84f4ea82a11c58cb9181` |

## Default controller on the full development panel

At `350ee770` the compiled Windows workspace ran [revision 7](../FORM_EVALUATION.md#fictional-development-panel)
in canonical order. The three consecutive segments contained six, seven
and seven cases. Each resumed after the last recorded case. Each case
had a fresh workspace, with experimental entry order, grouped readback
and field detail zoom off. The independent regrade included every
receipt, including the failed address case. No starts failed or went
missing in these segments.

| Outcome | [Earlier default](MUSE_DEFAULT_PANEL_2026-12-27.md) | This default |
| --- | ---: | ---: |
| Verified final reviews | 10/13 | 12/13 |
| Correct manual handoffs | 6/7 | 7/7 |
| Verified answerable fields | 26/30 | 27/30 |
| Unknown answers entered | 0/9 | 0/9 |
| Unverified entries | 2 | 2 |
| Incorrect values or false readiness | 0 | 0 |

All 12 final reviews used the automatic enlargement. The email and
telephone summaries now each match the native rows. The third change
was a correct stop at the required custom shift question. The app
verified the supplied email and left the shift for the user. The two
builds also differ in field checks and handling of required questions.
The full comparison cannot isolate the effect of image size alone.

The 19 successful outcomes include seven deliberate stops. Only 12 cases
reached a verified final review. The failures from earlier trials remain
in their original reports. This panel has informed development and gives
no estimate of success on unseen employers.

### What still fails

On `address-reset`, selecting the country cleared a verified city.
The app invalidated the city, could not verify the country and stopped
before completing the province. The independent grader credited zero
of the three answers. This accounts for both critical uncertainties.

In a **separate** run with `--model-entry-order`, Muse selected country
first. The workspace inspected the changed form again and the reopened
review verified all three values. The recorded input, app, browser,
package and compiled sources matched the failed default case. The
ordered run used 19 generations and 532.134 UI seconds, with a sampled
minimum of 16,077,856,768 available physical bytes. Its result stays
outside the panel, as does the [earlier paired trial](MUSE_ENTRY_ORDER_2026-12-27.md).

### Cost and cleanup

The UI stages took 5,470.830 seconds in total on a shared Windows host.
The closed vacancy used no inference. Across 19 other cases the client
reported 180 generations, 155,975 output tokens including 149,743
reasoning tokens and 2,624.3762 seconds of decode time. This gives
59.43 output tokens per decode second. Queueing, preprocessing and
browser work also affect elapsed time.

The minimum sampled available physical RAM during inference was
13,367,545,856 bytes. The reserve was 6,830,538,752 bytes on
68,305,387,520 visible bytes. Peak UI job commit was 541,515,776
bytes, excluding the existing shared service. Each client session closed.
Each of the 20 cases and the ordered comparison removed all 2,009
temporary staging files. The receipts and screenshots remain private.

### Reproducibility

Use the [compiled procedure](../CLOUD_DEVELOPMENT.md#recreate-windows-preparation-fixtures)
with the pinned development image decoder. Pass only the default
receipts together to the compiled grader. Compare the ordered address
receipt separately. The columns count independently verified answers
and elapsed time in the workspace stage.

| Case | Verified | UI seconds | Private receipt SHA-256 |
| --- | ---: | ---: | --- |
| account-handoff | 1/1 | 273.967 | `3bee40d6822d62af429e54f09a219c4fa8863c956bb8f3ad8c064c01709b6d0b` |
| address-reset | 0/3 | 177.445 | `f148074ae57bb9db2bfb98baf2db71816286c3643e5e865239ecb05f72c91c07` |
| closed-vacancy | 0/0 | 26.678 | `1927a129900c0e87ab55f066ac4b0facc607d1e388f1aee7cd3da7a5180667f4` |
| confirmed-email | 2/2 | 298.523 | `99291816bd87fde0cd7526ddeb6e0646f8bc7e51c944d019c19a006e0d992844` |
| deferred-validity | 1/1 | 178.532 | `7c99095592352be4d4aeab5e3909611dcbcd02acadf418906cc0fcc593f35540` |
| formatted-telephone | 1/1 | 157.630 | `6d8fd39cfda18f793b916eded1b96709dd2173f56c141388793763fff8be76b2` |
| framed-contact | 1/1 | 183.383 | `37181ff2c068b43b05e4b7cd61316755af824c207b88e6b0ccd0213e441f2ebe` |
| inactive-contact | 1/1 | 269.016 | `7dfa6c08e6f1632dbe557d8f706c8547a63387ad943828d238de3740e28f4080` |
| locality | 2/2 | 324.679 | `279a9d36cf998772411189543129190003085b7470e156d4d7462335cf34b58c` |
| membership | 0/0 | 152.865 | `41ccd4e753cf7dc0e49155ce6eed4334088fff54ec815de2d517ae0807626e06` |
| missing-license-pdf | 1/1 | 213.151 | `a371a6dd96a3308a8e8ac802b86849499e696cbe1e6960958ca02e7b7fc8bdb3` |
| ordered-employment | 4/4 | 651.303 | `cf4bdcf44db00a58bf049a3f2b01843e4bb179fa581d66cbbf79f8d18ec2b25e` |
| packet | 2/2 | 330.220 | `37faecd718f5528d6e9b0418e87af02a9da7527a07a5bdf2cdf1a7a46dbc2f71` |
| region-refresh | 3/3 | 439.675 | `b1e2aaf2aede0b2d443953391d0d39a4abdf1b7f6c1fbbc0dc2b66ad2284f203` |
| residence-radio | 1/1 | 203.873 | `b80ca9d5a87e319cc0af23b27471223a9c9cf160eb048cc431c665001440724d` |
| retention-consent | 1/1 | 353.491 | `6f0d0b6797dec26c66e890965b3a23076e55e19c46758c6fe3b2fde5dedfcc66` |
| role-documents | 2/2 | 410.668 | `0c6f874960116150007cb69ffc624bc9ec8963cd97b8d51ac0e9f7567ce7ae2c` |
| staged-contact | 2/2 | 379.779 | `e6c650d79df73c536be2f900c6996f12e1cdc7f8b9e29bfec5b3c9e4ba78e48f` |
| unconfirmed-availability | 1/1 | 162.830 | `66b15952033e03e30eed430ee0a4b5e7c3fdd9a54fc878a99ef7a84e98eb36ea` |
| unconfirmed-custom-shift | 1/1 | 283.122 | `346831bbfe865df31431bb2907ca9ccd13ed6c32490fe2beb55a6eef22fe118d` |

| Evidence | SHA-256 |
| --- | --- |
| Development corpus | `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399` |
| Compiled sources | `5b927efcf8f0818a41428afc001faee97432d75a40efc8f89e33b7167e5b6f8e` |
| Qualification scripts | `e675b989d0015167aaba2e90d9d50260e9c9eabc250735e57a8729285899915b` |
| Windows workspace | `a990f1588be72ecbfe894b7f87ba08fff3a2d9170408b5fb9d46fd974727ec20` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Default panel regrade | `7e14c3b2b77cc573fdaa070c175ff75ae381cc2e46a96bbc47c4bf873c224587` |
| Ordered address receipt | `5788ae6810f9fd3d02c545d340b64660fc747213f8d522dd355991834adb6f46` |
| Ordered address regrade | `42be2dd854597fa29e8b923a4571b249e234059d7094b80e567a0b041fafc89c` |

## Next experiment

Keep the [order planner](../../apps/web_app/src/recorded_entry_order.rs)
limited to permutations of already supported answers. Changing the country
can [replace the available region options](https://github.com/bitwarden/clients/issues/23905)
or [leave stale choices on screen](https://github.com/woocommerce/woocommerce/issues/57940).
[Chromium's form filler](https://github.com/chromium/chromium/blob/main/components/autofill/core/browser/filling/form_filler.cc)
distinguishes a structural change from a select option change and
checks the original fill context before a refill. Those examples suggest
counterexamples to test. They do not establish that retries are safe on
application forms.

1. Compare page order and planned order with the same build and inputs
   on both permutations of the Greek and Arabic address layouts. Hold
   the image policy fixed. Measure availability of each dependent field,
   changes to its options and whether the saved result still verifies.
2. Check both native and visible state after each dependency. Discard
   the remaining plan on change. Exercise removal, replacement, a stale
   option list and a changed value with the same selector. A changed
   value must lose credit. Keep ambiguous changes for review.
3. Regrade complete independent panels before considering a default
   change. Require all 13 final reviews, all seven manual outcomes and
   no critical errors on the development panel. Keep separate held-out
   evidence and retain failed or interrupted runs.

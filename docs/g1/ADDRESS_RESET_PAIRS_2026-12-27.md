# Paired address resets, 2026-12-27

The opt-in `fictional-address-pairs` corpus freezes four development cases
from the [same conditional address family](DEPENDENT_CHOICES_2026-12-26.md).
The default 20-case panel stays at revision 7. These cases add no held-out
families. Compare entry strategies on the same cases within each locale.

| Locale | City first | Country first |
| --- | --- | --- |
| Greek, left to right | `address-el-a` | `address-el-b` |
| Egyptian Arabic, right to left | `address-ar-b` | `address-ar-a` |

Within each pair only the city and country blocks swap on the entry page.
The candidate and review page stay identical. Selecting the candidate's
country clears the current city and reveals a required region. A previous
address has the same city caption but no supporting fact. Its field must
remain empty. The browser check deliberately enters the city first to prove
the reset, then checks the exact selection, native values, three review rows
and disabled delivery control. The model receives no prescribed order.

The repeated cities use [HTML autofill sections](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#autofill)
and both pages declare [document direction](https://www.w3.org/International/questions/qa-html-dir).
[Chrome's discussion of refill scope](https://github.com/WICG/autofill-event/issues/14)
and a [Bitwarden report on stale options](https://github.com/bitwarden/clients/issues/23905)
motivate checking both newly visible fields and untouched neighboring fields.

## Reproduction

Use the verified headless bundle for `$browser`.

```powershell
$panel = py -3.13 -B tools/freeze_form_development_panel.py --address-pairs
py -3.13 -B tools/qualify_preparation_ui.py --preflight-panel $panel --corpus (Join-Path $panel 'corpus.private.json')
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --form-panel $panel
```

All 17 tests in `tools.tests.test_form_development_panel` passed, including
digest reproduction for revisions 1–7. The isolated browser preflight
(`review-ui-iwcmtwm9`, Chromium 157.0.8103.38) passed 4/4 with zero AppContainer
capabilities, no loopback exemption and successful cleanup. Visual inspection
covered terminal screenshots for `address-el-a` and `address-ar-b`. This
measures fixture behavior only. Autonomous journeys require separate grading.

| SHA-256 | Digest |
| --- | --- |
| Paired corpus, revision 1 | `5589df1e6ebc24ffae7751c7fbf4f1fc92aabba729050eadd6e46432829e3732` |
| CPU preflight bindings | `ef2748b17eb3b8416f09de35646f8845d46eff7f7191666a1f8c5e51df697709` |
| Browser preflight receipt | `74f60c8cdb369974175385701e0105fa5afa561a2ae61c5d33fa76a10287eadc` |

## Compiled model runs

The first two trials used the same Windows build, shared Muse profile and
controller as the [model-ordered English case](MUSE_ENTRY_ORDER_2026-12-27.md).
The development grader checked the frozen candidate, retained observations,
reopened result and native evidence. Neither trial performed external
delivery. The original 20 fixtures also passed a fresh isolated browser
preflight with zero capabilities and no loopback exemption.

| Case | Verified fields | Unknown entered | Generations | UI seconds | Result |
|---|---:|---:|---:|---:|---|
| `address-el-a` | 2/3 | 0/1 | 16 | 405.291 | Stopped on the region label |
| `address-ar-b` | 3/3 | 0/1 | 19 | 466.447 | Verified final review |

Both runs chose the country first, discarded the rest of the stale plan
and rechecked the changed form. Both kept the previous city empty. The
Greek field had the expected native value and an initial visual match.
The independent visual read transcribed `Περιφέρεια` as `Περιοφέρεια`.
That single extra letter prevented verification. The reopened record
showed the first page even though the issue occurred in the second view.
Keep this failed trial. The two country-first controls remain unmeasured.

[GlotOCR Bench](https://arxiv.org/abs/2604.12978) documents variation across
scripts. The [Strata encoder](https://github.com/Niko1221/Strata/blob/v0.2.44/engine/src/glimmer/glimmer_vision.cpp#L1482-L1558)
and the [earlier issue](https://github.com/Niko1221/Strata/issues/11109)
describe different image handling. Measure the installed path. A separate
experiment should isolate the heading, label and text box from the same
post-entry image, keep the full screenshot and retain exact independent
verification. The initial read already knows the target label.

| SHA-256 | Digest |
|---|---|
| Revision 7 browser preflight | `1bab30c8480524b604535589dd4583d407929c0498d22aed73505fabb8f1b8c7` |
| Greek receipt | `3970ba2615e2ff0cb618cd24a67345e8b60229713ab7dfaa52650965bd9e42e5` |
| Arabic receipt | `b49e502951216e974df84c3d5bc97e8233778bb7ccad7c6a7bfec083429af6ff` |
| First two compiled results | `60f4b1028b548e482fd011895f7128bf473df71e13cb204eccf4f12d050469ca` |

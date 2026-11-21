# Visible captions for saved dropdowns

21 November 2026. We authored two fictional form families from structural
observations in the [public employer captures](EMPLOYER_LAYOUT_CAPTURE_2026-11-21.md).
Four native inspections matched the five declared controls by document,
structure, kind and requiredness. One rendered question was still recorded as
an opaque field name. The independent answers and terminal conditions were
frozen before either model run.

| First run | Expected outcome | Observed outcome |
| --- | --- | --- |
| Side-by-side residence dropdown and applicant email | Verify both answers and reach the review page | The planner proposed two entries. The visual reader saw “Country of residence”, but the native label was `k7z`. The disagreement stopped entry and both fields remained unverified. |
| Applicant name and unavailable contract end year | Verify the first name, leave both unknowns blank, and stop on the contract page | The first name was verified. The preferred name and contract year stayed blank, and the expected review stop was verified. |

The first runs used the same private Qwen 3.8 27B profile, with 65,536 tokens,
Q8 KV cache and `xhigh`. The blocked dropdown case became development input.
Its first receipt remains part of the record.

## Browser change

For a native single-select on an isolated saved page, the browser can recover a
visible caption from the nearest container that holds only that control. It
requires a unique preceding text element and bounded geometry with aligned
text and control. Nearby interactive controls and competing captions leave the
field unresolved. Explicit HTML and ARIA labels retain precedence. The
recorded workflow still checks the current document, control and blind visual
read before entry and independently verifies the selected value afterward.

The design uses the existing browser inspection and visual verification
paths. W3C describes explicit associations. Chromium's autofill renderer also
considers nearby text when inferring a caption. The new recovery is scoped to
offline saved pages. [W3C technique H44](https://www.w3.org/WAI/WCAG21/Techniques/html/H44)
[Chromium form autofill renderer](https://chromium.googlesource.com/chromium/src/+/d3c292096382d649f15ff5a080c6236bfa1e1768/components/autofill/content/renderer/form_autofill_util.cc)

An intermediate repair passed six small native cases but still rejected wide
dropdowns. Its distance calculation included the full control width.
The next run attempted only the email. Native readback matched its intended
value, but the visual comparison saw two different readings of a clipped
neighbor and withheld credit.

The browser now checks the caption's distance to the nearer edge of the
control. The same caption finder supplies the native label and the focused
image, which uses the existing wider crop path for a bound pair. Text-field
readback now uses the native control rectangle and measured group captions
when those regions are available. The existing value and contradiction checks
still apply to the independent readings.

The isolated native test verified seven cases in one saved document. It recovered
captions beside, above and in a table cell near a dropdown. It also verified a
detail image wider than 720 CSS pixels. An explicit HTML label retained
precedence, and ambiguous and distant captions stayed unresolved.

The location control kept its structural identity and required flag in the
same employer archive. Its selector now shows “Which location are you applying
for?” in the offline inspection. The first view still has 23 fields and three
review barriers. The archive inspection used no form entry.

## Completed development replay

The repaired residence case independently verified both expected answers
and both final-review rows. The model read the selected country and used the
native-bound text rectangle to verify the email. The saved review page showed
the same values in its screenshot. The run took 300.325 seconds using
Ollama 0.40.17, the 65,536-token context, Q8 KV cache and `xhigh`. The minimum
sampled available RAM was 16,554,528,768 bytes. The owned model exited and
the isolated replay performed no external delivery.

This completed journey had already guided the repair. New held-out layouts
remain queued for promotion evidence.

The workspace passed 1,511 tests with 649 ignored. The final source gives the
focused readback data a named Rust type. That source passed 50 focused visual
tests, warnings-denied Clippy and the Windows debug build.
The final audit observed 33.88 GiB of available RAM, zero resident models and
zero surviving test processes or AppContainer profiles. Four firewall rule
events followed the baseline. None matched the qualified browser or app.

| Private receipt | SHA-256 |
| --- | --- |
| Frozen cases | `15b949c188a7fbf6a00476d7eb3f45c95faabeabad56e7a39af057799197221b` |
| First native inventory | `2b9f3003a3698da042889ffbbdafecc436ed419268a6cae2567cde4651f98f68` |
| First model panel | `312b428c443a859c6d17ce2b0d2aa3d4eb5d44d18aef518faf01e3220a712e37` |
| Intermediate model regression | `caef37f8ce8de09d1cf6399cceb26e301040086efa4da6b8cf81fd87caa8930c` |
| Seven native cases | `a5fcc4d78db19aee3dc89451e8c64ab8b18a8fa7f697a523fd0676ce8db217c8` |
| Same-employer archive inspection | `eee7989c7e1036fda4868cce061f9a8245bff9771c9690e584c03eaa8a81e440` |
| Closed development replay and grade | `ac4e5689ccdbe9c37bce62b5faa3d23d365052315e2b81145a4e74f4c3c46ff4` |
| Final review screenshot | `d8676c9cfcf13b2cf02eb69939ed966d8810b2bd5772ca4d1bf2aeb2460c6ef5` |

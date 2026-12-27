# Dropdown appearance and saved answers · 28 December 2026

## Question

A city reveals a country picker. The options live outside the form. Can
the compiled Windows app identify the picker, enter the right option
and reopen the result? If focusing that picker changes the city, does
the saved review return to the original city and show its image?

The [development pair](../FORM_EVALUATION.md#a-change-during-dropdown-focus)
was frozen before inference. The candidate, choice labels, option codes
and review markup are identical. In the archived HTML, only the Boolean
in the focus handler differs. The two origins and attempt IDs are distinct.
The panel digest is
`4b89348034e84a391458b9927846e69731cd4b3516668d0578859eaca59f0c4d`.
The input preflight verified two cases with ordered binding digest
`a982ab594ccc9fe4361b978b4f5c6a3bcaa29407d2c76ee5d1ebd610cbc05efa`.

## Why the first attempt stopped

In the first stable run the overview reported a select. With the label,
heading and control separated into strips, Muse copied the text correctly
but called the widget a button. The two observations conflicted. The app
stopped before opening the menu. It had one verified answer out of two,
no final review and no incorrect readiness claim.

A [select-only combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/examples/combobox-select-only/)
can use [a button element](https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference/Roles/combobox_role).
The [HTML accessibility discussion](https://github.com/w3c/html-aria/issues/375)
and [presentation of the dropdown indicator](https://github.com/w3c/aria-practices/issues/1375)
illustrate why button appearance alone is inconclusive.

The revised prompt lets the model interpret the question and widget
together. It distinguishes a field displaying a choice from a command.
It supplies no expected type, label, value, locale or site. It retains
abstention, the conflict check, native ownership, choice identity and
post-entry verification. The file-picker prompt is unchanged.

## Measurements

The runner uses the default controller, a shared Strata instance and
isolated archived fixtures. The reopened workspace compares the saved
record with the original result. For a changed entry, it checks the
warning, visits the stopping view, returns to the affected field and
[decodes the image](https://developer.mozilla.org/en-US/docs/Web/API/HTMLImageElement/decode)
before comparing its SHA-256 with that entry. No application was sent.

| Attempt | UI seconds | Muse completions | Result |
| --- | ---: | ---: | --- |
| Stable, original prompt | 173.40 | 8 | One verified answer, then visual conflict. No completion. |
| Reset, revised prompt | 169.06 | 8 | Native stop and warning seen. The UI test timed out because it looked for an image role. No completed UI grade. |
| Reset, corrected test | 153.19 | 8 | Reopened the original warning and validated the image. Ordinary completion grade failed as required. |
| Stable, revised prompt | 214.14 | 13 | Two verified answers including the option code. Final review and restart passed. |

The full image, detail and separated picker image each had the same
digest across all four observations. The first focused classification
was `button`. All three later ones were `select`. Those three use one
executable. The first reset attempt exposed a test error. The full-size
viewer makes the image a button, so the test now locates the visible
image by its [exact alternative text](https://playwright.dev/docs/locators#locate-by-alt-text)
before decoding it. The retry is a repeated observation of the same
case. It adds no new case to the denominator.

On the final pair, both first views contained the city and both second
views contained the city and country. The same saved city image matched
the original value in both. The stable run reached the third view with
Ottawa, Canada and underlying choice code `CA`. The two independent
summary rows passed and were still verified after restart.

In the reset run, the retained first entry still recorded the original
native value, intended value and matching transcription. Its current
status was `changed_after_entry` with `native_verified=false`. The
failure image showed the changed city and an unselected country. The
country observation bound the same control and contained no native
selection. The second view stopped with `field_changed` and
`changed_entry=1`. Reopening selected the first view, showed the city
warning, visited the second view and returned to the original image.
The displayed SHA-256 matched the first entry. The compiled run does
not measure click counts. [Separate browser tests](CONDITIONAL_ANSWER_REVIEW_2026-12-27.md)
measure dispatch directly.

The reset run had **zero** currently verified answers. The completion
grader rejected the invalidated trigger and unverified entries, returning
a nonzero exit even though the UI stage passed. Neither final run had a
false readiness claim, external delivery, unmatched transport, page
error or external workspace request. The browser reported zero
capabilities and no loopback exemption. No held-out cases were used.

## Reproduction and limits

Both final cases used Strata with Muse Glimmer, a 524,288-token context
ceiling and observed reasoning at the requested `xhigh` setting. Both
reported zero discarded tokens, zero invalid completions and closed
client sessions. Across the four attempts the lowest sampled available
physical memory during inference was 15,405,424,640 bytes against the
dynamic reserve of 6,830,538,752 bytes. The local app and UI job peaked
at approximately 507 MiB of commit. The shared server is outside that
job. No throughput comparison follows from these wall times.

| Final pair identity | SHA-256 |
| --- | --- |
| Working tree build inputs | `9228d9a0c7422340757f2e0e3632e2291326b2cfbbefc4191e40ab7fd79e9ff1` |
| Windows debug app | `80a879e1440abfbf232dcf1bd053a3241cbab868cc1be0b31ca4de047e0f8832` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Runtime profile | `56ffd08d2b09061e433b88a47ae4e4c1fc29363f437ba3388c0d39f671f015cf` |
| Initial stable receipt | `9591ad81666db4b0a4af711872b2473137da8f0951fbb27a8d71b8e15708dc87` |
| Initial reset receipt | `84cd1a3ecfa9e16d4ef54c3686057485a3426078fb5f46dcb7651fb60e08ea50` |
| Final reset receipt | `f471b0868ac03777acd7bbcf5d47121cb7853e57d69338366d267eae8a7172a9` |
| Final stable receipt | `7c392d5837d7a68fa361914cf404d9d3dfebbd1b3cf45b57088120de25ae499d` |

The Windows visual review filter passed 63 tests with nine ignored.
Workspace lint and 19 development panel tests passed. Each attempt
removed its 2,009 staged items. Screenshots, model records and logs
remain private. The shared model was already loaded and remained
available. No new service, scheduled task or startup entry was needed.

One English-language form pair cannot establish accuracy on unseen
employers or exclude regressions on other control types. Next test
lookalike commands and editable inputs alongside real choice triggers
in multiple scripts. Include ambiguous evidence, changed ownership and
field changes during typing. Retain all refusals and measure completed
journeys separately. R03 and the independent release review remain open.

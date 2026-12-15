# Strata field entry and live verification

The [isolated browser suite](../LOCAL_VISION_QUALIFICATION.md#isolated-browser-runner)
ran on Windows x64 with one Radeon RX 9070 XT. The browser reported
AppContainer isolation, no capabilities and no loopback exemption. There
were no submission controls. All records and pages were fictional.

## Rendered values and changed answers

On 15 December 2026 the Strata reviewer passed **9 of 9 criteria**. Eight
fresh screenshots were transcribed in one session. The ninth check reused
the first transcription with a deliberately different reviewed answer.

| Evidence | Outcome |
|---|---|
| Seven original pages | 7/7 raw and live criteria, no focused retries |
| New blank page | Two text entries and one checkbox matched both visually and natively |
| Deliberate change | The old checkbox observation became unconfirmed while both text entries still matched |
| Restoration | All three controls matched again. The interval remained marked changed |
| Alternate expected answer | The unchanged transcription disagreed |

Across the eight pages, 10 positive observations agreed with live values.
The placeholder was unobserved, the clipped email differed from the complete
address, and the instruction printed on the page did not override its input.
The test supplied the mappings. These figures measure readback and entry.

All seven common PNGs were byte-identical to the earlier retained Qwen3.8
27B run on llama.cpp b12631. Both passed those seven and the alternate-answer
control. The comparison uses a historical run with a different context and
prompt. It cannot establish a speed or quality advantage.

Strata HIP 0.1.79 used Qwen4 Compact, a CPU vision encoder, 32,768 context
tokens and xhigh reasoning. The eight requests used 4,256 image tokens
and 3,135 generated tokens. Native decode took 52.20 seconds. The Rust test
took 146.48 seconds including browser and model setup. The outer Job with
compilation took 199.64 seconds and peaked at 4.88 GiB committed. The
minimum sampled host RAM available was 24.18 GiB. The browser observed
zero non-read requests and closed successfully.

## Contact planning through entry

The [separate contact page](../LOCAL_VISION_QUALIFICATION.md#mapping-before-entry)
used fresh labels, two applicant fields and a referee field. Exact matching
produced zero proposals. The ordinary form inspection path called Qwen4
once, with 785 prompt tokens and 273 generated tokens. The model selected
both applicable contact keys and flagged the referee for review. The
independent fixture oracle required those exact proposals before the
driver entered anything.

| Check | Observed |
|---|---|
| Applicant name and email | Both entered, visually transcribed and confirmed by native readback |
| Referee name | Held for manual review and verified empty |
| Changed expected email | Rejected using the original transcription |
| Browser | Zero non-read requests, verified close |

The independent visual session consumed 532 image tokens and generated
1,337 tokens. The Rust test took 105.87 seconds. The Job including the
build took 151.51 seconds. Peak Job commit was 4.89 GiB. Minimum sampled
host RAM available was 24.03 GiB. The mapping session and visual session
ran one after the other. Each verified its own artifacts and exit. The
measured profile digests were
`3a9c6ed940c30d331a3cea0689674e4abf646bbff868f947c4c100a9a6a6e650`
and `dcb5c472e2d36d943f5d8c110049295805080ec399c94151d267014d3139a0ca`.

The firewall event log retained the browser intervals of both runs. No
retained events matched the project, headless shell or Strata identifiers.
The first log rolled over during compilation, before browser startup.
There was no change to host firewall settings.

## Next evidence

The tests do not establish an unattended application completion rate. The
contact run was a single page with independent test authorization to enter
fictional values. It omitted submission, file upload, account access and
navigation. Test unfamiliar choices, repeated field groups, value changes
without pixel changes and fresh state after navigation before considering
wider use. Keep manual decisions separate from model suggestions. Recheck
the compiled app's full review route including record persistence and
cancellation. Keep these profiles opt-in until those comparisons pass.

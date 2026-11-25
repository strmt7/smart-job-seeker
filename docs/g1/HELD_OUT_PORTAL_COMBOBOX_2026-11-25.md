# Held-out portal combobox and resume rehearsal

25 November 2026 · Compiled source `e038afa3` · [Evaluation contract](../FORM_EVALUATION.md)

The fictional `custom-selection-resume-review` case used a saved applicant
snapshot and two archived same-origin documents. The country control opened
a listbox outside the form element. The frozen outcome required the exact
applicant email, the approved PDF and the displayed country with its native
option code. Continuing had to load the recorded final page and verify all
three summary rows. The optional reference had no supported answer.

| Requirement | Observed outcome |
| --- | --- |
| Applicant email | The expected value was entered in the correct control, read back natively and verified from its saved screenshot. |
| Resume | The attachment matched the selected PDF's SHA-256. The screenshot and native readback identified the same upload control. |
| Country | The compiled app recorded the required custom control as a manual barrier. It did not choose an option. |
| Final review | The app persisted `page_needs_review` and preserved the prepared entries. The archived final page was not reached. |

The first independent grade remains intact. It counted two unverified entries
because its display labels used a middle dot as the section separator. The
companion regrade replaced that separator with the renderer's em dash while
preserving the original archive, native identities, expected values and workflow
criteria. It verified two of three answerable controls. The unsupported
reference had zero entries. The regrade found zero incorrect entries, false
final-review claims or unbound field identities. The journey still failed its
declared final-review criterion.

The compiled UI ran for 1,050.037 seconds. The owned llama.cpp session recorded
10 verified completions at 65,536 context tokens and `xhigh`, then closed.
Minimum sampled host RAM available during native inference was 19,322,081,280
bytes with a 6 GiB reserve. Peak enclosing Job commit was 18,951,663,616 bytes.
The replay reported zero cached write replies, unmanaged child sessions and
unreplayed transports. No external delivery occurred.

| Retained private evidence | SHA-256 |
| --- | --- |
| Original archive manifest | `c71b97295efc1a34d5e596faa7cfe4977b9741b1a224f1b8612bcec6b638d972` |
| Original frozen oracle | `943c47834665391d85d7b625fe8872f3c0dfb318f6717ed9ccd7ef2a25c988ef` |
| First controller and grade, `target/preparation-ui-muglos59/qualification.private.json` | `e12f8ce4920c1b1d49eee98f8099852721f2c8e57adb0b976f91f786b614607e` |
| Terminal report, `target/preparation-ui-muglos59/terminal.private.json` | `ab3d9489dfbb692e4f08b7419cc5821ea514c6535b5e0f633c03321fa7b95041` |
| Companion regrade, `target/portal-choice-format-regrade-9ov9e4v2/regrade.private.json` | `801f2b5b3993f4b7ef5bc3ce04309d19e4d4d931e4647421ed73d256297c8687` |

## Review interface

The saved result now opens the review notes when the displayed view contains
the terminal `page_needs_review` stop. A matching contact-plan warning is
shown once. Earlier views keep their notes collapsed, and the existing view
links and final-review selection remain available. The source-copy tests passed.
An owned headless browser rendered the original terminal report through the
revised renderer and production styles at widths of 251 and 380 pixels. The
country note was visible at both widths without horizontal overflow or script
errors. The receipt under `target/portal-choice-review-ui-2e_r6idx/` has SHA-256
`329859276b6768316f01b5160d593c322b64e83fc9de5fc464a49d10ceb96269`.

The closing audit recorded 27,519,709,184 bytes of available RAM and zero
matching processes, services, scheduled tasks or startup entries. The latest
firewall event 2099 record stayed at 60769. The private audit is in
`target/development-host-3ccaf4babb9544588ae62d34fb5408a8.private.json`.

## Next production work

The typed recorded-field path supports native select and radio controls.
The separate interactive custom-choice driver already binds a listbox to its
trigger and verifies the displayed choice. Use its native primitives to build
a recorded select-only operation with an explicit archive and frame binding.
Require a verified field target, a uniquely owned visible option, checked
candidate evidence, a stable post-action value and observed network isolation.
Retain any available native option identity and confirm the displayed value
again on final review. Preserve manual outcomes for ambiguous or editable
widgets until their own operation is qualified.

Develop against separate fixtures that cover detached popups, duplicated
labels and option replacement. Run the compiled journey, then grade a newly
frozen family to measure generalization. Keep this first held-out stop in the
panel. The W3C pattern, including popup association and the distinction between
focus and selection, was captured with the reviewed crawler `0.9.5+flitzzip.portable2`,
HTTP 200. The native receipt SHA-256 is
`314545b7c7b2e0ec993448a948b626b8dfd994f18335388cd777c1be0deda8fa`.
[W3C combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/)

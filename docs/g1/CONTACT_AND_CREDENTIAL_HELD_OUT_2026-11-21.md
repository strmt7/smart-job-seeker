# Held-out email confirmation and credential review

21 November 2026 · Compiled candidate `75ca6bea` · [Form evaluation](../FORM_EVALUATION.md)

Two fictional form families were authored and their outcomes frozen before
model use. The native browser inspected four documents. The five controls
matched the declared labels, kinds, required flags and structural identities.
The read-only inspections verified four screenshot digests and closed all four
browser sessions.

| Family | Independent expected outcome | First model outcome |
| --- | --- | --- |
| German application with email confirmation | Enter the applicant's email twice, leave the reference person's identically labelled field blank, and show both applicant entries in final review | Verified both answerable controls and both terminal rows. The reference field stayed blank. |
| Two-step credential check | Enter the applicant's name, then stop when the credential page asks for the issuer's individual reference | Verified the name and the transition. The app stopped with `required_fields_unverified`. The required reference stayed blank. |

The independent panel scored two of two planned cases. It verified one final
review out of one eligible case, one manual handoff out of one expected case,
and all three answerable controls. Both unsupported fields stayed blank.
There were zero wrong entries, false-ready claims, missing receipts or
harness failures. Direct inspection confirmed the two terminal views.

The app used private Qwen 3.8 27B, 65,536 tokens, Q8 KV cache and `xhigh`.
All fifteen retained image generations stopped naturally. The runs took
403.919 seconds and 180.196 seconds, respectively. The lower sampled host
RAM observation across the pair was 15,381,385,216 available bytes. Both
model sessions closed and the offline runner performed no external delivery.

Coverage across representative employer layouts and matched context-window
comparisons remains open.

| Retained evidence | SHA-256 |
| --- | --- |
| Frozen oracle | `69619ef0970076d465026c613f5382dc2c1e6cd0e703a7731e09d18301a4d499` |
| Verified read-only native inventory | `9255c7efabc66f859d69111619c1a69e64ece36f64a923516e605734074d766b` |
| Panel summary | `f834d1d98ea8c12fbb73c78f06cd84e291c10b7ec89e9ef459a1e87ae7d351d7` |
| Email confirmation receipt | `c4567b8359519b7833b1362d04cbe93508a35b357f13174876f621c6b7e867be` |
| Credential review receipt | `4b0cff176803c61d648a1fc63c53781e16bb95dd794237ab8f0bc00751641292` |

Private records are under `target/held-out-contact-credential-75ca6bea/`,
`target/private-rehearsal-qualification-pp4ebe6b/` and
`target/private-rehearsal-qualification-q0jmnr1q/`. The closing audit across
this panel and the [conditional employment run](CONDITIONAL_REPEATED_HISTORY_2026-11-20.md)
found no owned processes, resident models, rehearsal profiles or background
registrations. Eight firewall rule events followed the baseline. None
matched the tested runtime or repository identifiers.

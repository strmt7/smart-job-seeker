# Saved application with a custom radio group and conditional fields

The fictional archive starts with a required custom radio group and an optional
portfolio field. Selecting a country reveals a required city field. A later
section asks for two starting months under distinct employment headings. The
last screen displays the answers for review without a submission control.

The original browser reported one editable field and sent the radio group to
manual review. The saved-form driver now inspects the group's native role,
accessible name, available options and checked states in the isolated replay.
It requires a unique, visible option and checks that a conflicting option is
unselected. It keeps custom options outside the navigation control inventory.
The image review, native readback and existing requirement to replan when the
form changes still apply. [W3C radio group pattern](https://www.w3.org/WAI/ARIA/apg/patterns/radio/)

The same archive passed native replay. It exposed two controls initially,
added the city field after selection, left the optional portfolio blank, and
revalidated all four answers on the final screen. The browser closed with zero
blocked requests, zero recorded non-read responses and no external delivery.
The guarded replay also refused an attempt to replace the verified selection
and read the original selection again before filling the city.

The replay manifest SHA-256 is
`8bc0e5874a85284ef90ea97be296b9c9b25b0dca2eb588e4244a0a2095f1f5d4`.
The original failure and matched native evidence are under
`target/mixed-radio-journey-54f80b45/`.

## Native Qwen vision requests

The same saved browser crops went through the owned Qwen 3.8 27B profile.
Two 720-by-147 images show the radio before and after selection. Qwen read the
group label and type on the first image and copied the visibly selected option
on the second. Both requests used the 16,384-token context and the general
transcription profile with temperature 0.7. Their input counts were 409 and 492
tokens, and their outputs ended normally after 23 and 19 tokens. Native input
digests bind both requests to the original screenshots.

Deliberative image calls used `xhigh` with separate native thinking. Literal
readback used zero temperature and presence penalty. The earlier
[fixed-image comparison](LITERAL_PRIMARY_READBACK_2026-11-20.md) keeps the
isolated blank-read failure and the 26 subsequent exact reads. Those comparisons
held the installed quantization constant.

## Complete application rehearsal

Qwen and the browser verified all four entered values. The first entry caused
one conditional reinspection. The two repeated employment questions kept their
separate headings, and the optional portfolio stayed blank. At final review the
app matched all four visible answers to the native summary and revalidated
the native summary. Both sources reported zero extra rows. The replay recorded
zero blocked requests, zero recorded non-read responses and no delivery.

All 23 image requests under Ollama 0.40.16 finished normally. Three used
`xhigh` and returned separate thinking. The largest image request used 1,407
input tokens. The largest image response was 876 tokens. These calls fit the
current context and output budgets. The result measures one saved layout at
the installed quantization. Comparative quantization quality, withheld control
variants and live server-dependent behavior remain open.

The controller took 387.855 seconds including compilation and setup. Its
minimum sampled free RAM was 18,902,306,816 bytes and its peak job commit was
14,522,560,512 bytes. The runtime process exited, its private port had no listener
and the shared runtime remained idle. Full evidence is under
`target/private-rehearsal-qualification-lxltr4ur/`.

The Windows workspace passed 1,494 tests with 637 opt-in cases ignored.
Warnings-denied Clippy, the debug build, JavaScript syntax and the launcher
contract check passed. The closing audit found no matching owned processes,
browser profiles, resident models or background registrations. None of the
18 new Windows firewall events matched the browser or model executables.

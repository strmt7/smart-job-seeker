# Compiled preparation through final review

24 November 2026 · Windows x64 · Base revision `9b432467`

The compiled app prepared a fictional application from the selected job. The
archived workflow covered contact details, a résumé upload and final review.
After closing and reopening the app, the job restored the same source copy,
PDF selection, candidate snapshot and captured views.

The controller selected the saved page, opted in to saved contact details and
attached one saved PDF with its linked visual-check record. It left history,
qualifications and online research off. The fixture supplied the prior
document check. The run exercised its linkage and the exact PDF bytes.

| Evidence | Observed result |
| --- | --- |
| Applicant email | The expected fictional address matched the native field and its screenshot. |
| Referrer email | The optional field remained blank. |
| Résumé | The selected PDF matched the field readback and the bytes behind the final review link. |
| Navigation and final review | Two verified archived GET transitions reached one final view. Both review rows matched the independently declared answers. |
| Isolation | The compiled workspace used a headless browser over a private pipe. The archive recorded zero external deliveries, blocked requests, unmanaged children or unreplayed transports. |
| Reopen | The same source, candidate snapshot, verified documents and captured views were recovered from the workspace. |

Qwen ran in owned llama.cpp at 65,536 effective tokens with `xhigh` reasoning
and 16 verified completions. The UI run took 1,017.618 seconds. Native Job
commit peaked at 16.81 GiB with a 20 GiB limit. Sampled free host RAM bottomed at
8.50 GiB against the 6 GiB reserve. The runtime and both app instances closed.

An earlier setup attempt stopped before field entry because the fixture used
`entry.html` where the compiled route expects `index.html`. The corrected
fixture completed one eligible journey. Keep the setup stop in the record
separately from the form outcome. Broader holdout coverage and interruption
with native work in flight remain independent checks.

## Time by recorded checkpoint

The same run's Windows process-creation timestamp, digest-checked screenshot
files and terminal receipt give the following elapsed intervals.

| From | To | Seconds |
| --- | --- | ---: |
| Native model process creation | Initial contact view saved | 26.48 |
| Initial contact view saved | Attachments view saved | 326.53 |
| Attachments view saved | Final review view saved | 590.13 |
| Final review view saved | Native shutdown receipt | 49.99 |
| Native shutdown receipt | Completed API response saved by the controller | 1.33 |

The in-process field readbacks ran for 50.045 seconds on email and 46.266
seconds on the résumé. The 590.13-second interval includes attachment
planning, entry, readback and navigation, so it is the first interval to
instrument by model operation. These measurements describe one run.

| Private artifact | SHA-256 |
| --- | --- |
| Qualification and independent grade | `cae7189f11447a906e9f2e309d04bc9579f479c754461267c4a6eba3e308b54f` |
| Terminal preparation | `e77b6f0e75452b7ad968c70ea6a215574472c6e7f76a1848a5e652ec82235967` |
| Reopen verification | `2fae51d4a6c1526ae6170b98917642f764c280ad103bf661acc85b9fef26b18d` |
| First setup stop | `3efca655732bf9b33cc225f802641507468f3bd0174b8016049847494a173131` |

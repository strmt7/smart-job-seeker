# Ordered image readback on the owned runtime

The llama.cpp client now accepts two ordered local PNG images in one
structured request. Both public image methods use the same serializer.
The existing 8 MiB limit applies to the entire encoded request. The pinned
server documents PNG data URIs in image content parts. [Pinned server documentation](https://github.com/ggml-org/llama.cpp/blob/e300919cc704ddde3a8a8346a8714f57eeeee71b/tools/server/README.md)

## Compiled Windows comparison

Two fictional crops came from the earlier delayed-residence and unmounted
mailing-country rehearsals. Their printed labels differ. Both modes read
the same ordered image bytes and kept the expected text outside the model
prompt. Each mode owned its own Qwen 3.8 27B session.

| Mode | Labels correct | Native requests | Request time | Prompt tokens | Completion tokens |
| --- | ---: | ---: | ---: | ---: | ---: |
| One ordered pair | 2 of 2 | 1 | 75.323 s | 351 | 341 |
| Separate reads | 2 of 2 | 2 | 51.643 s | 433 | 231 |

The native receipts verified image order, effective 65,536-token context and
`xhigh` reasoning on llama.cpp `b12631` at
`e300919cc704ddde3a8a8346a8714f57eeeee71b`. The code, model weights,
projector and runtime profile matched across both runs. The paired sample
used 110 more completion tokens and took 23.680 seconds longer. This
comparison covers one label-reading pair.

The enclosing Jobs peaked at 18,198,765,568 and 18,502,823,936 committed
bytes respectively. The minimum native free RAM samples were 15,778,803,712
and 16,015,872,000 bytes with the 6 GiB reserve. Both sessions closed.
The host audit found zero matching processes, services, tasks or startup
entries. There were zero matches among the two new firewall event 2099 records.
Seven inference tests and Windows Clippy passed. One opt-in provider
test was ignored in the unit run.

| Private evidence | SHA-256 |
| --- | --- |
| Residence crop | `057421f2ce7a38850a3704ce7e63aaa332e395b257d90da3503ca4a55674d674` |
| Mailing crop | `b3631fa3db5fc39955be1dc92a3f6a4dacf9c8f5455c5c8027b5d954da14cbaf` |
| `target/paired-image-vision-run-ayz3kwtu/results.private.json` | `24b8b71569c6335ed622868a7d604127d28e6d6bb1c17a8be0f31179723dfa83` |
| Paired controller | `d9ae87fe0d253bdaa39e62c499af0476cb47a3f23986bb0e7b7f4bcd1b2fe7e7` |
| `target/paired-image-vision-run-w0pa1jwh/results.private.json` | `eff6e987a797fbe9122d9517d5451d1bb35e138d8b3093f8e5fe22c1818b6cec` |
| Sequential controller | `ef83090f19614c7d4d78f5f86ad40d3996932884ee2836fbd89b056c4367ac2d` |
| `target/paired-vision-research-fe8563f1/llama-server.native.json` | `92462e451a04ecf17e76a19a4e7c18e1668223dec74f33764a262142264c3f28` |

## Same-state pre-entry comparison

The same launcher accepts a private `--paired-fixture` with a scoped
`pre_entry` target in place of two unrelated expected labels. Both modes
read the frozen overview and the separately captured caption, printed label
and widget regions for the required country selector in the delayed-residence
rehearsal. The saved native record and independent control key bind the
section, type and expected label. The three native prompts passed the check
for excluded expected text. Each mode used its own owned session with the
same model, projector, build, 65,536 effective context tokens and `xhigh`.
[Original rehearsal](RECORDED_SELECT_ONLY_2026-11-25.md)

| Mode | Correct observations | Pre-entry result | Native requests | Request time | Prompt tokens | Completion tokens |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Separate reads | 2 of 2 | Matched | 2 | 296.337 s | 809 | 1,378 |
| One ordered pair | 2 of 2 | Matched | 1 | 451.639 s | 812 | 2,171 |

Both modes passed the app's existing comparison for the control type and
enclosing caption. The focused regression also verified the vetoes for a
contradictory overview and a mismatched caption. Windows app Clippy passed.
The paired request used 793 more completion tokens and took 155.302 seconds
longer. The scope ends at one saved pre-entry judgment. Entry, final review
and accuracy on unseen layouts require full-journey qualification. Use
separate reads for the next journeys. [Experiment plan](../architecture/PAIRED_VISUAL_EVIDENCE_EXPERIMENT_2026-11-25.md)

The sequential and paired controllers took 341.516 and 482.083 seconds.
Peak Job commit was 18,388,164,608 and 18,212,507,648 bytes. Minimum sampled
available host RAM was 14,836,850,688 and 14,565,171,200 bytes with a 6 GiB
reserve. Both owned runtimes closed. The closing audit recorded
29,711,798,272 bytes of available RAM and zero matching processes, services,
tasks or startup entries. No new firewall event 2099 was recorded.

| Private evidence | SHA-256 |
| --- | --- |
| Original terminal record | `7b38547db08bc41c3105fea786a50846c3624773da8efa83462ee5a32dfc767f` |
| Independent control truth | `39d128aed7e74318934a94ee2febd8de28e6f3c1bbb0dd2ca66c4fb772d55ee4` |
| Overview PNG | `89bc1c76d6adfb33bcca301c8df96e0247fd289f9c66f24bda0f0dc0b9907c82` |
| Separated detail PNG | `057421f2ce7a38850a3704ce7e63aaa332e395b257d90da3503ca4a55674d674` |
| `target/paired-image-vision-run-9i7efrrx/results.private.json` | `ac4da667e4fc9b8fd21a3b9f4343307fbec6da5ad6c7f9d0008c852f498de5b4` |
| Sequential controller | `c85aea97f4dc54decea90565f73c0ad5e687c8a0201b56f1016b071be17767df` |
| `target/paired-image-vision-run-klxoszkt/results.private.json` | `e7831c60856e362e864fa9730e63c31e6c04a39a520b76f8cd472b0230f56d30` |
| Paired controller | `36da7536276d70f125ca1666bdbe65c76847f3636097827e6a93d6f655b0dd03` |

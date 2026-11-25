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
comparison covers one label-reading pair. Full form judgments and any
workflow time gain remain unqualified. The app keeps its sequential
form reviews.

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

The qualification launcher accepts `--suite paired-image-vision` and a
`--paired-fixture` whose private JSON binds two image paths, hashes,
printed labels and the read mode. The next comparison should apply the
existing pre-entry comparison rules to the saved overview and detail from
the same action. [Experiment plan](../architecture/PAIRED_VISUAL_EVIDENCE_EXPERIMENT_2026-11-25.md)

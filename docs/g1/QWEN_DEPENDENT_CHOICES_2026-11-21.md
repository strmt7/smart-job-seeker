# Qwen replays with changing dropdown catalogs

21 November 2026. The compiled app at `9f3f217d` ran two frozen fictional
application copies. Both used the owned Qwen 3.8 27B runtime on Ollama 0.40.17.
Native allocation reported 65,536 context cells and Q8 keys and values. The
runtime selected `xhigh`. Each run had a 1,200-second workflow deadline, a
16 GiB process-job allocation and a 6 GiB host RAM reserve.

| Case | Independently verified answers | Unknown preference left blank | Review | Controller elapsed | Minimum free RAM |
| --- | ---: | --- | --- | ---: | ---: |
| Staggered catalogs inside the archived application frame | 3/3 | Yes | Final review verified | 986.156 s | 18.50 GiB |
| Replacement catalogs with an independent help frame | 2/3 | Yes | Stopped before final review | 1,239.494 s | 18.88 GiB |

## Completed development repeat

The first case repeated the two runs retained in the [staggered catalog
qualification](STAGGERED_DEPENDENT_CHOICES_2026-11-21.md). The first of those
runs failed native verification while the later catalog changed. The second
hit the host RAM reserve. The new run recorded two served archived reads after
the first selection and one reinspection. Native and visual observations
verified all three answers. A frame-bound native response with HTTP 200 and the
archived body digest bound the final review navigation. The review screenshot
showed all three expected rows. The independent grader found zero wrong,
unverified, unexpected or unbound entries and zero false-ready outcomes.

## First model run on the replacement-catalog fixture

The second case used the [separate frozen application](PREVIOUS_CHOICE_CATALOGS_2026-11-21.md)
and its original truth. Country selection caused three archived reads and one
reinspection. The country and residential city passed native and visual checks.
The address confirmation also matched the native value, and the saved detail
image shows the expected selection in that section. The local visual check
remained unavailable. The controller ended with an unverified entry and without
final review. The grader recorded two verified answers and no false-ready claim.

The native log records cancellation of the final generation request. The
saved field status does not identify the cancellation reason. Two earlier
generation tasks reached at least 3,965 and 2,549 tokens in the native timing
samples. Phase-specific timing and stop evidence is needed to locate the
work to remove within the existing deadline.

Both replay reports recorded zero blocked requests, cached non-read replies or
unmanaged child sessions. No applications were submitted. Both private runtimes
closed. The host audit found no matching test processes, loaded shared models,
rehearsal profiles or new matching firewall events. Windows boot time was
unchanged, and 37.82 GiB of physical RAM was available at the checkpoint.

| Private receipt | SHA-256 |
| --- | --- |
| Staggered case controller and grade | `5cf32035dd5dc2d59ff75db439b9444a9ce9cdbaa09455eeb885c8283a269742` |
| Staggered case native result | `5b30a00684914008c226e1bddc78bc0958929cff2d511ebabf0ae0492bd6fe3d` |
| Replacement catalog controller and grade | `dc741f10c9651451edf1ca4664c5522bab2bcb1c153680c3b1d80232c92aded3` |
| Replacement catalog native result | `b8586ad22b68f45bd2be0deb327412f738dde00b38b484b0f7765cdab91332b4` |

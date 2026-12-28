# Stopping a saved page preview · 28 December 2026

The Windows app retained the cancelled preview without a result. After
restarting the app, a new preview of the same copy found all 130 fields
and saved a screenshot. The summary listed 40 fields and marked 90 as
omitted. This exercise entered no answers and made no model requests.

## Reproduce

Use the existing private Windows package and build environment described
in the [qualification guide](../LOCAL_VISION_QUALIFICATION.md). From the
physical checkout run the following command with the package directory
containing the verified manifest.

```powershell
python -B tools/qualify_preparation_ui.py --inspection-stop --package $package
```

The launcher seeds a private workspace with a fictional HTML form. The
page creates its controls synchronously, without a test delay. The
isolated browser reports progress after resolving its first group of
field handles. The supervisor receives the task ID and phase over the
worker pipe. A lost notice cannot change saved results. In the workspace
the update appears in the existing live status region, consistent with
[W3C guidance on status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html).

1. Start a preview with only the job, saved copy and operation key.
   Wait for the matching task to report `checking_fields`. Reject
   preparation inputs or an early finish. Require the same reported
   phase in the supervisor's Stop acknowledgement.
2. Wait for a saved cancellation with no result and no pending work.
   Compare the source inventory, task, attempt and job. Read the
   summary from disk and retain its digest.
3. Close and reopen the workspace. Check the original cancellation,
   start a separate preview from the same source and verify the
   manifest, page bytes, displayed labels and selectors, omitted
   count and screenshot digest. Recheck the cancelled summary after
   each operation. Each app must exit and close its listener.

## Observations

Two Windows runs saw cancellation in 1.61 and 1.14 seconds, measured
from immediately before the Stop request through the first verified
terminal response, including polling. The second run added the summary
digest, sample and image checks. Its seed, debug build and API steps
took 96.36, 44.71 and 32.62 seconds. Both app instances exited with
code zero. Both listeners closed. The launcher removed all 2,009
staged files. Replay reported zero blocked requests, no delivery and
no loopback exemption. These results cover the fictional saved page.

| Second run input or output | SHA-256 |
| --- | --- |
| Package manifest | `be2b688b945d48a059163de499e5ddcec6d85daa97500ccc6ed9717ae1b33fa5` |
| Launcher source inventory | `36ee01d9c6901297405d32e0359445e0a73ac1d38519ee3804a7ebb89e5faa6f` |
| Windows debug app | `9978ca7acaa4e989cc093c4ef72c4c12625db94d276f393122a3837838235ab0` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Fixture | `0e75cdca87e458d42121297c23e3b9158fa7e2dbc16df14b5b5b5f9d4fc26520` |
| Recovered view | `ba7689f587acf90940aa6d3315d8845fb3209a476f15ac9af7656979127cf996` |

The supervisor sees the last reported phase. These runs cannot establish
which browser request was outstanding when Stop arrived. An exact
interruption test still needs an independent observation of a pending
request. Screenshot identity alone cannot establish visual correctness.
The [separate interface checks](../g6/WORKSPACE_LANGUAGE_2026-12-28.md)
use current web sources and simulated job responses. No result here
qualifies model entry, live employer pages or an installed release.

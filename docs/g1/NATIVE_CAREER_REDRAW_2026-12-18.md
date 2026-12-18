# Replacing a reviewed employment row on Windows

On 18 December 2026 the [native replay](../LOCAL_VISION_QUALIFICATION.md#mixed-employment-rows)
replaced a blank fieldset containing employer and start year on the fictional
`career-order` form. The page retained its URL, labels and selectors. Both
before and after PNGs had SHA-256
`504398d24a68b15ea0bccd0e9e3179c1266aeeb29ed1e4e9418873acd4ca0b0e`.

Before the fix, replacing the row after retrieving advice caused the second
fill request to report that the session had already been filled. The first
request had reached attempt recording before the browser refused entry.
The fill route now checks native control identity on the initial active page
as well as on rescans. Entry still checks the live page independently.

| Timing | Reviewed requests | Native readback |
|---|---|---|
| Before collecting the synthetic result | Two refusals, no attempt record | Seven blank fields |
| After collecting the result | Two refusals, no attempt record | Seven blank fields |
| Unchanged control case | One recorded fill | Maple Press and 2019 in the most recent completed job, five blank fields |

Both stale sessions required reinspection. The stable screenshot agreed
with native readback. The browser ran in an AppContainer with zero
capabilities and no loopback exemption. Each case recorded zero non-read
requests. No submission action was tested.

The test calls the application routes directly and supplies synthetic advice
with the current history digest. A live model running during replacement,
interaction through the rendered picker and navigation to a later section
remain separate checks. These three cases do not measure model accuracy.

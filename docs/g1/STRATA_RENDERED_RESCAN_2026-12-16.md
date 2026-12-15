# When a required field becomes visible

## Why a rescan was refused

The [frozen form](../../apps/web_app/tests/fictional-form-vision/conditional-contact.html)
and [answer key](../../apps/web_app/tests/fictional-form-vision/conditional-contact-truth.json)
were committed in `709aa9ac` before this exercise. Typing a name reveals a
required city input. The first review also proposes the applicant email.
Another section asks for a different person's email. The test deliberately
interrupts entry before either email can be entered.

The first run produced the right proposals but refused the rescan.
The browser had flagged a hidden required control at inspection. The old
[addition rule](STRATA_ADDED_QUESTIONS_2026-12-15.md) rejected any
disappearing review flag. That was too restrictive for this layout.

The inspection now preserves the number of hidden required controls
even when the displayed warnings are deduplicated. A candidate for a
new review must meet all the existing continuity and answer checks.
If there were hidden required controls, the initial flags must refer
exclusively to those controls, and each must reappear with the same
nonzero native node identity in the same document, visible and still
required. Lost, duplicated, reassigned or unaccounted nodes stop the
transition. No unresolved flag may remain. No prior approval transfers.

## Test architecture

```mermaid
flowchart TD
    J[Bounded Windows Job] --> P[Pair controller]
    P --> T[Compiled workspace test and restricted HTTP listener]
    P --> M[One admission and profile recovery]
    M --> U[Offline AppContainer for workspace]
    M --> F[Offline AppContainer for employer fixture]
    T --> N[Playwright workspace driver]
    N <-->|Authenticated pipe| U
    T <-->|Authenticated pipe| F
    N <-->|Loopback HTTP| T
    T --> S[Private Strata worker]
    T --> D[Encrypted workspace and attempt files]
    R[Independent storage check after exit] --> D
```

[Run both decisions](../LOCAL_VISION_QUALIFICATION.md#run-both-decisions-in-the-workspace)
on Windows. The driver switches between saved jobs before the first
approval. It checks the answer key independently. The server receives
the profile and the employer page. The answer key stays with the grader.
An old task identifier must fail to stop the new rescan. The UI hides
the previous controls during inspection and shows the closed-session
notice above retained answers when the review ends.

The test controller holds one account admission while two isolated
browser profiles have independent lifetimes. Each relay needs its own
cleanup reply. The launcher checks both exits, the expected closure
order and a separate storage-only reopen. No controller is needed for
the latter. The installed scheduler and real employer websites are
outside this exercise.

## Retained failed trials

| Trial | Observed outcome | Native report SHA-256 |
| --- | --- | --- |
| 1 | Correct first edit. Hidden required flag blocked the handoff. | `60b52add57a23d101664e11080aed6776e606f3f307b5f9961dcb82ef8bcc1d7` |
| 2 | Correct conflict. The grader treated a required blank as a completed answer and rejected it. Untouched inputs now use native snapshots. | `47045c3fd0706f0310ca7fca088eee5323407245dd8801c77e18779decd80c8f` |
| 3 | Stop reached the worker. The old controller waited for the workspace while the workspace waited for form shutdown. Closure was unconfirmed. The following run reported one profile recovered and none pending. | `5fb85d71432bf0998bf69af794eab1c0d62884680f4cec5163ce453bc80eab04` |
| 4 | Browser checks and the fresh storage test passed. The launcher also required a browser pair during the storage test and failed. | `89dd2e1fce30e238c66b024b01d097c5f7286c0938fcede5d36656de23efd0be` |

## Measurements

The shared read-only Qwen4-35B-A3B-Unbound-Compact pack ran through
Strata 0.1.79 on HIP with a 32,768-token context, xhigh reasoning,
int8 KV and memory-mapped PLE. Times include test setup and any build
inside the first process tree. Peak commit is for that Job. Available
RAM is sampled host memory. No model weights changed.

| Decision | Seconds | Peak commit | Minimum available RAM | Answer files | Screenshots | Native report SHA-256 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Stop during generation | 108.930 | 3.44 GiB | 22.08 GiB | 3 | 4 | `8c2327f1b59b49fb1ef686f8c560efa666d569a4692a977ccca00390b605173f` |
| Review and continue | 178.556 | 5.06 GiB | 20.92 GiB | 6 | 9 | `c0199539f9cfd6e95cf8134659e6f7805cbaa8d5a17b83b0c41ecc8353c812f9` |

Both passing runs used identical source, launcher, browser, profile,
UI input digests and initial screenshot. Both recorded one verified name
edit and one automatic rescan. Neither filled the emergency contact.
The employer fixture recorded zero non-read requests in both cases.
The test closed both browser profiles and independently reopened the
encrypted workspace, original listing and answer history. Both attempts
remained subject to manual review. Neither exercised submission.

- **Stop.** The workspace driver waited for the first generated token
  and a running response before choosing Stop page review. The form
  browser closed first. The workspace checked the failure response,
  removed its pending pointer and reloaded without another inspection,
  entry or visual review. The interruption record confirmed one edit.
  The worker scratch directory was gone. The earlier [recorded
  replay](../LOCAL_VISION_QUALIFICATION.md#stop-a-rescan-during-generation)
  also tested recovery after a stop. This run used live status replies
  and the actual worker at 1440 × 900. Mobile live recovery is untested.
- **Continue.** The old review was detached. A fresh proposal retained
  the name, and a second simulated approval entered city and email.
  The full image consumed 988 image tokens. The raw reading and live
  values both agreed with all three answers. The emergency contact
  email was read as blank. A different expected applicant email failed
  the comparison against those observations. No focused retry ran.
  The workspace browser closed first.

This is a regression case after diagnosis. The two passing decisions
exercise one layout on one host. They provide no estimate of success
on unseen platforms or fully autonomous journeys. Next, vary whether
the same control appears, an indistinguishable replacement takes its
place, or an earlier value changes before the new review is published.

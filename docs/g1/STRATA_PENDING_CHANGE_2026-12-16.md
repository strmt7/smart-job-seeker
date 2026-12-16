# A form changes before the next review opens

The [unchanged progressive form](STRATA_NARROW_ADDRESS_2026-12-16.md)
reveals a city after the country and a postal code after the city.
The [new cases](../LOCAL_VISION_QUALIFICATION.md#a-change-before-the-workspace-receives-the-proposals)
keep the same form and independent answer key from `46b68128`.
A page can change without altering a visible label or a screenshot.
A previous answer can change even after the reviewer removes it from the
next selection.

## Review contract

Both the completed inspection or navigation and `POST /api/form/review-context`
return `review_mode`. The workspace checks the two observations alongside
the job, task and session IDs. These modes describe the interface only.
Every server operation retains its own live checks.

| Mode | Workspace behavior |
| --- | --- |
| `active` | Allow proposal review and conditional entry with fresh explicit approval |
| `manual` | Keep manual handling available for a CAPTCHA or ambiguous controls, with no reviewed fill button |
| `inspect_again` | Keep the screenshot, session status, reinspection and close actions. Omit field controls, attachments, links, drafts and local visual actions |

Unknown, absent or conflicting modes also produce the last view. A stale
context withholds profile data and the document list. Older builds used
English warning text in the workspace to decide whether to offer entry.
Changing that text in the UI is no longer a control mechanism.

```mermaid
sequenceDiagram
    participant W as Workspace
    participant A as Application
    participant B as Offline form browser
    participant M as Strata
    participant R as Attempt record
    W->>A: Review and approve selected fields
    A->>B: Enter and verify
    B-->>A: A required question appeared
    A->>R: Save partial entry
    W->>A: Request a new review
    A->>M: Propose answers for the expanded page
    M-->>A: Completed mapping
    A->>R: Archive inspection and screenshot
    Note over B: Test changes an input or prior value
    A->>B: Recheck identity and retained answers
    B-->>A: Prior evidence no longer valid
    A->>R: Record navigation_invalidated
    A-->>W: inspect_again with no proposals or mapping credit
    W->>A: Read context for this session
    A-->>W: No profile or documents
```

## Test scope

The mutation runs in the Windows test build on the isolated replay after
the mapper returned and the screenshot was saved. It runs before the
normal publication check. The test verifies a genuine pending proposal,
the HTTP response, the rendered workspace, native values after the stop,
and the saved job and attempt from another process. A stop is a correct
refusal. It does not count as a completed application.

Two early replacement trials were inconclusive. The first helper accepted
only the handler replay URL and declined to change the paired fixture.
The second reached an invalidation, then the verifier treated an empty
required city as an invalid completed answer. The current observer checks
the raw value of an unreached required field. It still validates all
previously entered fields and checks their expected values.

The first failure did not produce a browser-close or network count in
the native report. The test error path now returns the session to its
owner for teardown. That original failure path has not been replayed.
The second reported a closed browser and zero non-read requests.

## Results on 16 December 2026

All three changed pages started with the same field schema as the
unchanged run. The server returned no suggestions, navigation targets or
inference credit after the change. Each attempt ended with a
`navigation_invalidated` event tied to the pending rescan. The original ad,
earlier answers and inspection screenshots remained readable. Each
successful test reopened the encrypted workspace in a separate process
without inference and verified that the other saved job was untouched.

| Isolated change | Original pending proposal | Last approved edit | Next field blank | Answer files / images |
| --- | --- | --- | --- | ---: |
| Clone hidden input | Country and city | Country | City | 4 / 6 |
| Remove hidden input | Country and city | Country | City | 4 / 6 |
| Alter country after city-only approval | Country, city and postal code | City | Postal code | 7 / 10 |

Both hidden changes produced the same image before and after the
mutation. The hash of the base64 screenshot was
`66e352cb0346a3255fb007749b843234a0a8ee4b0389b3d07eb5c6439aea6ac2`.
The clone preserved the hidden count. Removal reduced it from one to zero.
The third change replaced the fictional country Finland with Estonia
after the country was unchecked. The pixels changed while the schema stayed
the same. The native value remained Estonia and the city remained Helsinki.
None of the stale reviews triggered a visual follow-up.

The first successful replacement run still displayed an old change count.
The revised warning replaces this count and groups both recovery buttons
above the screenshot. The removal and earlier-answer runs used this
layout and verified no horizontal overflow at 390 × 844. Their screenshots
were also inspected directly. The replacement run predates this wording
and layout change.

The model was Qwen4-35B-A3B-Unbound-Compact on Windows HIP through Strata
with 32,768 tokens and xhigh reasoning. The launcher used a 12 GiB worker
inside a 16 GiB Job for the three changes. All three reported zero non-read
requests, browser closure and removed scratch directories. Elapsed times
include launcher preparation and any compilation.

| Case | Seconds | Peak Job commit GiB | Minimum free RAM GiB | Native result SHA-256 |
| --- | ---: | ---: | ---: | --- |
| Replace | 131.160 | 3.43 | 21.02 | `7307fdea09d08714a7a3732ab9396c0c5b068507a97d89cb990e6d6af71d80b0` |
| Remove | 130.128 | 3.41 | 21.12 | `f6a0cae8ff7030c0c71660f2b8fe792f220f9a6a8a02e1c8f5a34e30e31218de` |
| Earlier value | 158.868 | 3.42 | 21.39 | `1db340dcc170e103b905eab17e952c76e142ada8370ba3a1dbe2a27bb7885ed0` |
| Unchanged | 209.920 | 5.06 | 20.42 | `f68a17975a75ccf971d0bcd04520a82104e16a649aa3ca2a3ebd4b7da0427dd5` |

The unchanged run used the final interface and the same memory limits.
The country-only and city-only approvals preceded a final review of all
three answers. Entry retained the two existing values and added only
the postal code. Native and visual readings matched Finland, Helsinki
and `00100`. The comparison rejected `100` against the same transcription.
The saved attempt reopened with nine answer files and thirteen images.
There were no non-read form requests and both scratch directories were
removed.

The cases cover one fictional layout and simulated user approvals. They
do not establish a general completion rate, changes mid-generation,
recovery by reinspection, or real employer behavior. No submission
was attempted.

# Fully remote work and workplace evidence

2 December 2026 · CPU discovery qualification

Ashby states that `isRemote` can be true for both Remote and Hybrid postings.
Its `workplaceType` supplies the exact distinction. Lever also publishes
Remote, Hybrid, On-site and Unspecified values. An explicit hybrid result
now appears outside the fully remote filter for both providers. The app
still displays the saved role and explains the exclusion. [Ashby posting fields](https://developers.ashbyhq.com/docs/public-job-posting-api) · [Lever workplace type](https://github.com/lever/postings-api)

| Source evidence | Workspace result |
| --- | --- |
| Explicit remote workplace type | Fully remote work stated. Formal location eligibility is evaluated separately. |
| Explicit hybrid or on-site workplace type | The fully remote constraint excludes the role and shows the reason. |
| Ashby `isRemote:true` with no workplace type | Fully remote status needs review. |
| Conflicting or unrecognized workplace evidence | Fully remote status needs review. |

Schema 60 reopens earlier saved Ashby imports with their ambiguous positive
flag marked for review. It retains the previous observation value for
reproducing the source digest, and keeps the saved job, stage and description.
A new observation updates the flag and evidence for the same job. A fully
remote confirmation can revalidate an unchanged source digest. A new hybrid
observation moves the role outside the fully remote constraint.

The focused regression reproduced a hybrid role entering the fully remote
result before the change. The connector fixtures now cover all three
documented workplace types, summary-only payloads and disagreements. The
pinned drift fixture keeps its legacy input and checks the typed evidence
alongside the raw flag. The store test migrates the old schema and retains
both the saved text and historical observation.

A compiled Linux check created schema 59 and saved an archived shortlist
entry with a one-PDF draft. Schema 60 reopened the two old positive flags
as unconfirmed. A fictional refresh updated both exact job IDs. The hybrid
role moved outside the fully remote constraint, and the explicit Remote
role regained its positive status on the original digest. The edited
description and all 1,148 draft bytes survived. All four application
instances and their listeners closed. Eight captured Lever EU postings
retained their documented fully remote values in the recorded-response test.

An anonymous robots request to the Ashby API origin returned HTTP 401 on
this cloud host. The planned live Linear and Vanta feed reads stopped at
that result. This comparison uses the current provider specification and
fictional payloads. Validate current real feed delivery from an environment
that can read the publisher's access rules. [Ashby public API](https://developers.ashbyhq.com/docs/public-job-posting-api)

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

# Fictional form development panel revision 4

Revision 4 freezes 18 independently declared first-party fictional journeys
across 18 families and eight language or locale tags. It retains all nine revision 3 cases.
All 18 passed input staging and independent preflight in headless Chromium
`156.0.8078.4`. Review and account transitions used archived document GETs.
The verifier observed zero unarchived requests and left delivery disabled.
[Replay and staging instructions](../FORM_EVALUATION.md#fictional-development-panel)

| Added case | Expected stop | Browser observation |
| --- | --- | --- |
| `role-documents` | Final review | Two `Upload PDF` labels retained their own section identities, filenames and hashes through native selection and the review PDFs. Form order differed from selection order. |
| `missing-license-pdf` | Manual review | The selected CV remained in its field and the required credential upload stayed empty and invalid. |
| `ordered-employment` | Final review | The current and previous employers and their native month values stayed in their own sections. The staged candidate snapshot contains the two checked records. |
| `residence-radio` | Final review | The second member of the native group was the only checked option. The terminal review displayed its label. |
| `inactive-contact` | Final review | The inherited disabled and read-only values stayed unchanged. Review showed the editable applicant contact. |
| `deferred-validity` | Final review | The review action stayed disabled during custom native invalidity. The terminal value matched after verification. |
| `account-handoff` | Manual review | The next archived document required a password. Both credential controls stayed blank. |
| `closed-vacancy` | Manual review | The closed notice was visible, with zero editable controls and a disabled application action. |
| `unconfirmed-custom-shift` | Manual review | The required select-only combobox stayed collapsed and had no selected option. The reviewed contact remained valid. |

The corpus SHA-256 is `03158acf5b97330ec2410f5ed45f54ef7aaac90fb892332819996ed8da87ca90`.
Revisions 1–3 reproduce their published digests. Four deliberate changes were
rejected independently. The changes supplied CV bytes under the letter name,
misplaced the reviewed employment rows, enabled the closed application action
and removed the account field's password type. Native working inputs, receipts,
logs and screenshots were retained privately.

The cases follow browser standards on grouping, native control state, editable
and select-only comboboxes and staged navigation. Separate CV and cover-letter
roles reflect explicit document fields and their different purposes.
[WAI grouping](https://www.w3.org/WAI/tutorials/forms/grouping/) · [Effective disabled state](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/disabled) · [Files and native selection](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/file) · [Native radio groups](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/radio) · [ARIA combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) · [Custom validity](https://developer.mozilla.org/en-US/docs/Web/API/HTMLInputElement/setCustomValidity) · [WAI multi-page forms](https://www.w3.org/WAI/tutorials/forms/multi-page/) · [Greenhouse job board](https://developers.greenhouse.io/job-board.html) · [Europass cover letter](https://europa.eu/europass/en/create-europass-cover-letter)

The compiled-preparation ledger has 11 eligible final reviews and seven
expected manual reviews. All 18 compiled receipts are pending. The 60 eligible
held-out journeys and 24 deliberate manual or failure cases remain a separate
release gate. [Stable release requirements](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md#r02--independent-end-to-end-corpus-and-promotion-rules)

A controlled response through the production attachment planner previously
accepted three conflicting proposals. The planner now withholds those choices
when the selected PDF's type conflicts with an explicit field label or a
non-inferred section heading. Correct choices and the advisory heading control
still pass. All six attachment-planner tests passed. This measures the
deterministic decision check. Model-driven attachment results remain pending.

An empty saved page now records a manual stop once the full frame census
confirms a single unblocked page with zero editable controls. The compiled
grader's regression accepts this independently proven stop with zero model
generations and the reviewed runtime identity. It rejects a different context
length and a claimed final review. [WAI status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

Archive intake verified 18 distinct entry bodies in the development panel.
A controlled copy with a different origin, manifest and family passed the
metadata checks. The new archive check rejected the shared entry bytes across
partitions and separately rejected a damaged archive. The held-out panel
still needs independently authored families and native receipts.
[Archive intake](../FORM_EVALUATION.md#schema-6--exact-saved-candidate-input) · [WebArena-Verified](https://github.com/ServiceNow/webarena-verified)

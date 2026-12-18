---
name: form-perception
description: Diagnose and qualify local-model recognition of browser forms using native control identity, screenshot grounding and final-state evidence. Use when the actor confuses repeated labels, controls, groups, frames or rendered values.
license: MIT
---

# Form perception

Follow [repository instructions](../../../AGENTS.md). See the optional
[local model qualification](../local-model-qualification/SKILL.md). Exercise
forms in owned, isolated rehearsals with fictional inputs. Inspect permitted
public pages read-only.

Admit a runtime for visual grading only after it has consumed actual pixels
from the current observation. A text planner, accessibility tree or cached
description alone cannot certify rendered values. Keep the case in the
denominator and report the missing capability when visual input is unavailable.

## Reproduce the first disagreement

1. Freeze the case, expected scope and final state before running the actor.
   Identify the first failing primitive: discovery, visual reading, intent,
   typed execution, value readback or terminal review.
2. Bind the observation to the current document, frame, page state and
   screenshot. Inspect native role, visible label, group ancestry, requiredness,
   current value, bounds and active control. Treat a heading and its relation
   to the control as separate facts.
3. Use the overview to locate context. When nearby labels collide or details
   are clipped, take a fresh native-bound crop with the control, visible label
   and ordered caption boxes. Ask the model for literal transcriptions and
   control type. Keep expected strings, candidate values and grade rules
   outside the image prompt.
4. Reconcile the visual read with the current native control. When identity
   remains ambiguous, preserve both observations and return the specific
   review reason. Reacquire identity after a redraw, navigation, section
   change or validation update.

For two fields named “Email address”, compare each field's own visible
section captions before mapping a fact. An unknown referee address stays
blank. Check the actual input and final review to detect a scope swap or an
unexpected populated field.

## Verify the change

- Treat a matching screenshot, schema and answer as insufficient evidence
  of native identity. Pair an [identical replacement](../../../docs/LOCAL_VISION_QUALIFICATION.md#identical-replacement-controls)
  with an unchanged run. Check stable backend identifiers across ordinary
  reads, document loads and individual control replacements before model
  loading. Keep those identifiers inside the browser session.
- For a conditional form, reproduce timing failures with a scripted driver
  first. Change a field during preflight, reveal a control on the first edit
  and report a delayed network event between edits in separate cases. Check
  the exact last action and the untouched controls. A final error alone can
  hide an extra write. Read untouched inputs directly. A required blank
  can be correct at a checkpoint and invalid for completion. Validate entered
  answers against both their expected values and browser constraints.
  Use the [dropdown case](../../../docs/LOCAL_VISION_QUALIFICATION.md#a-field-appears-during-entry)
  for recapture or the [rendered decisions](../../../docs/LOCAL_VISION_QUALIFICATION.md#run-both-decisions-in-the-workspace)
  for handoff and stop behavior. Verify control identity across hidden and
  visible states. Preserve partial evidence and require a fresh review
  when the approved scope changes. Use the [three-review case](../../../docs/LOCAL_VISION_QUALIFICATION.md#consecutive-required-questions)
  for changes to retained answers or successive reveals. Check the exact
  surviving nodes and completed answers at every step. An earlier answer
  can remain binding even when omitted from the latest selection. Use the
  [narrow workspace](../../../docs/LOCAL_VISION_QUALIFICATION.md#three-reviews-in-a-narrow-workspace)
  to check the actual selections. For a wrong subject or time period,
  distinguish an omitted suggestion from an explicit review hold. Test
  misleading autocomplete hints with and without model inference.
  Use the [residence cases](../../../docs/LOCAL_VISION_QUALIFICATION.md#current-and-former-residences)
  to distinguish deterministic holds from model interpretation. Report
  each source separately before crediting language transfer.
- Pair a small positive case with at least one plausible nearby wrong answer
  or stale observation. Cover clipping, conflicting text and unknown facts
  when they explain the failure.
- For repeated labels, check [caption geometry](../../../docs/LOCAL_VISION_QUALIFICATION.md#identical-labels-for-different-people)
  before running the model. Verify the untouched group after every edit.
  Keep first readings, focused retries and wrong-answer checks separate.
  When a close-up was expected but never ran, check the saved capture,
  freshness event and final page identity before rerunning inference.
  For the rendered workspace, select the [case that exercises the
  change](../../../docs/LOCAL_VISION_QUALIFICATION.md#choosing-a-workspace-case).
  Compare common inputs and check both jobs after reopening. Keep injected
  previews scoped to component tests. Never count an incomplete reading
  as a match or turn a worker failure into a user stop.
- Run the production path with the managed local model. Inspect the exact
  request's image digest, observed response, native before/after values and
  every terminal review row. Report grounding, fact matching and completed
  journeys separately.
- Use independently authored held-out layouts before promoting a generic
  repair or reusable procedure. A template-specific hint requires explicit
  scope, expiry and evidence. Keep every earlier stop in the record.

Use the [form grading contract](../../../docs/FORM_EVALUATION.md) for evidence
fields and the [form release plan](../../../docs/FORM_INTELLIGENCE_RELEASE_PLAN.md)
for comparative experiments.

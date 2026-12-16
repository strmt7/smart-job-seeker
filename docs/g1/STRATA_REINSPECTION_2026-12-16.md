# Explicit reinspection after a hidden control changes

## Why another inspection mattered

When a page revealed a new question, a successful earlier entry remained
a condition of automatic continuation. A manual inspection could previously
discard that check when the one-use extension had already been consumed.
The interface also treated the suggestions as an ordinary new list and
preselected fields even after retiring the previous plan.

The current [reinspection path](../../apps/web_app/src/form_links.rs)
retains the earlier answers when inspecting the same page again before
another batch. The browser may refresh its observation of hidden required
controls only during this fresh inspection. It checks the origin, exact URL,
request counter, document roots, loader, frames, embedded scope, ordered
visible controls, field bindings and schema. Earlier values must match.
The browser compares only against the newly pinned observation when the
review opens and again before entry. Automatic continuations still require
the original strict addition proof.

The completion response includes `requires_selection`. A recovered review
starts with unchecked suggestions. Selecting a field or editing its
answer opts it into the new batch. The handler rejects an omitted selector
list. An empty selection with no manual answers still cannot produce a
batch. Further changes to the form or earlier values require another review.

## Windows replay on 16 December 2026

The [procedure](../LOCAL_VISION_QUALIFICATION.md#return-to-a-changed-form)
used the same frozen HTML and answer key as the
[earlier stop](STRATA_PENDING_CHANGE_2026-12-16.md). Two isolated headless
browsers drove a 390 × 844 workspace and an offline form. The production
HTTP handlers used a fictional replay in place of the employer browser
launcher. Strata ran Qwen4-35B-A3B-Unbound-Compact on HIP with xhigh
reasoning and a 32,768-token context.

| Step | What happened |
| --- | --- |
| First approval | Country was entered. The city input appeared. |
| First rescan | The test cloned a hidden postal-code field after the model prepared the next proposal. The pixels were identical. The proposal was invalidated before entry. |
| Explicit reinspection | A new task and session opened. Neither checkbox was selected. A separate request omitting the field list failed before an edit. |
| Second approval | Only city was selected. The original country remained in place and the postal-code question appeared. |
| Third approval | The two earlier answers already matched. Only the postal code was entered. |
| Final review | Native and visual readings agreed on Finland, Helsinki and `00100`. Comparing the same transcription against `100` failed as expected. |

There were four distinct inspection tasks and four distinct sessions.
The archive held exactly three field requests, matching the
[unchanged run](STRATA_NARROW_ADDRESS_2026-12-16.md). The retired
inspection had its own image, question record and invalidation event.
A separate process reopened ten answer records and fifteen images without
loading the model. The attempt retained its manual review status. The
form browser observed zero non-read requests. No application was sent.

The main run took 287.965 seconds including compilation. Peak Job commit
was 5.06 GiB and minimum sampled free RAM was 20.87 GiB. Both scratch
directories were removed. The private native result SHA-256 was
`d4c6ef2ca24f17ec5c8005822d12a710432b5ebaa2ccee1da12765378121be9e`.

## Editor layout

That run exposed a clipped profile selector and a checkbox on its own
line. A separate compiled-workspace check exercised the updated editors
with fictional country and city fields at 390 × 844 and 1440 × 900.
At both sizes the checkbox aligned with the label, the tested profile
options fit the available width and using the second saved value selected
only the second field. Both screenshots were inspected. The UI result
SHA-256 was `d686654da9b9201ee6df981ab31d5dcff5ac757e3208ec7826522eebe8b759e7`.

This was one known form with simulated approvals. The later layout check
did not repeat model inference. This result does not cover recovery from
a changed country, a different visible control, live employer navigation,
arbitrary profile option lengths or automatic submission.

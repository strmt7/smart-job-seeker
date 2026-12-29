# Which form receives the upload? · 29 December 2026

A job page can include a newsletter, support form or a separate application.
Showing the total number of controls can hide the difference. **Last link
checks** now says when an email field and file upload share a form, belong
to separate forms or have an uncertain association. No relationship is
reported when either field is absent. A shared form could still be a
support request. No result authorizes entry, navigation or submission.

## Read the browser's association

The [HTML standard](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#association-of-controls-and-forms)
describes ownership changes and the [form attribute](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/form)
can override ancestry. The [standards discussion](https://github.com/whatwg/html/issues/2928)
and [external inputs example](https://stackoverflow.com/questions/6644128/html-input-field-outside-of-a-form)
show why containment alone is unreliable. The [Lever application guide](https://help.lever.co/s/article/Configuring-your-Lever-Application-Form)
also illustrates why required fields vary.

The live check reuses the native question identities collected during
inspection. It groups eligible email and file inputs by document root and
browser-resolved form. A common pair is sufficient to report one shared
form. A claim of separation requires complete ownership evidence for
every relevant input. A missing owner or unavailable native inspection
leaves the relationship unknown. Replacing a control or its owner during
a check invalidates the result even if the labels and selectors match.
These native identifiers are never written to the link summary. The
optional field preserves the [previous format](LINK_CHECK_HISTORY_2026-12-29.md).
A new observation replaces the previous one only on collection.

## Windows offline check

Run `tools/qualify_review_ui.py --native-link-checks --browser-bundle <engine>`.
Four script-free fixtures showed the same two Greek labels and had identical
PNG digests over the captured 560 × 220 region. The file input was inside
the second form throughout. Only its explicit destination and the email
autocomplete hint varied.

| Fixture | Browser observation | Non-read requests |
|---|---|---:|
| Upload assigned to the contact form | Same form | 0 |
| Upload assigned to the other form | Separate forms | 0 |
| Upload assigned to a missing form | Unknown | 0 |
| Plain text input without an email hint | No pair reported | 0 |

The initial native run took 45.31 seconds inside the compiled test.
The supervised build and run took 156.84 seconds and peaked at
4,537,233,408 bytes of job commit. The scratch directory was removed.
This exercise covers native browser evidence. It does not measure employer
page prevalence, reliable job identification or local model accuracy.

The separate Job details check used a fictional response with split forms.
We inspected the 320 and 1,440 pixel screenshots and exercised both
display switches, reset and the Links shortcut at eight widths from
246 to 1,440 CSS pixels. Seven browser processes were audited, cleanup
completed and no requests were recorded. Across both exercises the
Windows event log showed ten matching firewall rule additions and ten
removals. The host audit found no remaining project processes.

The focused application run passed 29 tests with 24 skipped. The eight
storage review tests, three launcher tests and 206 JavaScript UI files
passed. Older observations round-trip without a new association. The
storage and display checks use separate inputs. A full employer-page
to reopened workspace test remains open.

## Visual review

[JSON Schema](https://json-schema.org/draft/2020-12/json-schema-validation#name-maxlength)
defines length in characters. The previous validator counted UTF-8 bytes.
The new validator and model contract share a 200 Unicode scalar limit.
Tests include ASCII, Greek, CJK and supplementary characters at 200 and
201, plus unsupported and invented quotes. See the [Unicode test discussion](https://github.com/json-schema-org/JSON-Schema-Test-Suite/issues/829).
The app displays an identical quote once when both checks agree.

The opt-in `native_page_advice_checks_form_listing_and_closure` test now
checks the installed Muse profile through Strata, including image digest,
image tokens, follow-up task, reasoning and listener ownership. Its old
engine and fixed context assertions did not match the Windows runtime.
A fresh model run remains open. Repeat with the frozen application, listing
and closure pages before broadening to unrelated forms and multilingual
pages. Record native ownership and model interpretation separately.

The [follow-up](ROLE_PAGE_REVIEW_2026-12-29.md) adds three page sizes and records the first Muse result.

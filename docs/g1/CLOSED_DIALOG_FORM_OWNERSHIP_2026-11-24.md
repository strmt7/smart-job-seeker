# Form ownership in closed dialogs

2026-11-24 · R02 and R04 · Windows x64 · isolated saved-form replay

The fictional employment workflow on `fc6aac66` stopped at the read-only list
with `page_needs_review`. Its required editor fields already existed inside
a closed HTML dialog that had its own form. The same archive, candidate and
independent answer key were retained for the repeat. The earlier failure stays
in the record, and the layout now counts as development evidence because it
informed the fix. [Original frozen case](EMBEDDED_REHEARSAL_RESOURCE_STOP_2026-11-24.md)

The browser now checks whether a hidden field and its native form owner are
contained in the same closed, non-rendered dialog. It checks the owner's native
controls and explicit form references in the same DOM tree. This includes an
external image submitter, which the HTML specification excludes from the form
controls collection. If the observation cannot establish separate ownership,
the existing review stays in effect. The additional observations share the
existing control and visibility-time budgets. [HTML dialog](https://html.spec.whatwg.org/multipage/interactive-elements.html#the-dialog-element) · [Form ownership](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#association-of-controls-and-forms) · [Form elements collection](https://html.spec.whatwg.org/multipage/forms.html#dom-form-elements)

## Native results

One scripted journey passed from the first employment form through the read-only
list, the same-document modal editor and the final review. The two page changes
matched archived bodies and native main-document responses. The editor contained
four fields. Three values were verified there, including the label `September`
and option value `month-09`. The fourth field, optional supervisor, stayed
empty. The final DOM and inspected screenshot agreed on all five answers in
their two employment groups.

The focused native matrix passed eight of eight states.

| State | Editable controls | Hidden-required review |
| --- | ---: | --- |
| Closed dialog with a separate form, including a field named `elements` | 0 | No |
| Closed dialog with an explicitly hidden required field | 0 | No |
| Hidden dialog field owned by the form outside it | 1 | Yes |
| Dialog form with an image submitter outside it | 0 | Yes |
| Closed dialog rendered by a CSS override | 1 | No |
| Hidden field in an open dialog | 0 | Yes |
| Hidden field with no form owner | 0 | Yes |
| Ordinary hidden required field in the active form | 0 | Yes |

These two tests ran in one bounded Windows Job. Peak Job commit was 1.070 GiB.
Both browsers drained, and their native receipts record zero external deliveries.
The initial harness compile failed on a missing test-only base64 dependency.
The test now preserves the browser's original encoded image and verifies the
digest before offline decoding. An initial matrix attempt also failed because
the fixture builder requires a fresh path. It now writes under a new child
directory. Neither harness failure supplies product evidence.

The model still needs to complete this case using the owned 64K Qwen runtime,
with native and visual scoring. The closing sample showed 22.53 GiB available,
below the saved workflow's 24.75 GiB preflight. A separate held-out archive was
frozen before any browser or model observation. It remounts the form within an
ARIA tab panel, then reports both employment groups in tables. Its answer key
requires five supported values and a blank optional reference phone. The earlier
model stop during the full embedded journey remains open. Ollama remains
available until the paired migration criteria are met.

## Windows integration and teardown

The earlier separate-page list and in-page editor regressions both passed. The
Windows workspace run passed 1,578 tests and separately accounted for 676 ignored
cases. Warnings-denied Clippy, formatting and the canonical optimized Windows
build passed. The source and frozen inputs matched their relevant initial
snapshots in each controller.

The closing host audit found zero matching processes, scheduled tasks and startup
entries, and zero resident comparison models. The service CIM query was
unavailable. The registry fallback found no matching readable service paths,
with four inaccessible keys. Zero rehearsal package folders and state files
remained. Neither of the two new firewall event 2099 records matched the
development runtimes. This is a post-teardown observation.

## Retained evidence

The three primary-source captures returned HTTP 200 and passed substantive
content checks using the isolated provider `0.9.5+flitzzip.portable2`. Native
replay, sources and screenshots stay outside Git under ignored `target/`.

| Private receipt | SHA-256 |
| --- | --- |
| Baseline journey stop | `43afe078d8d5ab4bf95349b2fb8f4bda8a7aa919e97c310d4565630946686bf6` |
| Scripted journey | `116cb7b054603b32164975eeb862624b2874707d75882fdca5bc429636f4aa04` |
| Native ownership matrix | `5a8b8a9be8550fb1da067a865a5a4fc84e1333caa904b5eb50f1d235cfaee1c9` |
| Inspected final review PNG | `db4c1882f3ae4a291ac0e4f364229f67544f2dc9ee4913169f0e8abe5c676ced` |
| Native qualification controller | `a750321f02084cd553ab0f946e0a1203389e917da21857608915f4bb8250d464` |
| Input-bound development corpus | `720f5429cb74d3963fb5033afcf973c200425ddd3bb1d4916ecdd803fbeca92d` |
| New held-out tabbed archive | `ddb62cc26f640cea6f659662e51b106b4ab7ca789657b5503251ceaa2b3191da` |
| New held-out independent answer key | `36dbe16cfaac06cdf80065b3a5149f4f1368d9640bbbd58ce700014417ef2b97` |
| Earlier separate-page list regression | `0aafc8cb5836c71404ebb85f66f1f927ee9fe8caaa504dfd5f1a5638e73be043` |
| Earlier in-page editor regression | `c79bb055c6b57cea5ae534d676e61662ad4d5cfd99f5418dff0723d28141789a` |
| Windows test, lint and build controller | `bc1acdce005bba543ee5354818f92a9a0a0f6137f46ada08552243cd864ddde9` |
| Canonical Windows executable | `26338736f222ab0d9de26391baeccc7b3b525a11e70c1456848d92b076bbc17e` |
| Closing host audit | `a82a019fe4bf182268b735cf885c769140f1a851852cf021f4294c6c9081d122` |
| Registry, firewall and profile observations | `15c9dac84b0131633a221ea153b105676662e08396a05d6a22e1657b33f9814c` |
| Dialog specification capture | `1e3b52316449d352ef820b8b105c78d17c370ac124ddcaf3f642fa473626c260` |
| Form ownership specification capture | `082cada7facea36e205888f38cb3cbc5b8ae3e568d1b745f8badcc83c9151d59` |
| Form elements specification capture | `2abf81235fdb2a2c0ecf246760e2f94f88b3939145f607432d4a71bf60b5e2f4` |

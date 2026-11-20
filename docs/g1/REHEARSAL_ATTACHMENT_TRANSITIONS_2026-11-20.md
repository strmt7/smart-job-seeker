# Verifying attachments after saved navigation

The saved-form runner retains the native document transitions from entry to
review. When an original file input belongs to an earlier document, the
runner checks that the transitions reach the current review document from
the exact document where it verified the file. The staged file must still
match its verified size and digest.

The driver matches the file to one visible review row by its section and
label. A browser-local, same-origin Blob link can provide the file bytes
from that row. The driver reads them in the isolated browser world and
compares the size and SHA-256 with the prepared file. It rechecks the row,
link and native summary after reading the attachment set. Visual review
and native readback still have to agree. [File API](https://www.w3.org/TR/FileAPI/), [Fetch scheme handling](https://fetch.spec.whatwg.org/#scheme-fetch)

## Native fixture

The fictional three-page form took a résumé and cover letter in separate
file inputs. The final document contained two preview links and no editable
fields. Both original file controls were gone. The driver verified both
PDFs through their actual Blob bytes and their bound navigation history.

With only the second transition supplied, the first attachment stayed
unverified and the second still matched. Substituting same-size bytes under
the first filename returned a difference. Replacing that link with a
server-hosted link left the file unverified without a browser request to
the link. The PDF for the second row remained verified in both cases. The
browser closed and the replay retained zero blocked requests.

The first fixture run used the simple field-entry helper and therefore had
no progressive file witness. The corrected fixture used the production
field-entry path. The initial failure and successful native report are
under `target/recorded-attachment-transition-fc47fe87/native-first/` and
`target/recorded-attachment-transition-fc47fe87/native-progressive/`.

The Windows workspace passed 1,493 tests with 630 ignored. Warnings-denied
Clippy, the debug build and JavaScript syntax checks passed.

## Qwen rehearsal

The saved form exposed each upload on its own page. Qwen 3.8 27B selected the
correct PDF for each field and read both filenames in the final summary. The
browser independently rechecked the summary and matched both PDF digests
against the frozen fixture. Both rows used the browser-local link evidence
after the original file inputs were gone. The replay reported zero blocked
requests and no external delivery.

Ollama 0.40.16 loaded the native vision encoder at 16,384 context tokens and
reported offloading all 66 layers to the GPU. All 12 image requests completed
naturally. Five requested `xhigh` and returned separate thinking. Literal
reads and the quick first passes used their existing non-thinking profiles.
One focused control read used 4,199 output tokens at `xhigh` before completing.
The model and sampling settings were unchanged for this checkpoint. A separate
matched comparison documents the earlier intermittent blank read and what it
could reproduce. [Literal readback comparison](LITERAL_PRIMARY_READBACK_2026-11-20.md)

The owned model rehearsal took 490.701 seconds including setup. Its 966 RAM
samples measured a minimum of 16,993,652,736 available bytes. The model session
closed. The host snapshot found no matching development processes, resident
models, or isolated browser profiles. None of the 12 new Windows firewall
records matched the tested browser or model executables.

The frozen oracle is under `target/recorded-attachment-transition-fc47fe87/`.
The complete native result and image-call receipts are under
`target/private-rehearsal-qualification-qfwva5ko/`. The launcher receipt for
that run did not list the attachment inspection script, mapping prompt or
generation profile as separate files. The harness now records them.

This qualification covers top-level, same-origin saved navigation and
browser-local review links. Server-side retention, redirected or replaced
frame routes and held-out layouts remain open.

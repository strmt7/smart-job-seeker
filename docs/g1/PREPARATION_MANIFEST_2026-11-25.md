# Saved preparation file inventory

The app publishes `preparation-manifest.json` in the application record when a
saved-form rehearsal returns a result for selected candidate inputs.
It lists the saved posting, candidate snapshot, selected PDFs, linked PDF
checks, answer files and screenshots with their byte counts and SHA-256
digests. It records the run and request identities, the original saved page
reference and whether a final review was captured.

The owner verifies the selected PDFs and worker-recorded screenshot and
entry digests while publishing. The encrypted run ledger binds the report,
which in turn binds the manifest. Report readers check the manifest digest
before restoring the result. The existing PDF and screenshot readers still
check the files they serve. If inventory creation fails, the review view
shows the problem and keeps the available files accessible.

## Windows evidence, November 25, 2026

Twenty-three capture tests passed, with one opt-in test ignored. The suite
rejected a changed screenshot before publication and reported unavailable
evidence after an equal-length edit of a committed manifest. Clippy and the
source-copy interface tests passed.

The compiled app opened the fictional byte-bearing résumé case headlessly
and reached the model-unavailable review state. Reopening showed the file
inventory and retained manual review. An independent read verified all six
entries, including two PDFs and one screenshot, and matched the manifest
to the report's digest and run identities. The app closed with zero page
errors and zero external browser requests. The UI stage took 28.301 seconds
and its enclosing Job peaked at 399,777,792 committed bytes.

The evidence is under ignored `target/preparation-ui-o2a806h_/`. The controller,
terminal report and manifest have SHA-256 values
`b07bb6a3981bbbb6c2889e3ab8e239e4a1dc94f78a1a89ed6f06fd32b2588ac1`,
`a7a66dc92ec39beaacc7f13e14db94b01c349fe8da653273a62812be05db8917` and
`47181ed5fdde9aa4f567ab68134b9cfca82e0b613c130862c471fed47953bf6e`.

The compiled run covers archive publication with selected materials while
preparation needs review. Entered-answer integrity is covered by the
fixture test. The full native-model upload and review, a manifest for
failed or interrupted runs, email packaging and disk-pressure recovery remain
pending.

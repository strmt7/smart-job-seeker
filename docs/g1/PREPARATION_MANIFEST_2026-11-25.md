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
fixture test.

## Interrupted preparation

The recovery worker inventories retained files after it verifies the prior
runtime has exited. It publishes `interrupted-preparation-manifest.json`
and commits the digest with the cleanup acknowledgement for the same
request. Availability describes the saved files. The run stays interrupted
and an uncommitted worker report stays outside the recovered result.
Recovery can reuse an identical manifest after a second interruption.
A changed manifest makes the inventory unavailable while preserving
the interrupted outcome and access to individual files.

The compiled app reopened a copy of the rehearsal stopped by the RAM
reserve. It verified 21 inventory entries, including two PDFs, two answer
checkpoints and fourteen screenshots. Both recorded checks remained
visible, and a same-size manifest edit made the inventory unavailable in
the installed read path. The first UI check found that the panel read
before recovery finished. After sequencing the read behind recovery, the
headless UI check passed in 5.207 seconds. The listener and worker trees
exited, with zero page errors and external browser requests.

Two source-run store tests, 24 capture tests and the interface checks
passed. One opt-in capture test was ignored. The headless controller,
recovery report and manifest under `target/interrupted-manifest-ui-heccz2nl/`
have SHA-256 values
`40aadb6b54bdef5428b2ecd5bdbd4e8b28173335a99a94349574e40eb6bc32f5`,
`289c0b2b29e2d63976fd9ed4590cd9686d4090e9d9a865f7f5ddf6085edc9341` and
`3552765d765304fd0dfb6bf27b91c2d671c9e9f3b8d69b7c70c807902ce47888`.

The subsequent [compiled native résumé journey](RECORDED_SELECT_ONLY_2026-11-25.md#compiled-native-résumé-completion)
verified its final review and all 28 entries in the completed manifest.

## Failed or cancelled preparation after teardown

A drained rehearsal can stop after writing files and before returning a
worker result. The terminal report binds `stopped-preparation-manifest.json`
to the job, attempt and request. The inventory describes which file bytes were
retained at that point. The original stop and its reason remain visible. Entry
verification and final review remain unverified. If publishing or reopening
the inventory fails, the saved details report it as unavailable and retain the
original outcome.

Fictional workspace tests exercised failure, cancellation, reopening, an
edited manifest and an occupied publication destination. Native failures with
unconfirmed teardown, email packaging and disk-pressure recovery still need
qualification.

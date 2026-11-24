# PDF and visual-check custody in saved rehearsals

24 November 2026 · Windows x64 · Change based on `4f60fa49`

The offline PDF picker can link a saved visual check for the selected job and
PDF. Changing the file clears its selection. The preparation worker verifies
the review against the actual PDF and current job and candidate context before
copying it. It saves the PDF and the advisory check in the new attempt and binds
their hashes to the candidate snapshot. Findings remain visible.

The terminal report commits the snapshot identity with the run. Opening the
saved rehearsal verifies the snapshot, PDF bytes and linked check on the
report worker. A missing or changed file yields evidence unavailable. A valid
archived check from an earlier context remains inspectable with an explicit
warning. Legacy results retain their existing presentation.

| Check | Observed result |
| --- | --- |
| Windows application suite | 1,007 passed, 439 ignored. The new fixture linked a current check, reopened the run, detected a changed candidate context and refused both a modified archived check and a modified PDF. A different candidate-input report also failed verification. |
| Windows lint | Passed on the qualified backend. The later presentation edits changed only the client script and theme. |
| Focused browser-script suites | Four passed on the final client. The picker retained only a current check selected for the correct PDF and cleared the link when the PDF changed. |
| Rendered picker | Three headless Chromium views passed at 1,000 px, 320 px and 720 px with 200% CSS zoom. Inspecting the screenshots led to clearer spacing and selection copy. The final fixture had zero outgoing requests and its browser closed. |

The native run used fictional fixtures and the rendered picker used mocked
review results. These checks cover the input custody and review presentation.
Full application completion on unfamiliar forms remains a separate
qualification.

| Private result | SHA-256 |
| --- | --- |
| Bound navigation | `4b23668a5b28a85d0985d218bc07eacc0d4cb9d179618e4bc5255689e274146f` |
| Windows application and lint | `fbae1da70246456c68641c7a9e6c28d7eb1de93ff47d0c4a6c7b96cbf59fda6d` |
| Final browser-script checks | `2332bc01e6a411c0704627bf065b94a75c65fdf2b9e6222dac4b0c3f0109452c` |
| Final rendered component | `18e8de4ff0837a9ad524d8784564d5318db719688dc1aa217e566ebec2c9da57` |

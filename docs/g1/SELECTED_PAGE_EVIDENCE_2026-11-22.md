# Windows selected page evidence and draft archiving

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

On Windows, selected page details, saved-question history and answer requests share the existing contained evidence worker. The worker verifies the selected attempt and any committed report receipt. The owner uses the current job, qualifications and profile when projecting evidence or authorizing a draft. The existing file and transport budgets still limit each request. [Evidence worker](../../apps/web_app/src/source_report_read.rs) · [Question inputs and archive](../../apps/web_app/src/source_answer.rs)

Answer completion checks the bound report and current inputs before asking the worker to save. The worker reads the source again, syncs the staged draft data, publishes without overwriting, and verifies the saved contents. A matching existing draft permits an exact replay. The owner then rechecks the answer binding before responding. [Pinned tempfile publication contract](https://docs.rs/tempfile/3.27.0/tempfile/struct.NamedTempFile.html#method.persist_noclobber)

## Compiled comparison

The baseline at `db0dd482` and the final candidate used the same fictional job, qualifications, saved page report and draft through the normal authenticated local API. The harness held an acknowledged Windows oplock break on the selected file and requested storage status on a separate connection. Times are single observations for these fixtures. [Windows oplock behavior](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/breaking-oplocks)

| Held operation | Baseline storage status | Final candidate storage status |
| --- | --- | --- |
| Read selected page details | Timed out in 1,115.74 ms | Returned in 13.90 ms |
| Read saved draft history | Timed out in 1,133.01 ms | Returned in 22.58 ms |
| Validate a stale draft request | Timed out in 1,122.57 ms | Returned in 21.37 ms |

The selected details read timed out and its worker exited before the handle was released. A retry returned the verified details. The app accepted a qualification change while history was blocked. When that read completed, it classified the original draft as historical and preserved its bytes. The stale request was refused before inference. A separate native replay verified shared committed-status reads, publication and startup recovery again. Selected details refused a same-length change to a committed report. The first tamper fixture appended a byte and therefore hit the size check before the digest check. The corrected fixture held the byte length constant.

The focused Rust test exercised the actual archive request and acknowledgement with a fictional completed model result. A lost-response replay kept the same file. A correction between archive verification and acknowledgement produced a failed current result while retaining the original historical draft. The compiled comparisons did not run inference. Live-model archive completion and other application-record readers remain open.

The Windows build, Clippy and 1,531 workspace tests passed, with 657 ignored. Both compiled comparisons used executable SHA-256 `b11e8dab564167a830a8ace73049149395ae4f170dedbecbf162e8ef15673ba6`. All fixture Jobs drained. The lowest sampled available RAM was 29.26 GiB in the committed replay. Zero applications were submitted.

| Private receipt | SHA-256 |
| --- | --- |
| Matched baseline | `0d1e9fee0ce704eaeb86fcfac43ae2b3df37c5c615a346bcc544ed8e42cf6e38` |
| Final selected evidence comparison | `5746581f7a54cd23139f1ef0d2283ce5351532230af2116722f25bcce208975f` |
| Final committed replay | `121322efc2be47229b57c8eb830ac3dc39c30a5dacc122eb47d2157fc2ce4fa6` |
| Initial tamper fixture stopped at size refusal | `61cb94f5a5d1d66579a323e3931804675d6ecbcd5fb9b69ffcd5f64cf0c9665a` |
| Source-bound Windows checks | `5ab64be26d2d46ab548ef1a5d9d4890ab8e1b68641173e6b5a6e8cf26d8b09b8` |
| Pinned tempfile documentation | `82ab90126d91730dde85e5d4599a94d3be9ca64a6aa411506ab83adf00b71466` |

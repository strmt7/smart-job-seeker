# Saved Gmail and document review reads

22 November 2026 · [Local draft preparation](EMAIL_DRAFT_PREPARATION_2026-11-22.md)

The Windows archive reader now serves the saved Gmail review, the PDF visual
review list and selected review, and both saved document job-check views. The
same bounded queue admits these reads alongside application history. The
reader verifies the saved MIME, selected PDF and the evidence that refers to
those bytes. It uses the selected workspace database read-only when the review
depends on current inputs. A historical visual report can be read directly
from its verified application record.
[Request and freshness checks](../../apps/web_app/src/attempt_history.rs) · [Owned reader](../../apps/web_app/src/archive_read.rs)

The workspace checks the candidate and job inputs used for current visual or
draft evidence before releasing the result. The document visual digest uses
the same inputs as the original review, including its UTC date. The Gmail
response carries the duplicate coverage used in its current approval context
digest. Profile changes while review files are held can require a fresh read.
[Gmail review records](../../apps/web_app/src/attempt_record.rs) · [Approval context](../../crates/waypoint_workspace/src/email_handoff.rs)

## Compiled Windows qualification

The runs used copies of the same encrypted fictional workspace and the normal
document upload and local draft endpoints. The experiment populated the copied
archive with a fictional Gmail review, PDF review and matching export proof.
In the `613a4f63` baseline, storage status timed out after one second while
either the Gmail review file or the selected visual report was held. The
original review completed after each file was released.

The five ordinary review responses matched the baseline after accounting for
the random attempt and document IDs, the corresponding MIME digest and the
fixture timestamps. The comparison separately checked that the review list's
timestamp came from the saved attempt.

| Held file | Concurrent operation | Final response |
| --- | --- | ---: |
| Gmail review | Storage status | 19.8 ms |
| Gmail review | Save corrected profile | 31.5 ms |
| PDF visual review | Storage status | 39.0 ms |
| PDF visual review | Stop an active saved-page preview | 40.8 ms |

When the profile changed, the pending Gmail view returned a reload error
without an approval context. Reopening the view returned the same verified
MIME digest with the updated context. The held PDF reader returned a deadline
response in 5.12 seconds and exited before the file was unlocked. The preview
reached its cancelled state, and the saved PDF review opened after release.

An abrupt exit of the disposable app process stopped both a blocked review
reader and a blocked draft worker while their files were still held. The
outer fixture Job remained open during the exit check. On reopening, the app
verified the complete review and displayed the interrupted draft as
incomplete. Graceful tray exit remains a separate qualification.

All 322 mixed requests completed over 24 seconds. Storage status had a 49.6 ms
95th percentile across 197 requests. The Windows build, warnings-denied Clippy
and 1,548 Rust tests passed, with 666 ignored. The fixture Jobs drained and the
largest reached 16.3 MiB of committed memory. Available RAM stayed above
29.7 GiB during the mixed run and measured 30.70 GiB afterward.

The closing snapshot found no matching processes, scheduled tasks or startup
entries. Service enumeration was unavailable. The registry fallback found no
matching entries and four keys were inaccessible. The two new firewall events
had no matching test executable. The runs sent zero emails and zero applications.

Gmail approval and offline rehearsal still open saved packet files on the
workspace owner. A separate held approval request reproduced the storage
status timeout. It returned a connection requirement after release, with no
approval issued. [Development queue](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private receipt under `target/saved-reviews-613a4f63/` | SHA-256 |
| --- | --- |
| `baseline-parity/result.private.json` | `1f4b20515f8a8c0ed609ee34c174268c232c3aeea0ed098ce4b2a11b890aed8f` |
| `complete/checked/result.private.json` | `3448b078f13f6fe192b1277435909dcbf638958284fa42bc17d4d847407edde8` |
| `complete/build-receipt.private.json` | `8076a2c214f2c9b71027f9694627b58c759f0a4f5e26d8a994ffb267c38876ec` |

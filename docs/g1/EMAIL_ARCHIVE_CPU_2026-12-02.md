# Unsent email archive verification on CPU

2 December 2026 · R10, R11

The saved review now verifies every member of an email packet using a
32 KiB read buffer. Its status depends on each file's recorded length and
SHA-256. A download still returns the exact archived message after checking
the PDFs and accompanying evidence. Attempt status updates use the same
bounded metadata reader as history and report malformed metadata as an error.
[Archive reader](../../apps/web_app/src/email_prepare/archive.rs) · [Attempt state](../../apps/web_app/src/attempt_record.rs)

A fictional interruption left both the email bytes and the packet manifest
on disk before completion. After reopen, the attempt still reported
incomplete and the download required a completed packet. The retained email
bytes matched the original. A separate preparation then saved and reopened
successfully. SQLite's transaction describes the database boundary. The
email files and their completion record have their own publication steps.
[SQLite atomic commit](https://www.sqlite.org/atomiccommit.html) · [Rust file synchronization](https://doc.rust-lang.org/std/fs/struct.File.html#method.sync_all)

## Measured result

Two optimized Linux builds reopened the same fictional 14,324,999-byte
message with five PDF attachments and nine verified archive members. Each
measurement used five requests in a fresh process. Peak resident memory is
the Linux process high-water mark, read while the app was still running.

| Request | Baseline peak memory | Candidate peak memory |
| --- | ---: | ---: |
| Saved review summary | 41.3–41.6 MiB | 13.0–13.2 MiB |
| Exact draft download | 42.9 MiB | 40.0–40.4 MiB |

The summary medians were 31.14 and 36.88 ms on the baseline and 25.30 and
22.20 ms on the candidate in the unsampled timing runs. Download medians
varied between runs. The downloaded MIME matched byte for byte and an
independent parser matched all five PDFs. Changing one byte of an archived
PDF made the summary unavailable and caused the download to report an error.
The Windows app's separate file-reader process needs its own measurements.

Baseline code is `71d5c3f0`. The measured baseline and candidate executable
SHA-256 digests are
`f1f6b8551d1db1d70ec81dd03765c863a3715440c51b0014bbd850f9b3673407` and
`7ea04afdb6c91c9ee693d054ae86ad4aeecd4a8e3da329474254e63bab826600`.

## Repeat the cold restore with a near-limit packet

The qualification tool can now exercise five valid PDFs near the allowed
total. It creates a disposable workspace, checks that an open workspace
cannot be copied, takes a closed backup and reopens the restored copy with
the original directory offline.

```bash
python3.13 -B tools/qualify_workspace_backup.py --executable target/release/waypoint_web --large-packet
```

Use the packaged `waypoint_web.exe` and `py -3.13` for the same check on
Windows. The hosted Windows recovery step uses the near-limit packet. The
Linux run restored 13 files totaling 35,754,364 bytes. It
reopened all five PDFs totaling 10,482,875 bytes and the identical
14,346,385-byte unsent draft. It verified all nine archive members. Both
processes exited and their listeners closed. Same-account encrypted restore
has a separate Windows control. [Qualification runner](../../tools/qualify_workspace_backup.py) · [Hosted CI](../../.github/workflows/ci.yml)

Hosted Windows then restored 14 files and 35,971,720 bytes with SQLCipher
and DPAPI. It verified all nine packet members, five PDFs totaling
10,482,875 bytes and the exact 14,346,385-byte draft. A separate missing-key
open left the database unchanged and blocked workspace reads and writes.
Restoring the original key and selecting Retry recovered the same draft.
The original, relocated and missing-key test processes all exited with code
zero and closed their listeners. [Hosted Windows evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/46862855413/job/143396398676)

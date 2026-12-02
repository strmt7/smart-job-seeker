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

## Saved-form review with six PDFs

The form archive now hashes its inventory members without retaining file
contents. Reopening verifies the PDF header, selected byte count and hash
with the same 32 KiB streaming buffer as email archives. Linked visual
reviews retain their own bound digest. A larger declared file stops after
the selected size plus one byte.

Two optimized Linux builds reopened the same fictional review with six
PDFs totaling 59,768,832 bytes. Each made five status requests in two fresh
processes. Linux reported peak resident memory of 33.2–33.4 MiB before the
change and 13.3–13.4 MiB after it. The two median response times were 63.50
and 62.54 ms before, and 53.04 and 50.79 ms after. All twenty responses had
the same SHA-256. Both builds rejected same-length substitution, truncation,
growth and an invalid PDF header. They reopened the complete report after
restoring the original PDF. All six app processes and their listeners
closed. The diagnostic fixture measured archived reads and made zero
native inference attempts.

Baseline and candidate executable SHA-256 digests are
`317be738333e0b90ed465812cdf1bca6d9409174569871285e7952ad1f4a18ef` and
`91cc96a5c2eeceb74a574608742c26b23299b35dab0c80bfb3b57af14236293a`.
Windows uses the separate file reader for the same retained review. Its
peak memory remains unmeasured. [Rehearsal archive](../../apps/web_app/src/rehearsal_archive.rs) · [Rust bounded reads](https://doc.rust-lang.org/std/io/trait.Read.html#method.take)

## Reopening the exact final review image

Selecting a saved review checks its final screenshot against the report
before showing the verified status. This work runs when opening the specific
record. A missing or changed image leaves the captured answers and terminal
report available with a review notice. The original verified status returns
when the exact archived image becomes available again.

In a compiled Linux rehearsal with a fictional terminal report, the baseline
still showed a verified review when the image was removed or changed. The new
build showed the correct result at 1,280 and 412 pixels for the intact, missing,
same-length changed and restored image cases. All eight candidate observations
kept the original report. Four processes closed their listeners and no jobs
left the loopback workspace. [Saved review projection](../../apps/web_app/src/attempt_record.rs) · [Status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

## Reading a large shared archive

The legacy directory stores each attempt under a prefix derived from its job
ID. The previous scan spent its entire 2,000-entry allowance on whichever
names the filesystem returned first. The reader now spends that metadata
allowance on the selected job. It checks filenames separately and reports a
limited scan if the extra name search reaches its one-second budget. The
Windows file worker has five seconds for the entire read and projection.
Directory enumeration order can vary between calls on both supported test
platforms. [Rust directory iteration](https://doc.rust-lang.org/std/fs/fn.read_dir.html) · [Windows directory enumeration](https://learn.microsoft.com/en-us/windows/win32/fileio/listing-the-files-in-a-directory)

The compiled check created three fictional jobs and supplied 800 legacy
records per job, including equal creation times. It compared all 48 pages
against an independent sort by creation time and attempt ID, then reopened
the workspace after adding a later record. The previous app failed the first
page. The corrected Linux app returned all 2,400 records, recovered the new
first result, and reopened the same original review event. Median page time
was 11.30 ms on this host. All three app processes closed their listeners.
The corrected binary SHA-256 was
`fe10ca09bffd432ed5dc9795534cbbcf07d91a4bdf7e576cf51f9298faa6bc90`.
The `archive_history` CI input runs this fixture on compiled Windows.
[Compiled qualification](../../tools/qualify_attempt_history.py)

### Keeping a page order while browsing

Opening or refreshing history reads the job's archive directories and sorts
by descending creation time and attempt ID. A complete scan produces a
job-specific digest of that sequence. Schema 61 stores the digest, count and
positions in one transaction. Each subsequent page reads its header and 50
positions in one SQLite snapshot, then reopens those folders to verify the
current records. A busy cache can be rebuilt from the files. A partial scan
reports its limits and omits the revision. The Windows reader returns the
derived order to the workspace owner for publication.
[SQLite scrolling queries](https://www.sqlite.org/rowvalue.html#scrolling_window_queries) · [SQLite transaction visibility](https://www.sqlite.org/lang_transaction.html)

The compiled Linux check inserted a later record after opening page one,
verified all 48 original pages, stopped the app and reopened the pinned
order. Refresh then showed the new attempt. Requesting the superseded order
returned the refresh instruction. The original review still contained its
recorded event. Median page time was 4.82 ms on the same host, compared with
11.30 ms for the per-job scanner. All three listeners closed. The tested
binary SHA-256 was
`a379c75fb6e148d691a616c935832f79e4cfdac7f10351f70c25ff0418751aee`.
This first version retained the 2,000-metadata-read boundary per job.
[Compiled checks](../../tools/qualify_attempt_history.py) · [Store projection](../../crates/waypoint_store/src/archive_history.rs)

In the Applications view, headless Chromium at widths 1,280 and 412 opened
the recorded field-entry stop, followed all three pages of a 120-record
role, and kept focus on an available control at the last page. A second
reader refreshed the order after record 121 arrived. Both views recovered
from the stale request using the keyboard. Both showed the new record and
the original record together, with zero horizontal overflow or page errors.
The four app listeners and browser closed. A separate cold restore reopened
five PDFs totaling 10,482,875 bytes and the exact 14,346,385-byte unsent draft.
[WAI button focus guidance](https://www.w3.org/WAI/ARIA/apg/patterns/button/) · [Workspace restore check](../../tools/qualify_workspace_backup.py)

### Returning to a particular PDF review

With 60 newer reviews for a different PDF, the old candidate search stopped
before the selected résumé. Its exact attempt still opened directly. On the
same compiled fixture the revised search found the original review and
reported that its saved context was stale. Replacing the PDF with different
bytes of the same length removed the result and reported one unreadable
record. Restoring the original bytes recovered the identical report.

The reader compares each report's PDF digest before spending a result slot.
It streams the selected material through the same bounded file verifier
used by other archived evidence. Up to five results can be returned. The
receipt byte budget remains 25 MiB, and the worker limits time spent beyond
the first 50 reports. A stopped scan reports its incomplete coverage.
The Linux executable SHA-256 was
`47a6bcba75f6f50de7b9cff6b3b31c58ccd47d1ebfe716640c49129b80c1485d`.
The combined fixture reopened the original history, PDF review and recorded
field-entry stop. All three processes and listeners closed.
[Document review reader](../../apps/web_app/src/attempt_record/document_reviews.rs) · [Combined qualification](../../tools/qualify_attempt_history.py)

### Reading beyond 40 pages for one job

The original Windows paging qualification passed all 48 pages and recovered
the original order after restart. Its median page request was 208.23 ms.
This includes starting and reaping the Windows archive reader. The executable
was `20ee078e48767ed989fa3ce9f0788a760811423dbe4f493d68e73d2b6dfe943c`.
[Hosted Windows run](https://github.com/strmt7/smart-job-seeker/actions/runs/46918888871/job/143594476805)

With 2,451 attempts for one job, the earlier Linux app reported a limited
scan and could not supply all 50 pages. The reader now spends the same
128 MiB maximum metadata budget on the selected role. After 2,000 names,
extra filename enumeration must still fit its one-second allowance. Reading
metadata beyond the old window must fit two seconds and the remaining byte
budget. A 2 MiB reservation for the serialized order bounds the worker
response. A stopped scan reports its incomplete coverage.

The compiled Linux check recovered every record, including the oldest record
alone on page 50 after a restart. The first complete scan took 51.97 ms and
the median across the 50 pages was 4.47 ms on this host. A second run combined
that role with two 800-record roles. It verified all 4,051 records over 82
pages, the late insertion, the older PDF review and the changed-PDF refusal.
All six app listeners across the two runs closed. The executable was
`c0a8f6e555c7f3607cc520a845cc4e6e7846a68b868dbd4c0054c6e4b645bb05`.
Run the checked-in qualifier with `--long-role` for the combined case.
[History reader](../../apps/web_app/src/attempt_record/history.rs) · [Compiled qualifier](../../tools/qualify_attempt_history.py)

The same 4,051-record qualification passed on hosted Windows using the
compiled isolated archive worker. It checked 82 pages with a 217.59 ms
median, including page 50 of the 2,451-record job. The original order held
during insertion and after restart. A superseded order requested a refresh.
The older PDF review reopened, and a same-length change to the PDF failed
verification. All three app listeners closed. Executable SHA-256 was
`e8141ced793836dc6e7c30d0097f8e822f01d4d17f599fffd939dbd287c1d57a`.
[Hosted Windows archive qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/46924556553/job/143615505288)

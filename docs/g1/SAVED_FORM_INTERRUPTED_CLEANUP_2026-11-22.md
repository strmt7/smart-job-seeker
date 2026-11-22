# Saved-form recovery after interrupted runtime cleanup

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

Rust documents that recursive directory removal can leave a partial tree after an error. On Windows, an open handle can deny deletion when it omits `FILE_SHARE_DELETE`. The private model namespace now publishes its complete ownership record before use and keeps it until cleanup removes the runtime files. If the empty directory survives, recovery retries with a nonrecursive call. A nonempty namespace with missing or invalid ownership stays pending review. The attempt record and capture evidence sit outside the runtime directory. [Rust directory removal](https://doc.rust-lang.org/std/fs/fn.remove_dir_all.html) · [Windows share modes](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew) · [Namespace lifecycle](../../apps/web_app/src/private_inference.rs) · [Capture recovery](../../apps/web_app/src/capture_recovery.rs)

## Native qualification

The Windows headless fixture exercised startup recovery through the compiled app. It began a rehearsal against a saved fictional form, observed the scoped capture and namespace ownership records, and terminated its contained app before model launch. It then held one runtime file open without delete sharing. Baseline `c52986ee` reported that profile files could not be removed. The file survived after the ownership record had been deleted. A second reopen after handle release kept new capture work blocked. The original attempt and capture ownership records retained their byte digests. The first baseline fixture invocation ended before the file lock because its test-only native binding was incomplete. The corrected invocation reproduced the application failure.

The candidate retained the ownership record while the runtime file was held. With the file released and the namespace directory held, the next reopen cleared the contents and kept cleanup pending when Windows refused to remove the empty directory. After the handle closed, the next reopen removed the directory and recorded recovery. The original operation key resolved to the interrupted run and its original evidence retained the same bytes. A fresh preview completed and was saved. Two focused tests also passed, including preservation of an unverified, nonempty namespace.

A separate run loaded the pinned Qwen 3.8 27B model alongside the isolated browser and observed a native 65,536-token context. Terminating the fixture app emptied the owned Job in 155 ms. A mismatched receipt retained the files and held admission. Reopening after restoring the matching receipt verified cleanup in 549 ms and admitted a fresh preview. Minimum sampled available RAM was 15.75 GiB across 105 observations. The model run qualified admission, exit and recovery.

The source-bound Windows build, warnings-denied Clippy and 1,529 workspace tests passed. The suite ignored 657 tests. Both compiled candidate tests used executable SHA-256 `86d64da14d58401892d3ff8568d045f3034d37eb29bdc304aa71ce2817fa9884`.

All fixture Jobs drained. The final host audit observed 33.60 GiB of available RAM, zero resident models, zero scheduled-task or startup matches, and no surviving owned process. The browser state directory held zero receipt files. Four new firewall events were recorded over the observation window and zero matched the tested runtime identifiers. Service enumeration was unavailable. The registry fallback found zero matches in 889 readable image paths and 241 service DLL values, with four keys inaccessible. These checks cover scoped teardown. Filesystem stalls during startup or publication, power-loss recovery and sustained concurrent load remain open. Zero applications were submitted.

| Private receipt | SHA-256 |
| --- | --- |
| Baseline reopen with runtime file held and released | `19b0041262385ef18fb91e535c40af70f9dcf74bda2c6b6083124206ca572649` |
| Candidate reopen with runtime file and empty directory held | `a8617164242dc3b75d628e797d10052d386c37b6ddcbd8bf84ab740333a7c176` |
| Candidate Qwen and browser owner-loss regression | `cc48220cd7da7fa7b80b2d1f96cc0e17cc983992c0c9cb83a2390328a6a06dd1` |
| Source-bound Windows checks | `80d753aceb9e619bb7fefed26945389cea5773bbbdd88255e10161aeef7dcd22` |
| Rust native page receipt | `6385af35c5e0d8d3c777424db8716a43e9167c82c7bf943e4bda8ea711dd660c` |
| Windows native page receipt | `327fe0a4ba060a27c27bef74cda8bf52d5229fb4e074ac828cf9ba49d15e3e2b` |

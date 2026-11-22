# Gmail approval and offline rehearsal

23 November 2026 · [Saved review reads](SAVED_REVIEW_READS_2026-11-22.md)

The Windows archive worker now reconstructs and verifies the saved Gmail packet
and its attachments. It returns the packet digests to the workspace on its
private pipe. The workspace checks the explicit review, message digest,
connected sender and reviewed context before saving an approval. Duplicate
counts and their revision come from the same database statement. The approval
transaction checks that revision again. [Packet verification](../../apps/web_app/src/email_action.rs) · [Approval transaction](../../crates/waypoint_store/src/email_handoff.rs)

The same reader can simulate SMTP framing entirely in memory. The workspace
checks and rolls back the normal reservation transaction before it authorizes a
rehearsal record. A separate bounded operation saves the evidence with its
message and context digests. The response carries the rehearsal identity and
distinguishes a saved, failed or unconfirmed record. The approved packet's
one-use permission remains available after rehearsal. [Archive worker](../../apps/web_app/src/archive_read.rs) · [Workspace approval checks](../../crates/waypoint_workspace/src/email_handoff.rs)

## Compiled Windows qualification

The tests used encrypted copies of one fictional workspace and an offline
fixture account. The production upload, preparation, review, approval and
rehearsal routes handled the fixture. In the `6b4aca53` baseline, storage
status timed out after one second while `gmail-review.json` was held. The
approval and offline rehearsal succeeded after that hold was released.

| Held operation | Concurrent control | Candidate response |
| --- | --- | ---: |
| Approval packet read | Storage status | 30.6 ms |
| Approval packet read | Save corrected profile | 44.1 ms |
| Approval packet read | Import a separate job | 24.0 ms |
| Rehearsal packet read | Storage status | 31.1 ms |
| Rehearsal packet read | Stop an active saved-page preview | 15.3 ms |
| Rehearsal evidence publication | Storage status | 14.9 ms |

Approval refused a missing gesture, the wrong message digest, altered bytes,
an intact packet from another account, a changed profile and changed duplicate
coverage. Reopening the review allowed approval under the updated context. The
held rehearsal reader timed out in 5.12 seconds and exited before the file was
released. A separate hold stopped the evidence writer before it could confirm
its record. The rehearsal returned an unconfirmed record status. The same
approval passed two further rehearsals, each with a distinct saved record. Their
1,739 simulated bytes matched the baseline. The handoff history stayed empty.

The 10 MiB attachment produced a 14,349,611-byte MIME packet. The compiled app
approved it in 646.5 ms and rehearsed it in 1,076.3 ms. A 22-second mixed run
completed all 286 storage, review and rehearsal requests. Storage status had
a 41.8 ms 95th percentile across 188 requests. The Windows build,
warnings-denied Clippy, 1,548 Rust tests and 180 UI tests passed. The Rust
suite reported 666 ignored tests.

The largest fixture Job peaked at 84.8 MiB of committed memory. All fixture
Jobs drained, with at least 33.04 GiB sampled free during mixed load and
33.63 GiB free at the closing snapshot. It found no matching processes,
scheduled tasks or startup entries. Service enumeration was unavailable, and
the registry fallback found no matches among readable entries with four keys
inaccessible. The firewall log added zero records. Zero emails and applications
were sent. Graceful tray exit under concurrent file stalls and remaining native
launchers still need qualification. [Development queue](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private receipt under `target/email-action-6b4aca53/` | SHA-256 |
| --- | --- |
| `baseline/result.private.json` | `a5f4711f92bb75b81295172f0c031fa2d4b3750542efd37b402a27ef677e0c0c` |
| `first/live/result.private.json` | `405142163ab6ae52325c22b055661adfba2369719ac92635864614a78101f972` |
| `first/bindings/result.private.json` | `65415be69994bc17e0dc57571204240d696143b5d5456768437469781d5949eb` |
| `first/payload-limit/result.private.json` | `0368e1e436ea8c2486b7e21e572d7b5bda849a3fe58c9198971a32c4d2ffe393` |
| `first/build-receipt.private.json` | `540720a891be7fab3961c432d680e9afc02fbb7bdb7d243a525ffa9d69948624` |

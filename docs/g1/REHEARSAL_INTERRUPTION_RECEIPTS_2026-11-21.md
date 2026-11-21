# Interrupted rehearsal results

21 November 2026. The embedded Qwen run stopped with 6,318,641,152 bytes
of host RAM available against its 6 GiB reserve. Its archived result stayed
incomplete with a pending grade and no controller record. The stop reason
was recoverable from the private log.

The controller now records RAM pressure, unavailable memory observations,
deadline expiry and log limits as distinct reasons. It records the triggering
measurement, job memory observation and command log digest. The job group
and root process must finish before the receipt records confirmed teardown.
A teardown error stays visible alongside the original stop reason.

After confirmed teardown, the private launcher indexes complete, bounded
native entry checkpoints by digest. It counts unreadable checkpoints and
publishes the result atomically. The evaluation panel reports interruptions
under harness failures and excludes their entries from workflow and field
scores. Earlier receipts retain their original meaning.

The 125 tool tests passed. The native test lowered an injected available-RAM
reading with a contained child and grandchild alive. Windows handles to
both exact process instances confirmed exit, and the receipt recorded the
observed reserve stop. The two private launcher paths exercised confirmed
and unverified teardown, including a truncated checkpoint. Panel tests
preserved the scored denominator and refused a complete result marked
interrupted.

The initial test invocation failed after restoring empty Git configuration
values in the Windows process environment. The passing invocation passed
the same values explicitly to Git children. The private log SHA-256 is
`702298627d7c21b3445249b1449e72453c6c61c5f09d36d7db3e47e974315468`.

The final host audit found 29.7 GiB available RAM and zero matching workers,
browser profiles or new matching firewall prompts. This checkpoint used
fictional process fixtures. The two full Qwen replays and automatic recovery
of leftover profile files after forced termination still need qualification.

# Restart after interrupted application preparation

24 November 2026 · Windows x64 · Base revision `2384fbb5`

The compiled app started the same fictional preparation used in the
[final-review qualification](COMPILED_PREPARATION_REVIEW_2026-11-24.md).
The controller waited for a saved applicant-email entry with matching native
and visual evidence. It then terminated the isolated workspace process while
the capture worker and app-owned llama.cpp listener were active.

On reopening, the app reported the same run as interrupted and reconciled its
runtime records. The original page copy stayed available with the same
inventory. The partial answer checkpoint, its screenshot and the candidate
snapshot remained available. The retained snapshot still matched the selected
PDF and linked visual check. Both previous workers exited, the model listener
closed and the owned scratch directories were removed. The reopened app
closed normally.

The UI run took 361.649 seconds with 17.17 GiB peak aggregate Job commit under
its 22 GiB cap and 6 GiB host reserve. The headless workspace browser made zero
external requests and raised zero page errors. The Windows firewall log
recorded zero new event 2099 entries over this round.

The first controller would have rounded the native Windows creation tokens
when parsing them as JavaScript numbers. That attempt was interrupted before
its first verified field, and a headless reopen reconciled its ownership records
and released its listener. The final controller preserves the exact creation
tokens in its evidence and interrupts only after the first verified entry.

| Private artifact | SHA-256 |
| --- | --- |
| Qualification receipt | `0d37b399617c1f9214da2e5fdb90e885213c42b38dc517bedee9ba878a416fdb` |
| Live ownership and checkpoint | `cca039c348e85857382b05d05f7d8c72a81426aaf1f5dc800414e961bcc0afff` |
| Reopen and cleanup result | `b37223fa02dbd3818cac639224789bf05108d7387ed078ecba309c3513cfd5e3` |
| Earlier recovery before field verification | `695878b6fb7d831adf54d3e04cf1c3ee9c51fcf0da6e4f4f002c88697a3a569f` |

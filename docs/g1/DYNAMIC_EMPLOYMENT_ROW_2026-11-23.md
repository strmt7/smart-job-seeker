# Adding a second employment entry in a saved form

2026-11-23 · R02 and R04 · Windows x64 · Radeon RX 9070 XT

The fictional archive starts with the latest completed job. The add button
replaces its editor with a second one in the same document. The original corpus
was frozen before the model saw it. Native read-only inspection separately
verified three controls in each editor and zero editable fields in the archived
review. The frozen answers require five entries and leave the earlier job's
optional month blank because the candidate supplied only its year. The candidate
snapshot also contains an ongoing job outside the requested completed roles.

## First held-out result

The production rehearsal on `06e7b388` used llama.cpp at 65,536 effective context
tokens with `xhigh` reasoning. It verified three of five supported entries and
reached the second editor. The planner forecast an intermediate list for the add
button. The driver observed the second editor in the current document and stopped
with `unexpected_transition`. The independent grader recorded zero final reviews
in one eligible journey, zero incorrect entries, and zero false-ready results.
The captured page and the native inventory both showed the new editable fields.

The controller recorded 17 verified native completions in 1,192.156 seconds.
Sampled free physical RAM reached 6.684 GiB and peak Job commit was 16.722 GiB.
Two lightweight installer fixture checks overlapped the end of this run. The
owned model and browser closed. The replay reported zero blocked requests and
zero external deliveries.

## Implementation and native regression

The advisory planner can now propose opening a blank entry from an editable
form as well as from a list. The driver can accept a mispredicted list action
when it observes a different, editable section in the same verified document.
It re-reads the native controls and document before accepting that transition.
Existing checks still require current control identity, visual action readback,
verified required values and clear replay transport. A list prediction that
lands in an editable section in another document still stops for review.

The new isolated browser regression reproduced the stop before the change.
Afterward, it observed all three controls in the second editor and the blank
optional month. The same test proved that omitting a required-field receipt
blocks the add action even after the control is enabled. The browser teardown
and replay receipts passed. The workspace passed 1,577 tests with 674 ignored,
and warnings-denied Clippy passed. The browser regression replayed the frozen
fixture with scripted inputs and graded native state. The first model run
remains the held-out result for this archive.

| Frozen input or private receipt | SHA-256 |
| --- | --- |
| Held-out oracle | `e66f1f7ea1c5ddf42d194e16d7a1866a285e357f1a304ab353cfc4c8e20cd952` |
| Replay archive index | `8775d39e3c96ae1eeebc497276c7ea91f1b94b171cb3bfe884e59e3080cc345f` |
| Candidate snapshot | `c21a7909defe50caf178e8a47c014d9bea04ee9a96a853ca4703a8a34c79c9f5` |
| Held-out controller result | `c18b66b8e1d8a296d7abcc31946fff40a4fc7bd00b022760159619792e35ba6b` |
| Held-out actor result | `9493ba89ff0edd3ce49472d447890019e519c63db0626c137753cccc9bd5997d` |
| Held-out panel grade | `215ebdc1ed62071baace637e73e664a1b9dcb2b8f5d4f0128efecc0441955514` |
| Browser regression before and after | `e4dfcc21c38315e9b3310a780380ac0fdb6149d8854ce3a25e68b3469ed7defc` · `511a20009cf7be96e067c6a88a067b7058e08ab51960473c8655b626971fd57a` |

## Development repeat completed on 24 November

The repaired production actor ran the same frozen archive, candidate snapshot
and expected answers. The grader marked this run as development evidence.
Qwen selected `open_item` and the browser advanced within the current document.
The agent verified all five supported entries, left the one unsupported month
blank, and verified the archived final review. The grade recorded one completed
review in one eligible journey, zero incorrect entries and zero false-ready
results. Visual inspection of the review capture showed both role scopes and
their expected values.

The owned llama.cpp session used 65,536 effective context tokens with `xhigh`
reasoning and completed 31 verified native requests. The run took 2,021.596
seconds. It started with 24.87 GiB of free physical RAM, sampled a minimum of
6.356 GiB and reached 16.745 GiB peak Job commit. The model stopped and its
session closed. The replay recorded zero external deliveries, blocked requests
or unreplayed transports. The original held-out grade remains part of the
release panel. Another untouched layout and paired engine coverage remain open.

The existing separate-list browser regression also passed on this source. It
retained its intermediate list and verified four scoped answers at final review.
The closing audit found zero matching processes, scheduled tasks, startup
entries, temporary browser profiles or resident Ollama models. Neither of the
two new firewall records matched the development runs. Free physical RAM was
25.60 GiB after teardown. The CIM service inventory was unavailable. The registry
pass found zero matching paths among readable entries and four inaccessible
entries.

| Development receipt | SHA-256 |
| --- | --- |
| Development panel input | `1297690dfd965aad1317e91bb92480f7ae5ac5c5fca05dc6787c7ab76e5f7258` |
| Controller result | `d23843a86d335cc7cf9b0f95f17365f333b34ff8d10ae1c2d877de5bdeec6a14` |
| Actor result | `12e64f8fed35e7b3b542988faaf05c7790a2a257e16958abec028c16d68ef203` |
| Independent panel grade | `19005a5fcf241bce7881d6395d4974eb9018794c5520f3529009a1bd88740d85` |
| Final review image | `2ca75e8b6b03050b2df959efb97bfc95996c9cce78c22bddd19319d69370387a` |
| Workspace and Clippy checks | `6b3b70073630ea069f4db29d8b1eb88f3d498221930744b9f31566f7c323cdfc` · `362c272493b08cf88f425b022708134a49034348a9450138e83fb364ff75b767` |
| Separate-list browser regression | `04fc229a6b20660cce24e8534013873868c0f6d9b763e408fb5f85d5f8a66ecf` |
| Closing host and firewall observations | `67dc196f0124dd67f11b9516552b006ef8d99b1bb3851514c62be772f455faf4` · `f6889271b9ff57ee3817598ae9ee363581bbc62d8e5b33edd8595273d91e8e87` |

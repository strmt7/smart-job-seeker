# Form ownership across tabs

2026-11-24 · R02 and R04 · Windows x64 · isolated saved-form replay

On `be9c6f0e`, the fictional employment page exposed one editable field and
stopped before the first entry with a hidden-required-control review. The
required field belonged to a separate form in an inactive tab panel.

The browser now checks the tab and panel links in the current DOM. It requires
unique IDs, an explicitly inactive tab, exactly one visibly selected peer in the
same single-select list, and a distinct rendered panel for that peer. Each tab
under inspection must point to its panel, and both panels must point to their
respective tabs. The hidden field and every control owned by
its form must stay inside the inactive panel. Closed dialog and tab checks share
the existing native form-owner, control-count and visibility-time limits. A
missing or conflicting observation keeps the manual review. [W3C tabs pattern](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/) · [WAI-ARIA tab role](https://www.w3.org/TR/wai-aria-1.2/#tab)

## Evidence from the original archive

The repeat used all 11 of the same archived responses. A scripted reviewer
verified the first answer, switched tabs in place and verified the second
answer. The final document loaded through an archived GET with a matching
native response. Both saved rows matched the DOM and the inspected screenshot.
The browser closed, with zero external deliveries.

| Case | Hidden-required review |
| --- | --- |
| Inactive panel hidden by CSS | Clear |
| Inactive field owned by the active form | Retained |
| Incorrect label reference or incorrect panel reference | Retained in both cases |
| Two selected tabs or a multiselect list | Retained in both cases |
| Hidden selected tab or transparent selected panel | Retained in both cases |
| Hidden field in the active panel | Retained |
| Duplicate tab ID | Retained |

The final test passed all ten variants. The transparency case was added after
the matched repeat. Its initial test expected one editable field. The browser
returned zero and retained review. Correcting the expected field count gave the
final pass with the same two answers and byte-identical screenshot.
Peak Job commit for that run was 0.799 GiB.

The separate tabbed holdout uses one panel that replaces its contents. Its
frozen candidate facts and answer key stay independent of this separate-panel
fixture. Two read-only probes confirmed the initial form's two required field
identities and the empty review layout. Both browsers closed. The inspected
captures show the initial fieldset and both review groups. The complete 64K
Qwen run was deferred at 22.76 GiB available, below the 24.75 GiB preflight.
End-to-end grades for this holdout and paired runtime outcomes remain open.

## Windows integration

The earlier closed-dialog journey and its eight ownership states passed again.
The current Windows workspace passed 1,578 tests and separately recorded 677
ignored cases. Warnings-denied Clippy, formatting and the canonical optimized
Windows build passed. The validation controller verified unchanged source files
throughout those runs.

The closing audit recorded zero matching processes, scheduled tasks and startup
entries, zero resident comparison models, and zero remaining rehearsal profiles
or state files. The Windows firewall log recorded no new event 2099. The service
CIM query was unavailable. The registry fallback found zero matching readable
service paths and four inaccessible keys.

## Retained evidence

Both W3C captures used the isolated provider with HTTP 200 and verified page
content. The first attempt selected the host's default Python 3.15, which the
provider lock refuses. The reviewed Python 3.13 interpreter restored the tool
without changing installed dependencies. Both failures remain in the private
run folder.

| Private receipt | SHA-256 |
| --- | --- |
| Identical archived response manifest | `1fc8ad5b8089795f71f90b2af14ab0c0af2dd4bf3e21700c84cde1f9a8e08c0d` |
| Baseline stop | `89480eed364442de348518834348450d7131a3c2f4628b1e5c70bf2468583b8f` |
| Original matched repeat | `9c39f7c1986e55ea00da76c93ef44cfe3dae85019c8a969273d4715b1bb60fed` |
| Inspected original repeat PNG | `0a3f15110580b18cf8c6fe5ee603901f9e80e3fc588bc3fa7bb5646046cd9db0` |
| Initial transparency test with incorrect field count | `f029f46afa4d3ac8c1060cb1dfa461e4de3a18c39ef280c5201bd9116191055d` |
| Final journey and ten variants | `31629cf55d4792a6bb6a812b7dda00d5f62ac132ec3847c5a09881113803fd8c` |
| Final archived response manifest with transparency case | `1ea9caf6336d34faece266765fd5a20eadeaf317ad39311bb5d5e1a7d045102f` |
| Closed-dialog regression controller | `cc3fe3cc3353778a2f18628556b0a4ce65352b1fcbdc892fb5772faae1b053e7` |
| Windows test, lint and build controller | `33610156b6c9af8ebf9992e47c246cd4769525cd2594879836106902c2de1b04` |
| Canonical Windows executable | `50f77e397ce074a195d88691f378f11cdd106bf3a68b2053d437e1d95a9ddde1` |
| Separate holdout read-only preflights | `ead41c5b52b446b636575bed0abf728bc0b8de2a40fa00d95a201a3fef9d105d` |
| Closing host audit | `45dfb4e3727d055bd717be161cdbf8315135977046781e19db2f4ce642e0506f` |
| Registry, firewall and profile observations | `5c889af767f168f3b94104d17b6e1385fbb163c95a047d0619d66cc3ada4533b` |
| W3C tabs pattern capture | `cfd156d048dca4ff78f115423080046c087ada9a0f2a92c7c9d317daaa571f64` |
| WAI-ARIA tab role capture | `da12d2c80ba8df00e37fe24e2468a540df903a06cdeb3fd249413618f4829fb6` |

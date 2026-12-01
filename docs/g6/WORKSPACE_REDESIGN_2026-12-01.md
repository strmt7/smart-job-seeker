# Workspace redesign validation

On 2026-12-01, the cloud runner built the workspace and document changes at `e0d7bfedffd6dece07655d7008a553b8407fd33a`. The optimized Linux executable SHA-256 was `7db1d14335800a068fd02cfe86a56b2684cff448c4801f82d71fbe2487f0ffbd`. The unchanged Linux release warning count was 179. The library Clippy gate passed with warnings denied. [Research and implementation order](../WORKSPACE_REDESIGN_2026-12-01.md)

| Check | Result |
| --- | --- |
| Locked offline Rust workspace suite | 1,427 passed with 325 opt-in tests outside the default run |
| Focused PDF workers | Six opt-in tests passed for extraction, rendered pages and regions, images, and absent selectable text |
| Python development tools | 123 passed and 19 skipped out of 142 collected after the private-root regression was added |
| Browser script suite | 170 scripts passed |
| Compiled layout qualification | 358 cases passed with zero layout, script, or cleanup failures |
| Compiled workspace journeys | 39 observations at 320, 390, 900 and 1,440 CSS pixels with zero page or console errors |
| Owned workspace lifecycle | Two clean headless launches, including a saved-listing reopen, with both processes and listeners closed |

The compiled layout runner used fictional state and preview fixtures on Chromium `156.0.8078.4`. It covered pane dragging, the license dialog, settings, profile and document controls, and browser zoom from 80% to 400% where the effective viewport met the matrix bounds. A separate headless browser drove the real loopback endpoints for the workspace journeys. Both used disposable profiles, and the workspace runs verified the listener shutdown. The repository's headless requirement called for the private Chromium runner instead of the interactive Browser connection. [Layout runner](../../apps/web_app/scripts/qualify-layout.cjs)

## Screen and state matrix

| Workspace area | Exercised on the cloud build | Release acceptance still due |
| --- | --- | --- |
| First run and local shell | Ready state, wrong-token refusal, navigation, reopen, clean lifetime and listener shutdown | Clean Windows standard-user installation, workspace migration, DPAPI, Windows DPI and tray restoration |
| Saved jobs and discovery | Text filters, no matches, selected-role persistence, saved description, focus movement, the find-jobs disclosure and a visible degraded-estimate state | Representative permitted provider retrieval, freshness and route checks on release fixtures |
| Profile and qualifications | Profile destination and editor geometry, populated fictional career history, resizing and signature controls | Full installed editing and correction run with model-backed import and follow-up evidence |
| Documents | Empty and populated library, size-limit error, real PDF save, text extraction, rendering, byte-identical download, and opening review controls while an application draft was kept available | Full document, PDF, and job checks through the installed model and Windows document-tool paths |
| Applications | Real shortlist and deterministic prepared packet, role-specific controls, preservation of an earlier open draft | Native model-backed form corpus, visible-browser controls on the dedicated Windows runner and offline email rehearsal |
| Settings and license | Storage override and sealing status, tab-local density and motion reload, section navigation, modal close and focus return | Clean-host path changes and repair, runtime admission, email connection and supported Windows browsers |

The redesigned desktop and narrow views were compared with the original reference images. The implemented app uses its white shared header and real source actions, and allows paired PDF and extracted-text review. Navigation and file controls wrap at narrow widths. The synthetic runtime failure exposes distinct problems behind a disclosure with a brief status in the jobs list.

Private evidence was retained under the workspace's development cache `redesign-2026-12-01/publish-screens/` and ignored `target/layout-matrix-pFp0al/` and `target/cloud-headless-242fk1ew/`. The public record uses fictional data and excludes temporary workspace paths, tokens and GitHub log download links.

## Hosted Windows follow-up

The first hosted redesign run failed at the Python agent-tool tests and the local native browser suite. The GitHub connector retrieved the failure logs. Four Python cases resolved the input file before comparing it with an unresolved private root. The browser suite recorded 137 passes and two failures. The process-lifetime test expected a PID-bearing profile name, and the radio fixture attempted a positive capture after its earlier hover had invalidated the inventory. [Hosted run](https://github.com/strmt7/smart-job-seeker/actions/runs/46603767051)

The evaluator now canonicalizes its private root before checking paths. Its new regression test covers an equivalent root spelling and confirms that a file outside the selected root is still refused. The lifetime test checks the actual private-profile naming and existence while retaining its independent process-ancestry and teardown checks. The radio test verifies refusal on the changed document and a positive capture in a fresh owned browser. That focused test passed with fictional pages in local Chromium with external host resolution disabled. The remaining Windows qualification comes from the rerun of the published commit.

GitHub initially refused the 18 unpublished commits because their metadata used a private address. The published history uses GitHub's no-reply address. Every commit tree and message was verified against its unpublished counterpart. The published equivalent of the previous December checkpoint is `7622df6bb2008dfec45c5dd5b8128f125604d6bc`.

The next hosted run passed the agent-tool, PDF, and supply-chain jobs. Its Windows build job passed the UI scripts and build helper checks, then received access denied during the fictional non-ASCII-path repair. The installer now retries access denied, sharing violations and lock violations with four bounded waits. Each attempt rechecks the source and destination parent, and a newly occupied destination stops the retry. PowerShell 7.6.5 on Linux parsed the production and test scripts and passed all four injected rename scenarios, including preservation on persistent failure and destination conflict. The hosted Windows rerun supplies the native installer result. [Hosted rerun](https://github.com/strmt7/smart-job-seeker/actions/runs/46608442859) · [Repair implementation](../WORKSPACE_REDESIGN_2026-12-01.md#round-14--recover-a-briefly-locked-windows-installation)

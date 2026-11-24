# Selected-job preparation from saved application pages

24 November 2026 · Windows x64 · Change based on `5bab15cc`

The selected job now has a **Prepare application** section. Opening it
reads that job's latest completed page copy and checks it against the
current application link. A later rehearsal can still be the latest result
shown in the same job. A missing, stale or unverifiable copy directs the
user to save a current copy.

With an eligible saved page, the section offers the existing candidate and
PDF controls, including matching visual checks. **Prepare offline for
review** starts the existing isolated rehearsal route. The run records the
source attempt ID, summary SHA-256 and archive inventory SHA-256. The saved
review restores that source reference alongside the verified PDF inputs.

| Check | Observed result |
| --- | --- |
| Windows Rust tests | 23 source-run and 38 attempt-record tests passed. Six attempt-record tests remained ignored. The staging fixture prepared a PDF against a committed source, reopened the result, recovered the exact source receipts, and rejected a changed inventory. Windows lint passed. |
| Browser-script tests | All 172 suites passed. The preparation test covered copy selection independently of newer runs, unchanged state when opening the section, exact PDF selection, and missing or stale copies. |
| Rendered handoff | Three headless Chromium views passed at 1,000 px, 320 px and 720 px with 200% CSS zoom. The rendered control carried the selected PDF and visual check to the offline route. The stale-link state removed the start action. Screenshots were inspected and the fixture made zero external requests. |

The Rust tests use fictional archived records. The rendered handoff uses
the current client and styles with mocked responses. This checkpoint
establishes the selected-job entry and input binding. Active recovery in
the compiled UI and completion across unfamiliar archived forms remain
qualification items.

| Private result | SHA-256 |
| --- | --- |
| Windows tests and lint | `f731637f2f2e825298c89f6c372a922430323bc96dca0014706195a5a2fe5644` |
| Browser-script checks | `0d52e960d24f8147e070a7e2b9dfc82bc3420e582ba24c4f3be0bdd4fec0ae7e` |
| Rendered handoff | `c05a21370109fb528d07e80be0f4d3368011ae8dac4103cb3c66b590fb912077` |

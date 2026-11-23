# Private LibreOffice extraction and setup shutdown

23 November 2026 · Windows x64

LibreOffice repair and Windows packaging use the same pinned MSI as a data
archive. Windows Installer's administrative mode can execute actions
declared in the package. The new path opens read-only MSI tables and uses
the Windows cabinet API in the private setup worker. It maps the declared
compressed files to the source layout, bounds the output, rejects invalid
or conflicting paths and checks cabinet membership and sizes. It selects
the x64 version of Microsoft's merge-module files when the MSI also includes
an ARM64 alternative. [Administrative installation](https://learn.microsoft.com/en-us/windows/win32/msi/administrative-installation) · [Read-only database API](https://learn.microsoft.com/en-us/windows/win32/api/msiquery/nf-msiquery-msiopendatabasew) · [Directory table](https://learn.microsoft.com/en-us/windows/win32/msi/directory-table) · [Embedded cabinet layout](https://learn.microsoft.com/en-us/windows/win32/msi/media-table) · [Cabinet extraction API](https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-setupiteratecabinetw)

The first extraction correctly refused a destination collision. Reading the
pinned MSI's component conditions identified ten x64 and ARM64 alternatives.
The revised extraction matched all 19,417 files and 1,583,065,349 bytes of
the earlier x64 administrative image, including each file's SHA-256 and
relative path. Both inputs had the reviewed MSI digest. Direct extraction
from the local pinned file took 34.262 s in this check.

The first compiled run verified both held-worker exits and resumed PDF
setup. Its LibreOffice repair reached the version check and failed. The
verified 214-character executable path exited with `0xe06d7363` with either
profile location. The same 19,432 files started successfully with a
141-character executable path that still contained spaces. Private Office
repair now removes the extra distribution namespace under its app folder
and uses a compact version ID. The runtime pointer reader accepts the
previous layout as well.

## Compiled Windows qualification

The supervisor ran the final build in separate headless Windows Jobs with a
private workspace and profile. It held each exact worker by its creation
identity and Job membership before closing the app's lifetime pipe. The
supervisor kept the holds in effect until the app exited and verified that
the Job and listener had drained. The PDF hold represents an unresponsive
download worker. The Office hold began after native cabinet extraction had
created output files from the 355,746,499-byte embedded cabinet.

| Case | Observed result |
| --- | --- |
| Portable PDF download held | Storage status returned in 14.157 ms. The app exited in 0.116 s and removed the incomplete PDF staging folder. |
| PDF setup after reopening | The same workspace provisioned its private interpreter in 5.591 s and returned a stable completion receipt. |
| LibreOffice extraction held | Storage status returned in 17.692 ms. The app exited in 0.210 s. It preserved the PDF selection and left Office unpublished with a diagnostic stage. |
| LibreOffice repair after reopening | Installed LibreOffice 26.8.2.2 and verified all 19,442 file digests in 228.318 s. The app selected the converter at a 186-character path. |
| Document conversion | Converted a fictional DOCX through the web API. An independent PDF read found the expected text on one page and rendered it. Visual inspection confirmed the four expected lines were visible. |

The Windows build, warnings-denied Clippy and workspace tests passed. The
suite recorded 1,552 passes and 666 ignored tests. Both packaging scripts'
fixture checks passed. Minimum sampled available RAM was 30.04 GiB and the
largest app Job peaked at 349.57 MiB of committed memory. The closing audit
found 31.96 GiB of available RAM, zero matching processes, startup entries,
scheduled tasks or resident Ollama models. The service query was
unavailable. Read-only registry checks found no matching entries in
889 image paths and 241 service DLL paths, with four inaccessible keys.
There were zero new Windows Installer application events and zero running
installer processes in the closing snapshot. The four new firewall records
were CrowdSec rule updates with empty application targets.

The compact layout covers the reproduced profile. Longer and redirected
profile paths and clean Windows installations still need qualification.
[Runtime setup](../RUNTIME_SETUP.md) · [Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

## Private evidence

| Observation | SHA-256 |
| --- | --- |
| First extraction collision | `249a73fb1a5b497c36abea6b8e057d34f7c5853e8e03345c183e147d39403f58` |
| Exact x64 inventory comparison | `2046dce8196ec24bb838304e22c4ddb7354f86268203cb7c75304a7cb6801d43` |
| Comparison containment | `4e4cd75fc93493db40c968b0c62b9b41f0061860c6e9bfea1b053dc26e90933b` |
| Initial held-worker run and failed version probe | `f029a57c9ca15d2ae9ef2648c2b56bd847ab101bafb82a511ed8961d48d8789c` |
| Long-path probe with two profile roots | `2ab99caa44c51105987157520a88cd013fe8ad40c8940b58e3cb39c142f04299` |
| Same verified bytes with shorter path | `14c2e50840b18a8c4507b86fb53ac6d24d574a77896616e4ca78fd75371da554` |
| Source-bound Windows build and checks | `053543ef4b293f5211991eab6c6b29d24e100706c4a8f63287a81e365febdf4d` |
| Final shutdown, recovery and conversion | `9d19b5d99465a6ca33c4b5f0e9088d889569af143e2a94eaf4bd1d64fb31e378` |
| Final containment | `98af464016687365456278a3c8072073f902ffc9dc49172dc3c444228cfef0bf` |
| Closing host audit | `0fbf2d33ff83c1aec55648708ed697d9af9e97b067868cef12b39f9cac58d9af` |
| Windows Installer observations | `a09c447c1d08ac28f20e426679204f5559b454c06f16705904acaf04916bdb4a` |
| Firewall and registry observations | `87cc06f08b88355b21f74befd73d55e2e31f4c9ec88319c2a959374ad1bf250e` |
| Firewall record attribution | `9fb74650d80268991651989883c91763b8187668125a850b881c10f584b96acb` |
| Microsoft read-only database API capture | `17f6775a0e32455555ae96054fcdd2e869b655eaa62c4a7af1b4f13895e107df` |
| Microsoft cabinet API capture | `990c5e81309173edfd005e5f0a2718c06ff9b0cd9ab7cd8756554762dbf1e80b` |

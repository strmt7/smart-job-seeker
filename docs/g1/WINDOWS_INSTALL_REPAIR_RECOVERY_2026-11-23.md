# Windows installation, repair and interrupted recovery

2026-11-23 · R01 and R11 · Windows x64 · Existing Windows installation with a standard-user token

The installer verifies the layout and manifested files in a sibling staging directory before moving it into the selected program path. The final directory move stays on the same volume and refuses an occupied destination. Repair uses the original package. It checks the existing program inventory, writes a recovery record, and retains the previous program tree. A caught activation failure restores that tree when the destination is free. After process interruption, `-RestoreFrom` uses the adjacent recovery record and original package to restore the previous tree. [Directory.Move](https://learn.microsoft.com/en-us/dotnet/api/system.io.directory.move) · [Windows Installer rollback design](https://learn.microsoft.com/en-us/windows/win32/msi/rollback-installation)

## Evidence

| Scope | Result |
| --- | --- |
| Installer fixture tests | Windows PowerShell 5.1 and PowerShell 7 both passed. Covered interrupted copy, occupied destination, foreign files, damaged dependencies, caught rollback, forced exit between moves and recovery at the original path. The interrupted repair used a path with spaces and a non-ASCII character. |
| Package checks and build | The Python package checks and canonical Windows debug build passed. The tested ZIP bundled app-local C++ runtime DLLs, 37 llama.cpp files and 1,721 Python files. Chromium, LibreOffice and Ollama were excluded from this test ZIP. |
| Fresh install | Installed the ZIP into a private program folder. Started Smart Jobseeker headlessly with a private profile and a minimal Windows PATH. Created a fictional job through the normal local API. |
| Offline repair | Damaged a bundled Python file in the private install and repaired it from the original extracted package. Verified the previous program tree retained the damaged bytes. Relaunched and reopened the saved job. |
| Process interruption | Forced the repair process to exit between moving the old program and publishing the replacement. Used the original installer and adjacent recovery record to restore the previous program. Relaunched and reopened the same job. |
| Data and lifecycle | Workspace bytes matched before and after both installer operations. All three app processes and listeners exited. Free physical RAM sampled during the lifecycle test stayed at or above 22.64 GiB. The workflow used only local fixture records and did not load a model or send applications or emails. |

The legacy PowerShell test exposed a UTF-8 recovery record read through the default Windows code page. The installer now decodes the record explicitly as UTF-8, and the passing test exercises that path. The bench used bounded Windows process jobs and a 6 GiB host reserve. The final host snapshot reported 22.83 GiB of free RAM, zero matching processes, scheduled tasks and startup entries, and zero resident Ollama models. CIM service inventory was unavailable. A separate registry pass found zero matching service paths among readable entries and four inaccessible entries. Six new firewall records were attributed to the existing blocklist updater.

Private receipts are retained outside source control.

| Receipt | SHA-256 |
| --- | --- |
| Source-bound suite | `cf959497d917e58e702cf134f40671dc2d02959516f6eae4f2ab89666d6e143b` |
| Installed ZIP | `dfdd262a3c8a5ca0d80255b1f2e3e7f39e21ea58b9cf3eeb7b18103b62199530` |
| Installed lifecycle | `4add43c3570292b32b4f45d4faa492da42a461a7f66f5d6859b45e0536e90d7c` |
| Closing host snapshot | `72659a2e12959b880757d2e10e6b2933172ce2b846b349ffb55df3c70386478b` |

Clean Windows image setup with the complete dependency bundle, cross-version upgrade, uninstall, power-loss recovery and long-running memory behavior remain open. This evidence covers repair with the original package and process interruption.

# Windows program upgrade and recovery

2026-11-23 · R01 and R11 · Windows x64 · Standard-user token

The installer now supports an in-place replacement from a separately extracted
previous package. It verifies the installed program against the previous bundle,
verifies the incoming program in a sibling staging directory, and retains the
old program tree beside the installed path. A mutex derived from the resolved
destination serializes updated installers targeting that directory. The existing
recovery record binds the previous manifest to the destination. The installer
from the previous package can restore the interrupted replacement using that
record. [Windows object namespaces](https://learn.microsoft.com/en-us/windows/win32/termserv/kernel-object-namespaces) · [.NET mutex ownership](https://learn.microsoft.com/en-us/dotnet/standard/threading/mutexes) · [Setup instructions](../RUNTIME_SETUP.md)

## Qualification

| Scope | Observed result |
| --- | --- |
| Installer fixtures | Windows PowerShell 5.1 and PowerShell 7 passed. Tests covered refusing an unchanged package and a locally modified old program, installer contention, caught activation failure, interruption between directory moves, recovery with the previous package and a completed upgrade. |
| Package | The canonical Windows debug build passed. The packaging checks passed for document conversion, browser provisioning, bundled runtime DLLs and Ollama integrity. The real upgrade used two distinct executable digests and minimal packages with llama.cpp, Python and app-local runtime DLLs. |
| Installed upgrade | Each build ran headlessly from the same program path, which contained spaces and a non-ASCII character. The new installer refused replacement while the old app was running. The old installer restored the interrupted replacement, then the new installer published the updated build and retained the previous executable. |
| Data and cleanup | Workspace file hashes matched across the program operations. The recovered and upgraded builds reopened the same fictional job, saved comparison model choice and revision of the reviewed native preference. All three app launches shut down gracefully, their process Jobs drained and their listeners closed. The installed-app driver sampled at least 24.42 GiB of free RAM. |

The first harness stopped at a case-sensitive comparison of two equivalent
SHA-256 strings in the recovery record. The continuation checked the digest,
recovered the same interrupted installation and completed the upgrade using
the original package and workspace. The harness recorded both stages with model
processes stopped. The full bundle on a clean Windows image, custom GGUF selection
across an installed upgrade, uninstall and power-loss recovery still need qualification.

| Private receipt | SHA-256 |
| --- | --- |
| Installer fixture checks | `fbf508e17dedca28119a76a417f62d9ac3d2b66e29ec3237802371671cbe9c76` |
| Source-bound package and build checks | `525a7cff5d82e7c83a864b6e99011a054963d937d89057a7b157a44d2456aee3` |
| Previous package | `dfdd262a3c8a5ca0d80255b1f2e3e7f39e21ea58b9bef7b18103b62199530` |
| Incoming package | `fedf867a44b0f50d98f0adb6f7d3735a1df6c2b4ef29b9200d74a8215b43cd12` |
| First harness stage | `4f6080b0df4fa75dd6a7c1246322f8308b2a6e3e552cb41b1377b59c1e484bb9` |
| Installed upgrade and recovery | `fef88f263617f0b2c8f17d3fc4e532628f012a9109239dd8ea3aa47551eb4994` |
| Windows source captures | `e7ac9c15312988f5ad2448cbf7c637b8fefb7cc35579652c38a1b3995a9da7b7` · `3164d12d4d37dd69b274397432a86efb1d1d206b285c58e560b3e018e3d440f0` |

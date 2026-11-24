# Full Windows bundle lifecycle

2026-11-24 · R01 and R11 · Windows x64 · standard user

The full package built from `2af3a97b` installed 22,904 files in a fresh
private profile at a path with spaces and a non-ASCII character. The installed
app converted a fictional DOCX to PDF, extracted the exact text and rendered
the one-page result. Bundled Chromium opened a saved fictional form inside the
isolated headless replay, captured the two expected controls and closed. The
packaged llama.cpp server reported `b12631`. The packaged Ollama client
reported `0.40.16`.

The file check after those operations found 39 new `.pyc` files from
LibreOffice's embedded interpreter and bundled language extensions. All
22,904 original package files retained their fingerprints. The qualification
stopped at that check before repair and removal. A subsequent upgrade attempt
found three additional empty directories in LibreOffice's shared deployment
cache. The original snapshot covered file contents. The repeat compares both
directory entries and file contents.

The conversion worker now disables Python bytecode writes in the LibreOffice
child environment. The installer also recognizes older LibreOffice caches
when each cache file corresponds to an inventoried Python module and an
interpreter DLL in the same bundled component. Repair, upgrade and uninstall
retain the recognized caches separately from the verified program tree.
Unrecognized files still trigger the existing inventory checks.
[CPython 3.13 initialization configuration](https://docs.python.org/3.13/c-api/init_config.html#c.PyConfig.write_bytecode)

App-managed LibreOffice now puts its shared deployment cache alongside its
temporary conversion profile. A headless test with the bundled converter
initialized that cache in the designated location, produced a PDF and left
the program's file and directory inventories intact. The installer preserves
the old, empty deployment directory chain with the bytecode caches. A
deployment directory containing other files still blocks replacement or
removal.

Reusing the prior package's Ollama runtime exposed duplicate Microsoft
runtime paths. The packager now verifies every prior Ollama file
against its inventory and keeps the DLLs already supplied by the new bundle's
pinned Microsoft runtime. The rebuilt package kept all six dependency
inventories byte-for-byte, including both inference engines. Its ZIP was
2,648,216,591 bytes.

The installer fixtures passed in Windows PowerShell 5.1 and PowerShell 7. They
covered bytecode tagged for the wrong interpreter, unexpected files in a
deployment cache, separate retention and interrupted removal. The package
fixtures covered replacement DLLs, unowned collisions and damaged prior bytes.
The final source passed 1,578 workspace tests, with 677 ignored. Formatting,
warnings-denied Clippy and the optimized Windows build passed.

## Standard-user upgrade and conversion repeat

The rebuilt package upgraded the original full installation. The previous
program tree matched its extracted package and the separate backup retained
all 39 cache files and 12 added directories, including the three empty shared
deployment directories. The installer preserved the encrypted workspace
database and its DPAPI-protected key byte-for-byte.

The upgraded app opened headlessly with a system-only `PATH` and selected its
bundled Python and LibreOffice. It converted a second fictional DOCX, extracted
its exact text and rendered the inspected single-page PDF. All 22,904 files and
2,047 directories matched the package after conversion. The app exited
gracefully, its process Job drained and its loopback listener closed.

Repair restored the complete current tree and retained a second verified
program backup. Uninstall removed the private installation and preserved both
backups, all legacy cache bytes and the encrypted workspace. The upgrade,
repair and removal took 153.031, 149.166 and 61.570 seconds respectively. The
lowest recorded free-RAM sample during the install and repeat was 21.585 GiB.

The closing audit recorded 31.34 GiB of free RAM and zero matching process,
service, startup or scheduled task entries. It found zero resident comparison
models and zero rehearsal profiles. Nineteen firewall event 2099 records had
no executable or path match to this work. The additional read-only registry
check found zero matching readable paths and four inaccessible entries.

This was a fresh private profile on the existing Windows host. The model
settings reported the llama.cpp default and a requested 65,536-token context.
Qualification on a clean Windows image and matched inference workflows remain
open. Both inference runtimes are available for that comparison.

| Private evidence | SHA-256 |
| --- | --- |
| Initial installed tool and browser results | `ac7d8e090003850089160c7d2c049556166f17b3dfbb3cf0ceec457f5df24b3f` |
| Added bytecode and directory inventories | `00926cede4be7ea0d94b6afcb0016a2ec9ed22b56ae56019f151f05fcf015f11` · `b3fdc656642308b39076c985e8793cee75014e1f06beddf319b2e1832e174c30` |
| CPython configuration capture | `2cf5f6e2ce49350916777ecb901a726026ffd8efe02cd008d5562d29fd43913e` |
| First package reuse refusal | `952492c3555053e16c5f327b2a461904b5915525c5bfef2696702cb4c5f06998` |
| Upgrade refusal for the empty shared cache | `87b22cd886126419f97baf358e42aac5bb3a72d0c2c5dea964ff05f63438005b` |
| Isolated LibreOffice bootstrap check | `425e5ebfa7d52ca0ba58e138997cba0fafb18f6b11df47a261650255ea369c92` |
| Windows PowerShell and PowerShell 7 installer checks | `bbd37b9fd82f5faaea9e52f74289ce759931a7247dedae00a34931015d8854e1` |
| Source-bound tests, lint and build | `0f21477cc7249f23a2eb7d552172c58e2c828953d320cf1129524db7618d8d3a` |
| Full private bundle | `e4cda967472abdabcf80d4e100717016f1079ad801015b024f3fefa3baddf3c9` |
| Full bundle lifecycle receipt | `f882fa7f1345acada8ca98228a6d37eb0d8e61942ee74166c8fc2b147dd88dff` |
| Inspected PDF preview | `22063cbfb3671ed5145e24577d9b43d11bb48d5dbbec16db0b2e16c923533140` |
| Closing host and firewall observations | `304b742fd16fc9edc66b74a3fe870d5bd6721f6a3116dc8ec97a6c3bd7921c1d` · `c9962b4adb79d21f3f8aea7eabe95dc267c6f5d505b3b59345128326ed3048aa` |

# Windows program removal and data preservation

2026-11-24 · R01 and R11 · Windows x64

The original extracted package can remove its per-user installation with
`-InstallDirectory` and `-Uninstall`. The installer checks the canonical program
path, package manifest, entry types and file bytes. It refuses an active program
and serializes changes to the same destination. The verified program tree moves
to a sibling folder before deletion. The manifest remains until the other files
and empty directories are gone, so the same command can resume interrupted
removal. [Windows removal guidance](https://learn.microsoft.com/en-us/windows/win32/msi/removefiles-action) · [.NET directory deletion](https://learn.microsoft.com/en-us/dotnet/api/system.io.directory.delete?view=net-9.0)

Workspace data and model files keep their storage paths. Earlier program
recovery copies remain available. The uninstall removes a Start Menu shortcut
when its description, target and working directory identify the same copy.
[Windows shortcut fields](https://learn.microsoft.com/en-us/troubleshoot/windows-client/admin-development/create-desktop-shortcut-with-wsh) · [Setup instructions](../RUNTIME_SETUP.md)

## Qualification

Windows PowerShell 5.1 and PowerShell 7 passed the installer fixtures. The
fixtures covered a wrong package, an unlisted file, modified bytes, a directory
junction, interrupted removal after the rename, interruption during deletion,
and a retry after preserving a new foreign file. They verified that a matching
shortcut was removed and a shortcut for a different installation was preserved.
The packaged script also resumed an empty removal directory and preserved its
neighboring file. The install, repair, upgrade and recovery tests passed.

The built package ran on the current Windows host with a standard-user token.
The installer refused removal while the headless app was running. After it exited,
repair created a previous-program copy and uninstall cleared the active program
path. The workspace file hashes and the previous-program digest matched across
removal and reinstallation. The reopened app read the same fictional job, saved
comparison model and reviewed native preference. Both launches shut down, drained
their process Jobs and closed their listeners. The installed-app driver sampled
at least 21.08 GiB of free RAM. The Windows build and package checks passed.

The closing audit found zero matching processes, scheduled tasks, startup
entries, rehearsal profiles or resident Ollama models. It sampled 22.71 GiB of
free RAM and zero new firewall permission records. The CIM service inventory
was unavailable. The separate registry pass found zero matching paths in its
readable entries and four inaccessible entries. The installed test used a
minimal native bundle with the model processes stopped. Full-bundle operation
on a clean Windows image and power-loss recovery still require qualification.

| Private receipt | SHA-256 |
| --- | --- |
| Both PowerShell fixture runs | `fefd7c66903f7a180fb775a399fdaf7583e9cbf15eff43043f379fbf2a6603b0` |
| Source-bound package and build | `7dc204abac9318a087aa7341936473ccf249687f3715255711866fa913559e47` |
| Test package | `cc1f18b7839d35bac8d20e027641e6ff5730407708d29c8d3237ca70aaa572f3` |
| Installed removal and reinstall | `5b16c7ef05190e8cb82ac593f4d772c9d1e2545d00547b923c5fd3f70af17474` |
| Resumed empty removal directory | `d665c991011da70f3ae1d25226a505724f0d8db0fcb3ce3c24db23dc3436d369` |
| Windows source captures | `8ff23e80ddc7da2a9200637c988e3475e3bd849eecad591aa2f2ee9bc16d915e` · `ec1f99211ee1434e941eaa9721e8cdbac8448be940da8c5d07e3c6b5187feaba` · `a4f8ee976308f48406e0378fa5e7b6e676dcd1e265ab48884ea743a826c774f3` |
| Closing host and registry observations | `765317c56eb3d8cb03a90236fb12408952f9bc67aa906478f0c10a1eada3fd41` · `38eafdd5732f06ad42a4be758af5bf7ceae7f655604a684168da297c4f84f57f` |

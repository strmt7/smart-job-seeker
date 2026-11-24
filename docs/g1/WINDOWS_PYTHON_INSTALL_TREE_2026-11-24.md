# Keeping installed Python files intact

2026-11-24 · R01 and R11 · Windows x64 · standard-user profile

On `d90d313e`, **Check PDF tools** completed successfully using the bundled
Python 3.15.2 and wrote 215 `.pyc` files in the program directory. Every file
originally installed retained its fingerprint. The installer then refused both
repair and uninstall because the new cache directories were outside the package
inventory. This was reproduced through the installed app on a private profile.

The document and setup workers now launch Python with `-I -B`. The explicit
option prevents import-time bytecode writes when Python runs in isolated mode
and ignores its environment settings. [CPython 3.15 command-line options](https://docs.python.org/3.15/using/cmdline.html#cmdoption-B)

Repair, upgrade and uninstall can preserve a recognized legacy cache before
moving the program tree. The cache must be in the bundled Python library, and
each entry must correspond to an inventoried source module and Python DLL.
Links and unrelated files still cause refusal. Cache files move as complete
directories into a separate backup. The old program tree retains only its
package entries so the original installer can still restore it. The staged
replacement and all package file checks keep their existing inventory rules.

The Windows PowerShell and PowerShell 7 fixtures passed. They check mixed caches
with unrecognized files, retention during repair, and cache preservation across
an interrupted uninstall. The same tests retain their prior coverage of damaged
packages, concurrency, path aliases, interrupted upgrades and workspace data.

## Installed upgrade and PDF operation repeat

The test copied the affected program tree and interrupted the rebuilt installer
between its two program renames. All 215 cache files retained their SHA-256
digests in the transaction's separate `python-cache` folder. The unmodified
previous installer restored its original program files, and the restored app
reopened the same fictional job. The resumed upgrade preserved the encrypted
workspace database and key.

The updated app checked its bundled PDF tools, accepted a fictional PDF,
extracted its exact text and rendered its single page. The inspected image
showed the expected text. The complete program tree matched the package after
these operations. Repair and uninstall then succeeded, and the workspace and
all 215 retained cache files remained intact. All three owned app Jobs drained
and their listeners closed. Minimum sampled host free RAM was 22.51 GiB.

Windows validation passed 1,578 tests and recorded 677 ignored cases. Formatting,
warnings-denied Clippy and the optimized app build passed. The closing audit
recorded zero matching processes, startup entries, scheduled tasks, rehearsal
profiles or resident comparison models. Two new firewall event 2099 records
had no match to this work. The service CIM query was unavailable. The registry
fallback found no matching readable service paths and four inaccessible keys.
The installed repeat used a minimal bundle on this host. The clean-host full
bundle and paired model comparisons remain open at a closing sample of 23.05
GiB of available RAM.

| Private receipt | SHA-256 |
| --- | --- |
| Installed baseline and two installer refusals | `032ce4a5a0c973c3d50a1b36bf6e777281602aeb4551180ee3e1ab3e31791aed` |
| CPython 3.15 documentation capture | `df626682157d39759175bf51178605c68f5853e5f1d190a2c5eb756f7f1709f3` |
| Both PowerShell fixture runs | `2069fb9c3862de827c20538952bce0f9b20480b61d39e768906429ec1da1189c` |
| Source-bound Windows test, lint and build controller | `fad570efa6f65ef8564abc0d43b982465a2cd31606edf69869b419afe62aacb1` |
| Fixed optimized package | `2528551167564eaed3ce3773dc3bc7df32b2d172166e65a610c4b41cf00e3c38` |
| Installed recovery, document and removal receipt | `407c17414692d5cb916c0eee2cf63d9af8d8a3537e8d37495bdb6dbe0d7178d2` |
| Inspected fictional PDF preview | `d99e34fc5d61c86577eea9b213f68a9c0d0f87695d23dc3eb075b4436120ea20` |
| Closing host audit | `a80dbbfc869910ba43b8ab01c72b9f0e5fee483e8de755319791d32c15a34e3a` |
| Registry, firewall and profile observations | `7ee192018ce303182a78382fff5843827f3c5ab7fa6dd5c58be34d115c258d06` |

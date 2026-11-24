# Windows program lifecycle with a saved GGUF pair

2026-11-24 · R01 and R11 · Windows x64 · standard-user token

The test copied an encrypted fictional workspace into an isolated user profile.
It used the normal encrypted settings store to seed revision 2 with the custom
Gemma 4 12B pair and a prior verified 64K text and vision receipt. The two local
files matched the earlier weights and projector fingerprints. The fixture used
a hard link to the existing weights and a separate copy of the projector. It
opened the weights only for hashing. The current Windows machine ran the
installed binaries headlessly.
[Original model qualification](LLAMA_CPP_NATIVE_SELECTION_2026-11-23.md)

## Baseline on `194a6dcb`

The original package and a distinct optimized build both read the same custom
model name, weights and projector paths, 65,536-token request, saved check and
comparison model. The installer refused an upgrade while the previous app was
open. The upgrade, repair, uninstall and reinstall preserved the encrypted
database and workspace key across program operations. After reinstall, the
app reopened the same saved model and fictional job. Independent rehashing
confirmed both model files were intact. All three app Jobs drained and their
listeners closed. The minimum free RAM sample was 21.63 GiB.

After the upgrade, the test temporarily moved the private projector. The model
check returned only the 26 GiB startup memory requirement at 22.5 GiB available.
The workspace retained the custom selection and its previously verified receipt.

## Earlier diagnosis for a saved pair

The owned runtime now opens the saved custom artifacts briefly before memory
admission and tool setup. A missing, unreadable or wrong-size file gives the user
a Settings error for the saved pair. Startup reopens the files and still performs
full fingerprint verification under the existing ownership rules. A valid pair
continues to the same RAM admission calculation.

The rebuilt package passed the same program lifecycle with the custom selection
and earlier receipt intact. With the projector missing, the app reported the
saved file problem at about 23.3 GiB available. An intentionally wrong-size
projector produced a file-size error. Restoring the exact projector produced
the 26 GiB memory requirement again. The saved revision and comparison choice
survived all three checks, and the final hashes matched for both GGUF files.

The source-bound Windows run passed 1,578 tests and recorded 677 ignored cases.
Warnings-denied Clippy, formatting and the optimized Windows build passed.
The final package run sampled at least 23.07 GiB of free RAM and closed all
three app Jobs and listeners. The closing audit found zero matching processes,
startup entries, scheduled tasks, resident comparison models or new firewall
event 2099 records. The service CIM query was unavailable. The readable service
registry paths contained zero matches, with four keys inaccessible.

The install tests used minimal packages and the previously verified model
receipt with inference stopped. Full-bundle installation on clean Windows,
post-upgrade inference and paired llama.cpp and Ollama workflows remain open.
The closing RAM sample was 23.28 GiB.

| Private receipt | SHA-256 |
| --- | --- |
| Previously verified custom native model | `109835b4925dff3d1a4984d008a1736789d27be7b7d9c4ccd8f1488c5ac480a3` |
| Baseline installed lifecycle and diagnostic | `28c003b588c2debedd244a136c26130fd9c0d19cbe090ddfd7a3cdf1422ebe4c` |
| Baseline optimized package | `bdf6795d44a8bd73d3800f32609d0975cdcb3d26514955954094fdaec8f31b22` |
| Fixed installed lifecycle and three diagnostics | `5cac697cdf09233bbe9e3d7934543dc0d709dc807b98ea2d0fa9a81b59ca5fb6` |
| Fixed optimized package | `56c9f8e3c68220907b30829e5fea6eca45f23a1bc83839e4ac744f75a48c8262` |
| Final Windows test, lint and build controller | `fe945d4452d8b753578cf944170e26ff59e78444c615c4453b9c00a131c569fb` |
| Closing host audit | `98e5ac61fa1693e6d8c51da29490b59760835d9be0c9b33af876fb9eb7911c19` |
| Registry, firewall and profile observations | `2d09311be62850e0115ab9a018d0ad03fe88d307f3959ff9e8a97d955acfbd2f` |

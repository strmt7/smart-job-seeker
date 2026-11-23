# Windows AppContainer profile resolution

23 November 2026 · Windows x64

The browser worker resolves the signed-in user's Local AppData through
`SHGetKnownFolderPath`. It uses that canonical path for the recovery directory
and for comparison with `GetAppContainerFolderPath` before staging a browser.
The same path drives profile cleanup. The worker initializes COM for the folder
lookup and frees the returned allocation. [Known folders](https://learn.microsoft.com/en-us/windows/win32/shell/known-folders) · [Folder lookup](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath) · [AppContainer path](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-getappcontainerfolderpath)

## Compiled comparison

Both builds opened the same fictional archive through the saved-page API with
`LOCALAPPDATA` redirected to a temporary application directory. The fixture
retained the signed-in Windows user profile. The baseline `3f0b0479` reached
its browser worker and recorded `profile_folder_mismatch`. The candidate
completed the preview. The archive served two requests, local isolation checks
passed, and both app Jobs drained on closure.

An independent path probe returned the same canonical folder with the standard
environment and with only `LOCALAPPDATA` changed. Changing `USERPROFILE` to the
fixture's empty directory made the Shell lookup fail with `0x80070003`, with
both implicit and explicit current-user tokens. The matched browser comparison
uses a valid Windows user profile and redirects the application environment.

The first mixed trial reached the owned native model and served dashboard,
duplicate review and file requests before its browser setup failed. Workspace
status returned in 1.4–14.1 ms and search Stop in 1.2 ms. That trial ended
during setup. A subsequent live trial reached browser startup but
its test monitor ran out of slots for the simultaneous Job members. The monitor
resizes its Job membership buffer within a bounded allowance. The original
failures remain in the private records.

The Windows build and warnings-denied Clippy passed. The workspace suite
passed 1,556 tests with 666 ignored. The separate worker protocol suite passed
17 tests, including native folder lookup with a redirected environment. The
profile comparison qualifies the startup and teardown mechanism. Full mixed
model rehearsal has separate evidence in the active plan.

| Private evidence | SHA-256 |
| --- | --- |
| Initial mixed workload and profile refusal | `a6acd6db1c75cc3a23536cd787509340695b484876e3e9d228a5e01aac9fbd2e` |
| Matched baseline preview | `9ac73cad4188cc950406d8aafb95e7080281cb73e6afcc59d3d6a7a79677e497` |
| Matched candidate preview | `553d3be6c96a8bb842cc98e27d48301c220783e73531726cae3ece40f5455c00` |
| Native folder comparison | `da1e5c524fa55ec7924f9c0ebb27befd41583129d8406cc2a61be0573bb77b9d` |
| Worker protocol tests | `8ceef72fcfe477516c31e786feebb93831b429ca9f0bf9ee0441d139172f795d` |
| Scope-bound Windows build | `3fab73dded9f9731df017a5221ce77e8b703247b6cf8a5d9ea932a98f717bbc1` |
| Native-model trial stopped by the test monitor | `a8b2560a77331ce3b46d7d6332c21287c788b86618185f27fabbd614b4ed8834` |
| Microsoft Known Folders capture | `c2e7536c55589bbfcbf32a924d76612d54c3f290a0a7baed4d74521de1c46917` |
| Microsoft folder lookup capture | `3c1d5a203ceae89b5e33c65e0d280dc21847a9ee0d0c88efbff6484495ecef15` |
| Microsoft folder identifier capture | `3324c4b80b7dba509fa97af3f38a521106c70adb4722cbd0e14b634b62c4d08c` |
| Microsoft AppContainer path capture | `249ceb5a868bef9e84aea54d87ba37331ddcbc35505285f9dc84478a82ec3a00` |

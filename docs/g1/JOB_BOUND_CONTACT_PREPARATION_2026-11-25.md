# Job-bound contact preparation

The saved-form route now stages contact-only inputs through the same job-bound
snapshot path as checked history and selected PDFs. The new contact-only
format requires a valid job identity, a canonical contact projection and an
empty attachment list. The loader keeps earlier snapshot formats readable.
An empty contact selection produces no candidate snapshot.

The headless controller now exercises contact selection through the compiled
app. It checks the active selection after reload, the retained candidate
digest, and the original source and preparation record after reopening.

## Frozen cases

The two archives, expected fields and terminal criteria come from the
[21 November held-out contact and credential cases](CONTACT_AND_CREDENTIAL_HELD_OUT_2026-11-21.md).
Both now bind the same fictional contact values as saved candidate inputs.
The evaluator keeps the case truth separate from the browser and the model.
The original corpus SHA-256 is
`69619ef0970076d465026c613f5382dc2c1e6cd0e703a7731e09d18301a4d499`.
The derived candidate-bound corpus SHA-256 is
`6038aadee2e1af568bef4555de6bf02a8f3d94f8026a1ac1e09818bc3a0c62de`.

| Compiled run | Retained result | Controller seconds |
| --- | --- | ---: |
| Email confirmation with model unavailable | Verified job-bound contacts, one isolated view, zero entries and a visible review state after reopen | 31.286 |
| Embedded history with model unavailable | Verified the earlier history-only input path, one isolated view and visible review after reopen | 33.499 |
| Email confirmation with native model | The first visual confirmation stopped at the model's host reserve. One entry remained unverified and the app withheld final review. | 249.450 |
| Credential reference with native model | The outer guard interrupted the run before its first verified entry. Reopening retained the source and showed the interrupted state. | 66.320 |
| Email confirmation retry with native model | One verified entry survived a host-reserve interruption and passed the independent reload digest checks. No final review was recorded. | 438.168 |

The model used the reviewed 65,536-token Qwen profile. The first contact run
started after the test controller's contact-only admission threshold was
reduced from 20 to 18 GiB. Its enclosing Job limit was 19 GiB, and its peak
commit was 18,348,503,040 bytes. The 6 GiB system RAM reserve applied
throughout. The two outer interruptions drained their trees.

## Review and recovery

The app now displays a memory-specific notice when the native runtime stopped
to preserve host RAM. The retained contact report reopened with the correct
review notice at desktop and 390-pixel window widths. Reopening the credential
and contact interruptions verified their original source, confirmed worker
and listener exit, and handled both zero and one retained entries. All checks
used fictional records and isolated headless browsers.

| Receipt | SHA-256 |
| --- | --- |
| Contact review with model unavailable | `e7f605a9367d981ad241ae451ec4f82a9f395b2d261d56f281e6c1f733fe14f7` |
| History review with model unavailable | `4bebf140db9ff17807769cdce11a4cc7c11a1afca2136d2649069128f6e6167a` |
| First native contact attempt | `89a6f566067d751f6c912f80b85dd56ebd96fb07edb8e175bcb5ef31387b5e93` |
| Native credential interruption | `867874bff7b3ed6e29c85a090139867bc125739518207f5854b45e8d874eeb6c` |
| Native contact retry | `07216ca36dd1296f465644332cb0a7a05bccd4ea2db8f1f67458dc5ac115afbe` |
| Credential recovery | `2bf1e9daf271b51cda048cb01ec8a02328708bd0ad390a3608b642fd42c1c7a6` |
| Contact review and checkpoint recovery | `f0b62fad6bb644f54fcfce7dff47a7826c38277fad982266522858268441fbe0` |

The Windows workspace passed 1,577 tests with 676 opt-in tests ignored.
Workspace Clippy, the normal Windows build and the source-copy UI test passed.
The closing snapshot found zero matching processes, services, scheduled tasks
or startup entries, with 27,499,057,152 bytes of RAM available. Neither new
firewall event matched the owned runtimes. The snapshot is
`target/development-host-1453e2be40b84ea2b0e688c3c8468238.private.json`.

The contact final review and credential handoff still require terminal native
runs. Compare resident system memory, Job commit and GPU residency under
controlled headroom before changing the reviewed profile. The separate
[embedded history evidence](COMPILED_FORM_LAYOUTS_2026-11-25.md#second-retry-at-the-60-minute-limit)
records the same host-reserve boundary and a successful two-entry recovery.

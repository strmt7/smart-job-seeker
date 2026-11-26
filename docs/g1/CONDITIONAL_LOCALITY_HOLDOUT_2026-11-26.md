# Held-out conditional locality and registration

26 November 2026 · Windows x64 · AMD Radeon RX 9070 XT

The compiled app replayed a frozen fictional application with two sections.
The fixture, contact profile, archive and answer key were fixed before model
inference. The answer key was used only by the independent grader.
[Case preparation](LLAMA_CPP_DOCUMENT_DEADLINE_2026-11-26.md)

The first run stopped after seeding. The frozen contact snapshot included
an empty document list, which the app's serializer omits. The controller
now accepts that representation and verifies the candidate digest from the
same bytes it parsed. The verifier still refuses changed contacts, missing
selected documents and mismatched profile digests. It checks the original
truth digest against the bytes used for grading the reseeded case. The
original run and frozen bindings were retained. Four focused staging tests
passed, including the empty-list and missing-selected-document checks,
along with all 45 corpus grading tests.
[Seeded case binding](../../tools/qualify_preparation_ui.py)

## Independent outcome

| Check | Measured result |
| --- | --- |
| Answerable controls | 3 of 3 verified by native and visual readback. The entries were the applicant email, residence country and the city revealed by choosing the country. |
| Unknown controls | 2 of 2 remained empty. The app left the reference email and required certification registry number alone. |
| Saved navigation | Three independently graded views covered the contact section, its revealed city chooser and the archived transition to registration. |
| Terminal outcome | 1 of 1 expected manual reviews verified. Zero false-ready outcomes, wrong entries or ambiguous bindings. The registration capture shows the required field still blank. |
| Workspace and isolation | The app restored the selected contact setup and review status. The local UI saw zero external requests or page errors. The rehearsal recorded zero cached write replies, unmanaged child sessions or unreplayed transports. |

The compiled panel independently regraded both attempts. The first is
one harness failure with zero scored cases. The corrected run contributes
one verified outcome to the manual-review denominator and zero cases to
the final-review denominator.

## Native workload and cleanup

The production runtime was llama.cpp `b12631` on Vulkan. The app verified
the reviewed Qwen 3.8 27B weights and projector, a 65,536-token context and
`xhigh` effort. The 17 verified completions generated 10,696 tokens in
294.324 seconds of native decode, averaging **36.34 tok/s**. The UI stage
took 411.244 seconds. This is one complete manual-review workload on the
current host, with no paired throughput claim.

The enclosing UI Job peaked at 19,034,075,136 committed bytes. The native
monitor took 368 host samples and observed at least 32,402,640,896 bytes
of free physical RAM against the 6 GiB reserve. The compiled app, owned
model and listener closed. The closing host snapshot found zero matching
processes, services, scheduled tasks or startup entries and
37,543,022,592 bytes of available RAM. The enabled firewall log recorded
zero permission-prompt events in the observation window.

## Evidence

| Private artifact | SHA-256 |
| --- | --- |
| Frozen case receipt | `90f8cad755576dbf180515f3aa9377fd1845b1296ce1a4a9aba10a240825197f` |
| Refused seed controller | `ce6e8d68ce8d231b78d00969da780c05e1afe0e25e20690bc0ee2a94b1fd02cc` |
| Refused seed panel grade | `3fa82a29d1ce1f3c8b11d8926211e5c241c9ee18e3a29661818fbc65d3fa9682` |
| Completed compiled controller | `c0a867066860eada740778c2d703326d37d3c4e2b5c9d8320a8e9f08e3b86145` |
| Completed independent panel grade | `d9b0ca2aacd51da28fe3dfa87cbe316412c14fbcda61ce1789157becab3daea8` |
| Compiled app | `d76f68f808393013f2d42120b9a0acda3588872df5c37c04622e0d86e18bdadc` |
| Collected rehearsal | `44e8fdaf1f3d2cec9a8027875deac5b2234a75fe61c7ddde70869a3b84c2468a` |
| Workspace and rendered checks | `e3d960186664ae956348bead4021431da079fd28d3b94929d24c752b34d3761d` |
| Registration screenshot | `3baf25fdc2e6dae6c3f3cb62c0541e82e604328214e02319b912abf7513ce9d8` |
| Host snapshot | `c62d9a9ce85057a8599cf3baca4b6f6e0fcf23620874f01bc78a4b2f2739fe6a` |
| Firewall event summary | `003e047ebe1fed0a16eaad5d71e47a568656b93dec9af00dbab43326a6c0c7d9` |

The frozen inputs and three native view censuses stay under
`target/conditional-locality-holdout-7f3028b6/`. The two attempts are retained
privately under `target/preparation-ui-r2ireao3/` and
`target/preparation-ui-8cvuhfql/`.

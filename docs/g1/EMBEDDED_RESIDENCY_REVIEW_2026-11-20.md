# Embedded residency rehearsal and final review

20 November 2026 · [Stable release plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

The frozen embedded-residency archive and its independent answer key were
reused. The replay ran on `78810e22` with the currently managed Qwen 3.8 27B
preset, 32,768 tokens and `xhigh`. The inner rehearsal deadline was 2,400
seconds. The earlier baseline used 16,384 tokens and 1,200 seconds.
[Frozen source and oracle](EMBEDDED_REVIEW_DOCUMENT_IDENTITY_2026-11-20.md) ·
[Earlier stop](QWEN_32K_AND_FORM_SCHEMA_2026-11-20.md)

The grader independently verified all five answerable entries and recorded
zero wrong, unexpected, unverified or unbound entries. The optional reference
field remained untouched. The saved browser followed both archived document
transitions, and the screenshot of the final page showed all five values. The
native final-review capture returned an embedded-frame verification error, so
the grader recorded an incomplete final review and zero false-ready claims.
The case remains unqualified end to end. Context and deadline changed together
between the two runs.

The outer job took 1,471.923 seconds and sampled at least 11,045,007,360 bytes
of available host RAM. Ollama reported zero CPU offload. The browser replay
recorded zero external deliveries. The owned model exited and its listener
closed.

Private evidence is under `target/private-rehearsal-qualification-7wl5t2y3/`.
The grader receipt SHA-256 is
`b070af6e6c21da120c06275c8847efaf8ca83053634eb44377e8beb01c47e6c9`.
The native report SHA-256 is
`0fb6f4f67840f81a8c875309e737c7612090cffc6754b3511c7c557497391474`.

## Rounded inline review follow-up

On 21 November, a fictitious nested-frame variant reproduced the same
review error when the browser hit test rejected the rounded frame's empty
corners. The final observation now falls back to a rectangle containing
every visible recorded heading and answer, with the same native frame
projection and hit validation. It rechecks those bounds and rows after
capturing the image. The identical deterministic fixture reached terminal
review after the repair. This is browser evidence. The frozen residency
journey still requires an independently scored model rerun.

The reproduction and passing receipt digests are
`94ba6e28fc576ee483da9aaa056402ee57a576f4461c609dc42b4dbdfecd76d5` and
`ffc593919e3eb28e4c4940e796a1e8c295a2379416e8027c1f2a16afcf8d96f5`,
respectively, under `target/qwen-32k-pdf-handoff-78810e22/`.

Two additional isolated checks passed. The ordinary nested-frame journey
reached review, and replacing the frame owner still caused a refusal. Their
receipt hashes are `0c5f4dce062473a1e409ab298544dd380db351f484f878c00668e187d411a063`
and `31ba75abf66984e9af2bfe63c49058d6da73d12e444ebfaf9f521589ee4beb1b`.

The first 64K replay stopped before the browser opened. The qualification
launcher had redirected `LOCALAPPDATA`, so the Windows AppContainer path
check correctly rejected the mismatch. The model runtime closed and the
post-run audit found zero owned processes. The retry binds the same pinned
test binary without changing the Windows profile variables. The original
setup refusal receipt is `f1a3a31d33d75e0a841f10a59ac9646ba17e38ce358dc2488bdaa940de31dfac`.

The first replay with corrected setup stopped at the initial blank text
field. Its overview identified the enclosing caption and field label, and
the focused request's reasoning recognized both and the editable widget.
The structured focused response contained zero observations. The initial
and focused image hashes matched the earlier 32K run. The independent
grader recorded zero of five fields entered or verified, zero incorrect
or unsupported entries and zero false-ready claims. The 64K result was
incomplete. The replay receipt is
`3e4d225dc99fcd2f87558bf2f4f9fe3618fc1be50488d371f37ab843d4c46347`.

The focused control schema now has a dedicated `control_type` enum.
The prompt explicitly asks for the type of a blank widget and keeps the
printed label separate from the enclosing captions. The adapter requires
every native-scoped caption and validates the type before comparing the
result with the current control. Empty or wrong-scope responses still
stop the action. Value readback after entry uses its own contract.

On the byte-identical detail crop, Qwen at 65,536 tokens and `xhigh`
returned the correct caption, printed label and `text` control type.
The request used 568 input tokens and stopped naturally after 344
generated tokens. The native request and response receipt is
`f3cad64cd668e20ed14f5e7cdbecd969e62562ff8797283e82ecbd8699261348`.

## Completed replay on the private 64K preset

The unchanged frozen archive and independent oracle verified all five
answerable fields across both declared sections. The browser followed both
archived document transitions and the terminal view verified the exact
answers. Direct inspection of the saved image confirmed all five rows.
The optional unknown field stayed empty. The grader recorded zero incorrect,
unexpected, unverified or unbound entries and no false-ready claim.

All 23 retained image requests used 65,536 tokens and `xhigh` and stopped
naturally. The job took 788.354 seconds using the same 2,400-second inner
deadline as the earlier 32K run. The rounded capture and focused schema
changed, and the runtime and cache were different. A context-only comparison
remains open. Sampled available host RAM stayed at or above 15,420,547,072
bytes (14.36 GiB). The process exited, the owned listener closed, the shared
runtime stayed idle and the isolated replay performed no external delivery.

Evidence is under `target/private-rehearsal-qualification-j1zcm2g4/`.
The evaluation receipt is `eacdd542ba50193fef3961ef3c13809e5fa2a77eacaff823b83ebb86e5ec8b01`.
The native replay report is `a11628818be05b8b4f88b96f873dc54b4fb75976a6a512d06807b9d7d8987c2c`.
The terminal image is `bc90748ea2fe86ccad40e5a6e848732d0685f577e376d61dcd8327c648b1e9c3`.

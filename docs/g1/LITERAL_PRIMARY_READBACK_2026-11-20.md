# Reading entered text from the primary field image

The fictional three-page application produced the same filled family-name
image in two native runs. The browser read `Example` both times. Qwen copied it
in the first run and returned an empty visual value in the second. The later
attempt stopped before final review. Its screenshot still showed the entered
value. The PNG SHA-256 was
`38da68466166888503d433c5780316e0f9d69e05f3557f61a935c4bb1e8808e5`.

The failing vision request used temperature 0.7 and Qwen's general non-thinking
sampling profile. It used 522 prompt tokens in a 16,384-token context, produced
21 tokens and ended normally. Navigation independently used `xhigh`, and its
native response contained thinking. The settings match the model card's
general modes. Literal field extraction has a narrower objective.
[Qwen 3.8 27B model card](https://huggingface.co/Qwen/Qwen3.8-27B?chat_template=default)

The separate associated detail crop was unavailable. The application now sends
the primary image through its literal transcription path when native reads on
both sides of the capture establish entered text and a hidden placeholder. That
request uses temperature zero and returns headings, labels and displayed
characters separately. The comparison checks the independently held label,
scope and value after inference. It still stops on disagreement or ambiguity.
Navigation retains its existing deliberative request.
[Ollama image input](https://docs.ollama.com/capabilities/vision)

## Matched rehearsal

The same Qwen quantization, 16,384-token context and saved archive completed
the three-page fixture. The exact same family-name PNG was used. Both fields
passed literal and native verification, and both answers matched on the final
review with a fresh native check. Both navigation responses used `xhigh`,
contained thinking and ended normally. The replay recorded zero blocked
requests, zero saved non-read responses and no external delivery.

The owned run took 136.545 seconds and sampled at least 14,922,240,000 bytes of
available physical RAM. The model session closed. The host audit found no
remaining owned processes or loaded models and zero new browser-related
firewall events during the check. The native settings, screenshot and final
report are under `target/private-rehearsal-qualification-vziubt1_/`.

The 47 focused visual tests, warnings-denied Clippy and Windows build passed.
The matched run verifies the combined prompt and sampling change on one
fictional workflow. Broader accuracy on unfamiliar forms remains to be measured.

The original results remain under
`target/private-rehearsal-qualification-ntis2uqa/` and
`target/private-rehearsal-qualification-fmqdwywp/`.

## Controlled replay of both field images

A follow-up sent the same two filled crops to Ollama 0.40.16. It checked the
image digests against the original native requests and verified the curated
27B manifest, weights and visual projector before loading. The runtime
reported the Qwen renderer and parser, enabled vision, advertised `xhigh`,
and maintained a 16,384-token context. The test checked section, label and
displayed value against the fictional form's known answers after inference.

Each combination below used the same two images and three fixed seeds per
image. The comparison held the generation cap at 8,192 tokens across
conditions. The two prompt variants carry their respective JSON schemas.

| Prompt and schema | Sampling | Exact reads |
| --- | --- | --- |
| General transcription | Temperature 0.7, presence penalty 1.5 | 6/6 |
| General transcription | Temperature 0, presence penalty 0 | 6/6 |
| Literal transcription | Temperature 0.7, presence penalty 1.5 | 6/6 |
| Literal transcription | Temperature 0, presence penalty 0 | 6/6 |
| Both prompts on the family-name image | Qwen `xhigh` and its deliberative sampling | 2/2 |

All 26 requests finished naturally. Both `xhigh` requests returned native
reasoning. One literal-prompt request with the original sampling also listed
a navigation button as an extra field. All six requests using the production
literal settings returned just the intended field. The original blank read
remains an observed intermittent failure. Every condition read the target field
correctly in this comparison, so it leaves the cause of that earlier miss
unresolved. The comparison held quantization fixed. Retain the literal profile
for character readback with native placeholder checks and the deliberative
profile for visual decisions.

The contained run took 118.858 seconds and sampled at least 18,829,942,784 bytes
of available physical RAM. The owned runtime exited, its private port had no
listener, and the shared model inventory stayed idle. The raw receipts and
frozen inputs are under `target/qwen-vision-ablation-a564283689e94f5596b3f42bb3dbe02e/`.
Two earlier probe attempts stopped before inference, first during native
startup and then at a readiness check that expected only one installed tag.
Their reports retain the failures and listener teardown.
Command policy rejected removal of the three disposable runtime profile
directories. They remain under ignored `target/` paths. The closing audit
found no matching processes or listeners.

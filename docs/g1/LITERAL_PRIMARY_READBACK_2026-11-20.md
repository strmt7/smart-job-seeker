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

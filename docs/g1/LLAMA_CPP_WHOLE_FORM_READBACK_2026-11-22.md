# Native vision for filled form review

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Page segments and field close-ups use the selected llama.cpp profile. The
model transcribes the PNG using a bounded schema. Reviewed answers enter the
deterministic comparison after transcription. Matching values must also pass
a typed DOM readback. The API rechecks the page signature and pixels before
reporting freshness. It records disagreements and changed captures for manual
review. The attempt folder keeps the original capture, the model/runtime
receipt and the results of later freshness checks.

An expired or replaced review session cancels its model task. The worker
keeps its lease through teardown and saving the result. An orphaned result
cannot clear the need for manual review. A regression test exercises an
in-flight request guard, a late completion and the durable queue flag.

## Headless API qualification

The opt-in test uses the isolated AppContainer browser and a checked-in
[fictional form](../../apps/web_app/tests/fictional-visual-review.html). It
calls the same authenticated start and status routes as the web workspace.
The independently known answers are `Mira` and `Reed`. The rendered values
are `Mira` and `Kearns`.

On the first run, Qwen transcribed both values in the segment and the field
value in the close-up. The close-up also included a clipped page title as a
section heading. The deterministic comparison found the right field, and
the DOM confirmed its value. The native close-up prompt now asks for only
complete enclosing group headings. The next run stopped on a fixture assertion
when the model prefixed both whole-page labels with the complete visible
heading. The oracle now accepts that full heading on the segment and requires
the exact field label on the clipped close-up. Both still require exact
transcribed values and correct comparison results.

The final run passed both captures through llama.cpp `b12631` on `Vulkan0`
with the pinned Qwen 3.8 27B `UD-Q3_K_XL` weights, 65,536 context tokens and
`xhigh` reasoning. Both requests produced a verified completion and released
the owned server before the result was returned.

| Check | Observed result |
| --- | --- |
| Page segment | Read `Mira` and `Kearns`. The DOM confirmed `Mira`. The difference between `Kearns` and `Reed` queued manual review. |
| Field close-up | Read `First name` and `Mira` without the clipped heading. The DOM confirmed the value. |
| Capture binding | Both results saved the model receipt and observations. Their digests matched the encoded PNG inputs, and the fresh captures matched. |
| Change at the same URL | A different fictional value changed the pixels. The API withdrew the match, saved the new capture and marked the form for review. |
| Navigation after capture | A changed URL invalidated the original observation. |

The isolated browser rendered fictional values and used one typed edit. Its
trace contained zero click or submit actions. The test sent zero applications
or emails. This evidence covers one form, two crops and two changes.
Native cancellation during generation, dense and scoped controls, held-out
layouts and matched legacy workflow comparisons still need qualification.

## Build and host observations

The Windows build and warnings-denied Clippy passed. The focused review
checks passed 55 tests with 24 ignored. The workspace passed 1,540 tests with
662 ignored. The opt-in headless API test passed separately. Its executable
and the build were checked against the same 761 source files.

The final API run took 140.217 seconds, including both native model starts.
Across 276 RAM samples the minimum available host memory was 15.88 GiB. Peak
test Job commit was 16.72 GiB. The closing audit found 32.89 GiB available,
no matching worker processes, no resident shared models, no matching scheduled
tasks or startup entries, no temporary model profiles or browser recovery
receipts, and no new firewall event 2099 records. The Windows service query
was unavailable. Registry inspection found no matches across 889 service
image paths and 241 service DLL paths, with four inaccessible keys.

| Artifact | SHA-256 |
| --- | --- |
| Windows development app | `ce1f0fb7766914de1d713ff9bab79d6769bc79c5fb447c7c3ec1ba9ae120426b` |
| Headless test executable | `36f6e6bb5d2ad429323543d45de227a7cae2c63dcd944b0a26318607dfb119b1` |
| Fictional form input | `5851e55c40e2f0c4b2bcbe20bd2cdf4c98e94fad1b039f0bb53c1a9138573942` |
| Initial native log | `dcee860fed353106e4b97a428207714fd7e7e623a05c966f8fa77d3e6307c79e` |
| Repeat stopped by fixture assertion | `806847df159771b762a00f0a45e3819e726bd2d11aa5c5eb39b5b4d107a8c201` |
| Final native log | `751dad23cab844fc645aed87734e7cda54849917ed06daf59983b63f0dbd86ee` |
| Segment PNG | `fe4e064647f814ae119b0db3441f79e65e08bb66d63b667aa54a656e17eef055` |
| Close-up PNG | `3fd2a810000a96954fcf20d1c5e4433d25efcac054b0d92c425133e9cbd497b8` |
| Changed capture PNG | `91847932f08d0247a5736a6e597e8350d5fe5ce1a8f1438df63b247ae32db6f7` |

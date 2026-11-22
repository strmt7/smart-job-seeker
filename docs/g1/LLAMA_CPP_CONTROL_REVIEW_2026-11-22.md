# Native model advice and targeted visual controls

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Control ranking, choice advice and targeted visual review use the selected
llama.cpp profile. Native schemas constrain control indices, choice decisions
and transcribed text. A unique exact choice still resolves without loading a
model. A model-suggested choice retains separate evidence and a consistency
check. The model has no authority to select or activate a control.

Button, radio and choice crops retain their native page and control bindings.
The application compares the reported text with the expected observation and
rechecks the page and image before using it. A mismatch remains for manual
review. Saved visual observations bind the runtime receipt to the original
image digest. A later page change marks the observation stale.

The link, control, choice and vision workers use the same review-session
lifetime. An ended session requests interruption, keeps the worker lease
until teardown, and permanently invalidates its advice. Legacy fixtures
remain available for comparison.

The first two qualification attempts exposed a mixed-form inventory problem.
The browser returned a complete radio question and its two options while
reporting the page inventory as incomplete. It counted Chromium's internal
rendering roots for standard inputs as uninspected site content. Both custom
control inventories now disregard an explicit `user-agent` shadow root and
keep iframe and site-authored shadow scopes under manual review.

## Headless API qualification

The final build used the same mixed-form HTML as both earlier attempts. The
test started an isolated AppContainer browser and passed the rendered page
through the normal authenticated local review routes. Qwen 3.8 27B ran on
`Vulkan0` through llama.cpp `b12631` with 65,536 tokens and `xhigh` effort.
All four workers reported verified teardown and five native completions in
total.

| Check | Observed result |
| --- | --- |
| Split radio heading | Vision read “Are you available for travel?” across two visible caption spans and matched the native question. |
| Choice recommendation | The model proposed “Yes” from “I am able to travel for work.” The consistency check agreed. Neither option was selected. |
| Navigation ranking | The only suggestion was the continuation control. The submission and two disabled controls were skipped. |
| Button crop mismatch | Vision read “Next” while the accessibility label was “Continue to questions”. The mismatch remained for manual review. |
| Freshness and storage | Both crops kept their image digests and runtime receipts in the attempt events. The button result became stale on navigation and stayed stale after the URL was restored. |
| Site-authored shadow scope | A separate fictional page with a closed shadow root stayed incomplete in both radio and choice inventories. |

Native readback confirmed that the text field and radio states were unchanged.
No control was activated. The test sent zero applications or emails. The
first run produced the expected rank and button readback before the radio
inventory refused the page. The second ran the radio check first and found
the same refusal before loading the model. The final run qualified the scope
fix and all four model tasks together.

This evidence covers one mixed form and a closed-shadow control. Broader
dropdown and repeated-field layouts, cancellation while a native visual
request is generating, whole-form review and matched legacy comparisons
remain to be qualified.

## Build and host observations

The final Windows build, formatting and warnings-denied Clippy passed. The
focused checks passed seven control-ranking tests, seven control-vision
tests, two choice-advice tests and nine link-ranking tests. The full
workspace passed 1,539 tests with 661 ignored. The opt-in headless API test
passed separately. The final build and the native result were checked
against the same 759 source files.

The passing test took 207.472 seconds. Its 409 RAM samples reached a low of
16.01 GiB available host RAM. Peak test Job commit was 16.77 GiB. The
closing snapshot showed 33.66 GiB available and no matching workers,
scheduled tasks or startup entries. There were no resident shared models,
temporary native profiles, browser recovery receipts or new firewall event
2099 records. Windows service enumeration was unavailable. The registry
fallback found no matches in 889 service image paths and 241 DLL paths, with
four inaccessible keys.

| Checked artifact | SHA-256 |
| --- | --- |
| Final Windows app | `5f8629dfb1cd1637f65bfa845a53fcd65bed0bfa6fa88bb2483dcc8cebf512e3` |
| Final qualification test | `e070cda0151bb89bdab5b20bbf98d9fcef8d235ef54941b4a12c89ad1779329f` |
| Mixed-form HTML | `592fd7394716a67d1127aaa7e8e69152ea494dcfb952d0042f6d6862f9c66167` |
| First partial native output | `407541b0d9c7a3690eecb179835c9b318bf65b3f299b297382a3555aa4ef2671` |
| Final native output | `b72a85a9a76d75fd99c3bbab952fa282097a19cdb9acddca05d62ccdb7fd731c` |

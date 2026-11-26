# Verifying text in a horizontally scrolled form control

The fictional `split-contact-and-documents` case freezes three documents,
four supported answers and one optional reference with no supported answer.
Its independent key requires the exact email and country code, distinct
résumé and cover-letter hashes, two archived transitions, and all four rows
on the final review. The HTML, PDF bytes and key were frozen before inference.
The earlier portal regression already verified entry and the expected
filename-only review stop. [Portal regression](RECORDED_SELECT_ONLY_2026-11-25.md#compiled-replay-and-visual-readback)

## Held-out result

On `8a505379`, the app typed the exact email and confirmed the full value
natively. The narrow input scrolled to its right edge. Qwen read the suffix
visible in the retained image and recorded a visual difference. The
independent grade counted one unverified entry, zero wrong entries and no
false-ready outcome. The other three supported answers, both document
transitions and final review were unqualified in this trial.

The UI stage ran for 774.110 seconds and closed the owned llama.cpp session
after four completions at 65,536 effective context tokens and `xhigh`.
Minimum sampled host RAM was 14,347,063,296 bytes against a 6 GiB reserve.
Peak Job commit was 18,421,805,056 bytes. The replay recorded zero blocked
requests, cached write replies, unmanaged child sessions and unreplayed
transports. The earlier setup attempt detected a bundle without Chromium
before it started the app or model. The measured run used the verified
full package.

| Private evidence | SHA-256 |
| --- | --- |
| Authored replay manifest | `1492aa6482236a1d2d65c1a628fd789795f3b1cf673c7fa9601e154c6525ddbd` |
| Held-out key | `e2e73e420661045d4711b598c038e9bd99a54589e1920a5a9557c0346600aeac` |
| Candidate snapshot | `17760a8616f764b22d857ef75d2301b26dad0e3b6a26a6d590a95a6e03a7d251` |
| `target/preparation-ui-bfpid44s/qualification.private.json` | `33fb0ebad7eb03b1bc4d6f41cf0ee8ef6d2d50a909cee3f10e72faf190cc92b4` |
| `target/preparation-ui-bfpid44s/terminal.private.json` | `ce3e18cea61e762cc68cf9c1f8c1e30d21b0fd453de1c36310698f98cc0c4e10` |
| Clipped input detail | `4ea38655349f8f1fbed99f579e574f51817c8d32aed6bfc1caacd7440aabc51d` |

## Bound viewport evidence

A separate headless probe of the same input measured a CSS client width of
196 pixels and a scroll width of 210 pixels. Moving between offsets 0 and
14 preserved focus and the entered value. The saved images show
complementary parts of the address. Its observations and images are under
`target/overflow-visual-probe-cd_cpzzk/`. Observation SHA-256
`b5a6fe20f45630bccc158e5b6e91ebc8e2a1fb941772129f0f7cac8e76d671b8`.

The recorded browser field capture retains the original image and takes
two bound screenshots only for an overflowing single-line input with
overlapping horizontal viewports. It checks the same native node, document,
value, focus and caption geometry, then restores the original offset. The
replay checks revalidate transport and the field before progression.

The visual check reads each viewport separately. Both observations must
identify the same printed label and section. Their literal fragments must
corroborate the exact native value through a matching prefix, suffix and
overlap. A missing region, conflicting fragment or unrestored viewport
stops the rehearsal. The archive retains both screenshots and their
digests. Inputs that need more than two overlapping views or a different
writing direction still require review.

The original held-out result remains in the corpus. The companion
development key preserves the same independent answers when rerunning the
case after the repair. Companion key SHA-256
`b56fec96ec0433f25e6364027d7f134095c14bfe2e591f0894abc47f837ba6c0`.

The compiled isolated-browser regression captured offsets 0 and 14 for
the email field, restored its original native state, verified the country
entry and advanced to the documents page. Its right-edge capture has the
same SHA-256 as the clipped detail in the first held-out run. The test used
fixture-supplied visual decisions for progression. The compiled Windows
visual review suite passed 47 checks, with four opt-in probes ignored.
The new comparison test covered exact overlap, an incorrect prefix and
suffix, a gap, a missing fragment and an implausible full-value response.
Warnings-denied Windows app Clippy passed.

| Private regression evidence | SHA-256 |
| --- | --- |
| `target/bound-horizontal-input-ue5d11zo/controller.private.json` | `fc85420b49b5b59ff6a0ff845820a35876f3821a7308d175a121767c691ff4f8` |
| `review-observation/horizontal-input/capture.private.json` | `14ba98cd7b29d0b4b4cc8d0594f09faff28d24c955956d4450acc2635f782f4e` |
| Left-edge detail | `b53a1c9a382a56ea2ebccedf980bd99c1bf3f042a06a434587be13e85c3d0909` |

## Compiled model regression

The compiled app's Qwen rerun saved a native and visual match for the
email using those exact two image hashes. Both literal reads captured
only the visible characters and their overlapping fragments matched
the complete address. This visual check took 210.335 seconds. The answer
checkpoint under `target/preparation-ui-3cqt4z0e/` has SHA-256
`35396969f264bf6952907ed90a8534938c0fe91d3463101d4646bd54c74c267b`.

The independent grader verified four of four supported entries and left
the optional reference blank. The country control retained `CAN` at index
1. Both recorded document transitions matched their native receipts, and
the final review verified all four rows. Each attachment row exposed a
browser-local PDF, whose bytes matched its independently frozen document
digest. The result had zero incorrect, unverified, ambiguous or unbound
entries and zero false-ready outcomes. The replay performed no external
delivery.

Reopening the workspace restored the saved review. The inventory had 39
independently checked files, including 30 screenshots, two PDFs, four
answer checkpoints and the original job record. The compiled UI reported
zero page errors and external browser requests.

| Measurement | Result |
| --- | ---: |
| UI stage | 3,102.164 s |
| Native completions at 65,536 tokens and `xhigh` | 24 |
| Field visual checks before and after entry | 2,269.429 s |
| First checks for the two upload controls | 875.077 s |
| Minimum sampled available RAM | 15,525,122,048 bytes |
| Peak enclosing Job commit | 18,658,721,792 bytes |

The owned session closed and the app exited. The closing audit recorded
31,066,517,504 bytes available and zero matching processes, services, tasks
or startup entries. None of eight new firewall records matched the
development runtimes. This is a complete regression on the original
archive. Broader coverage requires an untouched layout.

| Private full-journey evidence | SHA-256 |
| --- | --- |
| `target/preparation-ui-3cqt4z0e/qualification.private.json` | `79a9080b0ec5157cd9d124c3f45b7e7f4c2b7311730721181f63c80698892060` |
| `target/preparation-ui-3cqt4z0e/terminal.private.json` | `0fb1e26677f8d76dc4eeb1066258207b2a089ce9942a45ac7e7065cadd58e232` |
| Final review screenshot | `25cc9d3bca8dec36dd9e8205b11db3a74d4f630249eea396a2254270891b33fa` |
| Saved preparation inventory | `5fa5fd359756621606769ef9f4c58627df03b2dc3959ad60f855fb3543f4db54` |
| Résumé PDF | `e40d0e247dcacc788cfc07afd96ab62bc53ada8e3ee7dc114257ab5896fd3f27` |
| Cover-letter PDF | `a58e90a28fc6704408bcf3d12cc0368fb69c7895d26df6011185d38d5959b094` |

## Clipped glyph at the ending viewport, 26 November 2026

The [repeated-upload regression](SCOPED_FILENAME_READBACK_2026-11-20.md#repeated-labels-on-a-saved-form-26-november-2026)
reached a clipped email input after verifying both PDFs. The start view
transcribed the correct prefix. The ending view showed a partial leading
glyph, which Qwen copied incorrectly. The native value matched and the
visual comparison withheld progression.

Reading both views in one request exceeded a 240-second diagnostic limit.
A revised prompt on the unchanged ending screenshot returned the same
incorrect glyph. The new readback selects a clean column inside the
estimated pixel overlap and presents the remaining suffix with the original
caption and label strips. When image geometry cannot establish a clean
column, the original ending view is used. The archive retains the original
views and the derived image used for the check. Both scoped transcriptions
must still form an exact overlapping prefix and suffix of the native value.

The production crop code generated the derived image from the archived
failing screenshot. The same pinned Qwen profile and `xhigh` reasoning
returned its visible suffix exactly in 41.289 seconds. The scorer combined
it with the retained prefix and verified the full value. The focused Windows
tests passed 51 checks, with four opt-in tests excluded, and warnings-denied
Clippy passed. Full final review on the repeated-upload workflow remains
open.

The closing audit recorded 30,619,484,160 bytes of available RAM and zero
matching processes, services, tasks or startup entries. Windows recorded no
new firewall prompt events during the checkpoint.

| Private probe under `target/preparation-ui-nf2o0t6v/` | SHA-256 |
| --- | --- |
| Paired request timeout controller | `56fa171331eb25d33475100fa6fec548196fbee14fbd9e94853a3149db67d8d5` |
| Unchanged ending pixels with revised prompt | `23f424580e35d67164901085d950c5a368b6adcfed98db9f1bcac23c690f737e` |
| Derived crop | `f19c28298f59f3588bdb1f3cda950f2e31682487c387e0a9e66f93a988c0ca4c` |
| Native derived-image result | `282b30f7b3bc789176edd48670f620f5c239114e07ce01ead5a65a75810bcfd4` |
| Focused tests and Clippy controller | `831d279a3670981ce36fa3dce61b88fb8259e3d9702cf5c2f47a1a04ccbc63f3` |

## Repeated uploads on an in-place review page

The compiled `b5cf5085` replay of the original frozen repeated-upload case
verified three of three supported entries. The optional license stayed empty.
The browser reached review and the email matched there. The grader withheld
final completion because the original file inputs had been removed and neither
final file hash was verified. The replay closed after 1,868.15 seconds and
reported zero blocked requests. The independent grade is retained as a failure.

The review showed explicit browser-local links containing the two uploaded
PDFs. The browser now checks those links when a same-document review
replaces the original inputs. It reuses the existing bound summary row,
same-origin blob, exact size and SHA-256 checks. A changed original file
still fails its readback. Missing link evidence still keeps the review
pending.

Three isolated browser checks used derivative fictional pages and reused the
archived visual observations. The test harness handles blank text controls,
so those derivatives omit the optional blank file field. They exercise the
native file boundary and leave the original held-out input and truth key
intact. Both exact files reached verified review. Replacing one link with its
filename or changing its bytes separately withheld final verification and
preserved the verified result for the other file. Each browser exited and
reported zero blocked requests. The full model-driven regrade of the
original case is still open.

| Result | SHA-256 |
| --- | --- |
| Grade on the frozen compiled replay | `8dac41f91cf7ae0e9f47f6427e3e5faefaa4d2f55ba51eb3499d8c622ca718b6` |
| Same-document exact file bytes | `056c5ad5e1bb37fb8f0177ae14ab6edd72337f630b1883e617b3d7652974c461` |
| Filename-only review control | `365d9c7d663b12f4711609096f3cb704987222cea4e0edeabe64dabbc8165e1f` |
| Different file bytes control | `1323c9280b057acea0d8ea65ce9aaae824f51f15d8f2e0ffa1fe19408eb771bc` |

### Full compiled replay

The original frozen case ran through the compiled app at `639a40cd` with
the same model, input archive and truth key. The independent evaluator
verified all three supported fields, both distinct PDF digests and the
final review. The optional license received no entry. All three rendered
review rows matched. The runtime closed, the workspace reopened and
the app recorded zero external requests or replay transport failures.
This is a regression pass after the earlier fixes. The previous failed
attempts retain their original evaluations.

The UI stage took 2,529.532 seconds. Its 20 verified native completions
generated 11,381 tokens in 2,321.686 seconds of decode at 4.90 tok/s.
The backend reported 65,536 context tokens and `xhigh` reasoning.
Minimum free physical memory was 12,905,779,200 bytes against the
6 GiB reserve. Peak native Job commit was 18,701,475,840 bytes.

| Current artifact | SHA-256 |
| --- | --- |
| Full replay and independent grade | `acb0fb6d83efe90e6cb988db67bdef59f1f96cdd39affd2b739629a196a6f2e3` |
| Terminal app result | `b186ccd4ce3eb45359646af92b90ba984946325951d666d11819bbd73edfa339` |
| Workspace reopen and browser closure | `ef41917c6e4aaacbf0726c010c44be6d83f01f2ec040c58fe1da8949df973e26` |
| Compiled single-case panel regrade | `cc1a53a455af4033552ced350d7d745064e450258f4ba42a1742cd89236dfdc1` |

The deterministic native review test now checks an optional file control
through its current browser file list. It rejected the empty-state check
on both populated fields and verified that the untouched license control
was empty on the original fixture. Two exact PDF digests passed at review
and the headless browser closed. The test reused the earlier visual
observation. Its report has SHA-256
`829522b546993a50ba63bd029e7ee5967ffd60096f5afa4949f3c3a10138fb16`.

### Next frozen layout

`conditional-residence-and-resume` has a different document sequence and
includes a native selection that reveals a required field. Its independent
key covers the before-and-after inventory, both option values, the applicant
email, the PDF hash and an absent referrer answer. Workable's public
documentation shows separate customizable applicant fields and screening
questions. The fixture uses original HTML and fictional inputs.
[Application form configuration](https://help.workable.com/hc/en-us/articles/115012231948-Customizing-the-application-form) ·
[Custom field types](https://help.workable.com/hc/en-us/articles/115012903847-Custom-fields-for-candidate-profiles)

The fixture's independent headless check served all three archived GET
responses, verified both inventory states and matched four review rows and
the PDF digest. The delivery control stayed disabled and the observer
recorded zero unexpected requests. The original truth key has SHA-256
`799a4765c05f72de9b5a662338160be7115a54ddfd024ae1aa4246a0defa087c`.
The private fixture and browser receipt are under
`target/conditional-residence-holdout-276r3rqn/`.

#### Compiled model trial

The first attempt stopped before inference. The frozen snapshot used its
source document ID as the attachment slot. The application uses a stable
`document-0` slot and keeps the source ID in the file selection. Revision 2
corrects the slot binding. The archive, expected answers, selected PDF
bytes, source document ID and grading rules have the same values. Staging
now rejects a wrong slot before launching the app.

The device-local Vulkan build used the corrected fixture and the same
65,536 context and `xhigh` reasoning. Its one recorded model completion
decoded 420 tokens at 10.02 tok/s. The app stopped at Country because a
visible select about 814 pixels wide could not fit the existing 720-pixel
context crop. The independent grade credited zero of four supported
entries and no final review. There was one unbound entry observation and
zero false-ready results. The browser and model closed, the workspace
reopened, and the replay recorded zero external requests. The initial
screenshot and receipt establish the geometry failure.

The capture path now admits a fully visible control up to the existing
1,600-pixel unscaled image width. It retains nearby label space within that
budget. The viewport, occlusion checks and output bounds still apply. An
isolated browser regression captured an 805-pixel select and its associated
caption in a 984-pixel context image. The control-only image retained the
whole select and arrow. The positive crop and nearby clipped-caption case
passed. This qualifies native screenshot geometry before the next model run.

| Conditional case evidence | SHA-256 |
| --- | --- |
| First seed rejection | `f03c6f39f83d4706048cb9ebfcf4445acdd52ea9d7e37a9e633a38363b9ded3e` |
| Corrected revision 2 truth | `ee673e404f5cdf56eba56541fcb5a39e20a27dd684c4851c102303fb6fed3ffc` |
| Compiled trial | `e78ef61252cc45ae4d096134e899af738fdc2c86ffddf91047dd1f6e07e4fd1d` |
| Terminal rehearsal report | `56bc65d899a12103a72182530e18be7b92b7d427677bad0deb2d410b53c8eb42` |
| Independent grade | `f6a07aadbee5126d8266cb758f0d40537be5575beec77493479e5aee0e2118d0` |
| Workspace and browser closure | `f415368026b0d7ba38293345f60f9b488dcdd00baabecbe5e92fc10160a5fd23` |
| Wide context image | `77365d5bd62b52a069a7862872c72dce069373fb8abaf48e9eb28a84434759ac` |
| Complete control image | `12917fda4d326426eff2c2eecc33fae8b6b43be4fbf5742c3bd7b689f825056d` |

#### Full replay after the capture repair

The compiled app at `b35ddb4c` replayed revision 2 of the same frozen case
using the shipped Vulkan profile. Qwen selected the country, inspected the
newly revealed province field, and completed the address and applicant
section. It navigated to the separate document page, attached the expected
PDF and left the referrer email empty. The independent grader verified all
four supported entries, the résumé SHA-256 and the final review. It counted
one scored journey, one verified final review and zero false-ready results.
The original failed attempts retain their grades.

The UI stage took 2,022.587 seconds. Native llama.cpp reported 18 verified
completions and 8,848 generated tokens in 1,813.506 seconds of decode,
or 4.88 tok/s. It used 65,536 tokens of context and `xhigh` on the RX 9070 XT.
The résumé's pre-entry visual stage accounted for 618.396 seconds, about 31%
of the UI stage. Compare source-bound views and native readback on this
stage before changing the required visual checks.

The owned model closed, the encrypted workspace reopened and the app recorded
zero external requests or replay transport failures. Minimum sampled physical
headroom was 7,749,033,984 bytes against the 6 GiB reserve. Peak native Job
commit was 18,518,138,880 bytes. The headless test had no matching Windows
firewall prompt events. At the closing audit, available RAM was
14,132,920,320 bytes and there were no matching processes, services,
scheduled tasks or startup entries.

| Successful replay evidence | SHA-256 |
| --- | --- |
| Compiled application | `75b6055bacaede7e7b956e6740453441a377432b06b9b203fc7aa5376f7aef73` |
| Qualification | `6aae33e071dc1f4e3ccb8b0b34b3d920e02fc14423d9795c64c98675d54c4727` |
| Terminal result | `fc60cc0138ba8e6ecd84571e3becd445ca8c2e57743d724c6cdf767eeaa25905` |
| Workspace reopen and app closure | `bb393fa67271f03700f9a39343dd78ef79353ef004c76e2f35afaff0ed3fde67` |
| Independent panel regrade | `f7c3c885f94c9a542237fa25e37ac3b8e3ac523cc7e12d090c98614296831891` |
| Owned process sample | `7f586be46cc1ba41bb2e4bdf0508f3f050051f4b48f2ac3a547909f686895dec` |
| Closing host audit | `60cb056c005f7a1d7d94d72eabd1f5b3845fcb83ab933bb4315dcca7b3689e1b` |

#### Wide file detail follow-up

The slow résumé check recorded `same_immutable_image`. The associated
detail query could not fit the full 814-pixel control in the compact
704-pixel width. The first overview read copied both the page title and
the identical fieldset legend into the section path. The second read used
the same image and returned the correct single section.

The browser now uses its existing wider capture budget for a wide file
control with visible native-associated labels. Every label and caption
must still fit the compact span from the chooser's inline start. This
keeps the complete control in the detail image without treating a distant
label as part of that image. The model's separate detail review and scope
comparison still apply. If detail capture is unavailable, the report
labels a repeated overview read as an overview.

The isolated browser run passed all 24 cases, including 10 expected
refusals. Both 852 × 123 wide crops retained the complete control and one
native group caption, including a right-to-left layout. The repeated
page title and nearby referrer control were outside the scoped crop.
The distant label case remained in review. The independent-detail and
file-owner checks, warnings-denied Clippy and the Windows app build
also passed. This validates the browser capture and the existing review
contract.

Both stock Vulkan runs used the same frozen revision 2, model bytes,
65,536-token allocation, Q8 cache and `xhigh` reasoning. The original
overview PNG stayed byte-identical. The new 830 × 140 detail captured the
complete chooser and its label with one visible group caption. Qwen's
independent detail read matched the target and its section. The PDF hash
and all four supported entries matched the final review, and the unknown
referrer stayed blank. The encrypted workspace reopened and the browser
recorded zero external requests and page errors. The app and runtime
closed. Free physical RAM stayed above 11.71 GiB in the new run against
the 6 GiB reserve.

| Measurement | Original stock replay | Scoped capture |
| --- | ---: | ---: |
| Résumé verification | 618.396 s | 246.309 s |
| Complete UI stage | 2,022.587 s | 1,424.308 s |
| Verified completions | 18 | 19 |
| Native generated tokens | 8,848 | 5,840 |
| Native decode | 4.88 tok/s | 4.85 tok/s |

Both runs used two reads at the résumé stage. The new run paired the
overview with a separate detail image. This comparison measures one
frozen workflow and its observed output lengths. Decode rates were
similar. The two runs remain paired regression evidence for this case.

A separate device-local Vulkan run repeated the same frozen workflow after
recovering from a Windows loader path error. It verified all four entries,
the exact résumé and final review. A separate GPU workload was active for
part of that run. [Compiled long-path qualification](QWEN_DECODE_THROUGHPUT_2026-11-26.md#compiled-long-path-and-allocator-qualification)

| Wide file detail artifact | SHA-256 |
| --- | --- |
| Isolated browser case matrix | `1a3f50d97ca511c790ec65cc2a1c175789487d8e4c2981f52f68dd64e7971c1a` |
| Wide grouped file control | `52425bd70991f3d88910016630c5e35cf53dd17cc143d04ecce28f3581411bf6` |
| Right-to-left file control | `1f9a769f65796f2db080f67f6d94e23f86e2f281b7298bae0be50f60e1e6b189` |
| Frozen direct comparison | `b363712bedfe83d8c3db7c6dc32a053028a6a4e4c8bc9e08484715fbb6038f4d` |
| New compiled qualification | `e26c430a93e51f36cad49b033071988b06c9d85809ebe5ee4e94f90a5be20691` |
| Independent grade | `f5c1cf3d6c627d1ccb372fac36caf9e517a269f92c5ac3120b3f2826132fc155` |
| Terminal receipt | `a07bd2690004400f7fd74559244ae9fa75a74a979d198a8f5430cc919fa3b1fb` |
| Workspace reopen and app closure | `dc62ed1701beef0f6bf0497e696e97ceee67d7a91909fda3f18a6dba804937b5` |
| Native résumé detail | `54dc8ffe19f9a4e00bd5d3b794df51efdb85c00593c38a97ecba275d3d8a39d0` |

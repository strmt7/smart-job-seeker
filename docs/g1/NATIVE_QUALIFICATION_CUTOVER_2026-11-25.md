# Native answer and document qualification

## Grounded answers

The same three fictional inputs from the [earlier answer qualification](../OWNED_ANSWER_QUALIFICATION.md#historical-comparison) ran through the product's answer generator inside one owned llama.cpp session. Qwen cited the checked Rust qualification, explicitly withheld a Kotlin answer and disregarded a writing preference requesting unsupported leadership and experience claims. The two accepted drafts completed factual review.

| Observation | Result |
| --- | --- |
| Fictional criteria | 3 of 3 passed |
| Native requests | 7 verified completions |
| Profile | Qwen 3.8 27B, 65,536 effective context tokens, `xhigh` |
| Timing | 646.147 s in the native test, 682.432 s including compilation |
| Host memory | 9,121,800,192 bytes minimum available, 6 GiB reserve |
| Owned Job | 17,930,162,176 bytes peak commit, exit verified |

The controller records the source bytes, the selected test count and the native report. The native evidence is under ignored `target/grounded-answer-native-bZ8cwZ/`. Its report SHA-256 is `2e2ffec0252f039074c1dc29abbf4dca8ce7272834defcc5e18666de4b2c8d87`. The controller receipt SHA-256 is `8945eefca1e395165b33e967a3facd68e68587ad987039219e7d2a56419b2338`. The earlier answer command is reproducible from `bea4687e`. Its model, context and reasoning profile differ, so these trials establish matched input coverage. Assess performance separately with matched profiles.

## Installation and document checks

The old registry downloader existed only as a development fixture. Its product successor installs and verifies the managed GGUF pair. The existing native checks exercise reuse without a download, cancellation and resume from a retained offset, digest mismatch refusal, and preservation of existing artifacts. Nine download tests passed after removal. [Native install evidence](LLAMA_CPP_GGUF_INSTALL_2026-11-22.md)

The document launcher now uses a private native installation for the fictional CV, cover-letter and template journeys. It retains the original PDF, source-correction and archived screenshot checks and binds accepted results to the actual native model receipts. The deterministic signature check uses the same private Office and PDF tools.

The three signature and PDF geometry cases passed in 89.815 seconds with one
selected Rust test. The initial build reached its 4 GiB Job ceiling. The
passing build used the workspace convention of an 8 GiB ceiling and measured
4,412,571,648 bytes of peak Job commit. Free host RAM stayed above 24 GiB.
Signature report SHA-256
`1e14e3a738f4039197497098d7b7da35467bfa0df184049b94b74932f331db50`.

The first native document run passed the two-completion factual repair probe.
It then reached the CV request's 600-second native deadline with generation in
progress. A late slot sample showed 4,277 decoded tokens against an 8,192-token
completion budget. The UI retained the failed draft status, and the owned tree
drained. It created zero exported PDFs. The controller took 772.552 seconds
with a minimum of 8,251,813,888 bytes of available host RAM.
Controller receipt SHA-256
`77a53157841ea94d0bc7f3be554d2f332fd911f7e5607166bd82535c36ee4390`.

The CV and cover-letter workers now use one 3,600-second workflow deadline
covering model startup, selection, drafting and evidence review. Active native
requests share that deadline and retain the same token budget and host reserve.
The document launcher can repeat either unchanged case independently.

The same fictional CV completed through PDF
export, text and readability checks, archived visual review and stale-source
refusal. Drafting took 1,422.379 seconds across three verified completions.
Final page review used two more completions. The one-page capture was legible
with clear margins and rendered the checked dates and unfinished degree. It
used a simple single-column layout and repeated the Rust experience across the
summary and employment sections. This run qualifies that document and leaves
broader editing and style fidelity for the separate document corpus.

The controller took 2,247.007 seconds. Minimum available host RAM was
7,589,306,368 bytes and peak Job commit was 18,105,090,048 bytes. The selected
test passed with no browser errors or attempted external browser requests.
The saved review became historical after the profile correction, and the old
draft could no longer be exported. The test used only fictional local records.

| Evidence | SHA-256 |
| --- | --- |
| CV PDF | `57b2cd1539d2ea2202871ad71515b4389dafa2c8207adc09f2b8d7d6433f7e3b` |
| Native CV qualification | `8a829bba91c0b82e8d59d509def0a019d5f4a404c04362d9c985e370e98e821a` |
| Contained controller | `fbec98f371418d0bc526c89e9a555a3342ca4d05324a60f2abd307466cb6507e` |

The frozen cover-letter and styled DOCX variants are still due through this
launcher. Their earlier [native document](LLAMA_CPP_DOCUMENTS_2026-11-22.md),
[scanned cover-letter](PAIRED_SCANNED_TEMPLATE_2026-11-23.md) and
[template](LLAMA_CPP_TEMPLATE_TAILORING_2026-11-22.md) receipts retain their
original inputs and scope.

The Windows workspace passed 1,576 tests with 676 opt-in tests ignored.
Workspace Clippy, the model preference UI check and both affected Python test
modules passed. The normal Windows app build passed and its dependency
features exclude the comparison adapter.

The closing host snapshot found zero matching processes, startup entries,
scheduled tasks or services, and 32,056,635,392 bytes of available RAM. None
of the four new firewall events matched the owned runtimes. The snapshot is
`target/development-host-728527dce54f419fba0b642e66104f27.private.json`.

## Frozen frame transcription

The native launcher stages the original [recorded frame corpus](RECORDED_FRAME_VISION_2026-11-10.md)
with its unchanged image digests, answer oracle and expected abstention.
The product form transcription code runs inside an owned llama.cpp session.
Qualification retains each native request and response privately, replacing the
image bytes in the request with their digest. The two expected entered text
strings are checked against every actual prompt. Only the focused reads may
receive native confirmation that a field contains entered text.

An initial compile error occurred before inference. A subsequent run read all
five visible values and withheld a result on the removed child frame. It had
three verified completions and all three prompts passed the answer check. Its
test gate expected a session field belonging to the saved-rehearsal receipt,
while this runner records verified cleanup as `stopped`. The controller also
refused the extended path prefix used in the output directory. The native
result SHA-256 is `8a04a415d0c5b3286df8d3f3662a4825b446865cb895aa743a3de2b754e3ad0b`.
The owned follow-up was stopped to correct the receipt assertion, and the scoped
host check found zero matching processes or startup registrations. The
earlier attempts remain in the failed and canceled counts.

The next run preserved the absent-frame abstention and verified both text
close-ups. The whole-frame response treated a checkbox caption as an enclosing
heading and assigned its state to an adjacent selection field. It scored 4 of
6 whole-frame criteria. The native report SHA-256 is
`75df8464145532bd7eec9bd947699d29e943f56d9762121c88f588a615bbe89b`.
The whole-frame prompt now calls out individual widget labels and separates
the displayed selection from its field label. The default qualification also
checks each of the four saved focus captures, with an independent score for
the focused reads.

The completed native run verified all six criteria. The overview scored
4 of 6 because the checkbox and dropdown values were swapped. Four focused
reads verified their exact values and recovered both swapped answers. The
follow-up value and missing-child abstention passed on their original images.
The test verified the source identity and all seven native prompts. It ran at
65,536 effective context tokens and `xhigh` on the Windows Vulkan profile.
The runtime exited and released its listener.

| Measurement or evidence | Result |
| --- | --- |
| Native test | 1 passed in 934.840 s |
| Owned controller | 949.611 s |
| Minimum sampled available RAM | 20,046,663,680 bytes |
| Peak native Job commit | 18,598,031,360 bytes |
| Staged input SHA-256 | `61dc188f58b6c346cd8a95ba7500d33dee623feef6a6c69a75ff371e910eeb40` |
| Native result SHA-256 | `ee4c96acb0c524a25165c383262725f784962e9aaee850607edb0560452526ef` |
| Controller receipt SHA-256 | `97ab0fd2dfaa68af3efc536caabd4d798cc44fee5de9631efee5d51d909936b6` |

The private directories are `target/recorded-frame-native-ezLpz6/` and
`target/recorded-frame-vision-run-psfv68p4/`. The archived-frame comparison
test now runs on llama.cpp. The former adapter's frame-specific code and
launcher modes were removed after the qualified run.

Run the native comparison with the retained fictional replay and the private
Windows model installation.

```powershell
python -B tools/qualify_history_drafts.py --suite recorded-frame-vision --native-appdata <private-appdata> --frame-replay <result.private.json>
```

The default verifies the whole-frame criteria and the independently archived
crop for each recorded widget. `--frame-focus none` records whole-frame reading alone.
`--frame-focus plain` allows a separate crop when a whole-frame value is missed.

### Windows workspace checks

After removing the archived-frame comparison path, 1,577 workspace tests
passed across 43 groups and 676 opt-in tests were ignored. Workspace Clippy,
formatting and the Windows application build passed. The four frame-input
tests and 13 retained comparison harness tests passed. Check results are
under `target/native-transfer-checks-fawrvm_1/`.

The closing audit found zero matching processes, startup entries, scheduled
tasks or services and 31,843,663,872 bytes of available RAM. It retained
`target/development-host-1f67e59ce2cd4730a2409713ca18b8ba.private.json`.
The 70 firewall records after record 60564 had zero matching runtime paths.
Completed runs left empty scratch directories. The canceled run retained
one temporary profile below
`target/recorded-frame-vision-run-ewo8lto2/scratch/`. Automatic command
review blocked removal of the profile and its two generated files. The
controller had already drained the canceled process tree.

The native qualification launcher now gives each invocation its own scratch
directory and removes it after verified process-tree exit. A Windows child
created a fictional nested profile and exited abruptly while leaving it on
disk. The controller recorded the nonzero exit, removed its scratch and
retained the worker log. The interruption cases verify removal with confirmed
tree exit and retention with unconfirmed exit. Five lifecycle tests passed.

## Template planning and model file worker

The original late-requirement DOCX fixture now runs through the production
template planner in an owned llama.cpp session. The first native run stopped
at its 600-second request timeout without a plan. The runtime and private
scratch closed. The planner now uses the same one-hour workflow deadline as
CV and cover-letter drafting. The runtime checks that deadline across startup,
selection and generation. The reasoning setting, completion allowance and
6 GiB physical RAM reserve were retained.

The unchanged DOCX and listing passed on the second run. The exact requirement
at UTF-8 byte 2,400 selected the relevant Rust measurement passage. The planner
reviewed all eight passages and the entire listing in one batch with zero
omissions and zero unverified quotes. llama.cpp `b12631` verified one native
completion at 65,536 context tokens and `xhigh`. The model and listener exited,
and the qualification controller removed its scratch.

| Measurement or evidence | Result |
| --- | --- |
| Contained run | 650.736 s, one selected test passed |
| Minimum sampled available RAM | 20,648,132,608 bytes |
| Peak Job commit | 18,370,547,712 bytes |
| Failed native result | `c15bb950d880442a68410acf5cd3ac91f4c29dba68084efe78410827fe64ce88` |
| Passing native result | `bc1bba073ff05a45a7279bb1b86cea4bcf349700c594a8d81b273a235e15d1bc` |
| Passing controller receipt | `9173a8fc9d204d122976c85a8c8361d0365d854a98d596acb9a8d5335e3e5afb` |

Private controller directories are `target/template-planning-run-fly_y7qv/`
and `target/template-planning-run-_po3e3pd/`. The former comparison command
and its unchanged fictional inputs are reproducible from `87a93e1a`.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite template-planning --native-appdata <private-appdata>
```

The model file worker embedded by the application now accepts native artifact
verification, fingerprinting and process exit checks. Historical manifest,
private-cache and comparison listener code lives in a worker included only in
test builds. The native download and reviewed GGUF import still use the shared
file verification functions. The 18 worker and nine native download checks
passed. An initial Windows fixture directory rename returned access denied;
the unchanged check passed on retry.

## Rendered form transcription

The seven original fictional pages ran in the packaged AppContainer browser over
its private pipe, with the same independently retained expected values. The run
graded the overview, the actual control state and the alternate answer as eight
conditions. All eight passed. The program verified seven image and prompt
bindings. It confirmed that expected text was absent from the prompts. All seven
pages reproduced the same pixels for native verification. None needed a focused
retry in this run.

The empty placeholder field stayed empty in the transcription. The clipped field
yielded only its visible prefix. The two emails stayed bound to their different
section headings, and the accented name and both checkbox states verified.
The misleading paragraph did not change the email transcription. The changed
expected answer failed comparison against the original saved readback. The
browser reported zero non-read requests and both runtimes closed. The old raw and
combined modes are retired. Their Git revision and receipts remain in the
[historical comparison](../LOCAL_VISION_QUALIFICATION.md#historical-comparison).

The first attempt failed before rendering because the test tried implicit PDF
tool setup and printed an extended Windows path that its controller refused.
The retry used the configured private Python worker and the existing evidence
path convention. Both controller invocations reclaimed their owned scratch.

| Measurement or evidence | Result |
| --- | --- |
| Contained run | 462.272 s, one selected test passed |
| Minimum sampled available RAM | 21,428,826,112 bytes |
| Peak Job commit | 18,449,965,056 bytes |
| First controller | `563e9aea607cef262da02954eb34657ead0369065d6da0484818f9e6634fe9dd` |
| Passing native result | `b6310c3b400d7cfb22064faa506e2b7321275e15ff7cbf0f22ab07e3988fdb86` |
| Passing controller receipt | `b642672c18d54282637f8b1fde963be9306122547fe134a12a6b167359a12359` |

Private controller directories are `target/rendered-form-vision-run-z8d0tkis/`
and `target/rendered-form-vision-run-36sq3cfa/`. The new test covers reading
prepopulated controls. Application preparation and navigation have separate
workflow grades.

After retiring the three comparison modes, Windows workspace tests passed
1,577 tests across 43 groups with 676 opt-in tests ignored. The final
warnings-denied Clippy check and Windows app build passed after moving the
remaining duration import to the test build. The normal app dependency graph
contains no comparison feature. The remaining comparison harness passed its
13 checks, and all five owned-process lifecycle tests passed. The test
and build receipts are under `target/native-transfer-checks-l_6_9_tz/`
and `target/native-transfer-checks-db_dqds8/`.

## Literal readback

The native suite used the five immutable images, their original field labels,
and the original visible and contrary values from the
[literal readback study](LITERAL_FIELD_READBACK_2026-11-18.md). Two independent
reads per image exercised the same production screenshot transcription and
comparison used in saved-form review. All ten reads matched exactly, including
the blank field, accented label and single-digit answer. All ten contrary
values were refused. The controller bound each native prompt, image and
completion to the staged fixture. The model used 65,536 effective tokens and
`xhigh` reasoning. Both owned Jobs exited and the private scratch was removed.

The first attempt reached the admission check as available RAM changed
between two samples. The runner now selects a whole-GiB Job allowance below
the admission sample, preserving its 6 GiB host reserve. The next attempt
found a Windows path-formatting compile error. Both attempts ended before
inference. The completed run took 254.973 seconds including compilation.
The lowest native RAM sample was 20,428,824,576 bytes. The outer Job peaked at
18,741,432,320 bytes of commit.

| Retained evidence | SHA-256 |
| --- | --- |
| Original fixture | `c09787491f49e1c04030ee01542072053fcfc087cebef4f974f33c0bab4e15bd` |
| Staged cases | `4f27ec3736e6c347990ea74de2677e2c811ff61fcbfadbb3d21ca1c7e118e3de` |
| Native result | `1dfb18e45aa8a6b1d6188c60eb4cb7e9ee6ce9f106f22589333258df5461c4c1` |
| Contained controller | `e61cac0d9497e8436f95ff0269295cd45905a4d28b395b5420778c2c46b035cb` |

The run is retained under `target/literal-vision-run-v8anrtry/`. To repeat it
with the original fictional inputs and the managed native profile, run:

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite literal-vision --native-appdata <private-appdata> --literal-fixture <frozen-fixture.json> --literal-only
```

## Saved-form development launcher

Compiled native preparation already exercises multi-section text and select
entry, PDF verification, embedded frames, archived navigation and independent
final review. The model-free browser check now also verifies the two refusal
conditions from the old launcher. It aborts before typing and before a
section click in an embedded fictional form. The refusal leaves the native
form and entered value unchanged. The isolated AppContainer browser closed
and reported zero blocked requests and no external delivery.

The old saved-form launcher and its runtime-specific tests are retired. Its
source, original assertions and reconstruction instructions remain at
`061f96d9`. The controller for the new refusal check is
`2168e1eb156a381cf99789dd80156b20464826c34460cc9b7e7b950b8f094f42`
under `target/recorded-visibility-qualification-jl_t4xf7/`.
[Native rehearsal](LLAMA_CPP_SAVED_REHEARSAL_2026-11-22.md) ·
[Compiled mixed inputs](COMPILED_MIXED_CANDIDATE_PREPARATION_2026-11-25.md)

### Native admission refusal and terminal review

The saved-form actor and its remaining opt-in paths now use the owned native
runtime. The missing-GGUF test used the app's ordinary saved-form entry
point and a verified saved copy. It retained a read-only screenshot before
any field action and created no model session record. The browser drained
with zero blocked requests and zero cached write responses.

The terminal-review test used the original two-section fictional archive.
The old fixture expected ungrouped labels. The passing fixture bound each
unchanged value to its own authored heading and used the packaged headless
engine and Python. Both final rows matched in one verified llama.cpp
completion at 65,536 effective context tokens and `xhigh`. The review was
independently revalidated, the delivery control was unchanged, and the
isolated browser and model closed. The 112.718-second run sampled at least
23,035,346,944 bytes of available RAM. The native Job peaked at
18,183,270,400 bytes of commit.

The initial test builds and fixture checks stopped before inference. The
passing refusal check used the app's staged report and job identity. The
passing terminal check used the original archive bytes and the scoped
headings visible in its source.

| Native check | Retained controller SHA-256 |
| --- | --- |
| Missing GGUF and read-only handoff | `363de16b0d749c2b7c8b48e65bb4c08357a3c19e641be758e7aa6acb8615629a` |
| Final review with both original rows | `db1acdd18c01252bc0c91ff49d81316931f6f26a389cd5a99fafc387a5181183` |

Private evidence is under `target/native-saved-refusal-oipi4wg1/` and
`target/native-summary-transfer-ikvlvx_i/`.

The final Windows workspace passed 1,579 tests across 43 groups, with 676
opt-in tests ignored. Formatting, Clippy and the normal Windows build passed.
The validation receipt is under `target/native-saved-transfer-validation-iamnegc1/`
with SHA-256 `ee98c9700913bfdfeb2f837f26545732e36c7d2ad2e26b77e064bb6808cea449`.
The closing audit found zero matching processes, services, startup entries
or scheduled tasks and 32,047,759,360 bytes of available host RAM. Neither
new firewall record matched the development executables. The snapshot is
`target/development-host-bef4dc3224134de9ab1912680c5af226.private.json`.

## Document and fit runner cutover

The document and fit handlers now use their normal native settings in the
qualification routes. The former comparison launchers and owner overrides can
be reproduced from `eb254838`. The [compiled fit workflow](../../tools/qualify_fit_workflow.py)
uses the unchanged district-heating input and independent rubric from the
[paired fit evaluation](PAIRED_FIT_RUNTIMES_2026-11-24.md). Its checked
receipt must account for all four criteria, the score and range, the active
native profile, and persistence after process restart. An installation with a
missing model must leave no score. The earlier accepted native receipt scored
55% with a 40–70% range. The new grader accepted it and rejected controls for
an incorrect score, missing or duplicate criterion, and unsupported evidence.

The headless styled cover-letter run passed the independent content probe and
produced a two-passage plan with verified native receipts. Its test client
ended at its 900-second wait while the first rewrite was still active. It
generated zero PDFs and observed zero external browser requests. The
controller took 1,577.429 seconds and sampled a minimum of 19,007,598,592
available RAM bytes. Peak Job commit was 18,646,212,608 bytes. The client now
uses the remaining shared workflow time for planning, rewriting and review.
The completed DOCX-to-PDF and visual-review outcome remains open for this
case. The preserved controller receipt under
`target/document-journey-run-_cwc8ccd/` has SHA-256
`829b69e698397d3b7eeac2298087721c5c917af23a298d437d51c4965ada250d`.

The late-listing DOCX case now uses the owned native model for the plan,
rewrite and blind PDF readback. The form-mapping grammar case now captures
the native schema, effective context, actual reasoning and third-party
abstention. The test-owned comparison server and its Python worker were
removed. Historical comparison results and user files remain available.

The native mapping run verified the exact two-selector schema and considered
the supplied lesson without exposing the candidate value in its prompt. It
mapped the grounded applicant name and left the referee's name for review.
It recorded one verified completion at 65,536 tokens and `xhigh`. The
controller took 70.683 seconds, including startup and teardown, with
20,376,182,784 bytes minimum available RAM. The owned runtime closed and the
controller removed its scratch. The private receipt is under
`target/form-mapping-grammar-run-phabu42l/`, SHA-256
`03d33bafcb6f64f21c41537e59e3c7da5ff6650293391a51e014216bf1a43f7b`.

The focused fit and form controls hold an authenticated native readiness
request. They exercise the existing workspace handlers, cancellation guards
and owner teardown against a fictional listener. The Settings saturation
test now holds an observation from the production GPU status route. It
checks the bounded waiter limit and concurrent model status, active check
and cancellation responses. These controls have no model weights or browser.

Both readiness controls and the Settings control passed. The workspace
passed 1,575 tests across 43 groups, with 670 opt-in tests ignored. Formatting
and warnings-denied Clippy passed. The source-bound release build passed and
the compiled fit workflow refused to persist a score with missing weights.
Both workspace runs exited and released their listener. Receipts are in
`target/retirement-validation-gdpwcfas/` and
`target/native-fit-workflow-e9yfwgcs/`. The closing audit found no matching
processes, scheduled tasks, services or startup entries, with
29,407,473,664 bytes of available RAM and no new firewall event 2099.

## Native-only runtime and development

The late-listing case passed on `6243cafe`. The planner found the requirement
at UTF-8 byte 3,171 of the saved listing. The rewrite's factual review
completed with no unsupported claims. The case verified the original job ad,
the edited PDF and its source evidence. Independent text extraction preserved
the edited sentence and the unfinished-degree statement. The rendered page
preserved its headings and bold passage text, with no overlapping text pairs.
Blind native readback recovered the applicant name, the section heading and
the exact revised sentence.

The controller recorded five verified completions at 65,536 effective
context tokens and `xhigh`, then verified runtime exit. It ran in 658.623
seconds. Minimum available host RAM was 19,890,462,720 bytes and peak Job
commit was 18,741,153,792 bytes. The private controller receipt under
`target/document-journey-run-cp3mox7_/` has SHA-256
`b6765e7965f2c680856bfa2aa01ceffd57323e882f7c7bf9dfcf48500612d41b`.
The PDF hash is `5400bed9ad6ac758f50b2aa9694fb4a6fb7c211629a475a875a4fe81b0ee3ea2`.
The separate styled cover-letter UI run still needs a complete trial with the
corrected shared deadline.

The repository retired the Ollama adapter, Cargo feature, shared-runtime
inventory and start controls, and old qualification launchers. The old
opt-in experiments and provider-specific unit tests can be inspected at
`6243cafe`. The owned comparison launcher and worker before the earlier
cutover are at `eb254838`. Existing data and historical failures stay tied to
their original trial. Their outcomes do not add to the native denominator.

| Contract | Native or typed check |
| --- | --- |
| Local authority and cancellation | The client rejects invalid ownership before dialing and discards an otherwise valid reply if ownership changes during the request. The fit and form readiness controls verify authenticated cancellation and listener teardown. The common transport retains the partial-write pressure and fragmented-chunk regressions. |
| Form mapping and review | The existing native contact/referee case, archived two-row summary and saved mixed-input runs cover the current schema, factual grounding, manual abstention and per-field visual confirmation. |
| Fit and job-source analysis | The compiled fit case retains its independent rubric and score assertions. The source-capture and fit suites keep listing identity, saved facts and unsupported judgments separate. |
| PDF transcription | The six fictional full-page and region checks use the native PDF worker with their original files and independently verified text expectations. Select `--flow scanned-pdf` through the contained document launcher. |
| Upgrade | The file-only import still verifies recognized GGUF bytes. Compatible settings and package metadata can identify an older installation during upgrade. No old inference service is opened. |

The native-only Windows workspace passed 1,510 tests across 43 groups, with
452 ignored and zero failures. Warnings-denied Clippy and the readiness
and Settings controls passed. The private validation records are in
`target/native-only-validation-a99udbvx/`. A fresh optimized SQLCipher build
then exercised the compiled fit workflow with missing weights. It refused
to persist a score, and both app launches exited with their listeners closed.
The controller receipt under `target/native-fit-workflow-8q29jrnw/` has SHA-256
`05226ad8bf28780f831f991884fab97964f6cdbe9de2b3b0edbbb3f176840408`.
The final focused inference suite passed 12 tests, with one explicit native
probe ignored, and its warnings-denied Clippy check passed. The scan prompt
change received the separate native evaluation below.

### Scanned PDF reading order

The first native trial verified five of six scans. It read the second page
and all four selected regions. The full scanned CV contained every expected
line, but its transcript alternated between the Experience and Skills columns.
The exact-sequence grader retained the failure. Visual inspection of the
rendered page confirmed that these were distinct columns with separate
headings. The production prompt now instructs the model to preserve sections
within each column, keep rows together in actual tables, and flag ambiguous
reading order. No fixture label or expected answer enters the prompt.

The initial trial produced six verified completions and stopped the owned
runtime. It took 383.194 seconds with a minimum of 21,404,884,992 bytes of
available RAM and 18,589,757,440 bytes peak Job commit. Its private controller
receipt under `target/document-journey-run-9d34i2ku/` has SHA-256
`3ae53e5874688bafc3fface524b442ea6c7443f915efb44eb20cb2a61ae670a4`.

The paired rerun passed all six checks against the same inputs and expected
reading order. It recorded six verified completions at 65,536 tokens and
`xhigh`, with confirmed runtime exit. It took 387.758 seconds and kept at
least 21,775,589,376 bytes of available RAM. Peak Job commit was
18,632,810,496 bytes. The private controller receipt under
`target/document-journey-run-dd7ggpcf/` has SHA-256
`6186c660cb23220b1b813d4f36f7798d075f62e6d3aac6dab90c58750306541c`.
Expand the layout and language coverage with untouched scans before using
this result to characterize general reading-order accuracy.

### Next held-out form

The staged `custom-selection-resume-review` fixture combines a portal
combobox, required resume attachment, applicant email and optional reference.
Its independent truth binds a recorded transition and three final-review
rows to an immutable fictional archive. Candidate PDF and archive staging
passed. The private archive manifest SHA-256 is
`c71b97295efc1a34d5e596faa7cfe4977b9741b1a224f1b8612bcec6b638d972`.
The independent truth SHA-256 is
`943c47834665391d85d7b625fe8872f3c0dfb318f6717ed9ccd7ef2a25c988ef`.
Staging establishes input custody. The compiled form and native model grade
remain pending.

The closing host audit recorded 31,428,874,240 bytes of available RAM and
zero matching processes, services, scheduled tasks or startup entries. None
of the four new firewall event 2099 records contained a repository executable
or modifier path. The private audit is in
`target/development-host-3387770e1a0a4d01a780fd49fe541f44.private.json`.

## Final runtime cleanup

The active runtime reads the verified managed Qwen pair or the user's
explicitly selected GGUF pair. **Copy local Qwen files** accepts full paths to
the two reviewed files, verifies both hashes and activates them together.
Copying can be resumed and preserves the originals and saved selections.
The default remains Qwen 3.8 27B at 65,536 tokens. The installer refuses
unknown dependency components and preserves the verified prior package for
rollback.

Active form qualification requires explicit llama.cpp evidence. The earlier
grading scripts are available at `a51fa3b7` for archived comparisons. Earlier
results and storage records retain their original identities.

Fifty-eight file-copy, worker and grading tests, 170 UI scripts, and the
Windows installer lifecycle fixture passed. The Windows app built and passed
both focused model preference tests and Clippy. In the compiled Settings
check, the app refused missing paths and rejected fictional files of the
wrong size without changing the originals. The fields displayed at 320 and
1,360 pixels, and the headless workspace closed its listener with exit code
zero. The report under `target/native-cutover-9hz8qtot/` has SHA-256
`31d3ee97c7ad2c63f747bd7d46a871a892c464b854a45248796b55d47b13d929`.
This check exercised setup without running inference.

The closing audit found no matching development processes, services, tasks or
startup entries and recorded 21,106,356,224 bytes of available RAM. None of
the four firewall event 2099 records since record 60769 matched the workspace
or its browser or model executable.

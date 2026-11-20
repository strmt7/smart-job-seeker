# Repeated item pages in a saved application

Some repeated forms use a separate list between item pages. After entering
one item, the applicant sees the saved entries and can open the next blank
form. The list can contain no editable fields even though the application
still needs an answer. The fictional employment fixture uses this structure.
[DWP repeated item flow](https://design-system.dwp.gov.uk/patterns/add-another-thing/how-it-works)

## Browser and model behavior

The planner can propose opening a list from an editable section. The browser
admits that state after a matching archived navigation response, a fresh
document binding and a check for eligible onward controls. It preserves the
verified answers from the earlier page. The list itself supplies no values to
fill.

The next planner decision uses the bound list image and exact native control
inventory. It looks for an explicit need for another item and a control that
opens a new blank item. The existing focused button check and browser
revalidation still run before the action. A stale list binding, an ambiguous
control or a return to an already visited archived URL stops the rehearsal for
review. The independent final review checks entries from both form pages.

## Matched native replay

The archive SHA-256 is
`a83e2699a8745dd8f764a2acd6509c7fea975958b3a88573ba4c932d4b675bf1`.
The candidate snapshot SHA-256 is
`957b3449539ab796bb5cb67df4ed4f932ad6276129ca2af93510cc6730990603`.
The independent oracle SHA-256 is
`d6a8f4be2d42557f281664656460e98ce0f04950a8873efc3de9b7c4c438263d`.

On the same archive, the standard continue intent stopped at the list with
`no_editable_fields`. The scripted list and item intents reached final review
with all four answers in the correct role groups. The browser refused the
remove button, an ordinary document observation used as a list binding and
the original list binding after leaving the list. The final send control
remained untouched. Both rehearsals closed with zero blocked requests,
archived non-read replies or unmanaged child sessions. The replay reports
record no external delivery.

## Local model result

The owned Qwen 3.8 27B run verified both first-role answers, opened the
intermediate list and chose **Add earlier employment** from the bound page
image. The browser reached the second form through a second verified archive
transition. All 11 image requests used `xhigh` with 16,384 context tokens,
returned separate thinking and completed normally.

The model then classified both questions under the completed-role heading
as current employment. No checked current role existed, so the app left
both fields empty and stopped at `required_fields_unverified`. The
independent result was 2 of 4 verified answers, zero critical entries,
and no final review.

An unavailable initial role now gets a bounded second interpretation of
the same question and headings. The app still resolves the record from
checked entries and independently audits the proposed answer. The regression
reproduces the wrong initial classification and checks that a rejected
answer remains in review.

The owned run took 916.458 seconds and reported 13,770,308,974 GPU bytes and
zero CPU offload. The sampled available RAM minimum was 15,318,777,856 bytes.
The model exited and its private listener closed. The native results are
under `target/repeated-item-aecf707b/` and the model run is under
`target/private-rehearsal-qualification-liwsf9s4/`. Its report SHA-256 is
`d3416cde651c7cdc6236bf7922f82f6b4a129e839f6000b55a3aeaf03cc409c3`.

The Windows workspace passed 1,502 tests with 645 opt-in cases excluded.
Warnings-denied Clippy, the Windows debug build, formatting, 39 grader tests
and both affected interface checks passed. The closing host snapshot found
34,607,529,984 free RAM bytes and zero matching processes, resident models,
isolated profile mappings or background registrations. Zero of 12 new
firewall records matched a browser or model prompt.

## Repeat with the role recheck

The `2f7041d2` candidate repeated the same archive, checked candidate
snapshot and oracle with the same 1,200-second rehearsal limit. It verified
both first-role answers and navigated through the list to the earlier-role
form. The second role planner reported that the rehearsal time budget was
reached. The run stopped there with 2 of 4 verified answers, zero critical
entries and no final review. This repeat leaves role recovery unresolved
under the original workload and deadline.

All 11 recorded image requests used `xhigh`, 16,384 context tokens and
separate thinking, with natural completion. Two initial-field detail
requests took 135.5 and 102.9 seconds in this run. These observations
include different outputs from the earlier run, so they cannot isolate
the effect of a single prompt change. The outer run took 1,228.903 seconds.
The minimum sampled available RAM was 13,857,619,968 bytes. The managed model
exited. The replay recorded zero blocked requests, non-read archived
replies, unmanaged child sessions or unreplayed transports.

The repeat is development evidence because the first failure informed the
repair. Retain both results. Use a longer admitted deadline for a matched
follow-up and measure role selection, verified final answers and cleanup
under the same source and oracle. The repeat is retained under
`target/private-rehearsal-qualification-pgd2fnmr/` with receipt SHA-256
`5e665120e4db4ad30a84fe1df4e4d211bc5fa0b89cdb43a17afb409918d67ce4`.

A follow-up input under `target/form-panel-2f7041d2/` changes only the
runtime budget to 2,400 seconds, within the app's current 2,700-second
preview allowance. Its SHA-256 is
`e034106f695129750f954c4df459a5b657bb57edac7cd9d599a50c12f9c007b3`.

## Verified final review with the longer deadline

The `a8d9569f` candidate reused the same archive and oracle with the
2,400-second deadline. Its earlier-role plan rejected two wrong-period
proposals before retaining supported employer and title values. It reached
the final review with all four exact answers in the right role groups.
There were no extra rows, critical entries or false-ready states.

The outer run took 1,525.756 seconds with 12,284,518,400 bytes minimum
sampled available RAM. All 21 image requests used `xhigh` and the
16,384-token profile, returned separate thinking and reached natural
completion. The runtime reported 13,770,308,974 GPU bytes and zero CPU
offload. The model exited. The saved browser reported zero blocked
requests, non-read replies, unmanaged child sessions or unreplayed
transports.

The report SHA-256 is
`da975b66e20a86776f429d511d2d1cb6d121ab5330d37d50e388bd24f3f806fd` under
`target/private-rehearsal-qualification-gfpbioyp/`. It is one matched
development case. The earlier role and deadline failures remain in the
record.

# Career review when employment rows change

The original workspace reproduced two failures. A repeated section changed
while advice was pending and the old suggestions remained selectable. A
replacement editor with the same selector and blank value could also receive
the previous editor's answer during the final check.

The panel now checks the captured form, input objects and their attachment
to the document before displaying or copying suggestions. A changed review
retires its choices and asks for inspection again. Repeated captions use
the same section numbering in the picker and proposal list.

## Evidence

All 445 workspace UI tests passed. The [isolated browser procedure](../LOCAL_VISION_QUALIFICATION.md#mixed-employment-rows)
ran at 1440 × 844 and 390 × 844. In each viewport it replaced the first
employer input with an identical clone while the original request was
pending and during revalidation of a selected pair. Both original and
replacement stayed empty, the second manual edit survived and the stale
choices retired in all four cases.

Three earlier attempts exceeded the browser session budget during page
setup, including one after an initial successful run. The final harness
explicitly navigated to a blank document before installing the controls,
reused the page and reset the fixture for each phase. Three consecutive
runs then passed all four cases. The precise cause of the earlier stalls
remains unconfirmed. The narrow selection screenshot had SHA-256
`5ca14b2ee57090b482ec2a27c450b0530cef3e54b0864cce76179e7d644c475d`
in each run. Each recorded an AppContainer with zero capabilities, no
loopback exemption and completed cleanup.

## Reinspection notes

The extended synthetic replay on 18 December passed all four cases at the
same two widths. After the editor replacement, only the second section ID
changed in the next schema. The summary identified field 2 even though both
captions were identical. The prior edit appeared under the earlier section
and both new inputs were empty. Neither viewport overflowed. The private
result had SHA-256
`dd134b365b3d5dd4d6afb1137d08ffe6eee1f10093641a355cc056634c53c714`.

The workspace keeps typed, non-sensitive text and date edits for one explicit
reinspection of the same job and origin. The notes do not accompany the
server request. The new review requires fresh selections when notes appear.
Suggestions, checkboxes, files and previous approvals are outside this feature.
The notes are temporary and do not survive a reload.

The synthetic replay exercises the production comparison and notes functions
with a simulated next schema. The separate
[native inference results](LIVE_CAREER_REDRAW_2026-12-18.md#reinspection-after-a-live-replacement)
cover the navigation task and archive after replacement during generation.

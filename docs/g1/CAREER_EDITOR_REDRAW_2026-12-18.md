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

These are repeated checks of two controlled changes using synthetic replies.
They do not measure Qwen accuracy or replacement of an employer's native
form during inference. Those scenarios remain open.

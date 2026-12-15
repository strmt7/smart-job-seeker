# Visual review after a section changes

The [Windows rehearsal](../LOCAL_VISION_QUALIFICATION.md#section-changes-with-identical-pixels)
uses the two [repeated contact layouts](STRATA_REPEATED_CONTACTS_2026-12-15.md).
Both are development inputs. This test asks whether the workspace will
accept a correct reading of a field after it belongs to a different person.
It does not estimate accuracy on unfamiliar sites.

## What changed

The existing focus operation checks the current form before scrolling.
The visual status operation previously checked URL, dimensions, image
and native input values. All four can stay the same when the site
changes the accessible association between a heading and its fields.

The workspace now checks the schema and origin before starting a review
of filled fields and when collecting a result. A missing inspection or
changed form invalidates positive native comparisons. The raw reading
remains in the attempt. The page signature, form identity, overall
freshness and any fallback screenshot are recorded separately. The
workspace stops processing further images on a changed or unavailable
form and asks for manual inspection.

The test driver exchanges the two heading references after capture.
It makes no further fill, focus or review start request. It checks every
applicant value and blank contact value after the UI settles. A separate
process opens the encrypted job store to check the pending inspection,
saved job state and reason for review. The archive check verifies each
image and the two versions of the comparison against the live replies.

## Investigation

1. The first run ended after a capture. The workspace teardown timed
   out and the browser close could not be confirmed. The host audit
   found no surviving process. Rehearsal recovery reported zero recovered
   and zero retained profiles. The original driver error was lost. Report
   SHA-256 `6da03f14e3b372bcf8dd8009fe01dfb0c0476490e7a89fad4bf6575f92fb2755`.
2. The added preflight stopped before inference because the viewport
   screenshots differed. The browser closed. The test now compares
   captures with the same explicit page bounds used for full-page review
   and retains both PNGs. The driver reports its own error independently
   of teardown and signals the workspace on early termination.
3. Qwen transcribed both original values. The native handler recorded a
   changed form, zero verified answers and two unconfirmed answers. The
   test driver then waited for the usual completion text instead of the
   stop notice. The archived bytes passed a separate read after exit.
   The rendered test failed. Report SHA-256
   `12f630630e6b9269b870b698beda9efac8a42aee9fbe6bbc9e8f26ef2bb03b91`.

## Full image

The corrected rendered test used Qwen4 with Strata on HIP, 32,768
context tokens, xhigh reasoning and the CPU projector. After one
reviewed fill on `contact-sections`, the before and after images
were identical at 26,628 bytes each. The two applicant values matched
the 988-token image transcription. Neither was accepted as current.
The workspace displayed the form-change warning and made no follow-up
request. A new process verified the manual reason on the shortlisted
job. The attempt archive reopened with zero verified fields on the
changed receipt. The professional reference fields remained blank.

The native run took 112.853 seconds. Peak Job commit was 5.04 GiB
and minimum sampled available RAM was 21.74 GiB. The browser reported
zero non-read requests and closed normally. Native report SHA-256
`08255913cb930b39591ca8b09232ec1bb4036ece33926388ce7b8b1793410bd6`.

## Automatic close-up

On `contact-regions` the 988-token image again yielded “Candiate”.
Both applicant readings were unresolved. The UI scheduled an email
close-up. The section change occurred after that capture. The before
and after page images were identical at 25,410 bytes. Qwen matched
the original value in the 405-token detail. The ordinary crop could
no longer establish its heading, so the archive retained a separate
viewport image. It matched the independent after image. The receipt
recorded one unconfirmed value and zero verified values.

The UI displayed the warning, stopped the sequence and made no second
close-up request. The two applicant values were unchanged and the two
emergency contact fields remained empty. The form browser closed with
zero observed non-read requests. Both the archive and the pending
review reason passed the separate recovery checks. Native time was
169.455 seconds. Peak Job commit was 5.04 GiB and minimum available
RAM was 20.51 GiB. Native report SHA-256
`a7515100f798df7061dc0cc6918d70c2d556ef0023bba4704fcda0d0248e4715`.

Across five launches for the changed layouts, three stopped during
development and two passed. Both successful runs used the corrected
driver. Their screenshots still showed the earlier entry count as
“Verified 2 fields” underneath the warnings. The UI now explicitly
dates those counts to entry and uses the existing live countdown.

## Unchanged control

A separate run of `contact-regions` kept both sections unchanged. The
fixture and browser inventories, full image hash and first detail hash
matched the section-change run. Both focused readings matched the native
values. The UI showed two matches and described the earlier fill at
entry. The browser recorded zero non-read requests and closed normally.
All three archived images and readings passed the checks after exit.
The fresh process found the outstanding inspection and no form-change
reason. Native time was 209.692 seconds. Peak Job commit was 5.04 GiB
and minimum sampled available RAM was 20.45 GiB. Native report SHA-256
`07f105cd23c845ab96fb4f9a72d0fc19ec0f438f8c011dc2a28f9cc7ea9da1fe`.

These are observations at specific times. The checks cannot establish
continuous stability between reads or detect every replacement with the
same schema. Both fixtures start at a prepared preview. There is no
delivery operation or live employer interaction in this exercise.

# Jobicy remote location evidence

2 December 2026 · R07

Jobicy documents `jobGeo` as the places where a remote job can be done. Its
search filter distinguishes `Anywhere`, named countries and named regions.
The saved-job view can now resolve a location criterion when the retained feed
record names a requested location. It checks the stored source observation
and verifies that the feed ID agrees with the listing address. The selected
job identifies Jobicy as the evidence source. [Jobicy public API](https://jobicy.com/jobs-rss-feed)

A supported country or region must match a complete label. A list is used
when each comma-separated label is recognized. `UK` and `USA` are understood
as the named countries, and the complete `Anywhere` label supports any
requested location. Ambiguous city, country and region combinations, missing
evidence and unmatched locations keep their review status. The result
describes the publisher's geographic scope. Work authorization and other
application requirements remain separate.

The fictional workspace regression reopened seven listings. It resolved two
and kept five for location review, including a manual record with a Jobicy
URL and an older feed record whose URL ID differed from its reported ID. New
imports report and skip such an ID mismatch. A separate
replay imported the five captured public rows and reopened them in the
compiled Linux app. `United States` matched two and left three for review.
`Belgium` matched one, and `New York, USA` left all five for review. At 1,280
and 412 pixels, keyboard selection exposed the evidence for a matching role
and removed it when the selection changed to a role needing review.
[Workspace cases](../../crates/waypoint_workspace/src/tests.rs) · [Capture scope](JOBICY_AVAILABILITY_2026-12-02.md)

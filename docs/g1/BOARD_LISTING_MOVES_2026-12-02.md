# Employer board listing moves

2 December 2026 · R07

The board importer previously treated equal listing text as an unchanged
observation even when the employer published a new listing URL. In a
fictional Ashby refresh, it recorded the new check time while keeping the old
link and application route. Both the new and old responses identified the
same board posting.

The importer now records an address change as an update on the existing job.
It preserves the previously reviewed description when the employer text is
unchanged. The current listing and its application route commit with the
board report, and the previous address resolves back to the same job. A
late response with an earlier observation time leaves the newer link in use.

Greenhouse provides a post identifier and a listing URL. The URL can point
to a custom career site and identify the posting through `gh_jid`.
`gh_src` provides attribution. Greenhouse refreshes continue to retain an
attribution-only variant as an alias. Paths, fragments and other query
parameters remain significant. Ashby supplies separate listing and application
URLs. [Greenhouse Job Board API](https://docs.greenhouse.io/job-board) · [Greenhouse source tokens](https://support.greenhouse.io/hc/en-us/articles/216902526-Tracking-a-candidate-s-source) · [Ashby public posting API](https://developers.ashbyhq.com/docs/public-job-posting-api)

The regression imports a fictional Ashby posting, shortlists it, edits its
saved description and imports a new address from the same feed. It checks
the new route before and after reopening the database, confirms that the
older response is skipped and retrieves the original job by its previous
address. The Greenhouse fixture compares an attribution-only refresh with a
change to a substantive query parameter. Both preserve one saved job.
The connector and workspace suites passed 86 tests with one ignored in the
library suites. [Workspace fixtures](../../crates/waypoint_workspace/src/tests.rs)

## Moves with revised text and employer names

A second Ashby fixture reproduced an address move accompanied by revised
publisher text. The importer previously lost the former address from its
aliases. A Greenhouse fixture also showed that revised text could replace the
canonical address with a tracking variant. Both branches now identify a move
the same way before updating text, routes and aliases. The application history
keeps its existing job ID. [Importer](../../crates/waypoint_workspace/src/lib.rs)

Jobicy provides a numeric posting ID and a listing address. The previous
import keyed saved rows by the employer's display name, so a change to that
name added another saved job for the same publisher posting. New records use
the publisher ID after the ID and address agree. Existing records keep their
local IDs. When older copies share the same publisher ID, a unique current
address selects the corresponding record. An unresolved address or ID is
reported in the board coverage and leaves the existing histories available.
[Jobicy public API](https://jobicy.com/jobs-rss-feed) · [Identity lookup](../../crates/waypoint_workspace/src/listing_identity.rs)

The compiled Linux app reopened the legacy Jobicy ID after both the employer
name and listing address changed. The previous address resolved through the
normal saved-job intake. The archived shortlist and reviewed description
remained available, and the 1,156-byte unsent draft reopened byte for byte.
An injected write failure rolled back both rows of a separate board response.
The corrected retry imported both. The legacy direct route and the durable
board route now share the transactional import logic.

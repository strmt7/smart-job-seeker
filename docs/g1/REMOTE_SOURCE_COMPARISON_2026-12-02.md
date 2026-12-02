# Remote-source coverage and retention

2 December 2026 · Research sample · Public read-only APIs

At 08:57 UTC, the same `data engineer` query reached the documented first
pages of the Himalayas search API and the Jobicy keyword feed. Both exact
requests passed their robots checks and returned HTTP 200 without a key.
The probe compared normalized company and title strings inside one process.
The retained receipt contains counts, response digests and provider fields.

| Source | Returned rows | Distinct company-title keys | Observed shape |
| --- | ---: | ---: | --- |
| Himalayas | 20 | 20 | All 20 returned a publisher application link, an expiry timestamp and a location-restriction array. The envelope included `limit`, `offset`, `totalCount` and `updatedAt`. |
| Jobicy | 20 | 20 | All 20 listing links pointed to Jobicy. The saved-listing check can verify the publisher's status for each stored public ID. |

The two pages shared zero exact company-title keys. That measures one query's
additional visible variety. More than one title can describe the same vacancy,
and the two search endpoints apply their own ranking and coverage filters.
[Himalayas reference](https://himalayas.app/docs/remote-jobs-api) · [Jobicy reference](https://jobicy.com/jobs-rss-feed)

## Second anonymous sample

Two additional exact queries passed the current robots checks on both APIs.
All four first-page responses returned HTTP 200 without credentials.

| Query | Himalayas rows and exact keys | Jobicy rows and exact keys | Shared normalized company keys |
| --- | ---: | ---: | ---: |
| `product designer` | 20 rows, 18 keys | 20 rows, 20 keys | 0 |
| `accountant` | 20 rows, 19 keys | 15 rows, 15 keys | 0 |

All 40 Himalayas results reported a future expiry, location restrictions
and a publisher application URL. Each Jobicy row had a nonempty publisher
location and listing link. The short Jobicy accountant response demonstrates
that requesting 20 results can legitimately return fewer. Exact company-title
keys within a feed can repeat. Preserve the publisher's listing identity when
offering comparison and keep any unresolved pair available for review.

The comparison retained aggregate counts and response digests. Job titles,
company names and descriptions stayed in the probe. Same-company comparison
found zero candidate pairs across providers in these pages. Distinct vacancy
counts still require independent role-level labels. [Himalayas search filters](https://himalayas.app/docs/remote-jobs-api) · [Jobicy feed filters](https://jobicy.com/jobs-rss-feed)

## Source-specific product decisions

Jobicy expressly allows retained listing and application history when closed
roles are identified and excluded from active results. Himalayas permits
integration with visible attribution and its exact application links. It
requires expired jobs to be removed and places a shared quota on anonymous
requests. Himalayas needs a temporary publisher search with its own expiry
handling. [Jobicy data use](https://jobicy.com/jobs-rss-feed#japi-fair-use) · [Himalayas API terms](https://himalayas.app/terms#api)

SmartRecruiters documents a company-scoped Posting API for publishing an
employer's careers site. The app's current permission registry requires a
review for that source. The documented routes give that review a starting
point. [SmartRecruiters Posting API](https://developers.smartrecruiters.com/docs/posting-api) · [Source permissions](../g0/SOURCE_PERMISSION_REGISTRY.md)

## Implementation and verification sequence

1. Recheck distinct vacancies on separately chosen public queries. Label
   exact same vacancies and syndicated variants using the original publisher
   route. Record response counts, rejected links, coverage gaps and cache age.
2. For Himalayas, model a temporary result with publisher name, listing link,
   exact application link, location restrictions and expiry. Keep result data
   outside durable saved-job import and application packet export. Limit
   requests to explicit searches and follow the provider's cache and quota.
3. Render the publisher credit and application link together. Remove expired
   results even when the page stays open. Use the provider's documented
   closure response when rechecking an already displayed result.
4. Test expired rows, an explicit early closure, an incomplete result page,
   a throttled request, a tab reload and a workspace restart. Verify that
   Jobicy and existing employer-board history still reopen independently.
5. Measure the routed source on the installed Windows app and make the scope
   visible in the release evidence. Revisit durable saved history only when
   its design can meet the provider's expiry and use terms.

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

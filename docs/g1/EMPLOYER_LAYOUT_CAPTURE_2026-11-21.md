# Public employer pages and saved application routes

2026-11-21. The five routes were fixed before the capture run. Independent public
API observations and the compiled application's archive and preview results were
recorded separately. Public requests were anonymous reads. The browser rendered
the copies headlessly in an offline Windows AppContainer.

| Public case | Independent provider observation | Archive | First offline view |
| --- | --- | --- | --- |
| Philadelphia Phillies, Greenhouse | HTTP 200, matching posting, 10 questions and 6 marked required | Written, review needed | 11 fields, 5 barriers |
| Rangeview, Greenhouse | HTTP 404 | Entry could not be archived | Unavailable |
| Apply Digital, Lever | HTTP 200, separate listing and application URLs | Written, review needed | 23 fields, 3 barriers |
| Pivotal, Lever | HTTP 200, separate listing and application URLs | Written, review needed | 21 fields, 3 barriers |
| Ashby, Ashby | API robots response HTTP 401, API listing skipped | Public hosted entry could not be archived | Unavailable |

Three of five cases yielded offline previews with 55 total first-view fields
and 11 barriers. Each preview reported zero omitted fields in its inspected
view. Accessibility outlines were partial for the two Lever cases and
unavailable for Greenhouse. All three archives retained unresolved supporting
requests. The provider question rows and rendered controls measure different
things. Complete form coverage, later steps and autonomous completion remain
unqualified. See the [Greenhouse Job Board API](https://docs.greenhouse.io/job-board)
and the [Lever Postings API](https://github.com/Lever/postings-api).

The initial capture run used explicitly selected public URLs. Both Lever
captures exposed usable offline controls, but the ordinary discovery path had
discarded the API's application URL and would have captured the listing. The
connector now preserves the validated same-origin application URL and the
workspace binds it to the source and listing. New page copies prefer the
current application link. The original posting stays in the application
record. Preview and saved-question drafting recognize either the current
application link or a saved copy of the current listing. Replacing or removing
a separate application URL invalidates copies bound to that former URL.

## Normal discovery and preview

The rebuilt Windows app discovered 13 postings on the Apply Digital board.
The selected posting matched the independent listing and application URLs.
The usual page-copy action archived the application entry and saved the
original listing and its description in the same record. The saved copy and
its offline preview both reported the link current. The preview reported 23
fields, three barriers and seven blocked requests, including one page-script
POST. The screenshot showed blank application inputs, a missing logo and an
unavailable LinkedIn widget. Review remained required.

The owned app and browser exited. Available physical RAM stayed above
32.9 GiB during the routed capture. The audit found no remaining test
AppContainer profiles or matching browser firewall changes. The Windows
workspace passed 1,511 tests with 648 ignored. Warnings-denied Clippy, the
debug build and the page-copy UI suite passed.

The private route manifest has SHA-256
`17182449c672745e2e4d56e9acd44a73d7438edf663b684880b87336f6516a68`.
The independent provider receipt and original capture report have SHA-256
`c23fd204c5814ceb28775881b983fc2942cc000cb55f9d5e7bd0b94dfec3cd14` and
`1b8b0248daad66d8d0a88513e8155ccfdb931dd9267d7f1f7bf23f142b3347c2`.
The compiled discovery and preview report has SHA-256
`22c368aa9780bc47287402ba95731be6de329e8f4ed880e76de847a02ac8c1c5`.
The raw listings, screenshots and run logs are retained privately.

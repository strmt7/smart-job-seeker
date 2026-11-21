# Raster images in saved application previews

The 2026-11-21 employer captures refused two anonymous image responses served as
`application/octet-stream`. Capture now admits these responses when the observed
request is a credential-free GET without an Origin header and the body matches
a standard raster signature. Replay checks the signature in the digest-verified
bytes and binds the response to the same image request type. The archive retains
the original media type and bytes. [WHATWG image type patterns](https://mimesniff.spec.whatwg.org/#matching-an-image-type-pattern)

## Public recapture

The rebuilt Windows app recovered both previously refused resources. The URL
digests matched the earlier requests. Each response retained `application/octet-stream`
and contained PNG bytes. The offline screenshots showed the employer logos and
blank application fields.

| Employer | Capture entry | Recovered bytes | Blocked requests, before → after | First-view fields | Barriers |
| --- | --- | ---: | ---: | ---: | ---: |
| Apply Digital | Board discovery | 16,391 | 7 → 6 | 23 | 3 |
| Pivotal | Previously recorded public URL | 31,478 | 7 → 6 | 21 | 3 |

Pivotal board discovery reported `network_error` after its request timed out.
The capture from the recorded URL passed the app's public-source checks. Both
copies still require review. The browser used the saved responses in a headless
AppContainer. No applicant data was entered and no applications were submitted.

## Verification

The isolated browser rendered the fictional binary PNG and the typed SVG and
found both expected form fields. It reported zero blocked fixture requests.
Portable replay passed 89 tests, including rejection of wrong request types,
credentials, unsupported signatures and changed archive bodies. The Windows
workspace passed 1,513 tests with 653 ignored. Warnings-denied Clippy and the
Windows debug build passed.

Available physical RAM stayed above 31 GiB in the sampled capture runs.
The owned jobs drained. The final host audit found zero matching test processes
or rehearsal profiles. The boot time and firewall event 2099 record were unchanged.

Private evidence digests follow.

| Receipt | SHA-256 |
| --- | --- |
| Crawl of the MIME Sniffing Standard, extracted text | `c0a16ee70695b1f6516d97df5b9c7ddaeac2532a141a0d75be550f87d9e39b33` |
| Fictional browser observation | `468bcda5c3014c7086310865dc1904f2df997f051671a9acb0eefe72a5518ba5` |
| Apply Digital recapture | `c352abf9f02d33bef3e77a888631105385c0e8f310342092f9225d26f0dfc9cc` |
| Pivotal board discovery timeout | `5343b73fb4c3415ae42d7b54fe8ccfef0070a3d46668feab54f40e89ca9232d9` |
| Pivotal direct recapture | `548288cdbe03dc1c445ffc6e2a1c28d7d7b3158d54ec1f9542c98e0d46feb9ea` |

These runs qualify image recovery on two pages from one platform. Supporting
requests, later application steps and local model behavior remain open.

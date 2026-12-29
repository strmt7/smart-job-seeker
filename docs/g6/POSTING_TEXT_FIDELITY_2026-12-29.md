# Reading complete imported listings · 29 December 2026

Three real postings split a pay figure across inline tags. Adding a space on
both sides of every tag separated the digits. Searching the raw HTML for
list endings could also split an attribute or a comment. A single token pass
now keeps inline text together and recognizes structural breaks and list
items. Structured pay filters use separate evidence.

## Offline check on Windows

We reused the three digest-checked [posting samples](LISTING_REQUIREMENTS_2026-12-29.md).
Counts are full normalized descriptions by canonical address, including
requirements and closing text. The last column counts distinct pending
pairs read back, **not** known duplicates.

| Board | Lists | Before | After and reopened | Pairs |
|---|---:|---:|---:|---:|
| CoinsPaid EU | 20 | 10/11 | 11/11 | 2 |
| Palantir | 951 | 292/315 | 315/315 | 280 |
| Veeva | 4,552 | 440/869 | 869/869 | 742 |
| Total | 5,523 | 742/1,195 | 1,195/1,195 | 1,024 |

The baseline used the connector before the token change. The independent
reference used Python HTMLParser with character reference conversion.
Concatenate descriptionPlain, each list heading and its parsed content,
then additionalPlain in [publisher order](https://github.com/lever/postings-api/blob/master/README.md).
Keep text nodes intact. Insert spaces on opening and closing div, p,
section, h1–h6, br, li, ul, ol, tr, td, blockquote, table, hr, pre, dt and dd.
Join whitespace-separated words with one space. Hash each canonical URL,
LF and normalized description together as UTF-8. Sort the lowercase SHA-256
hex digests and SHA-256 their concatenation. Expected digests in table order

```text
66e0fb0e62cd884d69ff18b34858129afb332f7d937deb235b13e356f69e6e71
94695557acafe77f60cb4eb3549f0a90ddd17de6426e7f20bb5c3ff2991f5033
1196faa6dfd50db51501ca2f546fc42144e581d36a384aa061e6769832bdfdb6
```

Set WAYPOINT_TEXT_SHA256 to the matching digest alongside the frozen board
inputs and run the ignored web binary test
`application_destination_sample::saved_text::replay_saved_descriptions`.
It imports through discovery, checks the aggregate, reopens the encrypted
workspace and repeats the import. The unchanged rows must return the exact
saved bytes via the single read and, where available, both sides of the
first pending pair per job. The longest normalized text was 14,624 bytes.
A separate fictional upgrade test covers corrected imports, preserved
reviewed text and shortlist state, and renewed duplicate review.

This is a whitespace-normalized text test. It cannot certify CSS-dependent
[rendered text](https://developer.mozilla.org/en-US/docs/Web/API/HTMLElement/innerText),
semantic equivalence, real reviewer decisions or other providers. See
[whitespace handling](https://developer.mozilla.org/en-US/docs/Web/CSS/Guides/Text/Whitespace),
the [inline separator example](https://stackoverflow.com/questions/70791066/beautifulsoup-get-text-by-spaces-between-span-tag)
and the [line break report](https://github.com/xberg-io/html-to-markdown/issues/822).
No employer interaction, candidate data or inference was required.

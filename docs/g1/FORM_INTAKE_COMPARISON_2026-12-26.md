# Comparing frozen form panels on 26 December 2026

The [historical intake](../architecture/SOURCE_AUDIT_2026-11-21.md#compiled-fixture-seeding-for-panel-runs)
included 18 development and 84 held-out forms. The [revision 7 development panel](MUSE_RECORDED_REVIEW_2026-12-26.md)
has 20 forms. Compare both development sets with the original held-out
partition before using it. Preserve the two original files and their
independently recorded SHA-256 values.

Run the [read-only comparison](../../tools/compare_form_intakes.py) with
the restored private trees under `target`. The two digest variables come
from the original freeze records. Each archive root defaults to the folder
containing its corpus.

```powershell
py -3.13 -B tools/compare_form_intakes.py `
  --development-corpus target/development/corpus.private.json `
  --development-sha256 $developmentDigest `
  --intake-corpus target/intake/intake-corpus.private.json `
  --intake-sha256 $intakeDigest --intake-archives target/intake/archives
```

Exit 0 means the declared documents resolved and no exact overlap was
found. Exit 1 means at least one held-out case matched a development ID,
family or declared template ancestor, replay manifest or covered document
body. A proven overlap takes precedence over missing routes. Exit 2 means
the comparison could not be established, including when a corpus already
violates its own partition rules.

The check keeps [related examples together](https://scikit-learn.org/stable/modules/cross_validation.html#cross-validation-iterators-for-grouped-data)
and checks alternate opening responses selected by [HTTP content negotiation](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.5).
It preserves the original partitions because [rebuilding groups can change assignments](https://github.com/scikit-learn/scikit-learn/issues/29495).
Exact matches cannot detect every [form of data leakage](https://github.com/EleutherAI/lm-evaluation-harness/issues/1938).
Review related layouts and provenance separately, then verify the
[release intake](../FORM_EVALUATION.md#schema-6--exact-saved-candidate-input).

On Windows, `py -3.13 -B -m unittest tools.tests.test_compare_form_intakes`
passed all nine fictional tests, including a changed origin with a shared
alternate response, a missing historical archive and malformed arguments
containing private paths. This check measured no application outcomes.

On 27 December the original transfer could not be located in the checked
project storage and transfer records. Its whereabouts remain unknown.
Verify the recovered ZIP against
`d68d10ad9680bd97909dd112e7566913a4ed34ed5599e7917fdb98635d1b00e3`
and its corpus against
`23dac8f8a36f7ab256b1149ed2db289e9c051aa2c7177c356506d386196f68e6`
before reviewing the split. No held-out result has been established.

## Following a form through multiple pages, 27 December 2026

Report schema 2 checks every recorded successful HTML or XHTML GET
representation for the opening, each declared control document, its
[enclosing frames](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/iframe)
and the declared final or manual stop. It compares exact verified body
digests across both development inventories and the held-out partition.
An embedded application can match a form that opened directly at a
different origin. Query strings remain significant. A known fragment
identifies the same underlying HTTP response.

The `opening_body` count covers matching openings. The new
`additional_document_body` count covers matches involving a body beyond
the opening variants on either side. Each category counts affected
held-out cases once. A case may appear in several categories but only
once in `overlapping_held_out_cases`. Output contains aggregate counts
and corpus digests. It omits case names, response hashes and URLs.

The `unresolved_declared_documents` counts sum the distinct missing
request identities within each case by partition. A route created by
script may have no standalone saved document. A terminal URL known
only by digest may also be impossible to map to its response. With
such gaps and no proven overlap, `disjoint` is null and the command
exits 2. Inspect the archives privately and preserve the original split.
Byte equality cannot establish layout or behavior similarity when the
markup differs. Unrelated assets and undeclared routes are outside
the comparison.

The 14 tests in `tools.tests.test_compare_form_intakes` passed on Windows,
including an alternate response on a later page, nested control ownership,
missing routes, changed bytes and a non-HTML resource. A read-only
inventory of revision 7 resolved all declared documents of the 20
development cases. Fourteen cases had additional bodies. There were
20 distinct openings and 16 distinct additional bodies. This inventory
did not include any held-out inputs.

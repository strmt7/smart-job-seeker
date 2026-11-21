# Checked start dates in completed career history

21 November 2026. Two fictional roles ended in the same calendar year. One
ended in June. The other started in July and recorded only its end year. The
form asked for the two titles in order, the latest end year and an optional
month. Before the change, the form planner deferred all four questions because
the end-date ranges appeared to overlap.

The shared history selector uses the earliest checked start to constrain the
ranking interval. The usual form planner and pre-entry revalidation both use
that selector. This keeps the saved dates and their precision intact. An unknown
end date still leaves completion uncertain. Ties at the requested rank stay in
review.

## Verification

The planner test used scripted classifier and checker responses. It resolved
both titles to their correct checked entries and supplied the saved end year.
The optional month stayed blank. Reversing the storage order preserved all
three proposals. Adding a checked role that tied for the second rank preserved
the provable first rank and caused the earlier plan to fail revalidation. With
no end date on the added role, the first rank also became uncertain.

A small independent enumeration covered 64,000 sets of three intervals over
four possible months. It examined 343,000 feasible combinations of end dates.
The rule based on end dates alone proved 18,060 ranks. Adding the checked start
bound proved 31,344 ranks, all in agreement with the enumeration. This measures
the interval rule on generated dates. Full archived journeys and their local
model outcomes remain open.

## Assignment comparison

The existing pinned FormFilla matching routine ran unchanged on seven fixed
candidate matrices. Four input orders per matrix yielded 68 field outcomes.
The routine returned 36 expected outcomes, made 28 assignments to questions
that required abstention and missed four known answers where two fields shared
one record key. Distinct component keys allowed both fields to use the same
record. Chronologically proven candidates produced the expected ranks in every
order. The comparison exercises the matching routine on fixed inputs. The app
continues to resolve chronology and completion from checked records before it
proposes a value. [Pinned assignment source](https://github.com/AhmadHassan-BTed/FormFilla/blob/89b0bcb93b4e612ea9496b6a94a043d73c6d1fcd/src/content/matching/assignment.ts) · [License](https://github.com/AhmadHassan-BTed/FormFilla/blob/89b0bcb93b4e612ea9496b6a94a043d73c6d1fcd/LICENSE)

The Windows workspace passed 1,514 tests with 654 ignored. Warnings-denied
Clippy and the Windows build passed. The planner test performed no browser
entry or application delivery.

| Private receipt | SHA-256 |
| --- | --- |
| Planner regression before repair | `4b89c202b110949639851f2003d5db747916b4a49e3df7d418c94633ba20e25b` |
| Planner regression after repair | `5008831c15ba0cf1cfc225b9960cfb91fdc8d3bb3171e6474832c936998db954` |
| Assignment cases | `41850688bd13181c6edf22678051c15a28be776cee211271a61a57c5ba518ee8` |
| Assignment outcomes | `eb65812596dd4c57cabe465c9dd62c580d0ade6c27ebe781e27da93be604a326` |
| Interval enumeration result | `d67f083519bc0f36e8324a5605bbf340357f27e20f0aa884dab13457f9d015af` |

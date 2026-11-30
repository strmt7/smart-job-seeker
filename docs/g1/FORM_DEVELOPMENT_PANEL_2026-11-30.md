# Fictional form development panel

30 November 2026 · Linux x64 · Chromium 156.0.8078.79

Three authored archives were frozen with schema 6 candidate and answer
bindings. Each declares its own template ancestry, locale, required and
withheld fields, expected terminal state and replay bytes. The browser
preflight fulfilled the declared document requests from those archives.
It checked the native DOM and drove the forms with fictional inputs before
any compiled-model evaluation. [Reproduction steps](../FORM_EVALUATION.md#fictional-development-panel)

| Case | Locale | Independent browser result |
|---|---|---|
| Packet | English | Entered the applicant email, kept the same-label reference email blank, and checked both review rows. The retained résumé blob matched the frozen PDF. |
| Membership | French | The required association code stayed blank and the forward control stayed disabled. |
| Locality | Canadian English | Verified the initial country selector, the late-mounted province selector, the backing values `CA` and `ON`, and both review rows. |

The browser preflight reported three passes, five archived document
requests and zero unexpected browser requests or page errors. Both review
pages had disabled delivery controls. Python staging through the compiled
controller's input loader verified one PDF snapshot and two contact-only
snapshots. Altered archive or PDF bytes were refused before execution.
The development panel has two eligible final review cases and one
expected manual handoff. Its compiled model score has three missing
receipts and zero scored journeys.

| Artifact | SHA-256 |
|---|---|
| Frozen schema 6 corpus | `34cb169680844610f76265d02e2d47faa8fdf6c02a0cbd613bf4aa1e97b7cde2` |
| Headless browser preflight receipt | `e886263df5f5608557507d118419e551f1816453188607194873f36e38920460` |
| Packet résumé bytes | `1caa5053fb8d167eb4161c40ba20a25769209f7a83e2e5e2bd707775144d6fdd` |

The next compiled evaluation can use the same frozen inputs through
Windows preparation and regrade all three cases together. Keep the
published fictional cases in development and reserve disjoint templates
for the held-out panel. Earlier Windows model results and failures retain
their original case identities. [Employment and résumé qualification](SCOPED_HISTORY_FINAL_REVIEW_2026-11-26.md)

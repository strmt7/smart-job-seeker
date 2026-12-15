# Address history in the rendered workspace

On 16 December 2026 two isolated browser processes exercised the Windows
workspace and a fictional form. The workspace viewport measured 390 × 844.
The form browser used the same desktop replay as the [handler exercise](STRATA_PROGRESSIVE_ADDRESS_2026-12-16.md).
The [HTML and answer key](../../apps/web_app/tests/fictional-form-vision/)
were frozen in `46b68128`. See the [run instructions](../LOCAL_VISION_QUALIFICATION.md#three-reviews-in-a-narrow-workspace).

## First refusal

At the first inspection Qwen4 proposed the correct country. Both former
address fields remained blank. Their selectors were absent from the review
set, so the harness stopped before any entry. An omitted suggestion alone
does not protect a field against a later proposal using the current profile.

The mapping code now checks labels, enclosing sections and address hints.
It withholds historical address controls from the contact prompt and
validates this boundary again when interpreting proposed mappings. Exact
suggestions and fallback without inference share the exclusion. Tests cover
a matching autocomplete hint inside a former-address section, a conflicting
model proposal, mixed current and former sections and ordinary fields.

The rule covers a limited English vocabulary. Ambiguous parent headings
can withhold a valid current address. Other languages and unfamiliar
phrasing may still escape recognition. No previous address is inferred.

## What the workspace did

```mermaid
sequenceDiagram
    participant U as Workspace
    participant H as HTTP handlers
    participant B as Offline form
    participant M as Strata
    participant A as Attempt archive
    U->>H: Inspect saved opening
    H->>B: Read form
    H->>M: Propose current contact fields
    U->>U: Switch jobs and return with the selection intact
    U->>H: Approve country
    H->>B: Enter and verify country
    H->>A: Record partial entry
    H-->>U: City appeared, review required
    U->>H: Request a new plan
    H->>M: Read expanded form
    alt Stop during generation
        U->>H: Stop page review
        H->>B: Close form
        H->>A: Record interruption
        U->>U: Reload without retry
    else Continue
        U->>H: Approve city only
        H->>B: Verify country and enter city
        H->>A: Record partial entry
        H-->>U: Postal code appeared, review required
        U->>H: Request a new plan
        H->>M: Read expanded form
        U->>H: Review all three answers
        H->>B: Read retained values and enter postal code
        H->>M: Transcribe final viewport
        H->>A: Save answers, image and native comparisons
    end
```

The stable run made three reviewed requests across three distinct sessions.
Two automatic rescans proposed answers. Each required a new simulated
approval. The handlers rejected a missing job and a different job before
each request, six refusals in total. The archived selections were country,
city only, then all three current address fields. The final request verified
two unchanged values and entered one. Neither previous address input changed.
The single 988-token image yielded three matching transcriptions and three
matching native readings. Comparing the same observations with `100` in
place of `00100` produced a mismatch.

Inspection of the rendered result exposed duplicate warnings attributing
the deterministic holds to the model. The subsequent change removed
that attribution and consolidated the explanation. A focused mixed-form
test checks the wording and mapping behavior. The full continued run
preceded this wording change.

The interruption run used the updated warning path. After the worker
reported its first generated token, the browser received a running status
and the workspace exercised Stop. The form closed first. Reload did not
start another inspection, fill or visual task. Only the country had been
entered. The attempt retained its manual review status.

## Evidence and limits

Both successful runs used Qwen4-35B-A3B-Unbound-Compact through Strata on
HIP with xhigh reasoning and 32,768 tokens. The browser reported zero
non-read requests on all three runs. No employer was contacted. Separate
processes reopened the successful archives without inference. The
launcher removed both scratch directories for each successful run.

| Run | Reopened answer records / screenshots | Main run seconds | Peak Job commit GiB | Minimum available RAM GiB |
| --- | --- | ---: | ---: | ---: |
| Missing review holds | No entry | 107.50 | 3.49 | 25.04 |
| Continue | 9 / 13 | 215.60 | 5.06 | 24.08 |
| Stop and reload | 3 / 4 | 96.87 | 3.40 | 26.12 |

Native report SHA-256 digests in the same order are
`4a465ff8131b60945abebba6d1c898a0870bd381830fb563c893417d56fe7f89`,
`47c38584eb218cfd5fff112cae26c9dbfb7ce6d173cc9f3ff0fb808e29ee12f4` and
`1f5e477caf2639c81427b0f23e0d10d9126803c99219e092318b41abeef1b045`.

The browser pair exercised the real web assets, loopback HTTP dispatcher
and saved jobs. The form launcher used a local replay. These are regression
results on one known layout. They give no estimate of success on unseen
sites, physical phones, unsolicited page redraws or unattended submission.

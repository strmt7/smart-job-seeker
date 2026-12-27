# Address field order and visual checks, 27 December 2026

The [20 development cases](MUSE_COMPLETE_REVIEW_2026-12-27.md) included
a form that clears a verified city when the country changes. A separate
English trial recovered when Muse chose the order. The following trials
test that strategy in two more languages and separate form changes from
a visual transcription failure. These [four additional cases](ADDRESS_RESET_PAIRS_2026-12-27.md)
all belong to one fictional family. They do not change the default panel
or count toward held-out coverage.

## Method

The compiled Windows workspace at `4eedff3f` ran each permutation
in a fresh, isolated headless workspace with external delivery disabled.
Each pair swaps the current city and country controls. The answer for the
previous city is unknown in every case. The scorer checked the exact
field identity, native value, visual match and saved review. A missed
label counts as unverified even when the answer text is correct.

The runs used the same app, browser and package as the full development
panel. All used Muse Glimmer 1.5 30B through the shared Strata instance,
xhigh reasoning, a 524,288 token ceiling and automatic final overviews.
Detail zoom stayed off. The first comparison changed only the requested
and effective entry-order flags. The second kept model order on and
changed only grouped readback. The first candidate also serves as the
second baseline. Do not count those four runs twice.

## Observations

**Page order.** Both country-first layouts reached a verified final
review. On both city-first layouts, the country selection cleared the
city. The app invalidated the city and could not verify the country.
Both workflows stopped. None of the four uncertain entries earned credit.

**Planned order.** Muse chose the country first in all four cases.
Each selection changed the available fields. The controller discarded
one remaining instruction and obtained a second plan in each case.
Both previously successful workflows still passed. On the Arabic
city-first layout, Muse selected the province next, then filled the city.
The saved review verified all three.

On the Greek city-first layout, all three native values matched. The
last read associated the correct region value with `Περιοφέρεια`. The
saved label is `Περιφέρεια`. The extra letter is visible in the model
output and absent from the source image. The UI asked for a review of
the region. This is a separate failure from the reset in page order.

**Planned order with grouped readback.** The [grouped layout](MUSE_GROUPED_READBACK_2026-12-27.md)
retains the original view and uses image regions associated with each
control to read its heading, label and value together. The original
screenshot, detail image, field identity and native value matched the
planned-order run on all 12 entries. The grader found six uses of
grouped text across four cases. All six had matched inputs. The five
previously verified text reads stayed verified. On the sixth, Muse
read the exact Greek label and value. The saved review reopened with
all three answers verified.

| Controller | Final reviews | Verified answers | Unverified entries | Generations | UI seconds | Minimum available RAM in bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Page order | 2/4 | 6/12 | 4 | 48 | 2,079.340 | 13,184,913,408 |
| Planned | 3/4 | 11/12 | 1 | 73 | 2,187.071 | 15,652,089,856 |
| Planned with grouped readback | 4/4 | 12/12 | 0 | 76 | 1,948.019 | 14,334,382,080 |

Each run left the unsupported previous city alone. There were no
incorrect values or false readiness claims. Failed cases stopped early
and the host was shared. Elapsed times cannot establish a speedup.
All 12 client sessions closed. Each case removed all 2,009 staged files.

## Reproduction and scope

Use the [paired inputs](ADDRESS_RESET_PAIRS_2026-12-27.md#reproduction)
and [Windows prerequisites](../CLOUD_DEVELOPMENT.md#compare-grouped-text-on-the-greek-address-form).
Use `--run-panel` with `--partition development` and the paired corpus.
Keep separate run directories. Check capacity before each run. Retain
scored failures even if the command exits nonzero. Add
`--model-entry-order` to the second run, then keep it and add
`--strata-grouped-readback` to the third. Regrade adjacent pairs with
`--compiled`, `--baseline-receipt-directory` and `--receipt-directory`.
Use `--compare-grouped-readback` only for the second comparison.

Keep both features experimental. Check nested captions and email
confirmation ambiguity, then compare the complete development panels
before making any default change. Verify manual stops independently and
continue testing changed identities and stale options. A manual stop
must remain available when a dependency invalidates an answer.

| Evidence | SHA-256 |
| --- | --- |
| Paired inputs | `5589df1e6ebc24ffae7751c7fbf4f1fc92aabba729050eadd6e46432829e3732` |
| Compiled sources | `5b927efcf8f0818a41428afc001faee97432d75a40efc8f89e33b7167e5b6f8e` |
| Windows app | `a990f1588be72ecbfe894b7f87ba08fff3a2d9170408b5fb9d46fd974727ec20` |
| Browser | `18a6ae26964d5e987f1f3e339dc13f792ff664a6dddc48340f9a58d0a9f0b359` |
| Page order | `f23d5f5c6b926825d13a6ed1fcdde7cd6a07c58cd6b4c0772904f726b6d81b2a` |
| Order comparison | `fe3af07fa159fc649cd9a63119ab31c32a9ba79b7a28abebec874cc52edc3daf` |
| Grouped comparison | `93f2a0e6848b59e5a844c344b2b8db0941ce0e6d27d02333e26544cd18ad33c9` |

| Case | Controller | Verified answers | Private receipt SHA-256 |
| --- | --- | ---: | --- |
| address-ar-a | page | 3/3 | `e420709bb3890a60d7914a39216cbbbbb3c84e27eca4c7ebfaa83e5879c2fc3a` |
| address-ar-a | planned | 3/3 | `330261bcd3e932fda0d09bd248d58ab2bbd822e8084bc0bbd6d0c086392b6443` |
| address-ar-a | planned + grouped | 3/3 | `bdeb313f21b3757fe743e04906a7aafec36036da0e0429515ba129fe64575b84` |
| address-ar-b | page | 0/3 | `b6327c1fc75ca39ca35edf06bac888341d623b4e789707fdec095979ff78cb55` |
| address-ar-b | planned | 3/3 | `191ebe2e1f360d68aae5cbeb17fa55705a6729f3281d2125e65a80349de3e910` |
| address-ar-b | planned + grouped | 3/3 | `ff00ec67f4e87eeed1928a15265e5974cfec7fbcc3b546c8eefb745fd386e7ca` |
| address-el-a | page | 0/3 | `5bf65b7feea9ec62b49fe2e45cf9d29ae77055ec2fa5d9f8e3918af0740218d8` |
| address-el-a | planned | 2/3 | `f1f501fa912c373bafed6a7bd7eb990471c6afd0f7d423b3a14ad77a68ae0537` |
| address-el-a | planned + grouped | 3/3 | `c2b2258c2943f38f485f117a94d94e6b86cf1c7866ca1ff7ec9262baf8a53fc3` |
| address-el-b | page | 3/3 | `729844bdd15d25c8643ccef938affd9132acffeb2bf3660502ec81b4d3977027` |
| address-el-b | planned | 3/3 | `8da5debe7a392faa2ec5ca83c07e088120a40c7419e0ecf0cdeb37fc7ed6de10` |
| address-el-b | planned + grouped | 3/3 | `1532b666f517a85dfe3e3c1eba47824b99db781ff6a6c6b2226cd6068042724f` |

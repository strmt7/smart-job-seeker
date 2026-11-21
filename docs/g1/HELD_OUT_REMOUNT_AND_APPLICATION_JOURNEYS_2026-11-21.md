# Held-out application journeys and dropdown replacement

21 November 2026 · Baseline `e5e24108` · Repair `05556e66` · [Form evaluation](../FORM_EVALUATION.md)

Three fictional layout families were frozen before inference. The answer key
binds a schema 6 candidate snapshot, exact expected values, deliberate blanks,
ordered sections and the terminal document. Eight read-only inspections
matched the declared control inventories and screenshot hashes. The expanded
dropdown form was also inspected from its separately hashed static rendition.
Only the timed rehearsal can establish that the browser reached that state
through the real archived transition.

## First panel

| Layout | Independent outcome expected | First local-model result |
| --- | --- | --- |
| Country choice replaces the required city dropdown and reveals a contact field | Three verified answers at final review, with the optional interview location blank | The archived catalog arrived. The browser refused the replacement and left the triggering entry unverified. |
| Employment wizard repeats employer and job title across two pages | Four verified answers scoped to two completed roles, excluding a checked current role | Both answers on the first page verified. Qwen classified the second page's reference to the preceding role as ambiguous and withheld both answers. |
| Applicant contact followed by a required reference permission | One verified name followed by manual review with the permission checkbox empty | Verified the name, the page transition and the expected manual stop. The checkbox stayed empty. |

The panel scored all three planned cases. It verified 3 of 8 answerable
controls, 0 of 2 eligible final reviews and 1 of 1 expected manual reviews.
Both withheld controls stayed blank. The independent grader recorded one
unverified entry and zero incorrect, unexpected or unbound entries,
false-ready outcomes, missing receipts or harness failures.

The employment planner receives the current questions and checked records.
It currently lacks the native- and visually verified record from the previous
section that would ground a phrase such as “before that completed role.”

## Native change and checks

An unanswered required dropdown can now trigger a fresh plan when its question
is unchanged, its choice list has refreshed and the replacement is visibly
available with no selected answer. The schema read and native selection check
can straddle a redraw. When those observations disagree about an unanswered
replacement, the browser inspects again within the existing load deadline.
Progress requires coherent observations for every replacement it encounters,
including when an independent catalog has already refreshed. The trigger and
earlier entered values still need their own current native checks. Each
subsequent field gets a new native target and visual check.

Playwright resolves a locator against the current DOM on use. WebDriver treats
a disconnected element or one in an inactive document as stale. Those
distinctions support reacquiring a replaced control and checking its current
identity before an action. [Playwright locator documentation](https://playwright.dev/docs/locators) · [WebDriver specification](https://www.w3.org/TR/webdriver/)

The isolated native regression verified a blank replacement through refresh
and fresh entry. It refused a prefilled replacement, a replacement whose
question changed and a fill based on the earlier plan. It also verifies that
an old schema with a new native control stays pending until both reads agree.
The two existing catalog readiness tests initially collided on a shared
fixture directory. Each test now uses its own directory. All three isolated
tests passed together on the final code.

The Windows workspace passed 1,515 tests with 656 ignored. Formatting,
warnings-denied Clippy and the Windows build passed.

## Matched model repeats

Qwen 3.8 27B used Ollama 0.40.17, 65,536-token context, Q8 cache and `xhigh`
on the same frozen catalog case and 1,200-second rehearsal deadline. The
first repeat stopped before choosing the country. Its overview correctly
identified the dropdown. Its required detail read duplicated the field label
as the section heading, so the visual gate withheld the action. The two
assessments and the screenshot remain in the private evidence.

The second repeat passed vision and still stopped at catalog loading. A
scripted replay of the identical archive reproduced the failure. The schema
still showed the old choices while the native read had already resolved the
new, unanswered control. After the change, the same replay observed the
mixed state, waited for the refreshed schema, and returned a verified
triggering entry with a fresh plan.

On the repaired build, Qwen verified all three entries and the declared
final review. The independent grader confirmed that the catalog transition
revealed the contact field and that the optional interview location stayed
blank. The new plan omitted the verified country and the unchanged question
pending the applicant's decision. Initial planning took 216.043 seconds
and the refreshed plan took 31.713 seconds, with one native request each.
The controller took 809.518 seconds including startup and teardown. This
matched repeat qualifies the repaired path on one diagnosed layout. The
first-panel results remain the held-out baseline.

## Host and remaining work

The repaired run sampled host memory 1,587 times. Available physical RAM
stayed at or above 14.12 GiB, and the owned job peaked at 13.34 GiB of
committed memory. All model sessions closed. The final audit found zero
matching processes, shared resident models, rehearsal profiles or background
registrations. Six new firewall events were observed and none matched the
tested runtimes. Windows boot time was unchanged. The isolated runs
performed no external delivery.

The next history qualification needs a verified record from the preceding
section as context for relative questions. It needs positive and ambiguous
cases so that a strongly grounded earlier role can be distinguished from a
guess. The focused-image heading mismatch remains an independent model
perception failure.

| Private receipt | SHA-256 |
| --- | --- |
| Frozen panel | `20857eb02612c7d59c27fb7dc6d9856d9aeaa811765019638319a7930e6245cb` |
| Read-only inventory | `47e7df3e188c66e181f5bf1badbd70ab3d34a2cba0941485fa22bbb08d2bfbc1` |
| First panel | `ae5d79a4161a49a94792a30a037176c836515f9ee252fd69f3d99aae0c2ffe23` |
| Native replacement regression | `ec89b6c12af547a1f5c0aef8bbe23ef5a2663e0d794403dc0aa8b9a4ebb8af01` |
| Catalog regressions with isolated fixture directories | `206ce5d75b4d10fbafbbaba416ce0250c1039ce480415d559a92a70f7e55f0b2` |
| Final native catalog checks | `2a083999cfd695919a6610da2523c715990b8bd226503150257aa93e5d88378e` |
| Final Windows workspace checks | `8858effbb99deb15224f16bea0a980427a88fbd7196990a519cc0f9baa9397c8` |
| First matched model repeat | `9f6b5fd32f3bcf724690fc4996091a7f46dc6418f0138a280ba08d02b7a05d57` |
| Second matched model repeat | `357310238d2bc700500d2264bd989a4418bf78948cb7f64a569b4b942af7debf` |
| Scripted archive replay exposing the mixed observation | `adf5a72a2f938e526597d5fc4b2f1a2c9885e926b12fab4864051e180da7b182` |
| Scripted archive replay with coherent readback | `f1bea9956341a78292ce45ddb765cc62d8501e471e11f509391671d06abd9efc` |
| Repaired model repeat and independent grade | `04eff6613f3f4440e1e76ac40403f0bc3f663b959a65310c3ba76126d74fbc82` |
| Repaired native rehearsal | `26e4b22ad0c447f2c457dcbf7a0402006bebaaf5e5a03525704680d2afb7e365` |
| Repaired final review screenshot | `4d16202e92045984ed11e94e8a312521323c22234c5798cbc97a6b7d14583e7f` |
| Final host snapshot | `8263b12e579bf46dc33aa364c238a0119816b4bfa935c250ba30e78c297c8fc9` |
| Playwright page extraction | `6e5dbedda7634e9420b26aa4e329dc3ca18233059befa96b0fe578abcda5a85f` |
| WebDriver extraction with unmatched plain-text marker | `78b1df190a4dec2d3df531a26277d3e65630462b4dad4925ca0a9595b883fd25` |
| WebDriver page extraction | `8380457323c0baf84dfe0bcfbc87be252335fdba03ae3ace84c2f280f6dcf3b0` |

# Staggered dropdown catalogs in saved applications

21 November 2026. The isolated browser fixture used a country selection and a
saved address-catalog response. The page populated one required dropdown
first. A second required dropdown gained options later, waited for a further
choice, or acquired an automatic value. An independent contact-channel
dropdown already had choices and stayed untouched.

| Fixture | Before the repair | After the repair |
| --- | --- | --- |
| Staggered catalogs | The new plan was available while the second catalog was still empty. | Both catalogs were available before replanning. |
| Chained catalogs | The first update allowed the next selection. | The shared deadline allowed a partial plan. The next selection loaded the remaining catalog. |
| Automatic value | The current plan advanced while the later dropdown could still acquire a value. | The browser observed the newly selected value and stopped for review. |

The wait now checks native option availability on required dropdowns that were
empty before a choice triggered an acknowledged archived read. An enabled
placeholder with an empty value leaves the catalog pending. Eligibility also
requires the same native node and an unfilled value. A changed catalog
contributes progress when it has an actual selectable option.

One pending catalog can depend on a later selection. After the existing load
deadline, successfully refreshed controls can produce a partial plan if the
native and transport checks pass. Required controls without choices still
prevent completion. Missing archived responses and incomplete loading continue
to require review.

## Embedded application

A separate fictional archive was frozen before the first repair. It has two
required location catalogs within an embedded application, a separate
verification question and an optional interview-location dropdown. A
read-only native inspection matched all four controls against the frozen truth,
including the repeated label in a different section.

On its first attempt, Qwen visually confirmed the country. The run failed
native verification as a later catalog changed during visual review. The
independent grader verified 0 of 3 answerable fields, observed no entry for the
one unknown preference and found no final review. Both catalog reads were
served by the archive. The browser checked receipts for the outer document
while the embedded form issued them from its own frame.

The choice wait now binds the exact document containing the selected control
before acting. It checks the inline frame owner's native identity during the
wait and uses that frame's acknowledged responses to assess progress.
The four-case native matrix passed with that change. Each case recorded one
200 response with the expected URL, body digest and native frame ID, zero
blocked requests, zero cached non-read replies and no external delivery.
All four browser sessions closed.

The Qwen rerun used the same frozen application and 65,536-token profile with
Q8 cache and the runtime's `xhigh` reasoning level. It stopped after 299.6
seconds when sampled free host RAM dropped to 5.88 GiB, below the 6 GiB
reserve. The controller recorded no terminal model result. The model and
browser processes exited. This case still needs a complete rerun on the same
profile, and another untouched case is needed for held-out confirmation.

The final source passed 1,511 workspace tests with 650 ignored. The
warnings-denied workspace Clippy check and Windows web build passed. The
interrupted run left one owned browser profile, which the recorded recovery
path removed. The final host audit observed 26.4 GiB available RAM, zero
matching worker processes, browser profiles, loaded shared models, services,
scheduled tasks or startup entries. It found no new matching firewall event
2099 records. Windows boot time stayed unchanged. Command policy blocked
removal of the interrupted run's model scratch directory under ignored
`target/`. Its retained files have no running process.

| Private evidence | SHA-256 |
| --- | --- |
| Original three native outcomes | `bb74cc71dbec1030866b4ad7aafeae508310abee3f39f9df35dba30af7b7ec4b` |
| Repaired three native outcomes | `d4ed41255ba02d124af79e3237a2e5d0ad6b24e27255e61eebd972cc759aded3` |
| Native matrix before binding the child frame | `3a93b0fc3309dd865e0e4111ac9656ef77f97550368decfdee5109ee54232070` |
| Native matrix after binding the child frame | `1377b7cd5cae5c5c7c50bf24f8d4b9a54b1368a51151a40fe9f37f7493384583` |
| Held-out embedded archive | `35ed21f979a902aa61e631571fa249a9b2d94c923c8cc1c104cdc10463ed6e47` |
| Frozen embedded truth | `9d7d6a469dfb179cfed8bce08e7aa65e1a40ecaf6c910a43a2e5b9f25b066c75` |
| Independent native inventory | `8c924fa4cf808687da38ac30167162662e93dc017d07f8837258edb1c0cc4c2e` |
| First Qwen evaluation | `3460b8371e07549614d14ad25baa1f5cac16378490e15da2fa5c1b1e788fa726` |
| Interrupted Qwen rerun | `8728fa07057af28d923d3e1375af8ae17113f97c7c1ab6807b033b9140a011fb` |

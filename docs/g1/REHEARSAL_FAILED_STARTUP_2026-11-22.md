# Browser startup failure and retry

A rejected browser setup now reports its error after the owner has run profile
recovery and released the browser admission slot. A recovery failure is
included in the same response. The caller waits within the existing setup
and recovery budgets plus time for the owner to return its result. The
rejected session already has an owner outcome, so dropping its controller
does not send a second close request.

## Windows qualification

The isolated worker received a fictional configuration with one required engine
file omitted from its expected inventory. It refused the source inventory
before browser launch. A test-only nine-second pause held recovery past the
ordinary eight-second close reply window. The fixture recorded the admission
state and controller directories when the startup error returned.

| Observation at startup rejection | Previous owner | Updated owner |
| --- | ---: | ---: |
| Admission released | No | Yes |
| Pending controller directories | 1 | 0 |

The earlier fast-recovery control had already released admission when the
caller returned, but still logged that cleanup could not be confirmed. With
the updated owner, an immediate retry received the same inventory rejection.
The controlled startup test also produced no follow-up cleanup warning. A
separate native test completed three ordinary sequential open-and-close
cycles, with admission released at every close. The remaining profile receipt
directory and the private scratch directory were empty after the tests.

The canonical Windows workspace suite passed 1,543 tests with 666 ignored.
Clippy passed with warnings denied. The closing audit observed 32.92 GiB
available RAM, zero matching processes, scheduled tasks or startup entries,
and zero newly recorded firewall events. The service registry fallback found
no matches among readable entries and could not inspect four entries.

Private receipts are under `target/repeated-native-ccf67c0a/` in
`failed-startup-baseline`, `failed-startup-slow-baseline` and
`failed-startup-candidate`. The recovery test covers a rejected browser
inventory and a bounded delay. Initial encrypted database opening and
sustained mixed workspace load remain separate qualification cases.

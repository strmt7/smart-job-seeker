# Local controls during transport saturation

23 November 2026 · Windows x64

The local HTTP server admits up to eight ordinary connections and two
additional connections for workspace health, startup retry and short
cancellation commands. It validates the request's Host, workspace token and
Origin before assigning reserved capacity. Control requests have a five-second
deadline to become ready and a separate response allowance. Header inspection,
ordinary buffers and reserved responses fit inside the 96 MiB accounting
limit. The owner still dispatches requests serially and alternates when both
queues have a request ready. If all ten connections are occupied, new
connections receive a best-effort busy response. An ordinary handler that
blocks the owner can still delay controls.

## Compiled headless comparison

The two builds ran separately with fresh encrypted workspaces, the same
fictional 9 MiB text document and a loopback search provider. Each trial held
the second response of a three-page search. Three rounds each occupied seven
ordinary connections with one slow download and six incomplete authenticated
uploads, then requested workspace status on a fresh connection. A fourth round
held eight ordinary connections and requested workspace status, attempted an
unauthenticated read and an extra job write, then requested Stop.

| Observation | Baseline `390a214b` | Candidate |
| --- | ---: | ---: |
| Status with seven connections occupied | 3 of 3 timed out at 1.216–1.240 s | 3 of 3 returned 200 in 17.390–29.141 ms |
| Status with eight ordinary connections occupied | 503 in 15.079 ms | 200 in 12.787 ms |
| Unauthenticated workspace status at ordinary capacity | Connection aborted | 400 in 29.831 ms |
| Extra job write at ordinary capacity | 503 in 15.249 ms | 503 in 12.669 ms |
| Search Stop at ordinary capacity | 503 in 14.441 ms | 200 in 12.203 ms |

After the provider was released, the search retained two receipts, recorded
cancellation and made no request for page three. The rejected write and
incomplete uploads left the workspace state unchanged. The candidate closed
in 0.173 s with another group of incomplete uploads and a slow download
present. A fresh process recovered the two page receipts and the cancellation.
The earlier baseline attempt stopped on a Windows connection abort. The
repeat recorded connection aborts as transport outcomes and completed the
comparison.

## Build and host observations

The Windows build and warnings-denied Clippy passed. The transport regression
suite retained its aggregate budget checks and added authenticated control
admission at ordinary capacity. One workspace test run observed a Windows
temporary-file `Access is denied` error in the existing application-history
test. A repeat on identical inputs passed with 1,553 passed and 666 ignored.
The original failure remains in the private evidence.

The candidate app's largest Job commit was 96.84 MiB. The sampled minimum
available host RAM was 27.70 GiB. Both app Jobs and listeners drained. The
closing audit recorded 27.18 GiB available RAM and zero matching processes,
startup entries, scheduled tasks or loaded Ollama models. The service query
was unavailable. The registry read found no match among 889 readable image
paths and 241 service DLL paths, with four keys inaccessible. The new firewall
records in the observation window belonged to the existing CrowdSec bouncer.

The four rounds qualify the transport paths above. Longer mixed workloads,
non-search controls and synchronous handler delays still need separate
qualification. [Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Baseline with observed connection abort | `08ba3c4afde691881c224d75d5cb5a9b38079f385a584f5bcb165ce629b13c4a` |
| Completed baseline comparison | `fa30d1fa2fc4d67e39db9e91cfdd5a5c0992c21af4068484dc630836fd903902` |
| Baseline containment | `b128a60453b5cdedd29fe3f2fe45b3a4083591d9bbfdf04b4fed699a4037e01a` |
| Original workspace test failure and matching build | `c538505ae80e8bffde66a71c7c42cb2b1458890dfe0fdce1bc6f104e5a418056` |
| Source-bound build and passing workspace repeat | `712a1cbe58344e08ca4309c1d7deead05beca873cc44a0f4ebb20ee68cf001d9` |
| Candidate comparison and durable recovery | `dd48f4c0a562c669af936e539bf4f4fbf3784a993cd37929559cb6a17356fc5d` |
| Candidate containment | `91961af59f93b2f03aae3dd52e904c998172821b663022548620224ffb4c7d1d` |
| Closing host audit | `9ee6b9927bc7d0f1f5753a8406d818be0e7aa87edafeb66f837581c886acfa53` |
| Firewall and registry observations | `b990a34280f7e14c0f3fba56fa578d8b2ac7801a14f576c388fb9adb36eee828` |

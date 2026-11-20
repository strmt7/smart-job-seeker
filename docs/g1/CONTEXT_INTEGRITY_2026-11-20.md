# Local model context integrity

20 November 2026 · [Local model qualification](../../.agents/skills/local-model-qualification/SKILL.md) · [Stable release plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

## Size the window from native evidence

The employment replay that stopped at the 1,200-second deadline recorded
26 native generation stops. The largest recorded sequence was 1,843
tokens. The successful longer replay recorded 39 stops with a largest
sequence of 1,806 tokens. Both used the admitted 16,384-token context.
Both native traces reported zero truncations. The longer allowance and
verified role recovery enabled completion within the existing window.
[Employment replay](REPEATED_ITEM_PAGES_2026-11-20.md)

The managed Qwen default remains 16,384 tokens for this candidate. The
separate Q8 allocation experiment demonstrated short-response capacity
at 262,144 tokens. Long-document accuracy, effective memory headroom and
admission across consumers still need qualification. [256k context assessment](QWEN_256K_CONTEXT_2026-11-17.md)

## Preserve context through rendering and generation

The Ollama adapter sets `truncate: false` and `shift: false` for text,
structured and visual generation, capability checks and model preload.
This makes input preservation explicit and keeps preload and generation
consistent. A runtime that cannot fit the request must return the native
failure. Existing validation still requires a complete response and
keeps the original record available for review. [Ollama 0.40.16 request types](https://github.com/ollama/ollama/blob/v0.40.16/api/types.go) · [Generate handler](https://github.com/ollama/ollama/blob/v0.40.16/server/routes.go)

An owned Ollama 0.40.16 probe used the same Qwen model and context as the
rehearsal. It completed structured arithmetic and transcribed the heading
from a bound fictional form image. Both responses had a natural stop and
separate `xhigh` thinking. The oversized request contained 24,637 native
tokens. It returned HTTP 400 in 0.099 seconds and identified the 16,384-token
window in its refusal. The original context and model remained reported
after the refusal. No answer from a shortened prompt was graded.

The compiled app also used the flags during the verified contact-to-account
handoff. All five retained image requests carried `truncate: false`,
`shift: false` and `xhigh`. Each reached a natural stop. The text planner
retained its native completion receipt and the independent oracle verified
the contact field, archived page advance and manual stop together.
[Managed handoff](MANUAL_HANDOFF_AFTER_PROGRESS_2026-11-20.md)

The probe took 36.144 seconds and sampled at least 14,236,491,776 bytes of
available host RAM. Its immediate post-wait native PID and listener
observations still showed the private engine. A separate identity-bound
check confirmed the process gone and the port empty. The shared model
list stayed empty. Preserve both teardown observations when checking
future probes.

## Compact checked history choices before inference

A selected history request previously serialized every option in a
dropdown or radio group. The form already evaluates each saved component
against the actual choices and excludes ambiguous matches. The prompt
now uses those available component keys for choice controls. Exact saved
values, date precision, field labels and other control metadata are
retained. The proposed key still resolves locally to the uniquely
matched visible value and its original checked source.

The regression uses 350 unrelated choices and one exact saved employer
match. The old control JSON alone exceeds the whole prompt budget. The
revised prompt fits and produces the displayed employer spelling and the
unchanged year-month on the same request. Existing ambiguity and
wrong-subject tests continue to require review.

## Private evidence

The raw native context report is in
`target/employment-long-budget-a8d9569f/strict-context/` with SHA-256
`9c0bb5afa8d8ecd33f30ea165764d9e184e630b5bac2c23a79d1e6283922e213`.
Pinned runtime source and API documentation captures are retained in the
same checkpoint directory. The report stores the diagnostic result with
the exact runtime version, model and memory budget.

The final Windows workspace passed 1,506 tests with 645 opt-in tests
excluded. The focused native browser and Ashby checks, warnings-denied
Clippy, formatting and the debug build passed. The closing audit found
33,974,300,672 bytes available and no remaining task processes, registered
services or tasks, resident models or isolated browser profiles. None of
the 16 firewall records was an event-2099 rule edit.

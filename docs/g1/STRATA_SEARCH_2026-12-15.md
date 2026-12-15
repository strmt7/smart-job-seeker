# Qwen4 search planning on Strata

On 15 December 2026 the Windows app generated local search suggestions in
**9 of 9** completed Strata trials across five fictional profiles. This is
development evidence for R07. R02 remains open. No search phrases went to
public providers, no employer pages were opened and no applications or email
were sent. No ranking or form completion rate follows from these trials.

## What ran

The [development setup](../RUNTIME_SETUP.md#strata-search-planning) uses the
[Qwen4 Compact pack](https://huggingface.co/nokeepai/Qwen4-35B-A3B-Unbound-Strata/tree/f8dbaf25e718a8d18cd386de8bc4e103eba79b3e)
and Strata 0.1.79 HIP on one RX 9070 XT. The engine is selected separately from
the [upstream protocol source](https://github.com/Niko1221/Strata/blob/v0.2.30/engine/src/q4lite/q4_serve.hpp).
The adapter verifies the manifest, engine files, Compact weights, Q4 PLE and
tokenizer against the [pinned inventory](../../apps/web_app/src/strata_runtime.py).
The single-turn renderer requests xhigh effort. It requires a separate nonempty
reasoning segment, end token, native stop and complete structured answer.
Reasoning presence does not measure reasoning quality.

```mermaid
sequenceDiagram
    participant UI as Search workspace
    participant App as Rust planner
    participant DB as Local workspace
    participant W as Private worker
    participant Q as Strata HIP
    UI->>App: Start local plan
    App->>DB: Snapshot profile and reviewed facts
    DB-->>App: Inputs, coverage and digest
    App->>W: Owned Job, bounded prompt, local asset paths
    W->>W: Check inventory, memory and tokenizer
    W->>Q: Private pipes, 32768 context, int8 KV, mmap PLE
    Q-->>W: Ordered tokens, stop and timing
    W->>Q: Quit and wait for exit
    W-->>App: Structured phrases and runtime evidence
    App->>App: Validate content and privacy, prioritize distinct terms
    UI->>App: Poll exact task
    App->>DB: Recheck current input digest
    alt Inputs changed
        App-->>UI: Stale, withhold phrases
    else Inputs match
        App-->>UI: Suggestions for review and runtime identity
    end
```

The worker uses a 16 GiB Job and one sequence. The application samples WDDM
dedicated usage and checks for at least 1 GiB remaining. The engine receives
a reserve of baseline dedicated MiB rounded up plus 2,304 MiB. The worker
checks free physical RAM and commit before loading and at half-second intervals
during native execution. Across these runs minimum sampled free RAM was 28.04 GiB
and maximum sampled adapter usage was 14.05 GiB. Adapter totals include other
clients. Sampling can miss transient peaks.

## Observations

Each row used a fresh SQLCipher workspace and the compiled application's
search-plan start, status and freshness routes. Time in seconds includes
worker startup, file checks, app lifetime and teardown inside the supervisor.
It excludes tokenizer environment provisioning. Native tokens per second use
`(tokens - 1) * 1000 / decode_ms`. Prompt processing is separate. Generation
used temperature zero, a 4,096-token output budget and short inputs.

| Build | Profile | Phrases | Tokens | Decode ms | Tokens/s | Seconds |
|---|---|---:|---:|---:|---:|---:|
| A | Backend | 10 | 550 | 9917.9 | 55.35 | 42.532 |
| A | Laboratory | 9 | 499 | 8653.1 | 57.55 | 35.932 |
| A | Dispatch | 10 | 454 | 7918.8 | 57.21 | 36.102 |
| B | Laboratory | 6 | 536 | 9242.4 | 57.89 | 38.809 |
| B | Backend | 5 | 1329 | 22638.6 | 58.66 | 49.743 |
| B | Dispatch | 8 | 456 | 8053.3 | 56.50 | 36.520 |
| C | Print | 7 | 897 | 16075.0 | 55.74 | 46.907 |
| C | Travel | 5 | 667 | 11682.5 | 57.01 | 42.044 |
| C | Laboratory, lifecycle | 6 | 536 | 9652.1 | 55.43 | 39.882 |

Builds from the working tree based on `552261ab1a454af4765939924cfafc3c17034f5b`
had these Windows executable SHA-256 values.

- A, first Strata prompt — `d9b6b5b05f5b9f00642e6ffa6b3bbc65167225578760305ccc7ec676b6a6891d`
- B, distinct search angles — `cb7f956ff415f7d9c54c215200113c2ef64e678355901a44090935075ef629e7`
- C, bounded inventory traversal — `c8b62b8bd314c565ad3c954012d1276a9470a0d1f721d1bb0eaa3b8070e51722`

A separate earlier Qwen3.8 27B Vulkan trial generated 1,743 tokens in
200,731.242 ms on the backend profile. Model, runtime, context, prompt and host
conditions varied. This cannot isolate a speedup due to any single change.

All Strata trials passed case-specific lexical checks for required terms,
listed unsupported terms, exact duplicates and selected private markers.
The three repeated profiles went from 29 phrases to 19. Laboratory suggestions
added sample preparation and results logging. Broad software engineering,
generic reservation work and near-duplicate dispatch wording remained. Count
reduction alone does not establish better recall or relevance.

Build C installed the locked tokenizer in a new private environment for print
and reused it for travel. The laboratory lifecycle test cancelled an additional
start, observed cancellation without output, restarted successfully and got
the same six phrases as B. Adding a new fact invalidated the retained result.
Each completed trial recorded a normal app exit, closed workspace listener and
removed supervisor scratch. Cancellation mid-decode and long-context pressure
remain untested.

## Reproduce and evaluate

Run [the probe](../../tools/qualify_search_model.py) with each of
`--case backend`, `lab`, `logistics`, `print` and `travel`. Add `--lifecycle` to
test cancellation, restart and stale inputs. Retain the private reports under
`target`. Do not commit machine paths, personal data or raw model output.

`py -3.13 -B tools/train_search_preferences.py` fits an offline pairwise
logistic ranker on 2,592 synthetic comparisons from 16 job families. The
training data SHA-256 was
`5260f4243249fe3cf022e5e941bba121edc523f722f9f3a0e7e63cdb1a4ff0aa`.
All 486 same-generator contrasts from six other families ranked correctly.
Adding explicit exclusion examples improved eight manually constructed
development contrasts from 5 to 7 correct. Automotive repair versus vehicle
sales still failed. These contrasts informed iteration and cannot measure
generalization. The ranker does not change application results or Qwen weights.
The inference pack provides no demonstrated training path. Test a compatible
adapter on independent, consented data before any model promotion.

See the [next evaluation and migration decisions](../architecture/IMPLEMENTATION_2026-11-21.md#model-and-discovery-revision-15-december-2026).

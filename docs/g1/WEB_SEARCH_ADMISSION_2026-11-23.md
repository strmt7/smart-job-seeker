# Web search during encrypted workspace contention

23 November 2026 · Windows x64

Web search attaches to the ready workspace with a no-wait connection. The
check applies before SQLCipher verifies the key and reads the schema. An
admitted batch commits its plan and prior page receipts together before its
worker can contact the provider. If a competing writer blocks admission, the
API returns HTTP 503 with `workspace_busy` and keeps the previous run intact.
Once admitted, the worker can wait up to five seconds per SQLite contention
event when it saves page receipts or the provider's retry schedule.

## Compiled Windows comparison

The headless app used a fresh encrypted workspace, a loopback search provider
and a separate SQLCipher 4.20.0 process holding a rollback-journal transaction.
Each comparison started the batch request 200 ms before the two status
requests. The table gives one observation per build. All provider results were
fictional and no application forms were opened.

| Observation during an immediate write transaction | Baseline `fa3ddabd` | Candidate |
| --- | ---: | ---: |
| Responses received before the lock was released | 0 of 3 | 3 of 3 |
| Batch start | 200 in 3,406.637 ms | 503 in 97.194 ms |
| Storage status | 200 in 3,206.501 ms | 200 in 24.109 ms |
| Workspace status | 200 in 3,206.014 ms | 200 in 38.697 ms |

The refused batch made no provider request and the preceding durable run
remained readable. An exclusive write transaction also refused batch and
quick-search admission. Workspace status remained available in 21.117 ms.

The supervisor then held an in-flight provider response and acquired an
exclusive write lock. Stop returned in 27.522 ms. After both holds were
released, the run recorded two pages and a cancelled outcome. On reopening
the workspace, an explicit retry retained those two receipts and fetched only
page three. In a separate quick search, a provider rate-limit response saved
its retry schedule after database release while storage status remained
responsive in 16.118 ms. The next start returned the saved deferral without
recontacting the provider.

The supervisor deliberately terminated an owned app during its second
provider request. An initial probe verified process exit and caught the
listener still present in the immediate TCP snapshot. The repeated probe
verified that the listener was gone within 41.980 ms of observing process
exit. Reopening recovered the first committed page and reported the run as
interrupted. The provider observed a reset on the connection that was
deliberately terminated.

## Build and host observations

The Windows build, warnings-denied Clippy and workspace tests passed with
1,552 passed and 666 ignored. The candidate fixture observed a sampled
minimum of 30.47 GiB available RAM. All owned Jobs drained. The final audit
observed 31.80 GiB available RAM with no matching processes, startup entries,
scheduled tasks or resident Ollama model. The service query was unavailable.
The read-only registry fallback found no match among 889 readable image paths
and 241 service DLL paths, with four inaccessible keys. The two new firewall
records belonged to the existing CrowdSec firewall bouncer.

Long-running requests, sustained mixed load and transport saturation still
need qualification. [Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private evidence | SHA-256 |
| --- | --- |
| Baseline comparison | `b23b89cd4acab5c72db624c32cd57352fc983e6a8e9ceb074be31851ca097d4c` |
| Immediate listener observation after forced exit | `8cf6b3968b299197a150a8655bfcf1aa02c8a02f46146b3e4cc3683e76f7d714` |
| Source-bound Windows checks | `1c0d16fce97b3934c75dce15029b54b85691f64a5150bf8f030c954ae6cec935` |
| Candidate comparison and restart recovery | `f80f3d3f4bf5fff16899697405080cab4caed9bb76c6d18e6bb32b1ac751489e` |
| Baseline containment | `c0902a48d2b3f7616fd2cbc2d673305efe306e036068030ec772c02c9487b414` |
| Candidate containment | `62c368ec85eecb1c19576fadfcbd09b918995199fd34df2adda0fd123a6475ff` |
| Closing host audit | `21bb6f147d9393ed72f4ecc9aa4c42c3d30c1835d07439048ea6a98b60e7aac6` |
| Firewall and registry observations | `5575cf13f558e9b60d3dd2803199ba1b21a758c9447b5b12a0c4140404ee362f` |

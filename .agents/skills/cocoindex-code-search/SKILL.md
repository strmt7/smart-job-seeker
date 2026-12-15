---
name: cocoindex-code-search
description: Route broad repository searches through a local source-bound index, then verify the live source.
---

# CocoIndex Code search

Before broad or conceptual repository navigation, use the local adapter. Try an existing
fresh search first. Install only for missing tooling and refresh only the required index.
Use repeated `--prefix` options for a known subsystem in this checkout as well. A small
scope avoids invalidation by unrelated changes. Expand for cross-cutting questions.
Wait for the snapshot to finish before changing files in its scope.

```powershell
py -3.13 -B tools/cocoindex_agent_search.py install
py -3.13 -B tools/cocoindex_agent_search.py index
py -3.13 -B tools/cocoindex_agent_search.py search --limit 5 --locations-only "question"
```

Installation and indexing are explicit and can download a model. Indexing uses
tracked source bytes, including edits, and keeps its private mirror and receipts
outside the checkout. It rejects stale indexes, concurrent operations and
secret-like tracked paths. Search only with non-sensitive queries. A receipt
records the source digest, query digest and actual result. Omit `--locations-only`
when excerpts would help. Confirm every candidate
with exact `rg` and direct reads. Use `rg` directly for exact names and small
known scopes. The application index excludes `third_party/` to avoid embedding
large upstream amalgamations. Verify vendored dependency bytes separately with
`python tools/verify_sqlite_vendor.py` and use exact paths for their inspection;
the semantic index does not claim coverage of those files.
Wildcard `--path` filters are not supported by this adapter. Route with a normal
semantic search, then verify exact live paths/symbols with bounded `rg` reads.
Never overwrite another repository's registration or cache.
For authorized read-only cross-repository review, use `--repo <absolute-git-root>`
and repeated `--prefix <exact-tracked-file-or-directory>` before `index` and
`search`. Use identical prefixes for both. Each root/scope has a separate external
mirror, lock, index and receipt; the source checkout and its provider registrations
stay untouched. Receipts describe the selected tracked scope, not the whole repo
or its untracked unfinished files. Start with the catalog/index files and expand
only to relevant candidates; do not rebuild another task's index.
Diagnose and disclose failures; continue only independent work until restored.
The installer pins the direct CocoIndex version; its transitive dependencies are
not hash-locked, so do not claim a verified reproducible installation.

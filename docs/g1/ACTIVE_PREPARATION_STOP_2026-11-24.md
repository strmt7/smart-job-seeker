# Recover and stop an active preparation

24 November 2026 · Windows x64

The compiled app restored the active preparation when the workspace tab
reloaded. The selected job showed the same saved page, résumé and visual check
as before reload. Stop reached that run and recorded the cancelled outcome.
The app kept the saved page and left the workspace with no pending cleanup.

## Qualification

`tools/qualify_preparation_ui.py` seeded a private encrypted workspace with
a fictional listing, an archived application page and one PDF with a linked
visual-check record. The controller used the compiled app and packaged headless
Chromium over a private pipe. No employer or candidate account was involved.

1. The browser selected the listing, opened **Prepare application** and chose
   the checked PDF. The worker reported the rehearsal phase.
2. The browser reloaded the workspace and reopened the listing. The interface
   and active-task response identified the same source and document selection.
3. **Stop preparation** returned a cancellation acknowledgement. The saved
   outcome was cancelled and recorded the same source inventory and candidate
   snapshot. The previous saved page remained current.
4. Pending cleanup cleared. The browser reported zero page errors and zero
   external requests. The app exited normally. The compiled run took 12.09
   seconds.

The earlier run reached the same Stop request and exposed a recovery error.
Running the scoped worker with the qualification profile reproduced Windows
known-folder failure. With the normal Windows profile mapping and the same
isolated application storage, the worker returned valid recovery evidence.
The corrected controller preserves Windows' folder mapping and keeps the
workspace and runtime fixtures isolated.

This check covers active-run recovery after tab reload and cancellation before
completion. Abrupt app termination and restart during a populated, model-driven
preparation remain separate checks.

| Private artifact | SHA-256 |
| --- | --- |
| Browser and attempt result | `40599dc5d61ab6ba5d0b82f0c20385494a013bbedc8206ef7bacad875515483c` |
| Qualification receipt | `738fd22d6b897911ca23073abb7fca03fdc99f479a94425178942beba4da6746` |

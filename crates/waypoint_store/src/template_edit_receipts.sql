CREATE TABLE template_edit_receipts (
    publication_id INTEGER PRIMARY KEY,
    task_id TEXT NOT NULL UNIQUE CHECK(length(task_id) BETWEEN 1 AND 64),
    pdf_id TEXT NOT NULL UNIQUE REFERENCES documents(id) ON DELETE CASCADE,
    pending_archive INTEGER NOT NULL CHECK(pending_archive IN (0, 1)),
    outcome BLOB NOT NULL CHECK(length(outcome) > 0),
    sealed INTEGER NOT NULL CHECK(sealed IN (0, 1))
) STRICT;

CREATE INDEX template_edit_pending ON template_edit_receipts(pending_archive)
WHERE pending_archive = 1;

UPDATE meta SET value='74' WHERE key='schema_version';

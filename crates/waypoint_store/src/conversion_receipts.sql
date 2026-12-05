CREATE TABLE conversion_receipts (
    task_id TEXT PRIMARY KEY CHECK(length(task_id) BETWEEN 1 AND 64),
    source_document_id TEXT NOT NULL CHECK(length(source_document_id) > 0),
    pdf_id TEXT NOT NULL UNIQUE REFERENCES documents(id) ON DELETE CASCADE,
    outcome BLOB NOT NULL CHECK(length(outcome) > 0),
    sealed INTEGER NOT NULL CHECK(sealed IN (0, 1))
) STRICT;

UPDATE meta SET value='75' WHERE key='schema_version';

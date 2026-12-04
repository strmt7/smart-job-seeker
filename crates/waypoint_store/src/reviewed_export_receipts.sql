CREATE TABLE reviewed_export_receipts (
    task_id TEXT PRIMARY KEY CHECK(length(task_id) = 41),
    request_hash TEXT NOT NULL CHECK(length(request_hash) = 64),
    job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    document_id TEXT NOT NULL UNIQUE REFERENCES documents(id) ON DELETE CASCADE,
    provenance_available INTEGER NOT NULL CHECK(provenance_available IN (0, 1)),
    outcome BLOB NOT NULL CHECK(length(outcome) > 0),
    sealed INTEGER NOT NULL CHECK(sealed IN (0, 1))
) STRICT, WITHOUT ROWID;

UPDATE meta SET value='73' WHERE key='schema_version';

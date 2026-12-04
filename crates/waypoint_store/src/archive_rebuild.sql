CREATE TABLE archive_history_rebuilds(
  job_id TEXT PRIMARY KEY NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  membership TEXT NOT NULL,
  baseline TEXT,
  last_id TEXT NOT NULL,
  scanned INTEGER NOT NULL CHECK(scanned > 0),
  unreadable INTEGER NOT NULL CHECK(unreadable >= 0),
  revision TEXT
) STRICT, WITHOUT ROWID;

CREATE TABLE archive_history_staged_entries(
  job_id TEXT NOT NULL REFERENCES archive_history_rebuilds(job_id) ON DELETE CASCADE,
  attempt_id TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  PRIMARY KEY(job_id,attempt_id)
) STRICT, WITHOUT ROWID;

UPDATE meta SET value='72' WHERE key='schema_version';

CREATE TABLE greenhouse_posting_ids(
  job_id TEXT PRIMARY KEY REFERENCES jobs(id) ON DELETE CASCADE,
  listing_url TEXT NOT NULL,
  board TEXT NOT NULL,
  posting_id TEXT NOT NULL,
  internal_job_id TEXT NOT NULL
);

CREATE TRIGGER greenhouse_posting_ids_added AFTER INSERT ON greenhouse_posting_ids
BEGIN
  UPDATE possible_duplicates SET revision=revision+1
  WHERE job_a=NEW.job_id OR job_b=NEW.job_id;
END;

CREATE TRIGGER greenhouse_posting_ids_changed AFTER UPDATE ON greenhouse_posting_ids
BEGIN
  UPDATE possible_duplicates SET revision=revision+1
  WHERE job_a=NEW.job_id OR job_b=NEW.job_id;
END;

CREATE TRIGGER greenhouse_posting_ids_removed AFTER DELETE ON greenhouse_posting_ids
BEGIN
  UPDATE possible_duplicates SET revision=revision+1
  WHERE job_a=OLD.job_id OR job_b=OLD.job_id;
END;

UPDATE meta SET value='67' WHERE key='schema_version';

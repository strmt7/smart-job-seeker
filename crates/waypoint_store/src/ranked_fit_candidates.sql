ALTER TABLE ranked_generation ADD COLUMN fit_membership_revision INTEGER NOT NULL DEFAULT 0;

CREATE TRIGGER ranked_fit_stage_changed AFTER UPDATE OF state ON jobs
WHEN (OLD.state IN ('"discovered"','"shortlisted"','"prepared"'))
  <> (NEW.state IN ('"discovered"','"shortlisted"','"prepared"'))
BEGIN
  UPDATE ranked_generation SET fit_membership_revision=fit_membership_revision+1;
END;

UPDATE meta SET value='70' WHERE key='schema_version';

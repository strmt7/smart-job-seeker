-- Rebuildable ranking positions. The saved listings still own their details.
CREATE TABLE ranked_generation (
  id INTEGER PRIMARY KEY CHECK(id=1),
  order_revision INTEGER NOT NULL,
  membership_revision INTEGER NOT NULL,
  published_key TEXT,
  publication_id TEXT
) STRICT;
INSERT INTO ranked_generation VALUES (1, 0, 0, NULL, NULL);
CREATE TABLE ranked_positions (
  position INTEGER PRIMARY KEY,
  job_id TEXT NOT NULL UNIQUE,
  excluded INTEGER NOT NULL CHECK(excluded IN (0,1)),
  search_text TEXT NOT NULL
) STRICT;

CREATE TRIGGER ranked_job_added AFTER INSERT ON jobs BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_job_removed AFTER DELETE ON jobs BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_job_changed
AFTER UPDATE OF id,title,employer,location,canonical_url,content_hash,last_seen,remote,source,requisition_id ON jobs
WHEN NEW.id IS NOT OLD.id OR NEW.title IS NOT OLD.title OR NEW.employer IS NOT OLD.employer
  OR NEW.location IS NOT OLD.location OR NEW.canonical_url IS NOT OLD.canonical_url
  OR NEW.content_hash IS NOT OLD.content_hash OR NEW.last_seen IS NOT OLD.last_seen
  OR NEW.remote IS NOT OLD.remote OR NEW.source IS NOT OLD.source
  OR NEW.requisition_id IS NOT OLD.requisition_id
BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_description_added AFTER INSERT ON job_descriptions
WHEN NEW.content IS NOT NULL AND NEW.content <> '' BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_description_changed AFTER UPDATE OF job_id,content ON job_descriptions
WHEN NEW.job_id IS NOT OLD.job_id OR COALESCE(NEW.content,'') <> COALESCE(OLD.content,'') BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_description_removed AFTER DELETE ON job_descriptions
WHEN OLD.content IS NOT NULL AND OLD.content <> '' BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_remote_added AFTER INSERT ON job_remote_evidence BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_remote_changed AFTER UPDATE ON job_remote_evidence
WHEN NEW.job_id IS NOT OLD.job_id OR NEW.content_hash IS NOT OLD.content_hash
  OR NEW.remote IS NOT OLD.remote OR NEW.needs_review IS NOT OLD.needs_review
BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;
CREATE TRIGGER ranked_remote_removed AFTER DELETE ON job_remote_evidence BEGIN
  UPDATE ranked_generation SET order_revision=order_revision+1;
END;

CREATE TRIGGER ranked_archived AFTER INSERT ON job_visibility WHEN NEW.archived=1 BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_archive_changed AFTER UPDATE OF job_id,archived ON job_visibility
WHEN NEW.archived IS NOT OLD.archived OR (NEW.archived=1 AND NEW.job_id IS NOT OLD.job_id) BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_archive_removed AFTER DELETE ON job_visibility WHEN OLD.archived=1 BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_availability_added AFTER INSERT ON jobicy_observations WHEN NEW.status<>'open' BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_availability_changed AFTER UPDATE OF job_id,listing_url,status ON jobicy_observations
WHEN (NEW.status<>'open') <> (OLD.status<>'open') OR
  (NEW.status<>'open' AND (NEW.job_id IS NOT OLD.job_id OR NEW.listing_url IS NOT OLD.listing_url))
BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_availability_removed AFTER DELETE ON jobicy_observations WHEN OLD.status<>'open' BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_review_added AFTER INSERT ON manual_reviews BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_review_moved AFTER UPDATE OF job_id ON manual_reviews WHEN NEW.job_id IS NOT OLD.job_id BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;
CREATE TRIGGER ranked_review_removed AFTER DELETE ON manual_reviews BEGIN
  UPDATE ranked_generation SET membership_revision=membership_revision+1;
END;

UPDATE meta SET value='66' WHERE key='schema_version';

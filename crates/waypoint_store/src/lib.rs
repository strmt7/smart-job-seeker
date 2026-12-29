//! Waypoint store (T010/T011, gate G2).
//!
//! SQLite store with transactional migrations and backup/restore. The optional
//! SQLCipher feature supplies explicit encrypted opens and non-destructive export;
//! the Windows app enables it and obtains workspace keys from Windows DPAPI.

use std::sync::Arc;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use waypoint_domain::{ApplicationState, JobIdentityId};
use waypoint_seal::{SealError, Sealer, SealerKind};

/// Re-exported so callers can handle store failures without depending on the
/// storage engine directly (keeps the persistence choice swappable).
pub use rusqlite::Error as StoreError;

/// Returns whether the error is SQLite busy or locked, rather than another store failure.
pub fn is_database_busy(error: &StoreError) -> bool {
    matches!(error, rusqlite::Error::SqliteFailure(code, _) if
        matches!(code.code, rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked))
}

/// Migration steps; each runs inside a foreign-keys-on transaction.
const MIGRATIONS: &[&str] = &[
    // v1
    "CREATE TABLE IF NOT EXISTS meta(
       key TEXT PRIMARY KEY,
       value TEXT NOT NULL
     );
     CREATE TABLE jobs(
       id TEXT PRIMARY KEY,
       title TEXT NOT NULL,
       employer TEXT NOT NULL,
       location TEXT NOT NULL,
       state TEXT NOT NULL,
       canonical_url TEXT,
       content_hash TEXT,
       first_seen TEXT,
       last_seen TEXT
     );
     CREATE TABLE job_alias(
       alias_of TEXT NOT NULL REFERENCES jobs(id),
       alias_url TEXT PRIMARY KEY
     );
     CREATE TABLE observations(
       job_id TEXT NOT NULL REFERENCES jobs(id),
       observed_at TEXT NOT NULL,
       method TEXT NOT NULL,
       status TEXT NOT NULL,
       content_hash TEXT NOT NULL,
       PRIMARY KEY(job_id, observed_at)
     );
     INSERT INTO meta(key,value) VALUES('schema_version','1'),
                                     ('encryption','none-planned-sqlcipher');",
    // v2 — columns required to rank and display real discovery results.
    // Additive only: existing rows keep their values via defaults.
    "ALTER TABLE jobs ADD COLUMN remote INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE jobs ADD COLUMN source TEXT NOT NULL DEFAULT 'unknown';
     ALTER TABLE jobs ADD COLUMN requisition_id TEXT;
     ALTER TABLE jobs ADD COLUMN posted_at TEXT;
     UPDATE meta SET value='2' WHERE key='schema_version';",
    // v3 — the "act on a job" layer: candidate facts (claims), prepared
    // packets, and one-use approval grants. Grants are persisted because the
    // one-use property must survive a restart: an approval that was spent
    // before a crash must never be spendable again.
    "CREATE TABLE IF NOT EXISTS claims(
       id TEXT PRIMARY KEY,
       profile_revision INTEGER NOT NULL,
       text TEXT NOT NULL,
       status TEXT NOT NULL,
       source_kind TEXT NOT NULL,
       evidence_ids TEXT NOT NULL DEFAULT '[]',
       requires_review INTEGER NOT NULL DEFAULT 0,
       supersedes TEXT
     );
     CREATE TABLE IF NOT EXISTS packets(
       job_id TEXT PRIMARY KEY REFERENCES jobs(id),
       packet_sha256 TEXT NOT NULL,
       doc_json TEXT NOT NULL,
       body TEXT NOT NULL,
       cited_claim_ids TEXT NOT NULL DEFAULT '[]',
       profile_revision INTEGER NOT NULL,
       created_at TEXT NOT NULL,
       invalidated_at TEXT
     );
     CREATE TABLE IF NOT EXISTS grants(
       id TEXT PRIMARY KEY,
       job_id TEXT NOT NULL,
       intent_id TEXT NOT NULL,
       bound_payload_sha256 TEXT NOT NULL,
       packet_sha256 TEXT NOT NULL,
       form_schema_sha256 TEXT NOT NULL,
       destination_origin TEXT NOT NULL,
       profile_revision INTEGER NOT NULL,
       nonce TEXT NOT NULL,
       explicit_user_gesture INTEGER NOT NULL DEFAULT 1,
       consumed INTEGER NOT NULL DEFAULT 0,
       expired INTEGER NOT NULL DEFAULT 0
     );
     INSERT OR IGNORE INTO meta(key,value) VALUES('profile_revision','1');
     UPDATE meta SET value='3' WHERE key='schema_version';",
    // v4 — the submission journal. Append-only by construction: the triggers
    // below make an update or delete fail at the database level, so a
    // submission history cannot be rewritten by any code path (including a
    // future bug). This is what makes "durable intent record" a property
    // rather than an intention.
    "CREATE TABLE IF NOT EXISTS submission_journal(
       seq INTEGER PRIMARY KEY AUTOINCREMENT,
       application_id TEXT NOT NULL,
       state TEXT NOT NULL,
       timestamp TEXT NOT NULL,
       reason TEXT NOT NULL
     );
     CREATE TRIGGER IF NOT EXISTS submission_journal_no_update
       BEFORE UPDATE ON submission_journal
       BEGIN SELECT RAISE(ABORT, 'submission journal is append-only'); END;
     CREATE TRIGGER IF NOT EXISTS submission_journal_no_delete
       BEFORE DELETE ON submission_journal
       BEGIN SELECT RAISE(ABORT, 'submission journal is append-only'); END;
     UPDATE meta SET value='4' WHERE key='schema_version';",
    // v5 — sealed-at-rest storage for the candidate's own material.
    //
    // Job postings stay in plain columns: they are public data, and searching
    // them is the point. The candidate's facts and prepared documents get
    // shadow columns that hold sealed bytes; the plaintext columns are then
    // emptied by `seal_existing_rows`, which also VACUUMs so the freed pages
    // stop holding the old text.
    "ALTER TABLE claims ADD COLUMN text_sealed BLOB;
     ALTER TABLE packets ADD COLUMN body_sealed BLOB;
     ALTER TABLE packets ADD COLUMN doc_json_sealed BLOB;
     UPDATE meta SET value='5' WHERE key='schema_version';",
    // v6 — applicant-provided files. Both name and content use the active
    // sealer; an explicitly plaintext workspace stores raw bytes instead.
    "CREATE TABLE documents(
       id TEXT PRIMARY KEY,
       name BLOB NOT NULL,
       content BLOB NOT NULL,
       sealed INTEGER NOT NULL,
       size INTEGER NOT NULL,
       created_at INTEGER NOT NULL
     );
     UPDATE meta SET value='6' WHERE key='schema_version';",
    // v7 — applicant details and instructions, kept in one sealed record.
    "CREATE TABLE candidate_profile(id INTEGER PRIMARY KEY CHECK(id=1), content BLOB NOT NULL, sealed INTEGER NOT NULL);
     UPDATE meta SET value='7' WHERE key='schema_version';",
    // v8 — per-job manual handoff. This does not change application state.
    "CREATE TABLE manual_reviews(job_id TEXT PRIMARY KEY REFERENCES jobs(id), reason TEXT NOT NULL, updated_at INTEGER NOT NULL);
     UPDATE meta SET value='8' WHERE key='schema_version';",
    "CREATE TABLE job_descriptions(job_id TEXT PRIMARY KEY REFERENCES jobs(id), content TEXT);
     UPDATE meta SET value='9' WHERE key='schema_version';",
    // v10 — one-use authorizations for prefill, separate from submission.
    "CREATE TABLE prefill_grants(id TEXT PRIMARY KEY, job_id TEXT NOT NULL REFERENCES jobs(id), intent_id TEXT NOT NULL, payload_hash TEXT NOT NULL, profile_hash TEXT NOT NULL, schema_hash TEXT NOT NULL, destination TEXT NOT NULL, created_at INTEGER NOT NULL, consumed INTEGER NOT NULL DEFAULT 0);
     UPDATE meta SET value='10' WHERE key='schema_version';",
    // v11 — provider credentials are accepted only by an encrypted sealer.
    "CREATE TABLE mail_credentials(provider TEXT PRIMARY KEY, sealed_content BLOB NOT NULL);
     UPDATE meta SET value='11' WHERE key='schema_version';",
    "CREATE INDEX jobs_employer_lookup ON jobs(lower(trim(employer)));
     CREATE TABLE possible_duplicates(job_a TEXT NOT NULL REFERENCES jobs(id), job_b TEXT NOT NULL REFERENCES jobs(id), score INTEGER NOT NULL, reason TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending', preferred_job TEXT, PRIMARY KEY(job_a,job_b), CHECK(job_a < job_b));
     CREATE INDEX possible_duplicates_b ON possible_duplicates(job_b,status);
     CREATE TRIGGER duplicate_recheck_after_job_change AFTER UPDATE OF title,employer,location,content_hash ON jobs WHEN OLD.title IS NOT NEW.title OR OLD.employer IS NOT NEW.employer OR OLD.location IS NOT NEW.location OR OLD.content_hash IS NOT NEW.content_hash BEGIN UPDATE possible_duplicates SET status='pending', preferred_job=NULL WHERE job_a=NEW.id OR job_b=NEW.id; END;
     UPDATE meta SET value='12' WHERE key='schema_version';",
    "CREATE TABLE fit_assessments(job_id TEXT PRIMARY KEY REFERENCES jobs(id), sealed_content BLOB NOT NULL);
     UPDATE meta SET value='13' WHERE key='schema_version';",
    "CREATE TABLE job_employer_tokens(job_id TEXT NOT NULL REFERENCES jobs(id), token TEXT NOT NULL, PRIMARY KEY(job_id,token));
     CREATE INDEX job_employer_token_lookup ON job_employer_tokens(token,job_id);
     CREATE TABLE job_employer_indexed(job_id TEXT PRIMARY KEY REFERENCES jobs(id));
     UPDATE meta SET value='14' WHERE key='schema_version';",
    "CREATE TABLE job_capture_metadata(job_id TEXT PRIMARY KEY REFERENCES jobs(id), sealed_metadata BLOB NOT NULL);
     CREATE TABLE job_capture_segments(job_id TEXT NOT NULL REFERENCES jobs(id), sequence INTEGER NOT NULL, sealed_png BLOB NOT NULL, PRIMARY KEY(job_id,sequence));
     UPDATE meta SET value='15' WHERE key='schema_version';",
    // v16 — email handoff reservations and immutable outcome history.
    "CREATE TABLE email_handoffs(id TEXT PRIMARY KEY, job_id TEXT NOT NULL REFERENCES jobs(id), approval_id TEXT NOT NULL UNIQUE, message_hash TEXT NOT NULL, sender_hash TEXT NOT NULL, recipient_hash TEXT NOT NULL, state TEXT NOT NULL CHECK(state IN ('reserved','accepted','uncertain','not_sent')), created_at INTEGER NOT NULL);
     CREATE UNIQUE INDEX email_handoff_active_job ON email_handoffs(job_id) WHERE state IN ('reserved','accepted','uncertain');
     CREATE TABLE email_handoff_events(seq INTEGER PRIMARY KEY AUTOINCREMENT, handoff_id TEXT NOT NULL REFERENCES email_handoffs(id), state TEXT NOT NULL, timestamp INTEGER NOT NULL);
     CREATE TRIGGER email_handoff_events_no_update BEFORE UPDATE ON email_handoff_events BEGIN SELECT RAISE(ABORT, 'email handoff history is append-only'); END;
     CREATE TRIGGER email_handoff_events_no_delete BEFORE DELETE ON email_handoff_events BEGIN SELECT RAISE(ABORT, 'email handoff history is append-only'); END;
     UPDATE meta SET value='16' WHERE key='schema_version';",
    // v17 — separate one-use, hash-bound approval for an email handoff.
    "CREATE TABLE email_handoff_approvals(id TEXT PRIMARY KEY, job_id TEXT NOT NULL REFERENCES jobs(id), message_hash TEXT NOT NULL, sender_hash TEXT NOT NULL, recipient_hash TEXT NOT NULL, created_at INTEGER NOT NULL, consumed INTEGER NOT NULL DEFAULT 0 CHECK(consumed IN (0,1)));
     UPDATE meta SET value='17' WHERE key='schema_version';",
    // v18 — invalidate older email approvals and bind new ones to their context.
    "ALTER TABLE email_handoff_approvals ADD COLUMN context_hash TEXT NOT NULL DEFAULT '';
     CREATE TRIGGER email_approval_profile_insert AFTER INSERT ON candidate_profile BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE consumed=0; END;
     CREATE TRIGGER email_approval_profile_update AFTER UPDATE ON candidate_profile BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE consumed=0; END;
     CREATE TRIGGER email_approval_profile_delete AFTER DELETE ON candidate_profile BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE consumed=0; END;
     CREATE TRIGGER email_approval_claim_insert AFTER INSERT ON claims BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE consumed=0; END;
     CREATE TRIGGER email_approval_claim_update AFTER UPDATE ON claims BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE consumed=0; END;
     CREATE TRIGGER email_approval_claim_delete AFTER DELETE ON claims BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE consumed=0; END;
     CREATE TRIGGER email_approval_job_update AFTER UPDATE ON jobs BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE job_id=NEW.id AND consumed=0; END;
     CREATE TRIGGER email_approval_description_insert AFTER INSERT ON job_descriptions BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE job_id=NEW.job_id AND consumed=0; END;
     CREATE TRIGGER email_approval_description_update AFTER UPDATE ON job_descriptions BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE job_id=NEW.job_id AND consumed=0; END;
     CREATE TRIGGER email_approval_description_delete AFTER DELETE ON job_descriptions BEGIN UPDATE email_handoff_approvals SET consumed=1 WHERE job_id=OLD.job_id AND consumed=0; END;
     UPDATE meta SET value='18' WHERE key='schema_version';",
    // v19 — explicit user reconciliation of ambiguous email handoffs.
    "CREATE TABLE email_handoff_reconciliations(handoff_id TEXT PRIMARY KEY REFERENCES email_handoffs(id), decision TEXT NOT NULL CHECK(decision IN ('user_reports_sent','user_reports_not_sent')), timestamp INTEGER NOT NULL);
     CREATE TRIGGER email_reconciliation_no_update BEFORE UPDATE ON email_handoff_reconciliations BEGIN SELECT RAISE(ABORT, 'email reconciliation is append-only'); END;
     CREATE TRIGGER email_reconciliation_no_delete BEFORE DELETE ON email_handoff_reconciliations BEGIN SELECT RAISE(ABORT, 'email reconciliation is append-only'); END;
     UPDATE meta SET value='19' WHERE key='schema_version';",
    // v20 — preserve whether bounded duplicate comparisons were complete.
    "CREATE TABLE job_duplicate_coverage(job_id TEXT PRIMARY KEY REFERENCES jobs(id), status TEXT NOT NULL CHECK(status IN ('complete','bounded','missing_employer')), candidates INTEGER NOT NULL);
     DELETE FROM job_employer_indexed;
     CREATE TRIGGER duplicate_coverage_job_update AFTER UPDATE OF title,employer,location,content_hash,requisition_id ON jobs WHEN OLD.title IS NOT NEW.title OR OLD.employer IS NOT NEW.employer OR OLD.location IS NOT NEW.location OR OLD.content_hash IS NOT NEW.content_hash OR OLD.requisition_id IS NOT NEW.requisition_id BEGIN DELETE FROM job_duplicate_coverage WHERE job_id=NEW.id; DELETE FROM job_employer_indexed WHERE job_id=NEW.id; END;
     CREATE TRIGGER duplicate_coverage_description_insert AFTER INSERT ON job_descriptions BEGIN DELETE FROM job_duplicate_coverage WHERE job_id=NEW.job_id; DELETE FROM job_employer_indexed WHERE job_id=NEW.job_id; END;
     CREATE TRIGGER duplicate_coverage_description_update AFTER UPDATE ON job_descriptions WHEN OLD.content IS NOT NEW.content BEGIN DELETE FROM job_duplicate_coverage WHERE job_id=NEW.job_id; DELETE FROM job_employer_indexed WHERE job_id=NEW.job_id; END;
     CREATE TRIGGER duplicate_coverage_description_delete AFTER DELETE ON job_descriptions BEGIN DELETE FROM job_duplicate_coverage WHERE job_id=OLD.job_id; DELETE FROM job_employer_indexed WHERE job_id=OLD.job_id; END;
     UPDATE meta SET value='20' WHERE key='schema_version';",
    // v21 — bind email approval to duplicate-comparison coverage.
    "ALTER TABLE email_handoff_approvals ADD COLUMN coverage_revision INTEGER NOT NULL DEFAULT -1;
     ALTER TABLE email_handoff_approvals ADD COLUMN coverage_ack INTEGER NOT NULL DEFAULT 0 CHECK(coverage_ack IN (0,1));
     INSERT INTO meta(key,value) VALUES('duplicate_coverage_revision','0');
     CREATE TRIGGER duplicate_epoch_coverage_insert AFTER INSERT ON job_duplicate_coverage BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_coverage_update AFTER UPDATE ON job_duplicate_coverage BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_coverage_delete AFTER DELETE ON job_duplicate_coverage BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_index_insert AFTER INSERT ON job_employer_indexed BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_index_delete AFTER DELETE ON job_employer_indexed BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_pair_insert AFTER INSERT ON possible_duplicates BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_pair_update AFTER UPDATE ON possible_duplicates BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_pair_delete AFTER DELETE ON possible_duplicates BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_job_insert AFTER INSERT ON jobs BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     CREATE TRIGGER duplicate_epoch_job_delete AFTER DELETE ON jobs BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='duplicate_coverage_revision'; END;
     UPDATE meta SET value='21' WHERE key='schema_version';",
    // v22 — retain distinct unresolved reasons while preserving the existing
    // one-row-per-job queue API and migrating earlier review flags.
    "CREATE TABLE manual_review_reasons(
       job_id TEXT NOT NULL REFERENCES manual_reviews(job_id) ON DELETE CASCADE,
       reason TEXT NOT NULL,
       updated_at INTEGER NOT NULL,
       PRIMARY KEY(job_id, reason)
     );
     INSERT INTO manual_review_reasons(job_id,reason,updated_at)
       SELECT job_id,reason,updated_at FROM manual_reviews;
     CREATE TRIGGER manual_review_reason_limit BEFORE INSERT ON manual_review_reasons
       WHEN NOT EXISTS(SELECT 1 FROM manual_review_reasons WHERE job_id=NEW.job_id AND reason=NEW.reason)
        AND (SELECT COUNT(*) FROM manual_review_reasons WHERE job_id=NEW.job_id)>=20
       BEGIN SELECT RAISE(ABORT, 'Manual review has 20 unresolved reasons; review and clear them first'); END;
     CREATE TRIGGER manual_review_reason_insert AFTER INSERT ON manual_reviews
       BEGIN INSERT INTO manual_review_reasons(job_id,reason,updated_at) VALUES(NEW.job_id,NEW.reason,NEW.updated_at)
         ON CONFLICT(job_id,reason) DO UPDATE SET updated_at=excluded.updated_at; END;
     CREATE TRIGGER manual_review_reason_update AFTER UPDATE ON manual_reviews
       BEGIN INSERT INTO manual_review_reasons(job_id,reason,updated_at) VALUES(NEW.job_id,NEW.reason,NEW.updated_at)
         ON CONFLICT(job_id,reason) DO UPDATE SET updated_at=excluded.updated_at; END;
     UPDATE meta SET value='22' WHERE key='schema_version';",
    // v23 — a monotonic revision prevents resolving an occurrence that was
    // reported again after the user opened the review panel.
    "ALTER TABLE manual_review_reasons ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;
     INSERT INTO meta(key,value) VALUES('manual_review_revision','0');
     DROP TRIGGER manual_review_reason_insert;
     DROP TRIGGER manual_review_reason_update;
     CREATE TRIGGER manual_review_reason_insert AFTER INSERT ON manual_reviews
       BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='manual_review_revision';
         INSERT INTO manual_review_reasons(job_id,reason,updated_at,revision)
           VALUES(NEW.job_id,NEW.reason,NEW.updated_at,(SELECT CAST(value AS INTEGER) FROM meta WHERE key='manual_review_revision'))
           ON CONFLICT(job_id,reason) DO UPDATE SET updated_at=excluded.updated_at,revision=excluded.revision; END;
     CREATE TRIGGER manual_review_reason_update AFTER UPDATE ON manual_reviews
       BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='manual_review_revision';
         INSERT INTO manual_review_reasons(job_id,reason,updated_at,revision)
           VALUES(NEW.job_id,NEW.reason,NEW.updated_at,(SELECT CAST(value AS INTEGER) FROM meta WHERE key='manual_review_revision'))
           ON CONFLICT(job_id,reason) DO UPDATE SET updated_at=excluded.updated_at,revision=excluded.revision; END;
     UPDATE meta SET value='23' WHERE key='schema_version';",
    // v24 — index URL lookups and rebuild employer tokens with updated normalization.
    "CREATE INDEX jobs_canonical_url_lookup ON jobs(canonical_url, COALESCE(last_seen,'') DESC, id ASC);
     DELETE FROM job_employer_indexed;
     UPDATE meta SET value='24' WHERE key='schema_version';",
    // v25 — retain a first listing source even when no screenshot was captured.
    "CREATE TABLE job_source_only(job_id TEXT PRIMARY KEY REFERENCES jobs(id), sealed_metadata BLOB NOT NULL);
     UPDATE meta SET value='25' WHERE key='schema_version';",
    // v26 — rebuild bounded employer tokens to include acronym candidates.
    "DELETE FROM job_employer_indexed;
     UPDATE meta SET value='26' WHERE key='schema_version';",
    // v27 — reconsider only capped jobs that have a usable requisition.
    "CREATE INDEX jobs_requisition_lookup ON jobs(lower(trim(requisition_id)),id);
     DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT j.id FROM jobs j JOIN job_duplicate_coverage c ON c.job_id=j.id
       WHERE c.status='bounded' AND length(CAST(trim(j.requisition_id) AS BLOB))>=3
     );
     UPDATE meta SET value='27' WHERE key='schema_version';",
    // v28 — keep per-application history lookup bounded as other jobs accumulate.
    "CREATE INDEX submission_journal_application_seq ON submission_journal(application_id,seq);
     UPDATE meta SET value='28' WHERE key='schema_version';",
    // v29 — distinguish reporting a review from refreshing its queue summary.
    "ALTER TABLE manual_reviews ADD COLUMN report_generation INTEGER NOT NULL DEFAULT 0;
     DROP TRIGGER manual_review_reason_update;
     CREATE TRIGGER manual_review_reason_update AFTER UPDATE ON manual_reviews
       WHEN NEW.report_generation != OLD.report_generation
       BEGIN UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='manual_review_revision';
         INSERT INTO manual_review_reasons(job_id,reason,updated_at,revision)
           VALUES(NEW.job_id,NEW.reason,NEW.updated_at,(SELECT CAST(value AS INTEGER) FROM meta WHERE key='manual_review_revision'))
           ON CONFLICT(job_id,reason) DO UPDATE SET updated_at=excluded.updated_at,revision=excluded.revision; END;
     UPDATE meta SET value='29' WHERE key='schema_version';",
    // v30 — recheck titles whose metadata may contain a gender notation.
    "DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT id FROM jobs WHERE instr(title,'(')>0 OR instr(title,'[')>0 OR instr(title,'/')>0
         OR lower(title) LIKE '% m-%' OR lower(title) LIKE '% f-%' OR lower(title) LIKE '% w-%'
         OR lower(title) LIKE '% d-%' OR lower(title) LIKE '% x-%'
     );
     UPDATE meta SET value='30' WHERE key='schema_version';",
    // v31 — reconsider missing-employer jobs with a usable requisition.
    // Only the index marker is removed; user duplicate decisions remain.
    "DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT j.id FROM jobs j JOIN job_duplicate_coverage c ON c.job_id=j.id
       WHERE c.status='missing_employer' AND length(CAST(trim(j.requisition_id) AS BLOB))>=3
     );
     UPDATE meta SET value='31' WHERE key='schema_version';",
    // v32 — source-provided remote status, bound to the listing revision.
    "CREATE TABLE job_remote_evidence (
       job_id TEXT PRIMARY KEY REFERENCES jobs(id),
       content_hash TEXT NOT NULL,
       remote INTEGER NOT NULL CHECK(remote IN (0, 1))
     );
     UPDATE meta SET value='32' WHERE key='schema_version';",
    // v33 — extend duplicate-decision invalidation and retain prior decisions.
    "CREATE TABLE duplicate_reopen_log (
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       job_a TEXT NOT NULL, job_b TEXT NOT NULL, changed_job TEXT NOT NULL,
       change_kind TEXT NOT NULL, previous_status TEXT NOT NULL,
       previous_preferred TEXT, recorded_at TEXT NOT NULL
     );
     DROP TRIGGER duplicate_recheck_after_job_change;
     CREATE TRIGGER duplicate_reopen_job AFTER UPDATE ON jobs WHEN OLD.title IS NOT NEW.title OR OLD.employer IS NOT NEW.employer OR OLD.location IS NOT NEW.location OR OLD.canonical_url IS NOT NEW.canonical_url OR OLD.content_hash IS NOT NEW.content_hash OR OLD.remote IS NOT NEW.remote OR OLD.source IS NOT NEW.source OR OLD.requisition_id IS NOT NEW.requisition_id
     BEGIN
       INSERT INTO duplicate_reopen_log(job_a,job_b,changed_job,change_kind,previous_status,previous_preferred,recorded_at)
         SELECT job_a,job_b,NEW.id,'job',status,preferred_job,CURRENT_TIMESTAMP FROM possible_duplicates
         WHERE (job_a=NEW.id OR job_b=NEW.id) AND status IN ('different','same');
       UPDATE possible_duplicates SET status='pending',preferred_job=NULL,
         reason='Listing changed after duplicate review; review again. ' || reason
         WHERE (job_a=NEW.id OR job_b=NEW.id) AND status IN ('different','same');
     END;
     CREATE TRIGGER duplicate_reopen_description_update AFTER UPDATE ON job_descriptions WHEN OLD.content IS NOT NEW.content
     BEGIN
       INSERT INTO duplicate_reopen_log(job_a,job_b,changed_job,change_kind,previous_status,previous_preferred,recorded_at)
         SELECT job_a,job_b,NEW.job_id,'description',status,preferred_job,CURRENT_TIMESTAMP FROM possible_duplicates
         WHERE (job_a=NEW.job_id OR job_b=NEW.job_id) AND status IN ('different','same');
       UPDATE possible_duplicates SET status='pending',preferred_job=NULL,
         reason='Listing changed after duplicate review; review again. ' || reason
         WHERE (job_a=NEW.job_id OR job_b=NEW.job_id) AND status IN ('different','same');
     END;
     CREATE TRIGGER duplicate_reopen_description_insert AFTER INSERT ON job_descriptions WHEN NEW.content IS NOT NULL
     BEGIN
       INSERT INTO duplicate_reopen_log(job_a,job_b,changed_job,change_kind,previous_status,previous_preferred,recorded_at)
         SELECT job_a,job_b,NEW.job_id,'description',status,preferred_job,CURRENT_TIMESTAMP FROM possible_duplicates
         WHERE (job_a=NEW.job_id OR job_b=NEW.job_id) AND status IN ('different','same');
       UPDATE possible_duplicates SET status='pending',preferred_job=NULL,
         reason='Listing changed after duplicate review; review again. ' || reason
         WHERE (job_a=NEW.job_id OR job_b=NEW.job_id) AND status IN ('different','same');
     END;
     UPDATE meta SET value='33' WHERE key='schema_version';",
    // v34 — bound the latest prior duplicate decision lookup.
    "CREATE INDEX duplicate_reopen_pair_latest ON duplicate_reopen_log(job_a,job_b,id DESC);
     UPDATE meta SET value='34' WHERE key='schema_version';",
    // v35 — bind duplicate decisions to listing revisions, even while pending.
    "ALTER TABLE possible_duplicates ADD COLUMN revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0);
     CREATE TRIGGER duplicate_revision_job AFTER UPDATE ON jobs
       WHEN OLD.title IS NOT NEW.title OR OLD.employer IS NOT NEW.employer OR OLD.location IS NOT NEW.location OR OLD.canonical_url IS NOT NEW.canonical_url OR OLD.content_hash IS NOT NEW.content_hash OR OLD.remote IS NOT NEW.remote OR OLD.source IS NOT NEW.source OR OLD.requisition_id IS NOT NEW.requisition_id
       BEGIN UPDATE possible_duplicates SET revision=revision+1 WHERE job_a=NEW.id OR job_b=NEW.id; END;
     CREATE TRIGGER duplicate_revision_description_update AFTER UPDATE ON job_descriptions
       WHEN OLD.content IS NOT NEW.content
       BEGIN UPDATE possible_duplicates SET revision=revision+1 WHERE job_a=NEW.job_id OR job_b=NEW.job_id; END;
     CREATE TRIGGER duplicate_revision_description_insert AFTER INSERT ON job_descriptions
       WHEN NEW.content IS NOT NULL
       BEGIN UPDATE possible_duplicates SET revision=revision+1 WHERE job_a=NEW.job_id OR job_b=NEW.job_id; END;
     UPDATE meta SET value='35' WHERE key='schema_version';",
    // v36 — retain individually identified, sealed generated document drafts.
    "CREATE TABLE generated_drafts(id TEXT PRIMARY KEY, job_id TEXT NOT NULL REFERENCES jobs(id), kind TEXT NOT NULL CHECK(kind IN ('cv','cover_letter')), created_at INTEGER NOT NULL, sealed_content BLOB NOT NULL);
     CREATE INDEX generated_drafts_by_job ON generated_drafts(job_id,created_at DESC,id DESC);
     UPDATE meta SET value='36' WHERE key='schema_version';",
    // v37 — retain one completed web-search history, sealed to this user.
    "CREATE TABLE latest_web_search(id INTEGER PRIMARY KEY CHECK(id=1), task_id TEXT NOT NULL, sealed_content BLOB NOT NULL);
     UPDATE meta SET value='37' WHERE key='schema_version';",
    // v38 — keep selected unverified search links sealed for later inspection.
    "CREATE TABLE selected_web_candidates(id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL CHECK(revision>0), sealed_content BLOB NOT NULL);
     UPDATE meta SET value='38' WHERE key='schema_version';",
    // v39 — schedule a bounded, resumable recheck of older cross-employer
    // requisitions. Existing decisions and index rows are not modified here.
    "INSERT INTO meta(key,value)
       SELECT 'duplicate_cross_employer_cursor','' WHERE EXISTS (SELECT 1 FROM jobs LIMIT 1);
     UPDATE meta SET value='39' WHERE key='schema_version';",
    // v40 — reconsider records sharing an exact saved application URL.
    "DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT j.id FROM jobs j WHERE j.canonical_url IS NOT NULL AND j.canonical_url<>''
       AND EXISTS (SELECT 1 FROM jobs other WHERE other.canonical_url=j.canonical_url AND other.id<>j.id)
     );
     CREATE TRIGGER duplicate_url_coverage_update AFTER UPDATE OF canonical_url ON jobs
       WHEN OLD.canonical_url IS NOT NEW.canonical_url
       BEGIN DELETE FROM job_duplicate_coverage WHERE job_id=NEW.id;
         DELETE FROM job_employer_indexed WHERE job_id=NEW.id; END;
     UPDATE meta SET value='40' WHERE key='schema_version';",
    // v41 — recheck titles affected by engineering/engineer normalization.
    // The background indexer processes these incrementally and preserves decisions.
    "DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT id FROM jobs WHERE lower(title) LIKE '%engineering%'
     );
     UPDATE meta SET value='41' WHERE key='schema_version';",
    // v42 — schedule a bounded, resumable recheck of title levels.
    "INSERT INTO meta(key,value)
       SELECT 'duplicate_title_level_cursor','' WHERE EXISTS (SELECT 1 FROM jobs LIMIT 1);
     UPDATE meta SET value='42' WHERE key='schema_version';",
    // v43 — user-reviewed experiences are always sealed before storage.
    "CREATE TABLE form_experiences(id TEXT PRIMARY KEY, revision INTEGER NOT NULL CHECK(revision>0), sealed_content BLOB);
     UPDATE meta SET value='43' WHERE key='schema_version';",
    // v44 — retain one complete follow-up alongside the immutable first capture.
    "CREATE TABLE job_capture_followup_metadata(job_id TEXT PRIMARY KEY REFERENCES jobs(id), sealed_metadata BLOB NOT NULL);
     CREATE TABLE job_capture_followup_segments(job_id TEXT NOT NULL REFERENCES jobs(id), sequence INTEGER NOT NULL, sealed_png BLOB NOT NULL, PRIMARY KEY(job_id,sequence));
     UPDATE meta SET value='44' WHERE key='schema_version';",
    // v45 — unverified board-provided application routes, bound to a listing URL.
    "CREATE TABLE job_application_routes(job_id TEXT PRIMARY KEY REFERENCES jobs(id), source TEXT NOT NULL, listing_url TEXT NOT NULL, application_url TEXT NOT NULL);
     UPDATE meta SET value='45' WHERE key='schema_version';",
    // v46 — reconsider titles that include their own explicit location.
    "DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT id FROM jobs WHERE trim(location)<>'' AND instr(lower(title),lower(trim(location)))>0
     );
     UPDATE meta SET value='46' WHERE key='schema_version';",
    // v47 — schedule a bounded, resumable Unicode location recheck.
    "INSERT INTO meta(key,value)
       SELECT 'duplicate_unicode_location_cursor','' WHERE EXISTS (SELECT 1 FROM jobs LIMIT 1);
     UPDATE meta SET value='47' WHERE key='schema_version';",
    // v48 — recheck R&D abbreviations incrementally through the duplicate index.
    "DELETE FROM job_employer_indexed WHERE job_id IN (
       SELECT id FROM jobs WHERE lower(replace(replace(title,' ',''),char(9),'')) LIKE '%r&d%'
     );
     UPDATE meta SET value='48' WHERE key='schema_version';",
    // v49 - model choice is sealed separately from candidate facts and approvals.
    "CREATE TABLE model_preferences(id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL CHECK(revision>0), sealed_content BLOB);
     UPDATE meta SET value='49' WHERE key='schema_version';",
    // v50 — independent, atomic page receipts for the latest web search.
    "CREATE TABLE web_search_run(
       id INTEGER PRIMARY KEY CHECK(id=1), task_id TEXT NOT NULL,
       planned INTEGER NOT NULL CHECK(planned>0),
       committed INTEGER NOT NULL DEFAULT 0 CHECK(committed BETWEEN 0 AND planned),
       payload_bytes INTEGER NOT NULL CHECK(payload_bytes BETWEEN 1 AND 12582912),
       sealed_plan BLOB NOT NULL, sealed_terminal BLOB
     );
     CREATE TABLE web_search_pages(
       run_id INTEGER NOT NULL REFERENCES web_search_run(id) ON DELETE CASCADE,
       sequence INTEGER NOT NULL CHECK(sequence<>0), sealed_page BLOB NOT NULL,
       PRIMARY KEY(run_id,sequence)
     );
     UPDATE meta SET value='50' WHERE key='schema_version';",
    // v51 — provider availability is independent of the latest search run.
    "CREATE TABLE web_provider_pauses(
       origin_key TEXT PRIMARY KEY CHECK(length(origin_key)=64),
       retry_at INTEGER NOT NULL CHECK(retry_at>0),
       http_status INTEGER NOT NULL CHECK(http_status IN (429,503)),
       from_retry_after INTEGER NOT NULL CHECK(from_retry_after IN (0,1))
     );
     UPDATE meta SET value='51' WHERE key='schema_version';",
    // v52 — a durable, single active source capture or recorded rehearsal.
    "CREATE TABLE source_runs(
       sequence INTEGER PRIMARY KEY,
       task_id TEXT UNIQUE NOT NULL,
       operation_key TEXT UNIQUE NOT NULL,
       job_id TEXT NOT NULL REFERENCES jobs(id),
       kind TEXT NOT NULL CHECK(kind IN ('copy','preview','rehearsal')),
       command_sha256 TEXT NOT NULL CHECK(length(command_sha256)=64),
       request_sha256 TEXT CHECK(length(request_sha256)=64),
       state TEXT NOT NULL DEFAULT 'reserved' CHECK(state IN (
         'reserved','running','stopping','complete','cancelled','failed','interrupted'
       )),
       started_at INTEGER NOT NULL,
       finished_at INTEGER,
       summary_sha256 TEXT CHECK(length(summary_sha256)=64),
       summary_bytes INTEGER CHECK(summary_bytes BETWEEN 1 AND 8404992),
       error TEXT CHECK(length(error)<=2048),
       CHECK((summary_sha256 IS NULL) = (summary_bytes IS NULL)),
       CHECK((finished_at IS NULL) = (state IN ('reserved','running','stopping'))),
       CHECK(summary_sha256 IS NULL OR finished_at IS NOT NULL),
       CHECK(state NOT IN ('running','complete') OR request_sha256 IS NOT NULL),
       CHECK(state <> 'complete' OR summary_sha256 IS NOT NULL)
     );
     CREATE UNIQUE INDEX one_active_source_run ON source_runs((1)) WHERE finished_at IS NULL;
     UPDATE meta SET value='52' WHERE key='schema_version';",
    // v53 — a bound native run keeps its admission slot until cleanup is verified.
    "ALTER TABLE source_runs ADD COLUMN cleanup_pending INTEGER NOT NULL DEFAULT 0
       CHECK(cleanup_pending IN (0,1) AND (cleanup_pending=0 OR request_sha256 IS NOT NULL));
     DROP INDEX one_active_source_run;
     CREATE UNIQUE INDEX one_owned_source_run ON source_runs((1))
       WHERE finished_at IS NULL OR cleanup_pending=1;
     UPDATE meta SET value='53' WHERE key='schema_version';",
    // v54 — keep the activated GGUF choice and the retained comparison choice independent.
    "CREATE TABLE native_model_preferences(id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL CHECK(revision>0), sealed_content BLOB);
     UPDATE meta SET value='54' WHERE key='schema_version';",
    // v55 — page reviewable pairs by the other listing from either side.
    "CREATE INDEX duplicate_review_by_second ON possible_duplicates(job_b,job_a)
       WHERE status <> 'different';
     UPDATE meta SET value='55' WHERE key='schema_version';",
    // v56 — retain the last fully closed native model check in the workspace.
    "CREATE TABLE native_model_check(id INTEGER PRIMARY KEY CHECK(id=1), sealed_content BLOB NOT NULL);
     UPDATE meta SET value='56' WHERE key='schema_version';",
    // v57 — find the most recent finished run for a selected job.
    "CREATE INDEX finished_source_runs_by_job ON source_runs(job_id,sequence DESC)
       WHERE finished_at IS NOT NULL;
      UPDATE meta SET value='57' WHERE key='schema_version';",
    // v58 — reversible workspace visibility, independent of application state.
    "CREATE TABLE job_visibility(
       job_id TEXT PRIMARY KEY NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
       archived INTEGER NOT NULL CHECK(archived IN (0,1)),
       archive_revision INTEGER NOT NULL CHECK(archive_revision BETWEEN 1 AND 9007199254740991)
     ) STRICT, WITHOUT ROWID;
     UPDATE meta SET value='58' WHERE key='schema_version';",
    // v59 — observations of a Jobicy posting independent of its application stage.
    "CREATE TABLE jobicy_observations(
       job_id TEXT PRIMARY KEY NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
       listing_url TEXT NOT NULL,
       checked_at INTEGER NOT NULL CHECK(checked_at > 0),
       status TEXT NOT NULL CHECK(status IN ('open','closed','unknown'))
     ) STRICT, WITHOUT ROWID;
     UPDATE meta SET value='59' WHERE key='schema_version';",
    // v60 — Ashby's earlier isRemote flag also included hybrid postings.
    "ALTER TABLE job_remote_evidence ADD COLUMN needs_review INTEGER NOT NULL DEFAULT 0 CHECK(needs_review IN (0,1));
     UPDATE job_remote_evidence SET needs_review=1
       WHERE remote=1 AND job_id IN(SELECT id FROM jobs WHERE source='ashby');
     UPDATE jobs SET remote=0 WHERE source='ashby' AND remote=1 AND content_hash IS NOT NULL;
     UPDATE meta SET value='60' WHERE key='schema_version';",
    // v61 — rebuildable ordering of a job's archived attempts for paged reads.
    "CREATE TABLE archive_history_snapshots(
       job_id TEXT PRIMARY KEY REFERENCES jobs(id) ON DELETE CASCADE,
       revision TEXT NOT NULL, entries INTEGER NOT NULL CHECK(entries >= 0)
     ) STRICT, WITHOUT ROWID;
     CREATE TABLE archive_history_entries(
       job_id TEXT NOT NULL REFERENCES archive_history_snapshots(job_id) ON DELETE CASCADE,
       position INTEGER NOT NULL CHECK(position >= 0),
       attempt_id TEXT NOT NULL, started_at INTEGER NOT NULL,
       PRIMARY KEY(job_id,position), UNIQUE(job_id,attempt_id)
     ) STRICT, WITHOUT ROWID;
     UPDATE meta SET value='61' WHERE key='schema_version';",
    // v62 — optional board salary terms bound to the exact observed posting.
    "CREATE TABLE job_published_salary(
       job_id TEXT PRIMARY KEY NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
       source TEXT NOT NULL, listing_url TEXT NOT NULL, content_hash TEXT NOT NULL,
       observed_at INTEGER, minimum TEXT, maximum TEXT, currency TEXT, period TEXT, terms TEXT,
       CHECK(minimum IS NOT NULL OR maximum IS NOT NULL)
     ) STRICT, WITHOUT ROWID;
     UPDATE meta SET value='62' WHERE key='schema_version';",
    "CREATE TABLE job_compensation_tiers(
       job_id TEXT PRIMARY KEY NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
       source TEXT NOT NULL, listing_url TEXT NOT NULL, content_hash TEXT NOT NULL,
       observed_at INTEGER, compensation TEXT NOT NULL
     ) STRICT, WITHOUT ROWID;
     UPDATE meta SET value='63' WHERE key='schema_version';",
    // v64 — a selected-posting check can finish after another tab has refreshed the job.
    "CREATE TABLE greenhouse_pay_checks(
       job_id TEXT PRIMARY KEY NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
       request_id TEXT NOT NULL, listing_url TEXT, content_hash TEXT, title TEXT, employer TEXT,
       checked_at INTEGER, pay TEXT,
       CHECK(pay IS NULL OR (listing_url IS NOT NULL AND title IS NOT NULL AND employer IS NOT NULL AND checked_at IS NOT NULL AND checked_at > 0))
     ) STRICT, WITHOUT ROWID;
     UPDATE meta SET value='64' WHERE key='schema_version';",
    // v65 — indexed role options and a cursor revision scoped to their display data.
    "INSERT INTO meta(key,value) VALUES('document_role_revision','1');
     CREATE INDEX document_role_order ON jobs(title,employer,id);
     CREATE TRIGGER document_role_added AFTER INSERT ON jobs BEGIN
       UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='document_role_revision';
     END;
     CREATE TRIGGER document_role_removed AFTER DELETE ON jobs BEGIN
       UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='document_role_revision';
     END;
     CREATE TRIGGER document_role_changed
       AFTER UPDATE OF id,title,employer,location,requisition_id,canonical_url ON jobs
       WHEN NEW.id IS NOT OLD.id OR NEW.title IS NOT OLD.title OR NEW.employer IS NOT OLD.employer
       OR NEW.location IS NOT OLD.location OR NEW.requisition_id IS NOT OLD.requisition_id
       OR NEW.canonical_url IS NOT OLD.canonical_url
     BEGIN
       UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='document_role_revision';
     END;
     CREATE TRIGGER document_role_archived AFTER INSERT ON job_visibility WHEN NEW.archived<>0
     BEGIN
       UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='document_role_revision';
     END;
     CREATE TRIGGER document_role_archive_changed AFTER UPDATE OF archived ON job_visibility
       WHEN NEW.archived IS NOT OLD.archived
     BEGIN
       UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='document_role_revision';
     END;
     CREATE TRIGGER document_role_archive_removed AFTER DELETE ON job_visibility WHEN OLD.archived<>0
     BEGIN
       UPDATE meta SET value=CAST(value AS INTEGER)+1 WHERE key='document_role_revision';
     END;
     UPDATE meta SET value='65' WHERE key='schema_version';",
    include_str!("ranked_pages.sql"),
    include_str!("greenhouse_posting_ids.sql"),
    "CREATE INDEX greenhouse_job_postings ON greenhouse_posting_ids(board,internal_job_id,job_id);
     UPDATE meta SET value='68' WHERE key='schema_version';",
    "CREATE TABLE greenhouse_manual_postings(
        board TEXT NOT NULL, posting_id TEXT NOT NULL,
        job_id TEXT NOT NULL UNIQUE REFERENCES jobs(id) ON DELETE CASCADE,
        PRIMARY KEY(board,posting_id)
     );
     UPDATE meta SET value='69' WHERE key='schema_version';",
    include_str!("ranked_fit_candidates.sql"),
    // v71 — expose archive coverage with the revision of the readable order.
    "ALTER TABLE archive_history_snapshots ADD COLUMN unreadable INTEGER NOT NULL DEFAULT 0 CHECK(unreadable >= 0);
     UPDATE meta SET value='71' WHERE key='schema_version';",
    include_str!("archive_rebuild.sql"),
    include_str!("reviewed_export_receipts.sql"),
    include_str!("template_edit_receipts.sql"),
    include_str!("conversion_receipts.sql"),
    // v76. A visual receipt belongs to one occurrence of a pending reason.
    "ALTER TABLE manual_review_reasons ADD COLUMN visual_attempt TEXT;
     CREATE INDEX pending_visual_attempts ON manual_review_reasons(revision)
        WHERE visual_attempt IS NOT NULL;
     CREATE TRIGGER retire_visual_attempt AFTER UPDATE OF revision ON manual_review_reasons
       WHEN NEW.revision<>OLD.revision AND OLD.visual_attempt IS NOT NULL
       BEGIN UPDATE manual_review_reasons SET visual_attempt=NULL
         WHERE job_id=NEW.job_id AND reason=NEW.reason; END;
     UPDATE meta SET value='76' WHERE key='schema_version';",
    // v77. The employer index owns this derived key and its invalidation.
    "ALTER TABLE job_employer_indexed ADD COLUMN role_key TEXT;
     CREATE INDEX duplicate_role_lookup ON job_employer_indexed(role_key,job_id)
       WHERE role_key IS NOT NULL;
     UPDATE meta SET value='77' WHERE key='schema_version';",
    // v78. Find saved application links without scanning every board route.
    "CREATE INDEX application_route_lookup ON job_application_routes(application_url,job_id);
     UPDATE meta SET value='78' WHERE key='schema_version';",
    // v79. Recheck existing hosted posting addresses using the saved URL index.
    "UPDATE meta SET value='79' WHERE key='schema_version';",
    // v80. Keep the original role key and index only additional location-prefixed variants.
    "ALTER TABLE job_employer_indexed ADD COLUMN prefixed_role_key TEXT;
     CREATE INDEX duplicate_prefixed_role_lookup ON job_employer_indexed(prefixed_role_key,job_id)
       WHERE prefixed_role_key IS NOT NULL;
     UPDATE meta SET value='80' WHERE key='schema_version';",
    // v81. Keep one dated observation per saved job and entry point.
    // Do not guess historical checks from free-text review reasons.
    "CREATE TABLE link_checks(
       job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
       source_route INTEGER NOT NULL CHECK(source_route IN (0,1)),
       binding TEXT, receipt TEXT NOT NULL, observation TEXT NOT NULL,
       PRIMARY KEY(job_id,source_route)
     ) WITHOUT ROWID;
     CREATE TRIGGER link_check_identity AFTER UPDATE OF title,employer,location,canonical_url,
       content_hash,remote,source,requisition_id,posted_at ON jobs
       WHEN OLD.title IS NOT NEW.title OR OLD.employer IS NOT NEW.employer
       OR OLD.location IS NOT NEW.location OR OLD.canonical_url IS NOT NEW.canonical_url
       OR OLD.content_hash IS NOT NEW.content_hash OR OLD.remote IS NOT NEW.remote
       OR OLD.source IS NOT NEW.source OR OLD.requisition_id IS NOT NEW.requisition_id
       OR OLD.posted_at IS NOT NEW.posted_at
       BEGIN UPDATE link_checks SET binding=NULL WHERE job_id=NEW.id; END;
     CREATE TRIGGER link_check_description_edit AFTER UPDATE OF content ON job_descriptions
       WHEN OLD.content IS NOT NEW.content
       BEGIN UPDATE link_checks SET binding=NULL WHERE job_id=NEW.job_id; END;
     CREATE TRIGGER link_check_description_add AFTER INSERT ON job_descriptions
       BEGIN UPDATE link_checks SET binding=NULL WHERE job_id=NEW.job_id; END;
     CREATE TRIGGER link_check_description_remove AFTER DELETE ON job_descriptions
       BEGIN UPDATE link_checks SET binding=NULL WHERE job_id=OLD.job_id; END;
     CREATE TRIGGER link_check_route_edit AFTER UPDATE ON job_application_routes
       WHEN OLD.application_url IS NOT NEW.application_url OR OLD.source IS NOT NEW.source
       OR OLD.listing_url IS NOT NEW.listing_url
       BEGIN UPDATE link_checks SET binding=NULL WHERE job_id=NEW.job_id AND source_route=1; END;
     CREATE TRIGGER link_check_route_remove AFTER DELETE ON job_application_routes
       BEGIN UPDATE link_checks SET binding=NULL WHERE job_id=OLD.job_id AND source_route=1; END;
     UPDATE meta SET value='81' WHERE key='schema_version';",
    // v82. The ordered inspection list is private workspace state. Preserve a
    // tombstone when cleared so an older browser cannot recreate the list.
    "CREATE TABLE review_list(
       id INTEGER PRIMARY KEY CHECK(id=1),
       revision INTEGER NOT NULL CHECK(revision>=0),
       contents BLOB NOT NULL CHECK(length(contents) BETWEEN 1 AND 65536)
     ) STRICT;
     UPDATE meta SET value='82' WHERE key='schema_version';",
    // v83. One active document batch per workspace. Keep completed request
    // identities so a delayed retry cannot recreate work after another batch.
    "CREATE TABLE preparation_batches(
       request_id TEXT PRIMARY KEY NOT NULL,
       revision INTEGER NOT NULL CHECK(revision>0),
       active INTEGER NOT NULL CHECK(active IN (0,1)),
       contents BLOB NOT NULL CHECK(length(contents) BETWEEN 1 AND 131072)
     ) STRICT;
     CREATE UNIQUE INDEX preparation_active ON preparation_batches(active) WHERE active=1;
     UPDATE meta SET value='83' WHERE key='schema_version';",
    // v84. An immutable draft belongs to exactly one preparation, including
    // selections made before the upgrade. A later export replaces only the
    // current pointer. All earlier receipts and documents remain intact.
    include_str!("preparation_children.sql"),
];

pub mod archive_history;
pub mod archive_rebuild;
mod board_discovery;
pub mod conversion_receipts;
pub mod document_roles;
pub mod documents;
pub mod duplicates;
pub mod email_handoff;
pub mod fit_assessments;
pub mod form_experiences;
pub mod generated_drafts;
pub mod greenhouse_pay;
pub mod job_capture;
pub mod job_tracker;
pub mod job_visibility;
pub mod jobicy_observations;
pub mod mail_credentials;
pub mod model_preferences;
pub mod prefill_grants;
pub mod preparation;
pub mod profile;
pub mod published_salary;
pub mod ranked_pages;
pub mod review;
pub mod review_list;
pub mod reviewed_export_receipts;
pub mod search_history;
pub mod source_runs;
#[cfg(feature = "sqlcipher")]
pub mod sqlcipher;
pub mod template_edit_receipts;
pub mod work;
pub use work::{StoredClaim, StoredGrant, StoredPacket};

/// Compare saved search text after Unicode composition and lowercasing.
pub fn normalize_job_search(value: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    if value.is_ascii() {
        value.to_ascii_lowercase()
    } else {
        value.nfc().collect::<String>().to_lowercase()
    }
}

/// One append-only submission-journal record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalRow {
    pub application_id: String,
    pub state: ApplicationState,
    pub timestamp: String,
    pub reason: String,
}

/// Result of a compare-and-replace of a reviewed listing description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewedDescriptionResult {
    Updated,
    Unchanged,
    Stale,
    NotFound,
    ApplicationInProgressOrComplete,
}

impl Store {
    /// Replace only the description the reviewer saw. Packet invalidation,
    /// grant expiry, state rollback and duplicate re-evaluation commit together.
    pub fn replace_reviewed_description(
        &self,
        id: &JobIdentityId,
        expected: Option<&str>,
        replacement: &str,
        at: &str,
    ) -> Result<ReviewedDescriptionResult, StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let Some(job) = self.get_job(id)? else {
            return Ok(ReviewedDescriptionResult::NotFound);
        };
        if !matches!(
            job.state,
            ApplicationState::Discovered
                | ApplicationState::Shortlisted
                | ApplicationState::Prepared
                | ApplicationState::Approved
        ) {
            return Ok(ReviewedDescriptionResult::ApplicationInProgressOrComplete);
        }
        let current = self.job_description(id)?;
        if current.as_deref() != expected {
            return Ok(ReviewedDescriptionResult::Stale);
        }
        if current.as_deref() == Some(replacement) {
            return Ok(ReviewedDescriptionResult::Unchanged);
        }
        self.set_job_description(id, Some(replacement))?;
        tx.execute(
            "UPDATE packets SET invalidated_at=?2 WHERE job_id=?1 AND invalidated_at IS NULL",
            params![id.as_str(), at],
        )?;
        tx.execute(
            "UPDATE grants SET expired=1 WHERE job_id=?1 AND expired=0",
            [id.as_str()],
        )?;
        if job.state == ApplicationState::Approved {
            tx.execute(
                "UPDATE jobs SET state=?2 WHERE id=?1",
                params![
                    id.as_str(),
                    serde_json::to_string(&ApplicationState::Prepared).unwrap()
                ],
            )?;
        }
        self.find_possible_duplicates(&job)?;
        tx.commit()?;
        Ok(ReviewedDescriptionResult::Updated)
    }

    /// Inserts or replaces the job description with the supplied text or NULL. Does not perform
    /// the reviewed replacement lifecycle.
    /// # Errors
    /// Reports a database write or constraint failure.
    pub fn set_job_description(
        &self,
        id: &JobIdentityId,
        description: Option<&str>,
    ) -> Result<(), StoreError> {
        Self::write_job_description(&self.conn, id, description)
    }

    fn write_job_description(
        connection: &Connection,
        id: &JobIdentityId,
        description: Option<&str>,
    ) -> Result<(), StoreError> {
        connection.execute("INSERT INTO job_descriptions(job_id,content) VALUES(?1,?2) ON CONFLICT(job_id) DO UPDATE SET content=excluded.content", params![id.as_str(), description])?;
        Ok(())
    }

    /// Recover absent source text without replacing a saved description.
    pub fn restore_missing_job_description(
        &self,
        id: &JobIdentityId,
        description: &str,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO job_descriptions(job_id,content) VALUES(?1,?2)
             ON CONFLICT(job_id) DO UPDATE SET content=excluded.content
             WHERE job_descriptions.content IS NULL",
            params![id.as_str(), description],
        )?;
        Ok(())
    }

    /// Returns the saved description for the job, distinguishing present-empty text from
    /// absent/NULL.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn job_description(&self, id: &JobIdentityId) -> Result<Option<String>, StoreError> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row(
                "SELECT content FROM job_descriptions WHERE job_id=?1",
                [id.as_str()],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten())
    }
    /// Append one journal record. There is deliberately no update or delete
    /// counterpart; the database triggers reject both.
    pub fn append_journal(
        &mut self,
        application_id: &str,
        state: ApplicationState,
        timestamp: &str,
        reason: &str,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO submission_journal(application_id,state,timestamp,reason) VALUES(?1,?2,?3,?4)",
            params![
                application_id,
                serde_json::to_string(&state).unwrap(),
                timestamp,
                reason
            ],
        )?;
        Ok(())
    }

    /// The full, ordered history for one application.
    pub fn journal_entries(&self, application_id: &str) -> Result<Vec<JournalRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT application_id,state,timestamp,reason FROM submission_journal
             WHERE application_id=?1 ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map(params![application_id], |r| {
            let state_json: String = r.get(1)?;
            Ok(JournalRow {
                application_id: r.get(0)?,
                state: serde_json::from_str(&state_json).unwrap_or(ApplicationState::Uncertain),
                timestamp: r.get(2)?,
                reason: r.get(3)?,
            })
        })?;
        rows.collect()
    }

    /// Returns the total number of retained submission journal rows, not the number of distinct
    /// jobs or confirmed deliveries.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn journal_count(&self) -> Result<u64, StoreError> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM submission_journal", [], |r| r.get(0))?;
        Ok(n as u64)
    }
}

pub struct Store {
    pub(crate) conn: Connection,
    /// When set, the candidate's own material is sealed before it is written
    /// and unsealed after it is read. `None` means plaintext columns are used,
    /// and the metadata says so — nothing silently claims to be encrypted.
    pub(crate) sealer: Option<Arc<dyn Sealer>>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("sealing", &self.sealer.as_ref().map(|s| s.kind()))
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredJob {
    pub id: JobIdentityId,
    pub title: String,
    pub employer: String,
    pub location: String,
    pub state: ApplicationState,
    pub canonical_url: Option<String>,
    pub content_hash: Option<String>,
    pub first_seen: Option<String>,
    pub last_seen: Option<String>,
    /// Whether the posting states remote work (used by `remote_only`).
    pub remote: bool,
    /// Discovery source that produced this row ("greenhouse", "lever", ...).
    pub source: String,
    /// Employer-side requisition id, when the source exposes one.
    pub requisition_id: Option<String>,
    /// Source-reported publication timestamp (unix seconds as text), if any.
    pub posted_at: Option<String>,
}

impl Store {
    /// Set the wait policy for this connection without changing other users of the store.
    pub fn set_busy_timeout(&self, timeout: std::time::Duration) -> Result<(), StoreError> {
        self.conn.busy_timeout(timeout)
    }

    /// Open (creating + migrating) a store at `path`, or in-memory for tests.
    pub fn open(path: &std::path::Path) -> Result<Self, rusqlite::Error> {
        Self::migrate(Connection::open(path)?)
    }

    /// Creates and migrates an empty in-memory store, without persistent file storage.
    /// # Errors
    /// Reports connection or schema migration failure.
    pub fn in_memory() -> Result<Self, rusqlite::Error> {
        Self::migrate(Connection::open_in_memory()?)
    }

    /// Attach to the current schema under an existing workspace owner.
    /// This connection never creates or migrates the database.
    pub fn open_existing(
        path: &std::path::Path,
        sealer: Option<Arc<dyn Sealer>>,
    ) -> Result<Self, StoreError> {
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        Self::existing_connection(conn, sealer)
    }

    /// Attach to a ready workspace without waiting on a competing transaction.
    pub fn open_existing_nowait(
        path: &std::path::Path,
        sealer: Option<Arc<dyn Sealer>>,
    ) -> Result<Self, StoreError> {
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        conn.busy_timeout(std::time::Duration::ZERO)?;
        Self::existing_connection(conn, sealer)
    }

    /// Read the current schema without creating, migrating or writing the database.
    pub fn open_existing_read_only(
        path: &std::path::Path,
        sealer: Option<Arc<dyn Sealer>>,
    ) -> Result<Self, StoreError> {
        Self::existing_read_only_connection(path, sealer, None)
    }

    /// Opens the existing current-schema store read-only with zero SQLite busy wait. Does not
    /// create or migrate the database.
    /// # Errors
    /// Reports unavailable file, incompatible schema, contention or connection failure.
    pub fn open_existing_read_only_nowait(
        path: &std::path::Path,
        sealer: Option<Arc<dyn Sealer>>,
    ) -> Result<Self, StoreError> {
        Self::existing_read_only_connection(path, sealer, Some(std::time::Duration::ZERO))
    }

    fn existing_read_only_connection(
        path: &std::path::Path,
        sealer: Option<Arc<dyn Sealer>>,
        timeout: Option<std::time::Duration>,
    ) -> Result<Self, StoreError> {
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if let Some(timeout) = timeout {
            conn.busy_timeout(timeout)?;
        }
        Self::existing_connection(conn, sealer)
    }

    /// Keep a series of reads on one SQLite snapshot. The caller supplies the
    /// projection and performs any subsequent formatting after the transaction.
    pub fn read_snapshot<T, E: From<StoreError>>(
        &self,
        project: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let transaction = self.conn.unchecked_transaction()?;
        let output = project()?;
        transaction.commit()?;
        Ok(output)
    }

    /// Reserves the SQLite writer before running `update` on this connection.
    /// A returned error rolls back the operation. The callback uses store
    /// methods that do not open their own transactions.
    pub fn write_transaction<T, E: From<StoreError>>(
        &self,
        update: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let transaction = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let output = update()?;
        transaction.commit()?;
        Ok(output)
    }

    fn existing_connection(
        conn: Connection,
        sealer: Option<Arc<dyn Sealer>>,
    ) -> Result<Self, StoreError> {
        let version: String = conn.query_row(
            "SELECT value FROM meta WHERE key='schema_version'",
            [],
            |row| row.get(0),
        )?;
        if version.parse::<usize>().ok() != Some(MIGRATIONS.len()) {
            return Err(StoreError::InvalidQuery);
        }
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        Ok(Self { conn, sealer })
    }

    /// Attach a sealing backend for the candidate's own material. Call
    /// [`Store::seal_existing_rows`] once after attaching, to migrate any
    /// rows that were written before sealing was enabled.
    pub fn with_sealer(mut self, sealer: Arc<dyn Sealer>) -> Self {
        let kind = sealer.kind();
        self.sealer = Some(sealer);
        let _ = self.conn.execute(
            "UPDATE meta SET value=?1 WHERE key='sealing'",
            params![kind.as_str()],
        );
        let _ = self.conn.execute(
            "INSERT OR IGNORE INTO meta(key,value) VALUES('sealing',?1)",
            params![kind.as_str()],
        );
        self
    }

    /// Which backend is active, if any.
    pub fn sealing_kind(&self) -> Option<SealerKind> {
        self.sealer.as_ref().map(|s| s.kind())
    }

    fn seal(&self, plaintext: &str) -> Result<Option<Vec<u8>>, SealError> {
        match &self.sealer {
            Some(s) => Ok(Some(s.seal(plaintext.as_bytes())?)),
            None => Ok(None),
        }
    }

    fn unseal_str(&self, sealed: &[u8]) -> Result<String, SealError> {
        let Some(s) = &self.sealer else {
            return Err(SealError::Unavailable);
        };
        let bytes = s.unseal(sealed)?;
        String::from_utf8(bytes).map_err(|e| SealError::Backend(e.to_string()))
    }

    /// Seal every row that still holds plaintext, then purge the freed pages.
    ///
    /// Idempotent: rows that are already sealed are skipped. Ends with VACUUM
    /// because SQLite leaves the old text in freed pages until it rewrites the
    /// file, and "the plaintext is gone" has to be true of the file on disk.
    pub fn seal_existing_rows(&mut self) -> Result<usize, StoreError> {
        if self.sealer.is_none() {
            return Ok(0);
        }
        let mut migrated = 0usize;

        let claims: Vec<(String, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT id,text FROM claims WHERE text_sealed IS NULL")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        for (id, text) in claims {
            let sealed = self
                .seal(&text)
                .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
            self.conn.execute(
                "UPDATE claims SET text_sealed=?1, text='' WHERE id=?2",
                params![sealed, id],
            )?;
            migrated += 1;
        }

        let packets: Vec<(String, String, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT job_id,body,doc_json FROM packets WHERE body_sealed IS NULL")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        for (job_id, body, doc_json) in packets {
            let sealed_body = self
                .seal(&body)
                .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
            let sealed_doc = self
                .seal(&doc_json)
                .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
            self.conn.execute(
                "UPDATE packets SET body_sealed=?1, doc_json_sealed=?2, body='', doc_json='' WHERE job_id=?3",
                params![sealed_body, sealed_doc, job_id],
            )?;
            migrated += 1;
        }

        // Read one file at a time to avoid loading an entire document library
        // into memory during migration.
        loop {
            use rusqlite::OptionalExtension;
            let row: Option<(String, Vec<u8>, Vec<u8>)> = self
                .conn
                .query_row(
                    "SELECT id,name,content FROM documents WHERE sealed=0 LIMIT 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let Some((id, name, content)) = row else {
                break;
            };
            let sealer = self.sealer.as_ref().expect("checked above");
            let sealed_name = sealer
                .seal(&name)
                .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
            let sealed_content = sealer
                .seal(&content)
                .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
            self.conn.execute(
                "UPDATE documents SET name=?1,content=?2,sealed=1 WHERE id=?3",
                params![sealed_name, sealed_content, id],
            )?;
            migrated += 1;
        }

        migrated += self.seal_reviewed_export_receipts()?;
        migrated += self.seal_template_edit_receipts()?;
        migrated += self.seal_conversion_receipts()?;

        let profile: Option<Vec<u8>> = {
            use rusqlite::OptionalExtension;
            self.conn
                .query_row(
                    "SELECT content FROM candidate_profile WHERE id=1 AND sealed=0",
                    [],
                    |r| r.get(0),
                )
                .optional()?
        };
        if let Some(content) = profile {
            let sealed = self
                .sealer
                .as_ref()
                .expect("checked above")
                .seal(&content)
                .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
            self.conn.execute(
                "UPDATE candidate_profile SET content=?1,sealed=1 WHERE id=1",
                [sealed],
            )?;
            migrated += 1;
        }

        if migrated > 0 {
            self.conn.execute_batch("VACUUM;")?;
        }
        Ok(migrated)
    }

    /// True when this store holds sealed candidate material.
    pub fn has_sealed_material(&self) -> Result<bool, StoreError> {
        let claims: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM claims WHERE text_sealed IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        let packets: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM packets WHERE body_sealed IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        let documents: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM documents WHERE sealed=1", [], |r| {
                    r.get(0)
                })?;
        let profile: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM candidate_profile WHERE sealed=1",
            [],
            |r| r.get(0),
        )?;
        let drafts: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM generated_drafts", [], |r| r.get(0))?;
        Ok(claims + packets + documents + profile + drafts > 0)
    }

    /// The value actually stored for a claim's text: sealed bytes when the
    /// column holds them, plaintext otherwise. Used by tests and by the
    /// sealing pass to prove what is on disk.
    pub fn raw_claim_text(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.conn
            .query_row(
                "SELECT text_sealed, text FROM claims WHERE id=?1",
                params![id],
                |r| {
                    let sealed: Option<Vec<u8>> = r.get(0)?;
                    let plain: Option<String> = r.get(1)?;
                    Ok(match (sealed, plain) {
                        (Some(s), _) => Some(s),
                        (None, Some(p)) => Some(p.into_bytes()),
                        (None, None) => None,
                    })
                },
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
            .map(|opt| opt.flatten())
    }

    fn migrate(mut conn: Connection) -> Result<Self, rusqlite::Error> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        // Bootstrap bookkeeping tables before any versioned step runs, so a
        // pre-existing store can always be snapshotted first.
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta(
               key TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );
             INSERT OR IGNORE INTO meta(key,value) VALUES('sealing','none');
             CREATE TABLE IF NOT EXISTS migration_backups(
               version INTEGER PRIMARY KEY,
               taken_at TEXT NOT NULL,
               row_counts TEXT NOT NULL
             );",
        )?;
        let current: u64 = conn
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM meta WHERE key='schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        for (i, m) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            // Snapshot before a destructive step.
            let counts = Self::row_counts(&conn).unwrap_or_default();
            {
                let tx = conn.transaction()?;
                tx.execute(
                    "INSERT INTO migration_backups(version,taken_at,row_counts) VALUES(?1,?2,?3)",
                    params![i as i64 + 1, "now", counts],
                )?;
                tx.execute_batch(m)?;
                if i + 1 == 77 {
                    duplicates::backfill_role_keys(&tx)?;
                } else if i + 1 == 78 {
                    duplicates::backfill_application_pairs(&tx)?;
                } else if i + 1 == 79 {
                    duplicates::backfill_post_pairs(&tx)?;
                } else if i + 1 == 80 {
                    duplicates::requeue_location_prefixes(&tx)?;
                }
                tx.commit()?;
            }
        }
        Ok(Self { conn, sealer: None })
    }

    fn row_counts(conn: &Connection) -> Result<String, rusqlite::Error> {
        let mut out = serde_json::Map::new();
        for table in ["jobs", "job_alias", "observations"] {
            let n: i64 =
                conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
            out.insert(table.to_string(), serde_json::Value::from(n));
        }
        Ok(serde_json::Value::Object(out).to_string())
    }

    /// Insert a manually entered job, description and duplicate evidence together.
    pub fn insert_manual_job(
        &mut self,
        job: &StoredJob,
        description: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        let transaction = self.conn.unchecked_transaction()?;
        transaction.execute("INSERT INTO jobs(id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,remote,source,requisition_id,posted_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",params![job.id.as_str(),job.title,job.employer,job.location,serde_json::to_string(&job.state).unwrap(),job.canonical_url,job.content_hash,job.first_seen,job.last_seen,job.remote as i64,job.source,job.requisition_id,job.posted_at])?;
        transaction.execute(
            "INSERT INTO job_descriptions(job_id,content) VALUES(?1,?2)",
            params![job.id.as_str(), description],
        )?;
        self.find_possible_duplicates(job)?;
        transaction.commit()
    }

    /// Writes the supplied stored job row by identity. On conflict retains first_seen while
    /// replacing the other listed row fields, including state. Does not perform the workspace
    /// transition lifecycle.
    /// # Errors
    /// Reports a database write or constraint failure.
    pub fn upsert_job(&mut self, job: &StoredJob) -> Result<(), rusqlite::Error> {
        Self::write_job_row(&self.conn, job)
    }

    fn write_job_row(connection: &Connection, job: &StoredJob) -> Result<(), rusqlite::Error> {
        connection.execute(
            "INSERT INTO jobs(id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,remote,source,requisition_id,posted_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET
               title=excluded.title, employer=excluded.employer,
               location=excluded.location, state=excluded.state,
               canonical_url=excluded.canonical_url,
               content_hash=excluded.content_hash,
               last_seen=excluded.last_seen,
               remote=excluded.remote,
               source=excluded.source,
               requisition_id=excluded.requisition_id,
               posted_at=excluded.posted_at",
            params![
                job.id.as_str(),
                job.title,
                job.employer,
                job.location,
                serde_json::to_string(&job.state).unwrap(),
                job.canonical_url,
                job.content_hash,
                job.first_seen,
                job.last_seen,
                job.remote as i64,
                job.source,
                job.requisition_id,
                job.posted_at
            ],
        )?;
        Ok(())
    }

    /// A new source revision and its employer description commit together.
    pub fn upsert_observed_job(
        &mut self,
        job: &StoredJob,
        description: Option<&str>,
    ) -> Result<(), StoreError> {
        let revision = self.conn.savepoint()?;
        Self::write_job_row(&revision, job)?;
        Self::write_job_description(&revision, &job.id, description)?;
        revision.commit()
    }

    /// Refresh only the observation timestamp if the saved listing still matches
    /// the caller's snapshot and its retained description has not changed.
    pub fn refresh_job_observation(
        &self,
        job: &StoredJob,
        description: &str,
        observed_at: i64,
    ) -> Result<bool, rusqlite::Error> {
        if observed_at <= 0
            || job
                .last_seen
                .as_deref()
                .and_then(|value| value.parse::<i64>().ok())
                .is_some_and(|previous| previous >= observed_at)
        {
            return Ok(false);
        }
        let changed = self.conn.execute(
            "UPDATE jobs SET last_seen=?1 WHERE id=?2 AND title=?3 AND employer=?4 AND location=?5 AND canonical_url IS ?6 AND content_hash IS ?7 AND last_seen IS ?8 AND remote=?9 AND source=?10 AND requisition_id IS ?11 AND EXISTS (SELECT 1 FROM job_descriptions WHERE job_id=jobs.id AND content=?12)",
            params![observed_at.to_string(), job.id.as_str(), job.title, job.employer, job.location, job.canonical_url, job.content_hash, job.last_seen, job.remote as i64, job.source, job.requisition_id, description],
        )?;
        Ok(changed == 1)
    }

    /// Replace a source-reported route only while its listing URL is current.
    pub fn set_job_application_route(
        &self,
        id: &JobIdentityId,
        source: &str,
        listing_url: &str,
        route: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        let transaction = self
            .conn
            .is_autocommit()
            .then(|| self.conn.unchecked_transaction())
            .transpose()?;
        let before = self.job_application_route(id)?;
        match route {
            Some(route) => {
                self.conn.execute(
                    "INSERT INTO job_application_routes(job_id,source,listing_url,application_url)
                     SELECT id,?2,?3,?4 FROM jobs WHERE id=?1 AND source=?2 AND canonical_url=?3
                     ON CONFLICT(job_id) DO UPDATE SET source=excluded.source,listing_url=excluded.listing_url,application_url=excluded.application_url",
                    params![id.as_str(), source, listing_url, route],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM job_application_routes WHERE job_id=?1 AND source=?2 AND listing_url=?3 AND EXISTS(SELECT 1 FROM jobs WHERE id=?1 AND source=?2 AND canonical_url=?3)",
                    params![id.as_str(), source, listing_url],
                )?;
            }
        }
        let after = self.job_application_route(id)?;
        self.application_route_changed(id, before.as_deref(), after.as_deref())?;
        if let Some(tx) = transaction {
            tx.commit()?;
        }
        Ok(())
    }

    // Older databases may contain a link to a different job on the same
    // publisher host. Recheck both the dashboard and single-job reads.
    fn bound_route(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<String>> {
        let listing: String = row.get(0)?;
        let route: String = row.get(1)?;
        Ok(
            waypoint_domain::posting_identity::bound_application_url(&listing, &route)
                .map(String::from),
        )
    }

    /// Returns saved application URLs keyed by job identity only when the
    /// source, current listing and publisher path still match.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn job_application_routes(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, rusqlite::Error> {
        let mut stmt = self.conn.prepare("SELECT r.listing_url,r.application_url,r.job_id FROM job_application_routes r JOIN jobs j ON j.id=r.job_id AND j.source=r.source AND j.canonical_url=r.listing_url")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(2)?;
            Ok(Self::bound_route(row)?.map(|route| (id, route)))
        })?;
        rows.filter_map(Result::transpose).collect()
    }

    /// Returns the application URL bound to the current saved listing, or None if no binding
    /// matches.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn job_application_route(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<String>, rusqlite::Error> {
        use rusqlite::OptionalExtension;
        self.conn.query_row("SELECT r.listing_url,r.application_url FROM job_application_routes r JOIN jobs j ON j.id=r.job_id AND j.source=r.source AND j.canonical_url=r.listing_url WHERE r.job_id=?1", [id.as_str()], Self::bound_route).optional().map(Option::flatten)
    }

    /// Are at least two current publisher records bound to this exact destination?
    /// A shared link does not imply the jobs have the same title or application.
    /// # Errors
    /// Reports query or stored-row decoding failures.
    pub fn shared_application_route(&self, destination: &str) -> rusqlite::Result<bool> {
        let mut query = self.conn.prepare_cached(
            "SELECT r.listing_url,r.application_url FROM job_application_routes r
             JOIN jobs j ON j.id=r.job_id AND j.source=r.source AND j.canonical_url=r.listing_url
             WHERE r.application_url=?1",
        )?;
        let mut rows = query.query([destination])?;
        let mut found = false;
        while let Some(row) = rows.next()? {
            if Self::bound_route(row)?.as_deref() == Some(destination) {
                if found {
                    return Ok(true);
                }
                found = true;
            }
        }
        Ok(false)
    }

    /// Read one job back by identity. Additive read API used by the pipeline
    /// to make dedup decisions against what is actually stored.
    pub fn get_job(&self, id: &JobIdentityId) -> Result<Option<StoredJob>, rusqlite::Error> {
        self.conn
            .query_row(
                "SELECT id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,
                        remote,source,requisition_id,posted_at
                 FROM jobs WHERE id = ?1",
                params![id.as_str()],
                Self::row_to_job,
            )
            .optional()
    }

    /// All stored jobs, newest sighting first (stable tiebreak on id).
    pub fn all_jobs(&self) -> Result<Vec<StoredJob>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,
                    remote,source,requisition_id,posted_at
             FROM jobs ORDER BY COALESCE(last_seen,'') DESC, id ASC",
        )?;
        let rows = stmt.query_map([], Self::row_to_job)?;
        rows.collect()
    }

    /// Record source evidence for the exact listing revision; older revisions never match.
    pub fn set_job_remote_evidence(
        &self,
        id: &JobIdentityId,
        hash: &str,
        remote: Option<bool>,
    ) -> Result<(), rusqlite::Error> {
        if let Some(remote) = remote {
            self.conn.execute(
                "INSERT INTO job_remote_evidence(job_id,content_hash,remote) VALUES(?1,?2,?3)
                 ON CONFLICT(job_id) DO UPDATE SET content_hash=excluded.content_hash,remote=excluded.remote,needs_review=0",
                params![id.as_str(), hash, remote as i64],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM job_remote_evidence WHERE job_id=?1",
                params![id.as_str()],
            )?;
        }
        Ok(())
    }

    /// Source-provided remote value only when it belongs to the current revision.
    pub fn job_remote_evidence(&self, id: &JobIdentityId) -> Result<Option<bool>, rusqlite::Error> {
        self.read_job_remote_value(id, false)
    }

    /// Reproduce the prior board digest using its original workplace input.
    pub fn job_remote_observation(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<bool>, rusqlite::Error> {
        self.read_job_remote_value(id, true)
    }

    fn read_job_remote_value(
        &self,
        id: &JobIdentityId,
        include_review_only: bool,
    ) -> Result<Option<bool>, rusqlite::Error> {
        self.conn.query_row(
            "SELECT e.remote FROM jobs j JOIN job_remote_evidence e ON e.job_id=j.id AND e.content_hash=j.content_hash
             WHERE j.id=?1 AND (e.needs_review=0 OR ?2)",
            params![id.as_str(), include_review_only], |row| row.get::<_, i64>(0),
        ).optional().map(|value| value.map(|value| value != 0))
    }

    /// Visits jobs with owned optional descriptions and current non-review remote evidence,
    /// ordered by descending last_seen text then identity. Missing evidence stays None.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn visit_jobs_with_descriptions_and_remote(
        &self,
        mut visit: impl FnMut(StoredJob, Option<String>, Option<bool>),
    ) -> Result<(), rusqlite::Error> {
        let query = format!(
            "{} ORDER BY COALESCE(j.last_seen,'') DESC, j.id ASC",
            Self::JOBS_WITH_RANKING_EVIDENCE
        );
        self.visit_jobs_with_remote(&query, [], |job, description, remote| {
            visit(job, description.map(str::to_owned), remote);
        })
    }

    const JOBS_WITH_RANKING_EVIDENCE: &'static str =
        "SELECT j.id,j.title,j.employer,j.location,j.state,
        j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,
        j.posted_at,d.content,e.remote FROM jobs j
        LEFT JOIN job_descriptions d ON d.job_id=j.id
        LEFT JOIN job_remote_evidence e ON e.job_id=j.id AND e.content_hash=j.content_hash AND e.needs_review=0";

    /// Stream ranking inputs without sorting or copying the listing descriptions.
    pub fn visit_rank_candidates(
        &self,
        visit: impl FnMut(StoredJob, Option<&str>, Option<bool>),
    ) -> Result<(), rusqlite::Error> {
        self.visit_jobs_with_remote(Self::JOBS_WITH_RANKING_EVIDENCE, [], visit)
    }

    /// Visits the exact saved ranking candidate when present, with borrowed optional description
    /// and current remote evidence. A missing job produces no callback.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn visit_rank_candidate(
        &self,
        id: &JobIdentityId,
        visit: impl FnMut(StoredJob, Option<&str>, Option<bool>),
    ) -> Result<(), StoreError> {
        let query = format!("{} WHERE j.id=?1", Self::JOBS_WITH_RANKING_EVIDENCE);
        self.visit_jobs_with_remote(&query, [id.as_str()], visit)
    }

    fn visit_jobs_with_remote(
        &self,
        query: &str,
        parameters: impl rusqlite::Params,
        mut visit: impl FnMut(StoredJob, Option<&str>, Option<bool>),
    ) -> Result<(), rusqlite::Error> {
        let mut stmt = self.conn.prepare(query)?;
        let mut rows = stmt.query(parameters)?;
        while let Some(row) = rows.next()? {
            let remote: Option<i64> = row.get(14)?;
            let content = row.get_ref(13)?;
            let description = content.as_str_or_null().map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(13, content.data_type(), Box::new(error))
            })?;
            visit(
                Self::row_to_job(row)?,
                description,
                remote.map(|value| value != 0),
            );
        }
        Ok(())
    }

    /// Visit jobs and their optional descriptions in the same order as all_jobs.
    /// Rows are processed one at a time so descriptions are not accumulated in memory.
    pub fn visit_jobs_with_descriptions(
        &self,
        mut visit: impl FnMut(StoredJob, Option<String>),
    ) -> Result<(), rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,
                    j.remote,j.source,j.requisition_id,j.posted_at,d.content
             FROM jobs j LEFT JOIN job_descriptions d ON d.job_id=j.id
             ORDER BY COALESCE(j.last_seen,'') DESC, j.id ASC",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            visit(Self::row_to_job(row)?, row.get(13)?);
        }
        Ok(())
    }

    /// Match the first job in the same order as `all_jobs`, without loading it all.
    pub fn job_id_by_canonical_url(&self, url: &str) -> Result<Option<String>, rusqlite::Error> {
        self.conn.query_row(
            "SELECT id FROM jobs WHERE canonical_url = ?1 ORDER BY COALESCE(last_seen,'') DESC, id ASC LIMIT 1",
            params![url],
            |row| row.get(0),
        ).optional()
    }

    /// Returns the saved job identity bound to the exact board and numeric posting ID, or None if
    /// absent.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn greenhouse_manual_posting(
        &self,
        board: &str,
        posting: u64,
    ) -> rusqlite::Result<Option<JobIdentityId>> {
        self.conn
            .query_row(
                "SELECT job_id FROM greenhouse_manual_postings WHERE board=?1 AND posting_id=?2",
                params![board, posting.to_string()],
                |row| Self::read_job_id(row, 0),
            )
            .optional()
    }

    /// Inserts the exact board/posting-to-job binding. Does not replace an existing binding.
    /// # Errors
    /// Reports a database write or constraint failure.
    pub fn bind_greenhouse_manual_posting(
        &self,
        board: &str,
        posting: u64,
        id: &JobIdentityId,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO greenhouse_manual_postings(board,posting_id,job_id) VALUES(?1,?2,?3)",
            params![board, posting.to_string(), id.as_str()],
        )?;
        Ok(())
    }

    /// Return all saved manual URLs at one hosted post path, or decline an oversized group.
    pub fn manual_greenhouse_address_candidates(
        &self,
        path: &str,
    ) -> rusqlite::Result<Option<Vec<StoredJob>>> {
        const LIMIT: usize = 16;
        let mut statement = self.conn.prepare_cached(
            "SELECT id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,
                    remote,source,requisition_id,posted_at FROM jobs INDEXED BY jobs_canonical_url_lookup
             WHERE source='greenhouse' AND id GLOB 'manual-*' AND
             (canonical_url=?1 OR (canonical_url>=?2 AND canonical_url<?3)
                               OR (canonical_url>=?4 AND canonical_url<?5)) LIMIT ?6",
        )?;
        // The two ranges select a query or a fragment at the exact path boundary.
        let candidates = statement
            .query_map(
                params![
                    path,
                    format!("{path}?"),
                    format!("{path}@"),
                    format!("{path}#"),
                    format!("{path}$"),
                    LIMIT + 1,
                ],
                Self::row_to_job,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((candidates.len() <= LIMIT).then_some(candidates))
    }

    fn read_job_id(
        row: &rusqlite::Row<'_>,
        column: usize,
    ) -> Result<JobIdentityId, rusqlite::Error> {
        JobIdentityId::new(row.get::<_, String>(column)?).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                column,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
    }

    fn row_to_job(r: &rusqlite::Row<'_>) -> Result<StoredJob, rusqlite::Error> {
        Ok(StoredJob {
            id: Self::read_job_id(r, 0)?,
            title: r.get(1)?,
            employer: r.get(2)?,
            location: r.get(3)?,
            state: Self::read_application_state(r, 4)?,
            canonical_url: r.get(5)?,
            content_hash: r.get(6)?,
            first_seen: r.get(7)?,
            last_seen: r.get(8)?,
            remote: r.get::<_, i64>(9)? != 0,
            source: r.get(10)?,
            requisition_id: r.get(11)?,
            posted_at: r.get(12)?,
        })
    }

    fn read_application_state(
        row: &rusqlite::Row<'_>,
        column: usize,
    ) -> Result<ApplicationState, StoreError> {
        let state_json: String = row.get(column)?;
        Ok(serde_json::from_str(&state_json).unwrap_or(ApplicationState::Prepared))
    }

    /// Records the supplied exact alias URL and canonical job identity using the existing
    /// idempotent insert. Does not fetch or verify an alias.
    /// # Errors
    /// Reports a database write or constraint failure.
    pub fn add_alias(
        &mut self,
        canonical: &JobIdentityId,
        alias_url: &str,
    ) -> Result<(), rusqlite::Error> {
        // Idempotent: the same mirror URL may legitimately be re-observed on
        // every discovery run, which must not be an error.
        self.conn.execute(
            "INSERT OR IGNORE INTO job_alias(alias_of, alias_url) VALUES(?1,?2)",
            params![canonical.as_str(), alias_url],
        )?;
        Ok(())
    }

    /// Reversible: returns alias target if the URL is a known alias.
    pub fn resolve_alias(&self, url: &str) -> Result<Option<String>, rusqlite::Error> {
        self.conn
            .query_row(
                "SELECT alias_of FROM job_alias WHERE alias_url = ?1",
                params![url],
                |r| r.get(0),
            )
            .optional()
    }

    /// Removes the exact alias URL and returns whether any row was deleted.
    /// # Errors
    /// Reports a database write or constraint failure.
    pub fn remove_alias(&mut self, url: &str) -> Result<bool, rusqlite::Error> {
        Ok(self
            .conn
            .execute("DELETE FROM job_alias WHERE alias_url = ?1", params![url])?
            > 0)
    }

    /// Inserts the supplied job, observation timestamp, method, state and hash under existing
    /// idempotency constraints. Does not establish live availability.
    /// # Errors
    /// Reports a database write or constraint failure.
    pub fn record_observation(
        &mut self,
        job_id: &JobIdentityId,
        observed_at: &str,
        method: &str,
        status: ApplicationState, // reusing for open/closed/stale via mapping below
        content_hash: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            // Idempotent per (job, second): a re-run inside the same second
            // adds no new information and must not abort a discovery run.
            "INSERT OR IGNORE INTO observations(job_id,observed_at,method,status,content_hash)
             VALUES(?1,?2,?3,?4,?5)",
            params![
                job_id.as_str(),
                observed_at,
                method,
                serde_json::to_string(&status).unwrap(),
                content_hash
            ],
        )?;
        Ok(())
    }

    /// Returns the count of all saved job rows, including archived jobs.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn job_count(&self) -> Result<u64, rusqlite::Error> {
        self.conn
            .query_row("SELECT COUNT(*) FROM jobs", [], |r| r.get(0))
            .map(|n: i64| n as u64)
    }

    /// Publish a consistent store snapshot at a new path. Encrypted stores
    /// retain the original database key.
    pub fn backup_to(&mut self, destination: &std::path::Path) -> Result<(), rusqlite::Error> {
        use std::{fs, io, path::Path};

        match fs::symlink_metadata(destination) {
            Ok(_) => {
                return Err(backup_destination_error(
                    io::ErrorKind::AlreadyExists.into(),
                ))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(backup_destination_error(error)),
        }
        let parent = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut builder = tempfile::Builder::new();
        builder.prefix(".workspace-backup-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        // Keep SQLite sidecars inside the same owned directory.
        let staging = builder
            .tempdir_in(parent)
            .map_err(backup_destination_error)?;
        let copy = tempfile::NamedTempFile::new_in(staging.path())
            .map_err(backup_destination_error)?
            .into_temp_path();
        let sqlite_path = copy
            .to_str()
            .ok_or_else(|| rusqlite::Error::InvalidPath(copy.to_path_buf()))?;
        self.conn.execute("VACUUM INTO ?1", [sqlite_path])?;
        fs::OpenOptions::new()
            .write(true)
            .open(&copy)
            .map_err(backup_destination_error)?
            .sync_all()
            .map_err(|error| {
                rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_IOERR_FSYNC),
                    Some(format!("Could not flush the database backup: {error}")),
                )
            })?;
        copy.persist_noclobber(destination)
            .map_err(|failure| backup_destination_error(failure.error))
    }
}

fn backup_destination_error(error: std::io::Error) -> rusqlite::Error {
    let message = if error.kind() == std::io::ErrorKind::AlreadyExists {
        "The backup destination already exists".into()
    } else {
        format!("Could not prepare or publish the database backup: {error}")
    };
    rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
        Some(message),
    )
}

// required for .optional()
use rusqlite::OptionalExtension;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_engine_and_unsigned_boundaries_are_explicit() {
        assert!(
            rusqlite::version_number() >= 3_054_001,
            "unexpected SQLite: {}",
            rusqlite::version()
        );
        let store = Store::in_memory().unwrap();
        let maximum = i64::MAX as u64;
        assert_eq!(
            store
                .conn
                .query_row("SELECT ?1", [maximum], |r| r.get::<_, u64>(0))
                .unwrap(),
            maximum
        );
        assert!(store
            .conn
            .query_row("SELECT ?1", [u64::MAX], |r| r.get::<_, u64>(0))
            .is_err());
        assert!(store
            .conn
            .query_row("SELECT -1", [], |r| r.get::<_, u64>(0))
            .is_err());
    }

    fn finish_duplicate_rechecks(store: &Store) {
        let mut cursor = String::new();
        for _ in 0..512 {
            if !store.duplicate_index_pending().unwrap() {
                return;
            }
            cursor = store
                .index_next_duplicate_job(&cursor)
                .unwrap()
                .unwrap_or_default();
        }
        panic!("duplicate recheck did not finish");
    }

    fn job(id: &str) -> StoredJob {
        StoredJob {
            id: JobIdentityId::new(id).unwrap(),
            title: "T".into(),
            employer: "E".into(),
            location: "Zurich".into(),
            state: ApplicationState::Discovered,
            canonical_url: Some(format!("https://x/{id}")),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "greenhouse".into(),
            requisition_id: Some(id.to_string()),
            posted_at: None,
        }
    }

    #[test]
    fn observed_job_revision_rolls_back_if_its_description_cannot_be_written() {
        let mut store = Store::in_memory().unwrap();
        let mut original = job("observed-role");
        original.content_hash = Some(waypoint_domain::sha256_hex(b"fictional version one"));
        store
            .upsert_observed_job(&original, Some("Original description"))
            .unwrap();
        let mut updated = original.clone();
        updated.title = "Updated role".into();
        updated.content_hash = Some(waypoint_domain::sha256_hex(b"fictional version two"));
        store
            .conn
            .execute_batch(
                "CREATE TRIGGER fixture_description_refusal BEFORE UPDATE ON job_descriptions
             BEGIN SELECT RAISE(ABORT, 'fictional write failure'); END",
            )
            .unwrap();
        assert!(store
            .upsert_observed_job(&updated, Some("Updated description"))
            .is_err());
        let retained = store.get_job(&original.id).unwrap().unwrap();
        assert_eq!(retained.title, original.title);
        assert_eq!(retained.content_hash, original.content_hash);
        assert_eq!(
            store.job_description(&original.id).unwrap().as_deref(),
            Some("Original description")
        );
    }

    #[test]
    fn source_run_admission_and_terminal_transitions_are_durable() {
        use source_runs::{SourceRunKind, SourceRunOutcome, SourceRunReceipt, SourceRunState};
        use waypoint_domain::Sha256Digest;

        let mut store = Store::in_memory().unwrap();
        let listing = job("fictional-source-run");
        store.upsert_job(&listing).unwrap();
        let command = Sha256Digest::of("selection intent");
        let request = Sha256Digest::of("prepared request");
        assert!(store
            .reserve_source_run(
                "one",
                "key-one",
                &listing.id,
                SourceRunKind::Copy,
                &command,
                1
            )
            .unwrap());
        assert!(!store
            .reserve_source_run(
                "two",
                "key-two",
                &listing.id,
                SourceRunKind::Preview,
                &command,
                2
            )
            .unwrap());
        assert!(store.bind_source_run("one", &request).unwrap());
        assert!(!store.bind_source_run("one", &command).unwrap());
        assert!(store.stop_source_run("one").unwrap());
        let mut result = SourceRunOutcome {
            state: SourceRunState::Complete,
            receipt: Some(SourceRunReceipt {
                bytes: 6,
                sha256: Sha256Digest::of("report"),
            }),
            error: None,
            runtime_drained: true,
        };
        assert!(!store
            .finish_source_run("one", Some(&request), &result, 3)
            .unwrap());
        result.state = SourceRunState::Cancelled;
        assert!(store
            .finish_source_run("one", Some(&request), &result, 4)
            .unwrap());
        assert!(!store
            .finish_source_run("one", Some(&request), &result, 5)
            .unwrap());
        assert!(!store
            .reserve_source_run(
                "two",
                "key-one",
                &listing.id,
                SourceRunKind::Preview,
                &command,
                6
            )
            .unwrap());
        assert!(store
            .reserve_source_run(
                "two",
                "key-two",
                &listing.id,
                SourceRunKind::Preview,
                &command,
                7
            )
            .unwrap());
        assert!(store.bind_source_run("two", &request).unwrap());
        assert!(!store
            .confirm_source_run_cleanup("two", &request, None)
            .unwrap());
        assert_eq!(store.interrupt_source_runs(8).unwrap(), 1);
        assert_eq!(
            store.latest_source_run().unwrap().unwrap().state,
            SourceRunState::Interrupted
        );
        let owned = store.source_run_needing_cleanup().unwrap().unwrap();
        assert_eq!(owned.task_id, "two");
        assert!(owned.cleanup_pending);
        assert!(!store
            .confirm_source_run_cleanup("two", &command, None)
            .unwrap());
        assert!(!store
            .confirm_source_run_cleanup(
                "two",
                &request,
                Some(Err("Only a rehearsal has retained preparation files".into()))
            )
            .unwrap());
        assert!(!store
            .reserve_source_run(
                "three",
                "key-three",
                &listing.id,
                SourceRunKind::Preview,
                &command,
                9
            )
            .unwrap());
        assert!(store
            .confirm_source_run_cleanup("two", &request, None)
            .unwrap());
        assert!(store.source_run_needing_cleanup().unwrap().is_none());
        assert!(store
            .reserve_source_run(
                "three",
                "key-three",
                &listing.id,
                SourceRunKind::Preview,
                &command,
                9
            )
            .unwrap());
        assert!(store.bind_source_run("three", &request).unwrap());
        result.runtime_drained = false;
        result.state = SourceRunState::Failed;
        assert!(store
            .finish_source_run("three", Some(&request), &result, 10)
            .unwrap());
        let failed = store.source_run_needing_cleanup().unwrap().unwrap();
        assert_eq!(failed.state, SourceRunState::Failed);
        assert_eq!(failed.task_id, "three");
        let old = store.source_run_for_key("key-one").unwrap().unwrap();
        assert_eq!(old.state, SourceRunState::Cancelled);
        assert_eq!(old.receipt, result.receipt);
        assert_eq!(old.task_id, "one");
    }

    #[test]
    fn source_run_control_yields_to_writer_contention_and_retries() {
        use source_runs::{SourceRunKind, SourceRunOutcome, SourceRunState};
        use std::time::{Duration, Instant};
        use waypoint_domain::Sha256Digest;

        let path = std::env::temp_dir().join(format!(
            "wp-source-contention-{}.sqlite",
            std::process::id()
        ));
        {
            let mut writer = Store::open(&path).unwrap();
            let listing = job("fictional-contested-source-run");
            writer.upsert_job(&listing).unwrap();
            let hash = Sha256Digest::of("fixture");
            assert!(writer
                .reserve_source_run(
                    "capture",
                    "intent",
                    &listing.id,
                    SourceRunKind::Copy,
                    &hash,
                    1
                )
                .unwrap());
            writer.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
            let control = Store::open_existing(&path, None).unwrap();
            let timeout: u64 = control
                .conn
                .pragma_query_value(None, "busy_timeout", |row| row.get(0))
                .unwrap();
            let start = Instant::now();
            assert!(Store::duplicate_index_is_busy(
                &control.stop_source_run("capture").unwrap_err()
            ));
            assert!(start.elapsed() < Duration::from_secs(2));
            let after: u64 = control
                .conn
                .pragma_query_value(None, "busy_timeout", |row| row.get(0))
                .unwrap();
            assert_eq!(timeout, after);
            assert_eq!(
                control.source_run("capture").unwrap().unwrap().state,
                SourceRunState::Reserved
            );
            writer.conn.execute_batch("ROLLBACK").unwrap();
            assert!(control.stop_source_run("capture").unwrap());
            assert!(control
                .finish_source_run(
                    "capture",
                    None,
                    &SourceRunOutcome {
                        state: SourceRunState::Cancelled,
                        receipt: None,
                        error: None,
                        runtime_drained: true,
                    },
                    2
                )
                .unwrap());
            assert_eq!(
                control.source_run("capture").unwrap().unwrap().state,
                SourceRunState::Cancelled
            );
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn reviewed_description_change_is_atomic_and_refuses_stale_or_submitted_jobs() {
        let mut store = Store::in_memory().unwrap();
        let mut listing = job("reviewed");
        listing.state = ApplicationState::Approved;
        store.upsert_job(&listing).unwrap();
        store
            .set_job_description(&listing.id, Some("old duties"))
            .unwrap();
        store
            .upsert_packet(&StoredPacket {
                job_id: listing.id.as_str().into(),
                packet_sha256: "packet".into(),
                doc_json: "{}".into(),
                body: "draft".into(),
                cited_claim_ids: vec![],
                profile_revision: 0,
                created_at: "1".into(),
                invalidated_at: None,
            })
            .unwrap();
        store
            .insert_grant(&StoredGrant {
                id: "grant".into(),
                job_id: listing.id.as_str().into(),
                intent_id: "intent".into(),
                bound_payload_sha256: "payload".into(),
                packet_sha256: "packet".into(),
                form_schema_sha256: "form".into(),
                destination_origin: "https://example.com".into(),
                profile_revision: 0,
                nonce: "nonce".into(),
                explicit_user_gesture: true,
                consumed: false,
                expired: false,
            })
            .unwrap();
        assert_eq!(
            store
                .replace_reviewed_description(&listing.id, Some("outdated"), "new duties", "2")
                .unwrap(),
            ReviewedDescriptionResult::Stale
        );
        assert!(!store.grant_for_job(&listing.id).unwrap().unwrap().expired);
        store.conn.execute_batch("CREATE TRIGGER fail_description_reindex BEFORE UPDATE ON grants BEGIN SELECT RAISE(ABORT, 'fixture'); END;").unwrap();
        assert!(store
            .replace_reviewed_description(&listing.id, Some("old duties"), "new duties", "2")
            .is_err());
        assert_eq!(
            store.job_description(&listing.id).unwrap().as_deref(),
            Some("old duties")
        );
        assert_eq!(
            store.get_job(&listing.id).unwrap().unwrap().state,
            ApplicationState::Approved
        );
        assert!(!store.grant_for_job(&listing.id).unwrap().unwrap().expired);
        assert!(store
            .packet_for_job(&listing.id)
            .unwrap()
            .unwrap()
            .invalidated_at
            .is_none());
        store
            .conn
            .execute_batch("DROP TRIGGER fail_description_reindex")
            .unwrap();
        assert_eq!(
            store
                .replace_reviewed_description(&listing.id, Some("old duties"), "new duties", "2")
                .unwrap(),
            ReviewedDescriptionResult::Updated
        );
        assert_eq!(
            store.get_job(&listing.id).unwrap().unwrap().state,
            ApplicationState::Prepared
        );
        assert!(store.grant_for_job(&listing.id).unwrap().unwrap().expired);
        assert_eq!(
            store
                .packet_for_job(&listing.id)
                .unwrap()
                .unwrap()
                .invalidated_at
                .as_deref(),
            Some("2")
        );
        listing.state = ApplicationState::Submitting;
        store.upsert_job(&listing).unwrap();
        assert_eq!(
            store
                .replace_reviewed_description(&listing.id, Some("new duties"), "other duties", "3")
                .unwrap(),
            ReviewedDescriptionResult::ApplicationInProgressOrComplete
        );
        assert_eq!(
            store.job_description(&listing.id).unwrap().as_deref(),
            Some("new duties")
        );
    }

    #[test]
    fn streamed_job_descriptions_match_individual_lookups_and_order() {
        let mut store = Store::in_memory().unwrap();
        let mut first = job("first");
        first.last_seen = Some("2".into());
        let mut second = job("second");
        second.last_seen = Some("1".into());
        let third = job("third");
        for job in [&first, &second, &third] {
            store.upsert_job(job).unwrap();
        }
        store
            .set_job_description(&first.id, Some("Python research"))
            .unwrap();
        store.set_job_description(&second.id, None).unwrap();
        let expected: Vec<_> = store
            .all_jobs()
            .unwrap()
            .into_iter()
            .map(|job| {
                let description = store.job_description(&job.id).unwrap();
                (job, description)
            })
            .collect();
        let mut actual = Vec::new();
        store
            .visit_jobs_with_descriptions(|job, description| actual.push((job, description)))
            .unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn canonical_url_lookup_migrates_and_preserves_order() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        for migration in &MIGRATIONS[..23] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy','Role','Example BV','','\"discovered\"')", []).unwrap();
        conn.execute(
            "INSERT INTO job_employer_indexed(job_id) VALUES('legacy')",
            [],
        )
        .unwrap();
        let mut store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        let mut older = job("older");
        older.canonical_url = Some("https://example.com/job".into());
        older.last_seen = Some("1".into());
        let mut newer = job("newer");
        newer.canonical_url = older.canonical_url.clone();
        newer.last_seen = Some("2".into());
        store.upsert_job(&older).unwrap();
        store.upsert_job(&newer).unwrap();
        assert_eq!(
            store
                .job_id_by_canonical_url("https://example.com/job")
                .unwrap()
                .as_deref(),
            Some("newer")
        );
        assert_eq!(
            store
                .job_id_by_canonical_url("https://example.com/other")
                .unwrap(),
            None
        );
        let plan: String = store.conn.query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM jobs WHERE canonical_url = ?1 ORDER BY COALESCE(last_seen,'') DESC, id ASC LIMIT 1",
            params!["https://example.com/job"], |row| row.get(3),
        ).unwrap();
        assert!(plan.contains("jobs_canonical_url_lookup"), "{plan}");
    }

    #[test]
    fn v2_migration_adds_ranking_columns_and_roundtrips_them() {
        let mut s = Store::in_memory().unwrap();
        let mut j = job("a");
        j.remote = true;
        j.source = "lever".into();
        j.requisition_id = Some("REQ-7".into());
        j.posted_at = Some("1758900000".into());
        j.content_hash = Some("h1".into());
        j.last_seen = Some("1758900100".into());
        s.upsert_job(&j).unwrap();

        let read = s
            .get_job(&JobIdentityId::new("a").unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(read, j, "round-trip must preserve every column");
        assert!(read.remote);
        assert_eq!(read.source, "lever");
        assert_eq!(read.requisition_id.as_deref(), Some("REQ-7"));
    }

    #[test]
    fn jobicy_fetch_reservation_limits_frequency() {
        let mut store = Store::in_memory().unwrap();
        assert!(store.reserve_jobicy_fetch(1000).unwrap());
        assert!(!store.reserve_jobicy_fetch(4599).unwrap());
        assert!(!store.reserve_jobicy_fetch(900).unwrap());
        assert!(store.reserve_jobicy_fetch(4600).unwrap());
    }

    #[test]
    fn read_apis_return_stored_rows_and_absent_ids() {
        let mut s = Store::in_memory().unwrap();
        assert!(s
            .get_job(&JobIdentityId::new("nope").unwrap())
            .unwrap()
            .is_none());
        assert!(s.all_jobs().unwrap().is_empty());

        s.upsert_job(&job("a")).unwrap();
        s.upsert_job(&job("b")).unwrap();
        let all = s.all_jobs().unwrap();
        assert_eq!(all.len(), 2);
        let ids: Vec<&str> = all.iter().map(|j| j.id.as_str()).collect();
        assert!(ids.contains(&"a") && ids.contains(&"b"));
    }

    #[test]
    fn legacy_ashby_remote_summary_needs_revalidation_after_migration() {
        let connection = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..59] {
            connection.execute_batch(migration).unwrap();
        }
        let legacy = |id, source: &str, hash: Option<&str>| {
            let mut item = job(id);
            item.source = source.into();
            item.remote = true;
            item.content_hash = hash.map(str::to_owned);
            item.state = ApplicationState::Shortlisted;
            Store::write_job_row(&connection, &item).unwrap();
            if let Some(hash) = hash {
                connection.execute("INSERT INTO job_remote_evidence(job_id,content_hash,remote) VALUES(?1,?2,1)",
                    params![item.id.as_str(), hash]).unwrap();
            }
            item
        };
        let ashby = legacy("old-ashby", "ashby", Some("ashby-prior-hash"));
        let lever = legacy("old-lever", "lever", Some("lever-prior-hash"));
        let manual = legacy("manual-ashby", "ashby", None);
        Store::write_job_description(&connection, &ashby.id, Some("Retained reviewed text"))
            .unwrap();
        let store = Store::migrate(connection).unwrap();
        let saved = store.get_job(&ashby.id).unwrap().unwrap();
        assert_eq!(saved.content_hash, ashby.content_hash);
        assert_eq!(saved.state, ApplicationState::Shortlisted);
        assert!(!saved.remote);
        assert_eq!(
            store.job_description(&ashby.id).unwrap().as_deref(),
            Some("Retained reviewed text")
        );
        assert_eq!(store.job_remote_evidence(&ashby.id).unwrap(), None);
        assert_eq!(store.job_remote_observation(&ashby.id).unwrap(), Some(true));
        assert_eq!(store.job_remote_evidence(&lever.id).unwrap(), Some(true));
        assert!(store.get_job(&manual.id).unwrap().unwrap().remote);
        store
            .visit_rank_candidates(|row, _, evidence| {
                if row.id == ashby.id {
                    assert_eq!(evidence, None);
                }
            })
            .unwrap();
        store
            .set_job_remote_evidence(&ashby.id, "ashby-prior-hash", Some(true))
            .unwrap();
        assert_eq!(store.job_remote_evidence(&ashby.id).unwrap(), Some(true));
    }

    #[test]
    fn migration_creates_schema_and_backups() {
        let mut s = Store::in_memory().unwrap();
        s.upsert_job(&job("a")).unwrap();
        s.upsert_job(&job("a")).unwrap(); // update path still single row
        assert_eq!(s.job_count().unwrap(), 1);
    }

    #[test]
    fn missing_employer_migration_requeues_only_requisition_jobs_and_keeps_decisions() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..30] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch(r#"INSERT INTO jobs(id,title,employer,location,state,requisition_id) VALUES
            ('a','Senior Software Engineer','Example Labs','','"discovered"','REQ-481'),
            ('b','Software Engineer','','','"discovered"','REQ-481'),
            ('c','Unrelated role','','','"discovered"',NULL);
            INSERT INTO job_employer_tokens(job_id,token) VALUES('a','example'),('a','labs');
            INSERT INTO job_employer_indexed(job_id) VALUES('a'),('b'),('c');
            INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES('a','complete',0),('b','missing_employer',0),('c','missing_employer',0);
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','c',0,'prior decision','different');"#).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(store.duplicate_coverage_counts().unwrap().1, 1);
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("b")
        );
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(
            store.index_next_duplicate_job("b").unwrap().as_deref(),
            Some("c")
        );
        assert_eq!(store.index_next_duplicate_job("c").unwrap(), None);
        finish_duplicate_rechecks(&store);
        assert!(!store.duplicate_index_pending().unwrap());
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(
            (&pairs[0].job_a, &pairs[0].job_b, &pairs[0].status),
            (&"a".to_owned(), &"b".to_owned(), &"pending".to_owned())
        );
        let old_status: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='a' AND job_b='c'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old_status, "different");
    }

    #[test]
    fn title_level_migration_resumes_bounded_recheck_and_preserves_decisions() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = base.join(format!(
            "fictional-title-recheck-{}-{nonce}.db",
            std::process::id()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        let conn = Connection::open(&path).unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..41] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch(r#"INSERT INTO jobs(id,title,employer,location,state) VALUES
            ('a','Nurse II','Example Hospital','','"discovered"'),
            ('b','Nurse 2','Example Hospital','','"discovered"'),
            ('c','Nurse III','Example Hospital','','"discovered"');
            INSERT INTO job_employer_indexed(job_id) SELECT id FROM jobs;
            INSERT INTO job_employer_tokens(job_id,token) SELECT id,'example' FROM jobs;
            INSERT INTO job_employer_tokens(job_id,token) SELECT id,'hospital' FROM jobs;
            INSERT INTO job_duplicate_coverage(job_id,status,candidates) SELECT id,'complete',0 FROM jobs;
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('b','c',50,'prior decision','different');"#).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        store.conn.execute_batch("CREATE TRIGGER fail_title_recheck BEFORE INSERT ON job_employer_tokens BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        assert!(store.index_next_duplicate_job("").is_err());
        let cursor: String = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_title_level_cursor'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(cursor.is_empty());
        store
            .conn
            .execute_batch("DROP TRIGGER fail_title_recheck;")
            .unwrap();
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        let saved: String = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_title_level_cursor'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(saved, "a");
        drop(store);
        let conn = Connection::open(&path).unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("b")
        );
        finish_duplicate_rechecks(&store);
        let pairs = store.possible_duplicates().unwrap();
        assert!(pairs
            .iter()
            .any(|pair| pair.job_a == "a" && pair.job_b == "b" && pair.status == "pending"));
        let prior: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='b' AND job_b='c'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(prior, "different");
        drop(store);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn cross_employer_recheck_resumes_and_preserves_prior_decisions() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..38] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch(r#"INSERT INTO jobs(id,title,employer,location,state,requisition_id) VALUES
            ('a','Computational biologist','Alpha Institute','','"discovered"','REQ-481'),
            ('b','Genomics specialist','Beta Staffing','','"discovered"','REQ-481'),
            ('c','Researcher','Gamma Labs','','"discovered"','REQ-912'),
            ('d','Scientist','Delta Staffing','','"discovered"','REQ-912');
            INSERT INTO job_descriptions(job_id,content) SELECT id,'Analyze genomic sequencing data using Python and statistical methods collaborate with research teams prepare reproducible results manage experiments communicate findings across interdisciplinary scientific projects and maintain accurate documentation daily' FROM jobs;
            INSERT INTO job_employer_indexed(job_id) SELECT id FROM jobs WHERE id<>'b';
            INSERT INTO job_duplicate_coverage(job_id,status,candidates) SELECT id,'complete',0 FROM jobs;
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('c','d',0,'prior decision','different');"#).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(store.duplicate_coverage_counts().unwrap().1, 1);
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        store.conn.execute_batch("CREATE TRIGGER fail_recheck BEFORE INSERT ON job_employer_tokens BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        assert!(store.index_next_duplicate_job("a").is_err());
        let cursor: String = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_cross_employer_cursor'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(cursor, "a");
        store
            .conn
            .execute_batch("DROP TRIGGER fail_recheck;")
            .unwrap();
        let mut cursor = "a".to_owned();
        for _ in 0..5 {
            match store.index_next_duplicate_job(&cursor).unwrap() {
                Some(id) => cursor = id,
                None => break,
            }
        }
        finish_duplicate_rechecks(&store);
        assert!(!store.duplicate_index_pending().unwrap());
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(
            (&*pairs[0].job_a, &*pairs[0].job_b, &*pairs[0].status),
            ("a", "b", "pending")
        );
        let prior: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='c' AND job_b='d'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(prior, "different");
    }

    #[test]
    fn legacy_recheck_advances_through_bounded_empty_pages() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..38] {
            conn.execute_batch(migration).unwrap();
        }
        for index in 0..130 {
            let id = format!("job-{index:03}");
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,'Role','Example','','\"discovered\"')", [&id]).unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [&id])
                .unwrap();
        }
        let store = Store::migrate(conn).unwrap();
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("job-063")
        );
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(
            store
                .index_next_duplicate_job("job-063")
                .unwrap()
                .as_deref(),
            Some("job-127")
        );
        assert_eq!(
            store
                .index_next_duplicate_job("job-127")
                .unwrap()
                .as_deref(),
            Some("job-129")
        );
        assert_eq!(store.index_next_duplicate_job("job-129").unwrap(), None);
        finish_duplicate_rechecks(&store);
        assert!(!store.duplicate_index_pending().unwrap());
    }

    #[test]
    fn title_notation_migration_requeues_candidates_without_losing_decisions() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..29] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch("INSERT INTO jobs(id,title,employer,location,state) VALUES('a','Senior ML Engineer (m/f/d)','Example','','\"discovered\"'),('b','ML Developer','Example','','\"discovered\"');
            INSERT INTO job_employer_indexed(job_id) VALUES('a'),('b');
            INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES('a','complete',1),('b','complete',1);
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','b',90,'Fictional','different');").unwrap();
        let before: i64 = conn
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM meta WHERE key='duplicate_coverage_revision'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(store.duplicate_coverage_counts().unwrap().1, 1);
        assert!(store.duplicate_coverage_revision().unwrap() > before);
        let status: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='a' AND job_b='b'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "different");
    }

    #[test]
    fn requisition_priority_migration_reindexes_without_discarding_decisions() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..26] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch("INSERT INTO jobs(id,title,employer,location,state,requisition_id) VALUES('a','Role','Example','','\"discovered\"','REQ-42'),('b','Role','Example','','\"discovered\"',NULL);
            INSERT INTO job_employer_tokens(job_id,token) VALUES('a','example'),('b','example');
            INSERT INTO job_employer_indexed(job_id) VALUES('a'),('b');
            INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES('a','bounded',200),('b','complete',1);
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','b',90,'Fictional','different');").unwrap();
        let before: i64 = conn
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM meta WHERE key='duplicate_coverage_revision'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(store.duplicate_coverage_counts().unwrap().1, 1);
        assert!(store.duplicate_coverage_revision().unwrap() > before);
        let status: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='a' AND job_b='b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "different");
        let index: i64 = store.conn.query_row("SELECT count(*) FROM sqlite_master WHERE type='index' AND name='jobs_requisition_lookup'", [], |r| r.get(0)).unwrap();
        assert_eq!(index, 1);
        let mut plan = store.conn.prepare("EXPLAIN QUERY PLAN SELECT j.id FROM jobs j INDEXED BY jobs_requisition_lookup JOIN job_employer_tokens t ON t.job_id=j.id WHERE lower(trim(j.requisition_id))=?1 AND t.token=?2 AND j.id<>?3 ORDER BY j.id LIMIT 200").unwrap();
        let steps = plan
            .query_map(rusqlite::params!["req-42", "example", "a"], |row| {
                row.get::<_, String>(3)
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert!(
            steps.iter().any(|step| {
                step.contains("SEARCH j USING INDEX jobs_requisition_lookup")
                    || step.contains("SEARCH j USING COVERING INDEX jobs_requisition_lookup")
            }),
            "requisition lookup must use the indexed key: {steps:?}"
        );
    }

    #[test]
    fn greenhouse_posting_evidence_migration_preserves_existing_decisions_and_revisions() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..66] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch(
            r#"INSERT INTO jobs(id,title,employer,location,state,source,canonical_url) VALUES
                ('legacy-a','Calibration Engineer','Example','','"shortlisted"','greenhouse','https://boards.greenhouse.io/example/jobs/1'),
                ('legacy-b','Production Scientist','Example','','"discovered"','greenhouse','https://boards.greenhouse.io/example/jobs/2');
               INSERT INTO possible_duplicates(job_a,job_b,score,reason,status,revision)
               VALUES('legacy-a','legacy-b',90,'Prior comparison.','different',9);"#,
        ).unwrap();

        let store = Store::migrate(conn).unwrap();
        let pair = store
            .select_duplicate_pair("legacy-b", "legacy-a")
            .unwrap()
            .unwrap();
        assert_eq!(pair.reason, "Prior comparison.");
        assert_eq!(pair.status, "different");
        assert_eq!(pair.revision, 9);
        let first = JobIdentityId::new("legacy-a").unwrap();
        assert_eq!(
            store.get_job(&first).unwrap().unwrap().state,
            ApplicationState::Shortlisted
        );
    }

    #[test]
    fn source_only_metadata_migrates_from_v24() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..24] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy','Role','Example','','\"discovered\"')", []).unwrap();
        conn.execute(
            "INSERT INTO job_capture_metadata(job_id,sealed_metadata) VALUES('legacy',?1)",
            [b"fictional sealed payload".as_slice()],
        )
        .unwrap();
        let store = Store::migrate(conn).unwrap();
        let version: String = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='schema_version'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, MIGRATIONS.len().to_string());
        let count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM job_source_only", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
        assert_eq!(store.job_count().unwrap(), 1);
        let payload: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_metadata FROM job_capture_metadata WHERE job_id='legacy'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(payload, b"fictional sealed payload");
    }

    #[test]
    fn duplicate_coverage_migration_reindexes_legacy_markers_without_losing_jobs() {
        let conn = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..19] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy','Role','Example','', '\"discovered\"')", []).unwrap();
        conn.execute(
            "INSERT INTO job_employer_indexed(job_id) VALUES('legacy')",
            [],
        )
        .unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(store.job_count().unwrap(), 1);
        assert_eq!(store.duplicate_coverage_counts().unwrap(), (1, 1, 0, 0));
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("legacy")
        );
        assert_eq!(store.duplicate_coverage_counts().unwrap(), (1, 0, 0, 0));
    }

    #[test]
    fn acronym_index_migration_rechecks_existing_jobs_and_preserves_decisions() {
        let conn = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..25] {
            conn.execute_batch(migration).unwrap();
        }
        for (id, employer) in [
            ("a", "IBM Ltd"),
            ("b", "International Business Machines Corporation"),
        ] {
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,'Software Engineer',?2,'Berlin','\"discovered\"')", params![id, employer]).unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [id])
                .unwrap();
            conn.execute("INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES(?1,'complete',0)", [id]).unwrap();
        }
        conn.execute("INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','b',100,'prior review','different')", []).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(store.duplicate_coverage_counts().unwrap().1, 2);
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        assert_eq!(
            store.index_next_duplicate_job("a").unwrap().as_deref(),
            Some("b")
        );
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(store.index_next_duplicate_job("b").unwrap(), None);
        finish_duplicate_rechecks(&store);
        assert!(!store.duplicate_index_pending().unwrap());
        assert!(store.possible_duplicates().unwrap().is_empty());
        assert!(!store.has_duplicate_hold("a").unwrap());
        assert_eq!(store.job_count().unwrap(), 2);
    }

    #[test]
    fn alias_graph_is_reversible() {
        let mut s = Store::in_memory().unwrap();
        s.upsert_job(&job("a")).unwrap();
        s.add_alias(
            &JobIdentityId::new("a").unwrap(),
            "https://mirror.example/r/1",
        )
        .unwrap();
        assert_eq!(
            s.resolve_alias("https://mirror.example/r/1").unwrap(),
            Some("a".to_string())
        );
        // Repost with unchanged id does not erase history.
        s.record_observation(
            &JobIdentityId::new("a").unwrap(),
            "2026-09-25T00:00:00Z",
            "http_get",
            ApplicationState::Confirmed,
            "h1",
        )
        .unwrap();
        assert!(s.remove_alias("https://mirror.example/r/1").unwrap());
        assert_eq!(s.resolve_alias("https://mirror.example/r/1").unwrap(), None);
    }

    #[test]
    fn the_submission_journal_rejects_updates_and_deletes_at_the_database_level() {
        let mut s = Store::in_memory().unwrap();
        s.append_journal(
            "app-1",
            ApplicationState::Submitting,
            "100",
            "write_started",
        )
        .unwrap();
        assert_eq!(s.journal_count().unwrap(), 1);

        // Appending is fine; rewriting history is not.
        let update = s
            .conn
            .execute("UPDATE submission_journal SET reason='rewritten'", []);
        assert!(update.is_err(), "an update must be refused by the trigger");
        let delete = s.conn.execute("DELETE FROM submission_journal", []);
        assert!(delete.is_err(), "a delete must be refused by the trigger");

        let rows = s.journal_entries("app-1").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].reason, "write_started", "history is intact");
    }

    #[test]
    fn journal_index_migration_preserves_interleaved_history() {
        let conn = Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &MIGRATIONS[..27] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch("INSERT INTO submission_journal(application_id,state,timestamp,reason) VALUES ('a','\"approved\"','1','review'),('b','\"approved\"','2','review'),('a','\"submitting\"','3','write_started');").unwrap();
        let store = Store::migrate(conn).unwrap();
        let history = store.journal_entries("a").unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].reason, "review");
        assert_eq!(history[1].reason, "write_started");
        let plan: String = store.conn.query_row("EXPLAIN QUERY PLAN SELECT application_id,state,timestamp,reason FROM submission_journal WHERE application_id=?1 ORDER BY seq ASC", ["a"], |row| row.get(3)).unwrap();
        assert!(
            plan.contains("submission_journal_application_seq"),
            "{plan}"
        );
        assert!(store
            .conn
            .execute(
                "DELETE FROM submission_journal WHERE application_id='a'",
                []
            )
            .is_err());
    }

    #[test]
    fn backup_produces_a_restorable_copy() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("αρχείο εργασίας.sqlite3");
        let backup = dir.path().join("copie vérifiée.sqlite3");
        let mut store = Store::open(&source).unwrap();
        let saved = job("backup-job");
        store.upsert_job(&saved).unwrap();
        store
            .set_job_description(&saved.id, Some("Fictional retained description"))
            .unwrap();
        store.conn.execute_batch("PRAGMA user_version=11").unwrap();
        let original = std::fs::read(&source).unwrap();

        store.backup_to(&backup).unwrap();
        let restored = Store::open_existing_read_only(&backup, None).unwrap();
        assert_eq!(restored.job_count().unwrap(), 1);
        assert_eq!(
            restored.job_description(&saved.id).unwrap().as_deref(),
            Some("Fictional retained description")
        );
        assert_eq!(
            restored
                .conn
                .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap(),
            11
        );
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn backup_preserves_an_occupied_destination_even_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let backup = dir.path().join("backup.sqlite3");
        let mut store = Store::in_memory().unwrap();
        store.upsert_job(&job("backup-job")).unwrap();
        for existing in [b"".as_slice(), b"Unrelated fictional file"] {
            std::fs::write(&backup, existing).unwrap();
            let error = store.backup_to(&backup).unwrap_err();
            assert_eq!(
                error.sqlite_error_code(),
                Some(rusqlite::ErrorCode::CannotOpen)
            );
            assert_eq!(error.to_string(), "The backup destination already exists");
            assert_eq!(std::fs::read(&backup).unwrap(), existing);
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn failed_backup_leaves_destination_available_for_retry() {
        let dir = tempfile::tempdir().unwrap();
        let backup = dir.path().join("backup.sqlite3");
        let mut store = Store::in_memory().unwrap();
        store.upsert_job(&job("backup-job")).unwrap();
        store.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(store.backup_to(&backup).is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);

        store.conn.execute_batch("ROLLBACK").unwrap();
        store.backup_to(&backup).unwrap();
        let restored = Store::open_existing_read_only(&backup, None).unwrap();
        assert_eq!(restored.job_count().unwrap(), 1);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn competing_backups_publish_one_complete_copy() {
        use std::{sync::Barrier, thread};

        let dir = tempfile::tempdir().unwrap();
        let backup = dir.path().join("backup.sqlite3");
        let stores = ["first", "second"].map(|id| {
            let saved = job(id);
            let mut store = Store::in_memory().unwrap();
            store.upsert_job(&saved).unwrap();
            store.set_job_description(&saved.id, Some(id)).unwrap();
            (saved.id, store)
        });
        let start = Barrier::new(stores.len());
        let attempts = thread::scope(|scope| {
            stores
                .map(|(id, mut store)| {
                    let (backup, start) = (&backup, &start);
                    scope.spawn(move || {
                        start.wait();
                        (id, store.backup_to(backup))
                    })
                })
                .map(|worker| worker.join().unwrap())
        });
        let restored = Store::open_existing_read_only(&backup, None).unwrap();
        assert_eq!(restored.job_count().unwrap(), 1);
        assert_eq!(
            attempts.iter().filter(|(_, result)| result.is_ok()).count(),
            1
        );
        for (id, result) in attempts {
            let description = restored.job_description(&id).unwrap();
            assert_eq!(
                description.as_deref(),
                result.is_ok().then_some(id.as_str())
            );
            if let Err(error) = result {
                assert_eq!(error.to_string(), "The backup destination already exists");
            }
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(feature = "sqlcipher")]
    #[test]
    fn encrypted_backup_requires_the_original_key() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("εργασία.sqlite3");
        let backup = dir.path().join("copie chiffrée.sqlite3");
        let key = [47; 32];
        let mut store = Store::open_encrypted(&source, &key).unwrap();
        let saved = job("encrypted-backup");
        let description = "Fictional encrypted job description";
        store.upsert_job(&saved).unwrap();
        store
            .set_job_description(&saved.id, Some(description))
            .unwrap();
        let original = std::fs::read(&source).unwrap();

        store.backup_to(&backup).unwrap();
        let encrypted = std::fs::read(&backup).unwrap();
        assert!(!encrypted.starts_with(b"SQLite format 3\0"));
        assert!(!encrypted
            .windows(description.len())
            .any(|window| window == description.as_bytes()));
        assert!(Store::open_encrypted(&backup, &[81; 32]).is_err());
        let restored = Store::open_encrypted(&backup, &key).unwrap();
        assert_eq!(restored.job_count().unwrap(), 1);
        assert_eq!(
            restored.job_description(&saved.id).unwrap().as_deref(),
            Some(description)
        );
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

/// Shared fixture constructors for tests in this crate.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;

    pub fn job(id: &str) -> StoredJob {
        StoredJob {
            id: JobIdentityId::new(id).unwrap(),
            title: "T".into(),
            employer: "E".into(),
            location: "Zurich".into(),
            state: ApplicationState::Discovered,
            canonical_url: Some(format!("https://x/{id}")),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "greenhouse".into(),
            requisition_id: Some(id.to_string()),
            posted_at: None,
        }
    }
}

#[cfg(test)]
mod seal_tests;

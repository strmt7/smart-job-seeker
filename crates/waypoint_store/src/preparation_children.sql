CREATE TABLE preparation_children (
    draft_id TEXT PRIMARY KEY NOT NULL CHECK(length(draft_id)=34),
    request_id TEXT NOT NULL REFERENCES preparation_batches(request_id),
    export_id TEXT UNIQUE REFERENCES reviewed_export_receipts(task_id) ON DELETE SET NULL
) STRICT, WITHOUT ROWID;

-- Keep the owning job even after it is removed. An older or orphaned PDF must
-- never turn into an unrestricted upload when a newer export replaces it.
CREATE TABLE job_pdf_origins (
    document_id TEXT PRIMARY KEY NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    job_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('cv','cover_letter','template','legacy')),
    context_sha256 TEXT CHECK(length(context_sha256)=64),
    pdf_sha256 TEXT CHECK(length(pdf_sha256)=64),
    draft_id TEXT REFERENCES preparation_children(draft_id),
    text_matches INTEGER CHECK(text_matches IN (0,1)),
    CHECK(kind IN ('cv','cover_letter') OR draft_id IS NULL),
    CHECK((kind='legacy' AND context_sha256 IS NULL AND pdf_sha256 IS NULL AND text_matches IS NULL)
       OR (kind!='legacy' AND context_sha256 IS NOT NULL AND pdf_sha256 IS NOT NULL AND text_matches IS NOT NULL))
) STRICT, WITHOUT ROWID;

INSERT INTO job_pdf_origins(document_id, job_id, kind)
SELECT document_id, job_id, 'legacy' FROM reviewed_export_receipts;

INSERT INTO preparation_children(draft_id,request_id)
SELECT json_extract(d.value,'$.task'), b.request_id
FROM preparation_batches AS b,
     json_each(CAST(b.contents AS TEXT),'$.documents') AS d;

CREATE TRIGGER index_preparation_children AFTER INSERT ON preparation_batches
BEGIN
    INSERT INTO preparation_children(draft_id,request_id)
    SELECT json_extract(d.value,'$.task'), NEW.request_id
    FROM json_each(CAST(NEW.contents AS TEXT),'$.documents') AS d;
END;

UPDATE meta SET value='84' WHERE key='schema_version';

use crate::Store;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use waypoint_domain::{JobIdentityId, PublishedSalaryRange};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SalaryObservation {
    pub source: String,
    pub listing_url: String,
    pub observed_at: Option<i64>,
    pub range: PublishedSalaryRange,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct TierObservation {
    pub source: String,
    pub listing_url: String,
    pub observed_at: Option<i64>,
    pub compensation: waypoint_domain::compensation::TieredCompensation,
}

impl Store {
    /// Called in the same import transaction that updates the publisher's job.
    pub fn set_published_salary(
        &self,
        id: &JobIdentityId,
        source: &str,
        listing_url: &str,
        content_hash: &str,
        observed_at: i64,
        range: Option<&PublishedSalaryRange>,
    ) -> rusqlite::Result<()> {
        if let Some(range) = range {
            self.conn.execute(
                "INSERT INTO job_published_salary(job_id,source,listing_url,content_hash,observed_at,minimum,maximum,currency,period,terms)
                 SELECT id,source,canonical_url,content_hash,?5,?6,?7,?8,?9,?10 FROM jobs
                 WHERE id=?1 AND source=?2 AND canonical_url=?3 AND content_hash=?4
                 ON CONFLICT(job_id) DO UPDATE SET source=excluded.source, listing_url=excluded.listing_url,
                 content_hash=excluded.content_hash, observed_at=excluded.observed_at, minimum=excluded.minimum,
                 maximum=excluded.maximum, currency=excluded.currency, period=excluded.period, terms=excluded.terms",
                params![
                    id.as_str(), source, listing_url, content_hash,
                    (observed_at > 0).then_some(observed_at),
                    range.minimum, range.maximum, range.currency, range.period, range.terms,
                ],
            )?;
        } else {
            self.conn.execute("DELETE FROM job_published_salary WHERE job_id=?1 AND EXISTS(
                SELECT 1 FROM jobs WHERE id=?1 AND source=?2 AND canonical_url=?3 AND content_hash=?4)",
                params![id.as_str(), source, listing_url, content_hash])?;
        }
        Ok(())
    }

    /// Returns the published salary range only for a matching current saved source, listing URL
    /// and content hash. None means no matching observation.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn published_salary(
        &self,
        id: &JobIdentityId,
    ) -> rusqlite::Result<Option<SalaryObservation>> {
        let sql = "SELECT p.source, p.listing_url, p.observed_at, p.minimum, p.maximum,
                          p.currency, p.period, p.terms
                     FROM job_published_salary p JOIN jobs j ON j.id=p.job_id
                    WHERE j.source=p.source AND j.canonical_url=p.listing_url
                      AND j.content_hash=p.content_hash AND j.id=?1";
        self.conn
            .query_row(sql, [id.as_str()], |row| {
                Ok(SalaryObservation {
                    source: row.get(0)?,
                    listing_url: row.get(1)?,
                    observed_at: row.get(2)?,
                    range: PublishedSalaryRange {
                        minimum: row.get(3)?,
                        maximum: row.get(4)?,
                        currency: row.get(5)?,
                        period: row.get(6)?,
                        terms: row.get(7)?,
                    },
                })
            })
            .optional()
    }

    /// Sets or removes compensation tiers only when the supplied exact source, URL and hash still
    /// match. A nonpositive observation time is stored as absent; stale binding is a no-op.
    /// # Errors
    /// Reports serialization or database write failure.
    pub fn set_published_compensation(
        &self,
        id: &JobIdentityId,
        source: &str,
        listing_url: &str,
        content_hash: &str,
        observed_at: i64,
        compensation: Option<&waypoint_domain::compensation::TieredCompensation>,
    ) -> rusqlite::Result<()> {
        if let Some(compensation) = compensation {
            let encoded = serde_json::to_string(compensation)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
            self.conn.execute(
                "INSERT INTO job_compensation_tiers(job_id,source,listing_url,content_hash,observed_at,compensation)
                 SELECT id,source,canonical_url,content_hash,?5,?6 FROM jobs
                 WHERE id=?1 AND source=?2 AND canonical_url=?3 AND content_hash=?4
                 ON CONFLICT(job_id) DO UPDATE SET source=excluded.source, listing_url=excluded.listing_url,
                 content_hash=excluded.content_hash, observed_at=excluded.observed_at, compensation=excluded.compensation",
                params![id.as_str(), source, listing_url, content_hash, (observed_at > 0).then_some(observed_at), encoded],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM job_compensation_tiers WHERE job_id=?1 AND EXISTS(
                 SELECT 1 FROM jobs WHERE id=?1 AND source=?2 AND canonical_url=?3 AND content_hash=?4)",
                params![id.as_str(), source, listing_url, content_hash],
            )?;
        }
        Ok(())
    }

    /// Returns the retained compensation tiers only for a matching current saved source, listing
    /// URL and content hash, or None.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn published_compensation(
        &self,
        id: &JobIdentityId,
    ) -> rusqlite::Result<Option<TierObservation>> {
        self.conn.query_row(
            "SELECT p.source,p.listing_url,p.observed_at,p.compensation FROM job_compensation_tiers p
             JOIN jobs j ON j.id=p.job_id WHERE p.job_id=?1 AND j.source=p.source
             AND j.canonical_url=p.listing_url AND j.content_hash=p.content_hash",
            [id.as_str()], |row| {
                let encoded: String = row.get(3)?;
                let compensation = serde_json::from_str(&encoded).map_err(|error|
                    rusqlite::Error::FromSqlConversionFailure(3,rusqlite::types::Type::Text,Box::new(error)))?;
                Ok(TierObservation { source:row.get(0)?, listing_url:row.get(1)?, observed_at:row.get(2)?, compensation })
            },
        ).optional()
    }
}

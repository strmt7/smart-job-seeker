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
}

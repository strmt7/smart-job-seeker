use crate::{Store, StoreError, StoredJob};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use waypoint_domain::{compensation::GreenhousePay, JobIdentityId};

#[derive(Serialize)]
pub struct PayObservation {
    pub checked_at: i64,
    pub pay: GreenhousePay,
}

impl Store {
    /// Retain the last successful observation while a newer request is in flight.
    pub fn reserve_greenhouse_pay(
        &self,
        job: &StoredJob,
        request: &str,
    ) -> Result<bool, StoreError> {
        Ok(self.conn.execute(
            "INSERT INTO greenhouse_pay_checks(job_id,request_id)
             SELECT id,?6 FROM jobs WHERE id=?1 AND source='greenhouse'
             AND canonical_url=?2 AND content_hash IS ?3 AND title=?4 AND employer=?5
             ON CONFLICT(job_id) DO UPDATE SET request_id=excluded.request_id",
            params![
                job.id.as_str(),
                job.canonical_url,
                job.content_hash,
                job.title,
                job.employer,
                request
            ],
        )? == 1)
    }

    /// Stores `pay` at `checked_at` Unix seconds for the latest reserved request and matching
    /// saved posting. Returns false if either binding no longer matches.
    /// # Errors
    /// Reports serialization or database update failure.
    pub fn record_greenhouse_pay(
        &self,
        job: &StoredJob,
        request: &str,
        checked_at: i64,
        pay: &GreenhousePay,
    ) -> Result<bool, StoreError> {
        let encoded = serde_json::to_string(pay)
            .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
        Ok(self.conn.execute(
            "UPDATE greenhouse_pay_checks SET listing_url=?2,content_hash=?3,title=?4,employer=?5,checked_at=?7,pay=?8
             WHERE job_id=?1 AND request_id=?6 AND EXISTS(SELECT 1 FROM jobs WHERE id=?1 AND source='greenhouse'
             AND canonical_url=?2 AND content_hash IS ?3 AND title=?4 AND employer=?5)",
            params![job.id.as_str(),job.canonical_url,job.content_hash,job.title,job.employer,request,checked_at,encoded],
        )? == 1)
    }

    /// Returns the saved compensation observation for `id` only while source, URL, content hash,
    /// title and employer still match, otherwise None.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn greenhouse_pay(&self, id: &JobIdentityId) -> Result<Option<PayObservation>, StoreError> {
        self.conn.query_row(
            "SELECT p.checked_at,p.pay FROM greenhouse_pay_checks p JOIN jobs j ON j.id=p.job_id
             WHERE p.job_id=?1 AND p.pay IS NOT NULL AND j.source='greenhouse' AND j.canonical_url=p.listing_url
             AND j.content_hash IS p.content_hash AND j.title=p.title AND j.employer=p.employer",
            [id.as_str()], |row| {
                let encoded:String=row.get(1)?;
                let pay=serde_json::from_str(&encoded).map_err(|e| StoreError::FromSqlConversionFailure(
                    1,rusqlite::types::Type::Text,Box::new(e)))?;
                Ok(PayObservation { checked_at:row.get(0)?, pay })
            },
        ).optional()
    }
}

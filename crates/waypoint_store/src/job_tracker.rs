//! The portable fields of a saved job, without application materials.

use super::{Store, StoreError};
use serde::Serialize;
use waypoint_domain::{ApplicationState, JobIdentityId};

#[derive(Serialize)]
pub struct TrackerJob {
    id: JobIdentityId,
    title: String,
    employer: String,
    location: String,
    listing_url: Option<String>,
    source: String,
    stage: ApplicationState,
    archived: bool,
    requisition_id: Option<String>,
}

impl Store {
    /// Visits saved tracker rows in ascending identity order, including archived rows. Stops on
    /// the first visitor error.
    /// # Errors
    /// Propagates database, row decoding or visitor failure.
    pub fn visit_tracker_jobs<E: From<StoreError>>(
        &self,
        mut visit: impl FnMut(TrackerJob) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut statement = self.conn.prepare(
            "SELECT j.id, j.title, j.employer, j.location, j.canonical_url, j.source,
                    j.state, COALESCE(v.archived, 0), j.requisition_id
             FROM jobs j LEFT JOIN job_visibility v ON v.job_id = j.id
             ORDER BY j.id ASC",
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            visit(TrackerJob {
                id: Self::read_job_id(row, 0)?,
                title: row.get(1)?,
                employer: row.get(2)?,
                location: row.get(3)?,
                listing_url: row.get(4)?,
                source: row.get(5)?,
                stage: Self::read_application_state(row, 6)?,
                archived: row.get::<_, i64>(7)? != 0,
                requisition_id: row.get(8)?,
            })?;
        }
        Ok(())
    }
}

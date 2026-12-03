//! Rebuildable rank positions and bounded views of the current saved listings.
use crate::{Store, StoreError};
use rusqlite::{params, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};

const PAGE_SIZE: usize = 50;

pub struct RankRevision {
    /// Revision of the listing changes that affect score or order.
    pub order: u64,
    /// Revision of saved state that affects membership in filtered views.
    pub membership: u64,
    /// Revision of stage changes that enter or leave automatic assessment eligibility.
    pub fit_membership: u64,
    /// Digest of the exact inputs used for the last published order.
    pub published: Option<String>,
    /// Identity of that publication, carried by its page cursors.
    pub publication_id: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RankVisibility {
    #[default]
    Active,
    Archived,
    Availability,
    All,
}

pub struct RankFilter<'a> {
    pub visibility: RankVisibility,
    /// Includes only jobs with a saved manual-review entry.
    pub review_only: bool,
    /// Includes only active, in-scope jobs in an automatic assessment stage.
    pub automatic_fit_only: bool,
    /// Normalized substring to find in the published job search text.
    pub query: &'a str,
    /// When present, includes closed or unverified listings and jobs with
    /// observation times outside this inclusive Unix-seconds window.
    pub recent_observation: Option<std::ops::RangeInclusive<i64>>,
}

pub struct RankPosition {
    pub id: JobIdentityId,
    pub excluded: bool,
    pub search_text: String,
}

#[derive(Serialize)]
pub struct RankSummary {
    pub id: JobIdentityId,
    pub title: String,
    pub employer: String,
    pub location: String,
    pub excluded: bool,
    pub archived: bool,
    pub availability_review: bool,
    pub can_shortlist: bool,
    pub can_queue_review: bool,
}

pub struct RankPage {
    pub jobs: Vec<RankSummary>,
    /// Ordinal after which a caller may continue under the same revision and filter.
    pub next_position: Option<u64>,
    /// Exact match count, computed only for the first page.
    pub total: Option<u64>,
}

impl Store {
    /// Reads the revisions and last publication identity used to bind ranked cursors.
    ///
    /// # Errors
    /// Returns an error if the generation row cannot be read.
    pub fn rank_revision(&self) -> Result<RankRevision, StoreError> {
        self.conn.query_row(
            "SELECT order_revision,membership_revision,published_key,publication_id,fit_membership_revision FROM ranked_generation WHERE id=1",
            [],
            |row| Ok(RankRevision { order: row.get(0)?, membership: row.get(1)?, published: row.get(2)?, publication_id: row.get(3)?, fit_membership: row.get(4)? }),
        )
    }

    /// Publishes `positions` in their supplied order under `publication_id`.
    /// `order_revision` and `key` identify the snapshot used to score them.
    /// `ranking_inputs_current` verifies any remaining input freshness inside
    /// the publication transaction. Membership-only changes are joined at read time.
    /// Returns true if the requested order is published or already current.
    /// Returns false if the captured inputs have become stale.
    ///
    /// # Errors
    /// Returns an error when the transaction, input check or position write fails.
    pub fn publish_rank_positions<E: From<StoreError>>(
        &self,
        order_revision: u64,
        key: &Sha256Digest,
        publication_id: &str,
        positions: &[RankPosition],
        ranking_inputs_current: impl FnOnce() -> Result<bool, E>,
    ) -> Result<bool, E> {
        let transaction = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)
            .map_err(E::from)?;
        let current = self.rank_revision()?;
        if current.order != order_revision || !ranking_inputs_current()? {
            return Ok(false);
        }
        if current.published.as_deref() != Some(key.as_str()) {
            transaction
                .execute("DELETE FROM ranked_positions", [])
                .map_err(E::from)?;
            {
                let mut insert = transaction.prepare_cached(
                    "INSERT INTO ranked_positions(position,job_id,excluded,search_text) VALUES(?1,?2,?3,?4)",
                ).map_err(E::from)?;
                for (index, row) in positions.iter().enumerate() {
                    insert
                        .execute(params![
                            index + 1,
                            row.id.as_str(),
                            row.excluded,
                            row.search_text
                        ])
                        .map_err(E::from)?;
                }
            }
            transaction
                .execute(
                    "UPDATE ranked_generation SET published_key=?1,publication_id=?2 WHERE id=1",
                    params![key.as_str(), publication_id],
                )
                .map_err(E::from)?;
        }
        transaction.commit().map_err(E::from)?;
        Ok(true)
    }

    /// Reads a bounded page with `filter` after the supplied ordinal.
    /// With `after` absent, returns the first page and its exact match count.
    /// Call in the same read snapshot as the generation and cursor validation.
    ///
    /// # Errors
    /// Returns an error if a stored job or matching row cannot be read.
    pub fn ranked_position_page(
        &self,
        filter: &RankFilter<'_>,
        after: Option<u64>,
    ) -> Result<RankPage, StoreError> {
        const ARCHIVED: &str = "COALESCE(v.archived,0)";
        const AVAILABILITY_REVIEW: &str = "COALESCE(o.status IN ('closed','unknown'),0)";
        // A numeric prefix, whitespace or negative value is not a recent
        // observation. SQLite CAST alone accepts prefixes that Rust rejects.
        const POSITIVE_OBSERVED_AT: &str = "CASE
            WHEN j.last_seen NOT GLOB '*[^0-9]*'
                OR (j.last_seen GLOB '+*' AND substr(j.last_seen,2) NOT GLOB '*[^0-9]*')
            THEN CAST(j.last_seen AS INTEGER) ELSE 0 END";
        let visibility = if filter.automatic_fit_only {
            RankVisibility::Active
        } else {
            filter.visibility
        };
        let visibility = match visibility {
            RankVisibility::Active => format!("{ARCHIVED}=0 AND {AVAILABILITY_REVIEW}=0"),
            RankVisibility::Archived => format!("{ARCHIVED}=1"),
            RankVisibility::Availability => format!("{AVAILABILITY_REVIEW}=1"),
            RankVisibility::All => "1".to_owned(),
        };
        let review = if filter.review_only {
            "AND EXISTS(SELECT 1 FROM manual_reviews m WHERE m.job_id=p.job_id)"
        } else {
            ""
        };
        let fit = if filter.automatic_fit_only {
            r#"AND p.excluded=0 AND j.state IN ('"discovered"','"shortlisted"','"prepared"')"#
        } else {
            ""
        };
        let search = if filter.query.is_empty() {
            "?1=''"
        } else {
            "instr(p.search_text,?1)>0"
        };
        let observation = if filter.recent_observation.is_some() {
            format!("{AVAILABILITY_REVIEW}=1 OR {POSITIVE_OBSERVED_AT} NOT BETWEEN ?2 AND ?3")
        } else {
            "?2 IS NULL AND ?3 IS NULL".to_owned()
        };
        let recent = filter.recent_observation.as_ref();
        let start = recent.map(|window| *window.start());
        let end = recent.map(|window| *window.end());
        let scope = format!(
            "FROM ranked_positions p
             JOIN jobs j ON j.id=p.job_id
             LEFT JOIN job_visibility v ON v.job_id=p.job_id
             LEFT JOIN jobicy_observations o ON o.job_id=p.job_id AND j.source='jobicy' AND j.canonical_url=o.listing_url
             WHERE ({visibility}) AND ({search}) AND ({observation}) {review} {fit}"
        );
        let total = if after.is_none() {
            Some(self.conn.query_row(
                &format!("SELECT count(*) {scope}"),
                params![filter.query, start, end],
                |row| row.get(0),
            )?)
        } else {
            None
        };
        let mut query = self.conn.prepare_cached(&format!(
            "SELECT p.position,p.job_id,substr(j.title,1,300),substr(j.employer,1,200),substr(j.location,1,300),
                    p.excluded,{ARCHIVED},{AVAILABILITY_REVIEW},j.state
             {scope} AND p.position>?4 ORDER BY p.position LIMIT ?5"
        ))?;
        let mut rows = query.query(params![
            filter.query,
            start,
            end,
            after.unwrap_or(0),
            PAGE_SIZE + 1
        ])?;
        let mut jobs = Vec::new();
        let mut position = 0;
        while let Some(row) = rows.next()? {
            if jobs.len() == PAGE_SIZE {
                return Ok(RankPage {
                    jobs,
                    next_position: Some(position),
                    total,
                });
            }
            position = row.get(0)?;
            let archived: bool = row.get(6)?;
            let availability_review: bool = row.get(7)?;
            let active = !archived && !availability_review;
            let stage = Self::read_application_state(row, 8)?;
            jobs.push(RankSummary {
                id: Self::read_job_id(row, 1)?,
                title: row.get(2)?,
                employer: row.get(3)?,
                location: row.get(4)?,
                excluded: row.get(5)?,
                archived,
                availability_review,
                can_shortlist: active && stage == ApplicationState::Discovered,
                can_queue_review: active
                    && matches!(
                        stage,
                        ApplicationState::Shortlisted | ApplicationState::Prepared
                    ),
            });
        }
        Ok(RankPage {
            jobs,
            next_position: None,
            total,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_keeps_saved_jobs_and_an_interrupted_publication_keeps_the_old_order() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        for migration in &crate::MIGRATIONS[..65] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('earlier','Earlier role','Fixture','','\"discovered\"')", []).unwrap();
        let mut store = Store::migrate(conn).unwrap();
        let original = crate::tests_support::job("earlier").id;
        assert_eq!(
            store.get_job(&original).unwrap().unwrap().title,
            "Earlier role"
        );
        let rank = |id| RankPosition {
            id,
            excluded: false,
            search_text: "role".into(),
        };
        let initial_key = Sha256Digest::of("initial");
        assert!(store
            .publish_rank_positions(0, &initial_key, "one", &[rank(original.clone())], || Ok::<
                _,
                StoreError,
            >(
                true
            ))
            .unwrap());
        let second = crate::tests_support::job("newer");
        store.upsert_job(&second).unwrap();
        let revision = store.rank_revision().unwrap();
        assert_eq!(revision.order, 1);
        let next_key = Sha256Digest::of("next");
        assert!(!store
            .publish_rank_positions(0, &next_key, "two", &[], || Ok::<_, StoreError>(true))
            .unwrap());
        assert!(!store
            .publish_rank_positions(1, &next_key, "two", &[], || Ok::<_, StoreError>(false))
            .unwrap());
        assert!(store
            .publish_rank_positions(
                1,
                &next_key,
                "two",
                &[rank(second.id.clone()), rank(second.id)],
                || Ok::<_, StoreError>(true)
            )
            .is_err());
        assert_eq!(
            store.rank_revision().unwrap().publication_id.as_deref(),
            Some("one")
        );
        let old_order = store
            .ranked_position_page(
                &RankFilter {
                    visibility: RankVisibility::All,
                    review_only: false,
                    automatic_fit_only: false,
                    query: "",
                    recent_observation: None,
                },
                None,
            )
            .unwrap();
        assert_eq!(old_order.total, Some(1));
        assert_eq!(old_order.jobs[0].id, original);
    }
}

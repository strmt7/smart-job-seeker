//! Keep the latest bounded direct-board discovery receipt with the workspace.
use crate::{Store, StoreError};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

const KEY: &str = "latest_board_discovery";
const MAX_BYTES: usize = 64 * 1024;
const INVALID: &str = "Invalid or oversized board discovery checkpoint";
const JOBICY_FEED: &str = "jobicy_last_fetch_unix";
const JOBICY_STATUS: &str = "jobicy_status_last_fetch_unix";
const JOBICY_RETRY: &str = "jobicy_status_retry_at_unix";

fn invalid() -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(std::io::Error::other(INVALID)))
}

fn jobicy_time(tx: &Connection, key: &str) -> Result<Option<i64>, StoreError> {
    let value: Option<String> = tx
        .query_row("SELECT value FROM meta WHERE key=?1", [key], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(value.map(|value| value.parse().unwrap_or(i64::MAX)))
}

fn reserve_jobicy(tx: &Connection, timestamp: i64, key: &str) -> Result<bool, StoreError> {
    if jobicy_time(tx, JOBICY_RETRY)?.is_some_and(|retry| retry > timestamp)
        || jobicy_time(tx, key)?.is_some_and(|last| timestamp.saturating_sub(last) < 3600)
    {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO meta(key,value) VALUES(?1,?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, timestamp.to_string()],
    )?;
    Ok(true)
}

fn save(connection: &Connection, content: &str) -> Result<(), StoreError> {
    if content.is_empty() || content.len() > MAX_BYTES {
        return Err(invalid());
    }
    connection.execute(
        "INSERT INTO meta(key,value) VALUES(?1,?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![KEY, content],
    )?;
    Ok(())
}

impl Store {
    /// Atomically reserve a Jobicy fetch, conservatively limiting requests to one per hour.
    pub fn reserve_jobicy_fetch(&mut self, timestamp: i64) -> Result<bool, StoreError> {
        self.reserve_jobicy_request(timestamp, JOBICY_FEED)
    }

    /// Atomically attempts to reserve a Jobicy status fetch at `timestamp` Unix seconds. Returns
    /// false if the persisted interval or shared deferral prevents it.
    /// # Errors
    /// Reports a reservation read or write failure.
    pub fn reserve_jobicy_status_fetch(&mut self, timestamp: i64) -> Result<bool, StoreError> {
        self.reserve_jobicy_request(timestamp, JOBICY_STATUS)
    }

    fn reserve_jobicy_request(&mut self, timestamp: i64, key: &str) -> Result<bool, StoreError> {
        let transaction = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let reserved = reserve_jobicy(&transaction, timestamp, key)?;
        transaction.commit()?;
        Ok(reserved)
    }

    /// Honor Jobicy's shared quota even if its retry advice outlasts our hourly interval.
    pub fn defer_jobicy_requests(&self, retry_at: i64) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO meta(key,value) VALUES(?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value
             WHERE CAST(excluded.value AS INTEGER)>CAST(meta.value AS INTEGER)",
            params![JOBICY_RETRY, retry_at.to_string()],
        )?;
        Ok(())
    }

    /// The new plan and any provider reservation agree before a worker can fetch.
    pub fn begin_board_discovery_checkpoint(
        &mut self,
        content: &str,
        jobicy_at: Option<i64>,
    ) -> Result<bool, StoreError> {
        let transaction = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(timestamp) = jobicy_at {
            if !reserve_jobicy(&transaction, timestamp, JOBICY_FEED)? {
                return Ok(false);
            }
        }
        save(&transaction, content)?;
        transaction.commit()?;
        Ok(true)
    }

    /// Saves serialized discovery progress in `content` to the bounded checkpoint entry.
    /// # Errors
    /// Reports invalid checkpoint size or database update failure.
    pub fn save_board_discovery_checkpoint(&self, content: &str) -> Result<(), StoreError> {
        save(&self.conn, content)
    }

    /// Returns the latest checkpoint text, or None if absent. Does not decode or validate its
    /// content beyond stored size and type.
    /// # Errors
    /// Reports a database read failure or invalid stored type or size.
    pub fn latest_board_discovery_checkpoint(&self) -> Result<Option<String>, StoreError> {
        let stored: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT CASE WHEN typeof(value)='text' AND length(CAST(value AS BLOB)) BETWEEN 1 AND ?2
                         THEN value END FROM meta WHERE key=?1",
                params![KEY, MAX_BYTES],
                |row| row.get(0),
            )
            .optional()?;
        stored
            .map(|content| content.ok_or_else(invalid))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_board_checkpoint_does_not_spend_the_jobicy_reservation() {
        let mut store = Store::in_memory().unwrap();
        assert!(store
            .begin_board_discovery_checkpoint("", Some(1000))
            .is_err());
        assert!(store.latest_board_discovery_checkpoint().unwrap().is_none());
        assert!(store
            .begin_board_discovery_checkpoint("first", Some(1000))
            .unwrap());
        assert!(!store
            .begin_board_discovery_checkpoint("second", Some(4599))
            .unwrap());
        assert_eq!(
            store
                .latest_board_discovery_checkpoint()
                .unwrap()
                .as_deref(),
            Some("first")
        );
        assert!(store
            .begin_board_discovery_checkpoint("next", Some(4600))
            .unwrap());
        assert_eq!(
            store
                .latest_board_discovery_checkpoint()
                .unwrap()
                .as_deref(),
            Some("next")
        );
    }

    #[test]
    fn a_status_retry_time_pauses_both_jobicy_requests_and_survives_reopen() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("reservations.sqlite");
        let mut store = Store::open(&path).unwrap();
        assert!(store.reserve_jobicy_fetch(1000).unwrap());
        assert!(store.reserve_jobicy_status_fetch(1000).unwrap());
        assert!(!store.reserve_jobicy_status_fetch(4599).unwrap());
        store.defer_jobicy_requests(7400).unwrap();
        store.defer_jobicy_requests(7000).unwrap();
        drop(store);

        let mut saved = Store::open(&path).unwrap();
        assert!(!saved
            .begin_board_discovery_checkpoint("next", Some(7399))
            .unwrap());
        assert!(!saved.reserve_jobicy_status_fetch(7399).unwrap());
        assert!(saved.latest_board_discovery_checkpoint().unwrap().is_none());
        assert!(saved
            .begin_board_discovery_checkpoint("next", Some(7400))
            .unwrap());
        assert!(saved.reserve_jobicy_status_fetch(7400).unwrap());
    }
}

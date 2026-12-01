//! Keep the latest bounded direct-board discovery receipt with the workspace.
use crate::{Store, StoreError};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

const KEY: &str = "latest_board_discovery";
const MAX_BYTES: usize = 64 * 1024;
const INVALID: &str = "Invalid or oversized board discovery checkpoint";

fn invalid() -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(std::io::Error::other(INVALID)))
}

fn reserve_jobicy(tx: &Connection, timestamp: i64) -> Result<bool, StoreError> {
    let last: Option<String> = tx
        .query_row(
            "SELECT value FROM meta WHERE key='jobicy_last_fetch_unix'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if last.is_some_and(|last| timestamp.saturating_sub(last.parse().unwrap_or(i64::MAX)) < 3600) {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO meta(key,value) VALUES('jobicy_last_fetch_unix',?1)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [timestamp.to_string()],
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
        let transaction = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let reserved = reserve_jobicy(&transaction, timestamp)?;
        transaction.commit()?;
        Ok(reserved)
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
            if !reserve_jobicy(&transaction, timestamp)? {
                return Ok(false);
            }
        }
        save(&transaction, content)?;
        transaction.commit()?;
        Ok(true)
    }

    pub fn save_board_discovery_checkpoint(&self, content: &str) -> Result<(), StoreError> {
        save(&self.conn, content)
    }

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
}

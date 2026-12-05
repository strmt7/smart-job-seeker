//! Explicit SQLCipher operations for an encrypted workspace and non-destructive export.
//! Existing plaintext workspaces are retained during a separate encrypted export.
use crate::Store;
use rusqlite::{params, Connection, OpenFlags};
use std::{io::Read, path::Path, sync::Arc};
use waypoint_seal::Sealer;
use zeroize::Zeroizing;

fn key_text(key: &[u8; 32]) -> Zeroizing<String> {
    Zeroizing::new(key.iter().map(|b| format!("{b:02x}")).collect())
}

impl Store {
    /// Opens or creates an encrypted store using the supplied 32-byte key and applies schema
    /// migrations.
    /// # Errors
    /// Reports connection, encryption or migration failure.
    pub fn open_encrypted(path: &Path, key: &[u8; 32]) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        Self::apply_encryption_key(&conn, key)?;
        Self::migrate(conn)
    }

    /// Opens an existing encrypted current-schema store for read/write with the supplied key and
    /// sealer. Does not create or migrate.
    /// # Errors
    /// Reports connection, encryption key or schema validation failure.
    pub fn open_existing_encrypted(
        path: &Path,
        key: &[u8; 32],
        sealer: Arc<dyn Sealer>,
    ) -> rusqlite::Result<Self> {
        Self::existing_encrypted_connection(
            path,
            key,
            sealer,
            OpenFlags::SQLITE_OPEN_READ_WRITE,
            None,
        )
    }

    /// Fail promptly even if the database is locked during key verification.
    pub fn open_existing_encrypted_nowait(
        path: &Path,
        key: &[u8; 32],
        sealer: Arc<dyn Sealer>,
    ) -> rusqlite::Result<Self> {
        Self::existing_encrypted_connection(
            path,
            key,
            sealer,
            OpenFlags::SQLITE_OPEN_READ_WRITE,
            Some(std::time::Duration::ZERO),
        )
    }

    /// Opens an existing encrypted current-schema store read-only with the supplied key and
    /// sealer. Does not create or migrate.
    /// # Errors
    /// Reports connection, encryption key or schema validation failure.
    pub fn open_existing_encrypted_read_only(
        path: &Path,
        key: &[u8; 32],
        sealer: Arc<dyn Sealer>,
    ) -> rusqlite::Result<Self> {
        Self::existing_encrypted_connection(
            path,
            key,
            sealer,
            OpenFlags::SQLITE_OPEN_READ_ONLY,
            None,
        )
    }

    /// Opens an existing encrypted current-schema store read-only with zero SQLite busy wait. Does
    /// not create or migrate.
    /// # Errors
    /// Reports connection, key/schema validation or contention failure.
    pub fn open_existing_encrypted_read_only_nowait(
        path: &Path,
        key: &[u8; 32],
        sealer: Arc<dyn Sealer>,
    ) -> rusqlite::Result<Self> {
        Self::existing_encrypted_connection(
            path,
            key,
            sealer,
            OpenFlags::SQLITE_OPEN_READ_ONLY,
            Some(std::time::Duration::ZERO),
        )
    }

    fn existing_encrypted_connection(
        path: &Path,
        key: &[u8; 32],
        sealer: Arc<dyn Sealer>,
        flags: OpenFlags,
        busy_timeout: Option<std::time::Duration>,
    ) -> rusqlite::Result<Self> {
        let conn = Connection::open_with_flags(path, flags)?;
        if let Some(timeout) = busy_timeout {
            conn.busy_timeout(timeout)?;
        }
        Self::apply_encryption_key(&conn, key)?;
        Self::existing_connection(conn, Some(sealer))
    }

    fn apply_encryption_key(conn: &Connection, key: &[u8; 32]) -> rusqlite::Result<()> {
        let key = key_text(key);
        // `key` is a 64-character hexadecimal string generated above, never arbitrary SQL.
        let statement = Zeroizing::new(format!("PRAGMA key = '{}';", key.as_str()));
        conn.execute_batch(&statement)?;
        let _: String = conn.query_row("PRAGMA cipher_version", [], |r| r.get(0))?;
        let _: i64 = conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
        Ok(())
    }

    /// Copies the plaintext SQLite `source` to a verified, newly created
    /// `destination` using `key`. The caller owns any later cutover.
    ///
    /// # Errors
    /// Returns `AlreadyExists` if `destination` is present at admission or
    /// publication. A source lock, invalid database, or failed verification can
    /// stop the export before publication. The original database is retained.
    pub fn export_plaintext_to_encrypted(
        source: &Path,
        destination: &Path,
        key: &[u8; 32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if source == destination {
            return Err("Source and destination must differ".into());
        }
        let mut header = [0u8; 16];
        std::fs::File::open(source)?.read_exact(&mut header)?;
        if &header != b"SQLite format 3\0" {
            return Err("Source is not a plaintext SQLite database".into());
        }
        // Refuse overwrite even if the destination is an empty or partial file.
        match std::fs::symlink_metadata(destination) {
            Ok(_) => return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists).into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        }
        let parent = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let staging = tempfile::Builder::new()
            .prefix(".workspace-export-")
            .tempdir_in(parent)?;
        // Keep SQLite sidecars in the same owned temporary directory.
        let encrypted = tempfile::NamedTempFile::new_in(staging.path())?.into_temp_path();
        let filename = encrypted
            .to_str()
            .ok_or("The encrypted export path is not valid UTF-8")?;
        let conn = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        // Acquire the source write reservation before ATTACH reads its schema.
        // Competing exporters can then wait without holding a source read lock.
        conn.execute_batch("BEGIN EXCLUSIVE;")?;
        let encoded_key = key_text(key);
        conn.execute(
            "ATTACH DATABASE ?1 AS encrypted KEY ?2",
            params![filename, encoded_key.as_str()],
        )?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        conn.query_row("SELECT sqlcipher_export('encrypted')", [], |_| Ok(()))?;
        conn.execute_batch(&format!(
            "PRAGMA encrypted.user_version={version}; COMMIT; DETACH DATABASE encrypted;"
        ))?;
        drop(conn);
        let test = Connection::open_with_flags(&encrypted, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Self::apply_encryption_key(&test, key)?;
        let integrity: String = test.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if integrity != "ok" {
            return Err("Encrypted database integrity check failed".into());
        }
        drop(test);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&encrypted)?
            .sync_all()?;
        encrypted
            .persist_noclobber(destination)
            .map_err(|failure| failure.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_engine_uses_the_reviewed_patch_baseline() {
        let store = Store::in_memory().unwrap();
        let cipher: String = store
            .conn
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .unwrap();
        let version: Vec<u32> = cipher
            .split_whitespace()
            .next()
            .unwrap()
            .split('.')
            .map(|part| part.parse().unwrap())
            .collect();
        assert!(
            version.as_slice() >= [4, 20, 0].as_slice(),
            "unexpected SQLCipher: {cipher}"
        );
        assert!(
            rusqlite::version_number() >= 3_054_001,
            "unexpected encrypted SQLite: {}",
            rusqlite::version()
        );
    }
    #[test]
    fn encrypted_workspace_opens_and_rejects_incorrect_key() {
        let dir = std::env::temp_dir().join(format!(
            "waypoint-encrypted-store-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("jobs.sqlite");
        let key = [12u8; 32];
        {
            let store = Store::open_encrypted(&path, &key).unwrap();
            assert_eq!(store.job_count().unwrap(), 0);
            #[cfg(windows)]
            {
                use std::time::{Duration, Instant};
                let sealer = waypoint_seal::platform_sealer().unwrap();
                store.conn.execute_batch("BEGIN EXCLUSIVE;").unwrap();
                let started = Instant::now();
                let error = match Store::open_existing_encrypted_nowait(&path, &key, sealer.clone())
                {
                    Ok(_) => panic!("the second connection must report contention"),
                    Err(error) => error,
                };
                assert!(crate::is_database_busy(&error), "{error}");
                assert!(started.elapsed() < Duration::from_secs(3));
                store.conn.execute_batch("ROLLBACK;").unwrap();
                assert_eq!(
                    Store::open_existing_encrypted_nowait(&path, &key, sealer)
                        .unwrap()
                        .job_count()
                        .unwrap(),
                    0
                );
            }
        }
        assert!(!std::fs::read(&path)
            .unwrap()
            .starts_with(b"SQLite format 3"));
        assert!(Store::open_encrypted(&path, &[13u8; 32]).is_err());
        assert_eq!(
            Store::open_encrypted(&path, &key)
                .unwrap()
                .job_count()
                .unwrap(),
            0
        );
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn encrypted_export_preserves_source_and_rejects_wrong_key() {
        let dir = std::env::temp_dir().join(format!(
            "waypoint-sqlcipher-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let source = dir.join("source.sqlite");
        let target = dir.join("encrypted.sqlite");
        let key = [42u8; 32];
        {
            let conn = Connection::open(&source).unwrap();
            conn.execute_batch("CREATE TABLE sample(value TEXT); INSERT INTO sample VALUES ('fictional-position-private'); PRAGMA user_version=12;").unwrap();
        }
        Store::export_plaintext_to_encrypted(&source, &target, &key).unwrap();
        assert!(std::fs::read(&source)
            .unwrap()
            .starts_with(b"SQLite format 3"));
        let encrypted = std::fs::read(&target).unwrap();
        assert!(!encrypted.starts_with(b"SQLite format 3"));
        assert!(!encrypted
            .windows(b"fictional-position-private".len())
            .any(|w| w == b"fictional-position-private"));
        let wrong = Connection::open(&target).unwrap();
        wrong.execute_batch("PRAGMA key='wrong'").unwrap();
        assert!(wrong
            .query_row("SELECT value FROM sample", [], |r| r.get::<_, String>(0))
            .is_err());
        drop(wrong);
        let conn = Connection::open(&target).unwrap();
        conn.execute_batch(&format!("PRAGMA key='{}'", key_text(&key).as_str()))
            .unwrap();
        assert_eq!(
            conn.query_row("SELECT value FROM sample", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "fictional-position-private"
        );
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            12
        );
        drop(conn);
        assert!(Store::export_plaintext_to_encrypted(&source, &target, &key).is_err());
        std::fs::remove_file(source).unwrap();
        std::fs::remove_file(target).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_failed_encrypted_export_leaves_its_destination_available_for_retry() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("original.sqlite3");
        let destination = dir.path().join("encrypted.sqlite3");
        let partial = b"SQLite format 3\0incomplete fictional fixture";
        std::fs::write(&source, partial).unwrap();
        let key = [73u8; 32];
        assert!(Store::export_plaintext_to_encrypted(&source, &destination, &key).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), partial);
        assert!(
            !destination.exists(),
            "a partial destination blocks the retry"
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);

        std::fs::remove_file(&source).unwrap();
        {
            let conn = Connection::open(&source).unwrap();
            conn.execute_batch("CREATE TABLE retained(value TEXT); INSERT INTO retained VALUES('fictional workspace'); PRAGMA user_version=9;").unwrap();
        }
        Store::export_plaintext_to_encrypted(&source, &destination, &key).unwrap();
        let conn =
            Connection::open_with_flags(&destination, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        Store::apply_encryption_key(&conn, &key).unwrap();
        assert_eq!(
            conn.query_row("SELECT value FROM retained", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "fictional workspace"
        );
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            9
        );
    }

    #[test]
    fn encrypted_export_includes_committed_wal_rows() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("jobs.sqlite3");
        let destination = dir.path().join("jobs.encrypted.sqlite3");
        let writer = Connection::open(&source).unwrap();
        writer
            .execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA wal_autocheckpoint=0;
                 CREATE TABLE retained(value TEXT);
                 INSERT INTO retained VALUES('committed in WAL');",
            )
            .unwrap();
        let wal = source.with_extension("sqlite3-wal");
        assert!(std::fs::metadata(&wal).unwrap().len() > 0);
        let original = std::fs::read(&source).unwrap();
        let key = [91; 32];

        Store::export_plaintext_to_encrypted(&source, &destination, &key).unwrap();
        let copy =
            Connection::open_with_flags(&destination, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        Store::apply_encryption_key(&copy, &key).unwrap();
        assert_eq!(
            copy.query_row("SELECT value FROM retained", [], |row| row
                .get::<_, String>(0))
                .unwrap(),
            "committed in WAL"
        );
        assert_eq!(std::fs::read(&source).unwrap(), original);
    }

    #[test]
    fn competing_encrypted_exports_publish_one_verified_database() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Αρχικό αρχείο.sqlite3");
        let destination = dir.path().join("copie chiffrée.sqlite3");
        {
            let conn = Connection::open(&source).unwrap();
            conn.execute_batch(
                "CREATE TABLE retained(value TEXT);
                 INSERT INTO retained VALUES('fictional workspace');
                 PRAGMA user_version=9;",
            )
            .unwrap();
        }
        let original = std::fs::read(&source).unwrap();
        let keys = [[81; 32], [47; 32]];
        let start = std::sync::Barrier::new(keys.len());
        let attempts = std::thread::scope(|scope| {
            keys.map(|key| {
                let (source, destination, start) = (&source, &destination, &start);
                scope.spawn(move || {
                    start.wait();
                    Store::export_plaintext_to_encrypted(source, destination, &key).map_err(
                        |error| {
                            assert_eq!(
                                error
                                    .downcast_ref::<std::io::Error>()
                                    .map(std::io::Error::kind),
                                Some(std::io::ErrorKind::AlreadyExists),
                                "{error}"
                            );
                        },
                    )
                })
            })
            .map(|worker| worker.join().unwrap())
        });
        assert_eq!(attempts.iter().filter(|result| result.is_ok()).count(), 1);
        let winner = attempts.iter().position(Result::is_ok).unwrap();
        {
            let conn = Connection::open_with_flags(&destination, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
            Store::apply_encryption_key(&conn, &keys[winner]).unwrap();
            assert_eq!(
                conn.query_row("SELECT value FROM retained", [], |row| row
                    .get::<_, String>(0))
                    .unwrap(),
                "fictional workspace"
            );
            assert_eq!(
                conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                    .unwrap(),
                9
            );
        }
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

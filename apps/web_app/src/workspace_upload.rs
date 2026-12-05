//! Authenticate and commit one local candidate document.

use crate::http_server::Request;
use crate::request_error::RequestError;
#[cfg(windows)]
use std::io::Read;
use waypoint_workspace::Workspace;

pub(crate) const PATH: &str = "/api/documents/upload";

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct Upload {
    pub(crate) id: String,
    name: String,
    size: usize,
    timestamp: i64,
}

impl Upload {
    /// Returns a new upload identity, decoded filename, byte count and timestamp from the supplied
    /// document request.
    ///
    /// # Errors
    /// Rejects invalid filename, empty or oversized body, or identity generation failure.
    pub(crate) fn bind(request: &Request) -> Result<Self, RequestError> {
        let name = percent_encoding::percent_decode_str(&request.filename)
            .decode_utf8()
            .map_err(|_| "invalid document name")?;
        if name.is_empty()
            || name.len() > 255
            || name
                .chars()
                .any(|ch| ch.is_control() || ch == '/' || ch == '\\')
            || request.body.is_empty()
            || request.body.len() > crate::MAX_DOCUMENT
        {
            return Err("invalid document name or empty file".into());
        }
        Ok(Self {
            id: crate::random_id()?,
            name: name.into_owned(),
            size: request.body.len(),
            timestamp: crate::now(),
        })
    }

    #[cfg(any(test, not(windows)))]
    /// Stores the supplied document bytes under the admitted upload identity, name and timestamp
    /// in the workspace.
    ///
    /// # Errors
    /// Reports workspace document write failure.
    pub(crate) fn save_local(&self, ws: &Workspace, bytes: &[u8]) -> Result<(), RequestError> {
        Ok(ws.add_document(&self.id, &self.name, bytes, self.timestamp)?)
    }

    #[cfg(windows)]
    /// Reads exactly the admitted byte count from the supplied pipe and commits the document under
    /// its bound identity in the given workspace database.
    ///
    /// # Errors
    /// Reports invalid size, incomplete or excess input, contention or workspace write failure.
    pub(crate) fn save_from_pipe(
        &self,
        database: &std::path::Path,
        input: impl Read,
    ) -> Result<(), RequestError> {
        if self.size == 0 || self.size > crate::MAX_DOCUMENT {
            return Err("invalid document size".into());
        }
        let mut bytes = Vec::with_capacity(self.size);
        input
            .take(self.size as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Could not read the complete document upload")?;
        if bytes.len() != self.size {
            return Err("Could not read the complete document upload".into());
        }
        Ok(Workspace::commit_document_upload(
            database,
            &self.id,
            &self.name,
            &bytes,
            self.timestamp,
        )?)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn incomplete_or_contended_upload_keeps_the_document_absent_until_commit() {
        let root = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(root.path()).unwrap();
        let path = workspace.db_path.as_deref().unwrap();
        let original = b"\x00\r\n\xFF";
        let request = Request {
            method: "POST".into(),
            path: PATH.into(),
            filename: "R%C3%A9sum%C3%A9.pdf".into(),
            body: original.to_vec(),
        };
        let upload = Upload::bind(&request).unwrap();
        assert!(upload.save_from_pipe(path, &original[..3]).is_err());
        assert!(upload.save_from_pipe(path, &b"extra bytes"[..]).is_err());
        assert!(workspace.documents().unwrap().is_empty());

        let writer = rusqlite::Connection::open(path).unwrap();
        writer.execute_batch("BEGIN EXCLUSIVE;").unwrap();
        assert!(matches!(
            upload.save_from_pipe(path, original.as_slice()),
            Err(RequestError::WorkspaceBusy)
        ));
        writer.execute_batch("ROLLBACK;").unwrap();
        assert!(workspace.documents().unwrap().is_empty());

        upload.save_from_pipe(path, original.as_slice()).unwrap();
        assert!(upload.save_from_pipe(path, original.as_slice()).is_err());
        let documents = workspace.documents().unwrap();
        assert_eq!(documents.len(), 1);
        assert_eq!(documents[0].name, "Résumé.pdf");
        assert_eq!(
            workspace.document_content(&upload.id).unwrap().unwrap(),
            original
        );
    }
}

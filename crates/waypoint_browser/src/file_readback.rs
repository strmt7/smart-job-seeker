//! Bounded readback of an existing native file selection.
use super::*;

#[derive(serde::Serialize, PartialEq, Eq)]
pub(super) struct FileExpectation {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

impl FileExpectation {
    /// Reads the browser name, byte length and digest of the local attachment at `path`.
    /// An optional `pinned_hash` identifies the bytes selected for the rehearsal.
    ///
    /// # Errors
    /// Rejects names outside UTF-8, unreadable files, files over 10 MiB and
    /// inconsistent length or digest.
    pub(super) fn read(
        path: &std::path::Path,
        pinned_hash: Option<&str>,
    ) -> Result<Self, DriverError> {
        use std::io::Read;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| DriverError("File name cannot be represented in the browser".into()))?;
        let metadata = std::fs::metadata(path)
            .map_err(|e| DriverError(format!("Cannot read attachment: {e}")))?;
        let cap = 10 * 1024 * 1024;
        if !metadata.is_file() || metadata.len() > cap {
            return Err(DriverError(
                "Attachment is not a regular file of verifiable size".into(),
            ));
        }
        let file = std::fs::File::open(path)
            .map_err(|e| DriverError(format!("Cannot read attachment: {e}")))?;
        let opened = file
            .metadata()
            .map_err(|e| DriverError(format!("Cannot read attachment: {e}")))?;
        if !opened.is_file() || opened.len() != metadata.len() {
            return Err(DriverError("Attachment changed during verification".into()));
        }
        let (sha256, size) = waypoint_domain::sha256_stream(file.take(cap + 1))
            .map_err(|e| DriverError(format!("Cannot read attachment: {e}")))?;
        if size != metadata.len() {
            return Err(DriverError("Attachment changed during verification".into()));
        }
        if pinned_hash.is_some_and(|hash| hash != sha256) {
            return Err(DriverError(
                "Staged attachment differs from its verified inventory".into(),
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            size,
            sha256,
        })
    }
}

#[test]
fn file_expectation_checks_digest_and_size() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fictional.pdf");
    let bytes = b"Fictional PDF";
    std::fs::write(&path, bytes).unwrap();
    let pinned = waypoint_domain::sha256_hex(bytes);
    let expectation = FileExpectation::read(&path, Some(&pinned)).unwrap();
    assert_eq!(expectation.name, "fictional.pdf");
    assert_eq!(expectation.size, bytes.len() as u64);
    assert_eq!(expectation.sha256, pinned);

    std::fs::write(&path, b"FICTIONAL PDF").unwrap();
    let error = FileExpectation::read(&path, Some(&pinned)).err().unwrap();
    assert!(error.to_string().contains("verified inventory"));

    let file = std::fs::File::create(&path).unwrap();
    file.set_len(10 * 1024 * 1024 + 1).unwrap();
    drop(file);
    let error = FileExpectation::read(&path, None).err().unwrap();
    assert!(error.to_string().contains("verifiable size"));
}

#[derive(serde::Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum FileSelectionReadback {
    NotRetained,
    Different,
    Unavailable,
    Verified { accept: String },
}

pub(super) struct FileInspection<'a> {
    /// CDP object ID for a native file input in the verification context.
    pub input: &'a str,
    /// Expected files in browser order. An empty slice requires an empty selection.
    pub expected: &'a [FileExpectation],
    /// `None` accepts any owner. `Some(None)` requires no owner and `Some(Some(id))`
    /// requires the form with that CDP object ID.
    pub original_form: Option<Option<&'a str>>,
}

impl CdpDriver {
    /// Confirms that `selector` resolves to an enabled native file input whose
    /// current file list is empty.
    ///
    /// # Errors
    /// Returns an error when the field, its browser context or the empty list
    /// cannot be verified.
    pub fn verify_empty_file_field(&mut self, selector: &str) -> Result<(), DriverError> {
        let context = self.recorded_file_inspection_context(selector)?;
        let node = self
            .node_id(selector)?
            .ok_or_else(|| DriverError("File field not found".into()))?;
        self.with_file_review_object(json!({"nodeId":node}), Some(context), |driver, input| {
            let result = driver.inspect_file_selections(&[FileInspection {
                input,
                expected: &[],
                original_form: None,
            }])?;
            match result.as_slice() {
                [FileSelectionReadback::Verified { .. }] => Ok(()),
                _ => Err(DriverError(
                    "The file field could not be verified as empty".into(),
                )),
            }
        })
    }

    /// Creates a file inspection world for the current `selector`, using its
    /// recorded frame when available. Returns the CDP execution context ID.
    pub(super) fn recorded_file_inspection_context(
        &mut self,
        selector: &str,
    ) -> Result<u64, DriverError> {
        #[cfg(windows)]
        if let Some(scope) = self.recorded_inline_control_scope(selector)? {
            return self.file_inspection_context(Some(scope.frame()));
        }
        #[cfg(not(windows))]
        let _ = selector;
        self.file_inspection_context(None)
    }

    /// Opens an isolated verification world in `frame`. With `None`, uses the
    /// current page's root frame. Returns the CDP execution context ID.
    ///
    /// # Errors
    /// Returns an error when the frame or its verification world is unavailable.
    pub(super) fn file_inspection_context(
        &mut self,
        frame: Option<&str>,
    ) -> Result<u64, DriverError> {
        let tree;
        let frame = match frame {
            Some(frame) => frame,
            None => {
                tree = self
                    .cdp
                    .call("Page.getFrameTree", json!({}))
                    .map_err(derr)?;
                tree.pointer("/frameTree/frame/id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| DriverError("File inspection frame is unavailable".into()))?
            }
        };
        let world = self
            .cdp
            .call(
                "Page.createIsolatedWorld",
                json!({"frameId":frame, "worldName":"Smart Jobseeker file verification"}),
            )
            .map_err(derr)?;
        world["executionContextId"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(|| DriverError("File verification world is unavailable".into()))
    }

    /// Resolves `params` for `DOM.resolveNode`, using `context` when supplied.
    /// The caller owns the returned CDP object ID and releases it after inspection.
    pub(super) fn file_review_object(
        &mut self,
        mut params: Value,
        context: Option<u64>,
    ) -> Result<String, DriverError> {
        if let Some(context) = context {
            params["executionContextId"] = json!(context);
        }
        let resolved = self.cdp.call("DOM.resolveNode", params).map_err(derr)?;
        resolved
            .pointer("/object/objectId")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| DriverError("Cannot inspect file field".into()))
    }

    /// Resolves `node` in the optional execution `context`, calls `inspect` with
    /// the object ID and releases that ID after the callback returns its result.
    pub(super) fn with_file_review_object<T>(
        &mut self,
        node: Value,
        context: Option<u64>,
        inspect: impl FnOnce(&mut Self, &str) -> Result<T, DriverError>,
    ) -> Result<T, DriverError> {
        let object = self.file_review_object(node, context)?;
        let result = inspect(self, &object);
        self.release_file_review_object(&object);
        result
    }

    /// Releases the CDP file review `object` if its context still exists.
    pub(super) fn release_file_review_object(&mut self, object: &str) {
        let _ = self
            .cdp
            .call("Runtime.releaseObject", json!({"objectId":object}));
    }

    /// Verifies the ordered `selections` in one browser call. Returns one
    /// readback per input in the supplied order, or an empty list for no inputs.
    ///
    /// # Errors
    /// Returns an error when the browser call fails or omits any readback.
    pub(super) fn inspect_file_selections(
        &mut self,
        selections: &[FileInspection<'_>],
    ) -> Result<Vec<FileSelectionReadback>, DriverError> {
        let Some(first) = selections.first() else {
            return Ok(vec![]);
        };
        let specs = selections
            .iter()
            .map(
                |item| json!({"expected":item.expected,"requireForm":item.original_form.is_some()}),
            )
            .collect::<Vec<_>>();
        let mut arguments = vec![json!({"value":specs})];
        for item in selections {
            arguments.push(json!({"objectId":item.input}));
            arguments.push(
                item.original_form
                    .flatten()
                    .map_or_else(|| json!({"value":null}), |id| json!({"objectId":id})),
            );
        }
        let read = self.cdp.call("Runtime.callFunctionOn", json!({
            "objectId":first.input,"functionDeclaration":include_str!("file_selection_readback.js"),
            "arguments":arguments,
            "awaitPromise":true,"returnByValue":true
        })).map_err(derr)?;
        let inspected = if read.get("exceptionDetails").is_none() {
            read.pointer("/result/value")
                .cloned()
                .and_then(|value| serde_json::from_value::<Vec<FileSelectionReadback>>(value).ok())
        } else {
            None
        };
        inspected
            .filter(|items| items.len() == selections.len())
            .ok_or_else(|| DriverError("Cannot inspect the current file selections".into()))
    }
}

//! Short-lived reads of native elements in a single document and CDP world.
use super::{
    derr, CdpDriver, DriverError, RenderedFormLabel, FORM_CONTROL_INSPECTION_LIMIT,
    RECORDED_TAB_SCOPE,
};
use serde_json::{json, Value};
use std::sync::LazyLock;

// Bound live remote objects and the maximum return size of one call. This is
// a chunk size, not a limit on the number of fields inspected.
pub(super) const CHUNK: usize = 32;
const GROUP: &str = "smart-jobseeker-rendered-observations";
static OBSERVE: LazyLock<String> = LazyLock::new(|| {
    include_str!("rendered_visibility.js")
        .replace("/*RECORDED_TAB_SCOPE*/", RECORDED_TAB_SCOPE)
        .replace("/*BOXLESS_READER*/", include_str!("boxless_text_root.js"))
});

impl CdpDriver {
    /// Resolve every node by its current browser ID. A label read also takes
    /// one structural control path per node. Never reuse results across reads.
    /// A protocol, cardinality or release failure invalidates the entire group.
    pub(super) fn read_rendered_nodes(
        &mut self,
        nodes: &[u64],
        inactive: bool,
        paths: Option<&[&str]>,
    ) -> Result<Vec<Value>, DriverError> {
        if nodes.is_empty() || nodes.len() > CHUNK || paths.is_some_and(|p| p.len() != nodes.len())
        {
            return Err(DriverError("Invalid rendered field group".into()));
        }
        // The driver is exclusively borrowed. No other group or nested
        // observation uses this name during resolution and release.
        let result = self.observe_group(nodes, inactive, paths);
        self.cdp
            .call("Runtime.releaseObjectGroup", json!({"objectGroup": GROUP}))
            .map_err(derr)?;
        result
    }

    fn observe_group(
        &mut self,
        nodes: &[u64],
        inactive: bool,
        paths: Option<&[&str]>,
    ) -> Result<Vec<Value>, DriverError> {
        let mut arguments = vec![
            json!({"value":inactive}),
            json!({"value":FORM_CONTROL_INSPECTION_LIMIT}),
            json!({"value":paths}),
        ];
        let objects = self.cdp.resolve_nodes(nodes, GROUP).map_err(derr)?;
        let (receiver, rest) = objects
            .split_first()
            .ok_or_else(|| DriverError("Missing field handle".into()))?;
        arguments.extend(rest.iter().map(|object| json!({"objectId":object})));
        let mut result = self
            .cdp
            .call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId":receiver, "functionDeclaration": OBSERVE.as_str(),
                    "arguments":arguments, "returnByValue":true
                }),
            )
            .map_err(derr)?;
        if result.get("exceptionDetails").is_none() {
            if let Some(Value::Array(rows)) = result.pointer_mut("/result/value") {
                if rows.len() == nodes.len() {
                    return Ok(std::mem::take(rows));
                }
            }
        }
        Err(DriverError(
            "A form changed during inspection. Review it before continuing.".into(),
        ))
    }

    /// Keep a missing or unreadable observation distinct from a native label
    /// proven to belong to a different control.
    pub(super) fn parse_rendered_label(row: &Value) -> Option<RenderedFormLabel> {
        Self::parse_control_visibility(row.get("state")?).ok()?;
        let caption = row.get("caption")?;
        match caption.get("associated")?.as_bool()? {
            false => Some(RenderedFormLabel::Unbound),
            true => Some(RenderedFormLabel::Associated(
                caption
                    .get("text")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty() && s.len() <= 500)
                    .map(str::to_owned),
            )),
        }
    }
}

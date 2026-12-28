//! Resolve independent native handles for a single owned document read.
//! No mutations or cross-session calls can be pipelined here.
use super::{err, Cdp, CdpError};
#[cfg(windows)]
use super::{parse_protocol_message, Instant};
use serde_json::{json, Value};

const METHOD: &str = "DOM.resolveNode";

fn handle(reply: &Value) -> Result<String, CdpError> {
    reply
        .pointer("/object/objectId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| CdpError("A field disappeared during inspection".into()))
}

#[cfg(any(windows, test))]
fn place_reply(
    reply: &Value,
    session: &str,
    first: u64,
    slots: &mut [Option<String>],
) -> Result<usize, CdpError> {
    if reply.get("sessionId").and_then(Value::as_str) != Some(session)
        || reply.get("error").is_some()
        || reply.get("method").is_some()
    {
        return err("Field lookup failed or changed session");
    }
    let index = reply
        .get("id")
        .and_then(Value::as_u64)
        .and_then(|id| id.checked_sub(first))
        .and_then(|index| usize::try_from(index).ok())
        .ok_or_else(|| CdpError("Invalid field lookup identifier".into()))?;
    let slot = slots
        .get_mut(index)
        .filter(|slot| slot.is_none())
        .ok_or_else(|| CdpError("Unexpected or duplicate field lookup reply".into()))?;
    *slot = Some(handle(&reply["result"])?);
    Ok(index)
}

impl Cdp {
    /// Resolve up to one chunk in input order. The caller must release
    /// the object group even if some lookups fail or time out.
    pub(crate) fn resolve_nodes(
        &mut self,
        nodes: &[u64],
        group: &str,
    ) -> Result<Vec<String>, CdpError> {
        if let [node] = nodes {
            let value = self.call(METHOD, json!({"nodeId":node,"objectGroup":group}))?;
            return Ok(vec![handle(&value)?]);
        }
        #[cfg(windows)]
        if matches!(self.transport, super::ProtocolTransport::Rehearsal(_))
            && !nodes.is_empty()
            && nodes.len() <= crate::rendered_observations::CHUNK
        {
            let result = self.resolve_window(nodes, group);
            if result.is_err() {
                self.paused_event_lost = true;
            }
            return result;
        }
        err("Grouped field lookup requires a bounded saved rehearsal")
    }

    #[cfg(windows)]
    fn resolve_window(&mut self, nodes: &[u64], group: &str) -> Result<Vec<String>, CdpError> {
        let start = Instant::now();
        let first = self.next_id + 1;
        let mut slots = vec![None; nodes.len()];
        let mut sent = Vec::with_capacity(nodes.len());
        let result = (|| {
            for node in nodes {
                if start.elapsed() >= self.timeout {
                    return err("Field lookup timed out");
                }
                sent.push(Instant::now());
                self.next_id += 1;
                self.transport.send(
                    json!({
                        "id":self.next_id, "method":METHOD, "sessionId":self.session,
                        "params":{"nodeId":node,"objectGroup":group}
                    })
                    .to_string(),
                )?;
            }
            let mut remaining = nodes.len();
            while remaining != 0 {
                let wait = self.timeout.saturating_sub(start.elapsed());
                if wait.is_zero() {
                    return err("Field lookup timed out");
                }
                let raw = self
                    .transport
                    .receive(wait)?
                    .ok_or_else(|| CdpError("Field lookup timed out".into()))?;
                let reply = parse_protocol_message(&raw, false)
                    .map_err(|_| CdpError("Invalid field lookup response".into()))?;
                if reply.get("id").is_none() {
                    self.observe_protocol_event(reply, raw.len());
                    continue;
                }
                let index = place_reply(&reply, &self.session, first, &mut slots)?;
                if let Some(timings) = self.call_timings.as_mut() {
                    timings.record(METHOD, false, sent[index].elapsed());
                }
                remaining -= 1;
            }
            Ok(())
        })();
        if let Some(timings) = self.call_timings.as_mut() {
            for (slot, instant) in slots.iter().zip(sent) {
                if slot.is_none() {
                    timings.record(METHOD, true, instant.elapsed());
                }
            }
        }
        result?;
        slots
            .into_iter()
            .collect::<Option<_>>()
            .ok_or_else(|| CdpError("Incomplete field lookup".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_follow_requested_nodes_and_cannot_cross_sessions_or_repeat() {
        let mut slots = [None, None];
        let reply = |id, session: &str, value: &str| json!({"id":id,"sessionId":session,"result":{"object":{"objectId":value}}});
        for invalid in [
            reply(6, "page", "early"),
            reply(9, "page", "late"),
            reply(7, "frame", "wrong"),
            reply(7, "page", ""),
            json!({"id":7,"sessionId":"page","error":{}}),
        ] {
            assert!(place_reply(&invalid, "page", 7, &mut slots).is_err());
        }
        place_reply(&reply(8, "page", "second"), "page", 7, &mut slots).unwrap();
        assert!(place_reply(&reply(8, "page", "duplicate"), "page", 7, &mut slots).is_err());
        place_reply(&reply(7, "page", "first"), "page", 7, &mut slots).unwrap();
        assert_eq!(slots, [Some("first".into()), Some("second".into())]);
    }
}

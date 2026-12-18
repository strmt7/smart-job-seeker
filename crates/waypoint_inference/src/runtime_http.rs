//! Bounded HTTP/1.1 for local inference runtimes.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

fn write_guarded(
    stream: &mut impl Write,
    mut bytes: &[u8],
    timeout: Duration,
    check: &impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    let mut last_progress = Instant::now();
    while !bytes.is_empty() {
        check()?;
        match stream.write(bytes) {
            Ok(0) => return Err("write: connection closed".into()),
            Ok(n) => {
                bytes = &bytes[n..];
                last_progress = Instant::now();
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if last_progress.elapsed() >= timeout {
                    return Err("timeout writing to runtime".into());
                }
            }
            Err(e) => return Err(format!("write: {e}")),
        }
    }
    Ok(())
}

/// Sends one bounded request to the already owned local inference runtime,
/// checking the workflow `guard` and `timeout_ms` through completion. Returns
/// the HTTP status and decoded response bytes, including non-success statuses.
/// # Errors
/// Reports invalid local admission, deadline/guard failures, transport errors
/// and incomplete, malformed or oversized responses.
pub(crate) fn authenticated_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
    bearer: &str,
    guard: &(dyn Fn() -> Result<(), String> + Send + Sync),
) -> Result<(u16, Vec<u8>), String> {
    if addr.ip() != std::net::Ipv4Addr::LOCALHOST || addr.port() == 0 {
        return Err("Authenticated inference requires IPv4 loopback".into());
    }
    if bearer.is_empty()
        || bearer.len() > 128
        || !bearer
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err("Invalid inference bearer token".into());
    }
    let timeout = Duration::from_millis(timeout_ms);
    let started = Instant::now();
    let check = || -> Result<(), String> {
        guard()?;
        if started.elapsed() >= timeout {
            return Err("local runtime request deadline exceeded".into());
        }
        Ok(())
    };
    check()?;
    #[cfg(debug_assertions)]
    crate::HTTP_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut stream = TcpStream::connect_timeout(&addr, timeout.min(Duration::from_secs(10)))
        .map_err(|e| format!("connect {addr}: {e}"))?;
    stream
        .set_read_timeout(Some(timeout.min(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout.min(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;

    let body_bytes = body.unwrap_or(&[]);
    let authorization = format!("Authorization: Bearer {bearer}\r\n");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{authorization}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    );
    write_guarded(&mut stream, head.as_bytes(), timeout, &check)?;
    write_guarded(&mut stream, body_bytes, timeout, &check)?;

    let mut raw = Vec::with_capacity(8 * 1024);
    const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
    let mut buf = [0u8; 16 * 1024];
    loop {
        check()?;
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > MAX_RESPONSE_BYTES {
                    return Err("runtime response exceeds the 8 MiB limit".into());
                }
                if let Some(split) = find_headers_end(&raw) {
                    let headers = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
                    if headers.contains("transfer-encoding: chunked") {
                        // chunked: stop when the terminating chunk is present
                        if body_complete_chunked(&raw[split + 4..]) {
                            break;
                        }
                    } else if let Some(len) = content_length(&headers) {
                        if raw.len().saturating_sub(split + 4) >= len {
                            break;
                        }
                    }
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => return Err(format!("read: {e}")),
        }
    }
    // Pressure or cancellation can arise while the final read is blocked.
    // Recheck before accepting a complete response, including short responses
    // that arrive between two periodic checks.
    check()?;
    let split = find_headers_end(&raw).ok_or("malformed HTTP response")?;
    let status: u16 = String::from_utf8_lossy(&raw[..split])
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or("malformed status line")?;
    let headers = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let body_raw = &raw[split + 4..];
    let bytes = if headers.contains("transfer-encoding: chunked") {
        decode_chunked(body_raw).ok_or("invalid chunked body")?
    } else {
        match content_length(&headers) {
            Some(len) if body_raw.len() >= len => body_raw[..len].to_vec(),
            Some(_) => return Err("incomplete content-length body".into()),
            None => body_raw.to_vec(),
        }
    };
    Ok((status, bytes))
}

fn find_headers_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|w| w == b"\r\n\r\n")
}

fn content_length(headers: &str) -> Option<usize> {
    for line in headers.lines() {
        if let Some(v) = line.strip_prefix("content-length:") {
            return v.trim().parse().ok();
        }
    }
    None
}

fn body_complete_chunked(body: &[u8]) -> bool {
    decode_chunked(body).is_some()
}

/// Decodes a chunked body; returns None while incomplete/corrupt.
fn decode_chunked(body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0;
    loop {
        let line_end = body
            .get(pos..)?
            .windows(2)
            .position(|w| w == b"\r\n")?
            .checked_add(pos)?;
        let size_str = std::str::from_utf8(&body[pos..line_end]).ok()?;
        let size = usize::from_str_radix(size_str.trim().split(';').next()?, 16).ok()?;
        pos = line_end + 2;
        if size == 0 {
            let remainder = body.get(pos..)?;
            return (remainder.starts_with(b"\r\n")
                || remainder.windows(4).any(|w| w == b"\r\n\r\n"))
            .then_some(out);
        }
        let end = pos.checked_add(size)?;
        let next = end.checked_add(2)?;
        if body.get(end..next)? != b"\r\n" {
            return None;
        }
        out.extend_from_slice(body.get(pos..end)?);
        pos = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_interrupts_a_partially_written_request() {
        struct SlowWriter(usize);

        impl Write for SlowWriter {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0 += 1;
                if self.0 == 1 {
                    Ok(bytes.len().min(2))
                } else {
                    Err(std::io::ErrorKind::TimedOut.into())
                }
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let checks = std::cell::Cell::new(0);
        let check = || {
            checks.set(checks.get() + 1);
            if checks.get() >= 3 {
                Err("memory pressure".into())
            } else {
                Ok(())
            }
        };
        let mut writer = SlowWriter(0);
        assert_eq!(
            write_guarded(&mut writer, b"abcdef", Duration::from_secs(10), &check).unwrap_err(),
            "memory pressure"
        );
        assert_eq!(writer.0, 2);
    }

    #[test]
    fn fragmented_chunks_require_the_terminator() {
        let body = b"3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n";
        for end in 0..body.len() {
            assert!(
                decode_chunked(&body[..end]).is_none(),
                "prefix length {end}"
            );
        }
        assert_eq!(decode_chunked(body).unwrap(), b"abcde");
        assert!(decode_chunked(b"3\r\nabcXX0\r\n\r\n").is_none());
        assert!(decode_chunked(b"ffffffffffffffff\r\n").is_none());
    }
}

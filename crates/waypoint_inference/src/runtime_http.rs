//! Bounded HTTP/1.1 for local inference runtimes.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Blocking HTTP/1.1 over a fresh loopback connection. Supports
/// Content-Length and chunked responses. std-only by design: the inference
/// runtime is loopback, so no TLS stack is pulled into the supply chain.
#[cfg(any(test, feature = "legacy-comparison"))]
pub fn http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
) -> Result<(u16, Vec<u8>), String> {
    http_request_guarded(addr, method, path, body, timeout_ms, None, None)
}

/// Issue a request while periodically rechecking a caller-supplied guard.
/// A failed guard closes this connection; it does not unload the runtime model.
#[cfg(any(test, feature = "legacy-comparison"))]
pub fn http_request_with_guard(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
    guard: &(dyn Fn() -> Result<(), String> + Send + Sync),
) -> Result<(u16, Vec<u8>), String> {
    http_request_guarded(addr, method, path, body, timeout_ms, None, Some(guard))
}

pub(crate) fn write_guarded(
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

#[cfg(any(test, feature = "legacy-comparison"))]
pub(crate) fn http_request_guarded(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
    cancel: Option<&AtomicBool>,
    guard: Option<&(dyn Fn() -> Result<(), String> + Send + Sync)>,
) -> Result<(u16, Vec<u8>), String> {
    send(
        addr,
        method,
        path,
        body,
        Options {
            timeout_ms,
            cancel,
            guard,
            bearer: None,
        },
    )
}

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
    send(
        addr,
        method,
        path,
        body,
        Options {
            timeout_ms,
            cancel: None,
            guard: Some(guard),
            bearer: Some(bearer),
        },
    )
}

struct Options<'a> {
    timeout_ms: u64,
    cancel: Option<&'a AtomicBool>,
    guard: Option<&'a (dyn Fn() -> Result<(), String> + Send + Sync)>,
    bearer: Option<&'a str>,
}

fn send(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    options: Options<'_>,
) -> Result<(u16, Vec<u8>), String> {
    let Options {
        timeout_ms,
        cancel,
        guard,
        bearer,
    } = options;
    let timeout = Duration::from_millis(timeout_ms);
    let started = Instant::now();
    let check = || -> Result<(), String> {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err("request cancelled".into());
        }
        if let Some(guard) = guard {
            guard()?;
        }
        if started.elapsed() >= timeout {
            return Err("local runtime request deadline exceeded".into());
        }
        Ok(())
    };
    check()?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout.min(Duration::from_secs(10)))
        .map_err(|e| format!("connect {addr}: {e}"))?;
    stream
        .set_read_timeout(Some(timeout.min(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout.min(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;

    let body_bytes = body.unwrap_or(&[]);
    let authorization = bearer
        .map(|key| format!("Authorization: Bearer {key}\r\n"))
        .unwrap_or_default();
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

pub(crate) fn find_headers_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|w| w == b"\r\n\r\n")
}

pub(crate) fn content_length(headers: &str) -> Option<usize> {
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
pub(crate) fn decode_chunked(body: &[u8]) -> Option<Vec<u8>> {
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

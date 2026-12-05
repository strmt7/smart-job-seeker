//! Read Windows TCP listener ownership without starting a worker process.
use std::{
    mem::{offset_of, size_of},
    net::Ipv4Addr,
};
use windows_sys::Win32::{
    Foundation::ERROR_INSUFFICIENT_BUFFER,
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_TCPTABLE_OWNER_PID, MIB_TCP_STATE_LISTEN, TCP_TABLE_OWNER_PID_LISTENER,
    },
    Networking::WinSock::{AF_INET, AF_INET6},
};

const WORD: usize = size_of::<u32>();
const MAX_TABLE_BYTES: usize = 4 * 1024 * 1024;

struct Layout {
    family: u16,
    start: usize,
    width: usize,
    port: usize,
    state: usize,
    pid: usize,
    ipv4: Option<usize>,
}

const IPV4: Layout = Layout {
    family: AF_INET,
    start: offset_of!(MIB_TCPTABLE_OWNER_PID, table) / WORD,
    width: size_of::<MIB_TCPROW_OWNER_PID>() / WORD,
    port: offset_of!(MIB_TCPROW_OWNER_PID, dwLocalPort) / WORD,
    state: offset_of!(MIB_TCPROW_OWNER_PID, dwState) / WORD,
    pid: offset_of!(MIB_TCPROW_OWNER_PID, dwOwningPid) / WORD,
    ipv4: Some(offset_of!(MIB_TCPROW_OWNER_PID, dwLocalAddr) / WORD),
};

const IPV6: Layout = Layout {
    family: AF_INET6,
    start: offset_of!(MIB_TCP6TABLE_OWNER_PID, table) / WORD,
    width: size_of::<MIB_TCP6ROW_OWNER_PID>() / WORD,
    port: offset_of!(MIB_TCP6ROW_OWNER_PID, dwLocalPort) / WORD,
    state: offset_of!(MIB_TCP6ROW_OWNER_PID, dwState) / WORD,
    pid: offset_of!(MIB_TCP6ROW_OWNER_PID, dwOwningPid) / WORD,
    ipv4: None,
};

#[derive(Debug, PartialEq, Eq)]
struct ListenerOwner {
    pid: u32,
    ipv4_loopback: bool,
}

#[allow(unsafe_code)]
fn read_table(family: u16) -> Result<Vec<u32>, String> {
    let mut words = vec![0u32; 1024 / WORD];
    for _ in 0..3 {
        let capacity = words.len() * WORD;
        let mut bytes = capacity as u32;
        // SAFETY: The initialized u32 vector provides aligned writable storage
        // for the reported capacity. The two owner tables contain only integer
        // data. The kernel writes the result synchronously and retains no pointer.
        let status = unsafe {
            GetExtendedTcpTable(
                words.as_mut_ptr().cast(),
                &mut bytes,
                0,
                u32::from(family),
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        let bytes = bytes as usize;
        if status == 0 {
            if !(WORD..=capacity).contains(&bytes) {
                return Err("Windows returned an invalid TCP listener table size".into());
            }
            words.truncate(bytes / WORD);
            return Ok(words);
        }
        if status != ERROR_INSUFFICIENT_BUFFER {
            return Err(format!(
                "Windows could not read TCP listener ownership ({status})"
            ));
        }
        if bytes <= capacity || bytes > MAX_TABLE_BYTES {
            return Err("Windows TCP listener table exceeded its buffer bounds".into());
        }
        words.resize(bytes.div_ceil(WORD), 0);
    }
    Err("Windows TCP listener table kept changing".into())
}

fn matching_rows(words: &[u32], layout: &Layout, port: u16) -> Result<Vec<ListenerOwner>, String> {
    let rows = words
        .first()
        .and_then(|count| (*count as usize).checked_mul(layout.width))
        .and_then(|length| words.get(layout.start..)?.get(..length))
        .ok_or("Windows returned an invalid TCP listener row count")?;
    let mut owners = Vec::new();
    for row in rows.chunks_exact(layout.width) {
        if u16::from_be(row[layout.port] as u16) != port {
            continue;
        }
        let pid = row[layout.pid];
        if row[layout.state] != MIB_TCP_STATE_LISTEN as u32 || pid == 0 {
            return Err("Windows reported incomplete TCP listener ownership".into());
        }
        let ipv4_loopback = layout
            .ipv4
            .is_some_and(|address| row[address].to_ne_bytes() == Ipv4Addr::LOCALHOST.octets());
        owners.push(ListenerOwner { pid, ipv4_loopback });
    }
    Ok(owners)
}

fn listeners(port: u16) -> Result<Vec<ListenerOwner>, String> {
    let mut result = Vec::new();
    for layout in [IPV4, IPV6] {
        result.extend(matching_rows(&read_table(layout.family)?, &layout, port)?);
    }
    Ok(result)
}

/// Checks that the observed listener inventory for the port contains exactly one IPv4 loopback
/// listener owned by the supplied process ID.
///
/// # Errors
/// Reports native inventory failure or changed or ambiguous listener ownership.
pub(crate) fn require_owned_loopback(port: u16, pid: u32) -> Result<(), String> {
    if listeners(port)?
        == [ListenerOwner {
            pid,
            ipv4_loopback: true,
        }]
    {
        Ok(())
    } else {
        Err("Private listener ownership changed or is ambiguous".into())
    }
}

/// Returns whether the native listener inventory for the port is empty.
///
/// # Errors
/// Reports native inventory failure.
pub(crate) fn is_released(port: u16) -> Result<bool, String> {
    Ok(listeners(port)?.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_owner_and_release_use_the_native_tables() {
        let socket = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        require_owned_loopback(port, std::process::id()).unwrap();
        assert!(require_owned_loopback(port, 0).is_err());
        assert!(!is_released(port).unwrap());
        drop(socket);
        assert!(is_released(port).unwrap());
    }

    #[test]
    fn ipv6_and_incomplete_rows_cannot_prove_ipv4_loopback_ownership() {
        let port: u16 = 32123;
        let mut words = vec![0; IPV6.start + IPV6.width];
        words[0] = 1;
        words[IPV6.start + IPV6.port] = u32::from(port.to_be());
        words[IPV6.start + IPV6.state] = MIB_TCP_STATE_LISTEN as u32;
        words[IPV6.start + IPV6.pid] = 123;
        assert_eq!(
            matching_rows(&words, &IPV6, port).unwrap(),
            [ListenerOwner {
                pid: 123,
                ipv4_loopback: false,
            }]
        );
        words[IPV6.start + IPV6.state] = 0;
        assert!(matching_rows(&words, &IPV6, port).is_err());
        words[0] = 2;
        assert!(matching_rows(&words, &IPV6, port).is_err());
    }

    #[test]
    fn wildcard_ipv4_listener_is_present_without_proving_loopback_ownership() {
        let port: u16 = 42421;
        let mut words = vec![0; IPV4.start + IPV4.width];
        words[0] = 1;
        words[IPV4.start + IPV4.port] = u32::from(port.to_be());
        words[IPV4.start + IPV4.state] = MIB_TCP_STATE_LISTEN as u32;
        words[IPV4.start + IPV4.pid] = 123;
        assert_eq!(
            matching_rows(&words, &IPV4, port).unwrap(),
            [ListenerOwner {
                pid: 123,
                ipv4_loopback: false,
            }]
        );
    }
}

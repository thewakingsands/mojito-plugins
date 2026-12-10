//! The system's IPv4 TCP connection table.
use crate::tcp::{Connection, Row};
use std::net::{Ipv4Addr, SocketAddrV4};
use windows_sys::Win32::{
  Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR},
  NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
  },
  Networking::WinSock::AF_INET,
};

/// Addresses and ports in the table are in network byte order.
pub fn endpoint(address: u32, port: u32) -> SocketAddrV4 {
  SocketAddrV4::new(
    Ipv4Addr::from(address.to_ne_bytes()),
    u16::from_be(port as u16),
  )
}

pub fn rows(buffer: &mut Vec<u64>) -> Vec<Row> {
  let mut size = (buffer.len() * 8) as u32;
  loop {
    let status = unsafe {
      GetExtendedTcpTable(
        buffer.as_mut_ptr().cast(),
        &mut size,
        0,
        AF_INET as u32,
        TCP_TABLE_OWNER_PID_ALL,
        0,
      )
    };
    match status {
      NO_ERROR => break,
      // Connections may appear between the two calls, so retry with the size the call asked for.
      ERROR_INSUFFICIENT_BUFFER => buffer.resize((size as usize).div_ceil(8) + 64, 0),
      _ => return Vec::new(),
    }
    size = (buffer.len() * 8) as u32;
  }
  // `MIB_TCPTABLE_OWNER_PID` is a `u32` count followed by the rows; the `u64` buffer keeps it aligned.
  let count = unsafe { *(buffer.as_ptr() as *const u32) } as usize;
  let capacity = (buffer.len() * size_of::<u64>() - 4) / size_of::<MIB_TCPROW_OWNER_PID>();
  let first = unsafe { (buffer.as_ptr() as *const u8).add(4) } as *const MIB_TCPROW_OWNER_PID;
  (0..count.min(capacity))
    .map(|index| {
      let row = unsafe { &*first.add(index) };
      Row {
        connection: Connection {
          local: endpoint(row.dwLocalAddr, row.dwLocalPort),
          remote: endpoint(row.dwRemoteAddr, row.dwRemotePort),
        },
        pid: row.dwOwningPid,
        state: row.dwState,
      }
    })
    .collect()
}

//! Winsock calls: `SIO_TCP_INFO` and socket addresses.
use crate::tcp::Stats;
use std::{
  net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
  os::windows::io::AsRawSocket,
};
use windows_sys::Win32::Networking::WinSock::{
  AF_INET, SIO_TCP_INFO, SOCKADDR, SOCKADDR_IN, SOCKADDR_STORAGE, SOCKET, SOCKET_ERROR,
  TCP_INFO_v0, WSACleanup, WSADATA, WSAEINVAL, WSAEOPNOTSUPP, WSAGetLastError, WSAIoctl,
  WSAStartup, getpeername, getsockname,
};

/// Keeps Winsock started on the polling thread; cleaned up when the thread finishes.
pub struct Winsock(bool);

impl Winsock {
  pub fn start() -> Self {
    let mut data = WSADATA::default();
    Self(unsafe { WSAStartup(0x0202, &mut data) } == 0)
  }
}

impl Drop for Winsock {
  fn drop(&mut self) {
    if self.0 {
      unsafe { WSACleanup() };
    }
  }
}

/// `TCP_INFO_v0` of a socket, or the Winsock error.
pub fn tcp_info(socket: SOCKET) -> Result<TCP_INFO_v0, i32> {
  let version: u32 = 0;
  let mut info = TCP_INFO_v0::default();
  let mut returned = 0;
  let status = unsafe {
    WSAIoctl(
      socket,
      SIO_TCP_INFO,
      (&version as *const u32).cast(),
      size_of::<u32>() as u32,
      (&mut info as *mut TCP_INFO_v0).cast(),
      size_of::<TCP_INFO_v0>() as u32,
      &mut returned,
      std::ptr::null_mut(),
      None,
    )
  };
  if status == SOCKET_ERROR {
    Err(unsafe { WSAGetLastError() })
  } else {
    Ok(info)
  }
}

pub fn stats(info: &TCP_INFO_v0) -> Option<Stats> {
  Stats::from_tcp_info(info.State, info.RttUs, info.BytesOut, info.BytesRetrans)
}

fn address(socket: SOCKET, peer: bool) -> Option<SocketAddrV4> {
  let mut storage = SOCKADDR_STORAGE::default();
  let mut length = size_of::<SOCKADDR_STORAGE>() as i32;
  let pointer = (&mut storage as *mut SOCKADDR_STORAGE).cast::<SOCKADDR>();
  let status = unsafe {
    if peer {
      getpeername(socket, pointer, &mut length)
    } else {
      getsockname(socket, pointer, &mut length)
    }
  };
  if status == SOCKET_ERROR || storage.ss_family != AF_INET {
    return None;
  }
  let address = unsafe { &*(pointer as *const SOCKADDR_IN) };
  Some(SocketAddrV4::new(
    Ipv4Addr::from(unsafe { address.sin_addr.S_un.S_addr }.to_ne_bytes()),
    u16::from_be(address.sin_port),
  ))
}

pub fn local(socket: SOCKET) -> Option<SocketAddrV4> {
  address(socket, false)
}

pub fn remote(socket: SOCKET) -> Option<SocketAddrV4> {
  address(socket, true)
}

/// A loopback connection of this process, for checking what the system supports.
pub struct Loopback {
  pub client: TcpStream,
  _server: TcpStream,
}

impl Loopback {
  pub fn open() -> Option<Self> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let client = TcpStream::connect(listener.local_addr().ok()?).ok()?;
    let (server, _) = listener.accept().ok()?;
    Some(Self {
      client,
      _server: server,
    })
  }

  pub fn socket(&self) -> SOCKET {
    self.client.as_raw_socket() as SOCKET
  }
}

/// Whether `SIO_TCP_INFO` works here (Windows 10 1703 and later). Only the two errors that mean "not supported"
/// count against it.
pub fn supported(loopback: &Loopback) -> bool {
  !matches!(tcp_info(loopback.socket()), Err(WSAEINVAL | WSAEOPNOTSUPP))
}

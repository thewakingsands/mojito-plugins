//! Reading the game's TCP statistics on Windows.
pub mod connections;
pub mod elevation;
pub mod estats;
mod file;
pub mod fonts;
pub mod handles;
pub mod query;
pub mod sio;

use crate::{
  handles::{Cache, State},
  reader::{Environment, Options, Reading, TcpReader, needs_more_rights},
  status::Method,
  tcp,
};
use std::time::Duration;
use windows_sys::Win32::{
  Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE},
  System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_DUP_HANDLE},
};

struct Process {
  pid: u32,
  handle: HANDLE,
}

impl Drop for Process {
  fn drop(&mut self) {
    unsafe { CloseHandle(self.handle) };
  }
}

/// Opening the game for `PROCESS_DUP_HANDLE` failed; `denied` when access was refused.
struct OpenFailed {
  pid: u32,
  denied: bool,
}

pub struct WindowsReader {
  options: Options,
  method: Method,
  elevated: bool,
  winsock: Option<sio::Winsock>,
  /// The `ObjectTypeIndex` of `File` objects, which sockets are.
  file_type: Option<u16>,
  process: Option<Process>,
  open_failed: Option<OpenFailed>,
  cache: Cache,
  query: query::QueryThread,
  estats: estats::EStats,
  table: Vec<u64>,
  handle_list: Vec<usize>,
  timeout: Duration,
}

// The process handle is only used on the polling thread that owns the reader.
unsafe impl Send for WindowsReader {}

impl WindowsReader {
  pub fn new(options: Options) -> Self {
    Self {
      options,
      method: Method::SioTcpInfo,
      elevated: false,
      winsock: None,
      file_type: None,
      process: None,
      open_failed: None,
      cache: Cache::default(),
      query: query::QueryThread::default(),
      estats: estats::EStats::default(),
      table: Vec::new(),
      handle_list: Vec::new(),
      timeout: query::TIMEOUT,
    }
  }

  /// What the handle cache knows about a handle of the game; for tests.
  pub fn handle_state(&self, handle: u64) -> Option<State> {
    self.cache.state(handle)
  }

  /// Finds the `File` type index from a socket of this process.
  fn find_file_type(&mut self, loopback: &sio::Loopback) -> Option<u16> {
    let pid = unsafe { GetCurrentProcessId() };
    let socket = loopback.socket() as u64;
    handles::list(&mut self.handle_list)?
      .into_iter()
      .find(|handle| handle.pid == pid && handle.value == socket)
      .map(|handle| handle.object_type)
  }

  fn open(&mut self, pid: u32) -> Result<HANDLE, bool> {
    if let Some(process) = &self.process
      && process.pid == pid
    {
      return Ok(process.handle);
    }
    if let Some(failed) = &self.open_failed
      && failed.pid == pid
    {
      return Err(failed.denied);
    }
    self.process = None;
    self.cache.clear();
    let handle = unsafe { OpenProcess(PROCESS_DUP_HANDLE, 0, pid) };
    if handle.is_null() {
      let denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
      self.open_failed = Some(OpenFailed { pid, denied });
      return Err(denied);
    }
    self.process = Some(Process { pid, handle });
    Ok(handle)
  }

  fn read_sockets(
    &mut self,
    pid: u32,
    connections: &[tcp::Connection],
  ) -> (Vec<(tcp::Connection, tcp::Stats)>, bool) {
    let process = match self.open(pid) {
      Ok(process) => process,
      Err(denied) => return (Vec::new(), denied),
    };
    let Some(file_type) = self.file_type else {
      return (Vec::new(), false);
    };
    let Some(list) = handles::list(&mut self.handle_list) else {
      return (Vec::new(), false);
    };
    let files: Vec<u64> = list
      .into_iter()
      .filter(|handle| handle.pid == pid && handle.object_type == file_type)
      .map(|handle| handle.value)
      .collect();
    let mut query = query::ProcessQuery {
      thread: &mut self.query,
      process,
      timeout: self.timeout,
      cancel: &self.options.cancel,
    };
    (self.cache.refresh(&mut query, &files, connections), false)
  }
}

impl TcpReader for WindowsReader {
  fn prepare(&mut self) -> Environment {
    self.winsock = Some(sio::Winsock::start());
    self.elevated = elevation::current_elevated();
    let loopback = sio::Loopback::open();
    let supported = loopback.as_ref().is_none_or(sio::supported);
    let forced =
      cfg!(debug_assertions) && std::env::var("MOJITO_PING_FORCE_ESTATS").as_deref() == Ok("1");
    self.method = if supported && !forced {
      Method::SioTcpInfo
    } else {
      Method::EStats
    };
    if self.method == Method::SioTcpInfo {
      self.file_type = loopback
        .as_ref()
        .and_then(|loopback| self.find_file_type(loopback));
    }
    Environment {
      method: self.method,
      elevated: self.elevated,
    }
  }

  fn read(&mut self, pid: u32) -> Reading {
    let rows = connections::rows(&mut self.table);
    let connections = tcp::connections(&rows, pid, self.options.keep_loopback);
    let (stats, denied) = match self.method {
      Method::SioTcpInfo => self.read_sockets(pid, &connections),
      Method::EStats => self.estats.read(&connections),
    };
    Reading {
      connections,
      stats,
      denied,
    }
  }

  fn elevated_game_running(&mut self) -> bool {
    elevation::games()
      .into_iter()
      .any(|rights| needs_more_rights(rights, self.elevated))
  }

  fn reset(&mut self) {
    self.process = None;
    self.open_failed = None;
    self.cache.clear();
    self.estats.clear();
  }

  fn finish(&mut self) {
    self.reset();
    self.query = query::QueryThread::default();
    self.winsock = None;
  }
}

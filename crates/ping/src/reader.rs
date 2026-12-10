//! Reading the game's TCP statistics, behind a trait so the polling thread can be tested without Windows.
use crate::{
  status::Method,
  tcp::{Connection, Stats},
};
use std::sync::{Arc, atomic::AtomicBool};

#[derive(Clone, Debug, Default)]
pub struct Options {
  /// Keep loopback connections, which the game never uses for its servers. Only the integration tests set it.
  pub keep_loopback: bool,
  /// Set when the plugin is stopping, so a long read gives up instead of holding up `stopped`.
  pub cancel: Arc<AtomicBool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Environment {
  pub method: Method,
  pub elevated: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
  pub connections: Vec<Connection>,
  pub stats: Vec<(Connection, Stats)>,
  /// The game process or the statistics refused access.
  pub denied: bool,
}

pub trait TcpReader: Send {
  /// Runs once on the polling thread before the first refresh.
  fn prepare(&mut self) -> Environment;
  /// Reads the connections and statistics of the game process `pid`.
  fn read(&mut self, pid: u32) -> Reading;
  /// Whether an `ffxiv_dx11.exe` that needs more rights than this process is running. Called while not live.
  fn elevated_game_running(&mut self) -> bool;
  /// Forgets the game process and its handles, for a new session.
  fn reset(&mut self);
  /// Runs once on the polling thread after the last refresh.
  fn finish(&mut self);
}

/// The result of checking whether a game process runs as administrator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameRights {
  Elevated,
  NotElevated,
  /// Opening the process or its token was refused, as for a game started with another administrator's account.
  AccessDenied,
  /// Any other failure, for example the process exiting meanwhile.
  Unknown,
}

pub fn needs_more_rights(rights: GameRights, elevated: bool) -> bool {
  !elevated && matches!(rights, GameRights::Elevated | GameRights::AccessDenied)
}

/// Stands in for the Windows reader where there is no Windows, so the crate builds and tests everywhere.
#[cfg(not(windows))]
pub struct Unsupported;

#[cfg(not(windows))]
impl TcpReader for Unsupported {
  fn prepare(&mut self) -> Environment {
    Environment {
      method: Method::SioTcpInfo,
      elevated: false,
    }
  }
  fn read(&mut self, _pid: u32) -> Reading {
    Reading::default()
  }
  fn elevated_game_running(&mut self) -> bool {
    false
  }
  fn reset(&mut self) {}
  fn finish(&mut self) {}
}

#[cfg(windows)]
pub fn system(options: Options) -> impl TcpReader {
  crate::win::WindowsReader::new(options)
}

#[cfg(not(windows))]
pub fn system(_options: Options) -> impl TcpReader {
  Unsupported
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn access_denied_counts_as_elevated() {
    assert!(needs_more_rights(GameRights::Elevated, false));
    assert!(needs_more_rights(GameRights::AccessDenied, false));
    assert!(!needs_more_rights(GameRights::NotElevated, false));
    assert!(!needs_more_rights(GameRights::Unknown, false));
    assert!(!needs_more_rights(GameRights::Elevated, true));
  }
}

//! The game's TCP connections and the statistics read for each, whichever way they were read.
use std::net::SocketAddrV4;

/// `MIB_TCP_STATE_ESTAB` in the connection table.
pub const TABLE_ESTABLISHED: u32 = 5;
/// `TCPSTATE_ESTABLISHED` in `TCP_INFO_v0`.
pub const INFO_ESTABLISHED: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Connection {
  pub local: SocketAddrV4,
  pub remote: SocketAddrV4,
}

/// One row of the IPv4 connection table.
#[derive(Clone, Copy, Debug)]
pub struct Row {
  pub connection: Connection,
  pub pid: u32,
  pub state: u32,
}

/// The game's established connections to remote hosts. Only tests keep loopback connections.
pub fn connections(rows: &[Row], pid: u32, keep_loopback: bool) -> Vec<Connection> {
  let mut result: Vec<Connection> = rows
    .iter()
    .filter(|row| row.pid == pid && row.state == TABLE_ESTABLISHED)
    .map(|row| row.connection)
    .filter(|connection| {
      let remote = connection.remote.ip();
      !remote.is_unspecified() && (keep_loopback || !remote.is_loopback())
    })
    .collect();
  result.sort();
  result.dedup();
  result
}

/// What both ways of reading give for one connection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
  /// Round trip in milliseconds, or `None` when the system has no valid sample.
  pub rtt_ms: Option<f64>,
  pub bytes_out: u64,
  pub bytes_retrans: u64,
}

fn valid(raw: u32) -> bool {
  raw != 0 && raw != u32::MAX
}

impl Stats {
  /// From `SIO_TCP_INFO`. A socket that is not established gives nothing.
  pub fn from_tcp_info(
    state: i32,
    rtt_us: u32,
    bytes_out: u64,
    bytes_retrans: u32,
  ) -> Option<Self> {
    (state == INFO_ESTABLISHED).then(|| Self {
      // Checked before conversion: `u32::MAX` microseconds would otherwise pass as a long round trip.
      rtt_ms: valid(rtt_us).then_some(rtt_us as f64 / 1000.0),
      bytes_out,
      bytes_retrans: bytes_retrans as u64,
    })
  }

  /// From `GetPerTcpConnectionEStats`.
  pub fn from_estats(sample_rtt_ms: u32, data_bytes_out: u64, bytes_retrans: u32) -> Self {
    Self {
      rtt_ms: valid(sample_rtt_ms).then_some(sample_rtt_ms as f64),
      bytes_out: data_bytes_out,
      bytes_retrans: bytes_retrans as u64,
    }
  }
}

/// The largest valid round trip and the connection it came from.
pub fn slowest(stats: &[(Connection, Stats)]) -> Option<(f64, Connection)> {
  stats
    .iter()
    .filter_map(|(connection, stats)| Some((stats.rtt_ms?, *connection)))
    .reduce(|best, next| if next.0 > best.0 { next } else { best })
}

#[cfg(test)]
pub mod tests {
  use super::*;

  pub fn endpoint(text: &str) -> SocketAddrV4 {
    text.parse().unwrap()
  }

  pub fn connection(local: &str, remote: &str) -> Connection {
    Connection {
      local: endpoint(local),
      remote: endpoint(remote),
    }
  }

  #[test]
  fn keeps_established_remote_connections_of_the_game() {
    let row = |local: &str, remote: &str, pid, state| Row {
      connection: connection(local, remote),
      pid,
      state,
    };
    let rows = [
      row("10.0.0.2:5000", "1.2.3.4:55006", 7, TABLE_ESTABLISHED),
      row("10.0.0.2:5001", "1.2.3.4:55007", 8, TABLE_ESTABLISHED),
      row("10.0.0.2:5002", "1.2.3.4:55008", 7, 2),
      row("127.0.0.1:5003", "127.0.0.1:5004", 7, TABLE_ESTABLISHED),
      row("0.0.0.0:5005", "0.0.0.0:0", 7, TABLE_ESTABLISHED),
    ];
    assert_eq!(
      connections(&rows, 7, false),
      [connection("10.0.0.2:5000", "1.2.3.4:55006")]
    );
    assert_eq!(connections(&rows, 7, true).len(), 2);
  }

  #[test]
  fn invalid_round_trips_are_dropped_before_conversion() {
    assert_eq!(
      Stats::from_tcp_info(INFO_ESTABLISHED, 0, 1, 0)
        .unwrap()
        .rtt_ms,
      None
    );
    assert_eq!(
      Stats::from_tcp_info(INFO_ESTABLISHED, u32::MAX, 1, 0)
        .unwrap()
        .rtt_ms,
      None
    );
    assert_eq!(
      Stats::from_tcp_info(INFO_ESTABLISHED, 45_600, 1, 0)
        .unwrap()
        .rtt_ms,
      Some(45.6)
    );
    assert_eq!(Stats::from_tcp_info(1, 45_600, 1, 0), None);
    assert_eq!(Stats::from_estats(u32::MAX, 1, 0).rtt_ms, None);
    assert_eq!(Stats::from_estats(0, 1, 0).rtt_ms, None);
    // Both readers give the same structure for the same connection.
    assert_eq!(
      Stats::from_estats(46, 1000, 10),
      Stats::from_tcp_info(INFO_ESTABLISHED, 46_000, 1000, 10).unwrap()
    );
  }

  #[test]
  fn picks_the_slowest_valid_connection() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let b = connection("10.0.0.2:2", "1.2.3.4:2");
    let c = connection("10.0.0.2:3", "1.2.3.4:3");
    let stats = [
      (a, Stats::from_estats(30, 0, 0)),
      (b, Stats::from_estats(50, 0, 0)),
      (c, Stats::from_estats(0, 0, 0)),
    ];
    assert_eq!(slowest(&stats), Some((50.0, b)));
    assert_eq!(slowest(&stats[2..]), None);
    assert_eq!(slowest(&[]), None);
  }
}

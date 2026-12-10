//! `GetPerTcpConnectionEStats`, for systems without `SIO_TCP_INFO`. Turning on collection needs administrator
//! rights; without them only connections another program turned on can be read.
use crate::tcp::{Connection, Stats};
use std::collections::HashSet;
use windows_sys::Win32::{
  Foundation::{ERROR_ACCESS_DENIED, NO_ERROR},
  NetworkManagement::IpHelper::{
    GetPerTcpConnectionEStats, MIB_TCP_STATE_ESTAB, MIB_TCPROW_LH, MIB_TCPROW_LH_0,
    SetPerTcpConnectionEStats, TCP_ESTATS_DATA_ROD_v0, TCP_ESTATS_DATA_RW_v0,
    TCP_ESTATS_PATH_ROD_v0, TCP_ESTATS_PATH_RW_v0, TCP_ESTATS_TYPE, TcpConnectionEstatsData,
    TcpConnectionEstatsPath,
  },
};

fn row(connection: &Connection) -> MIB_TCPROW_LH {
  let address = |endpoint: std::net::SocketAddrV4| u32::from_ne_bytes(endpoint.ip().octets());
  let port = |endpoint: std::net::SocketAddrV4| endpoint.port().to_be() as u32;
  MIB_TCPROW_LH {
    Anonymous: MIB_TCPROW_LH_0 {
      State: MIB_TCP_STATE_ESTAB,
    },
    dwLocalAddr: address(connection.local),
    dwLocalPort: port(connection.local),
    dwRemoteAddr: address(connection.remote),
    dwRemotePort: port(connection.remote),
  }
}

enum Read<T> {
  Value(T),
  Denied,
  Failed,
}

/// Reads one kind of statistics, turning collection on first when it is off.
fn read<Rw: Default, Rod: Default>(
  row: &MIB_TCPROW_LH,
  kind: TCP_ESTATS_TYPE,
  enabled: impl Fn(&Rw) -> bool,
  enable: Rw,
  may_enable: bool,
) -> Read<Rod> {
  let mut rw = Rw::default();
  let mut rod = Rod::default();
  let get = |rw: &mut Rw, rod: &mut Rod| unsafe {
    GetPerTcpConnectionEStats(
      row,
      kind,
      (rw as *mut Rw).cast(),
      0,
      size_of::<Rw>() as u32,
      std::ptr::null_mut(),
      0,
      0,
      (rod as *mut Rod).cast(),
      0,
      size_of::<Rod>() as u32,
    )
  };
  if get(&mut rw, &mut rod) != NO_ERROR {
    return Read::Failed;
  }
  if !enabled(&rw) {
    if !may_enable {
      return Read::Denied;
    }
    let status = unsafe {
      SetPerTcpConnectionEStats(
        row,
        kind,
        (&enable as *const Rw).cast(),
        0,
        size_of::<Rw>() as u32,
        0,
      )
    };
    if status == ERROR_ACCESS_DENIED {
      return Read::Denied;
    }
    if status != NO_ERROR || get(&mut rw, &mut rod) != NO_ERROR {
      return Read::Failed;
    }
  }
  Read::Value(rod)
}

#[derive(Default)]
pub struct EStats {
  /// Connections whose collection this process may not turn on; not tried again.
  denied: HashSet<Connection>,
}

impl EStats {
  pub fn clear(&mut self) {
    self.denied.clear();
  }

  /// Returns the statistics read and whether turning on collection was refused.
  pub fn read(&mut self, connections: &[Connection]) -> (Vec<(Connection, Stats)>, bool) {
    self
      .denied
      .retain(|connection| connections.contains(connection));
    let mut denied = false;
    let mut result = Vec::new();
    for connection in connections {
      let row = row(connection);
      let may_enable = !self.denied.contains(connection);
      let path = read::<TCP_ESTATS_PATH_RW_v0, TCP_ESTATS_PATH_ROD_v0>(
        &row,
        TcpConnectionEstatsPath,
        |rw| rw.EnableCollection,
        TCP_ESTATS_PATH_RW_v0 {
          EnableCollection: true,
        },
        may_enable,
      );
      let data = read::<TCP_ESTATS_DATA_RW_v0, TCP_ESTATS_DATA_ROD_v0>(
        &row,
        TcpConnectionEstatsData,
        |rw| rw.EnableCollection,
        TCP_ESTATS_DATA_RW_v0 {
          EnableCollection: true,
        },
        may_enable,
      );
      match (path, data) {
        (Read::Value(path), Read::Value(data)) => {
          result.push((
            *connection,
            Stats::from_estats(path.SampleRtt, data.DataBytesOut, path.BytesRetrans),
          ));
        }
        (Read::Denied, _) | (_, Read::Denied) => {
          denied = true;
          self.denied.insert(*connection);
        }
        _ => {}
      }
    }
    (result, denied)
  }
}

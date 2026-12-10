//! Which of the game's handles are its TCP sockets.
//!
//! Each refresh lists the game's `File` handles and asks the query thread about some of them. The cache can only be
//! keyed by handle value: without administrator rights the handle list does not carry kernel object addresses, so
//! the same value may name a different object from one refresh to the next. The rules below keep the number of
//! handles asked about small while still noticing such reuse.
use crate::tcp::{Connection, Stats};
use std::{
  collections::{HashMap, HashSet},
  net::SocketAddrV4,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
  Unconfirmed,
  Socket,
  NotSocket,
  /// A query did not finish in time, most likely a pipe another thread is blocked on. Never asked about again while
  /// the value stays in the game's handle list.
  Stuck,
}

/// The answer for one handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
  Socket {
    local: Option<SocketAddrV4>,
    remote: Option<SocketAddrV4>,
    /// `None` when the socket is not an established connection.
    stats: Option<Stats>,
  },
  NotSocket,
  /// The handle could not be duplicated, for example because the game closed it meanwhile.
  Failed,
  Stuck,
}

/// Asks about handles; on Windows it duplicates each one and queries it on a separate thread.
pub trait HandleQuery {
  fn query(&mut self, handles: &[u64]) -> Vec<(u64, Outcome)>;
}

/// `WSAENOTSOCK`: the duplicated handle never became a Winsock socket in this process.
pub const WSAENOTSOCK: i32 = 10038;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
  CloseHandle,
  CloseSocket,
}

/// How to close a duplicated handle after `WSAIoctl`. Winsock records any socket it is given, even when the ioctl
/// fails, and keeps a stale record for the handle value unless `closesocket` removes it.
pub fn close_after_ioctl(error: Option<i32>) -> Close {
  match error {
    Some(WSAENOTSOCK) => Close::CloseHandle,
    _ => Close::CloseSocket,
  }
}

/// Whether `closesocket` failed in a way that leaves the handle for `CloseHandle`.
pub fn needs_close_handle(closesocket_error: Option<i32>) -> bool {
  closesocket_error == Some(WSAENOTSOCK)
}

pub struct Cache {
  states: HashMap<u64, State>,
  /// Connections known at the last full probe; a connection that is new since then may trigger one more.
  probed: HashSet<Connection>,
  /// The session just became live: probe every handle once.
  fresh: bool,
}

impl Default for Cache {
  fn default() -> Self {
    Self {
      states: HashMap::new(),
      probed: HashSet::new(),
      fresh: true,
    }
  }
}

impl Cache {
  pub fn clear(&mut self) {
    *self = Self::default();
  }

  pub fn state(&self, handle: u64) -> Option<State> {
    self.states.get(&handle).copied()
  }

  fn apply(
    &mut self,
    results: Vec<(u64, Outcome)>,
    found: &mut HashMap<Connection, Stats>,
    asked: &mut HashSet<u64>,
  ) {
    for (handle, outcome) in results {
      asked.insert(handle);
      let previous = self.states.get(&handle).copied();
      let next = match outcome {
        Outcome::Socket {
          local,
          remote,
          stats,
        } => {
          if let (Some(local), Some(remote), Some(stats)) = (local, remote, stats) {
            found.insert(Connection { local, remote }, stats);
          }
          State::Socket
        }
        Outcome::Stuck => State::Stuck,
        // A socket that no longer answers may be a reused value; it goes back to being probed.
        Outcome::NotSocket | Outcome::Failed if previous == Some(State::Socket) => {
          State::Unconfirmed
        }
        Outcome::NotSocket => State::NotSocket,
        Outcome::Failed => State::Unconfirmed,
      };
      self.states.insert(handle, next);
    }
  }

  fn with_state(&self, state: State, skip: &HashSet<u64>) -> Vec<u64> {
    let mut handles: Vec<u64> = self
      .states
      .iter()
      .filter(|(handle, current)| **current == state && !skip.contains(handle))
      .map(|(handle, _)| *handle)
      .collect();
    handles.sort_unstable();
    handles
  }

  /// Runs one refresh. `files` are the game's current `File` handles, `connections` its established connections.
  /// Returns the statistics of each connection whose socket was found.
  pub fn refresh(
    &mut self,
    query: &mut dyn HandleQuery,
    files: &[u64],
    connections: &[Connection],
  ) -> Vec<(Connection, Stats)> {
    let current: HashSet<u64> = files.iter().copied().collect();
    self.states.retain(|handle, _| current.contains(handle));
    let mut new_handles = Vec::new();
    for handle in files {
      if !self.states.contains_key(handle) {
        self.states.insert(*handle, State::Unconfirmed);
        new_handles.push(*handle);
      }
    }
    let none = HashSet::new();
    let mut batch = self.with_state(State::Socket, &none);
    if self.fresh {
      batch.extend(self.with_state(State::Unconfirmed, &none));
    } else {
      batch.extend(new_handles);
    }
    let mut found = HashMap::new();
    let mut asked = HashSet::new();
    let results = query.query(&batch);
    self.apply(results, &mut found, &mut asked);

    self
      .probed
      .retain(|connection| connections.contains(connection));
    if self.fresh {
      self.fresh = false;
      self.probed.extend(connections.iter().copied());
    } else {
      let unmatched: Vec<Connection> = connections
        .iter()
        .filter(|connection| !found.contains_key(connection) && !self.probed.contains(connection))
        .copied()
        .collect();
      if !unmatched.is_empty() {
        // A value recorded as "not a socket" may have been reused for the new connection's socket.
        for state in self.states.values_mut() {
          if *state == State::NotSocket {
            *state = State::Unconfirmed;
          }
        }
        let results = query.query(&self.with_state(State::Unconfirmed, &asked));
        self.apply(results, &mut found, &mut asked);
        self.probed.extend(unmatched);
      }
    }
    connections
      .iter()
      .filter_map(|connection| Some((*connection, *found.get(connection)?)))
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::tcp::tests::{connection, endpoint};

  /// Answers from a table that tests change between refreshes, and records what was asked.
  #[derive(Default)]
  struct Fake {
    answers: HashMap<u64, Outcome>,
    asked: Vec<Vec<u64>>,
  }

  impl HandleQuery for Fake {
    fn query(&mut self, handles: &[u64]) -> Vec<(u64, Outcome)> {
      self.asked.push(handles.to_vec());
      handles
        .iter()
        .map(|handle| {
          (
            *handle,
            self
              .answers
              .get(handle)
              .copied()
              .unwrap_or(Outcome::NotSocket),
          )
        })
        .collect()
    }
  }

  fn stats(rtt: u32) -> Stats {
    Stats::from_estats(rtt, 1000, 0)
  }

  fn socket(local: &str, remote: &str, rtt: u32) -> Outcome {
    Outcome::Socket {
      local: Some(endpoint(local)),
      remote: Some(endpoint(remote)),
      stats: Some(stats(rtt)),
    }
  }

  #[test]
  fn first_refresh_probes_everything_then_only_sockets() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut fake = Fake::default();
    fake
      .answers
      .insert(8, socket("10.0.0.2:1", "1.2.3.4:1", 40));
    let mut cache = Cache::default();
    assert_eq!(
      cache.refresh(&mut fake, &[4, 8, 12], &[a]),
      [(a, stats(40))]
    );
    assert_eq!(cache.state(4), Some(State::NotSocket));
    assert_eq!(cache.state(8), Some(State::Socket));
    assert_eq!(
      cache.refresh(&mut fake, &[4, 8, 12], &[a]),
      [(a, stats(40))]
    );
    assert_eq!(fake.asked, [vec![4, 8, 12], vec![8]]);
  }

  #[test]
  fn new_handles_are_probed_alone() {
    let mut fake = Fake::default();
    let mut cache = Cache::default();
    cache.refresh(&mut fake, &[4], &[]);
    cache.refresh(&mut fake, &[4, 16], &[]);
    assert_eq!(fake.asked, [vec![4], vec![16]]);
  }

  #[test]
  fn a_failing_socket_goes_back_to_unconfirmed() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut fake = Fake::default();
    fake
      .answers
      .insert(8, socket("10.0.0.2:1", "1.2.3.4:1", 40));
    let mut cache = Cache::default();
    cache.refresh(&mut fake, &[8], &[a]);
    // The value now names something else, and the connection is gone.
    fake.answers.insert(8, Outcome::NotSocket);
    assert!(cache.refresh(&mut fake, &[8], &[]).is_empty());
    assert_eq!(cache.state(8), Some(State::Unconfirmed));
    fake.answers.insert(8, Outcome::Failed);
    cache.refresh(&mut fake, &[8, 9], &[]);
    assert_eq!(cache.state(8), Some(State::Unconfirmed));
  }

  #[test]
  fn reused_socket_value_that_blocks_becomes_stuck_until_it_disappears() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut fake = Fake::default();
    fake
      .answers
      .insert(8, socket("10.0.0.2:1", "1.2.3.4:1", 40));
    let mut cache = Cache::default();
    cache.refresh(&mut fake, &[8], &[a]);
    fake.answers.insert(8, Outcome::Stuck);
    cache.refresh(&mut fake, &[8], &[]);
    assert_eq!(cache.state(8), Some(State::Stuck));
    cache.refresh(&mut fake, &[8], &[]);
    // Gone from the game, then back as a new value: probed again.
    cache.refresh(&mut fake, &[], &[]);
    assert_eq!(cache.state(8), None);
    fake.answers.insert(8, Outcome::NotSocket);
    cache.refresh(&mut fake, &[8], &[]);
    assert_eq!(fake.asked, [vec![8], vec![8], vec![], vec![], vec![8]]);
  }

  #[test]
  fn a_new_unmatched_connection_triggers_one_full_probe() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let b = connection("10.0.0.2:2", "1.2.3.4:2");
    let mut fake = Fake::default();
    fake
      .answers
      .insert(8, socket("10.0.0.2:1", "1.2.3.4:1", 40));
    let mut cache = Cache::default();
    cache.refresh(&mut fake, &[4, 8, 12], &[a]);
    // Handle 4 was a file and now holds the socket of the new connection b.
    fake
      .answers
      .insert(4, socket("10.0.0.2:2", "1.2.3.4:2", 60));
    assert_eq!(
      cache.refresh(&mut fake, &[4, 8, 12], &[a, b]),
      [(a, stats(40)), (b, stats(60))]
    );
    assert_eq!(cache.state(4), Some(State::Socket));
    assert_eq!(fake.asked, [vec![4, 8, 12], vec![8], vec![4, 12]]);
  }

  #[test]
  fn an_unmatchable_connection_triggers_only_once() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let b = connection("10.0.0.2:2", "1.2.3.4:2");
    let mut fake = Fake::default();
    fake
      .answers
      .insert(8, socket("10.0.0.2:1", "1.2.3.4:1", 40));
    let mut cache = Cache::default();
    cache.refresh(&mut fake, &[4, 8], &[a]);
    cache.refresh(&mut fake, &[4, 8], &[a, b]);
    cache.refresh(&mut fake, &[4, 8], &[a, b]);
    assert_eq!(fake.asked, [vec![4, 8], vec![8], vec![4], vec![8]]);
  }

  #[test]
  fn clear_starts_with_a_full_probe() {
    let mut fake = Fake::default();
    let mut cache = Cache::default();
    cache.refresh(&mut fake, &[4], &[]);
    cache.clear();
    cache.refresh(&mut fake, &[4], &[]);
    assert_eq!(fake.asked, [vec![4], vec![4]]);
  }

  #[test]
  fn sockets_without_an_established_ipv4_connection_are_not_used() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut fake = Fake::default();
    fake.answers.insert(
      8,
      Outcome::Socket {
        local: None,
        remote: None,
        stats: Some(stats(40)),
      },
    );
    let mut cache = Cache::default();
    assert!(cache.refresh(&mut fake, &[8], &[a]).is_empty());
    assert_eq!(cache.state(8), Some(State::Socket));
  }

  #[test]
  fn close_method_follows_the_ioctl_error() {
    assert_eq!(close_after_ioctl(Some(WSAENOTSOCK)), Close::CloseHandle);
    assert_eq!(close_after_ioctl(None), Close::CloseSocket);
    // WSAEOPNOTSUPP from a UDP or listening socket: Winsock already recorded it.
    assert_eq!(close_after_ioctl(Some(10045)), Close::CloseSocket);
    assert_eq!(close_after_ioctl(Some(10022)), Close::CloseSocket);
    assert!(needs_close_handle(Some(WSAENOTSOCK)));
    assert!(!needs_close_handle(None));
  }
}

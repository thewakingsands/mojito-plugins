//! Loss rate: the share of sent bytes that had to be sent again, as ACT.FFXIVPing computes it.
use crate::tcp::{Connection, Stats};
use std::collections::{HashMap, VecDeque};

pub const WINDOW_MS: f64 = 20_000.0;
pub const MAX_RECORDS: usize = 5;

#[derive(Clone, Copy)]
struct Record {
  at: f64,
  bytes_out: u64,
  bytes_retrans: u64,
}

#[derive(Default)]
pub struct Loss {
  records: HashMap<Connection, VecDeque<Record>>,
}

impl Loss {
  pub fn clear(&mut self) {
    self.records.clear();
  }

  /// Records this refresh and returns the loss rate in percent. `None` when no connection could be read; `0.0` when
  /// one could but there is nothing to compare yet.
  pub fn update(
    &mut self,
    now: f64,
    connections: &[Connection],
    stats: &[(Connection, Stats)],
  ) -> Option<f64> {
    self
      .records
      .retain(|connection, _| connections.contains(connection));
    if stats.is_empty() {
      return None;
    }
    let mut worst: f64 = 0.0;
    for (connection, stats) in stats {
      let records = self.records.entry(*connection).or_default();
      records.retain(|record| now - record.at <= WINDOW_MS);
      if records.len() == MAX_RECORDS {
        records.pop_front();
      }
      let current = Record {
        at: now,
        bytes_out: stats.bytes_out,
        bytes_retrans: stats.bytes_retrans,
      };
      for earlier in records.iter() {
        // Nothing sent, or a counter that went backwards, says nothing about loss.
        if current.bytes_out <= earlier.bytes_out || current.bytes_retrans < earlier.bytes_retrans {
          continue;
        }
        let sent = (current.bytes_out - earlier.bytes_out) as f64;
        let resent = (current.bytes_retrans - earlier.bytes_retrans) as f64;
        worst = worst.max((resent * 100.0 / sent).clamp(0.0, 100.0));
      }
      records.push_back(current);
    }
    Some(worst)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::tcp::tests::connection;

  fn stats(bytes_out: u64, bytes_retrans: u64) -> Stats {
    Stats {
      rtt_ms: None,
      bytes_out,
      bytes_retrans,
    }
  }

  #[test]
  fn first_reading_is_zero_and_no_reading_is_unavailable() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut loss = Loss::default();
    assert_eq!(loss.update(0.0, &[a], &[]), None);
    assert_eq!(loss.update(0.0, &[a], &[(a, stats(1000, 0))]), Some(0.0));
    assert_eq!(
      loss.update(1000.0, &[a], &[(a, stats(2000, 15))]),
      Some(1.5)
    );
  }

  #[test]
  fn idle_and_wrapped_counters_are_skipped() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut loss = Loss::default();
    loss.update(0.0, &[a], &[(a, stats(1000, 10))]);
    assert_eq!(
      loss.update(1000.0, &[a], &[(a, stats(1000, 10))]),
      Some(0.0)
    );
    assert_eq!(loss.update(2000.0, &[a], &[(a, stats(500, 0))]), Some(0.0));
  }

  #[test]
  fn takes_the_worst_pair_and_clamps() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let b = connection("10.0.0.2:2", "1.2.3.4:2");
    let mut loss = Loss::default();
    loss.update(0.0, &[a, b], &[(a, stats(1000, 0)), (b, stats(1000, 0))]);
    // Retransmissions larger than what was sent count as 100%.
    assert_eq!(
      loss.update(
        1000.0,
        &[a, b],
        &[(a, stats(1100, 500)), (b, stats(2000, 10))]
      ),
      Some(100.0)
    );
  }

  #[test]
  fn old_and_vanished_records_are_dropped() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut loss = Loss::default();
    loss.update(0.0, &[a], &[(a, stats(1000, 0))]);
    loss.update(1000.0, &[a], &[(a, stats(2000, 100))]);
    // Twenty seconds after the second record both earlier ones have left the window.
    assert_eq!(
      loss.update(21_001.0, &[a], &[(a, stats(3000, 100))]),
      Some(0.0)
    );
    loss.update(22_000.0, &[], &[]);
    assert_eq!(
      loss.update(23_000.0, &[a], &[(a, stats(9000, 9000))]),
      Some(0.0)
    );
  }

  #[test]
  fn keeps_at_most_five_records() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let mut loss = Loss::default();
    // A burst of retransmissions in the first second falls out after five more records.
    loss.update(0.0, &[a], &[(a, stats(0, 0))]);
    loss.update(1.0, &[a], &[(a, stats(100, 50))]);
    for step in 2..=6 {
      loss.update(step as f64, &[a], &[(a, stats(100 * step, 50))]);
    }
    assert_eq!(loss.update(7.0, &[a], &[(a, stats(700, 50))]), Some(0.0));
  }
}

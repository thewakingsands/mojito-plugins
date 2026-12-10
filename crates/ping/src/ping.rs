//! Round trips measured from the game's own Ping packets.
//!
//! The client sends a `Ping` whose first `u32` is its clock; the server answers with an `Init` carrying the same
//! value. The time between the two packets' `meta.observedAt` is one round trip. All times here are the packets'
//! `observedAt`, so nothing reads a clock.
use std::collections::{HashMap, VecDeque};

/// A Ping that waits longer than this for its answer is dropped.
pub const PAIR_TIMEOUT_MS: f64 = 10_000.0;
/// The latency shown is the smallest round trip in this window.
pub const WINDOW_MS: f64 = 5_000.0;
/// Round trips older than this are not shown.
pub const VALID_MS: f64 = 60_000.0;
/// Pairs of opcodes that must match this many times before they are trusted.
pub const PROBE_MATCHES: u32 = 3;
const DATA_LEN: usize = 32;
const MAX_WAITING: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
  Send,
  Recv,
}

/// The fields of a packet's `meta` that pairing needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
  pub session_id: String,
  pub character_generation: f64,
  pub clock_generation: f64,
  pub observed_at: f64,
}

impl Meta {
  fn same_source(&self, other: &Meta) -> bool {
    self.session_id == other.session_id
      && self.character_generation == other.character_generation
      && self.clock_generation == other.clock_generation
  }
}

#[derive(Clone, Debug)]
pub struct Packet<'a> {
  pub direction: Direction,
  pub opcode: u32,
  pub kind: Option<&'a str>,
  pub data: &'a [u8],
  pub meta: Meta,
}

/// How Ping packets are told apart from the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
  /// The parser names them `Ping` (sent) and `Init` (received).
  Typed,
  /// No names: look for 32-byte packets whose first `u32` comes back, as ACT.FFXIVPing does.
  Probe,
  /// Opcodes found by probing; each opcode only counts in its own direction.
  Opcodes { send: u32, recv: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
  Paired {
    rtt: f64,
    client_time: u32,
    /// The `u32` at offset 4 of the sent Ping. Its meaning is unconfirmed, so it is only logged.
    round_trip_time: Option<u32>,
  },
  /// Probing settled on these opcodes.
  Decided { send: u32, recv: u32 },
}

struct Waiting {
  client_time: u32,
  round_trip_time: Option<u32>,
  opcode: u32,
  meta: Meta,
}

#[derive(Default)]
pub struct Tracker {
  waiting: VecDeque<Waiting>,
  /// `(observedAt of the answer, round trip)`, oldest first.
  samples: VecDeque<(f64, f64)>,
  matches: HashMap<(u32, u32), u32>,
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
  Some(u32::from_le_bytes(
    data.get(offset..offset + 4)?.try_into().ok()?,
  ))
}

impl Tracker {
  /// Forgets everything, for a new session or character.
  pub fn clear(&mut self) {
    *self = Self::default();
  }

  /// Forgets Pings still waiting for an answer, after a gap in the packets.
  pub fn clear_waiting(&mut self) {
    self.waiting.clear();
  }

  pub fn has_paired(&self) -> bool {
    !self.samples.is_empty()
  }

  pub fn feed(&mut self, mode: Mode, packet: &Packet) -> Option<Event> {
    let now = packet.meta.observed_at;
    self
      .waiting
      .retain(|waiting| now - waiting.meta.observed_at <= PAIR_TIMEOUT_MS);
    let (sent, answered) = match (mode, packet.direction) {
      (Mode::Typed, Direction::Send) => {
        (packet.kind == Some("Ping") && packet.data.len() >= 4, false)
      }
      (Mode::Typed, Direction::Recv) => {
        (false, packet.kind == Some("Init") && packet.data.len() >= 4)
      }
      (Mode::Probe, direction) => {
        let candidate = packet.data.len() == DATA_LEN;
        (
          candidate && direction == Direction::Send,
          candidate && direction == Direction::Recv,
        )
      }
      (Mode::Opcodes { send, .. }, Direction::Send) => (
        packet.opcode == send && packet.data.len() == DATA_LEN,
        false,
      ),
      (Mode::Opcodes { recv, .. }, Direction::Recv) => (
        false,
        packet.opcode == recv && packet.data.len() == DATA_LEN,
      ),
    };
    let client_time = u32_at(packet.data, 0)?;
    if sent {
      if mode == Mode::Probe && client_time == 0 {
        return None;
      }
      if self.waiting.len() == MAX_WAITING {
        self.waiting.pop_front();
      }
      self.waiting.push_back(Waiting {
        client_time,
        round_trip_time: u32_at(packet.data, 4),
        opcode: packet.opcode,
        meta: packet.meta.clone(),
      });
      return None;
    }
    if !answered {
      return None;
    }
    let index = self
      .waiting
      .iter()
      .position(|waiting| waiting.client_time == client_time)?;
    // While probing, the queue holds every 32-byte packet the client sends, and a match may be another packet
    // that happens to share the value, so only the matched candidate goes. Ping answers arrive in order, so once the
    // opcodes are known an answer also drops the older Pings it overtook.
    let ping = if mode == Mode::Probe {
      self.waiting.remove(index).unwrap()
    } else {
      self.waiting.drain(..=index).next_back().unwrap()
    };
    let rtt = now - ping.meta.observed_at;
    if !ping.meta.same_source(&packet.meta) || rtt < 0.0 {
      return None;
    }
    if mode == Mode::Probe {
      let count = self
        .matches
        .entry((ping.opcode, packet.opcode))
        .or_default();
      *count += 1;
      if *count < PROBE_MATCHES {
        return None;
      }
      // Other opcodes' candidates are not Pings and must not pair under the decided opcodes.
      self.waiting.clear();
      self.matches.clear();
      return Some(Event::Decided {
        send: ping.opcode,
        recv: packet.opcode,
      });
    }
    self.samples.push_back((now, rtt));
    while self
      .samples
      .front()
      .is_some_and(|(at, _)| now - at > VALID_MS)
    {
      self.samples.pop_front();
    }
    Some(Event::Paired {
      rtt,
      client_time,
      round_trip_time: ping.round_trip_time,
    })
  }

  /// The smallest round trip in the five seconds up to the latest one, or `None` when the latest is older than a
  /// minute at `now` (in the packets' `observedAt` time).
  pub fn latency(&self, now: f64) -> Option<f64> {
    let &(latest, _) = self.samples.back()?;
    if now - latest > VALID_MS {
      return None;
    }
    self
      .samples
      .iter()
      .filter(|(at, _)| latest - at <= WINDOW_MS)
      .map(|&(_, rtt)| rtt)
      .reduce(f64::min)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn meta(at: f64) -> Meta {
    Meta {
      session_id: "s".into(),
      character_generation: 1.0,
      clock_generation: 1.0,
      observed_at: at,
    }
  }

  fn data(client_time: u32, extra: u32) -> Vec<u8> {
    let mut bytes = vec![0; 32];
    bytes[..4].copy_from_slice(&client_time.to_le_bytes());
    bytes[4..8].copy_from_slice(&extra.to_le_bytes());
    bytes
  }

  fn packet<'a>(
    direction: Direction,
    opcode: u32,
    kind: Option<&'a str>,
    data: &'a [u8],
    at: f64,
  ) -> Packet<'a> {
    Packet {
      direction,
      opcode,
      kind,
      data,
      meta: meta(at),
    }
  }

  fn ping(tracker: &mut Tracker, mode: Mode, client_time: u32, at: f64) -> Option<Event> {
    let bytes = data(client_time, 42);
    tracker.feed(
      mode,
      &packet(Direction::Send, 0x89, Some("Ping"), &bytes, at),
    )
  }

  fn init(tracker: &mut Tracker, mode: Mode, client_time: u32, at: f64) -> Option<Event> {
    let bytes = data(client_time, 0);
    tracker.feed(
      mode,
      &packet(Direction::Recv, 0x1f, Some("Init"), &bytes, at),
    )
  }

  fn rtt(event: Option<Event>) -> Option<f64> {
    match event {
      Some(Event::Paired { rtt, .. }) => Some(rtt),
      _ => None,
    }
  }

  #[test]
  fn pairs_by_client_time() {
    let mut tracker = Tracker::default();
    assert_eq!(ping(&mut tracker, Mode::Typed, 7, 1000.0), None);
    assert_eq!(
      init(&mut tracker, Mode::Typed, 7, 1045.0),
      Some(Event::Paired {
        rtt: 45.0,
        client_time: 7,
        round_trip_time: Some(42),
      })
    );
    assert_eq!(tracker.latency(1045.0), Some(45.0));
  }

  #[test]
  fn out_of_order_and_duplicate_answers() {
    let mut tracker = Tracker::default();
    ping(&mut tracker, Mode::Typed, 1, 1000.0);
    ping(&mut tracker, Mode::Typed, 2, 1100.0);
    ping(&mut tracker, Mode::Typed, 3, 1200.0);
    // The answer to 2 drops the older 1, which can no longer pair.
    assert_eq!(rtt(init(&mut tracker, Mode::Typed, 2, 1150.0)), Some(50.0));
    assert_eq!(init(&mut tracker, Mode::Typed, 1, 1160.0), None);
    assert_eq!(init(&mut tracker, Mode::Typed, 2, 1170.0), None);
    assert_eq!(rtt(init(&mut tracker, Mode::Typed, 3, 1230.0)), Some(30.0));
  }

  #[test]
  fn drops_expired_and_mismatched_pings() {
    let mut tracker = Tracker::default();
    ping(&mut tracker, Mode::Typed, 1, 1000.0);
    assert_eq!(
      init(&mut tracker, Mode::Typed, 1, 1000.0 + PAIR_TIMEOUT_MS + 1.0),
      None
    );
    let bytes = data(5, 0);
    let mut sent = packet(Direction::Send, 0x89, Some("Ping"), &bytes, 2000.0);
    sent.meta.clock_generation = 2.0;
    tracker.feed(Mode::Typed, &sent);
    assert_eq!(init(&mut tracker, Mode::Typed, 5, 2050.0), None);
    assert!(!tracker.has_paired());
  }

  #[test]
  fn gap_clears_waiting_pings() {
    let mut tracker = Tracker::default();
    ping(&mut tracker, Mode::Typed, 1, 1000.0);
    tracker.clear_waiting();
    assert_eq!(init(&mut tracker, Mode::Typed, 1, 1050.0), None);
  }

  #[test]
  fn latency_is_the_five_second_minimum_and_expires() {
    let mut tracker = Tracker::default();
    for (index, (rtt, at)) in [
      (20.0, 1000.0),
      (80.0, 7000.0),
      (60.0, 9000.0),
      (70.0, 11000.0),
    ]
    .into_iter()
    .enumerate()
    {
      ping(&mut tracker, Mode::Typed, index as u32 + 1, at - rtt);
      init(&mut tracker, Mode::Typed, index as u32 + 1, at);
    }
    // 20 ms is ten seconds before the latest round trip and falls outside the window.
    assert_eq!(tracker.latency(11000.0), Some(60.0));
    assert_eq!(tracker.latency(11000.0 + VALID_MS), Some(60.0));
    assert_eq!(tracker.latency(11001.0 + VALID_MS), None);
  }

  #[test]
  fn typed_mode_ignores_other_types() {
    let mut tracker = Tracker::default();
    let bytes = data(9, 0);
    tracker.feed(
      Mode::Typed,
      &packet(Direction::Send, 0x89, Some("Other"), &bytes, 1000.0),
    );
    assert_eq!(init(&mut tracker, Mode::Typed, 9, 1020.0), None);
    // An answer without a sent Ping, as when only one direction has a type, never pairs.
    assert!(!tracker.has_paired());
  }

  #[test]
  fn probing_settles_on_three_matches() {
    let mut tracker = Tracker::default();
    let mut decided = None;
    for round in 0..3u32 {
      let at = 1000.0 + round as f64 * 3000.0;
      let sent = data(100 + round, 0);
      let noise = data(55, 0);
      let short = data(100 + round, 0);
      tracker.feed(Mode::Probe, &packet(Direction::Send, 0x10, None, &sent, at));
      // Unrelated traffic: another 32-byte packet, a short packet with the same value and a zero value.
      tracker.feed(
        Mode::Probe,
        &packet(Direction::Send, 0x11, None, &noise, at + 1.0),
      );
      tracker.feed(
        Mode::Probe,
        &packet(Direction::Recv, 0x12, None, &short[..16], at + 2.0),
      );
      tracker.feed(
        Mode::Probe,
        &packet(Direction::Send, 0x13, None, &data(0, 0), at + 3.0),
      );
      decided = tracker.feed(
        Mode::Probe,
        &packet(Direction::Recv, 0x20, None, &sent, at + 40.0),
      );
      if round < 2 {
        assert_eq!(decided, None);
      }
    }
    assert_eq!(
      decided,
      Some(Event::Decided {
        send: 0x10,
        recv: 0x20
      })
    );
    assert!(!tracker.has_paired());
  }

  #[test]
  fn probing_keeps_pings_queued_before_a_matching_stranger() {
    let mut tracker = Tracker::default();
    let mut decided = None;
    for round in 0..3u32 {
      let at = 1000.0 + round as f64 * 3000.0;
      let sent = data(100 + round, 0);
      tracker.feed(Mode::Probe, &packet(Direction::Send, 0x10, None, &sent, at));
      if round == 0 {
        // Another 32-byte packet, sent after the Ping, whose value a 32-byte server packet happens to repeat.
        let stranger = data(900, 0);
        tracker.feed(
          Mode::Probe,
          &packet(Direction::Send, 0x11, None, &stranger, at + 1.0),
        );
        tracker.feed(
          Mode::Probe,
          &packet(Direction::Recv, 0x30, None, &stranger, at + 2.0),
        );
      }
      decided = tracker.feed(
        Mode::Probe,
        &packet(Direction::Recv, 0x20, None, &sent, at + 40.0),
      );
    }
    assert_eq!(
      decided,
      Some(Event::Decided {
        send: 0x10,
        recv: 0x20
      })
    );
  }

  #[test]
  fn deciding_drops_probe_leftovers() {
    let mut tracker = Tracker::default();
    for round in 0..3u32 {
      let at = 1000.0 + round as f64 * 3000.0;
      let sent = data(100 + round, 0);
      tracker.feed(Mode::Probe, &packet(Direction::Send, 0x10, None, &sent, at));
      if round == 2 {
        // A candidate with the decided send opcode that is still waiting when probing ends.
        let leftover = data(500, 0);
        tracker.feed(
          Mode::Probe,
          &packet(Direction::Send, 0x10, None, &leftover, at + 1.0),
        );
      }
      tracker.feed(
        Mode::Probe,
        &packet(Direction::Recv, 0x20, None, &sent, at + 40.0),
      );
    }
    let mode = Mode::Opcodes {
      send: 0x10,
      recv: 0x20,
    };
    let leftover = data(500, 0);
    assert_eq!(
      tracker.feed(
        mode,
        &packet(Direction::Recv, 0x20, None, &leftover, 7100.0)
      ),
      None
    );
  }

  #[test]
  fn decided_opcodes_count_only_in_their_direction() {
    let mode = Mode::Opcodes {
      send: 0x10,
      recv: 0x20,
    };
    let mut tracker = Tracker::default();
    let bytes = data(3, 0);
    // The receive opcode sent by the client and the send opcode received are other packets.
    tracker.feed(mode, &packet(Direction::Send, 0x20, None, &bytes, 1000.0));
    assert_eq!(
      rtt(tracker.feed(mode, &packet(Direction::Recv, 0x10, None, &bytes, 1010.0))),
      None
    );
    tracker.feed(mode, &packet(Direction::Send, 0x10, None, &bytes, 1020.0));
    assert_eq!(
      rtt(tracker.feed(mode, &packet(Direction::Recv, 0x20, None, &bytes, 1055.0))),
      Some(35.0)
    );
  }
}

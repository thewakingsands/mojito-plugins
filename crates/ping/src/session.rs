//! The host's session snapshot and the `packets` subscription that follows it.
use crate::{
  ping::Mode,
  value::{as_f64, as_str, get, map, number, strings},
};
use plugin_protocol::Value;

/// After subscribing by type, wait this long for a first round trip before probing for opcodes.
pub const PROBE_AFTER_MS: f64 = 60_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
  Idle,
  Live,
  Replay,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
  pub state: State,
  pub session_id: Option<String>,
  pub character_generation: f64,
  pub pid: Option<u32>,
}

impl Default for Session {
  fn default() -> Self {
    Self {
      state: State::Idle,
      session_id: None,
      character_generation: 0.0,
      pid: None,
    }
  }
}

impl Session {
  pub fn from_value(value: &Value) -> Self {
    let state = match as_str(get(value, "state")) {
      Some("live") => State::Live,
      Some("replay") => State::Replay,
      _ => State::Idle,
    };
    let pid = get(value, "process")
      .and_then(|process| as_f64(get(process, "pid")))
      .filter(|pid| *pid > 0.0 && pid.fract() == 0.0 && *pid <= u32::MAX as f64)
      .map(|pid| pid as u32);
    Self {
      state,
      session_id: as_str(get(value, "sessionId")).map(str::to_owned),
      character_generation: as_f64(get(value, "characterGeneration")).unwrap_or(0.0),
      pid,
    }
  }

  /// Live with a game process: the only state in which anything is measured.
  pub fn is_live(&self) -> bool {
    self.state == State::Live && self.pid.is_some()
  }

  /// Ping state and TCP caches belong to one session and character.
  pub fn same_key(&self, other: &Session) -> bool {
    self.state == other.state
      && self.session_id == other.session_id
      && self.character_generation == other.character_generation
      && self.pid == other.pid
  }
}

/// The messages the subscription needs; the plugin sends them through its outbox.
pub trait Sender {
  fn subscribe(&mut self, topic: &str, params: Value) -> Option<u64>;
  /// Cancels a subscription whose `subscribed` has not arrived.
  fn cancel(&mut self, id: u64);
  fn unsubscribe(&mut self, subscription_id: &str);
}

pub fn packet_params(mode: Mode) -> Value {
  let base = [
    ("selector", Value::String("ipc".into())),
    ("channels", strings(&["zone"])),
    ("directions", strings(&["send", "recv"])),
  ];
  match mode {
    Mode::Typed => {
      let [a, b, c] = base;
      map([a, b, c, ("types", strings(&["Ping", "Init"]))])
    }
    Mode::Probe => map(base),
    Mode::Opcodes { send, recv } => {
      let [a, b, c] = base;
      map([
        a,
        b,
        c,
        (
          "opcodes",
          Value::Array(vec![number(send as f64), number(recv as f64)]),
        ),
      ])
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
enum Subscription {
  None,
  Pending(u64),
  Active(String),
}

/// The `packets` subscription. It exists while the session is live and Ping packets are in use, and moves from
/// subscribing by type to probing for opcodes when no round trip completes.
#[derive(Debug)]
pub struct Packets {
  subscription: Subscription,
  mode: Mode,
  typed_since: Option<f64>,
  /// The host refused or ended the subscription; wait for the session or settings to change.
  blocked: bool,
}

impl Default for Packets {
  fn default() -> Self {
    Self {
      subscription: Subscription::None,
      mode: Mode::Typed,
      typed_since: None,
      blocked: false,
    }
  }
}

impl Packets {
  pub fn mode(&self) -> Mode {
    self.mode
  }

  pub fn is_subscribed(&self) -> bool {
    self.subscription != Subscription::None
  }

  fn drop_subscription(&mut self, sender: &mut dyn Sender) {
    match std::mem::replace(&mut self.subscription, Subscription::None) {
      Subscription::None => {}
      Subscription::Pending(id) => sender.cancel(id),
      Subscription::Active(id) => sender.unsubscribe(&id),
    }
  }

  fn start(&mut self, sender: &mut dyn Sender, now: f64) {
    if self.mode == Mode::Typed && self.typed_since.is_none() {
      self.typed_since = Some(now);
    }
    if let Some(id) = sender.subscribe("packets", packet_params(self.mode)) {
      self.subscription = Subscription::Pending(id);
    }
  }

  /// Starts over from subscribing by type, for a new session or character.
  pub fn reset(&mut self, sender: &mut dyn Sender) {
    self.drop_subscription(sender);
    *self = Self::default();
  }

  /// Subscribes or unsubscribes to match whether packets are wanted now.
  pub fn update(&mut self, sender: &mut dyn Sender, wanted: bool, now: f64) {
    if !wanted {
      self.drop_subscription(sender);
      self.typed_since = None;
      self.blocked = false;
    } else if self.subscription == Subscription::None && !self.blocked {
      self.start(sender, now);
    }
  }

  /// Returns whether the subscription was the one requested; otherwise the caller unsubscribes it.
  pub fn subscribed(&mut self, id: u64, subscription_id: &str) -> bool {
    if self.subscription != Subscription::Pending(id) {
      return false;
    }
    self.subscription = Subscription::Active(subscription_id.into());
    true
  }

  /// The host answered the subscribe request with an error.
  pub fn refused(&mut self, id: u64) -> bool {
    if self.subscription != Subscription::Pending(id) {
      return false;
    }
    self.subscription = Subscription::None;
    self.blocked = true;
    true
  }

  /// The mode of the batch's subscription, or `None` for a subscription this plugin already left.
  pub fn batch_mode(&self, subscription_id: &str) -> Option<Mode> {
    matches!(&self.subscription, Subscription::Active(id) if id == subscription_id)
      .then_some(self.mode)
  }

  /// Handles `subscriptionClosed`. Returns whether it was this subscription.
  pub fn closed(
    &mut self,
    sender: &mut dyn Sender,
    subscription_id: &str,
    reason: &str,
    now: f64,
  ) -> bool {
    if !matches!(&self.subscription, Subscription::Active(id) if id == subscription_id) {
      return false;
    }
    self.subscription = Subscription::None;
    // The source broke or the plugin fell behind within the same session: subscribe again.
    if matches!(reason, "source_incomplete" | "overflow") {
      self.start(sender, now);
    } else {
      self.blocked = true;
    }
    true
  }

  /// Moves to probing when a minute of subscribing by type has not produced a round trip.
  pub fn tick(&mut self, sender: &mut dyn Sender, now: f64, paired: bool) -> bool {
    let waited = self
      .typed_since
      .is_some_and(|since| now - since >= PROBE_AFTER_MS);
    if self.mode != Mode::Typed || paired || !waited || !self.is_subscribed() {
      return false;
    }
    self.drop_subscription(sender);
    self.mode = Mode::Probe;
    self.start(sender, now);
    true
  }

  /// Probing settled on a pair of opcodes: subscribe to just those.
  pub fn decided(&mut self, sender: &mut dyn Sender, send: u32, recv: u32, now: f64) {
    if self.mode != Mode::Probe {
      return;
    }
    self.drop_subscription(sender);
    self.mode = Mode::Opcodes { send, recv };
    self.start(sender, now);
  }
}

#[cfg(test)]
pub mod tests {
  use super::*;
  use crate::value::text;

  #[derive(Default)]
  pub struct Recorder {
    pub next: u64,
    pub sent: Vec<String>,
  }

  impl Sender for Recorder {
    fn subscribe(&mut self, topic: &str, params: Value) -> Option<u64> {
      let id = self.next;
      self.next += 1;
      let kind = match (get(&params, "types"), get(&params, "opcodes")) {
        (Some(_), _) => "typed",
        (_, Some(_)) => "opcodes",
        _ => "probe",
      };
      self.sent.push(format!("subscribe {topic} {kind} #{id}"));
      Some(id)
    }
    fn cancel(&mut self, id: u64) {
      self.sent.push(format!("cancel #{id}"));
    }
    fn unsubscribe(&mut self, subscription_id: &str) {
      self.sent.push(format!("unsubscribe {subscription_id}"));
    }
  }

  fn take(recorder: &mut Recorder) -> Vec<String> {
    std::mem::take(&mut recorder.sent)
  }

  #[test]
  fn reads_the_session_snapshot() {
    let value = map([
      ("state", text("live")),
      ("sessionId", text("a")),
      ("characterGeneration", number(2.0)),
      (
        "process",
        map([("pid", number(1234.0)), ("name", text("ffxiv_dx11.exe"))]),
      ),
    ]);
    let session = Session::from_value(&value);
    assert_eq!(session.state, State::Live);
    assert_eq!(session.pid, Some(1234));
    assert!(session.is_live());
    let idle = Session::from_value(&map([("state", text("idle")), ("process", Value::Null)]));
    assert!(!idle.is_live());
    assert!(!idle.same_key(&session));
    let replay = Session::from_value(&map([("state", text("replay"))]));
    assert_eq!(replay.state, State::Replay);
    assert!(!replay.is_live());
  }

  #[test]
  fn follows_wanted_state() {
    let mut sender = Recorder::default();
    let mut packets = Packets::default();
    packets.update(&mut sender, true, 0.0);
    assert_eq!(take(&mut sender), ["subscribe packets typed #0"]);
    packets.update(&mut sender, true, 1.0);
    assert!(take(&mut sender).is_empty());
    // Turned off before the host confirmed: cancel the request.
    packets.update(&mut sender, false, 2.0);
    assert_eq!(take(&mut sender), ["cancel #0"]);
    // A late confirmation is not ours any more.
    assert!(!packets.subscribed(0, "late"));
    packets.update(&mut sender, true, 3.0);
    assert!(packets.subscribed(1, "sub-1"));
    assert_eq!(packets.batch_mode("sub-1"), Some(Mode::Typed));
    packets.reset(&mut sender);
    assert_eq!(
      take(&mut sender),
      ["subscribe packets typed #1", "unsubscribe sub-1"]
    );
    assert_eq!(packets.batch_mode("sub-1"), None);
  }

  #[test]
  fn resubscribes_only_after_recoverable_closes() {
    let mut sender = Recorder::default();
    let mut packets = Packets::default();
    packets.update(&mut sender, true, 0.0);
    packets.subscribed(0, "a");
    assert!(packets.closed(&mut sender, "a", "source_incomplete", 1.0));
    packets.subscribed(1, "b");
    assert!(packets.closed(&mut sender, "b", "overflow", 2.0));
    packets.subscribed(2, "c");
    assert!(packets.closed(&mut sender, "c", "unavailable", 3.0));
    packets.update(&mut sender, true, 4.0);
    assert_eq!(
      take(&mut sender),
      [
        "subscribe packets typed #0",
        "subscribe packets typed #1",
        "subscribe packets typed #2"
      ]
    );
    // A new session starts over.
    packets.reset(&mut sender);
    packets.update(&mut sender, true, 5.0);
    assert_eq!(take(&mut sender), ["subscribe packets typed #3"]);
    assert!(packets.refused(3));
    packets.update(&mut sender, true, 6.0);
    assert!(take(&mut sender).is_empty());
    // Turning Ping packets off and on again tries once more.
    packets.update(&mut sender, false, 7.0);
    packets.update(&mut sender, true, 8.0);
    assert_eq!(take(&mut sender), ["subscribe packets typed #4"]);
  }

  #[test]
  fn probes_after_a_minute_without_round_trips() {
    let mut sender = Recorder::default();
    let mut packets = Packets::default();
    packets.update(&mut sender, true, 1000.0);
    packets.subscribed(0, "typed");
    assert!(!packets.tick(&mut sender, 1000.0 + PROBE_AFTER_MS - 1.0, false));
    assert!(!packets.tick(&mut sender, 1000.0 + PROBE_AFTER_MS, true));
    assert!(packets.tick(&mut sender, 1000.0 + PROBE_AFTER_MS, false));
    assert_eq!(packets.mode(), Mode::Probe);
    packets.subscribed(1, "probe");
    packets.decided(&mut sender, 0x10, 0x20, 70_000.0);
    assert_eq!(
      packets.mode(),
      Mode::Opcodes {
        send: 0x10,
        recv: 0x20
      }
    );
    assert_eq!(
      take(&mut sender),
      [
        "subscribe packets typed #0",
        "unsubscribe typed",
        "subscribe packets probe #1",
        "unsubscribe probe",
        "subscribe packets opcodes #2"
      ]
    );
    packets.reset(&mut sender);
    assert_eq!(packets.mode(), Mode::Typed);
  }
}

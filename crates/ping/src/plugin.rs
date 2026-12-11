//! The plugin's state and its handling of host messages, shared by the ABI thread and the polling thread.
use crate::{
  fonts,
  outbox::Outbox,
  ping::{self, Direction, Event, Tracker},
  session::{Packets, Sender, Session},
  settings::{self, Settings},
  status,
  value::{as_bool, as_f64, as_str, as_u64, field, get, map, number, text},
};
use plugin_protocol::{Value, message::Envelope};
use std::{
  collections::{BTreeMap, HashMap, HashSet},
  sync::{Arc, Condvar, Mutex, MutexGuard, atomic::AtomicBool},
};

/// How often a paired round trip is written to the debug log at most.
const PING_LOG_INTERVAL_MS: f64 = 60_000.0;

pub const OVERLAY: &str = "overlay";
pub const SETTINGS: &str = "settings";
pub const STATUS: &str = "status";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
  Starting,
  Running,
  Stopping,
}

/// What a submitted message asks of the ABI layer.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
  None,
  /// Startup finished and `ready` was sent: start the polling thread.
  Ready,
}

struct Startup {
  waiting: HashSet<u64>,
  config: Option<u64>,
  session: Option<u64>,
  views_sent: bool,
}

struct SettingsChange {
  incoming: u64,
  settings: Settings,
}

pub struct Core {
  pub phase: Phase,
  startup: Startup,
  pub settings: Settings,
  pub session: Session,
  session_subscription: Option<String>,
  /// A session subscription requested after the first one closed.
  session_resubscribe: Option<u64>,
  packets: Packets,
  tracker: Tracker,
  /// The latest packet's `observedAt` and the local time it was handled, to place local time on the packets' clock.
  anchor: Option<(f64, f64)>,
  changes: HashMap<u64, SettingsChange>,
  cancelled: HashSet<u64>,
  last_ping_log: Option<f64>,
  /// Bumped when settings or the session change, so the polling thread refreshes at once.
  pub revision: u64,
  pub stop: bool,
  published: HashMap<&'static str, Value>,
}

/// Sends subscription messages through the outbox.
struct Messages<'a>(&'a Outbox);

impl Sender for Messages<'_> {
  fn subscribe(&mut self, topic: &str, params: Value) -> Option<u64> {
    self.0.subscribe(topic, params)
  }
  fn cancel(&mut self, id: u64) {
    self.0.send("cancel", [("id", number(id as f64))]);
  }
  fn unsubscribe(&mut self, subscription_id: &str) {
    self
      .0
      .send("unsubscribe", [("subscriptionId", text(subscription_id))]);
  }
}

fn error(code: &str, message: &str) -> Value {
  map([
    ("code", text(code)),
    ("message", text(message)),
    ("retryable", Value::Bool(false)),
  ])
}

/// A host error passed back to the page; the host rejects errors that lack any of the three fields.
fn forwarded_error(value: Option<&Value>) -> Value {
  let Some(value) = value else {
    return error("internal", "保存设置失败");
  };
  map([
    (
      "code",
      text(as_str(get(value, "code")).unwrap_or("internal")),
    ),
    (
      "message",
      text(as_str(get(value, "message")).unwrap_or("保存设置失败")),
    ),
    (
      "retryable",
      Value::Bool(as_bool(get(value, "retryable")).unwrap_or(false)),
    ),
  ])
}

fn respond(outbox: &Outbox, id: u64, result: Result<Value, Value>) {
  let id = ("id", number(id as f64));
  match result {
    Ok(value) => outbox.send(
      "response",
      [id, ("ok", Value::Bool(true)), ("value", value)],
    ),
    Err(error) => outbox.send(
      "response",
      [id, ("ok", Value::Bool(false)), ("error", error)],
    ),
  }
}

fn packet(item: &Value) -> Option<(ping::Packet<'_>, f64)> {
  let meta = get(item, "meta")?;
  let value = get(item, "value")?;
  let direction = match as_str(get(value, "direction"))? {
    "send" => Direction::Send,
    "recv" => Direction::Recv,
    _ => return None,
  };
  let Some(Value::Binary(data)) = get(value, "data") else {
    return None;
  };
  let observed_at = as_f64(get(meta, "observedAt"))?;
  Some((
    ping::Packet {
      direction,
      opcode: as_u64(get(value, "opcode")).and_then(|opcode| u32::try_from(opcode).ok())?,
      kind: as_str(get(value, "type")),
      data,
      meta: ping::Meta {
        session_id: as_str(get(meta, "sessionId"))?.to_owned(),
        character_generation: as_f64(get(meta, "characterGeneration"))?,
        clock_generation: as_f64(get(meta, "clockGeneration"))?,
        observed_at,
      },
    },
    observed_at,
  ))
}

impl Core {
  /// Sends the startup requests that do not depend on the settings.
  pub fn start(outbox: &Outbox) -> Self {
    let mut waiting = HashSet::new();
    let mut request = |method: &str, params: Value| {
      let id = outbox.request(method, params);
      waiting.extend(id);
      id
    };
    let config = request("config.get", map([("key", text("settings"))]));
    request(
      "ui.registerOverlay",
      map([
        ("id", text("ping")),
        ("name", text("延迟")),
        ("entry", text("overlay.html")),
        (
          "defaultSize",
          map([("width", number(240.0)), ("height", number(64.0))]),
        ),
      ]),
    );
    request(
      "ui.registerFeature",
      map([
        ("id", text("settings")),
        ("name", text("延迟显示")),
        ("entry", text("settings.html")),
        ("placement", text("settings")),
      ]),
    );
    request("views.onCommand", map([("channel", text(SETTINGS))]));
    request(
      "ui.setPreferenceItems",
      map([("items", settings::preference_items())]),
    );
    let session = outbox.subscribe("session", Value::Null);
    Self {
      phase: Phase::Starting,
      startup: Startup {
        waiting,
        config,
        session,
        views_sent: false,
      },
      settings: Settings::default(),
      session: Session::default(),
      session_subscription: None,
      session_resubscribe: None,
      packets: Packets::default(),
      tracker: Tracker::default(),
      anchor: None,
      changes: HashMap::new(),
      cancelled: HashSet::new(),
      last_ping_log: None,
      revision: 0,
      stop: false,
      published: HashMap::new(),
    }
  }

  /// Publishes a view channel unless it already holds this value.
  pub fn publish(&mut self, outbox: &Outbox, channel: &'static str, payload: Value) {
    if self.published.get(channel) == Some(&payload) {
      return;
    }
    outbox.request(
      "views.set",
      map([("channel", text(channel)), ("payload", payload.clone())]),
    );
    self.published.insert(channel, payload);
  }

  fn settings_view(&self) -> Value {
    map([("settings", self.settings.to_value())])
  }

  pub fn empty_overlay(&self) -> Value {
    self.overlay(&self.settings.empty_text)
  }

  pub fn overlay(&self, text_value: &str) -> Value {
    map([
      ("text", text(text_value)),
      ("fontFamily", text(&self.settings.font_family)),
      // Points to CSS pixels at 96 DPI, the conversion the original ACT plugin's WPF window used.
      (
        "fontSize",
        number(self.settings.font_size_pt as f64 * 96.0 / 72.0),
      ),
      ("background", text(self.settings.background.as_str())),
    ])
  }

  fn fail_startup(&mut self, outbox: &Outbox, what: &str, reason: Option<&Value>) {
    let code = reason
      .and_then(|reason| as_str(get(reason, "code")))
      .unwrap_or("internal");
    outbox.log(
      "error",
      "延迟显示启动失败",
      Some(map([("request", text(what)), ("code", text(code))])),
    );
    // A `stopped` before `ready` ends the activation at once instead of waiting for the startup timeout.
    outbox.finish();
    self.phase = Phase::Stopping;
  }

  fn check_ready(&mut self, outbox: &Outbox, now: f64) -> Effect {
    let startup = &self.startup;
    if self.phase != Phase::Starting
      || !startup.waiting.is_empty()
      || !startup.views_sent
      || self.session_subscription.is_none()
    {
      return Effect::None;
    }
    outbox.send("ready", []);
    self.phase = Phase::Running;
    self.update_packets(outbox, now);
    Effect::Ready
  }

  fn wants_packets(&self) -> bool {
    self.phase == Phase::Running && self.session.is_live() && self.settings.use_ping_packets
  }

  fn update_packets(&mut self, outbox: &Outbox, now: f64) {
    let wanted = self.wants_packets();
    self.packets.update(&mut Messages(outbox), wanted, now);
  }

  fn changed(&mut self, condvar: &Condvar) {
    self.revision += 1;
    condvar.notify_all();
  }

  fn on_session(&mut self, outbox: &Outbox, condvar: &Condvar, session: Session, now: f64) {
    if !session.same_key(&self.session) {
      self.packets.reset(&mut Messages(outbox));
      self.tracker.clear();
      self.anchor = None;
      self.session = session;
      self.changed(condvar);
    } else {
      self.session = session;
    }
    self.update_packets(outbox, now);
  }

  fn on_packets(
    &mut self,
    outbox: &Outbox,
    mode: ping::Mode,
    batch: &BTreeMap<String, Value>,
    now: f64,
  ) {
    if as_bool(field(batch, "gapBefore")) == Some(true) {
      self.tracker.clear_waiting();
    }
    let Some(Value::Array(items)) = field(batch, "items") else {
      return;
    };
    for item in items {
      let Some((packet, observed_at)) = packet(item) else {
        continue;
      };
      self.anchor = Some((observed_at, now));
      match self.tracker.feed(mode, &packet) {
        Some(Event::Paired {
          rtt,
          client_time,
          round_trip_time,
        }) => {
          if self
            .last_ping_log
            .is_none_or(|last| now - last >= PING_LOG_INTERVAL_MS)
          {
            self.last_ping_log = Some(now);
            outbox.log(
              "debug",
              "Ping 包配对",
              Some(map([
                ("rtt", number(rtt)),
                ("clientTime", number(client_time as f64)),
                (
                  "roundTripTime",
                  round_trip_time.map_or(Value::Null, |value| number(value as f64)),
                ),
              ])),
            );
          }
        }
        Some(Event::Decided { send, recv }) => {
          outbox.log(
            "info",
            "已识别 Ping 包的 opcode",
            Some(map([
              ("send", number(send as f64)),
              ("recv", number(recv as f64)),
            ])),
          );
          self.packets.decided(&mut Messages(outbox), send, recv, now);
          return;
        }
        None => {}
      }
    }
  }

  /// The Ping round trip for display at local time `now`.
  pub fn ping_latency(&self, now: f64) -> Option<f64> {
    if !self.settings.use_ping_packets {
      return None;
    }
    let (observed_at, local) = self.anchor?;
    self.tracker.latency(observed_at + (now - local))
  }

  /// Runs on every refresh: moves to opcode probing when subscribing by type found nothing.
  pub fn tick(&mut self, outbox: &Outbox, now: f64) {
    if self.phase == Phase::Running {
      let paired = self.tracker.has_paired();
      if self.packets.tick(&mut Messages(outbox), now, paired) {
        outbox.log("info", "一分钟内没有收到 Ping 包，开始按包的特征识别", None);
      }
    }
  }

  fn on_response(
    &mut self,
    outbox: &Outbox,
    condvar: &Condvar,
    message: &Envelope,
    now: f64,
  ) -> Effect {
    let fields = message.fields();
    let Some(id) = as_u64(field(fields, "id")) else {
      return Effect::None;
    };
    let ok = as_bool(field(fields, "ok")) == Some(true);
    if self.startup.waiting.remove(&id) || self.startup.session == Some(id) {
      if !ok {
        let what = if self.startup.session == Some(id) {
          "subscribe session"
        } else {
          "startup request"
        };
        self.fail_startup(outbox, what, field(fields, "error"));
        return Effect::None;
      }
      if self.startup.config == Some(id) {
        self.settings = Settings::from_stored(field(fields, "value").unwrap_or(&Value::Null));
        self.startup.views_sent = true;
        for (channel, payload) in [
          (OVERLAY, self.empty_overlay()),
          (SETTINGS, self.settings_view()),
          (STATUS, status::to_value(None)),
        ] {
          let id = outbox.request(
            "views.set",
            map([("channel", text(channel)), ("payload", payload.clone())]),
          );
          self.startup.waiting.extend(id);
          self.published.insert(channel, payload);
        }
      }
      return self.check_ready(outbox, now);
    }
    if let Some(change) = self.changes.remove(&id) {
      let answer = if ok {
        self.settings = change.settings;
        let view = self.settings_view();
        self.publish(outbox, SETTINGS, view);
        self.update_packets(outbox, now);
        self.changed(condvar);
        Ok(self.settings.to_value())
      } else {
        Err(forwarded_error(field(fields, "error")))
      };
      if !self.cancelled.remove(&change.incoming) {
        respond(outbox, change.incoming, answer);
      }
      return Effect::None;
    }
    if self.session_resubscribe == Some(id) {
      self.session_resubscribe = None;
      outbox.log("warn", "无法重新订阅会话", None);
    } else if self.packets.refused(id) {
      let code = field(fields, "error").and_then(|error| as_str(get(error, "code")));
      outbox.log(
        "warn",
        "无法订阅数据包",
        Some(map([("code", text(code.unwrap_or("unknown")))])),
      );
    }
    Effect::None
  }

  fn on_command(&mut self, outbox: &Outbox, id: u64, params: Option<&Value>) {
    let params = params.unwrap_or(&Value::Null);
    if as_str(get(params, "channel")) != Some(SETTINGS) {
      respond(outbox, id, Err(error("not_found", "没有这个命令频道")));
      return;
    }
    let placement = get(params, "view").and_then(|view| as_str(get(view, "placement")));
    if placement != Some("settings") {
      respond(
        outbox,
        id,
        Err(error("invalid_argument", "只能在设置页修改设置")),
      );
      return;
    }
    let payload = get(params, "payload").unwrap_or(&Value::Null);
    let value = match (as_str(get(payload, "type")), get(payload, "value")) {
      (Some("set"), Some(value)) => value,
      (Some("fonts"), _) => {
        let fonts = fonts::installed().into_iter().map(Value::String).collect();
        respond(outbox, id, Ok(map([("fonts", Value::Array(fonts))])));
        return;
      }
      _ => {
        respond(outbox, id, Err(error("invalid_argument", "不支持的命令")));
        return;
      }
    };
    let settings = match Settings::parse(value) {
      Ok(settings) => settings,
      Err(message) => {
        respond(outbox, id, Err(error("invalid_argument", message)));
        return;
      }
    };
    let request = outbox.request(
      "config.set",
      map([("key", text("settings")), ("payload", settings.to_value())]),
    );
    if let Some(request) = request {
      self.changes.insert(
        request,
        SettingsChange {
          incoming: id,
          settings,
        },
      );
    }
  }

  fn on_subscription_closed(
    &mut self,
    outbox: &Outbox,
    fields: &BTreeMap<String, Value>,
    now: f64,
  ) {
    let (Some(id), Some(reason)) = (
      as_str(field(fields, "subscriptionId")),
      as_str(field(fields, "reason")),
    ) else {
      return;
    };
    if self.session_subscription.as_deref() == Some(id) {
      self.session_subscription = None;
      if matches!(reason, "source_incomplete" | "overflow") {
        self.session_resubscribe = outbox.subscribe("session", Value::Null);
      } else {
        outbox.log(
          "warn",
          "会话订阅已结束",
          Some(map([("reason", text(reason))])),
        );
      }
    } else {
      self.packets.closed(&mut Messages(outbox), id, reason, now);
    }
  }

  /// Handles one message from the host on the ABI thread.
  pub fn submit(
    &mut self,
    outbox: &Outbox,
    condvar: &Condvar,
    message: &Envelope,
    now: f64,
  ) -> Effect {
    if self.phase == Phase::Stopping && message.kind() != "response" {
      return Effect::None;
    }
    let fields = message.fields();
    match message.kind() {
      "response" => return self.on_response(outbox, condvar, message, now),
      "subscribed" => {
        let (Some(id), Some(subscription)) = (
          as_u64(field(fields, "id")),
          as_str(field(fields, "subscriptionId")),
        ) else {
          return Effect::None;
        };
        if self.startup.session == Some(id) || self.session_resubscribe == Some(id) {
          self.session_resubscribe = None;
          self.session_subscription = Some(subscription.to_owned());
          return self.check_ready(outbox, now);
        }
        if !self.packets.subscribed(id, subscription) {
          Messages(outbox).unsubscribe(subscription);
        }
      }
      "batch" => {
        let Some(subscription) = as_str(field(fields, "subscriptionId")) else {
          return Effect::None;
        };
        let known = if self.session_subscription.as_deref() == Some(subscription) {
          if let Some(Value::Array(items)) = field(fields, "items")
            && let Some(last) = items.last()
          {
            self.on_session(outbox, condvar, Session::from_value(last), now);
          }
          true
        } else if let Some(mode) = self.packets.batch_mode(subscription) {
          self.on_packets(outbox, mode, fields, now);
          true
        } else {
          false
        };
        // A batch of a subscription this plugin already left is dropped without an ack, as the SDK does.
        if known && let Some(batch) = field(fields, "batchId") {
          outbox.send(
            "ack",
            [
              ("subscriptionId", text(subscription)),
              ("batchId", batch.clone()),
            ],
          );
        }
      }
      "subscriptionClosed" => self.on_subscription_closed(outbox, fields, now),
      "request" => {
        let Some(id) = as_u64(field(fields, "id")) else {
          return Effect::None;
        };
        if as_str(field(fields, "method")) == Some("views.command") {
          self.on_command(outbox, id, field(fields, "params"));
        } else {
          respond(outbox, id, Err(error("unavailable", "插件不提供这个方法")));
        }
      }
      "cancel" => {
        if let Some(id) = as_u64(field(fields, "id"))
          && self.changes.values().any(|change| change.incoming == id)
        {
          self.cancelled.insert(id);
        }
      }
      _ => {}
    }
    Effect::None
  }
}

/// State shared by the ABI thread and the polling thread. Lock order: `core`, then the outbox's own lock.
pub struct Shared {
  pub outbox: Outbox,
  pub core: Mutex<Core>,
  pub condvar: Condvar,
  /// Mirrors `Core::stop` without the lock, for reads that check it between slow calls.
  pub cancel: Arc<AtomicBool>,
}

impl Shared {
  pub fn lock(&self) -> MutexGuard<'_, Core> {
    self.core.lock().unwrap_or_else(|error| error.into_inner())
  }
}

#[cfg(test)]
pub mod tests {
  use super::*;
  use crate::outbox::{Poll, Wake};
  use plugin_protocol::message::Envelope;
  use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  };

  pub struct Count(pub Arc<AtomicUsize>);
  impl Wake for Count {
    fn wake(&self) {
      self.0.fetch_add(1, Ordering::SeqCst);
    }
  }

  pub fn envelope(kind: &str, fields: Vec<(&str, Value)>) -> Envelope {
    let mut message: BTreeMap<String, Value> = fields
      .into_iter()
      .map(|(key, value)| (key.to_owned(), value))
      .collect();
    message.insert("protocol".into(), Value::Number(1.0));
    message.insert("activationId".into(), text("fixture"));
    message.insert("kind".into(), text(kind));
    Envelope::decode(
      &plugin_protocol::encode(&Value::Map(message)).unwrap(),
      "fixture",
    )
    .unwrap()
  }

  pub fn drain(outbox: &Outbox) -> Vec<Envelope> {
    let mut messages = Vec::new();
    while let Poll::Message(bytes) = outbox.poll(usize::MAX) {
      messages.push(Envelope::decode(&bytes, "fixture").unwrap());
    }
    messages
  }

  pub fn describe(message: &Envelope) -> String {
    let fields = message.fields();
    match message.kind() {
      "request" => format!(
        "request {} {}",
        as_str(field(fields, "method")).unwrap(),
        as_u64(field(fields, "id")).unwrap()
      ),
      "subscribe" => format!(
        "subscribe {} {}",
        as_str(field(fields, "topic")).unwrap(),
        as_u64(field(fields, "id")).unwrap()
      ),
      kind => kind.to_owned(),
    }
  }

  fn response(id: u64, value: Value) -> Envelope {
    envelope(
      "response",
      vec![
        ("id", number(id as f64)),
        ("ok", Value::Bool(true)),
        ("value", value),
      ],
    )
  }

  fn failure(id: u64, code: &str) -> Envelope {
    envelope(
      "response",
      vec![
        ("id", number(id as f64)),
        ("ok", Value::Bool(false)),
        (
          "error",
          map([
            ("code", text(code)),
            ("message", text("x")),
            ("retryable", Value::Bool(true)),
          ]),
        ),
      ],
    )
  }

  pub struct Harness {
    pub outbox: Outbox,
    pub condvar: Condvar,
    pub core: Core,
  }

  impl Default for Harness {
    fn default() -> Self {
      Self::new()
    }
  }

  impl Harness {
    pub fn new() -> Self {
      let outbox = Outbox::new("fixture".into(), Box::new(Count(Arc::default())));
      let core = Core::start(&outbox);
      Self {
        outbox,
        condvar: Condvar::new(),
        core,
      }
    }
    pub fn submit(&mut self, message: Envelope) -> Effect {
      self.core.submit(&self.outbox, &self.condvar, &message, 0.0)
    }
    pub fn drain(&self) -> Vec<String> {
      drain(&self.outbox).iter().map(describe).collect()
    }
    /// Answers the startup requests; returns the IDs of the initial `views.set`.
    pub fn start(&mut self, stored: Value) -> Effect {
      for id in 0..5 {
        let value = if id == 0 { stored.clone() } else { Value::Null };
        self.submit(response(id, value));
      }
      self.submit(envelope(
        "subscribed",
        vec![("id", number(5.0)), ("subscriptionId", text("session"))],
      ));
      let mut effect = Effect::None;
      for id in 6..9 {
        effect = self.submit(response(id, Value::Null));
      }
      effect
    }
    pub fn session(&mut self, batch: u64, snapshot: Value) {
      self.submit(envelope(
        "batch",
        vec![
          ("subscriptionId", text("session")),
          ("batchId", number(batch as f64)),
          ("items", Value::Array(vec![snapshot])),
        ],
      ));
    }
  }

  pub fn live(session: &str) -> Value {
    map([
      ("state", text("live")),
      ("sessionId", text(session)),
      ("characterGeneration", number(1.0)),
      ("process", map([("pid", number(42.0))])),
    ])
  }

  #[test]
  fn startup_sends_views_after_the_settings_and_then_ready() {
    let mut harness = Harness::new();
    assert_eq!(
      harness.drain(),
      [
        "request config.get 0",
        "request ui.registerOverlay 1",
        "request ui.registerFeature 2",
        "request views.onCommand 3",
        "request ui.setPreferenceItems 4",
        "subscribe session 5"
      ]
    );
    for id in 1..5 {
      harness.submit(response(id, Value::Null));
    }
    // Nothing depends on the settings before they arrive.
    assert!(harness.drain().is_empty());
    harness.submit(response(0, map([("fontSizePt", number(30.0))])));
    let views = drain(&harness.outbox);
    assert_eq!(
      views.iter().map(describe).collect::<Vec<_>>(),
      [
        "request views.set 6",
        "request views.set 7",
        "request views.set 8"
      ]
    );
    let overlay = get(field(views[0].fields(), "params").unwrap(), "payload").unwrap();
    assert_eq!(as_f64(get(overlay, "fontSize")), Some(40.0));
    assert_eq!(
      as_str(get(overlay, "fontFamily")),
      Some("Microsoft Sans Serif")
    );
    assert_eq!(as_str(get(overlay, "background")), Some("black"));
    for id in 6..9 {
      assert_eq!(harness.submit(response(id, Value::Null)), Effect::None);
    }
    assert!(harness.drain().is_empty());
    assert_eq!(
      harness.submit(envelope(
        "subscribed",
        vec![("id", number(5.0)), ("subscriptionId", text("s"))]
      )),
      Effect::Ready
    );
    assert_eq!(harness.drain(), ["ready"]);
  }

  #[test]
  fn a_failed_startup_request_logs_and_stops() {
    let mut harness = Harness::new();
    harness.drain();
    harness.submit(failure(2, "invalid_argument"));
    assert_eq!(harness.drain(), ["request log.write 6", "stopped"]);
    assert_eq!(harness.core.phase, Phase::Stopping);
    harness.submit(response(0, Value::Null));
    assert!(harness.drain().is_empty());
  }

  #[test]
  fn a_refused_session_subscription_stops() {
    let mut harness = Harness::new();
    harness.drain();
    harness.submit(failure(5, "unavailable"));
    assert_eq!(harness.drain(), ["request log.write 6", "stopped"]);
  }

  fn command(id: u64, placement: &str, payload: Value) -> Envelope {
    envelope(
      "request",
      vec![
        ("id", number(id as f64)),
        ("method", text("views.command")),
        (
          "params",
          map([
            ("channel", text("settings")),
            ("payload", payload),
            ("view", map([("placement", text(placement))])),
          ]),
        ),
      ],
    )
  }

  fn set(settings: &Settings) -> Value {
    map([("type", text("set")), ("value", settings.to_value())])
  }

  fn response_error(message: &Envelope) -> (bool, Option<Value>) {
    let fields = message.fields();
    (
      as_bool(field(fields, "ok")).unwrap(),
      field(fields, "error").cloned(),
    )
  }

  #[test]
  fn command_errors_carry_all_three_fields() {
    let mut harness = Harness::new();
    harness.start(Value::Null);
    harness.drain();
    let bad = Settings {
      font_size_pt: 99,
      ..Settings::default()
    };
    harness.submit(command(0, "settings", set(&bad)));
    harness.submit(command(1, "sidebar", set(&Settings::default())));
    harness.submit(command(2, "settings", map([("type", text("other"))])));
    for message in drain(&harness.outbox) {
      let (ok, error) = response_error(&message);
      assert!(!ok);
      let error = error.unwrap();
      assert_eq!(as_str(get(&error, "code")), Some("invalid_argument"));
      assert!(as_str(get(&error, "message")).is_some());
      assert_eq!(as_bool(get(&error, "retryable")), Some(false));
    }
  }

  #[test]
  fn the_settings_page_can_list_fonts() {
    let mut harness = Harness::new();
    harness.start(Value::Null);
    harness.drain();
    let fonts = map([("type", text("fonts"))]);
    harness.submit(command(0, "settings", fonts.clone()));
    harness.submit(command(1, "sidebar", fonts));
    let messages = drain(&harness.outbox);
    let listed = field(messages[0].fields(), "value").unwrap();
    assert!(matches!(get(listed, "fonts"), Some(Value::Array(_))));
    assert!(!response_error(&messages[1]).0);
  }

  #[test]
  fn settings_apply_after_they_are_saved() {
    let mut harness = Harness::new();
    harness.start(Value::Null);
    harness.drain();
    let changed = Settings {
      font_size_pt: 40,
      background: settings::Background::Transparent,
      ..Settings::default()
    };
    harness.submit(command(0, "settings", set(&changed)));
    assert_eq!(harness.drain(), ["request config.set 9"]);
    assert_eq!(harness.core.settings, Settings::default());
    let revision = harness.core.revision;
    harness.submit(response(9, Value::Null));
    let messages = drain(&harness.outbox);
    assert_eq!(describe(&messages[0]), "request views.set 10");
    let view = get(field(messages[0].fields(), "params").unwrap(), "payload").unwrap();
    assert_eq!(get(view, "settings"), Some(&changed.to_value()));
    assert_eq!(messages[1].kind(), "response");
    assert_eq!(
      field(messages[1].fields(), "value"),
      Some(&changed.to_value())
    );
    assert_eq!(harness.core.settings, changed);
    assert!(harness.core.revision > revision);
    // Only the settings view is published here; the worker's next step publishes the overlay.
    assert_eq!(
      as_str(get(&harness.core.empty_overlay(), "background")),
      Some("transparent")
    );

    // A failed save changes nothing and passes the host's error on.
    let other = Settings {
      font_size_pt: 50,
      ..Settings::default()
    };
    harness.submit(command(1, "settings", set(&other)));
    harness.drain();
    harness.submit(failure(11, "quota_exceeded"));
    let messages = drain(&harness.outbox);
    let (ok, error) = response_error(&messages[0]);
    assert!(!ok);
    assert_eq!(
      as_str(get(&error.clone().unwrap(), "code")),
      Some("quota_exceeded")
    );
    assert_eq!(as_bool(get(&error.unwrap(), "retryable")), Some(true));
    assert_eq!(harness.core.settings, changed);
  }

  #[test]
  fn batches_are_acknowledged() {
    let mut harness = Harness::new();
    harness.start(Value::Null);
    harness.drain();
    harness.session(0, live("a"));
    let messages = harness.drain();
    assert_eq!(messages, ["subscribe packets 9", "ack"]);
    harness.submit(envelope(
      "subscribed",
      vec![("id", number(9.0)), ("subscriptionId", text("p"))],
    ));
    harness.submit(envelope(
      "batch",
      vec![
        ("subscriptionId", text("p")),
        ("batchId", number(0.0)),
        ("items", Value::Array(vec![])),
      ],
    ));
    // Batches of a subscription the plugin no longer holds are not acknowledged.
    harness.submit(envelope(
      "batch",
      vec![
        ("subscriptionId", text("gone")),
        ("batchId", number(0.0)),
        ("items", Value::Array(vec![])),
      ],
    ));
    assert_eq!(harness.drain(), ["ack"]);
  }

  #[test]
  fn packets_follow_the_session_and_the_setting() {
    let mut harness = Harness::new();
    for id in 0..5 {
      harness.submit(response(id, Value::Null));
    }
    harness.submit(envelope(
      "subscribed",
      vec![("id", number(5.0)), ("subscriptionId", text("session"))],
    ));
    harness.session(0, live("a"));
    // Not subscribed while starting.
    assert!(
      !harness
        .drain()
        .iter()
        .any(|message| message.starts_with("subscribe packets"))
    );
    for id in 6..9 {
      harness.submit(response(id, Value::Null));
    }
    assert_eq!(harness.drain(), ["ready", "subscribe packets 9"]);
    harness.submit(envelope(
      "subscribed",
      vec![("id", number(9.0)), ("subscriptionId", text("p"))],
    ));
    // A new character starts over.
    let mut next = live("a");
    if let Value::Map(fields) = &mut next {
      fields.insert("characterGeneration".into(), number(2.0));
    }
    harness.session(1, next);
    assert_eq!(
      harness.drain(),
      ["unsubscribe", "subscribe packets 10", "ack"]
    );
    harness.session(2, map([("state", text("replay"))]));
    assert_eq!(harness.drain(), ["cancel", "ack"]);
    harness.session(3, live("b"));
    harness.drain();
    let off = Settings {
      use_ping_packets: false,
      ..Settings::default()
    };
    harness.submit(command(0, "settings", set(&off)));
    harness.drain();
    harness.submit(response(12, Value::Null));
    assert_eq!(
      harness.drain(),
      ["request views.set 13", "cancel", "response"]
    );
  }

  #[test]
  fn ping_packets_measure_round_trips() {
    let mut harness = Harness::new();
    harness.start(Value::Null);
    harness.session(0, live("a"));
    harness.submit(envelope(
      "subscribed",
      vec![("id", number(9.0)), ("subscriptionId", text("p"))],
    ));
    harness.drain();
    let item = |direction: &str, kind: &str, at: f64| {
      let mut data = vec![0u8; 32];
      data[0] = 7;
      map([
        (
          "meta",
          map([
            ("sessionId", text("a")),
            ("characterGeneration", number(1.0)),
            ("clockGeneration", number(1.0)),
            ("observedAt", number(at)),
          ]),
        ),
        (
          "value",
          map([
            ("direction", text(direction)),
            ("opcode", number(0x89 as f64)),
            ("type", text(kind)),
            ("data", Value::Binary(data)),
          ]),
        ),
      ])
    };
    harness.core.submit(
      &harness.outbox,
      &harness.condvar,
      &envelope(
        "batch",
        vec![
          ("subscriptionId", text("p")),
          ("batchId", number(1.0)),
          (
            "items",
            Value::Array(vec![
              item("send", "Ping", 1000.0),
              item("recv", "Init", 1048.0),
            ]),
          ),
        ],
      ),
      500.0,
    );
    assert_eq!(harness.core.ping_latency(600.0), Some(48.0));
    assert_eq!(harness.drain(), ["request log.write 10", "ack"]);
  }

  #[test]
  fn other_host_requests_are_refused() {
    let mut harness = Harness::new();
    harness.drain();
    harness.submit(envelope(
      "request",
      vec![
        ("id", number(0.0)),
        ("method", text("services.call")),
        ("params", Value::Null),
      ],
    ));
    let messages = drain(&harness.outbox);
    let (ok, error) = response_error(&messages[0]);
    assert!(!ok);
    assert_eq!(as_bool(get(&error.unwrap(), "retryable")), Some(false));
  }
}

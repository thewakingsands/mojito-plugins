//! Messages waiting for the host's `poll`.
//!
//! The host requires request and subscription IDs to increase strictly in the order it reads them, so an ID is
//! allocated under the same lock that queues the message. Both the ABI thread and the polling thread send through
//! here.
use plugin_protocol::Value;
use std::{
  collections::{BTreeMap, VecDeque},
  sync::{Mutex, MutexGuard},
};

/// Tells the host that messages are waiting. Must be callable from any thread and must not reenter the plugin.
pub trait Wake: Send + Sync {
  fn wake(&self);
}

pub enum Poll {
  Empty,
  /// The next message is longer than the buffer offered; holds its length.
  NeedBuffer(usize),
  Message(Vec<u8>),
}

struct State {
  queue: VecDeque<Vec<u8>>,
  next_id: u64,
  /// Set once `stopped` is queued: nothing is queued or woken after it.
  finished: bool,
}

pub struct Outbox {
  activation: String,
  state: Mutex<State>,
  wake: Box<dyn Wake>,
}

impl Outbox {
  pub fn new(activation: String, wake: Box<dyn Wake>) -> Self {
    Self {
      activation,
      state: Mutex::new(State {
        queue: VecDeque::new(),
        next_id: 0,
        finished: false,
      }),
      wake,
    }
  }

  pub fn activation(&self) -> &str {
    &self.activation
  }

  fn lock(&self) -> MutexGuard<'_, State> {
    self.state.lock().unwrap_or_else(|error| error.into_inner())
  }

  fn encode(&self, kind: &str, fields: BTreeMap<String, Value>) -> Vec<u8> {
    let mut message = fields;
    message.insert("protocol".into(), Value::Number(1.0));
    message.insert(
      "activationId".into(),
      Value::String(self.activation.clone()),
    );
    message.insert("kind".into(), Value::String(kind.into()));
    // Every message this plugin builds is small and finite, so encoding cannot fail.
    plugin_protocol::encode(&Value::Map(message)).expect("plugin message encodes")
  }

  fn push(&self, state: &mut State, bytes: Vec<u8>) {
    state.queue.push_back(bytes);
    // Woken under the lock, so a wake can never follow the `stopped` that another thread queues.
    self.wake.wake();
  }

  /// Queues a message with a fresh `id` and returns the ID, or `None` after `stopped`.
  fn with_id(&self, kind: &str, mut fields: BTreeMap<String, Value>) -> Option<u64> {
    let mut state = self.lock();
    if state.finished {
      return None;
    }
    let id = state.next_id;
    state.next_id += 1;
    fields.insert("id".into(), Value::Number(id as f64));
    let bytes = self.encode(kind, fields);
    self.push(&mut state, bytes);
    Some(id)
  }

  pub fn request(&self, method: &str, params: Value) -> Option<u64> {
    self.with_id(
      "request",
      BTreeMap::from([
        ("method".into(), Value::String(method.into())),
        ("params".into(), params),
      ]),
    )
  }

  pub fn subscribe(&self, topic: &str, params: Value) -> Option<u64> {
    self.with_id(
      "subscribe",
      BTreeMap::from([
        ("topic".into(), Value::String(topic.into())),
        ("params".into(), params),
      ]),
    )
  }

  /// Queues a message that carries no plugin-allocated ID.
  pub fn send(&self, kind: &str, fields: impl IntoIterator<Item = (&'static str, Value)>) {
    let mut state = self.lock();
    if state.finished {
      return;
    }
    let bytes = self.encode(
      kind,
      fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect(),
    );
    self.push(&mut state, bytes);
  }

  pub fn log(&self, level: &str, message: &str, fields: Option<Value>) {
    let mut params = BTreeMap::from([
      ("level".to_owned(), Value::String(level.into())),
      ("message".to_owned(), Value::String(message.into())),
    ]);
    if let Some(fields) = fields {
      params.insert("fields".into(), fields);
    }
    self.request("log.write", Value::Map(params));
  }

  /// Takes back a `ready` the host has not read yet. The host treats `ready` read after it asked the plugin to stop as
  /// a protocol error.
  pub fn withdraw_ready(&self) {
    let ready = self.encode("ready", BTreeMap::new());
    self.lock().queue.retain(|message| *message != ready);
  }

  /// Queues `stopped`, the last message of the activation. Later sends are dropped.
  pub fn finish(&self) {
    let mut state = self.lock();
    if state.finished {
      return;
    }
    state.finished = true;
    let bytes = self.encode("stopped", BTreeMap::new());
    self.push(&mut state, bytes);
  }

  pub fn is_finished(&self) -> bool {
    self.lock().finished
  }

  pub fn is_empty(&self) -> bool {
    self.lock().queue.is_empty()
  }

  pub fn poll(&self, capacity: usize) -> Poll {
    let mut state = self.lock();
    match state.queue.front() {
      None => Poll::Empty,
      Some(front) if front.len() > capacity => Poll::NeedBuffer(front.len()),
      Some(_) => Poll::Message(state.queue.pop_front().unwrap()),
    }
  }
}

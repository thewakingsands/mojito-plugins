//! The polling thread: reads TCP statistics at the refresh interval and publishes the overlay and the notice.
use crate::{
  latency,
  loss::Loss,
  plugin::{OVERLAY, STATUS, Shared},
  reader::{Environment, TcpReader},
  render::{self, Display},
  session::Session,
  status::{self, Inputs, Method},
  tcp,
};
use std::{
  sync::Arc,
  time::{Duration, Instant},
};

/// Milliseconds on a monotonic clock.
pub trait Clock: Send + Sync {
  fn now(&self) -> f64;
}

pub struct SystemClock(Instant);

impl Default for SystemClock {
  fn default() -> Self {
    Self(Instant::now())
  }
}

impl Clock for SystemClock {
  fn now(&self) -> f64 {
    self.0.elapsed().as_secs_f64() * 1000.0
  }
}

pub struct Worker<R: TcpReader> {
  shared: Arc<Shared>,
  reader: R,
  clock: Arc<dyn Clock>,
  loss: Loss,
  environment: Environment,
  session: Option<Session>,
  revision: u64,
}

impl<R: TcpReader> Worker<R> {
  /// Prepares the reader; call on the polling thread.
  pub fn new(shared: Arc<Shared>, mut reader: R, clock: Arc<dyn Clock>) -> Self {
    let environment = reader.prepare();
    Self {
      shared,
      reader,
      clock,
      loss: Loss::default(),
      environment,
      session: None,
      revision: 0,
    }
  }

  /// Refreshes until asked to stop, then queues `stopped` as the thread's last act.
  pub fn run(mut self) {
    while self.step() {
      self.wait();
    }
    self.reader.finish();
    self.shared.outbox.finish();
  }

  /// One refresh. Reading happens outside the lock, so the ABI thread is never held up by it. Returns `false` once
  /// the plugin is stopping.
  pub fn step(&mut self) -> bool {
    let shared = Arc::clone(&self.shared);
    let session = {
      let mut core = shared.lock();
      if core.stop {
        return false;
      }
      core.tick(&shared.outbox, self.clock.now());
      self.revision = core.revision;
      core.session.clone()
    };
    if !self
      .session
      .as_ref()
      .is_some_and(|seen| seen.same_key(&session))
    {
      self.reader.reset();
      self.loss.clear();
    }
    self.session = Some(session.clone());
    let environment = self.environment;
    let live = session.pid.filter(|_| session.is_live());
    let reading = live.map(|pid| self.reader.read(pid));
    let elevated_game = live.is_none()
      && environment.method == Method::SioTcpInfo
      && !environment.elevated
      && self.reader.elevated_game_running();
    let now = self.clock.now();
    let slowest = reading
      .as_ref()
      .and_then(|reading| tcp::slowest(&reading.stats));
    let loss = reading
      .as_ref()
      .and_then(|reading| self.loss.update(now, &reading.connections, &reading.stats));
    let reason = status::decide(Inputs {
      method: environment.method,
      elevated: environment.elevated,
      live: live.is_some(),
      readable: reading
        .as_ref()
        .is_some_and(|reading| !reading.stats.is_empty()),
      denied: reading.as_ref().is_some_and(|reading| reading.denied),
      elevated_game,
    });

    let mut core = shared.lock();
    if core.stop {
      return false;
    }
    // The session changed while reading: the result belongs to the old one, and the revision wakes the next refresh.
    if !core.session.same_key(&session) {
      return true;
    }
    let overlay = match reading {
      Some(reading) => {
        let shown = render::shown_connection(
          slowest.map(|(_, connection)| connection),
          &reading.connections,
        );
        let display = Display {
          ping_ms: latency::merge(slowest.map(|(rtt, _)| rtt), core.ping_latency(now)),
          loss_percent: loss,
          server: shown.map(|connection| connection.remote),
          local: shown.map(|connection| connection.local),
        };
        let text = render::render(&core.settings.template, &display);
        core.overlay(&text)
      }
      None => core.empty_overlay(),
    };
    core.publish(&shared.outbox, OVERLAY, overlay);
    core.publish(&shared.outbox, STATUS, status::to_value(reason));
    true
  }

  /// Waits for the refresh interval, or less when settings, the session or the stop flag change.
  pub fn wait(&mut self) {
    let mut core = self.shared.lock();
    let deadline = Instant::now() + Duration::from_secs(core.settings.interval_seconds as u64);
    while !core.stop && core.revision == self.revision {
      let Some(remaining) = deadline
        .checked_duration_since(Instant::now())
        .filter(|left| !left.is_zero())
      else {
        break;
      };
      core = self
        .shared
        .condvar
        .wait_timeout(core, remaining)
        .unwrap_or_else(|error| error.into_inner())
        .0;
    }
  }
}

#[cfg(test)]
pub mod tests {
  use super::*;
  use crate::{
    outbox::Outbox,
    plugin::{
      Core, Phase,
      tests::{Count, describe, drain, envelope, live},
    },
    reader::Reading,
    settings::Background,
    tcp::{Stats, tests::connection},
    value::{as_str, field, get, map, number, text},
  };
  use plugin_protocol::{Value, message::Envelope};
  use std::sync::{
    Condvar, Mutex,
    atomic::{AtomicU64, AtomicUsize, Ordering},
  };

  #[derive(Default)]
  pub struct ManualClock(pub AtomicU64);
  impl Clock for ManualClock {
    fn now(&self) -> f64 {
      self.0.load(Ordering::SeqCst) as f64
    }
  }

  /// A reader that returns whatever the test put in `next`.
  #[derive(Clone, Default)]
  pub struct FakeReader {
    pub next: Arc<Mutex<Reading>>,
    pub resets: Arc<AtomicUsize>,
    pub method: Option<Method>,
  }

  impl TcpReader for FakeReader {
    fn prepare(&mut self) -> Environment {
      Environment {
        method: self.method.unwrap_or(Method::SioTcpInfo),
        elevated: false,
      }
    }
    fn read(&mut self, _pid: u32) -> Reading {
      self.next.lock().unwrap().clone()
    }
    fn elevated_game_running(&mut self) -> bool {
      false
    }
    fn reset(&mut self) {
      self.resets.fetch_add(1, Ordering::SeqCst);
    }
    fn finish(&mut self) {}
  }

  fn submit(shared: &Shared, message: Envelope) {
    shared
      .lock()
      .submit(&shared.outbox, &shared.condvar, &message, 0.0);
  }

  /// A running plugin whose startup was answered.
  pub fn running() -> Arc<Shared> {
    let outbox = Outbox::new("fixture".into(), Box::new(Count(Arc::default())));
    let core = Core::start(&outbox);
    let shared = Arc::new(Shared {
      outbox,
      core: Mutex::new(core),
      condvar: Condvar::new(),
      cancel: Arc::default(),
    });
    for id in 0..5 {
      submit(
        &shared,
        envelope(
          "response",
          vec![
            ("id", number(id as f64)),
            ("ok", Value::Bool(true)),
            ("value", Value::Null),
          ],
        ),
      );
    }
    submit(
      &shared,
      envelope(
        "subscribed",
        vec![("id", number(5.0)), ("subscriptionId", text("session"))],
      ),
    );
    for id in 6..9 {
      submit(
        &shared,
        envelope(
          "response",
          vec![
            ("id", number(id as f64)),
            ("ok", Value::Bool(true)),
            ("value", Value::Null),
          ],
        ),
      );
    }
    assert_eq!(shared.lock().phase, Phase::Running);
    drain(&shared.outbox);
    shared
  }

  fn session(shared: &Shared, batch: u64, snapshot: Value) {
    submit(
      shared,
      envelope(
        "batch",
        vec![
          ("subscriptionId", text("session")),
          ("batchId", number(batch as f64)),
          ("items", Value::Array(vec![snapshot])),
        ],
      ),
    );
    drain(&shared.outbox);
  }

  fn published(shared: &Shared) -> Vec<(String, Value)> {
    drain(&shared.outbox)
      .iter()
      .filter(|message| describe(message).starts_with("request views.set"))
      .map(|message| {
        let params = field(message.fields(), "params").unwrap();
        (
          as_str(get(params, "channel")).unwrap().to_owned(),
          get(params, "payload").unwrap().clone(),
        )
      })
      .collect()
  }

  fn worker(shared: &Arc<Shared>, reader: FakeReader) -> (Worker<FakeReader>, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::default());
    (
      Worker::new(Arc::clone(shared), reader, clock.clone()),
      clock,
    )
  }

  #[test]
  fn publishes_only_changes() {
    let shared = running();
    let reader = FakeReader::default();
    let a = connection("10.0.0.2:1", "1.2.3.4:55006");
    *reader.next.lock().unwrap() = Reading {
      connections: vec![a],
      stats: vec![(a, Stats::from_estats(45, 1000, 0))],
      denied: false,
    };
    let (mut worker, _clock) = worker(&shared, reader);
    // Idle: the initial empty overlay and notice are already published.
    assert!(worker.step());
    assert!(published(&shared).is_empty());
    session(&shared, 0, live("a"));
    assert!(worker.step());
    assert_eq!(
      published(&shared),
      [(
        "overlay".to_owned(),
        map([
          ("text", text("Ping 45ms, 丢包率 0%")),
          ("fontFamily", text("Microsoft Sans Serif")),
          ("fontSize", number(16.0)),
          ("background", text("black"))
        ])
      )]
    );
    assert!(worker.step());
    assert!(published(&shared).is_empty());
  }

  #[test]
  fn a_new_background_is_published_at_the_next_step() {
    let shared = running();
    let (mut worker, _clock) = worker(&shared, FakeReader::default());
    assert!(worker.step());
    assert!(published(&shared).is_empty());
    shared.lock().settings.background = Background::Transparent;
    // The text stays the idle text, so only the background tells this overlay from the last one.
    assert!(worker.step());
    assert_eq!(
      published(&shared),
      [(
        "overlay".to_owned(),
        map([
          ("text", text("没有数据...")),
          ("fontFamily", text("Microsoft Sans Serif")),
          ("fontSize", number(16.0)),
          ("background", text("transparent"))
        ])
      )]
    );
  }

  #[test]
  fn session_changes_reset_the_reader() {
    let shared = running();
    let reader = FakeReader::default();
    let resets = reader.resets.clone();
    let (mut worker, _clock) = worker(&shared, reader);
    worker.step();
    session(&shared, 0, live("a"));
    worker.step();
    worker.step();
    session(&shared, 1, live("b"));
    worker.step();
    assert_eq!(resets.load(Ordering::SeqCst), 3);
  }

  #[test]
  fn unreadable_live_session_reports_other() {
    let shared = running();
    let (mut worker, _clock) = worker(&shared, FakeReader::default());
    session(&shared, 0, live("a"));
    worker.step();
    let channels = published(&shared);
    assert!(channels.contains(&(
      "status".to_owned(),
      map([("lossUnavailable", text("other"))])
    )));
    assert!(channels.contains(&(
      "overlay".to_owned(),
      map([
        ("text", text("Ping N/A, 丢包率 N/A")),
        ("fontFamily", text("Microsoft Sans Serif")),
        ("fontSize", number(16.0)),
        ("background", text("black"))
      ])
    )));
  }

  #[test]
  fn estats_without_administrator_reports_permission_at_once() {
    let shared = running();
    let reader = FakeReader {
      method: Some(Method::EStats),
      ..FakeReader::default()
    };
    let (mut worker, _clock) = worker(&shared, reader);
    worker.step();
    assert_eq!(
      published(&shared),
      [(
        "status".to_owned(),
        map([("lossUnavailable", text("permission"))])
      )]
    );
  }

  #[test]
  fn changes_wake_the_wait_and_stop_ends_the_thread() {
    let shared = running();
    let (mut worker, _clock) = worker(&shared, FakeReader::default());
    worker.step();
    // The default interval is three seconds; a session change ends the wait well before.
    let waker = Arc::clone(&shared);
    let started = Instant::now();
    let thread = std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(50));
      session(&waker, 0, live("a"));
    });
    worker.wait();
    thread.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));

    let stopper = Arc::clone(&shared);
    let started = Instant::now();
    let running = std::thread::spawn(move || worker.run());
    std::thread::sleep(Duration::from_millis(50));
    {
      let mut core = stopper.lock();
      core.stop = true;
      stopper.condvar.notify_all();
    }
    running.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(
      drain(&shared.outbox)
        .iter()
        .any(|message| message.kind() == "stopped")
    );
  }
}

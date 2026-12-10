//! The C ABI. Every function only decodes, updates state and queues messages, so it returns well within the host's
//! 100 ms limit; reading statistics happens on the polling thread.
use crate::{
  outbox::{Outbox, Poll, Wake},
  plugin::{Core, Effect, Phase, Shared},
  reader::{self, Options},
  worker::{Clock, SystemClock, Worker},
};
use plugin_protocol::{
  MAX_BYTES, Value,
  abi::{
    EMPTY, HostApi, INTERNAL_ERROR, INVALID_ARGUMENT, Instance, NEED_BUFFER, OK, PluginApi, Status,
  },
  message::{Envelope, Hello},
};
use std::{
  ffi::c_void,
  panic::{AssertUnwindSafe, catch_unwind},
  sync::{Arc, Condvar, Mutex, atomic::Ordering},
  thread::JoinHandle,
};

struct HostWake {
  context: *mut c_void,
  wake: unsafe extern "C" fn(*mut c_void),
}

// The host documents `wake` as callable from any thread, and the context outlives `destroy`.
unsafe impl Send for HostWake {}
unsafe impl Sync for HostWake {}

impl Wake for HostWake {
  fn wake(&self) {
    unsafe { (self.wake)(self.context) }
  }
}

type Spawn = Box<dyn Fn(Arc<Shared>, Arc<dyn Clock>) -> std::io::Result<JoinHandle<()>>>;

pub struct Plugin {
  shared: Arc<Shared>,
  clock: Arc<dyn Clock>,
  spawn: Spawn,
  worker: Option<JoinHandle<()>>,
}

fn spawn_system(shared: Arc<Shared>, clock: Arc<dyn Clock>) -> std::io::Result<JoinHandle<()>> {
  std::thread::Builder::new()
    .name("ping-poll".into())
    .spawn(move || {
      let options = Options {
        cancel: Arc::clone(&shared.cancel),
        ..Options::default()
      };
      Worker::new(shared, reader::system(options), clock).run()
    })
}

impl Plugin {
  pub fn new(activation: String, wake: Box<dyn Wake>, clock: Arc<dyn Clock>, spawn: Spawn) -> Self {
    let outbox = Outbox::new(activation, wake);
    let core = Core::start(&outbox);
    Self {
      shared: Arc::new(Shared {
        outbox,
        core: Mutex::new(core),
        condvar: Condvar::new(),
        cancel: Arc::default(),
      }),
      clock,
      spawn,
      worker: None,
    }
  }

  pub fn submit(&mut self, message: &Envelope) {
    let effect = {
      let mut core = self.shared.lock();
      core.submit(
        &self.shared.outbox,
        &self.shared.condvar,
        message,
        self.clock.now(),
      )
    };
    if effect == Effect::Ready {
      match (self.spawn)(Arc::clone(&self.shared), Arc::clone(&self.clock)) {
        Ok(handle) => self.worker = Some(handle),
        Err(_) => {
          self.shared.outbox.log("error", "无法启动轮询线程", None);
          self.stop();
        }
      }
    }
  }

  pub fn poll(&self, capacity: usize) -> Poll {
    self.shared.outbox.poll(capacity)
  }

  /// Asks the polling thread to stop; it queues `stopped` when it leaves. Without one, `stopped` is queued here.
  pub fn stop(&mut self) {
    let mut core = self.shared.lock();
    core.phase = Phase::Stopping;
    core.stop = true;
    self.shared.cancel.store(true, Ordering::SeqCst);
    self.shared.outbox.withdraw_ready();
    self.shared.condvar.notify_all();
    if self.worker.is_none() {
      self.shared.outbox.finish();
    }
  }

  pub fn finished(&self) -> bool {
    self.shared.outbox.is_finished() && self.shared.outbox.is_empty()
  }

  /// The polling thread has already queued `stopped`, its last act, so joining does not wait.
  pub fn join(&mut self) {
    if let Some(worker) = self.worker.take() {
      let _ = worker.join();
    }
  }
}

fn guard(action: impl FnOnce() -> Result<Status, Status>) -> Status {
  catch_unwind(AssertUnwindSafe(action))
    .unwrap_or(Err(INTERNAL_ERROR))
    .unwrap_or_else(|status| status)
}

unsafe fn bytes<'a>(pointer: *const u8, length: u32) -> Result<&'a [u8], Status> {
  if pointer.is_null() || length == 0 || length as usize > MAX_BYTES {
    return Err(INVALID_ARGUMENT);
  }
  Ok(unsafe { std::slice::from_raw_parts(pointer, length as usize) })
}

unsafe fn plugin<'a>(instance: Instance) -> Result<&'a mut Plugin, Status> {
  if instance.is_null() {
    return Err(INVALID_ARGUMENT);
  }
  Ok(unsafe { &mut *(instance as *mut Plugin) })
}

fn activation(hello: &[u8]) -> Result<String, Status> {
  let Value::Map(fields) = plugin_protocol::decode(hello).map_err(|_| INVALID_ARGUMENT)? else {
    return Err(INVALID_ARGUMENT);
  };
  let Some(Value::String(expected)) = fields.get("activationId") else {
    return Err(INVALID_ARGUMENT);
  };
  let envelope = Envelope::decode(hello, expected).map_err(|_| INVALID_ARGUMENT)?;
  let hello = Hello::decode(&envelope).map_err(|_| INVALID_ARGUMENT)?;
  Ok(hello.identity().activation_id().to_owned())
}

pub(crate) unsafe fn create_with(
  host: *const HostApi,
  hello: *const u8,
  length: u32,
  output: *mut Instance,
  spawn: Spawn,
) -> Status {
  if output.is_null() {
    return INVALID_ARGUMENT;
  }
  unsafe { *output = std::ptr::null_mut() };
  guard(|| {
    if host.is_null() {
      return Err(INVALID_ARGUMENT);
    }
    // Copy the callback; the table itself is only borrowed for this call.
    let host = unsafe { &*host };
    if host.abi_version != 1
      || host.struct_size < std::mem::size_of::<HostApi>() as u32
      || host.host_ctx.is_null()
    {
      return Err(INVALID_ARGUMENT);
    }
    let wake = host.wake.ok_or(INVALID_ARGUMENT)?;
    let activation = activation(unsafe { bytes(hello, length)? })?;
    let plugin = Plugin::new(
      activation,
      Box::new(HostWake {
        context: host.host_ctx,
        wake,
      }),
      Arc::new(SystemClock::default()),
      spawn,
    );
    unsafe { *output = Box::into_raw(Box::new(plugin)).cast() };
    Ok(OK)
  })
}

unsafe extern "C" fn create(
  host: *const HostApi,
  hello: *const u8,
  length: u32,
  output: *mut Instance,
) -> Status {
  unsafe { create_with(host, hello, length, output, Box::new(spawn_system)) }
}

unsafe extern "C" fn submit(instance: Instance, input: *const u8, length: u32) -> Status {
  guard(|| {
    let plugin = unsafe { plugin(instance)? };
    let activation = plugin.shared.outbox.activation().to_owned();
    let message = Envelope::decode(unsafe { bytes(input, length)? }, &activation)
      .map_err(|_| INVALID_ARGUMENT)?;
    plugin.submit(&message);
    Ok(OK)
  })
}

unsafe extern "C" fn poll(
  instance: Instance,
  buffer: *mut u8,
  capacity: u32,
  length: *mut u32,
) -> Status {
  if length.is_null() {
    return INVALID_ARGUMENT;
  }
  unsafe { *length = 0 };
  guard(|| {
    let plugin = unsafe { plugin(instance)? };
    // Checked before taking a message, which an invalid buffer would otherwise lose.
    if capacity > 0 && buffer.is_null() {
      return Err(INVALID_ARGUMENT);
    }
    match plugin.poll(capacity as usize) {
      Poll::Empty => Ok(EMPTY),
      Poll::NeedBuffer(needed) => {
        unsafe { *length = needed as u32 };
        Ok(NEED_BUFFER)
      }
      Poll::Message(message) => {
        unsafe {
          std::ptr::copy_nonoverlapping(message.as_ptr(), buffer, message.len());
          *length = message.len() as u32;
        }
        Ok(OK)
      }
    }
  })
}

unsafe extern "C" fn request_stop(instance: Instance) -> Status {
  guard(|| {
    unsafe { plugin(instance)? }.stop();
    Ok(OK)
  })
}

unsafe extern "C" fn destroy(instance: Instance) -> Status {
  guard(|| {
    let plugin = unsafe { plugin(instance)? };
    if !plugin.finished() {
      return Err(INTERNAL_ERROR);
    }
    plugin.join();
    drop(unsafe { Box::from_raw(instance as *mut Plugin) });
    Ok(OK)
  })
}

pub static API: PluginApi = PluginApi {
  abi_version: 1,
  struct_size: std::mem::size_of::<PluginApi>() as u32,
  create: Some(create),
  submit: Some(submit),
  poll: Some(poll),
  request_stop: Some(request_stop),
  destroy: Some(destroy),
};

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    value::{as_u64, field, map, number, text},
    worker::tests::FakeReader,
  };
  use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
  };

  unsafe extern "C" fn count_wake(context: *mut c_void) {
    unsafe { &*(context as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
  }

  fn encode(kind: &str, fields: Vec<(&str, Value)>) -> Vec<u8> {
    let mut message: BTreeMap<String, Value> = fields
      .into_iter()
      .map(|(key, value)| (key.to_owned(), value))
      .collect();
    message.insert("protocol".into(), Value::Number(1.0));
    message.insert("activationId".into(), text("fixture"));
    message.insert("kind".into(), text(kind));
    plugin_protocol::encode(&Value::Map(message)).unwrap()
  }

  fn hello() -> Vec<u8> {
    encode(
      "hello",
      vec![
        ("apiVersion", text("1.0.0")),
        (
          "identity",
          map([
            ("id", text("ffcafe.ping")),
            ("version", text("0.1.0")),
            ("activationId", text("fixture")),
            ("mode", text("native")),
            ("environment", text("development")),
          ]),
        ),
      ],
    )
  }

  fn fake_spawn() -> Spawn {
    Box::new(|shared, clock| {
      std::thread::Builder::new()
        .spawn(move || Worker::new(shared, FakeReader::default(), clock).run())
    })
  }

  struct Host {
    count: Box<AtomicUsize>,
    instance: Instance,
  }

  impl Host {
    fn start() -> Self {
      let count = Box::new(AtomicUsize::new(0));
      let api = HostApi {
        abi_version: 1,
        struct_size: 24,
        host_ctx: (&*count as *const AtomicUsize).cast_mut().cast(),
        wake: Some(count_wake),
      };
      let hello = hello();
      let mut instance = std::ptr::null_mut();
      assert_eq!(
        unsafe {
          create_with(
            &api,
            hello.as_ptr(),
            hello.len() as u32,
            &mut instance,
            fake_spawn(),
          )
        },
        OK
      );
      Self { count, instance }
    }

    fn next(&self) -> Option<Envelope> {
      let mut length = 0;
      match unsafe { poll(self.instance, std::ptr::null_mut(), 0, &mut length) } {
        EMPTY => return None,
        status => assert_eq!(status, NEED_BUFFER),
      }
      let mut buffer = vec![0; length as usize];
      assert_eq!(
        unsafe { poll(self.instance, buffer.as_mut_ptr(), length, &mut length) },
        OK
      );
      Some(Envelope::decode(&buffer, "fixture").unwrap())
    }

    fn all(&self) -> Vec<Envelope> {
      std::iter::from_fn(|| self.next()).collect()
    }

    fn send(&self, kind: &str, fields: Vec<(&str, Value)>) {
      let bytes = encode(kind, fields);
      assert_eq!(
        unsafe { submit(self.instance, bytes.as_ptr(), bytes.len() as u32) },
        OK
      );
    }

    fn answer(&self, id: u64) {
      self.send(
        "response",
        vec![
          ("id", number(id as f64)),
          ("ok", Value::Bool(true)),
          ("value", Value::Null),
        ],
      );
    }
  }

  /// Answers every startup request, leaving `ready` queued.
  fn start_up(host: &Host) {
    for message in host.all() {
      let id = as_u64(field(message.fields(), "id")).unwrap();
      if message.kind() == "subscribe" {
        host.send(
          "subscribed",
          vec![("id", number(id as f64)), ("subscriptionId", text("s"))],
        );
      } else {
        host.answer(id);
      }
    }
    for message in host.all() {
      host.answer(as_u64(field(message.fields(), "id")).unwrap());
    }
  }

  #[test]
  fn stopping_with_ready_unread_never_sends_ready() {
    let host = Host::start();
    start_up(&host);
    assert_eq!(unsafe { request_stop(host.instance) }, OK);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut kinds = Vec::new();
    while !kinds.iter().any(|kind| kind == "stopped") {
      assert!(Instant::now() < deadline, "no stopped");
      kinds.extend(host.all().iter().map(|message| message.kind().to_owned()));
      std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!kinds.iter().any(|kind| kind == "ready"), "{kinds:?}");
    assert_eq!(unsafe { destroy(host.instance) }, OK);
  }

  #[test]
  fn poll_with_a_null_buffer_keeps_the_message() {
    let host = Host::start();
    let mut length = 0;
    assert_eq!(
      unsafe { poll(host.instance, std::ptr::null_mut(), 4096, &mut length) },
      INVALID_ARGUMENT
    );
    assert_eq!(as_u64(field(host.next().unwrap().fields(), "id")), Some(0));
    host.all();
    stop_and_destroy(host);
  }

  #[test]
  fn startup_ids_increase_and_ready_follows_all_answers() {
    let host = Host::start();
    let first = host.all();
    let ids: Vec<u64> = first
      .iter()
      .map(|message| as_u64(field(message.fields(), "id")).unwrap())
      .collect();
    assert_eq!(ids, [0, 1, 2, 3, 4, 5]);
    assert!(host.count.load(Ordering::SeqCst) >= first.len());
    for id in 0..5 {
      host.answer(id);
    }
    host.send(
      "subscribed",
      vec![("id", number(5.0)), ("subscriptionId", text("s"))],
    );
    let views: Vec<u64> = host
      .all()
      .iter()
      .map(|message| as_u64(field(message.fields(), "id")).unwrap())
      .collect();
    assert_eq!(views, [6, 7, 8]);
    for id in 6..9 {
      host.answer(id);
    }
    assert_eq!(host.next().unwrap().kind(), "ready");
    stop_and_destroy(host);
  }

  fn stop_and_destroy(host: Host) {
    let started = Instant::now();
    assert_eq!(unsafe { request_stop(host.instance) }, OK);
    assert!(started.elapsed() < Duration::from_millis(100));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
      if host.all().iter().any(|message| message.kind() == "stopped") {
        break;
      }
      assert!(Instant::now() < deadline, "no stopped");
      std::thread::sleep(Duration::from_millis(5));
    }
    let wakes = host.count.load(Ordering::SeqCst);
    let started = Instant::now();
    assert_eq!(unsafe { destroy(host.instance) }, OK);
    assert!(started.elapsed() < Duration::from_millis(100));
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(host.count.load(Ordering::SeqCst), wakes);
  }

  #[test]
  fn stopping_before_ready_stops_at_once() {
    let host = Host::start();
    host.all();
    stop_and_destroy(host);
  }

  #[test]
  fn a_failed_startup_request_sends_stopped_without_ready() {
    let host = Host::start();
    host.all();
    host.send(
      "response",
      vec![
        ("id", number(1.0)),
        ("ok", Value::Bool(false)),
        (
          "error",
          map([
            ("code", text("invalid_argument")),
            ("message", text("x")),
            ("retryable", Value::Bool(false)),
          ]),
        ),
      ],
    );
    let kinds: Vec<String> = host
      .all()
      .iter()
      .map(|message| message.kind().to_owned())
      .collect();
    assert_eq!(kinds, ["request", "stopped"]);
    assert_eq!(unsafe { request_stop(host.instance) }, OK);
    assert_eq!(unsafe { destroy(host.instance) }, OK);
  }

  #[test]
  fn rejects_bad_arguments() {
    let mut length = 0;
    assert_eq!(
      unsafe { poll(std::ptr::null_mut(), std::ptr::null_mut(), 0, &mut length) },
      INVALID_ARGUMENT
    );
    assert_eq!(
      unsafe { submit(std::ptr::null_mut(), std::ptr::null(), 0) },
      INVALID_ARGUMENT
    );
    let mut instance = std::ptr::null_mut();
    assert_eq!(
      unsafe { create(std::ptr::null(), std::ptr::null(), 0, &mut instance) },
      INVALID_ARGUMENT
    );
    assert!(instance.is_null());
  }
}

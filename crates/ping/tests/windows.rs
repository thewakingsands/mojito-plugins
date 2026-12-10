//! Runs the whole Windows reading path against a child process that stands in for the game, with an unelevated
//! test process.
#![cfg(windows)]
use mojito_ping::{
  handles::State,
  reader::{Options, TcpReader},
  status::Method,
  tcp::Connection,
  win::WindowsReader,
};
use std::{
  io::{BufRead, BufReader, Write},
  net::SocketAddrV4,
  process::{Child, Command, Stdio},
  sync::{Arc, atomic::AtomicBool},
  time::{Duration, Instant},
};

struct Holder {
  child: Child,
  output: BufReader<std::process::ChildStdout>,
}

impl Drop for Holder {
  fn drop(&mut self) {
    let _ = self.child.kill();
    let _ = self.child.wait();
  }
}

impl Holder {
  fn line(&mut self) -> String {
    let mut line = String::new();
    self.output.read_line(&mut line).unwrap();
    line.trim().to_owned()
  }
}

#[test]
fn reads_the_sockets_of_another_process() {
  let mut child = Command::new(env!("CARGO_BIN_EXE_ping-test-holder"))
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
  let output = BufReader::new(child.stdout.take().unwrap());
  let mut holder = Holder { child, output };
  let line = holder.line();
  let fields: Vec<&str> = line.split(' ').collect();
  let endpoint = |index: usize| fields[index].parse::<SocketAddrV4>().unwrap();
  let connections = [
    Connection {
      local: endpoint(0),
      remote: endpoint(1),
    },
    Connection {
      local: endpoint(2),
      remote: endpoint(3),
    },
  ];
  let handle = |index: usize| fields[index].parse::<u64>().unwrap();
  let (udp, listener, pipe) = (handle(4), handle(5), handle(6));

  let mut reader = WindowsReader::new(Options {
    keep_loopback: true,
    ..Options::default()
  });
  let environment = reader.prepare();
  assert_eq!(environment.method, Method::SioTcpInfo);
  let pid = holder.child.id();

  let started = Instant::now();
  let reading = reader.read(pid);
  // The blocked pipe costs one query timeout, not a hung thread.
  assert!(
    started.elapsed() < Duration::from_secs(5),
    "{:?}",
    started.elapsed()
  );
  for connection in connections {
    assert!(
      reading.connections.contains(&connection),
      "{connection:?} not listed"
    );
    let stats = reading
      .stats
      .iter()
      .find(|(read, _)| *read == connection)
      .map(|(_, stats)| *stats);
    assert!(
      stats.is_some(),
      "{connection:?} not read: {:?}",
      reading.stats
    );
  }
  assert!(!reading.denied);
  assert_eq!(reader.handle_state(udp), Some(State::NotSocket));
  assert_eq!(reader.handle_state(listener), Some(State::NotSocket));
  assert_eq!(reader.handle_state(pipe), Some(State::Stuck));

  // A second refresh asks only about the known sockets and still reads them.
  let reading = reader.read(pid);
  assert_eq!(
    connections
      .iter()
      .filter(|connection| reading.stats.iter().any(|(read, _)| read == *connection))
      .count(),
    2
  );

  // The holder's connections still work after their duplicates were queried and closed.
  writeln!(holder.child.stdin.as_mut().unwrap(), "send").unwrap();
  assert_eq!(holder.line(), "ok");
  reader.finish();

  // A reader that is stopping does not spend a query timeout on the blocked pipe.
  let mut stopping = WindowsReader::new(Options {
    keep_loopback: true,
    cancel: Arc::new(AtomicBool::new(true)),
  });
  stopping.prepare();
  let started = Instant::now();
  stopping.read(pid);
  assert!(
    started.elapsed() < Duration::from_millis(150),
    "{:?}",
    started.elapsed()
  );
  assert_eq!(stopping.handle_state(pipe), Some(State::Unconfirmed));
  stopping.finish();
}

#[test]
fn lists_installed_fonts() {
  let fonts = mojito_ping::fonts::installed();
  assert!(fonts.iter().any(|name| name == "Arial"), "{fonts:?}");
  assert!(!fonts.iter().any(|name| name.starts_with('@')));
}

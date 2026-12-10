//! A stand-in for the game in the Windows integration test. It creates and keeps two loopback TCP connections, a
//! UDP socket, a listening socket and a synchronous pipe that another thread is blocked reading, then prints their
//! addresses and handle values on one line. Each line it reads afterwards makes it send a byte over both
//! connections and print whether they arrived.
#[cfg(windows)]
fn main() {
  use std::{
    fs::File,
    io::{BufRead, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    os::windows::io::{AsRawSocket, FromRawHandle},
  };
  use windows_sys::Win32::System::Pipes::CreatePipe;

  let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
  let address = listener.local_addr().unwrap();
  let mut pairs = Vec::new();
  for _ in 0..2 {
    let client = TcpStream::connect(address).unwrap();
    let (server, _) = listener.accept().unwrap();
    pairs.push((client, server));
  }
  let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();

  let (mut read, mut write) = (std::ptr::null_mut(), std::ptr::null_mut());
  assert_ne!(
    unsafe { CreatePipe(&mut read, &mut write, std::ptr::null(), 0) },
    0
  );
  let pipe = read as u64;
  let mut reader = unsafe { File::from_raw_handle(read) };
  std::thread::spawn(move || {
    let mut byte = [0];
    let _ = reader.read(&mut byte);
  });

  let mut out = std::io::stdout().lock();
  let ends: Vec<String> = pairs
    .iter()
    .map(|(client, _)| {
      format!(
        "{} {}",
        client.local_addr().unwrap(),
        client.peer_addr().unwrap()
      )
    })
    .collect();
  writeln!(
    out,
    "{} {} {} {} {}",
    ends.join(" "),
    udp.as_raw_socket(),
    listener.as_raw_socket(),
    pipe,
    write as u64,
  )
  .unwrap();
  out.flush().unwrap();

  for line in std::io::stdin().lock().lines() {
    if line.is_err() {
      break;
    }
    let ok = pairs.iter_mut().all(|(client, server)| {
      let mut byte = [0];
      client.write_all(b"x").is_ok() && server.read_exact(&mut byte).is_ok() && byte == *b"x"
    });
    writeln!(out, "{}", if ok { "ok" } else { "failed" }).unwrap();
    out.flush().unwrap();
  }
}

#[cfg(not(windows))]
fn main() {}

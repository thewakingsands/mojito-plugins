//! The query thread, which touches the game's duplicated handles so the polling thread never does.
//!
//! A query on a duplicate of a synchronous pipe that another thread is blocked reading waits as long as that read,
//! and `CancelSynchronousIo` cannot end it. Each handle therefore gets a fixed time; a thread that misses it is
//! abandoned and the rest of the batch goes to a new one. An abandoned thread owns nothing of the plugin's: it holds its own
//! duplicate of the game process handle and exits when it finds its result channel closed.
use crate::{
  handles::{Close, HandleQuery, Outcome, close_after_ioctl, needs_close_handle},
  win::{file, sio},
};
use std::{
  sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, RecvTimeoutError, Sender, channel},
  },
  thread,
  time::Duration,
};
use windows_sys::Win32::{
  Foundation::{CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE},
  Networking::WinSock::{SOCKET, SOCKET_ERROR, WSAGetLastError, closesocket},
  System::Threading::GetCurrentProcess,
};

pub const TIMEOUT: Duration = Duration::from_millis(200);

/// A handle owned by this process. Raw handles are plain values, so moving one between threads is sound.
struct Owned(HANDLE);
unsafe impl Send for Owned {}

impl Drop for Owned {
  fn drop(&mut self) {
    unsafe { CloseHandle(self.0) };
  }
}

fn duplicate(source: HANDLE, handle: HANDLE) -> Option<Owned> {
  let mut copy = std::ptr::null_mut();
  let current = unsafe { GetCurrentProcess() };
  let ok = unsafe {
    DuplicateHandle(
      source,
      handle,
      current,
      &mut copy,
      0,
      0,
      DUPLICATE_SAME_ACCESS,
    )
  };
  (ok != 0).then_some(Owned(copy))
}

fn close(copy: HANDLE, ioctl_error: Option<i32>) {
  if close_after_ioctl(ioctl_error) == Close::CloseSocket {
    let status = unsafe { closesocket(copy as SOCKET) };
    let error = (status == SOCKET_ERROR).then(|| unsafe { WSAGetLastError() });
    if !needs_close_handle(error) {
      return;
    }
  }
  unsafe { CloseHandle(copy) };
}

/// Only `WSAIoctl(SIO_TCP_INFO)`, `getsockname`, `getpeername` and the close are called: nothing that changes the
/// connection. Closing the duplicate leaves the game's own handle and connection alone.
fn probe(process: HANDLE, handle: u64) -> Outcome {
  let Some(copy) = duplicate(process, handle as HANDLE) else {
    return Outcome::Failed;
  };
  // Sockets are overlapped files of the socket driver. Anything else is never shown to Winsock, which would block
  // the whole process on a busy synchronous pipe; `synchronous` itself may block, but only this thread.
  if file::device_type(copy.0) != Some(file::FILE_DEVICE_NAMED_PIPE)
    || file::synchronous(copy.0) != Some(false)
  {
    return Outcome::NotSocket;
  }
  let copy = std::mem::ManuallyDrop::new(copy);
  let socket = copy.0 as SOCKET;
  let (outcome, error) = match sio::tcp_info(socket) {
    Ok(info) => (
      Outcome::Socket {
        local: sio::local(socket),
        remote: sio::remote(socket),
        stats: sio::stats(&info),
      },
      None,
    ),
    Err(error) => (Outcome::NotSocket, Some(error)),
  };
  close(copy.0, error);
  outcome
}

struct Batch {
  process: Owned,
  handles: Vec<u64>,
}

struct Worker {
  requests: Sender<Batch>,
  results: Receiver<(u64, Outcome)>,
}

fn spawn() -> Option<Worker> {
  let (requests, incoming) = channel::<Batch>();
  let (outgoing, results) = channel();
  thread::Builder::new()
    .name("ping-query".into())
    .spawn(move || {
      for batch in incoming {
        for handle in batch.handles {
          if outgoing
            .send((handle, probe(batch.process.0, handle)))
            .is_err()
          {
            return;
          }
        }
      }
    })
    .ok()?;
  Some(Worker { requests, results })
}

#[derive(Default)]
pub struct QueryThread {
  worker: Option<Worker>,
}

impl QueryThread {
  /// Queries `handles` of the process `process`, which must allow `PROCESS_DUP_HANDLE`. Once `cancel` is set, the
  /// handles not yet answered count as failed, so a batch of busy pipes cannot delay stopping by 200 ms each.
  pub fn run(
    &mut self,
    process: HANDLE,
    handles: &[u64],
    timeout: Duration,
    cancel: &AtomicBool,
  ) -> Vec<(u64, Outcome)> {
    let mut results = Vec::with_capacity(handles.len());
    let mut rest = handles;
    while !rest.is_empty() {
      if cancel.load(Ordering::SeqCst) {
        results.extend(rest.iter().map(|handle| (*handle, Outcome::Failed)));
        break;
      }
      let current = unsafe { GetCurrentProcess() };
      let (Some(copy), Some(worker)) = (
        duplicate(current, process),
        self.worker.take().or_else(spawn),
      ) else {
        results.extend(rest.iter().map(|handle| (*handle, Outcome::Failed)));
        break;
      };
      if worker
        .requests
        .send(Batch {
          process: copy,
          handles: rest.to_vec(),
        })
        .is_err()
      {
        continue;
      }
      let mut done = 0;
      // Set when the worker missed its time or went away.
      let mut lost = false;
      while done < rest.len() && !cancel.load(Ordering::SeqCst) {
        match worker.results.recv_timeout(timeout) {
          Ok(result) => {
            results.push(result);
            done += 1;
          }
          Err(RecvTimeoutError::Timeout) => {
            results.push((rest[done], Outcome::Stuck));
            done += 1;
            lost = true;
            break;
          }
          Err(RecvTimeoutError::Disconnected) => {
            results.extend(rest[done..].iter().map(|handle| (*handle, Outcome::Failed)));
            done = rest.len();
            lost = true;
            break;
          }
        }
      }
      // A cancelled batch leaves results behind on its worker, which therefore is not reused either.
      if !lost && done == rest.len() {
        self.worker = Some(worker);
      }
      rest = &rest[done..];
    }
    results
  }
}

/// Binds the query thread to the current game process for one refresh.
pub struct ProcessQuery<'a> {
  pub thread: &'a mut QueryThread,
  pub process: HANDLE,
  pub timeout: Duration,
  pub cancel: &'a AtomicBool,
}

impl HandleQuery for ProcessQuery<'_> {
  fn query(&mut self, handles: &[u64]) -> Vec<(u64, Outcome)> {
    if handles.is_empty() {
      return Vec::new();
    }
    self
      .thread
      .run(self.process, handles, self.timeout, self.cancel)
  }
}

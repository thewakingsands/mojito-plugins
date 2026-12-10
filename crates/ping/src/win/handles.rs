//! The system-wide handle list.
use windows_sys::Wdk::System::SystemInformation::{
  NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS,
};

const SYSTEM_EXTENDED_HANDLE_INFORMATION: SYSTEM_INFORMATION_CLASS = 64;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
/// Beyond this the list is not read at all; a real system stays far below it.
const MAX_BUFFER: usize = 512 * 1024 * 1024;

#[repr(C)]
struct Entry {
  object: usize,
  process: usize,
  handle: usize,
  access: u32,
  back_trace: u16,
  object_type: u16,
  attributes: u32,
  reserved: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
  pub pid: u32,
  pub value: u64,
  pub object_type: u16,
}

/// Reads the list into `buffer`, which is kept between calls to avoid growing it every time.
pub fn list(buffer: &mut Vec<usize>) -> Option<Vec<Handle>> {
  if buffer.is_empty() {
    buffer.resize(1024 * 1024 / size_of::<usize>(), 0);
  }
  loop {
    let bytes = buffer.len() * size_of::<usize>();
    let mut needed = 0;
    let status = unsafe {
      NtQuerySystemInformation(
        SYSTEM_EXTENDED_HANDLE_INFORMATION,
        buffer.as_mut_ptr().cast(),
        bytes as u32,
        &mut needed,
      )
    };
    if status == STATUS_INFO_LENGTH_MISMATCH {
      let next = (bytes * 2).max(needed as usize + 64 * 1024);
      if next > MAX_BUFFER {
        return None;
      }
      buffer.resize(next.div_ceil(size_of::<usize>()), 0);
      continue;
    }
    if status < 0 {
      return None;
    }
    break;
  }
  // `SYSTEM_HANDLE_INFORMATION_EX`: a count and a reserved word, then the entries.
  let count = buffer[0];
  let capacity = (buffer.len() - 2) * size_of::<usize>() / size_of::<Entry>();
  let first = unsafe { buffer.as_ptr().add(2) } as *const Entry;
  Some(
    (0..count.min(capacity))
      .map(|index| {
        let entry = unsafe { &*first.add(index) };
        Handle {
          pid: entry.process as u32,
          value: entry.handle as u64,
          object_type: entry.object_type,
        }
      })
      .collect(),
  )
}

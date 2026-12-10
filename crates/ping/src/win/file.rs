//! What kind of file a handle is, asked of the I/O manager without involving Winsock.
//!
//! Winsock must not see a handle that may block: while it takes in an unknown handle it holds a lock of its own, so
//! one call stuck on a busy synchronous pipe would hold up every later Winsock call in the process, not just the
//! thread that made it.
use windows_sys::Win32::Foundation::HANDLE;

/// AFD, the socket driver, reports the same device type as named pipes.
pub(super) const FILE_DEVICE_NAMED_PIPE: u32 = 0x11;
const FILE_FS_DEVICE_INFORMATION: u32 = 4;
const FILE_MODE_INFORMATION: u32 = 16;
const FILE_SYNCHRONOUS_IO_ALERT: u32 = 0x10;
const FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x20;

#[repr(C)]
struct IoStatusBlock {
  status: usize,
  information: usize,
}

#[link(name = "ntdll")]
unsafe extern "system" {
  fn NtQueryVolumeInformationFile(
    file: HANDLE,
    status: *mut IoStatusBlock,
    information: *mut core::ffi::c_void,
    length: u32,
    class: u32,
  ) -> i32;
  fn NtQueryInformationFile(
    file: HANDLE,
    status: *mut IoStatusBlock,
    information: *mut core::ffi::c_void,
    length: u32,
    class: u32,
  ) -> i32;
}

/// The device type. The I/O manager answers this itself, so it returns at once even for a busy pipe.
pub(super) fn device_type(file: HANDLE) -> Option<u32> {
  let mut status = IoStatusBlock {
    status: 0,
    information: 0,
  };
  // `FILE_FS_DEVICE_INFORMATION`: device type and characteristics.
  let mut information = [0u32; 2];
  let result = unsafe {
    NtQueryVolumeInformationFile(
      file,
      &mut status,
      information.as_mut_ptr().cast(),
      size_of_val(&information) as u32,
      FILE_FS_DEVICE_INFORMATION,
    )
  };
  (result >= 0).then_some(information[0])
}

/// Whether the file was opened for synchronous I/O. Sockets are overlapped. For a synchronous file another thread is
/// blocked on, this call waits for that thread, so it only runs on the query thread.
pub(super) fn synchronous(file: HANDLE) -> Option<bool> {
  let mut status = IoStatusBlock {
    status: 0,
    information: 0,
  };
  let mut mode = 0u32;
  let result = unsafe {
    NtQueryInformationFile(
      file,
      &mut status,
      (&mut mode as *mut u32).cast(),
      size_of::<u32>() as u32,
      FILE_MODE_INFORMATION,
    )
  };
  (result >= 0).then_some(mode & (FILE_SYNCHRONOUS_IO_ALERT | FILE_SYNCHRONOUS_IO_NONALERT) != 0)
}

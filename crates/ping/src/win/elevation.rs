//! Whether processes run as administrator, by the same token check the host uses.
use crate::reader::GameRights;
use windows_sys::Win32::{
  Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE, INVALID_HANDLE_VALUE},
  Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
  System::{
    Diagnostics::ToolHelp::{
      CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
      TH32CS_SNAPPROCESS,
    },
    Threading::{
      GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    },
  },
};

const GAME: &str = "ffxiv_dx11.exe";

fn denied() -> GameRights {
  if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
    GameRights::AccessDenied
  } else {
    GameRights::Unknown
  }
}

fn token_elevated(process: HANDLE) -> GameRights {
  let mut token = std::ptr::null_mut();
  if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
    return denied();
  }
  let mut elevation = TOKEN_ELEVATION::default();
  let mut length = 0;
  let ok = unsafe {
    GetTokenInformation(
      token,
      TokenElevation,
      (&mut elevation as *mut TOKEN_ELEVATION).cast(),
      size_of::<TOKEN_ELEVATION>() as u32,
      &mut length,
    )
  };
  unsafe { CloseHandle(token) };
  match (ok != 0, elevation.TokenIsElevated != 0) {
    (false, _) => GameRights::Unknown,
    (true, true) => GameRights::Elevated,
    (true, false) => GameRights::NotElevated,
  }
}

pub fn current_elevated() -> bool {
  token_elevated(unsafe { GetCurrentProcess() }) == GameRights::Elevated
}

fn process_rights(pid: u32) -> GameRights {
  let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
  if process.is_null() {
    return denied();
  }
  let rights = token_elevated(process);
  unsafe { CloseHandle(process) };
  rights
}

/// The rights of every running game process.
pub fn games() -> Vec<GameRights> {
  let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
  if snapshot == INVALID_HANDLE_VALUE {
    return Vec::new();
  }
  let mut entry = PROCESSENTRY32W {
    dwSize: size_of::<PROCESSENTRY32W>() as u32,
    ..Default::default()
  };
  let mut result = Vec::new();
  let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
  while more {
    let length = entry
      .szExeFile
      .iter()
      .position(|unit| *unit == 0)
      .unwrap_or(entry.szExeFile.len());
    if String::from_utf16_lossy(&entry.szExeFile[..length]).eq_ignore_ascii_case(GAME) {
      result.push(process_rights(entry.th32ProcessID));
    }
    more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
  }
  unsafe { CloseHandle(snapshot) };
  result
}

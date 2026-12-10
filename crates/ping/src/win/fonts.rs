//! Listing font families through GDI.
use windows_sys::Win32::Graphics::Gdi::{
  DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW,
};

unsafe extern "system" fn collect(
  font: *const LOGFONTW,
  _metric: *const TEXTMETRICW,
  _kind: u32,
  names: isize,
) -> i32 {
  let names = unsafe { &mut *(names as *mut Vec<String>) };
  let face = unsafe { &(*font).lfFaceName };
  let length = face
    .iter()
    .position(|&unit| unit == 0)
    .unwrap_or(face.len());
  names.push(String::from_utf16_lossy(&face[..length]));
  1
}

/// Every family name GDI reports, once per character set it supports.
pub fn families() -> Vec<String> {
  let mut names: Vec<String> = Vec::new();
  let dc = unsafe { GetDC(std::ptr::null_mut()) };
  if dc.is_null() {
    return names;
  }
  // An empty face name with `DEFAULT_CHARSET` enumerates every family.
  let font = LOGFONTW {
    lfCharSet: DEFAULT_CHARSET,
    ..unsafe { std::mem::zeroed() }
  };
  unsafe {
    EnumFontFamiliesExW(
      dc,
      &font,
      Some(collect),
      &mut names as *mut Vec<String> as isize,
      0,
    );
    ReleaseDC(std::ptr::null_mut(), dc);
  }
  names
}

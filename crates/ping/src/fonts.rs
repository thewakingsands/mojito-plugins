//! The font families installed on the system, for the settings page's font list.

/// The installed font family names, sorted and without duplicates. Empty outside Windows.
pub fn installed() -> Vec<String> {
  #[cfg(windows)]
  let names = crate::win::fonts::families();
  #[cfg(not(windows))]
  let names = Vec::new();
  tidy(names)
}

/// GDI lists a family once per character set, and vertical variants under a name starting with `@`.
fn tidy(mut names: Vec<String>) -> Vec<String> {
  names.retain(|name| !name.is_empty() && !name.starts_with('@'));
  names.sort();
  names.dedup();
  names
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn drops_duplicates_and_vertical_fonts() {
    let names = ["微软雅黑", "Arial", "@微软雅黑", "Consolas", "Arial", ""]
      .map(String::from)
      .to_vec();
    assert_eq!(tidy(names), ["Arial", "Consolas", "微软雅黑"]);
  }
}

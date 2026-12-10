//! The user's settings, stored under the `config` key `settings`.
use crate::value::{as_bool, as_f64, as_str, get, map, number, text};
use plugin_protocol::Value;

pub const MAX_TEXT_CHARS: usize = 200;
pub const INTERVAL_SECONDS: std::ops::RangeInclusive<u32> = 1..=10;
pub const FONT_SIZE: std::ops::RangeInclusive<u32> = 12..=72;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
  pub template: String,
  pub empty_text: String,
  pub interval_seconds: u32,
  pub use_ping_packets: bool,
  pub font_size: u32,
}

impl Default for Settings {
  fn default() -> Self {
    Self {
      template: "延迟 {ping_ms_na}，丢包 {lost}".into(),
      empty_text: "暂无延迟数据".into(),
      interval_seconds: 3,
      use_ping_packets: true,
      font_size: 20,
    }
  }
}

fn template(value: Option<&Value>) -> Result<String, &'static str> {
  match as_str(value) {
    Some(text) if !text.is_empty() && text.chars().count() <= MAX_TEXT_CHARS => Ok(text.to_owned()),
    _ => Err("显示文本不能为空，最长 200 个字符"),
  }
}

fn empty_text(value: Option<&Value>) -> Result<String, &'static str> {
  match as_str(value) {
    Some(text) if text.chars().count() <= MAX_TEXT_CHARS => Ok(text.to_owned()),
    _ => Err("无数据文本最长 200 个字符"),
  }
}

fn integer(value: Option<&Value>, range: &std::ops::RangeInclusive<u32>) -> Option<u32> {
  let number = as_f64(value)?;
  (number.fract() == 0.0 && number >= *range.start() as f64 && number <= *range.end() as f64)
    .then_some(number as u32)
}

fn interval(value: Option<&Value>) -> Result<u32, &'static str> {
  integer(value, &INTERVAL_SECONDS).ok_or("刷新间隔必须是 1 到 10 之间的整数")
}

fn font_size(value: Option<&Value>) -> Result<u32, &'static str> {
  integer(value, &FONT_SIZE).ok_or("字体大小必须是 12 到 72 之间的整数")
}

fn use_ping_packets(value: Option<&Value>) -> Result<bool, &'static str> {
  as_bool(value).ok_or("使用游戏 Ping 包必须是开或关")
}

impl Settings {
  /// Reads stored settings; a missing or invalid field takes its default.
  pub fn from_stored(value: &Value) -> Self {
    let defaults = Self::default();
    Self {
      template: template(get(value, "template")).unwrap_or(defaults.template),
      empty_text: empty_text(get(value, "emptyText")).unwrap_or(defaults.empty_text),
      interval_seconds: interval(get(value, "intervalSeconds"))
        .unwrap_or(defaults.interval_seconds),
      use_ping_packets: use_ping_packets(get(value, "usePingPackets"))
        .unwrap_or(defaults.use_ping_packets),
      font_size: font_size(get(value, "fontSize")).unwrap_or(defaults.font_size),
    }
  }

  /// Validates settings sent by the settings page. The error names the first invalid field, in Chinese, for the page
  /// to show.
  pub fn parse(value: &Value) -> Result<Self, &'static str> {
    if !matches!(value, Value::Map(_)) {
      return Err("设置格式不正确");
    }
    Ok(Self {
      template: template(get(value, "template"))?,
      empty_text: empty_text(get(value, "emptyText"))?,
      interval_seconds: interval(get(value, "intervalSeconds"))?,
      use_ping_packets: use_ping_packets(get(value, "usePingPackets"))?,
      font_size: font_size(get(value, "fontSize"))?,
    })
  }

  pub fn to_value(&self) -> Value {
    map([
      ("template", text(&self.template)),
      ("emptyText", text(&self.empty_text)),
      ("intervalSeconds", number(self.interval_seconds as f64)),
      ("usePingPackets", Value::Bool(self.use_ping_packets)),
      ("fontSize", number(self.font_size as f64)),
    ])
  }
}

/// Entries for the host's settings search; the IDs match the settings page's `data-preference` attributes.
pub fn preference_items() -> Value {
  let item = |id: &str, title: &str, description: &str| {
    map([
      ("id", text(id)),
      ("title", text(title)),
      ("description", text(description)),
    ])
  };
  Value::Array(vec![
    item(
      "template",
      "显示文本",
      "悬浮窗显示的文本，可使用 {ping}、{ping_ms_na}、{lost}、{server_ip}、{local_ip}",
    ),
    item("empty-text", "无数据文本", "没有连接到游戏时显示的文本"),
    item("interval", "刷新间隔", "读取延迟和丢包率的间隔"),
    item(
      "ping-packets",
      "使用游戏 Ping 包",
      "用游戏的 Ping 包测量延迟",
    ),
    item("font-size", "字体大小", "悬浮窗文字的大小"),
  ])
}

#[cfg(test)]
mod tests {
  use super::*;

  fn with(patch: &[(&str, Value)]) -> Value {
    let Value::Map(mut fields) = Settings::default().to_value() else {
      unreachable!()
    };
    for (key, value) in patch {
      fields.insert((*key).into(), value.clone());
    }
    Value::Map(fields)
  }

  #[test]
  fn defaults_round_trip() {
    let defaults = Settings::default();
    assert_eq!(defaults.template, "延迟 {ping_ms_na}，丢包 {lost}");
    assert_eq!(defaults.empty_text, "暂无延迟数据");
    assert_eq!(defaults.interval_seconds, 3);
    assert!(defaults.use_ping_packets);
    assert_eq!(defaults.font_size, 20);
    assert_eq!(Settings::parse(&defaults.to_value()), Ok(defaults.clone()));
    assert_eq!(Settings::from_stored(&Value::Null), defaults);
  }

  #[test]
  fn rejects_each_out_of_range_value() {
    let long: String = "字".repeat(201);
    let exact: String = "字".repeat(200);
    for patch in [
      ("template", text("")),
      ("template", text(&long)),
      ("emptyText", text(&long)),
      ("intervalSeconds", number(0.0)),
      ("intervalSeconds", number(11.0)),
      ("intervalSeconds", number(2.5)),
      ("intervalSeconds", text("3")),
      ("fontSize", number(11.0)),
      ("fontSize", number(73.0)),
      ("usePingPackets", number(1.0)),
    ] {
      assert!(
        Settings::parse(&with(std::slice::from_ref(&patch))).is_err(),
        "{patch:?}"
      );
    }
    let accepted = Settings::parse(&with(&[
      ("template", text(&exact)),
      ("emptyText", text("")),
      ("intervalSeconds", number(10.0)),
      ("fontSize", number(72.0)),
    ]))
    .unwrap();
    assert_eq!(accepted.template.chars().count(), 200);
    assert_eq!(accepted.interval_seconds, 10);
    assert!(Settings::parse(&Value::Null).is_err());
  }

  #[test]
  fn stored_settings_fill_missing_and_invalid_fields() {
    let stored = map([
      ("fontSize", number(40.0)),
      ("intervalSeconds", number(99.0)),
    ]);
    let settings = Settings::from_stored(&stored);
    assert_eq!(settings.font_size, 40);
    assert_eq!(settings.interval_seconds, 3);
    assert_eq!(settings.template, Settings::default().template);
  }
}

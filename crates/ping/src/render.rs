//! The overlay text.
use crate::tcp::Connection;
use std::net::SocketAddrV4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Display {
  pub ping_ms: Option<f64>,
  pub loss_percent: Option<f64>,
  pub server: Option<SocketAddrV4>,
  pub local: Option<SocketAddrV4>,
}

/// The connection whose addresses `{server_ip}` and `{local_ip}` show: the one the TCP round trip came from, or
/// else the only connection there is.
pub fn shown_connection(
  slowest: Option<Connection>,
  connections: &[Connection],
) -> Option<Connection> {
  slowest.or(match connections {
    [only] => Some(*only),
    _ => None,
  })
}

fn whole_ms(ms: f64) -> i64 {
  // Rounds half away from zero; anything under half a millisecond shows as 0.
  ms.round() as i64
}

fn placeholder(name: &str, display: &Display) -> Option<String> {
  let address = |value: Option<SocketAddrV4>| {
    value.map_or_else(|| "N/A".to_owned(), |address| address.to_string())
  };
  Some(match name {
    "ping" => display.ping_ms.map_or(-1, whole_ms).to_string(),
    "ping_ms_na" => display
      .ping_ms
      .map_or_else(|| "N/A".to_owned(), |ms| format!("{}ms", whole_ms(ms))),
    "lost" => display
      .loss_percent
      .map_or_else(|| "N/A".to_owned(), |percent| format!("{percent:.1}%")),
    "server_ip" => address(display.server),
    "local_ip" => address(display.local),
    _ => return None,
  })
}

/// Replaces the known placeholders and the two characters `\n`. Unknown placeholders stay as they are.
pub fn render(template: &str, display: &Display) -> String {
  let template = template.replace("\\n", "\n");
  let mut output = String::with_capacity(template.len());
  let mut rest = template.as_str();
  while let Some(start) = rest.find('{') {
    output.push_str(&rest[..start]);
    let after = &rest[start + 1..];
    match after.find(['{', '}']) {
      Some(end) if after.as_bytes()[end] == b'}' => match placeholder(&after[..end], display) {
        Some(value) => {
          output.push_str(&value);
          rest = &after[end + 1..];
        }
        None => {
          output.push_str(&rest[start..start + end + 2]);
          rest = &after[end + 1..];
        }
      },
      _ => {
        output.push('{');
        rest = after;
      }
    }
  }
  output.push_str(rest);
  output
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::tcp::tests::{connection, endpoint};

  fn full() -> Display {
    Display {
      ping_ms: Some(45.5),
      loss_percent: Some(1.25),
      server: Some(endpoint("1.2.3.4:55006")),
      local: Some(endpoint("10.0.0.2:50123")),
    }
  }

  #[test]
  fn fills_every_placeholder() {
    assert_eq!(
      render("{ping} {ping_ms_na} {lost} {server_ip} {local_ip}", &full()),
      "46 46ms 1.2% 1.2.3.4:55006 10.0.0.2:50123"
    );
  }

  #[test]
  fn shows_missing_values() {
    let empty = Display::default();
    assert_eq!(
      render("{ping} {ping_ms_na} {lost} {server_ip} {local_ip}", &empty),
      "-1 N/A N/A N/A N/A"
    );
    let zero_loss = Display {
      loss_percent: Some(0.0),
      ..empty
    };
    assert_eq!(render("{lost}", &zero_loss), "0.0%");
  }

  #[test]
  fn rounds_round_trips() {
    let at = |ms| Display {
      ping_ms: Some(ms),
      ..Display::default()
    };
    assert_eq!(render("{ping}", &at(0.4)), "0");
    assert_eq!(render("{ping_ms_na}", &at(0.4)), "0ms");
    assert_eq!(render("{ping}", &at(0.5)), "1");
    assert_eq!(render("{ping}", &at(12.49)), "12");
  }

  #[test]
  fn keeps_unknown_placeholders_and_braces() {
    assert_eq!(
      render("{nope} {ping {} }{ping}{", &full()),
      "{nope} {ping {} }46{"
    );
  }

  #[test]
  fn breaks_lines() {
    assert_eq!(
      render("延迟 {ping}\\n丢包 {lost}", &full()),
      "延迟 46\n丢包 1.2%"
    );
    assert_eq!(render("a\nb", &full()), "a\nb");
  }

  #[test]
  fn picks_the_connection_to_show() {
    let a = connection("10.0.0.2:1", "1.2.3.4:1");
    let b = connection("10.0.0.2:2", "1.2.3.4:2");
    assert_eq!(shown_connection(Some(b), &[a, b]), Some(b));
    assert_eq!(shown_connection(None, &[a]), Some(a));
    assert_eq!(shown_connection(None, &[a, b]), None);
    assert_eq!(shown_connection(None, &[]), None);
  }
}

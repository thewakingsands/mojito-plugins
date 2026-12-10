//! Why the loss rate is unavailable, for the notice at the top of the settings page.
use crate::value::{map, text};
use plugin_protocol::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
  /// `SIO_TCP_INFO` on the game's duplicated sockets; needs no more rights than the game has.
  SioTcpInfo,
  /// `GetPerTcpConnectionEStats`; turning on collection needs administrator rights.
  EStats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
  Permission,
  Other,
}

#[derive(Clone, Copy, Debug)]
pub struct Inputs {
  pub method: Method,
  /// The plugin process runs as administrator.
  pub elevated: bool,
  /// The session is live with a game process.
  pub live: bool,
  /// Live: statistics were read for at least one connection.
  pub readable: bool,
  /// Live: the game process or the statistics refused access.
  pub denied: bool,
  /// Not live: an `ffxiv_dx11.exe` that needs more rights than the plugin has is running.
  pub elevated_game: bool,
}

pub fn decide(inputs: Inputs) -> Option<Reason> {
  if inputs.method == Method::EStats && !inputs.elevated {
    return Some(Reason::Permission);
  }
  if !inputs.live {
    // The host cannot attach to a game that runs as administrator, so the session stays idle; look for the game.
    return (inputs.method == Method::SioTcpInfo && inputs.elevated_game && !inputs.elevated)
      .then_some(Reason::Permission);
  }
  if inputs.readable {
    None
  } else if inputs.denied {
    Some(Reason::Permission)
  } else {
    Some(Reason::Other)
  }
}

pub fn to_value(reason: Option<Reason>) -> Value {
  map([(
    "lossUnavailable",
    match reason {
      None => Value::Null,
      Some(Reason::Permission) => text("permission"),
      Some(Reason::Other) => text("other"),
    },
  )])
}

#[cfg(test)]
mod tests {
  use super::*;

  fn inputs(method: Method, elevated: bool) -> Inputs {
    Inputs {
      method,
      elevated,
      live: false,
      readable: false,
      denied: false,
      elevated_game: false,
    }
  }

  #[test]
  fn idle_with_an_elevated_game() {
    let idle = inputs(Method::SioTcpInfo, false);
    assert_eq!(decide(idle), None);
    assert_eq!(
      decide(Inputs {
        elevated_game: true,
        ..idle
      }),
      Some(Reason::Permission)
    );
    // The same plugin running as administrator can read it.
    assert_eq!(
      decide(Inputs {
        elevated_game: true,
        ..inputs(Method::SioTcpInfo, true)
      }),
      None
    );
  }

  #[test]
  fn live_reading() {
    let live = Inputs {
      live: true,
      ..inputs(Method::SioTcpInfo, false)
    };
    assert_eq!(
      decide(Inputs {
        readable: true,
        ..live
      }),
      None
    );
    assert_eq!(
      decide(Inputs {
        denied: true,
        ..live
      }),
      Some(Reason::Permission)
    );
    assert_eq!(decide(live), Some(Reason::Other));
  }

  #[test]
  fn leaving_live_clears_other() {
    let live = Inputs {
      live: true,
      ..inputs(Method::SioTcpInfo, false)
    };
    assert_eq!(decide(live), Some(Reason::Other));
    assert_eq!(
      decide(Inputs {
        live: false,
        ..live
      }),
      None
    );
  }

  #[test]
  fn estats_needs_administrator() {
    let estats = inputs(Method::EStats, false);
    assert_eq!(decide(estats), Some(Reason::Permission));
    assert_eq!(
      decide(Inputs {
        live: true,
        readable: true,
        ..estats
      }),
      Some(Reason::Permission)
    );
    let elevated = inputs(Method::EStats, true);
    assert_eq!(decide(elevated), None);
    assert_eq!(
      decide(Inputs {
        live: true,
        readable: true,
        ..elevated
      }),
      None
    );
    assert_eq!(
      decide(Inputs {
        live: true,
        denied: true,
        ..elevated
      }),
      Some(Reason::Permission)
    );
  }

  #[test]
  fn channel_value() {
    assert_eq!(to_value(None), map([("lossUnavailable", Value::Null)]));
    assert_eq!(
      to_value(Some(Reason::Permission)),
      map([("lossUnavailable", text("permission"))])
    );
  }
}

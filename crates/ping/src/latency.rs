//! Combining the TCP round trip with the Ping packets' round trip.

/// The larger of the valid values, as ACT.FFXIVPing shows: whichever source sees more delay is closer to what the
/// player feels.
pub fn merge(tcp: Option<f64>, ping: Option<f64>) -> Option<f64> {
  match (tcp, ping) {
    (Some(tcp), Some(ping)) => Some(tcp.max(ping)),
    (tcp, ping) => tcp.or(ping),
  }
}

#[cfg(test)]
mod tests {
  use super::merge;

  #[test]
  fn takes_the_larger_valid_value() {
    assert_eq!(merge(Some(40.0), Some(55.0)), Some(55.0));
    assert_eq!(merge(Some(60.0), Some(55.0)), Some(60.0));
    assert_eq!(merge(None, Some(55.0)), Some(55.0));
    assert_eq!(merge(Some(40.0), None), Some(40.0));
    assert_eq!(merge(None, None), None);
  }
}

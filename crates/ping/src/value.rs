//! Small helpers for building and reading protocol values.
use plugin_protocol::Value;
use std::collections::BTreeMap;

pub fn map<const N: usize>(entries: [(&str, Value); N]) -> Value {
  Value::Map(
    entries
      .into_iter()
      .map(|(key, value)| (key.to_owned(), value))
      .collect(),
  )
}

pub fn text(value: &str) -> Value {
  Value::String(value.to_owned())
}

pub fn number(value: f64) -> Value {
  Value::Number(value)
}

pub fn strings(values: &[&str]) -> Value {
  Value::Array(values.iter().map(|value| text(value)).collect())
}

pub fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
  match value {
    Value::Map(fields) => fields.get(key),
    _ => None,
  }
}

pub fn field<'a>(fields: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a Value> {
  fields.get(key)
}

pub fn as_str(value: Option<&Value>) -> Option<&str> {
  match value {
    Some(Value::String(text)) => Some(text),
    _ => None,
  }
}

pub fn as_f64(value: Option<&Value>) -> Option<f64> {
  match value {
    Some(Value::Number(number)) => Some(*number),
    Some(Value::BigInt(number)) => Some(*number as f64),
    _ => None,
  }
}

/// A non-negative integer that fits in `u64`; the host encodes IDs and sequence numbers this way.
pub fn as_u64(value: Option<&Value>) -> Option<u64> {
  match value {
    Some(Value::Number(number)) if *number >= 0.0 && number.fract() == 0.0 => Some(*number as u64),
    Some(Value::BigInt(number)) => u64::try_from(*number).ok(),
    _ => None,
  }
}

pub fn as_bool(value: Option<&Value>) -> Option<bool> {
  match value {
    Some(Value::Bool(flag)) => Some(*flag),
    _ => None,
  }
}

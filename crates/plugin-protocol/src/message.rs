//! Common envelope validation. Method payload schemas and authority belong to the router.
use crate::{Result, Value};
use std::collections::BTreeMap;
pub const KINDS: &[&str] = &[
  "hello",
  "ready",
  "request",
  "response",
  "cancel",
  "subscribe",
  "subscribed",
  "batch",
  "ack",
  "unsubscribe",
  "subscriptionClosed",
  "capabilitiesChanged",
  "clockSync",
  "clockReset",
  "stop",
  "stopped",
];
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
  activation_id: String,
  kind: String,
  fields: BTreeMap<String, Value>,
}
impl Envelope {
  pub fn decode(bytes: &[u8], expected_activation: &str) -> Result<Self> {
    let Value::Map(mut fields) = crate::decode(bytes)? else {
      return Err("expected message envelope".into());
    };
    if fields.remove("protocol") != Some(Value::Number(1.0)) {
      return Err("unsupported protocol version".into());
    }
    let Some(Value::String(activation_id)) = fields.remove("activationId") else {
      return Err("missing activation".into());
    };
    if expected_activation.is_empty() || activation_id != expected_activation {
      return Err("wrong activation".into());
    }
    let Some(Value::String(kind)) = fields.remove("kind") else {
      return Err("missing message kind".into());
    };
    if !KINDS.contains(&kind.as_str()) {
      return Err("unknown message kind".into());
    }
    Ok(Self {
      activation_id,
      kind,
      fields,
    })
  }
  pub fn kind(&self) -> &str {
    &self.kind
  }
  pub fn activation_id(&self) -> &str {
    &self.activation_id
  }
  pub fn fields(&self) -> &BTreeMap<String, Value> {
    &self.fields
  }
  pub fn encode(&self) -> Result<Vec<u8>> {
    let mut fields = self.fields.clone();
    fields.insert("protocol".into(), Value::Number(1.0));
    fields.insert(
      "activationId".into(),
      Value::String(self.activation_id.clone()),
    );
    fields.insert("kind".into(), Value::String(self.kind.clone()));
    crate::encode(&Value::Map(fields))
  }
}

/// The payload of the `hello` message, which every activation receives before any other message.
#[derive(Clone, Debug, PartialEq)]
pub struct Hello {
  api_version: String,
  identity: HelloIdentity,
  storage_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HelloIdentity {
  id: String,
  version: String,
  activation_id: String,
  mode: HelloMode,
  environment: HelloEnvironment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelloMode {
  Worker,
  Native,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelloEnvironment {
  Production,
  Development,
}

impl Hello {
  /// Read the payload of a `hello` envelope. Other fields of the envelope stay available through `Envelope::fields`.
  pub fn decode(envelope: &Envelope) -> Result<Self> {
    if envelope.kind() != "hello" {
      return Err("hello required".into());
    }
    let mut fields = envelope.fields().clone();
    let api_version = match fields.remove("apiVersion") {
      Some(Value::String(value)) if !value.is_empty() => value,
      _ => return Err("missing hello api version".into()),
    };
    let identity = match fields.remove("identity") {
      None => return Err("missing hello identity".into()),
      Some(Value::Map(identity)) => HelloIdentity::decode(identity)?,
      Some(_) => return Err("invalid hello identity".into()),
    };
    let storage_path = match fields.remove("storagePath") {
      None => None,
      Some(Value::String(value)) if !value.is_empty() => Some(value),
      Some(_) => return Err("invalid hello storage path".into()),
    };
    Ok(Self {
      api_version,
      identity,
      storage_path,
    })
  }
  pub fn api_version(&self) -> &str {
    &self.api_version
  }
  pub fn identity(&self) -> &HelloIdentity {
    &self.identity
  }
  pub fn storage_path(&self) -> Option<&str> {
    self.storage_path.as_deref()
  }
}

impl HelloIdentity {
  fn decode(mut fields: BTreeMap<String, Value>) -> Result<Self> {
    let id = text(&mut fields, "id")?;
    let version = text(&mut fields, "version")?;
    let activation_id = text(&mut fields, "activationId")?;
    let mode = match text(&mut fields, "mode")?.as_str() {
      "worker" => HelloMode::Worker,
      "native" => HelloMode::Native,
      _ => return Err("unsupported plugin mode".into()),
    };
    let environment = match text(&mut fields, "environment")?.as_str() {
      "production" => HelloEnvironment::Production,
      "development" => HelloEnvironment::Development,
      _ => return Err("unsupported plugin environment".into()),
    };
    Ok(Self {
      id,
      version,
      activation_id,
      mode,
      environment,
    })
  }
  pub fn id(&self) -> &str {
    &self.id
  }
  pub fn version(&self) -> &str {
    &self.version
  }
  pub fn activation_id(&self) -> &str {
    &self.activation_id
  }
  pub fn mode(&self) -> HelloMode {
    self.mode
  }
  pub fn environment(&self) -> HelloEnvironment {
    self.environment
  }
}

fn text(fields: &mut BTreeMap<String, Value>, key: &str) -> Result<String> {
  match fields.remove(key) {
    None => Err("missing hello identity".into()),
    Some(Value::String(value)) if !value.is_empty() => Ok(value),
    Some(_) => Err("invalid hello identity".into()),
  }
}

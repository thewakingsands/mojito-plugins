//! The native backend of the official latency plugin: Ping packet round trips, TCP round trips and loss rates of
//! the game's connections.
pub mod abi;
pub mod fonts;
pub mod handles;
pub mod latency;
pub mod loss;
pub mod outbox;
pub mod ping;
pub mod plugin;
pub mod reader;
pub mod render;
pub mod session;
pub mod settings;
pub mod status;
pub mod tcp;
pub mod value;
#[cfg(windows)]
pub mod win;
pub mod worker;

#[unsafe(no_mangle)]
pub extern "C" fn mojito_plugin_get_api_v1() -> *const plugin_protocol::abi::PluginApi {
  &abi::API
}

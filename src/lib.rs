//! Lucida for Tauri 2: one native client for the whole app. The webview only sends commands here;
//! nothing is sent from the page. See the README for wiring.

mod commands;
mod events;
mod handshake;
mod plugin;

pub use events::{AutoEvents, Lucida, LucidaExt};
pub use lucida::{
    BeforeSend, DeviceClient, DeviceOptions, FlagValue, Handshake, OnError, Props, TestSink,
};
pub use plugin::{Config, init};

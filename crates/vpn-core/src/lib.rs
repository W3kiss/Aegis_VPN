//! Aegis VPN core — чистая логика без привязки к GUI, тестируется на любой ОС.

pub mod apps;
pub mod engine;
pub mod error;
pub mod killswitch;
pub mod link;
pub mod model;
pub mod singbox;
pub mod store;
pub mod subscription;

pub use error::{Error, Result};

//! Keylume core: device catalog, Sinowealth lighting protocol, HID transport and profiles.

pub mod catalog;
pub mod driver;
pub mod error;
pub mod model;
pub mod protocol;
pub mod protocol_010c;
pub mod protocol_byk901;
pub mod protocol_evision;
pub mod protocol_kt68;
pub mod protocol_witmod;
pub mod protocol_yc3121;
pub mod store;
#[cfg(feature = "hid")]
pub mod transport;
#[cfg(feature = "hid")]
mod transport_wired;

pub use error::CoreError;

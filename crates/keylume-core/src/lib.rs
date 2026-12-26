//! Keylume core: device catalog, Sinowealth lighting protocol, HID transport and profiles.

pub mod catalog;
pub mod error;
pub mod model;
pub mod protocol;
pub mod store;
#[cfg(feature = "hid")]
pub mod transport;

pub use error::CoreError;

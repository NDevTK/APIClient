//! D-Bus, which only a Linux desktop has.

#[cfg(target_os = "linux")]
mod bus;

#[cfg(target_os = "linux")]
pub use bus::{Bus, Failed, Value};

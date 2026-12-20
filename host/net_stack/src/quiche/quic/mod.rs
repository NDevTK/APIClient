//! quiche/quic: QUIC version 1 and HTTP/3, as Chrome's client runs them.

pub mod core;
pub mod platform;

#[cfg(test)]
mod test_tools;

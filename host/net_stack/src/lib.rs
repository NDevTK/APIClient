//! The network process's stack, one module per Chromium //net directory. Each component is a state machine over
//! byte buffers, ported from the Chromium or BoringSSL component it is named after at the revisions Chrome
//! 155.0.8059.84 pins (BoringSSL b780f192ce515ed8ed358f6c0947bd7acce438b9). The network process drives them over
//! the socket the zone hands it; every piece of state that outlives a connection is the zone's and arrives with
//! the send that may use it.

pub mod base;
pub mod cert;
pub mod http;
pub mod pki;
pub mod socket;
pub mod ssl;
pub mod url;

#[cfg(test)]
mod test;
#[cfg(test)]
mod vectors;

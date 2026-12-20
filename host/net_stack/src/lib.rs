//! The network process's stack, one module per Chromium //net directory, quiche/ and brotli/ mirroring quiche's
//! tree and brotli's c/ directory, and third_party/ for what Chrome links from its own third_party tree.
//! Each component is a state machine over byte buffers, ported from the Chromium, BoringSSL, quiche or brotli
//! component it is named after at the revisions Chrome 155.0.8059.84 pins (BoringSSL
//! b780f192ce515ed8ed358f6c0947bd7acce438b9, quiche 0b2bc13f4fdad122a0ffc163b182a9b0f9cfdfbd, brotli
//! cfa184a997ac19454d5a3ae97f6d600aac2445a6). The network
//! process drives them over the socket the zone hands it; every piece of state that outlives a connection is
//! the zone's and arrives with the send that may use it.

pub mod base;
pub mod brotli;
pub mod cert;
pub mod components;
pub mod crypto;
pub mod dns;
pub mod filter;
pub mod http;
pub mod pki;
pub mod quic;
pub mod quiche;
pub mod services;
pub mod socket;
pub mod spdy;
pub mod ssl;
pub mod third_party;
pub mod url;

#[cfg(any(test, feature = "test-util"))]
pub mod test;
#[cfg(test)]
mod vectors;

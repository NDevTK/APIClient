//! quiche/quic/core/frames/quic_mtu_discovery_frame.h at 0b2bc13f.

/// A path MTU discovery probe: no payload, and serialized as a PING frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct QuicMtuDiscoveryFrame;

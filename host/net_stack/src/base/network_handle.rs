//! Chromium net/base/network_handle.h at 159.0.8154.112: an opaque handle for a network the platform reports.

/// handles::NetworkHandle.
pub type NetworkHandle = i64;

/// handles::kInvalidNetworkHandle: no particular network.
pub const INVALID_NETWORK_HANDLE: NetworkHandle = -1;

//! Chromium net/base/session_usage.h at 159.0.8154.112: whether a session reaches a request's destination or
//! carries other destinations' traffic as a proxy, so the two are never pooled together.

/// SessionUsage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SessionUsage {
    /// A session to the destination host, over no proxy or tunnelled through the proxy chain.
    #[default]
    Destination,
    /// A session to a proxy, which carries tunnelled traffic to other destinations.
    Proxy,
}

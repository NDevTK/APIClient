//! Chromium net/base/network_anonymization_key.h at 159.0.8154.112: the context a request was made in, by which
//! shared network state (connections, TLS sessions) is partitioned. Chrome partitions by it by default
//! (chrome_main_delegate.cc calls NetworkAnonymizationKey::PartitionByDefault).
//!
//! Named residual. Not covered: is_cross_site, the nonce of a credentialless iframe's key and the network
//! isolation partition; a key here is its top frame's site, as the zone's send states its partition. Next diff:
//! the zone's send carries the request's key, is_cross_site from its frame's site against the top frame's. Its
//! absence shows as a cross-site iframe's requests sharing the top-level page's connections and TLS sessions to a
//! server, where Chrome opens its own.

use std::cell::Cell;

thread_local! {
    /// kPartitionConnectionsByNetworkIsolationKey's state where a test overrides it on this thread; None where
    /// nothing does.
    static PARTITION_CONNECTIONS_BY_NETWORK_ISOLATION_KEY: Cell<Option<bool>> = const { Cell::new(None) };
}

/// NetworkAnonymizationKey.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NetworkAnonymizationKey {
    /// The top frame's schemeful site (HTML §7.1.1.1 Sites, obtain a site) serialized as the zone computes it;
    /// None for the empty key of a request no partitioning applies to.
    top_frame_site: Option<String>,
}

impl NetworkAnonymizationKey {
    /// CreateSameSite: the key of a request from a frame same-site with its top frame, whose site is `site`.
    pub fn create_same_site(site: &str) -> Self {
        Self {
            top_frame_site: Some(site.to_owned()),
        }
    }

    pub fn top_frame_site(&self) -> Option<&str> {
        self.top_frame_site.as_deref()
    }

    /// IsEmpty.
    pub fn is_empty(&self) -> bool {
        self.top_frame_site.is_none()
    }

    /// IsPartitioningEnabled: g_partition_by_default or kPartitionConnectionsByNetworkIsolationKey. Chrome's
    /// browser process calls PartitionByDefault, which sets the global unless the feature is overridden, so
    /// the answer is the overriding state where there is one and true where there is none.
    pub fn is_partitioning_enabled() -> bool {
        PARTITION_CONNECTIONS_BY_NETWORK_ISOLATION_KEY
            .with(Cell::get)
            .unwrap_or(true)
    }
}

/// kPartitionConnectionsByNetworkIsolationKey overridden on this thread until the guard drops, as
/// base::test::ScopedFeatureList overrides it for a gtest.
pub struct ScopedPartitionConnectionsByNetworkIsolationKey {
    previous: Option<bool>,
}

impl ScopedPartitionConnectionsByNetworkIsolationKey {
    pub fn new(enabled: bool) -> Self {
        Self {
            previous: PARTITION_CONNECTIONS_BY_NETWORK_ISOLATION_KEY
                .with(|f| f.replace(Some(enabled))),
        }
    }
}

impl Drop for ScopedPartitionConnectionsByNetworkIsolationKey {
    fn drop(&mut self) {
        PARTITION_CONNECTIONS_BY_NETWORK_ISOLATION_KEY.with(|f| f.set(self.previous));
    }
}

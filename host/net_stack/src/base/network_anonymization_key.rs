//! Chromium net/base/network_anonymization_key.h at 155.0.8059.84: the context a request was made in, by which
//! shared network state (connections, TLS sessions) is partitioned. Chrome partitions by it by default
//! (chrome_main_delegate.cc calls NetworkAnonymizationKey::PartitionByDefault).
//!
//! Named residual. Not covered: is_cross_site, the nonce of a credentialless iframe's key and the network
//! isolation partition; a key here is its top frame's site, as the zone's send states its partition. Next diff:
//! the zone's send carries the request's key, is_cross_site from its frame's site against the top frame's. Its
//! absence shows as a cross-site iframe's requests sharing the top-level page's connections and TLS sessions to a
//! server, where Chrome opens its own.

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
}

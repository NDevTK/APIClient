//! The zone's instance registry: which engine instance holds which agent cluster, and the zone's own record of
//! every document each instance holds. An instance is named by its id, the zone's peer id for its process; an
//! engine names an asking document by its world name, and the registry answers it from that instance's records
//! alone, so what an engine states is bounded by its own instance (SECURITY.md). The event loop that owns the
//! instances hands each pending line and notice here with the instance id it came from.
//!
//! Named residual. Not covered: a site-keyed cluster (a `?0` opt-out, a non-secure context) holding documents of
//! two origins, since an engine instance holds one origin's (navigable.c's child_in_this_agent). Next diff
//! builds the engine's agent keyed by the cluster key the zone states. Its absence shows as two same-site
//! documents of such a cluster unable to reach each other after both set `document.domain`.

use std::collections::BTreeMap;

use url::Url;

use fetch_metadata::Origin;

use crate::fetch::{DocumentRecord, origin_of_url, site_of_url};

/// HTML §7.5.1 Shared document creation infrastructure's requestsOAC for a response whose header list is
/// `headers` and whose reserved environment is a secure context when `secure`, as Chromium answers it: the
/// standard's is true only where getting a structured field value (Fetch §2.2.2 Headers) of
/// `Origin-Agent-Cluster` as an item gives the boolean true, and Chrome 155.0.8059.84 keys a secure context's
/// cluster by origin unless that value is the boolean false (`window.originAgentCluster`: true with no header,
/// `?1`, `1` and `?0, ?0`; false with `?0`, and false in a non-secure context with no header or `?1`).
pub fn requests_oac(headers: &[(Vec<u8>, Vec<u8>)], secure: bool) -> bool {
    // Fetch §2.2.2's get: the values of every header of that name, combined with ", ".
    let values: Vec<&[u8]> = headers
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case(b"origin-agent-cluster"))
        .map(|(_, v)| v.as_slice())
        .collect();
    if !secure {
        return false;
    }
    let combined = values.join(&b", "[..]);
    !matches!(
        sfv::Parser::new(&combined).parse::<sfv::Item>(),
        Ok(sfv::Item {
            bare_item: sfv::BareItem::Boolean(false),
            ..
        })
    )
}

/// HTML §8.1.2.2 Integration with the JavaScript agent cluster formalism: an agent cluster key is a site or a
/// tuple origin.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentClusterKey {
    Site(String),
    Origin(String),
}

/// An engine instance, by the zone's peer id for its process.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstanceId(pub u64);

/// A document the zone seated: its record, and the site of its top-level traversable's document, which keys
/// the cookie partition its requests carry.
#[derive(Clone, Debug)]
pub struct Seated {
    pub record: DocumentRecord,
    pub top_level_site: String,
    /// HTML §7.1.5's creation sandboxing flag set the zone computed for it (notice.rs's sandbox_mask).
    pub sandbox: u16,
}

struct Instance {
    /// The origin of the instance's first document: an engine instance holds the documents of one origin
    /// (navigable.c's child_in_this_agent).
    origin: Origin,
    documents: Vec<Seated>,
}

/// One browsing context group's agent clusters and the instances that hold them. The person's top-level
/// traversable opens the one group this registry models.
#[derive(Default)]
pub struct Registry {
    /// The group's historical agent cluster key map (HTML §7.3.2.3 Groupings of browsing contexts), from a
    /// serialized origin to the key it was first given; it only gains entries.
    historical: BTreeMap<String, AgentClusterKey>,
    clusters: BTreeMap<AgentClusterKey, InstanceId>,
    instances: BTreeMap<InstanceId, Instance>,
    /// The zone's ids for the opaque origins it minted (HTML §7.1.1), each its own cluster.
    opaque_serial: u64,
}

/// HTML §7.1.1's serialization of an origin; an opaque origin by the zone's id for it.
pub fn serialized_origin(origin: &Origin) -> String {
    match origin {
        Origin::Tuple { scheme, host, port } => match port {
            Some(p) => format!("{scheme}://{host}:{p}"),
            None => format!("{scheme}://{host}"),
        },
        Origin::Opaque(id) => format!("opaque:{id}"),
    }
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    /// HTML §8.1.2.2's obtain a similar-origin window agent, its key steps: the site of `url`'s origin, or the
    /// origin when `requests_oac` (HTML §7.1.2 Origin-keyed agent clusters) asks for it the first time the group
    /// sees the origin; the group's historical key for the origin once it has one. The group's cross-origin
    /// isolation mode is "none": this zone opens no cross-origin isolated group.
    pub fn agent_cluster_key(&mut self, url: &Url, requests_oac: bool) -> AgentClusterKey {
        let origin = serialized_origin(&origin_of_url(url));
        if let Some(k) = self.historical.get(&origin) {
            return k.clone();
        }
        let key = if requests_oac {
            AgentClusterKey::Origin(origin.clone())
        } else {
            AgentClusterKey::Site(site_of_url(url))
        };
        self.historical.insert(origin, key.clone());
        key
    }

    /// A new opaque origin (HTML §7.3.2.1 determine the origin for a sandboxed or `data:` document) and its agent
    /// cluster, which no other document shares.
    pub fn opaque_origin(&mut self) -> (Origin, AgentClusterKey) {
        self.opaque_serial += 1;
        let o = Origin::Opaque(self.opaque_serial);
        let key = AgentClusterKey::Origin(serialized_origin(&o));
        (o, key)
    }

    /// The instance that holds `cluster`, if one does.
    pub fn cluster(&self, cluster: &AgentClusterKey) -> Option<InstanceId> {
        self.clusters.get(cluster).copied()
    }

    /// The instance holding the document `name`: the one a document seated under that name, or under the
    /// nearest name it was minted from, is in. None for a name no seated document accounts for.
    pub fn holder(&self, name: &str) -> Option<InstanceId> {
        let mut n = name;
        loop {
            if let Some((id, _)) = self
                .instances
                .iter()
                .find(|(_, i)| i.documents.iter().any(|d| d.record.name == n))
            {
                return Some(*id);
            }
            n = name_parent(n)?;
        }
    }

    /// `id` is the instance that holds `cluster`, a new one the loop spawned for this cluster, whose documents
    /// are of `origin`.
    pub fn add_instance(&mut self, id: InstanceId, cluster: AgentClusterKey, origin: Origin) {
        assert!(
            !self.instances.contains_key(&id),
            "instance {id:?} was added to the registry twice"
        );
        assert!(
            !self.clusters.contains_key(&cluster),
            "the agent cluster {cluster:?} was given a second instance; one instance holds one cluster"
        );
        self.clusters.insert(cluster, id);
        self.instances.insert(
            id,
            Instance {
                origin,
                documents: Vec::new(),
            },
        );
    }

    /// The origin instance `id`'s documents are of; None for an id the registry does not hold.
    pub fn origin(&self, id: InstanceId) -> Option<&Origin> {
        self.instances.get(&id).map(|i| &i.origin)
    }

    /// The zone seated `seated`'s document in instance `id`.
    pub fn seat(&mut self, id: InstanceId, seated: Seated) {
        let inst = self.instances.get_mut(&id).unwrap_or_else(|| {
            panic!("a document was seated in instance {id:?}, which the registry does not hold")
        });
        assert!(
            inst.documents
                .iter()
                .all(|d| d.record.name != seated.record.name),
            "the document {} was seated twice in instance {id:?}",
            seated.record.name
        );
        inst.documents.push(seated);
    }

    /// The zone's record an asking document of instance `id` is judged by: a document seated in that instance,
    /// or the nearest one it was minted from (solver/world.c's world_mint_doc names a document
    /// `<creator>.<ordinal>-<sixteen hex digits>`). None for a name no document of the instance accounts for,
    /// including a document another instance holds.
    pub fn asker(&self, id: InstanceId, name: &str) -> Option<&Seated> {
        let inst = self.instances.get(&id)?;
        let mut n = name;
        loop {
            if let Some(d) = inst.documents.iter().find(|d| d.record.name == n) {
                return Some(d);
            }
            n = name_parent(n)?;
        }
    }
}

/// The document `name` was minted from, or None for a name with no creator component.
pub fn name_parent(name: &str) -> Option<&str> {
    let (parent, tail) = name.rsplit_once('.')?;
    let (ordinal, history) = tail.split_once('-')?;
    let ok = !parent.is_empty()
        && !ordinal.is_empty()
        && ordinal.bytes().all(|b| b.is_ascii_digit())
        && history.len() == 16
        && history
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    ok.then_some(parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::observed_record;

    #[test]
    fn keys_and_askers() {
        let mut r = Registry::new();
        let a = Url::parse("https://www.a.test/x").unwrap();
        let k = r.agent_cluster_key(&a, false);
        assert_eq!(k, AgentClusterKey::Site("https://a.test".to_owned()));
        // The group's first key for an origin is kept, whatever a later response requests.
        assert_eq!(r.agent_cluster_key(&a, true), k);
        let b = Url::parse("https://b.a.test/").unwrap();
        assert_eq!(
            r.agent_cluster_key(&b, true),
            AgentClusterKey::Origin("https://b.a.test".to_owned())
        );
        r.add_instance(InstanceId(1), k.clone(), origin_of_url(&a));
        assert_eq!(r.origin(InstanceId(1)), Some(&origin_of_url(&a)));
        r.seat(
            InstanceId(1),
            Seated {
                record: observed_record("d1", "https://www.a.test/x").unwrap(),
                top_level_site: "https://a.test".to_owned(),
                sandbox: 0,
            },
        );
        assert_eq!(r.asker(InstanceId(1), "d1").unwrap().record.name, "d1");
        assert_eq!(
            r.asker(InstanceId(1), "d1.3-0123456789abcdef")
                .unwrap()
                .record
                .name,
            "d1"
        );
        assert!(r.asker(InstanceId(1), "d2").is_none());
        // Another instance's documents answer nothing for this one.
        assert!(r.asker(InstanceId(2), "d1").is_none());
        assert_eq!(r.holder("d1.3-0123456789abcdef"), Some(InstanceId(1)));
        assert_eq!(r.holder("d2"), None);
        assert_eq!(r.cluster(&k), Some(InstanceId(1)));
        let (o1, k1) = r.opaque_origin();
        let (o2, k2) = r.opaque_origin();
        assert!(o1 != o2 && k1 != k2);
    }

    #[test]
    fn origin_agent_cluster() {
        let h = |v: &str| vec![(b"Origin-Agent-Cluster".to_vec(), v.as_bytes().to_vec())];
        // Chrome 155's answers (requests_oac's header).
        assert!(requests_oac(&h("?1"), true));
        assert!(!requests_oac(&h("?1"), false));
        assert!(!requests_oac(&h("?0"), true));
        assert!(!requests_oac(&h("?0;a=b"), true));
        assert!(requests_oac(&h("1"), true));
        assert!(requests_oac(&h("?0, ?0"), true));
        assert!(requests_oac(&[], true));
        assert!(!requests_oac(&[], false));
    }
}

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

use std::collections::{BTreeMap, BTreeSet};

use url::Url;

use fetch_metadata::Origin;

use apiclient_zone::document_name::name_parent;
use apiclient_zone::egress_policy::{DocRecord, Role};

use crate::fetch::{DocumentRecord, origin_of_url, site_of_url};
use crate::permissions_policy::{DeclaredPolicy, DocumentPolicy, InheritedPolicy};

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

/// A browsing context group (HTML §7.3.2.3 Groupings of browsing contexts), by the zone's id for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupId(u64);

/// HTML §7.2.2.4 Accessing related windows' opener as the zone recorded it: the document that opened the
/// navigable and that document's origin, serialized as a page reads it (remote_object.c's nav_encode fields).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opener {
    pub doc: String,
    pub origin: String,
}

/// Which navigable a seated document is the document of, as the zone records it.
#[derive(Clone, Debug)]
pub enum Navigable {
    /// A child navigable's (HTML §7.3.1.3), which has no opener: `container`, the name of its container's node
    /// document, which every document of the navigable shares since moving the container destroys the navigable;
    /// and `inherited`, the inherited policy the zone handed this document (permissions_policy.rs). The navigable's
    /// first document is minted from the container and each later one from the one it replaces, so every
    /// document of it is minted below the container (Registry::seat asserts it), and a walk up the frame tree
    /// shortens the name at each step.
    Child {
        container: String,
        inherited: InheritedPolicy,
    },
    /// A top-level traversable's (HTML §7.3.1.2), with the opener its browsing context was created with.
    TopLevel(Option<Opener>),
}

impl Navigable {
    /// Permissions Policy §4.2's inherited policy the zone recorded for the navigable's document: the one it
    /// handed a child's, and every feature for a top-level traversable's (§9.7 step 1, no container).
    pub fn inherited_policy(&self) -> InheritedPolicy {
        match self {
            Navigable::Child { inherited, .. } => *inherited,
            Navigable::TopLevel(_) => InheritedPolicy::TOP_LEVEL,
        }
    }
}

/// A document the zone seated: its record, and the site of its top-level traversable's document, which keys
/// the cookie partition its requests carry.
#[derive(Clone, Debug)]
pub struct Seated {
    pub record: DocumentRecord,
    pub top_level_site: String,
    /// HTML §7.1.5's creation sandboxing flag set the zone computed for it (notice.rs's sandbox_mask).
    pub sandbox: u16,
    pub navigable: Navigable,
    /// Permissions Policy §9.1's declared policy of the response it was created from (empty for none).
    pub declared: DeclaredPolicy,
}

impl Seated {
    /// Permissions Policy §4.2's policy of the document, as the zone records it.
    pub fn policy(&self) -> DocumentPolicy {
        DocumentPolicy {
            inherited: self.navigable.inherited_policy(),
            declared: self.declared.clone(),
        }
    }
}

struct Instance {
    group: GroupId,
    /// The origin of the instance's first document: an engine instance holds the documents of one origin
    /// (navigable.c's child_in_this_agent).
    origin: Origin,
    documents: Vec<Seated>,
    /// The documents the instance minted and the zone fetched for (`document.fetch`), by name: the origin and
    /// Permissions Policy §9.1 declared policy of each response the zone answered under the name. A name
    /// re-minted by a sibling timeline is the same creation stated again, so a name may hold several.
    minted: BTreeMap<String, Vec<(Origin, DeclaredPolicy)>>,
    /// The pages `goes_on_to` stated.
    goes_on_to: Vec<String>,
}

/// The browsing context groups' agent clusters and the instances that hold them: the person's top-level
/// traversable opens the first group, and a `noopener` auxiliary navigable or an opener policy's swap a new one.
#[derive(Default)]
pub struct Registry {
    /// Each group's historical agent cluster key map (HTML §7.3.2.3 Groupings of browsing contexts), from a
    /// serialized origin to the key it was first given in that group; it only gains entries.
    historical: BTreeMap<(GroupId, String), AgentClusterKey>,
    clusters: BTreeMap<(GroupId, AgentClusterKey), InstanceId>,
    instances: BTreeMap<InstanceId, Instance>,
    /// The zone's ids for the opaque origins it minted (HTML §7.1.1), each its own cluster.
    opaque_serial: u64,
    groups: u64,
    /// The groups whose instances solve, as opposed to the groups of the person's own instances.
    solving: BTreeSet<GroupId>,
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

    /// HTML §7.3.2.3's create a new browsing context group, the zone's id for it, whose instances all run in
    /// `role`: the person's own world, or a solving one. A group never mixes the two, so a group made from
    /// another's document takes that group's role.
    pub fn new_group(&mut self, role: Role) -> GroupId {
        self.groups += 1;
        let g = GroupId(self.groups);
        if role == Role::Solving {
            self.solving.insert(g);
        }
        g
    }

    /// The role instance `id` runs in, the zone's own record of whose instance it is. The id is one the zone
    /// seated.
    pub fn role(&self, id: InstanceId) -> Role {
        let g = self
            .group(id)
            .unwrap_or_else(|| panic!("instance {} is not one the zone seated", id.0));
        self.group_role(g)
    }

    /// The role every instance of `group` runs in.
    pub fn group_role(&self, group: GroupId) -> Role {
        debug_assert!(
            group.0 >= 1 && group.0 <= self.groups,
            "group {} is not one new_group made",
            group.0
        );
        if self.solving.contains(&group) {
            Role::Solving
        } else {
            Role::Person
        }
    }

    /// HTML §8.1.2.2's obtain a similar-origin window agent, its key steps in `group`: the site of `url`'s
    /// origin, or the origin when `requests_oac` (HTML §7.1.2 Origin-keyed agent clusters) asks for it the first
    /// time the group sees the origin; the group's historical key for the origin once it has one. The group's
    /// cross-origin isolation mode is "none": this zone opens no cross-origin isolated group.
    pub fn agent_cluster_key(
        &mut self,
        group: GroupId,
        url: &Url,
        requests_oac: bool,
    ) -> AgentClusterKey {
        let origin = serialized_origin(&origin_of_url(url));
        if let Some(k) = self.historical.get(&(group, origin.clone())) {
            return k.clone();
        }
        let key = if requests_oac {
            AgentClusterKey::Origin(origin.clone())
        } else {
            AgentClusterKey::Site(site_of_url(url))
        };
        self.historical.insert((group, origin), key.clone());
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

    /// The instance that holds `cluster` of `group`, if one does.
    pub fn cluster(&self, group: GroupId, cluster: &AgentClusterKey) -> Option<InstanceId> {
        self.clusters.get(&(group, cluster.clone())).copied()
    }

    /// The group instance `id`'s agent cluster is in; None for an id the registry does not hold.
    pub fn group(&self, id: InstanceId) -> Option<GroupId> {
        self.instances.get(&id).map(|i| i.group)
    }

    /// The instance a document of browsing context group `group` seated under exactly the name `name` is in, if one is; a
    /// name is unique within its group only.
    pub fn seated_in(&self, group: GroupId, name: &str) -> Option<InstanceId> {
        self.instances
            .iter()
            .find(|(_, i)| i.group == group && i.documents.iter().any(|d| d.record.name == name))
            .map(|(id, _)| *id)
    }

    /// A path of `group` made the document `name` again, under `record`: false where none of that name is seated. The
    /// paths of one instance share the document's name and so its record, which holds only the marks each of them has.
    pub fn reached_again(&mut self, group: GroupId, name: &str, record: DocRecord) -> bool {
        let seated = self
            .instances
            .values_mut()
            .filter(|i| i.group == group)
            .flat_map(|i| &mut i.documents)
            .find(|d| d.record.name == name);
        let Some(d) = seated else {
            return false;
        };
        let held = &mut d.record.record;
        *held = DocRecord {
            reach: held.reach.min(record.reach),
            driven: held.driven && record.driven,
            pinned: held.pinned && record.pinned,
        };
        true
    }

    /// The instance holding the document `name`: the one a document seated under that name, or under the
    /// nearest name it was minted from, is in. None for a name no seated document accounts for.
    pub fn holder(&self, name: &str) -> Option<InstanceId> {
        self.holder_where(name, |_| true)
    }

    /// holder within browsing context group `group`: a document name is unique within its group only (two
    /// top-level traversables' first documents can share one), so the person's acts on the presented page are
    /// resolved against the page's own group.
    pub fn holder_in(&self, group: GroupId, name: &str) -> Option<InstanceId> {
        self.holder_where(name, |i| i.group == group)
    }

    fn holder_where(&self, name: &str, keep: impl Fn(&Instance) -> bool) -> Option<InstanceId> {
        let mut n = name;
        loop {
            if let Some((id, _)) = self
                .instances
                .iter()
                .find(|(_, i)| keep(i) && i.documents.iter().any(|d| d.record.name == n))
            {
                return Some(*id);
            }
            n = name_parent(n)?;
        }
    }

    /// `id` is the instance that holds `cluster` of `group`, a new one the loop spawned for this cluster, whose
    /// documents are of `origin`.
    pub fn add_instance(
        &mut self,
        id: InstanceId,
        group: GroupId,
        cluster: AgentClusterKey,
        origin: Origin,
    ) {
        assert!(
            !self.instances.contains_key(&id),
            "instance {id:?} was added to the registry twice"
        );
        assert!(
            group.0 != 0 && group.0 <= self.groups,
            "instance {id:?} was added in the group {group:?}, which the registry did not create"
        );
        let key = (group, cluster);
        assert!(
            !self.clusters.contains_key(&key),
            "the agent cluster {key:?} was given a second instance; one instance holds one cluster"
        );
        self.clusters.insert(key, id);
        self.instances.insert(
            id,
            Instance {
                group,
                origin,
                documents: Vec::new(),
                minted: BTreeMap::new(),
                goes_on_to: Vec::new(),
            },
        );
    }

    /// The agent cluster `cluster` of `group` is held by no instance any more: the next document of it is seated in a
    /// new one.
    pub fn release_cluster(&mut self, group: GroupId, cluster: &AgentClusterKey) {
        self.clusters.remove(&(group, cluster.clone()));
    }

    /// Instance `id` takes no document any more: the next one of its agent cluster is seated in a new one.
    pub fn release_instance(&mut self, id: InstanceId) {
        self.clusters.retain(|_, held| *held != id);
    }

    /// The top-level traversable the document `name` of instance `id`'s browsing context group stands under: the name
    /// of its document that holds it, and whether another document opened that traversable. None where a container on
    /// the way up is no document the zone recorded.
    pub fn top_level_of<'a>(&'a self, id: InstanceId, name: &'a str) -> Option<(&'a str, bool)> {
        let mut n = name;
        loop {
            match self.navigable_of(id, n)? {
                Navigable::Child { container, .. } => n = container,
                Navigable::TopLevel(opener) => return Some((n, opener.is_some())),
            }
        }
    }

    /// The origin instance `id`'s documents are of; None for an id the registry does not hold.
    pub fn origin(&self, id: InstanceId) -> Option<&Origin> {
        self.instances.get(&id).map(|i| &i.origin)
    }

    /// The zone seated `seated`'s document in instance `id`.
    pub fn seat(&mut self, id: InstanceId, seated: Seated) {
        if let Navigable::Child { container, .. } = &seated.navigable {
            debug_assert!(
                minted_below(&seated.record.name, container),
                "the child navigable's document {} was seated under the container document {container}, which \
                 it was not minted below",
                seated.record.name
            );
        }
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

    /// The names of the documents instance `id` holds that are child navigables' (HTML §7.3.1.3 Child
    /// navigables) embedded by another instance's document, in the order the zone seated them. A child whose
    /// container is a document of the same instance is painted by its embedder's instance.
    pub fn child_documents(&self, id: InstanceId) -> Vec<String> {
        self.instances.get(&id).map_or_else(Vec::new, |i| {
            i.documents
                .iter()
                .filter(|d| match &d.navigable {
                    Navigable::Child { container, .. } => self.asker(id, container).is_none(),
                    Navigable::TopLevel(_) => false,
                })
                .map(|d| d.record.name.clone())
                .collect()
        })
    }

    /// The name of the container's node document of the child navigable whose document instance `id`'s browsing
    /// context group knows as `name` (navigable_of's record); None for a top-level traversable's document or a
    /// name no seated document of the group accounts for.
    pub fn container_of(&self, id: InstanceId, name: &str) -> Option<&str> {
        match self.navigable_of(id, name)? {
            Navigable::Child { container, .. } => Some(container),
            Navigable::TopLevel(_) => None,
        }
    }

    /// The navigable a document `name` instance `id` states is the document of, as the zone recorded it: the
    /// record of the nearest name on the walk up from `name` that the zone seated in `id`'s browsing context
    /// group, since a navigation mints its document from the one it supersedes and a child or auxiliary
    /// navigable's first document is seated when the engine states it. None where the walk reaches no seated
    /// document of the group.
    pub fn navigable_of(&self, id: InstanceId, name: &str) -> Option<&Navigable> {
        let group = self.group(id)?;
        let mut n = name;
        loop {
            let held = self
                .instances
                .values()
                .filter(|i| i.group == group)
                .find_map(|i| i.documents.iter().find(|d| d.record.name == n));
            if let Some(d) = held {
                return Some(&d.navigable);
            }
            n = name_parent(n)?;
        }
    }

    /// The documents seated in instance `id`.
    pub fn documents(&self, id: InstanceId) -> impl Iterator<Item = &Seated> {
        self.instances
            .get(&id)
            .into_iter()
            .flat_map(|i| &i.documents)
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

    /// Instance `id` runs a chain across pages, whose attacker opens `pages` after its own (session.rs's join_chains).
    pub fn goes_on_to(&mut self, id: InstanceId, pages: Vec<String>) {
        if let Some(i) = self.instances.get_mut(&id) {
            i.goes_on_to = pages;
        }
    }

    /// Whether the page at `url` is one instance `id` was told its attacker opens.
    pub fn opens(&self, id: InstanceId, url: &str) -> bool {
        self.instances
            .get(&id)
            .is_some_and(|i| i.goes_on_to.iter().any(|p| p == url))
    }

    /// Whether instance `id` may name a document it creates `name`: minted below a document of the instance, and
    /// not a document the zone seated.
    pub fn mintable(&self, id: InstanceId, name: &str) -> bool {
        name_parent(name).is_some_and(|p| self.asker(id, p).is_some())
            && self
                .group(id)
                .is_some_and(|g| self.seated_in(g, name).is_none())
    }

    /// Instance `id`'s fetch for the document `name` it minted was answered with a response of `origin` whose
    /// header list declares `declared`; `name` is one mintable answered.
    pub fn record_minted(
        &mut self,
        id: InstanceId,
        name: &str,
        origin: Origin,
        declared: DeclaredPolicy,
    ) {
        let inst = self.instances.get_mut(&id).unwrap_or_else(|| {
            panic!("a response was recorded for instance {id:?}, which the registry does not hold")
        });
        inst.minted
            .entry(name.to_owned())
            .or_default()
            .push((origin, declared));
    }

    /// Permissions Policy §4.2's policies the zone records for the document `name` of instance `id`, each beside
    /// its document's origin: a seated document's own; each response recorded under a minted name, with the
    /// inherited policy of the seated document it was minted below; and for any other name minted below a
    /// seated document, that document's inherited policy alone. None for a name the instance's records do not
    /// account for.
    /// A child navigable the instance holds is seated with its inherited policy floored by its creator's
    /// (session.rs's child), so a frame ancestor's declared policy bounds every document below it.
    /// Named residual. Not covered: a document no fetch created (an `about:` or srcdoc load, a `javascript:`
    /// result), which the instance does not state, so a name below a seated document is answered whether or
    /// not the instance created it. Next diff: the engine states each document no fetch made, and the zone
    /// answers a name only from what was stated. Its absence shows as a fetch recorded under a name whose
    /// parent no document of the instance ever had, under an instance that misstates its documents.
    pub fn policies(&self, id: InstanceId, name: &str) -> Option<Vec<(Origin, DocumentPolicy)>> {
        let seated = self.asker(id, name)?;
        if seated.record.name == name {
            return Some(vec![(seated.record.origin.clone(), seated.policy())]);
        }
        let inherited = seated.navigable.inherited_policy();
        let recorded = self.instances.get(&id).and_then(|i| i.minted.get(name));
        Some(match recorded {
            Some(responses) => responses
                .iter()
                .map(|(o, d)| {
                    let policy = DocumentPolicy {
                        inherited,
                        declared: d.clone(),
                    };
                    (o.clone(), policy)
                })
                .collect(),
            None => {
                let policy = DocumentPolicy {
                    inherited,
                    declared: DeclaredPolicy::default(),
                };
                vec![(seated.record.origin.clone(), policy)]
            }
        })
    }

    /// The container relation as the zone records it, for a record instance `id` sends about its child navigable's
    /// document `child` to the document holding the container: `id` holds `child` as a child navigable's document
    /// whose container's node document is `parent`. Err is the refusal token.
    pub fn child_of(&self, id: InstanceId, parent: &str, child: &str) -> Result<(), &'static str> {
        let held = self.asker(id, child).filter(|s| s.record.name == child);
        match held.map(|s| &s.navigable) {
            Some(Navigable::Child { container, .. }) if container == parent => Ok(()),
            Some(Navigable::Child { .. }) => Err("blocked-asker:not-parent"),
            _ => Err("blocked-asker:child-not-held"),
        }
    }

    /// HTML §6.4.2 activation notification step 3's ancestor relation as the zone records it, for a notification
    /// instance `id` posts to `parent`: `child` is `parent`'s child (child_of), and the walk from `activated`'s
    /// record (asker) through each child navigable's container reaches `child` before a top-level traversable's
    /// document or a document another instance holds. Err is the refusal token. Each step is to a shorter name
    /// (Navigable::Child), so the walk ends.
    pub fn activation_ancestor(
        &self,
        id: InstanceId,
        parent: &str,
        child: &str,
        activated: &str,
    ) -> Result<(), &'static str> {
        self.child_of(id, parent, child)?;
        let mut n = activated;
        loop {
            let s = self.asker(id, n).ok_or("blocked-activation:not-ancestor")?;
            if s.record.name == child {
                return Ok(());
            }
            match &s.navigable {
                Navigable::Child { container, .. } => n = container,
                Navigable::TopLevel(_) => return Err("blocked-activation:not-ancestor"),
            }
        }
    }

    /// The opener the zone's record allows a navigation minting `minted` in instance `id` to carry: the record of
    /// the nearest top-level document on the walk up from minted's name parent (its navigable's current
    /// document, or the one that document was minted from). Err is the refusal token: a walk that leaves the
    /// instance's documents for another's, or ends at none of the zone's.
    pub fn opener_of(&self, id: InstanceId, minted: &str) -> Result<Option<Opener>, &'static str> {
        let inst = self
            .instances
            .get(&id)
            .ok_or("blocked-asker:navigable-unprovisioned")?;
        let mut n = name_parent(minted).ok_or("blocked-asker:document-not-minted")?;
        loop {
            match inst.documents.iter().find(|d| d.record.name == n) {
                Some(Seated {
                    navigable: Navigable::TopLevel(o),
                    ..
                }) => return Ok(o.clone()),
                Some(_) => {}
                None if self.seated_in(inst.group, n).is_some() => {
                    return Err("blocked-asker:opener-elsewhere");
                }
                None => {}
            }
            n = name_parent(n).ok_or("blocked-asker:opener-unprovisioned")?;
        }
    }
}

/// Whether `name` was minted below `ancestor`: `ancestor` is on the walk up from `name`'s name parent.
fn minted_below(name: &str, ancestor: &str) -> bool {
    let mut n = name;
    while let Some(p) = name_parent(n) {
        if p == ancestor {
            return true;
        }
        n = p;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pay::observed_record;

    #[test]
    fn keys_and_askers() {
        let mut r = Registry::new();
        let g = r.new_group(Role::Person);
        let a = Url::parse("https://www.a.test/x", None).unwrap();
        let k = r.agent_cluster_key(g, &a, false);
        assert_eq!(k, AgentClusterKey::Site("https://a.test".to_owned()));
        // The group's first key for an origin is kept, whatever a later response requests.
        assert_eq!(r.agent_cluster_key(g, &a, true), k);
        let b = Url::parse("https://b.a.test/", None).unwrap();
        assert_eq!(
            r.agent_cluster_key(g, &b, true),
            AgentClusterKey::Origin("https://b.a.test".to_owned())
        );
        // Another group keeps its own historical map.
        let h = r.new_group(Role::Person);
        assert_eq!(
            r.agent_cluster_key(h, &a, true),
            AgentClusterKey::Origin("https://www.a.test".to_owned())
        );
        r.add_instance(InstanceId(1), g, k.clone(), origin_of_url(&a));
        assert_eq!(r.origin(InstanceId(1)), Some(&origin_of_url(&a)));
        assert_eq!(r.group(InstanceId(1)), Some(g));
        r.seat(
            InstanceId(1),
            Seated {
                record: observed_record("d1", "https://www.a.test/x").unwrap(),
                top_level_site: "https://a.test".to_owned(),
                sandbox: 0,
                navigable: Navigable::TopLevel(None),
                declared: DeclaredPolicy::default(),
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
        assert_eq!(r.seated_in(g, "d1.3-0123456789abcdef"), None);
        assert_eq!(r.seated_in(g, "d1"), Some(InstanceId(1)));
        assert_eq!(r.holder("d2"), None);
        assert_eq!(r.cluster(g, &k), Some(InstanceId(1)));
        assert_eq!(r.cluster(h, &k), None);
        let (o1, k1) = r.opaque_origin();
        let (o2, k2) = r.opaque_origin();
        assert!(o1 != o2 && k1 != k2);
    }

    #[test]
    fn openers() {
        let mut r = Registry::new();
        let g = r.new_group(Role::Person);
        let a = Url::parse("https://a.test/", None).unwrap();
        let k = r.agent_cluster_key(g, &a, true);
        r.add_instance(InstanceId(1), g, k, origin_of_url(&a));
        let seat = |r: &mut Registry, id, name: &str, navigable| {
            r.seat(
                id,
                Seated {
                    record: observed_record(name, "https://a.test/").unwrap(),
                    top_level_site: "https://a.test".to_owned(),
                    sandbox: 0,
                    navigable,
                    declared: DeclaredPolicy::default(),
                },
            )
        };
        seat(&mut r, InstanceId(1), "d1", Navigable::TopLevel(None));
        let opener = Opener {
            doc: "d1".to_owned(),
            origin: "https://a.test".to_owned(),
        };
        let popup = "d1.1-0123456789abcdef";
        seat(
            &mut r,
            InstanceId(1),
            popup,
            Navigable::TopLevel(Some(opener.clone())),
        );
        let frame = "d1.2-0123456789abcdef";
        seat(
            &mut r,
            InstanceId(1),
            frame,
            Navigable::Child {
                container: "d1".to_owned(),
                inherited: InheritedPolicy::TOP_LEVEL,
            },
        );
        // A navigation of the popup mints from the popup's document, whose record names its opener; one of a
        // document minted from it walks up to the popup.
        let nav = format!("{popup}.1-0123456789abcdef");
        assert_eq!(r.opener_of(InstanceId(1), &nav), Ok(Some(opener.clone())));
        let deeper = format!("{nav}.4-0123456789abcdef");
        assert_eq!(r.opener_of(InstanceId(1), &deeper), Ok(Some(opener)));
        // The root's own navigation carries the root's (none); a child's record is walked past.
        assert_eq!(
            r.opener_of(InstanceId(1), "d1.9-0123456789abcdef"),
            Ok(None)
        );
        assert_eq!(
            r.opener_of(InstanceId(1), &format!("{frame}.1-0123456789abcdef")),
            Ok(None)
        );
        assert_eq!(
            r.opener_of(InstanceId(1), "d1"),
            Err("blocked-asker:document-not-minted")
        );
        assert_eq!(
            r.opener_of(InstanceId(1), "x.1-0123456789abcdef"),
            Err("blocked-asker:opener-unprovisioned")
        );
        let b = Url::parse("https://b.test/", None).unwrap();
        let kb = r.agent_cluster_key(g, &b, true);
        r.add_instance(InstanceId(2), g, kb, origin_of_url(&b));
        assert_eq!(
            r.opener_of(InstanceId(2), &nav),
            Err("blocked-asker:opener-elsewhere")
        );
    }

    /// HTML §6.4.2's ancestors of a cross-instance child, as the zone's record answers them: the child's container
    /// document, for an activation in the child, in a document minted under it or in a child navigable it
    /// contains, and nothing past a top-level traversable's document on the walk.
    #[test]
    fn activation_ancestors() {
        let mut r = Registry::new();
        let g = r.new_group(Role::Person);
        for (id, url) in [
            (1, "https://a.test/"),
            (2, "https://b.test/"),
            (3, "https://c.test/"),
        ] {
            let u = Url::parse(url, None).unwrap();
            let k = r.agent_cluster_key(g, &u, true);
            r.add_instance(InstanceId(id), g, k, origin_of_url(&u));
        }
        let seat = |r: &mut Registry, id, name: &str, navigable| {
            r.seat(
                InstanceId(id),
                Seated {
                    record: observed_record(name, "https://a.test/").unwrap(),
                    top_level_site: "https://a.test".to_owned(),
                    sandbox: 0,
                    navigable,
                    declared: DeclaredPolicy::default(),
                },
            )
        };
        let child = "d1.1-0123456789abcdef";
        let popup = format!("{child}.2-0123456789abcdef");
        let frame = |container: &str| Navigable::Child {
            container: container.to_owned(),
            inherited: InheritedPolicy::TOP_LEVEL,
        };
        seat(&mut r, 1, "d1", Navigable::TopLevel(None));
        seat(&mut r, 2, child, frame("d1"));
        seat(&mut r, 2, &popup, Navigable::TopLevel(None));
        let grandchild = format!("{child}.3-0123456789abcdef");
        let nested = format!("{child}.4-0123456789abcdef");
        seat(&mut r, 2, &nested, frame(child));
        assert_eq!(
            r.activation_ancestor(
                InstanceId(2),
                "d1",
                child,
                &format!("{nested}.1-0123456789abcdef")
            ),
            Ok(())
        );
        assert_eq!(r.child_documents(InstanceId(2)), vec![child.to_owned()]);
        // A navigation of the child into a third instance names its document after the one it replaces; the
        // zone's record keeps its container's document.
        let navigated = format!("{child}.5-0123456789abcdef");
        seat(&mut r, 3, &navigated, frame("d1"));
        assert_eq!(r.child_of(InstanceId(3), "d1", &navigated), Ok(()));
        assert_eq!(r.container_of(InstanceId(1), &navigated), Some("d1"));
        assert_eq!(r.container_of(InstanceId(1), "d1"), None);
        assert_eq!(r.child_documents(InstanceId(3)), vec![navigated.clone()]);
        assert_eq!(
            r.activation_ancestor(InstanceId(2), "d1", child, child),
            Ok(())
        );
        assert_eq!(
            r.activation_ancestor(InstanceId(2), "d1", child, &grandchild),
            Ok(())
        );
        assert_eq!(
            r.activation_ancestor(InstanceId(1), "d1", child, child),
            Err("blocked-asker:child-not-held")
        );
        assert_eq!(
            r.activation_ancestor(InstanceId(2), "d2", child, child),
            Err("blocked-asker:not-parent")
        );
        assert_eq!(
            r.activation_ancestor(InstanceId(2), "d1", child, "d9"),
            Err("blocked-activation:not-ancestor")
        );
        // A popup the child opened is no descendant of the child's container.
        assert_eq!(
            r.activation_ancestor(InstanceId(2), "d1", child, &popup),
            Err("blocked-activation:not-ancestor")
        );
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

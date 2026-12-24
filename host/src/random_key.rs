//! The random keys the zone states to engine instances (solver/env_record.h's ENV_RANDOM_KEY), from which every random
//! value a page reads is drawn (core/crypto/random_source.h).
//!
//! Each page a person opens has a secret of the system's own randomness, drawn as its document is loaded, so a reload
//! draws anew. The person's world and the solving one that re-executes it stand on one secret, so the two draw the same
//! values and the solving world's requests are the ones the person's made. An instance is stated only a key derived from
//! that secret for its own agent cluster, so a dishonest engine computes no other origin's values, and no two instances of
//! the person's world are ever stated one key, which `Keys::handed` checks: two of them would draw one sequence, and a page
//! encrypting under both would use one initialization vector twice.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use apiclient_zone::document_name::name_parent;
use apiclient_zone::egress_policy::Role;

use crate::registry::{AgentClusterKey, GroupId, InstanceId};

const SIZE: usize = 32;
const LINE: &str = "random-key 0 ";

/// HMAC-SHA-256 (RFC 2104) of `parts` in a row, under `key`.
fn hmac_sha256(key: &[u8; SIZE], parts: &[&[u8]]) -> [u8; SIZE] {
    let pad = |x: u8| {
        let mut block = [x; 64];
        for (b, k) in block.iter_mut().zip(key) {
            *b ^= k;
        }
        block
    };
    let mut inner = Sha256::new_with_prefix(pad(0x36));
    for p in parts {
        inner.update(p);
    }
    Sha256::new_with_prefix(pad(0x5c))
        .chain_update(inner.finalize())
        .finalize()
        .into()
}

/// A page's secret, or that of a browsing context group a document of the page opened. It has no `Debug`, so no log can
/// state it.
#[derive(Clone)]
pub struct PageSecret([u8; SIZE]);

impl PageSecret {
    /// A new page's.
    pub fn draw() -> PageSecret {
        let mut s = [0; SIZE];
        apiclient_sandbox::platform::fill_random(&mut s);
        PageSecret(s)
    }

    fn derive(&self, what: &str, label: &str, nth: u32) -> [u8; SIZE] {
        hmac_sha256(
            &self.0,
            &[what.as_bytes(), &[0], &nth.to_le_bytes(), label.as_bytes()],
        )
    }

    /// The key of the instance the page's own document is seated in.
    pub fn root_key(&self) -> RandomKey {
        RandomKey(self.derive("root", "", 0))
    }
}

/// One instance's random key.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RandomKey([u8; SIZE]);

impl RandomKey {
    /// The key's line of the environment an instance adopts.
    pub fn line(&self) -> String {
        let hex: String = self.0.iter().map(|b| format!("{b:02x}")).collect();
        format!("{LINE}{hex}\n")
    }

    /// The key the environment `lines` state, the zone's own writing of a park; None for a park of a build that stated
    /// none, whose module digest is another's, so only its recipes are read and its paths draw anew.
    pub fn of_environment(lines: &str) -> Option<RandomKey> {
        let hex = lines.lines().find_map(|l| l.strip_prefix(LINE))?;
        assert!(
            hex.len() == 2 * SIZE && hex.bytes().all(|b| b.is_ascii_hexdigit()),
            "a park the zone kept states a random key of another form"
        );
        let mut k = [0; SIZE];
        for (b, at) in k.iter_mut().zip((0..).step_by(2)) {
            *b = u8::from_str_radix(&hex[at..at + 2], 16).expect("two hexadecimal digits");
        }
        Some(RandomKey(k))
    }
}

/// A document's name below its page's root, which the person's world and its re-execution share (registry.rs's names).
fn below_root(name: &str) -> &str {
    let mut root = name;
    while let Some(p) = name_parent(root) {
        root = p;
    }
    &name[root.len()..]
}

/// The secret of each browsing context group and the key of each instance.
#[derive(Default)]
pub struct Keys {
    groups: BTreeMap<GroupId, PageSecret>,
    /// How many of each group's keys and secrets were derived under one label.
    derived: BTreeMap<(GroupId, String), u32>,
    instances: BTreeMap<InstanceId, RandomKey>,
    person: BTreeSet<RandomKey>,
}

impl Keys {
    /// `group` was made for a page of this secret.
    pub fn page(&mut self, group: GroupId, secret: PageSecret) {
        let was = self.groups.insert(group, secret);
        assert!(
            was.is_none(),
            "a browsing context group was given a second page secret"
        );
    }

    fn nth(&mut self, group: GroupId, label: &str) -> (PageSecret, u32) {
        let secret = self
            .groups
            .get(&group)
            .expect("every browsing context group is made with a page secret")
            .clone();
        let n = self.derived.entry((group, label.to_owned())).or_insert(0);
        *n += 1;
        (secret, *n)
    }

    /// `group` was made by a document of `opener` for the document `name`.
    pub fn opened(&mut self, opener: GroupId, name: &str, group: GroupId) {
        let label = below_root(name).to_owned();
        let (secret, nth) = self.nth(opener, &format!("group {label}"));
        self.page(group, PageSecret(secret.derive("group", &label, nth)));
    }

    /// The key of the next instance of `cluster` in `group`, whose first document is `name`. An opaque origin's cluster is
    /// named by that document, since the zone's id for the origin differs between the person's world and the solving one.
    /// Named residual. Not covered: a solving instance that goes on to the person's next page in the same cluster, which
    /// keeps its first page's key where the person's new instance has another. Next diff states that key with the joined
    /// document. Absence shows as: requests carrying a random value answered `replay-unobserved` after the person followed a
    /// link within a site.
    pub fn next(
        &mut self,
        group: GroupId,
        cluster: &AgentClusterKey,
        opaque: bool,
        name: &str,
    ) -> RandomKey {
        let label = match cluster {
            _ if opaque => format!("opaque {}", below_root(name)),
            AgentClusterKey::Site(s) => format!("site {s}"),
            AgentClusterKey::Origin(o) => format!("origin {o}"),
        };
        let (secret, nth) = self.nth(group, &label);
        RandomKey(secret.derive("cluster", &label, nth))
    }

    /// Instance `id` of `role` was stated `key`.
    pub fn handed(&mut self, id: InstanceId, role: Role, key: RandomKey) {
        if role == Role::Person {
            assert!(
                self.person.insert(key.clone()),
                "two instances of the person's world were stated one random key, so they draw the same values"
            );
        }
        self.instances.insert(id, key);
    }

    /// The key instance `id` runs under.
    pub fn of(&self, id: InstanceId) -> &RandomKey {
        self.instances
            .get(&id)
            .expect("every instance is stated a random key before its document")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Registry;

    /// RFC 4231 §4.3's test case 2, whose key is padded with zeros to `SIZE` as HMAC pads it to the block.
    #[test]
    fn the_mac_is_rfc_4231s() {
        let mut key = [0; SIZE];
        key[..4].copy_from_slice(b"Jefe");
        let mac = RandomKey(hmac_sha256(&key, &[b"what do ya want ", b"for nothing?"]));
        assert_eq!(
            mac.line(),
            "random-key 0 5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843\n"
        );
    }

    fn site(s: &str) -> AgentClusterKey {
        AgentClusterKey::Site(s.to_owned())
    }

    #[test]
    fn two_loads_of_a_page_have_two_keys() {
        assert!(PageSecret::draw().root_key() != PageSecret::draw().root_key());
    }

    #[test]
    fn the_person_and_the_solver_of_a_page_share_each_clusters_key_and_two_clusters_share_none() {
        let (mut r, mut k) = (Registry::new(), Keys::default());
        let (p, s) = (r.new_group(Role::Person), r.new_group(Role::Solving));
        let page = PageSecret::draw();
        k.page(p, page.clone());
        k.page(s, page);
        let h = "0-0123456789abcdef";
        let (pn, sn) = (format!("p1.{h}"), format!("d1.{h}"));
        let a = k.next(p, &site("a.example"), false, &pn);
        assert!(a == k.next(s, &site("a.example"), false, &sn));
        let b = k.next(p, &site("b.example"), false, &pn);
        assert!(a != b);
        // The cluster's second instance in the group is another agent.
        assert!(a != k.next(p, &site("a.example"), false, &pn));
        let opaque = |n: u32| AgentClusterKey::Origin(format!("opaque:{n}"));
        assert!(k.next(p, &opaque(1), true, &pn) == k.next(s, &opaque(2), true, &sn));
        let (pp, sp) = (r.new_group(Role::Person), r.new_group(Role::Solving));
        k.opened(p, &pn, pp);
        k.opened(s, &sn, sp);
        let popup = k.next(pp, &site("a.example"), false, &pn);
        assert!(popup == k.next(sp, &site("a.example"), false, &sn));
        assert!(popup != a);
    }

    #[test]
    #[should_panic(expected = "stated one random key")]
    fn one_key_for_two_of_the_persons_instances_ends_the_host() {
        let (mut k, key) = (Keys::default(), PageSecret::draw().root_key());
        k.handed(InstanceId(1), Role::Person, key.clone());
        k.handed(InstanceId(2), Role::Solving, key.clone());
        k.handed(InstanceId(3), Role::Person, key);
    }

    #[test]
    fn a_park_keeps_the_key_it_ran_under() {
        let key = PageSecret::draw().root_key();
        let lines = format!("wall-clock 0 5\n{}platform 0 x\n", key.line());
        assert!(RandomKey::of_environment(&lines) == Some(key));
        assert!(RandomKey::of_environment("wall-clock 0 5\n").is_none());
    }
}

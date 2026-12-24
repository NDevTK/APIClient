//! The records grouped by endpoint (docs/spec/tool-output.md), and the endpoint that takes each address the person's page
//! sent a request to. A record stands in the group of its address's template, and a change of it moves it at most from one
//! group to another. An address of the page's is joined to the closest template that takes it, a reading that is made
//! again when a template comes or goes and that merges nothing.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::egress_url::origin_serialization;
use apiclient_view::endpoint::{GroupKey, GroupParam, GroupRow, Operation, Part, RequestKind};
use apiclient_view::identity::Identity;
use apiclient_view::surface::{ApiRow, Provenance, RecordClass, Root};
use url::Url;

use crate::splits::{self, Splits};
use crate::template::{self, Piece};

/// How many of a param's values a group's row shows, a placeholder no measurement stands behind.
const SHOWN_VALUES: usize = 4;

/// A record, by its partition and identity.
type Member = (String, Identity);

/// What a group keeps of one of its records.
#[derive(Debug)]
struct Held {
    kind: RequestKind,
    provenance: Provenance,
    security: bool,
    /// The values it holds at each param, in the template's order.
    values: Vec<Vec<String>>,
}

/// One endpoint's records.
#[derive(Debug)]
struct Group {
    /// The key with its unknowns called as the records that computed them call them, where one did.
    label: GroupKey,
    records: BTreeMap<Member, Held>,
    /// The page's own addresses it takes.
    observed: BTreeSet<GroupKey>,
}

/// What two addresses one template takes share: their origin, their method and how many segments their paths have.
type Shape = (String, String, usize);

#[derive(Debug, Default)]
pub struct Groups {
    groups: HashMap<GroupKey, Group>,
    of: HashMap<Member, Vec<GroupKey>>,
    /// The groups that take more than their own key, and the page's own addresses, each by its shape.
    open: HashMap<Shape, BTreeSet<GroupKey>>,
    addresses: HashMap<Shape, BTreeSet<GroupKey>>,
    /// Each of the page's addresses that a group takes, with that group.
    joined: HashMap<GroupKey, GroupKey>,
}

/// What a change moved: each group's row, None where it holds no record any more, and each of the page's addresses with
/// the group that takes it now.
#[derive(Debug, Default)]
pub struct Moved {
    pub groups: Vec<(GroupKey, Option<GroupRow>)>,
    pub observed: Vec<(GroupKey, Option<GroupKey>)>,
}

fn shape(k: &GroupKey) -> Shape {
    (k.origin.clone(), k.method.clone(), k.template.len())
}

/// Whether `group` takes the address `address` of its shape: its template does, and the operation is its own or one it
/// states none of. An address whose origin no run determined is no request of the page's to one.
fn takes(group: &GroupKey, address: &GroupKey) -> bool {
    !group.origin.is_empty()
        && (group.operation.is_none() || group.operation == address.operation)
        && template::takes(&group.template, &address.template)
}

/// `label` with each unknown called as `with` calls it, where `with` computed it and `label` did not.
fn relabel(label: &mut GroupKey, with: &GroupKey) {
    debug_assert_eq!(*label, *with, "two endpoints' labels are one");
    for (a, b) in label.template.iter_mut().zip(&with.template) {
        if let (Part::Param { basis, .. }, Part::Param { basis: from, .. }) = (&*a, b)
            && from < basis
        {
            *a = b.clone();
        }
    }
}

/// The first example of the path param the hole spelled `text` stands for.
fn examples<'a>(a: &'a ApiRow, text: &str) -> impl Iterator<Item = &'a str> {
    let name = text.trim_start_matches('{').trim_end_matches('}');
    let of = a
        .params
        .iter()
        .find(|p| p.location == "path" && p.name == name);
    of.into_iter()
        .flat_map(|p| p.examples.iter().map(|e| e.text.as_str()))
}

/// The origin `a`'s request goes to and the pieces of its path. An address that begins with an unknown is read with its
/// example there; where it has none, or the example is no URL, that unknown stands for the origin.
fn address(a: &ApiRow) -> (String, Vec<Piece>) {
    let mut spans = a.address_spans.iter();
    let start = match &a.resolved {
        Some(r) => {
            spans.next();
            Url::parse(r, None)
        }
        None => {
            let base = Url::parse(&a.partition, None);
            let first = a.address_spans.first();
            let example = first.and_then(|s| examples(a, &s.text).next());
            let url = example.and_then(|e| Url::parse(e, base.as_ref()));
            if url.is_some() {
                spans.next();
            }
            url
        }
    };
    let mut pieces = Vec::new();
    let first = a.address_spans.first();
    let unknown = first.filter(|s| s.root != Root::Literal);
    let unknown = unknown.map_or(String::new(), |s| s.text.clone());
    let origin = start.map_or(unknown, |u| {
        let path = u.path();
        pieces.push(Piece::Text(
            path.strip_prefix('/').unwrap_or(path).to_owned(),
        ));
        origin_serialization(&u)
    });
    pieces.extend(spans.map(|s| match s.root {
        Root::Literal => Piece::Text(s.text.clone()),
        _ => Piece::Hole {
            text: s.text.clone(),
            values: examples(a, &s.text).map(str::to_owned).collect(),
        },
    }));
    (origin, pieces)
}

/// The endpoint `a`'s request goes to under the reader's `splits`, whatever its operation, and the values it holds at each
/// of the template's params.
pub fn key_of(a: &ApiRow, splits: &Splits) -> (GroupKey, Vec<Vec<String>>) {
    let (origin, pieces) = address(a);
    let (template, mut values) = template::of_pieces(&pieces, a.kind == RequestKind::Asset);
    let mut key = GroupKey {
        origin,
        method: a.method.clone(),
        template,
        operation: None,
    };
    splits.apply(&mut key, &mut values);
    (key, values)
}

impl Groups {
    /// Record `a` as it stands now, under the reader's `splits`.
    pub fn put(&mut self, a: &ApiRow, splits: &Splits) -> Moved {
        let (key, values) = key_of(a, splits);
        let keys = if a.operations.is_empty() {
            vec![key]
        } else {
            let of = |o: &Operation| GroupKey {
                operation: Some(o.clone()),
                ..key.clone()
            };
            a.operations.iter().map(of).collect()
        };
        let member = (a.partition.clone(), a.identity);
        let was = self.of.insert(member.clone(), keys.clone());
        let mut touched = BTreeSet::new();
        let mut observed = Vec::new();
        for was in was.into_iter().flatten().filter(|w| !keys.contains(w)) {
            let g = self.groups.get_mut(&was);
            let g = g.expect("a record's group holds it");
            g.records.remove(&member);
            if g.records.is_empty() {
                self.gone(&was, &mut touched, &mut observed);
            }
            touched.insert(was);
        }
        for key in keys {
            if !self.groups.contains_key(&key) {
                self.come(&key, &mut touched, &mut observed);
            }
            let g = self.groups.get_mut(&key);
            let g = g.expect("the record's group was just made");
            relabel(&mut g.label, &key);
            let held = Held {
                kind: a.kind,
                provenance: a.provenance,
                security: a.class == RecordClass::SecurityApi,
                values: values.clone(),
            };
            g.records.insert(member.clone(), held);
            touched.insert(key);
        }
        self.moved(touched, observed, splits)
    }

    /// The records of every endpoint of `key`'s template, whatever its method, operation and splits.
    pub fn alike(&self, key: &GroupKey) -> BTreeSet<Member> {
        let alike = self.groups.iter().filter(|(k, _)| splits::alike(k, key));
        alike.flat_map(|(_, g)| g.records.keys().cloned()).collect()
    }

    /// `address` is no endpoint the page sent a request to any more, its requests standing under others.
    pub fn forget(&mut self, address: &GroupKey, splits: &Splits) -> Moved {
        let mut touched = BTreeSet::new();
        let mut observed = Vec::new();
        self.join(address, None, &mut touched, &mut observed);
        if let Some(all) = self.addresses.get_mut(&shape(address)) {
            all.remove(address);
        }
        self.moved(touched, Vec::new(), splits)
    }

    /// `address`, an endpoint the person's page sent a request to.
    pub fn observe(&mut self, address: &GroupKey, splits: &Splits) -> Moved {
        let new = self
            .addresses
            .entry(shape(address))
            .or_default()
            .insert(address.clone());
        let mut touched = BTreeSet::new();
        let mut observed = Vec::new();
        if new {
            self.join(address, self.closest(address), &mut touched, &mut observed);
        }
        self.moved(touched, observed, splits)
    }

    fn moved(
        &self,
        touched: BTreeSet<GroupKey>,
        observed: Vec<(GroupKey, Option<GroupKey>)>,
        splits: &Splits,
    ) -> Moved {
        let groups = touched.into_iter().map(|k| {
            let row = self.groups.get(&k).map(|g| row(g, splits.of(&k)));
            (k, row)
        });
        Moved {
            groups: groups.collect(),
            observed,
        }
    }

    /// The closest group that takes `address`: its own key's, else one of its operation before one that states none, and
    /// of those the closer template.
    fn closest(&self, address: &GroupKey) -> Option<GroupKey> {
        if self.groups.contains_key(address) {
            return Some(address.clone());
        }
        let near = self.open.get(&shape(address))?;
        let order = |a: &&GroupKey, b: &&GroupKey| {
            let own = |k: &GroupKey| k.operation.is_some();
            own(a)
                .cmp(&own(b))
                .then_with(|| template::closer(&a.template, &b.template))
                .then_with(|| b.cmp(a))
        };
        near.iter()
            .filter(|k| takes(k, address))
            .max_by(order)
            .cloned()
    }

    /// `address` taken by `group` from now on.
    fn join(
        &mut self,
        address: &GroupKey,
        group: Option<GroupKey>,
        touched: &mut BTreeSet<GroupKey>,
        observed: &mut Vec<(GroupKey, Option<GroupKey>)>,
    ) {
        let was = match &group {
            Some(g) => self.joined.insert(address.clone(), g.clone()),
            None => self.joined.remove(address),
        };
        if was == group {
            return;
        }
        if let Some(was) = was {
            if let Some(g) = self.groups.get_mut(&was) {
                g.observed.remove(address);
            }
            touched.insert(was);
        }
        if let Some(k) = &group {
            let g = self.groups.get_mut(k);
            let g = g.expect("an address is joined to a group that stands");
            g.observed.insert(address.clone());
            touched.insert(k.clone());
        }
        observed.push((address.clone(), group));
    }

    /// The group of `key`, which has no record yet, with the page's addresses it takes from a less close one.
    fn come(
        &mut self,
        key: &GroupKey,
        touched: &mut BTreeSet<GroupKey>,
        observed: &mut Vec<(GroupKey, Option<GroupKey>)>,
    ) {
        self.groups.insert(
            key.clone(),
            Group {
                label: key.clone(),
                records: BTreeMap::new(),
                observed: BTreeSet::new(),
            },
        );
        let open = self.open.entry(shape(key)).or_default();
        open.insert(key.clone());
        let all = self.addresses.get(&shape(key)).into_iter().flatten();
        let near: Vec<GroupKey> = all.filter(|a| takes(key, a)).cloned().collect();
        for a in near {
            self.join(&a, self.closest(&a), touched, observed);
        }
    }

    /// The group of `key` away, its last record gone, and each address it took joined to the closest one left.
    fn gone(
        &mut self,
        key: &GroupKey,
        touched: &mut BTreeSet<GroupKey>,
        observed: &mut Vec<(GroupKey, Option<GroupKey>)>,
    ) {
        let g = self.groups.remove(key);
        let g = g.expect("a group that lost its last record");
        if let Some(near) = self.open.get_mut(&shape(key)) {
            near.remove(key);
        }
        for a in &g.observed {
            self.join(a, self.closest(a), touched, observed);
        }
    }
}

fn row(g: &Group, split: Vec<usize>) -> GroupRow {
    let records = &g.records;
    let grade = |p: Provenance| records.values().filter(|h| h.provenance == p).count();
    let params = g.label.template.iter().filter_map(|p| match p {
        Part::Literal(_) => None,
        Part::Param { name, basis, .. } => Some((name, *basis)),
    });
    let params = params.enumerate().map(|(k, (name, basis))| {
        let values: BTreeSet<&String> = records.values().flat_map(|h| &h.values[k]).collect();
        GroupParam {
            name: name.clone(),
            basis,
            distinct: values.len(),
            values: values.into_iter().take(SHOWN_VALUES).cloned().collect(),
        }
    });
    GroupRow {
        key: g.label.clone(),
        kind: records
            .values()
            .map(|h| h.kind)
            .min()
            .expect("a group that stands holds a record"),
        records: records.keys().cloned().collect(),
        grades: [
            grade(Provenance::Observed),
            grade(Provenance::Derived),
            grade(Provenance::Forced),
        ],
        security: records.values().filter(|h| h.security).count(),
        params: params.collect(),
        observed: g.observed.iter().cloned().collect(),
        split,
    }
}

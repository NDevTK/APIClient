//! The records grouped by endpoint (docs/spec/tool-output.md), and the endpoint that takes each address the person's page
//! sent a request to. A record stands in the group of its address's template, and a change of it moves it at most from one
//! group to another. An address of the page's is joined to the closest template that takes it, a reading that is made
//! again when a template comes or goes and that merges nothing.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::egress_url::origin_serialization;
use apiclient_view::endpoint::{GroupKey, GroupParam, GroupRow, Operation, Part, RequestKind};
use apiclient_view::identity::Identity;
use apiclient_view::surface::{ApiRow, Provenance};
use apiclient_view::unknown::Unknown;
use url::Url;

use crate::forms::{Form, Unled};
use crate::splits::{self, Splits};
use crate::template::{self, Piece};

/// How many of a param's values a group's row shows, a placeholder no measurement stands behind.
const SHOWN_VALUES: usize = 4;

/// A record, by its partition and identity.
pub type Member = (String, Identity);

/// What a group keeps of one of its records.
#[derive(Debug)]
struct Held {
    kind: RequestKind,
    provenance: Provenance,
    /// The values it holds at each param, in the template's order.
    values: Vec<Vec<String>>,
    form: Form,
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

/// What a change moved: each group's row, None where it holds no record any more, each of the page's addresses with the
/// group that takes it now, and whether each record there that an attacker brought about is reachable.
#[derive(Debug, Default)]
pub struct Moved {
    pub groups: Vec<(GroupKey, Option<GroupRow>)>,
    pub observed: Vec<(GroupKey, Option<GroupKey>)>,
    pub reachable: Vec<(Member, bool)>,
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

/// The origin `a`'s request goes to and the pieces of its path. An address that begins with an unknown is read with its
/// example there; where it has none, or the example is no URL, that unknown stands for the origin, behind the scheme where
/// the page wrote one. An unknown whose example holds the `?` ends the path.
fn address(a: &ApiRow) -> (String, Vec<Piece>) {
    let mut spans = a.address.iter();
    let first = a.address.first();
    let start = match &a.resolved {
        Some(r) => {
            spans.next();
            Url::parse(r, None)
        }
        None => {
            let base = Url::parse(&a.partition, None);
            let example = first.and_then(|of| of.text.as_deref());
            let url = example.and_then(|e| Url::parse(e, base.as_ref()));
            if url.is_some() {
                spans.next();
            }
            url
        }
    };
    let mut pieces = Vec::new();
    let origin = match start {
        Some(u) => {
            let path = u.path();
            pieces.push(Piece::Text(
                path.strip_prefix('/').unwrap_or(path).to_owned(),
            ));
            origin_serialization(&u)
        }
        None => {
            let of = first.filter(|of| of.unknown.is_none());
            let scheme = of.and_then(|of| of.text.as_deref());
            let scheme = scheme.filter(|text| text.ends_with("://"));
            let host = match scheme {
                Some(_) => a.address.get(1),
                None => first,
            };
            let host = host.and_then(|of| of.unknown.as_ref());
            if host.is_some() {
                spans
                    .by_ref()
                    .take(1 + usize::from(scheme.is_some()))
                    .for_each(drop);
            }
            let host = host.map(Unknown::spelled).unwrap_or_default();
            scheme.unwrap_or_default().to_owned() + &host
        }
    };
    let begins = pieces.is_empty();
    for of in spans {
        if of.unknown.is_none() {
            let text = of.spelled();
            let is_first = begins && pieces.is_empty();
            let text = text.strip_prefix('/').filter(|_| is_first).unwrap_or(&text);
            pieces.push(Piece::Text(text.to_owned()));
            continue;
        }
        let cut = of.text.as_deref().and_then(|text| text.split_once('?'));
        let path = cut.map(|(path, _)| path).or(of.text.as_deref());
        if cut.is_none_or(|(path, _)| !path.is_empty()) {
            let word = || of.unknown.as_ref()?.word();
            pieces.push(Piece::Hole {
                name: of.name().or_else(word).map(str::to_owned),
                values: path.iter().map(|path| (*path).to_owned()).collect(),
            });
        }
        if cut.is_some() {
            break;
        }
    }
    (origin, pieces)
}

/// The endpoint `a`'s request goes to under the reader's `splits`, whatever its operation, and the values it holds at each
/// of the template's params.
pub fn key_of(a: &ApiRow, splits: &Splits) -> (GroupKey, Vec<Vec<String>>) {
    let (mut key, mut values) = unsplit(a);
    splits.apply(&mut key, &mut values);
    (key, values)
}

fn unsplit(a: &ApiRow) -> (GroupKey, Vec<Vec<String>>) {
    let (origin, pieces) = address(a);
    let (template, values) = template::of_pieces(&pieces, a.kind == RequestKind::Asset);
    let key = GroupKey {
        origin,
        method: a.method.spelled(),
        template,
        operation: None,
    };
    (key, values)
}

/// Whether a run determined where `a`'s request goes: its origin, and of its path a segment of the page's own or a value for each
/// unknown.
pub fn is_determined(a: &ApiRow) -> bool {
    let (key, values) = unsplit(a);
    let is_own = |part: &Part| matches!(part, Part::Literal(text) if !text.is_empty());
    !key.origin.is_empty()
        && !key.origin.contains('{')
        && (key.template.iter().any(is_own) || values.iter().all(|of| !of.is_empty()))
}

/// The endpoints that `a`'s request is of, one for each operation that it states, before any split.
pub fn endpoints(a: &ApiRow) -> Vec<GroupKey> {
    of_operations(unsplit(a).0, a)
}

fn of_operations(key: GroupKey, a: &ApiRow) -> Vec<GroupKey> {
    if a.operations.is_empty() {
        return vec![key];
    }
    let of = |o: &Operation| GroupKey {
        operation: Some(o.clone()),
        ..key.clone()
    };
    a.operations.iter().map(of).collect()
}

impl Groups {
    /// Record `a` as it stands now, under the reader's `splits`.
    pub fn put(&mut self, a: &ApiRow, splits: &Splits) -> Moved {
        let (key, values) = key_of(a, splits);
        let keys = of_operations(key, a);
        let member = (a.partition.clone(), a.identity);
        let was = self.of.insert(member.clone(), keys.clone());
        let mut touched = BTreeSet::new();
        let mut observed = Vec::new();
        let was = was.into_iter().flatten();
        for was in was.filter(|was| !keys.contains(was)) {
            self.leaves(&member, was, &mut touched, &mut observed);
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
                values: values.clone(),
                form: Form::of(a),
            };
            g.records.insert(member.clone(), held);
            touched.insert(key);
        }
        self.moved(touched, observed, splits)
    }

    /// The record is there no more.
    pub fn remove(&mut self, member: &Member, splits: &Splits) -> Moved {
        let (mut touched, mut observed) = (BTreeSet::new(), Vec::new());
        for was in self.of.remove(member).into_iter().flatten() {
            self.leaves(member, was, &mut touched, &mut observed);
        }
        self.moved(touched, observed, splits)
    }

    fn leaves(
        &mut self,
        member: &Member,
        was: GroupKey,
        touched: &mut BTreeSet<GroupKey>,
        observed: &mut Vec<(GroupKey, Option<GroupKey>)>,
    ) {
        let g = self.groups.get_mut(&was);
        let g = g.expect("a record's group holds it");
        g.records.remove(member);
        if g.records.is_empty() {
            self.gone(&was, touched, observed);
        }
        touched.insert(was);
    }

    /// The records of every endpoint of `key`'s template, whatever its method, operation and splits.
    pub fn alike(&self, key: &GroupKey) -> BTreeSet<Member> {
        let alike = self.groups.iter().filter(|(k, _)| splits::alike(k, key));
        alike.flat_map(|(_, g)| g.records.keys().cloned()).collect()
    }

    /// The endpoint whose reply likely lists what stands at param `at` of `key`'s path: the one that the page asks for with GET at the path before
    /// that, with or without a `/` at its end.
    ///
    /// A heuristic: of 1,009 such places that five published apps have no value for, 430 have one (`testing/apps.mjs`, 2026-12-27: Airflow 197 of
    /// 227, Open WebUI 134 of 330, NocoDB 95 of 387, MLflow 4 of 62, Directus none of 3).
    pub fn list_of(&self, key: &GroupKey, at: usize) -> Option<&GroupKey> {
        if !matches!(key.template.get(at), Some(Part::Param { .. })) || at == 0 {
            return None;
        }
        let mut list = GroupKey {
            method: "GET".to_owned(),
            template: key.template[..at].to_vec(),
            operation: None,
            ..key.clone()
        };
        let find = |list: &GroupKey| {
            let addresses = self.addresses.get(&shape(list));
            let sent = addresses.and_then(|all| all.get(list));
            self.groups.get_key_value(list).map(|of| of.0).or(sent)
        };
        find(&list).or_else(|| {
            list.template.push(Part::Literal(String::new()));
            find(&list)
        })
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
        let reachable = self.reachable(&touched);
        let groups = touched.into_iter().map(|k| {
            let row = self.groups.get(&k).map(|g| row(g, splits.of(&k)));
            (k, row)
        });
        Moved {
            groups: groups.collect(),
            observed,
            reachable,
        }
    }

    /// Whether each record of these groups that an attacker brought about is one of a request that the page does not make by itself. One that states
    /// several operations is where one of them is.
    fn reachable(&self, touched: &BTreeSet<GroupKey>) -> Vec<(Member, bool)> {
        let held = touched.iter().filter_map(|key| self.groups.get(key));
        let led =
            held.flat_map(|group| group.records.iter().filter(|(_, held)| held.form.is_led()));
        let led: BTreeSet<&Member> = led.map(|(member, _)| member).collect();
        let mut unled: HashMap<(&GroupKey, &str), Unled<'_>> = HashMap::new();
        let mut is_reachable = |member: &'_ Member| {
            let mut all = self.of[member].iter();
            all.any(|key| {
                let records = &self.groups[key].records;
                let (own, _) = self.of.get_key_value(member).expect("it has groups");
                let unled = unled.entry((key, &own.0)).or_insert_with(|| {
                    let mut all = Unled::default();
                    let page = records.iter().filter(|(of, _)| of.0 == own.0);
                    page.for_each(|(_, held)| all.add(&held.form));
                    all
                });
                records[member].form.is_reachable(unled)
            })
        };
        let judged = led.into_iter().map(|of| (of.clone(), is_reachable(of)));
        judged.collect()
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

    /// Those that take requests to the address: one, or one for each operation there that a record states. Where none does it is one of which the
    /// solver knows no text for an unknown.
    pub fn at(&self, address: &GroupKey) -> Vec<GroupKey> {
        if let Some(of) = self.closest(address) {
            return vec![of];
        }
        let there = || self.groups.keys().filter(|of| shape(of) == shape(address));
        let is_at = |of: &&GroupKey| {
            of.template == address.template || template::takes(&of.template, &address.template)
        };
        let all: Vec<GroupKey> = there().filter(is_at).cloned().collect();
        if !all.is_empty() {
            return all;
        }
        let is_empty = |of: &&GroupKey| template::takes_empty(&of.template, &address.template);
        there().filter(is_empty).cloned().collect()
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
        params: params.collect(),
        observed: g.observed.iter().cloned().collect(),
        split,
    }
}

//! The trusted zone's record store: what is known of the pages of this session, the one copy that the browser's solver panel
//! reads. A row stands in the partition of the origin that this zone stamped on whoever stated it, never the engine's word: a row
//! that an engine could write into another origin's partition would speak for another page.
//!
//! Of it only the reader's splits of an endpoint's guesses outlive the session (splits.rs), which who opens it keeps.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use apiclient_view::endpoint::{GroupKey, Sender, Sent};
use apiclient_view::identity::Identity;
use apiclient_view::surface::{
    ApiRow, Attacked, Body, BodyContent, Construct, Feed, FindingRow, GapRow, Row, RowKey, SentHere,
};

use crate::groups::{self, Groups, Moved};
use crate::json_fields::{self, Way};
use crate::observed::{self, Endpoint, Exchange, Kept};
use crate::splits::{self, Splits};

#[derive(Debug)]
pub struct RecordStore {
    /// The solver panel's rows.
    feed: Feed,
    /// How many pages came to each gap, by partition and construct, and whether one did on the visit's path.
    gap_totals: HashMap<(String, Construct), (u64, bool)>,
    /// The guesses of an endpoint's unknowns the reader split.
    splits: Splits,
    /// They are others than `takes_splits` gave last.
    has_split: bool,
    /// The API records by endpoint.
    groups: Groups,
    /// The endpoints the person's page sent requests to.
    observed: HashMap<GroupKey, Endpoint>,
    /// Who had a request sent to each address, and what came of the last.
    sent: HashMap<GroupKey, BTreeMap<Sender, Sent>>,
    /// Which lists of the bodies sent to an address are read by their places (json_fields.rs), by the address, its method and no operation.
    laid: HashMap<GroupKey, BTreeSet<Way>>,
    /// The documents each API record was seen in, by the session's numbers for the zone's records of them.
    seen_in: HashMap<RowKey, Vec<usize>>,
}

impl RecordStore {
    /// One that knows of no page, with what the reader split before.
    pub fn with(splits: Splits) -> RecordStore {
        RecordStore {
            feed: Feed::default(),
            gap_totals: HashMap::new(),
            splits,
            has_split: false,
            groups: Groups::default(),
            observed: HashMap::new(),
            sent: HashMap::new(),
            laid: HashMap::new(),
            seen_in: HashMap::new(),
        }
    }

    /// A request of a page that is solved, as its row, with the session's number for the zone's record of its document.
    pub fn solved(&mut self, row: ApiRow, document: usize) {
        let key = RowKey::Record(row.partition.clone(), row.identity);
        let seen = self.seen_in.entry(key).or_default();
        if !seen.contains(&document) {
            seen.push(document);
        }
        self.api_row(row);
    }

    /// What was found on a page that is solved. A finding is told once: by what it is, and not by the text that proved it. One in the
    /// site's own origin takes the place of one in a sandbox without it, and one with fewer steps that of a longer one.
    pub fn found(&mut self, row: FindingRow) {
        let key = RowKey::Record(row.partition.clone(), row.identity);
        let is_worse = |known: &Row| match known {
            Row::Finding(known) => {
                let rank = |of: &FindingRow| (of.is_apart, of.is_silent, of.attack.len());
                rank(known) > rank(&row)
            }
            _ => unreachable!("the identity of a finding is that of no other row"),
        };
        if self.feed.get(&key).is_none_or(is_worse) {
            self.feed.upsert(Row::Finding(Box::new(row)));
        }
    }

    /// What a page that is solved came to and that is not built. `on_visit`: on the path that a visit takes. `is_again`: this page came
    /// to it before, on another. Whether no page of its origin did yet, or none on the visit's path where this one does.
    pub fn lacks(
        &mut self,
        partition: &str,
        construct: Construct,
        on_visit: bool,
        is_again: bool,
    ) -> bool {
        let of = (partition.to_owned(), construct.clone());
        let (total, visits) = self.gap_totals.entry(of).or_insert((0, false));
        let is_new = *total == 0 || on_visit && !*visits;
        *total += u64::from(!is_again);
        *visits |= on_visit;
        let (reached, on_visit) = (*total, *visits);
        self.feed.upsert(Row::Gap(GapRow {
            partition: partition.to_owned(),
            construct,
            reached,
            on_visit,
        }));
        is_new
    }

    /// An exchange of the person's world, which the zone recorded, added to the row of each endpoint it was sent to, with
    /// the session's number for the zone's record of the document that sent it; the endpoints where it is the first of its
    /// shape.
    pub fn observed(&mut self, x: Exchange, document: Option<usize>) -> Vec<GroupKey> {
        let sent = Kept {
            exchange: x,
            documents: document.into_iter().collect(),
            times: 1,
        };
        self.sent(&sent, |_| true)
    }

    /// This came of a request that `by` had sent, whoever that is.
    pub fn is_sent(&mut self, x: &Exchange, by: Sender, at: i64) {
        for part in observed::read(x, &self.splits) {
            let outcome = x.outcome.clone();
            let of = self.sent.entry(part.key.clone()).or_default();
            of.insert(by, Sent { by, outcome, at });
            if let Some(group) = self.groups.closest(&part.key) {
                let sent = self.sent_to(&group);
                self.feed.edit(&RowKey::Group(group), |row| {
                    if let Row::Group(row) = row {
                        row.sent = sent;
                    }
                });
            }
        }
    }

    /// The last of each sender to the addresses that this endpoint takes.
    fn sent_to(&self, group: &GroupKey) -> Vec<Sent> {
        let mut last: BTreeMap<Sender, &Sent> = BTreeMap::new();
        let its = self
            .sent
            .iter()
            .filter(|(of, _)| self.groups.is_of(of, group));
        for of in its.flat_map(|(_, of)| of.values()) {
            let known = last.entry(of.by).or_insert(of);
            if of.at > known.at {
                *known = of;
            }
        }
        last.into_values().cloned().collect()
    }

    /// `sent` added to each endpoint it was sent to that `to` takes; those where it is the first of its shape.
    fn sent(&mut self, sent: &Kept, to: impl Fn(&GroupKey) -> bool) -> Vec<GroupKey> {
        let parts = observed::read(&sent.exchange, &self.splits);
        let mut new = Vec::new();
        for mut part in parts.into_iter().filter(|p| to(&p.key)) {
            let key = part.key;
            let split = self.splits.of(&key);
            let own = self.lays(&self.address(&key), part.body.as_mut());
            let e = self
                .observed
                .entry(key.clone())
                .or_insert_with(|| Endpoint::new(key.clone(), split));
            if e.add(sent, part.body, part.beside) {
                new.push(key.clone());
            }
            self.feed.upsert(Row::Observed(Box::new(e.row.clone())));
            let moved = self.groups.observe(&key, &self.splits);
            self.regroup(moved);
            self.agrees(&self.address(&key), &own);
            self.tell_records(&key);
        }
        new
    }

    /// That of the endpoint which takes what the page sent to this one.
    fn address(&self, key: &GroupKey) -> GroupKey {
        let endpoint = self.observed.get(key);
        let taken = endpoint.and_then(|of| of.row.group.as_ref());
        GroupKey {
            operation: None,
            ..taken.unwrap_or(key).clone()
        }
    }

    /// Reads the lists of a body to the address as those before it were. Which lists of it are read by their places then.
    fn lays(&self, address: &GroupKey, body: Option<&mut Body>) -> BTreeSet<Way> {
        let Some(BodyContent::Composed(body)) = body.map(|of| &mut of.content) else {
            return BTreeSet::new();
        };
        if let Some(known) = self.laid.get(address) {
            json_fields::lays(body, known);
        }
        json_fields::laid(&body.nodes)
    }

    /// Where a body to the address has other lists that are read by their places than those before it, all of them are read so.
    fn agrees(&mut self, address: &GroupKey, own: &BTreeSet<Way>) {
        let known = self.laid.get(address);
        if own
            .iter()
            .all(|way| known.is_some_and(|all| all.contains(way)))
        {
            return;
        }
        let mut all = known.cloned().unwrap_or_default();
        all.extend(own.iter().cloned());
        let is_its = |key: &RowKey| match self.feed.get(key) {
            Some(Row::Api(a)) => groups::key_of(a, &self.splits).0 == *address,
            _ => false,
        };
        let records = self.groups.alike(address).into_iter();
        let records = records.map(|(partition, identity)| RowKey::Record(partition, identity));
        let records: Vec<RowKey> = records.filter(is_its).collect();
        let sent = self.observed.keys();
        let sent = sent.filter(|key| self.address(key) == *address);
        let sent: Vec<GroupKey> = sent.cloned().collect();
        let mut changed = BTreeSet::new();
        // What stands in a list that is read otherwise now may be one of these too.
        loop {
            let before = all.len();
            for (at, key) in records.iter().enumerate() {
                self.feed.edit(key, |row| {
                    let Row::Api(a) = row else {
                        unreachable!("just seen")
                    };
                    if let Some(BodyContent::Composed(body)) =
                        a.body.as_mut().map(|of| &mut of.content)
                    {
                        if json_fields::lays(body, &all) {
                            changed.insert(at);
                        }
                        all.extend(json_fields::laid(&body.nodes));
                    }
                });
            }
            for key in &sent {
                let endpoint = self.observed.get_mut(key).expect("just seen");
                all.extend(endpoint.lays(&all));
            }
            if all.len() == before {
                break;
            }
        }
        self.laid.insert(address.clone(), all);
        for at in changed {
            let Some(Row::Api(a)) = self.feed.get(&records[at]) else {
                unreachable!("just seen")
            };
            let moved = self.groups.put(a, &self.splits);
            self.regroup(moved);
        }
        for key in sent {
            let row = self.observed[&key].row.clone();
            self.feed.upsert(Row::Observed(Box::new(row)));
        }
    }

    /// What the page itself sent to the addresses of `key`'s template, by whatever method and for whatever operation: each
    /// header by the value it was last sent with there.
    fn sent_here(&self, key: &GroupKey) -> SentHere {
        let mut here = SentHere::default();
        let mut methods = BTreeSet::new();
        let mut alike: Vec<&Endpoint> = self
            .observed
            .values()
            .filter(|e| e.row.key.origin == key.origin && splits::alike(&e.row.key, key))
            .collect();
        alike.sort_by(|a, b| a.row.key.cmp(&b.row.key));
        for e in alike {
            methods.insert(&e.row.key.method);
            for (name, value) in e.row.requests.iter().flat_map(|r| &r.headers) {
                let same = |(n, _): &&mut (String, String)| n.eq_ignore_ascii_case(name);
                match here.headers.iter_mut().find(same) {
                    Some((_, v)) => v.clone_from(value),
                    None => here.headers.push((name.clone(), value.clone())),
                }
            }
        }
        let mut methods = methods.into_iter();
        here.method = methods.next().filter(|_| methods.next().is_none()).cloned();
        here
    }

    /// See `Groups::list_of`.
    pub fn list_of(&self, key: &GroupKey, at: usize) -> Option<&GroupKey> {
        self.groups.list_of(key, at)
    }

    /// The records of `key`'s template told what the page sent there.
    fn tell_records(&mut self, key: &GroupKey) {
        let here = self.sent_here(key);
        for (partition, identity) in self.groups.alike(key) {
            let at = RowKey::Record(partition, identity);
            let Some(Row::Api(a)) = self.feed.get(&at) else {
                panic!("a group holds a record the feed does not")
            };
            if a.sent_here != here {
                self.feed.edit(&at, |row| {
                    if let Row::Api(a) = row {
                        a.sent_here = here.clone();
                    }
                });
            }
        }
    }

    /// API record `a` as it stands now, in its endpoint's group and in the feed. One that rests on more that nobody did than it did before
    /// says nothing new.
    fn api_row(&mut self, mut a: ApiRow) {
        let key = RowKey::Record(a.partition.clone(), a.identity);
        if let Some(Row::Api(was)) = self.feed.get(&key) {
            if was.rests_on() < a.rests_on() {
                return;
            }
            // Who asks for it is told behind the record, and another page that tells of the record knows nothing of that yet.
            a.attacked = a.attacked.or_else(|| was.attacked.clone());
            a.is_default |= was.is_default;
            a.is_persons |= was.is_persons;
        }
        let address = groups::key_of(&a, &self.splits).0;
        a.sent_here = self.sent_here(&address);
        let laid = self.lays(&address, a.body.as_mut());
        let moved = self.groups.put(&a, &self.splits);
        let member = (a.partition.clone(), a.identity);
        let own = moved.reachable.iter().find(|(of, _)| *of == member);
        a.is_reachable = own.is_some_and(|(_, is)| *is);
        self.feed.upsert(Row::Api(Box::new(a)));
        self.regroup(moved);
        self.agrees(&address, &laid);
    }

    /// The page asks for that of this record with nothing of an attacker's: by itself as it is opened, or as the person does something there.
    pub fn unled(&mut self, partition: &str, record: Identity, by_person: bool) {
        self.tells(partition, record, |row| match by_person {
            true => row.is_persons = true,
            false => row.is_default = true,
        });
    }

    /// An attacker had the page ask for that of this record. Of two runs one that the person does nothing for says more, and then the one with fewer steps.
    pub fn attacked(&mut self, partition: &str, record: Identity, run: Attacked) {
        self.tells(partition, record, |row| {
            let steps = |row: &ApiRow| row.attacked.as_ref().map(|of| of.steps.len());
            let known = (row.needs_person(), steps(row));
            let was = row.attacked.replace(run);
            if was.is_some() && (row.needs_person(), steps(row)) > known {
                row.attacked = was;
            }
        });
    }

    fn tells(&mut self, partition: &str, record: Identity, change: impl FnOnce(&mut ApiRow)) {
        let at = RowKey::Record(partition.to_owned(), record);
        let Some(Row::Api(of)) = self.feed.get(&at) else {
            return;
        };
        let mut row = (**of).clone();
        change(&mut row);
        self.api_row(row);
    }

    /// Segment `segment` of endpoint `key`, which a guess groups, split into its values for this and every later session,
    /// or its split undone; whether that changed anything. The records and what the page sent stand under their new
    /// endpoints at once, and the ones they left are gone from the feed.
    pub fn split(&mut self, key: &GroupKey, segment: usize, split: bool) -> bool {
        if !self.splits.set(key, segment, split) {
            return false;
        }
        self.has_split = true;
        for (partition, identity) in self.groups.alike(key) {
            let Some(Row::Api(a)) = self.feed.get(&RowKey::Record(partition, identity)) else {
                panic!("a group holds a record the feed does not")
            };
            let moved = self.groups.put(a, &self.splits);
            self.regroup(moved);
        }
        let sent = self.observed.keys().filter(|k| splits::alike(k, key));
        let sent: Vec<GroupKey> = sent.cloned().collect();
        let gone: Vec<Endpoint> = sent
            .iter()
            .filter_map(|k| self.observed.remove(k))
            .collect();
        for k in &sent {
            let moved = self.groups.forget(k, &self.splits);
            self.regroup(moved);
            self.feed.remove(&RowKey::Observed(k.clone()));
        }
        for (k, e) in sent.iter().zip(gone) {
            for kept in e.into_kept() {
                self.sent(&kept, |to| {
                    (&to.method, &to.operation) == (&k.method, &k.operation)
                });
            }
        }
        true
    }

    /// The reader's splits, once after each change.
    pub fn takes_splits(&mut self) -> Option<&Splits> {
        std::mem::take(&mut self.has_split).then_some(&self.splits)
    }

    pub fn splits(&self) -> &Splits {
        &self.splits
    }

    /// No split of an endpoint of this origin holds any more, or none at all.
    pub fn forgets_splits(&mut self, origin: Option<&str>) {
        for (key, segment) in self.splits.of_origin(origin) {
            self.split(&key, segment, false);
        }
    }

    /// Nothing stays of the pages of these origins, nor of what a server there was sent. `is_document`: whether the document of this number of the
    /// session is one of them. What the reader split there stays split, as a setting does.
    pub fn forgets(&mut self, is_its: impl Fn(&str) -> bool, is_document: impl Fn(usize) -> bool) {
        let is_of = |key: &&RowKey| match key {
            RowKey::Gap(partition, _) | RowKey::Record(partition, _) => is_its(partition),
            RowKey::Group(_) | RowKey::Observed(_) => false,
        };
        let gone: Vec<RowKey> = self.feed.keys().filter(is_of).cloned().collect();
        for key in gone {
            self.feed.remove(&key);
            self.seen_in.remove(&key);
            if let RowKey::Record(partition, identity) = key {
                let moved = self.groups.remove(&(partition, identity), &self.splits);
                self.regroup(moved);
            }
        }
        self.gap_totals
            .retain(|(partition, _), _| !is_its(partition));
        let is_sent = |(key, of): &(&GroupKey, &Endpoint)| {
            is_its(&key.origin) || of.all_documents().any(&is_document)
        };
        let sent = self.observed.iter().filter(is_sent);
        let sent: Vec<GroupKey> = sent.map(|(key, _)| key.clone()).collect();
        self.sent.retain(|key, _| !is_its(&key.origin));
        for key in sent {
            self.observed.remove(&key);
            self.laid.remove(&key);
            self.feed.remove(&RowKey::Observed(key.clone()));
            let moved = self.groups.forget(&key, &self.splits);
            self.regroup(moved);
        }
    }

    /// The rows `moved` names stated again.
    fn regroup(&mut self, moved: Moved) {
        for (key, group) in moved.observed {
            let e = self.observed.get_mut(&key);
            let e = e.expect("an address the page sent a request to");
            e.row.group = group;
            self.feed.upsert(Row::Observed(Box::new(e.row.clone())));
        }
        for (key, group) in moved.groups {
            match group {
                Some(mut g) => {
                    g.sent = self.sent_to(&key);
                    self.feed.upsert(Row::Group(Box::new(g)));
                }
                None => self.feed.remove(&RowKey::Group(key)),
            }
        }
        for ((partition, identity), is_reachable) in moved.reachable {
            let at = RowKey::Record(partition, identity);
            let is_new =
                matches!(self.feed.get(&at), Some(Row::Api(a)) if a.is_reachable != is_reachable);
            if is_new {
                self.feed.edit(&at, |row| {
                    if let Row::Api(a) = row {
                        a.is_reachable = is_reachable;
                    }
                });
            }
        }
    }

    /// The documents the API record `key` was seen in, oldest first: the zone's own records of them. A row says only which
    /// of its instance's documents, all of one origin, asked for it.
    pub fn seen_in(&self, key: &RowKey) -> &[usize] {
        self.seen_in.get(key).map_or(&[], Vec::as_slice)
    }

    /// The documents that sent request `k` of what the person's page sent to endpoint `key`, oldest first.
    pub fn sent_by(&self, key: &GroupKey, k: usize) -> &[usize] {
        let e = self.observed.get(key);
        e.expect("an endpoint the page sent a request to")
            .documents(k)
    }

    /// The solver panel's rows and their changes.
    pub fn feed(&self) -> &Feed {
        &self.feed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::attack;
    use apiclient_view::endpoint::{Answerer, Operation, Outcome, RequestKind, template_text};
    use apiclient_view::identity::Kind;
    use apiclient_view::surface::{Example, Location, Param, Provenance, UrlAuthority};
    use apiclient_view::unknown::{How, Read, Span, Unknown};
    use fetch_metadata::Destination;

    const PAGE: &str = "https://a.test";
    const A: u128 = 1;
    const B: u128 = 2;

    fn store() -> RecordStore {
        RecordStore::with(Splits::default())
    }

    /// That of the next session.
    fn after(s: &RecordStore) -> RecordStore {
        RecordStore::with(Splits::read(&s.splits().text()).expect("its own text"))
    }

    /// A record of the page whose address is `parts`, each the page's bytes or an unknown, `{<source>.<member>}`.
    fn record(digest: u128, parts: &[&str]) -> ApiRow {
        let read = |of: &str| {
            let (source, member) = of.split_once('.').expect("a source and a member");
            Read {
                source: source.to_owned(),
                is_attackers: false,
                path: vec![member.to_owned()],
                how: How::Same,
            }
        };
        let spans = parts.iter().map(|part| {
            let of = part.strip_prefix('{').and_then(|of| of.strip_suffix('}'));
            of.map_or(Span::own(*part), |of| Span {
                text: None,
                unknown: Some(Unknown {
                    reads: vec![read(of)],
                }),
                ..Span::default()
            })
        });
        let resolved = match parts[0] {
            whole if whole.starts_with("https:") => Some(whole.to_owned()),
            unknown if unknown.starts_with('{') => None,
            path => Some(format!("{PAGE}{path}")),
        };
        ApiRow {
            partition: PAGE.to_owned(),
            identity: Identity {
                kind: Kind::Endpoint,
                digest,
            },
            kind: RequestKind::Call,
            method: Span::own("GET"),
            address: spans.collect(),
            resolved,
            operations: Vec::new(),
            operations_by_example: false,
            provenance: Provenance::Derived,
            made_up: vec![],
            heard_of: vec![],
            uncalled: None,
            is_cut: false,
            written: Vec::new(),
            strays: 0,
            asked: Default::default(),
            made: None,
            replies: Vec::new(),
            door: "fetch".to_owned(),
            is_default: false,
            is_persons: false,
            is_reachable: false,
            attacker: None,
            credentials: Vec::new(),
            destinations: Vec::new(),
            url_authority: UrlAuthority::Unknown,
            safe_method: true,
            input_class: None,
            params: Vec::new(),
            headers: Vec::new(),
            body: None,
            sent_here: SentHere::default(),
            attacked: None,
            sightings: 1,
        }
    }

    /// The page's requests stand beside the solver's records: neither row changes the other, and a poll adds none.
    #[test]
    fn an_exchange_is_beside_the_records() {
        let mut s = store();
        let u = "https://a.test/api/me";
        s.solved(record(A, &[u]), 0);
        let x = || observed::tests::exchange("GET", u, Destination::None, "application/json");
        assert!(s.observed(x(), Some(4)).len() == 1);
        assert!(s.observed(x(), Some(2)).is_empty());
        let of = |f: fn(&Row) -> bool| s.feed().rows().filter(|r| f(r)).count();
        assert_eq!(of(|r| matches!(r, Row::Api(_))), 1);
        assert_eq!(of(|r| matches!(r, Row::Observed(_))), 1);
        let key = RowKey::Observed(observed::tests::key_of(&x()));
        let Some(Row::Observed(o)) = s.feed().get(&key) else {
            panic!("an endpoint the page sent a request to has a row")
        };
        assert_eq!((o.exchanges, o.requests.len()), (2, 1));
        assert_eq!(s.sent_by(&o.key, 0), [4, 2]);
    }

    /// A request of the page's to `/log`: its query, each value one that the page's code has as a constant (`=`), one that it put together (`~`) or what
    /// an attacker's `?x=` says (`<`), and who has the page make it.
    type Asks = (&'static [(&'static str, char, &'static str)], (bool, bool));

    /// What of these is an attacker's, in whatever order it is told.
    fn reachable(of: &[Asks]) -> Vec<bool> {
        let mut all = Vec::new();
        for turned in 0..of.len() {
            let mut s = store();
            let id = |at: usize| record(at as u128, &["https://a.test/log"]).identity;
            for (at, (query, _)) in of.iter().enumerate() {
                let mut row = record(at as u128, &["https://a.test/log"]);
                let theirs = Unknown {
                    reads: vec![Read {
                        source: "location.search".to_owned(),
                        is_attackers: true,
                        path: vec!["x".to_owned()],
                        how: How::Same,
                    }],
                };
                let param = |(name, how, text): &(&str, char, &str)| Param {
                    name: (*name).to_owned(),
                    location: Location::Query,
                    unknown: (*how == '<').then(|| theirs.clone()),
                    examples: vec![Example {
                        text: (*text).to_owned(),
                        provenance: Provenance::Derived,
                    }],
                    stands: None,
                    is_optional: false,
                    domain: Default::default(),
                };
                row.params = query.iter().map(param).collect();
                let written = query.iter().filter(|(_, how, _)| *how == '=');
                row.written = written.map(|(.., text)| (*text).to_owned()).collect();
                s.solved(row, 0);
            }
            for k in 0..of.len() {
                let at = (k + turned) % of.len();
                let (is_default, is_led) = of[at].1;
                if is_default {
                    s.unled(PAGE, id(at), false);
                }
                if is_led {
                    s.attacked(PAGE, id(at), run());
                }
            }
            let is = |at: usize| match s.feed().get(&RowKey::Record(PAGE.to_owned(), id(at))) {
                Some(Row::Api(a)) => a.is_reachable,
                _ => panic!("a record has a row"),
            };
            let is: Vec<bool> = (0..of.len()).map(is).collect();
            assert!(all.is_empty() || all == is, "in another order: {is:?}");
            all = is;
        }
        all
    }

    const OWN: (bool, bool) = (true, false);
    const THEIRS: (bool, bool) = (false, true);

    #[test]
    fn a_form_that_the_page_does_not_ask_for_is_an_attackers() {
        const A: &[(&str, char, &str)] = &[("a", '=', "x")];
        assert_eq!(reachable(&[(A, THEIRS)]), [true]);
        assert_eq!(reachable(&[(A, OWN)]), [false]);
        assert_eq!(reachable(&[(A, (true, true))]), [false]);
        assert_eq!(reachable(&[(A, (false, false))]), [false]);
        const B: Asks = (&[("a", '=', "x"), ("b", '~', "1")], OWN);
        const C: Asks = (&[("c", '~', "x")], THEIRS);
        assert_eq!(reachable(&[B, (A, THEIRS), C]), [false, false, true]);
    }

    /// What the person's own act sends is the attacker's only where they need no act for it.
    #[test]
    fn what_the_person_does_alone_is_no_attackers() {
        let of = |needs_person: bool| {
            let mut s = store();
            let row = record(A, &["https://a.test/archive"]);
            let id = row.identity;
            s.solved(row, 0);
            s.unled(PAGE, id, true);
            let mut led = run();
            if needs_person {
                let act = attack::Act {
                    gesture: attack::Gesture::Click,
                    on: None,
                    frames: Vec::new(),
                };
                led.steps.push(attack::Step::Act(act));
            }
            s.attacked(PAGE, id, led);
            match s.feed().get(&RowKey::Record(PAGE.to_owned(), id)) {
                Some(Row::Api(a)) => a.is_reachable,
                _ => panic!("a record has a row"),
            }
        };
        assert_eq!([of(true), of(false)], [false, true]);
    }

    /// A page loads what it shows, and removes it where its address says so.
    #[test]
    fn a_word_of_the_page_that_an_attacker_alone_has_it_say() {
        const LOADS: Asks = (&[("action", '=', "load"), ("id", '~', "7")], OWN);
        const DELETES: Asks = (&[("action", '=', "delete"), ("id", '~', "8")], THEIRS);
        assert_eq!(reachable(&[LOADS, DELETES]), [false, true]);
        // A boolean is a constant of the code too.
        const TRIES: Asks = (&[("dryRun", '~', "true")], OWN);
        const DOES: Asks = (&[("dryRun", '~', "false")], THEIRS);
        assert_eq!(reachable(&[TRIES, DOES]), [false, true]);
        // What they write themselves is theirs as well, where the page by itself has a word of its own.
        const ANY: Asks = (&[("action", '<', "a"), ("id", '~', "8")], THEIRS);
        assert_eq!(reachable(&[LOADS, ANY]), [false, true]);
        // The page says it too, a while after.
        const REMOVES: Asks = (&[("action", '~', "delete"), ("id", '~', "7")], OWN);
        assert_eq!(reachable(&[LOADS, DELETES, REMOVES]), [false; 3]);
    }

    /// A time, a random number and a count are others in each run, and none of them is a word of the page's.
    #[test]
    fn what_a_beacon_counts_makes_it_no_attackers() {
        const OPENED: Asks = (
            &[
                ("t", '~', "1767000000000"),
                ("id", '~', "k3x"),
                ("n", '=', "1"),
            ],
            OWN,
        );
        const AGAIN: Asks = (
            &[
                ("t", '~', "1767000000412"),
                ("id", '~', "p0q"),
                ("n", '=', "2"),
            ],
            THEIRS,
        );
        assert_eq!(reachable(&[OPENED, AGAIN]), [false, false]);
    }

    fn run() -> Attacked {
        use apiclient_view::surface::{Cookies, Reached};
        Attacked {
            through: vec![("location.hash".to_owned(), "#x".to_owned())],
            steps: Vec::new(),
            method: "GET".to_owned(),
            url: "https://a.test/log".to_owned(),
            body: None,
            length: 0,
            cookies: Cookies::None,
            reached: Reached::default(),
        }
    }

    /// One request has too few items to tell that they are fields by their places, and another of the endpoint tells it of both.
    #[test]
    fn two_requests_that_disagree_are_read_by_their_places() {
        let url = "https://a.test/list";
        let texts = [r#"[[1],"a"]"#, r#"[[1,"b"],"a"]"#];
        for turned in [false, true] {
            let mut s = store();
            let mut texts = texts;
            if turned {
                texts.reverse();
            }
            let mut row = record(A, &[url]);
            (row.method, row.body) = (
                Span::own("POST"),
                Some(crate::sent_body::read(None, texts[0].as_bytes())),
            );
            s.solved(row, 0);
            let mut x = observed::tests::exchange("POST", url, Destination::None, "");
            x.body = Some(texts[1].into());
            s.observed(x, None);
            let bodies = s.feed().rows().filter_map(|row| match row {
                Row::Api(a) => a.body.clone(),
                Row::Observed(o) => o.requests[0].body.clone(),
                _ => None,
            });
            let laid = bodies.map(|body| match body.content {
                BodyContent::Composed(of) => json_fields::laid(&of.nodes).len(),
                BodyContent::Sent(_) => panic!("it is JSON"),
            });
            assert_eq!(laid.collect::<Vec<_>>(), [2, 2], "{turned}");
        }
    }

    /// The endpoint of the records that takes what the page sent to `url`, with every observed address its row names.
    fn taken(s: &RecordStore, url: &str) -> Option<(String, Vec<String>)> {
        let own = observed::tests::key_of(&observed::tests::exchange(
            "GET",
            url,
            Destination::None,
            "",
        ));
        let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(own)) else {
            panic!("the page sent a request to {url}")
        };
        let key = o.group.clone()?;
        let Some(Row::Group(g)) = s.feed().get(&RowKey::Group(key)) else {
            panic!("a group that takes an address has a row")
        };
        let of = |k: &GroupKey| template_text(&k.template);
        Some((of(&g.key), g.observed.iter().map(of).collect()))
    }

    /// What the page sent and the endpoint the solver learned meet by the template that takes the address, whichever came
    /// first; of two that take it, the one with more of the page's bytes; and each keeps its own row.
    #[test]
    fn a_page_s_address_belongs_to_the_closest_template() {
        let mut s = store();
        let sent = |s: &mut RecordStore, u: &str| {
            s.observed(
                observed::tests::exchange("GET", u, Destination::None, ""),
                None,
            );
        };
        let (order, shoe, fresh) = (
            "https://a.test/orders/42",
            "https://a.test/products/blue-shoe",
            "https://a.test/products/new",
        );
        sent(&mut s, order);
        sent(&mut s, shoe);
        assert_eq!((taken(&s, order), taken(&s, shoe)), (None, None));

        s.solved(record(A, &["/orders/", "{user.id}"]), 0);
        let label = "/orders/{id}".to_owned();
        assert_eq!(
            taken(&s, order),
            Some((label, vec!["/orders/{orders id}".to_owned()])),
            "a decimal segment is the unknown the page's code computes, under its name"
        );
        s.solved(record(B, &["/products/", "{p.slug}"]), 0);
        sent(&mut s, fresh);
        let own = |t: &[&str]| t.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        let both = Some((
            "/products/{slug}".to_owned(),
            own(&["/products/blue-shoe", "/products/new"]),
        ));
        assert_eq!((taken(&s, shoe), taken(&s, fresh)), (both.clone(), both));

        // A closer template takes the address the page's code also writes out, and gives it back as it goes.
        s.solved(record(A, &[fresh]), 0);
        assert_eq!(
            taken(&s, fresh),
            Some(("/products/new".to_owned(), own(&["/products/new"])))
        );
        assert_eq!(
            taken(&s, shoe),
            Some(("/products/{slug}".to_owned(), own(&["/products/blue-shoe"])))
        );
        assert_eq!(
            taken(&s, order),
            None,
            "the orders record is another address now"
        );
        s.solved(record(A, &["https://a.test/other"]), 0);
        assert_eq!(
            taken(&s, fresh).map(|t| t.0),
            Some("/products/{slug}".to_owned())
        );
    }

    /// A request names an endpoint where its origin is known, and of its path a segment or every unknown's value.
    #[test]
    fn where_a_request_goes_is_determined_or_not() {
        let of = |parts: &[&str], value: Option<&str>| {
            let mut a = record(A, parts);
            if parts[0] == "https://" {
                a.resolved = None;
            }
            for span in a.address.iter_mut().filter(|of| of.unknown.is_some()) {
                span.text = value.map(str::to_owned);
            }
            let [endpoint] = &groups::endpoints(&a)[..] else {
                panic!("it states no operation")
            };
            (endpoint.to_string(), groups::is_determined(&a))
        };
        let cases: [(&[&str], Option<&str>, &str, bool); 8] = [
            (&["https://a.test/"], None, "https://a.test/", true),
            (
                &["https://a.test/u/", "{r.id}"],
                None,
                "https://a.test/u/{}",
                true,
            ),
            (
                &["https://a.test/", "{r.id}"],
                None,
                "https://a.test/{}",
                false,
            ),
            (
                &["https://a.test/", "{r.id}"],
                Some("7"),
                "https://a.test/{}",
                true,
            ),
            (
                &["https://a.test/", "{r.id}", "/", "{r.n}", ".js"],
                None,
                "https://a.test/{}/{}.js",
                false,
            ),
            (
                &["https://a.test/u", "{r.q}"],
                Some("?q=1"),
                "https://a.test/u",
                true,
            ),
            (&["{r.at}", "/u"], None, "{r.at}/u", false),
            (
                &["https://", "{r.at}", "/u"],
                None,
                "https://{r.at}/u",
                false,
            ),
        ];
        for (parts, value, endpoint, is_determined) in cases {
            let is = of(parts, value);
            assert_eq!(is, (format!("GET {endpoint}"), is_determined), "{parts:?}");
        }
    }

    /// Two addresses no run determined are one endpoint where they come from one place, and two where they do not.
    #[test]
    fn an_unknown_address_is_its_source_s() {
        let mut s = store();
        for (id, from) in [(A, "{f.arg0}"), (B, "{g.arg0}")] {
            s.solved(record(id, &[from, "/token"]), 0);
        }
        let groups = |s: &RecordStore| -> Vec<(String, usize)> {
            let rows = s.feed().rows().filter_map(|r| match r {
                Row::Group(g) => Some((g.key.origin.clone(), g.records.len())),
                _ => None,
            });
            let mut v: Vec<_> = rows.collect();
            v.sort();
            v
        };
        let two = [("{f.arg0}".to_owned(), 1), ("{g.arg0}".to_owned(), 1)];
        assert_eq!(groups(&s), two);
        s.solved(record(B, &["{f.arg0}", "/token"]), 0);
        assert_eq!(groups(&s), [("{f.arg0}".to_owned(), 2)]);
    }

    /// What stands behind a path that the page asks for is likely of its list, and what stands behind another is of none.
    #[test]
    fn a_part_of_a_path_has_the_list_before_it() {
        let mut s = store();
        let item = ["https://a.test/u/", "{r.id}", "/notes/", "{r.note}"];
        s.solved(record(A, &item), 0);
        s.solved(record(B, &["https://a.test/u/"]), 0);
        let groups = s.feed().rows().filter_map(|row| match row {
            Row::Group(g) => Some(g.key.clone()),
            _ => None,
        });
        let key = groups.into_iter().find(|key| key.template.len() == 4);
        let key = key.expect("the item's endpoint");
        let lists = (0..4).map(|at| s.list_of(&key, at).map(ToString::to_string));
        let list = Some("GET https://a.test/u/".to_owned());
        assert_eq!(lists.collect::<Vec<_>>(), [None, list, None, None]);
    }

    /// A record is told what the page sent to its address, whichever came first and by whatever method.
    #[test]
    fn a_record_knows_what_the_page_sent_there() {
        let mut s = store();
        let u = "https://a.test/gql";
        s.solved(record(A, &[u]), 0);
        let row = |s: &RecordStore| {
            let at = record(A, &[u]).identity;
            match s.feed().get(&RowKey::Record(PAGE.to_owned(), at)) {
                Some(Row::Api(a)) => a.clone(),
                other => panic!("{other:?}"),
            }
        };
        let a = row(&s);
        assert_eq!(a.sent_here, SentHere::default());
        let mut x = observed::tests::exchange("POST", u, Destination::None, "application/json");
        x.headers = vec![("Client-Id".to_owned(), "k1".to_owned())];
        s.observed(x.clone(), None);
        let here = SentHere {
            method: Some("POST".to_owned()),
            headers: x.headers.clone(),
        };
        assert_eq!(row(&s).sent_here, here);
        x.method = "PUT".to_owned();
        s.observed(x, None);
        assert_eq!(row(&s).sent_here.method, None, "two methods are none alone");
    }

    /// A batch is of each operation it states, on both sides, and an operation the solver has no name for takes any.
    #[test]
    fn an_operation_is_an_endpoint() {
        let mut s = store();
        let gql = |body: &str| Exchange {
            body: Some(body.as_bytes().to_vec()),
            ..observed::tests::exchange(
                "POST",
                "https://a.test/gql",
                Destination::None,
                "application/json",
            )
        };
        let new = s.observed(
            gql(r#"[{"operationName":"A"},{"operationName":"B"}]"#),
            None,
        );
        assert_eq!(new.len(), 2);
        assert_eq!(s.observed(gql(r#"[{"operationName":"B"}]"#), None).len(), 0);
        let of = |id: u128, operations: &[&str]| ApiRow {
            method: Span::own("POST"),
            operations: operations
                .iter()
                .map(|value| Operation {
                    member: "operationName".to_owned(),
                    value: (*value).to_owned(),
                })
                .collect(),
            ..record(id, &["https://a.test/gql"])
        };
        let taken = |s: &RecordStore, k: &GroupKey| {
            let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(k.clone())) else {
                panic!("an endpoint the page sent a request to has a row")
            };
            let of = |g: GroupKey| g.operation.map_or("any".to_owned(), |o| o.value);
            o.group.clone().map(of)
        };
        s.solved(of(A, &[]), 0);
        assert_eq!(
            new.iter().map(|k| taken(&s, k)).collect::<Vec<_>>(),
            [Some("any".to_owned()), Some("any".to_owned())]
        );
        s.solved(of(B, &["B", "C"]), 0);
        assert_eq!(
            new.iter().map(|k| taken(&s, k)).collect::<Vec<_>>(),
            [Some("any".to_owned()), Some("B".to_owned())]
        );
        let groups = s.feed().rows().filter(|r| matches!(r, Row::Group(_)));
        assert_eq!(groups.count(), 3);
        s.solved(of(B, &["C"]), 0);
        assert_eq!(taken(&s, &new[1]), Some("any".to_owned()));
    }

    /// A file's identifier before its extension: its param holds the identifier alone, and a split of it states the file's
    /// own address.
    #[test]
    fn what_a_locked_site_had_is_forgotten() {
        let mut s = store();
        let (mine, other) = (record(1, &["https://a.test/log"]), {
            let mut row = record(2, &["https://a.test/log"]);
            row.partition = "https://b.test".to_owned();
            row
        });
        let keys = [&mine, &other].map(|row| RowKey::Record(row.partition.clone(), row.identity));
        s.solved(mine, 0);
        s.solved(other, 1);
        s.forgets(|of| of == PAGE, |_| false);
        assert!(s.feed().get(&keys[0]).is_none() && s.feed().get(&keys[1]).is_some());
        s.forgets(|of| of == "https://b.test", |_| false);
        assert_eq!(s.feed().keys().count(), 0);
    }

    #[test]
    fn a_split_keeps_what_stands_around_the_identifier() {
        let mut s = store();
        let file = "149e9513-01fa-4fb0-aad4-566afd725d1b.jpg.webp";
        let url = format!("https://a.test/1024/live/{file}");
        let x = observed::tests::exchange("GET", &url, Destination::Image, "image/webp");
        s.observed(x.clone(), None);
        let key = observed::tests::key_of(&x);
        assert_eq!(
            template_text(&key.template),
            "/1024/live/{live id}.jpg.webp"
        );
        let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(key.clone())) else {
            panic!("the exchange has a row")
        };
        let value = &o.requests[0].params[0].examples[0].text;
        assert_eq!(value, "149e9513-01fa-4fb0-aad4-566afd725d1b");
        assert!(s.split(&key, 2, true));
        let rows = s.feed().rows().filter_map(|r| match r {
            Row::Observed(o) => Some(template_text(&o.key.template)),
            _ => None,
        });
        assert_eq!(rows.collect::<Vec<_>>(), [format!("/1024/live/{file}")]);
    }

    /// A split divides an endpoint's records and what the page sent there, with every count and document, for a later
    /// session too, and its undoing puts them together again.
    #[test]
    fn a_split_divides_a_guess_and_is_undone() {
        let mut s = store();
        let url = |id: u32| format!("https://a.test/y/{id}/wins");
        s.solved(record(A, &[&url(2024)]), 0);
        s.solved(record(B, &[&url(2025)]), 0);
        let x = |id: u32| {
            observed::tests::exchange("GET", &url(id), Destination::None, "application/json")
        };
        for (id, document) in [(2024, 1), (2025, 2), (2024, 3)] {
            s.observed(x(id), Some(document));
        }
        let stands = |s: &RecordStore| {
            let mut v: Vec<(String, usize, u64, Vec<usize>)> = Vec::new();
            for row in s.feed().rows() {
                if let Row::Group(g) = row {
                    let [own] = g.observed.as_slice() else {
                        panic!("{g:?}")
                    };
                    let Some(Row::Observed(o)) = s.feed().get(&RowKey::Observed(own.clone()))
                    else {
                        panic!("an endpoint's row names a row")
                    };
                    assert_eq!(g.split, o.split);
                    let text = format!("{}{:?}", template_text(&g.key.template), g.split);
                    v.push((
                        text,
                        g.records.len(),
                        o.exchanges,
                        s.sent_by(own, 0).to_vec(),
                    ));
                }
            }
            v.sort();
            v
        };
        let whole = stands(&s);
        assert_eq!(
            whole,
            [("/y/{y id}/wins[]".to_owned(), 2, 3, vec![1, 2, 3])]
        );
        let key = observed::tests::key_of(&x(2024));
        assert!(!s.split(&key, 0, true), "a segment no guess groups");
        assert!(s.split(&key, 1, true));
        let divided = [
            ("/y/2024/wins[1]".to_owned(), 1, 2, vec![1, 3]),
            ("/y/2025/wins[1]".to_owned(), 1, 1, vec![2]),
        ];
        assert_eq!(stands(&s), divided);
        let mut later = after(&s);
        assert_eq!(later.observed(x(2024), None).len(), 1);
        assert_eq!(later.observed(x(2025), None).len(), 1, "the split is kept");
        assert!(s.split(&key, 1, false));
        let mut again = stands(&s);
        again[0].3.sort_unstable();
        assert_eq!(again, whole);
        assert!(!s.split(&key, 1, false));
        assert!(s.takes_splits().is_some() && s.takes_splits().is_none());
        let mut last = after(&s);
        last.observed(x(2024), None);
        assert_eq!(
            last.observed(x(2025), None).len(),
            0,
            "and so is its undoing"
        );
        assert!(s.split(&key, 1, true));
        s.forgets_splits(Some("https://b.test"));
        assert_eq!(stands(&s), divided);
        s.forgets_splits(Some(&key.origin));
        assert!(s.splits().all().is_empty());
        assert_eq!(stands(&s).len(), 1);
    }

    /// A record is seen in each document that asked for it, once, and another page's record of the same request in its own.
    #[test]
    fn a_record_was_seen_where_the_zone_says() {
        let mut s = store();
        let mine = record(A, &["https://a.test/api/me"]);
        let other = ApiRow {
            partition: "https://evil.test".to_owned(),
            ..mine.clone()
        };
        let at = |of: &ApiRow| RowKey::Record(of.partition.clone(), of.identity);
        s.solved(other.clone(), 7);
        assert_eq!(s.seen_in(&at(&mine)), [0usize; 0]);
        for document in [3, 4, 3] {
            s.solved(mine.clone(), document);
        }
        assert_eq!(s.seen_in(&at(&mine)), [3, 4]);
        assert_eq!(s.seen_in(&at(&other)), [7]);
    }

    /// What two pages of an origin come to is one row, which counts both.
    #[test]
    fn a_gap_is_counted_by_origin() {
        let mut s = store();
        let gap = || Construct {
            message: "m".to_owned(),
            of: String::new(),
        };
        assert!(s.lacks("o", gap(), false, false));
        assert!(!s.lacks("o", gap(), false, false));
        assert!(s.lacks("o", gap(), true, true));
        assert!(s.lacks("p", gap(), true, false));
        let rows: Vec<_> = s.feed().rows().cloned().collect();
        let row = |partition: &str, reached| {
            Row::Gap(GapRow {
                partition: partition.to_owned(),
                construct: gap(),
                reached,
                on_visit: true,
            })
        };
        assert_eq!(rows.len(), 2);
        assert!(rows.contains(&row("o", 2)) && rows.contains(&row("p", 1)));
    }

    /// An endpoint says of each sender the last that it sent there, whether the record or the request was known first.
    #[test]
    fn an_endpoint_says_who_sent_to_it() {
        let sent = |s: &mut RecordStore, by, at, status| {
            let x = Exchange {
                outcome: Outcome::Answered {
                    status,
                    by: Answerer::Server,
                    mime: String::new(),
                },
                ..observed::tests::exchange("GET", "https://a.test/of/7?x=1", Destination::None, "")
            };
            s.is_sent(&x, by, at);
        };
        let mut s = store();
        sent(&mut s, Sender::Solver, 5, 200);
        s.api_row(record(A, &["/of/", "{location.id}"]));
        sent(&mut s, Sender::Page, 6, 201);
        sent(&mut s, Sender::Solver, 7, 404);
        s.api_row(record(B, &["/other"]));
        let says = |s: &RecordStore, template: usize| -> Vec<(Sender, i64)> {
            let rows = s.feed().rows().filter_map(|row| match row {
                Row::Group(row) if row.key.template.len() == template => Some(row),
                _ => None,
            });
            let sent = rows.flat_map(|row| row.sent.iter().map(|of| (of.by, of.at)));
            sent.collect()
        };
        assert_eq!(says(&s, 2), [(Sender::Page, 6), (Sender::Solver, 7)]);
        assert_eq!(says(&s, 1), []);
    }
}

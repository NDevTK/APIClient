//! The trusted zone's record store: what is known of the pages of this session, the one copy that the browser's solver panel
//! reads. A row stands in the partition of the origin that this zone stamped on whoever stated it, never the engine's word: a row
//! that an engine could write into another origin's partition would speak for another page.
//!
//! Of it only the reader's splits of an endpoint's guesses outlive the session, in the profile (splits.rs).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use apiclient_view::endpoint::GroupKey;
use apiclient_view::surface::{
    ApiRow, Construct, Feed, FindingRow, GapRow, PartKind, RecordClass, RefusedRow, Row, RowKey,
    SentHere,
};

use crate::groups::{self, Groups, Moved};
use crate::observed::{self, Endpoint, Exchange, Kept};
use crate::splits::{self, Splits};

/// The reader's splits, in the store's directory.
const SPLITS_FILE: &str = "profile.splits";

#[derive(Debug)]
pub struct RecordStore {
    /// The solver panel's rows.
    feed: Feed,
    /// How many pages came to each gap, by partition and construct, and whether one did on the visit's path.
    gap_totals: HashMap<(String, Construct), (u64, bool)>,
    /// The guesses of an endpoint's unknowns the reader split.
    splits: Splits,
    /// The API records by endpoint.
    groups: Groups,
    /// The endpoints the person's page sent requests to.
    observed: HashMap<GroupKey, Endpoint>,
    /// The documents each API record was seen in, by the session's numbers for the zone's records of them.
    seen_in: HashMap<RowKey, Vec<usize>>,
}

impl RecordStore {
    /// The store in directory `dir` of the profile, made if it does not exist.
    pub fn open(dir: &Path) -> RecordStore {
        std::fs::create_dir_all(dir)
            .unwrap_or_else(|e| panic!("the record store {} cannot be made: {e}", dir.display()));
        RecordStore {
            feed: Feed::default(),
            gap_totals: HashMap::new(),
            splits: Splits::load(&dir.join(SPLITS_FILE)),
            groups: Groups::default(),
            observed: HashMap::new(),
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
    /// site's own origin takes the place of one in a sandbox without it.
    pub fn found(&mut self, row: FindingRow) {
        let key = RowKey::Record(row.partition.clone(), row.identity);
        let is_worse = |known: &Row| match known {
            Row::Finding(known) => {
                (known.is_apart, known.is_silent) > (row.is_apart, row.is_silent)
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

    /// `sent` added to each endpoint it was sent to that `to` takes; those where it is the first of its shape.
    fn sent(&mut self, sent: &Kept, to: impl Fn(&GroupKey) -> bool) -> Vec<GroupKey> {
        let parts = observed::read(&sent.exchange, &self.splits);
        let mut new = Vec::new();
        for part in parts.into_iter().filter(|p| to(&p.key)) {
            let key = part.key;
            let split = self.splits.of(&key);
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
            self.tell_records(&key);
        }
        new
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
                        judge(a);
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
            // The run of an attacker's comes behind the record, and another page that tells of the record has none yet.
            a.attacked = a.attacked.or_else(|| was.attacked.clone());
        }
        a.sent_here = self.sent_here(&groups::key_of(&a, &self.splits).0);
        judge(&mut a);
        let moved = self.groups.put(&a, &self.splits);
        self.regroup(moved);
        self.feed.upsert(Row::Api(Box::new(a)));
    }

    /// Segment `segment` of endpoint `key`, which a guess groups, split into its values for this and every later session,
    /// or its split undone; whether that changed anything. The records and what the page sent stand under their new
    /// endpoints at once, and the ones they left are gone from the feed.
    pub fn split(&mut self, key: &GroupKey, segment: usize, split: bool) -> bool {
        if !self.splits.set(key, segment, split) {
            return false;
        }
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
                Some(g) => self.feed.upsert(Row::Group(Box::new(g))),
                None => self.feed.remove(&RowKey::Group(key)),
            }
        }
    }

    /// A request the zone's egress decision refused (fetch.rs's RefusedRequest), recorded beside the solver's
    /// rows, or restated with its sightings and witnesses since; its identity and its first refusal's order never
    /// change.
    pub fn refused(&mut self, row: RefusedRow) {
        if let Some(Row::Refused(was)) = self.feed.get(&RowKey::Refused(row.seq)) {
            assert!(
                (&was.method, &was.url, &was.signal, &was.value)
                    == (&row.method, &row.url, &row.signal, &row.value)
                    && was.sightings < row.sightings
                    && row.witnesses.starts_with(&was.witnesses),
                "refused row {} was restated as another request, or with fewer sightings or witnesses; the zone \
                 keeps each refused request under its first refusal's order and only adds to it",
                row.seq
            );
        }
        self.feed.upsert(Row::Refused(Box::new(row)));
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

/// A request that an attacker has the page send, with no part of theirs in it, is a plain one where the page sends it by itself too: docs/spec/tool-output.md,
/// "Reachable is not relevant".
fn judge(a: &mut ApiRow) {
    if a.part.part == PartKind::Triggered {
        a.class = match a.sent_here.method.as_deref() == Some(&a.method.spelled()) {
            true => RecordClass::PlainApi,
            false => RecordClass::SecurityApi,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::endpoint::{Operation, RequestKind, template_text};
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::{AttackerPart, PartKind, Provenance, RecordClass, UrlAuthority};
    use apiclient_view::unknown::{How, Read, Span, Unknown};
    use fetch_metadata::Destination;
    use std::path::PathBuf;

    const PAGE: &str = "https://a.test";
    const A: u128 = 1;
    const B: u128 = 2;

    /// A store in a directory of its own, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let d = std::env::temp_dir().join(format!(
                "apiclient-record-store-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&d);
            Scratch(d)
        }
        fn open(&self) -> RecordStore {
            RecordStore::open(&self.0)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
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
            class: RecordClass::PlainApi,
            kind: RequestKind::Call,
            method: Span::own("GET"),
            address: spans.collect(),
            resolved,
            operations: Vec::new(),
            operations_by_example: false,
            provenance: Provenance::Derived,
            made_up: vec![],
            uncalled: None,
            is_cut: false,
            written: Vec::new(),
            strays: 0,
            asked: Default::default(),
            made: None,
            replies: Vec::new(),
            door: "fetch".to_owned(),
            attacker: None,
            credentials: Vec::new(),
            destinations: Vec::new(),
            url_authority: UrlAuthority::Unknown,
            part: AttackerPart {
                part: PartKind::None,
                victim_act: None,
            },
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
        let dir = Scratch::new("observed");
        let mut s = dir.open();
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
        let dir = Scratch::new("join");
        let mut s = dir.open();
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
        let dir = Scratch::new("unknown-address");
        let mut s = dir.open();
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
        let dir = Scratch::new("list-of");
        let mut s = dir.open();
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
        let dir = Scratch::new("sent-here");
        let mut s = dir.open();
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
        let dir = Scratch::new("operation");
        let mut s = dir.open();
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
    fn a_split_keeps_what_stands_around_the_identifier() {
        let dir = Scratch::new("split-file");
        let mut s = dir.open();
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
        let dir = Scratch::new("split");
        let mut s = dir.open();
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
        let mut later = dir.open();
        assert_eq!(later.observed(x(2024), None).len(), 1);
        assert_eq!(later.observed(x(2025), None).len(), 1, "the split is kept");
        drop(later);
        assert!(s.split(&key, 1, false));
        let mut again = stands(&s);
        again[0].3.sort_unstable();
        assert_eq!(again, whole);
        assert!(!s.split(&key, 1, false));
        let mut last = dir.open();
        last.observed(x(2024), None);
        assert_eq!(
            last.observed(x(2025), None).len(),
            0,
            "and so is its undoing"
        );
    }

    /// A record is seen in each document that asked for it, once, and another page's record of the same request in its own.
    #[test]
    fn a_record_was_seen_where_the_zone_says() {
        let dir = Scratch::new("seen-in");
        let mut s = dir.open();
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
        let dir = Scratch::new("gaps");
        let mut s = dir.open();
        let gap = || Construct {
            message: "m".to_owned(),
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
}

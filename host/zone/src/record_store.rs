//! The trusted zone's record store: what is known of the pages of this session, the one copy that the browser's solver panel
//! reads. A row stands in the partition of the origin that this zone stamped on whoever stated it, never the engine's word: a row
//! that an engine could write into another origin's partition would speak for another page.
//!
//! Of it only the reader's splits of an endpoint's guesses outlive the session, in the profile (splits.rs).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use apiclient_view::endpoint::GroupKey;
use apiclient_view::surface::{
    ApiRow, Construct, Feed, FindingRow, GapRow, RefusedRow, Row, RowKey, SentHere,
};
use serde_json::Value;

use crate::groups::{self, Groups, Moved};
use crate::observed::{self, Endpoint, Exchange, Kept};
use crate::splits::{self, Splits};

/// The reader's splits, in the store's directory.
const SPLITS_FILE: &str = "profile.splits";

/// One engine instance's account with the store: the partition the zone stamped on it, and its latest crossing count of each gap
/// construct, since the engine states its counts whole in every result.
#[derive(Debug)]
pub struct Reporter {
    partition: String,
    gaps: HashMap<Construct, u64>,
}

impl Reporter {
    /// A new instance's account, in the partition `partition` the zone stamped on its cluster (HTML §7.1.1's serialization of its
    /// origin).
    pub fn new(partition: &str) -> Reporter {
        Reporter {
            partition: partition.to_owned(),
            gaps: HashMap::new(),
        }
    }

    pub fn partition(&self) -> &str {
        &self.partition
    }
}

/// A line of an engine's statement the store refused, with why. The statement is input, so a refusal changes
/// nothing and is reported, never asserted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub line: String,
    pub reason: String,
}

#[derive(Debug)]
pub struct RecordStore {
    /// The solver panel's rows.
    feed: Feed,
    /// Each gap row's crossings summed over the reporters, by partition and construct.
    gap_totals: HashMap<(String, Construct), u64>,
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

    /// What was proven of a page that is solved. A finding is told once: by what it is, and not by the text that proved it.
    pub fn proven(&mut self, row: FindingRow) {
        let key = RowKey::Record(row.partition.clone(), row.identity);
        if self.feed.get(&key).is_none() {
            self.feed.upsert(Row::Finding(Box::new(row)));
        }
    }

    /// What a page that is solved came to and that is not built, and how often pages of its origin came to it.
    pub fn lacks(&mut self, partition: &str, construct: Construct) -> u64 {
        let of = (partition.to_owned(), construct.clone());
        let total = self.gap_totals.entry(of).or_insert(0);
        *total += 1;
        let total = *total;
        self.feed.upsert(Row::Gap(GapRow {
            partition: partition.to_owned(),
            construct,
            site_line: 0,
            reached: total,
        }));
        total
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

    /// API record `a` as it stands now, in its endpoint's group and in the feed.
    fn api_row(&mut self, mut a: ApiRow) {
        a.sent_here = self.sent_here(&groups::key_of(&a, &self.splits).0);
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

    /// The DFAIL constructs `r`'s instance states it crossed (a result document's `_instanceGaps`,
    /// solver/gap_report.h: `[{siteFile, siteLine, message, composed, reached}]`, lifetime counts of the
    /// instance) folded into the Gaps rows of its partition, each row's count the sum of its reporters' latest.
    /// The list is the engine's statement: one of another shape is refused whole, and a row alone where its
    /// count falls below what `r` stated before.
    pub fn gaps(&mut self, r: &mut Reporter, list: &Value) -> Vec<Refusal> {
        let refuse = |v: &Value, reason: &str| Refusal {
            line: v.to_string().chars().take(200).collect(),
            reason: reason.to_owned(),
        };
        let Some(rows) = list.as_array() else {
            return vec![refuse(list, "`_instanceGaps` is not an array")];
        };
        let mut refused = Vec::new();
        for v in rows {
            let fields = (
                v.get("siteFile").and_then(Value::as_str),
                v.get("message").and_then(Value::as_str),
                v.get("siteLine")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
                v.get("reached").and_then(Value::as_u64).filter(|&n| n > 0),
            );
            let (Some(site_file), Some(message), Some(site_line), Some(reached)) = fields else {
                refused.push(refuse(
                    v,
                    "not {siteFile, siteLine, message, reached} with a crossing",
                ));
                continue;
            };
            let construct = Construct {
                site_file: site_file.to_owned(),
                message: message.to_owned(),
            };
            let last = r.gaps.get(&construct).copied().unwrap_or(0);
            if reached < last {
                refused.push(refuse(
                    v,
                    "a crossing count below the one this instance stated",
                ));
                continue;
            }
            r.gaps.insert(construct.clone(), reached);
            let total = self
                .gap_totals
                .entry((r.partition.clone(), construct.clone()))
                .or_insert(0);
            *total += reached - last;
            self.feed.upsert(Row::Gap(GapRow {
                partition: r.partition.clone(),
                construct,
                site_line,
                reached: *total,
            }));
        }
        refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::endpoint::{Operation, RequestKind, template_text};
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::{
        AddressRoot, AttackerPart, PartKind, Provenance, RecordClass, Root, Segment, UrlAuthority,
    };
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

    /// A record of the page whose address is `parts`, each the page's bytes or an unknown spelled `{...}`.
    fn record(digest: u128, parts: &[&str]) -> ApiRow {
        let spans = parts.iter().map(|part| Segment {
            text: (*part).to_owned(),
            provenance: Provenance::Derived,
            root: match part.starts_with('{') {
                true => Root::Other("state".to_owned()),
                false => Root::Literal,
            },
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
            method: "GET".to_owned(),
            address: parts.concat(),
            address_spans: spans.collect(),
            resolved,
            operations: Vec::new(),
            operations_by_example: false,
            provenance: Provenance::Derived,
            door: "fetch".to_owned(),
            address_class: "concrete".to_owned(),
            address_root: AddressRoot::Concrete,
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
        let x = || observed::tests::exchange("GET", u, "", "application/json");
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
        let own = observed::tests::key_of(&observed::tests::exchange("GET", url, "", ""));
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
            s.observed(observed::tests::exchange("GET", u, "", ""), None);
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
        let mut x = observed::tests::exchange("POST", u, "", "application/json");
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
            ..observed::tests::exchange("POST", "https://a.test/gql", "", "application/json")
        };
        let new = s.observed(
            gql(r#"[{"operationName":"A"},{"operationName":"B"}]"#),
            None,
        );
        assert_eq!(new.len(), 2);
        assert_eq!(s.observed(gql(r#"[{"operationName":"B"}]"#), None).len(), 0);
        let of = |id: u128, operations: &[&str]| ApiRow {
            method: "POST".to_owned(),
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
        let x = observed::tests::exchange("GET", &url, "image", "image/webp");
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
        let x = |id: u32| observed::tests::exchange("GET", &url(id), "", "application/json");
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

    /// A gap row sums its reporters' latest counts; a re-stated count changes nothing; a falling count and a
    /// malformed row are refused.
    #[test]
    fn gaps_sum_their_reporters() {
        let dir = Scratch::new("gaps");
        let mut s = dir.open();
        let (mut one, mut two) = (Reporter::new("o"), Reporter::new("o"));
        let g = |n: u64| serde_json::json!([{"siteFile": "a.c", "siteLine": 3, "message": "m", "composed": false, "reached": n}]);
        assert!(s.gaps(&mut one, &g(2)).is_empty());
        assert!(s.gaps(&mut two, &g(1)).is_empty());
        let rev = s.feed().revision();
        assert!(s.gaps(&mut one, &g(2)).is_empty());
        assert_eq!(s.feed().revision(), rev, "a re-stated count is no change");
        let rows: Vec<_> = s.feed().rows().cloned().collect();
        assert_eq!(
            rows,
            vec![Row::Gap(GapRow {
                partition: "o".to_owned(),
                construct: Construct {
                    site_file: "a.c".to_owned(),
                    message: "m".to_owned()
                },
                site_line: 3,
                reached: 3,
            })]
        );
        assert_eq!(s.gaps(&mut one, &g(1)).len(), 1);
        assert_eq!(
            s.gaps(&mut one, &serde_json::json!([{"siteFile": "a.c"}]))
                .len(),
            1
        );
        assert_eq!(s.gaps(&mut one, &serde_json::json!({})).len(), 1);
    }
}

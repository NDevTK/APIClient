//! The solver panel's rows and the feed that carries them: what the record store states about the product, as
//! computed facts and never a rank. A panel filters and sorts by the columns; the four record classes are the
//! only grouping. A row is keyed by what it is, and the feed numbers every change, so a panel re-composes only the
//! rows that changed since its last revision.
//!
//! Named residual. Not covered: the API, Findings, Entry points and Passive rows, keyed by emission identity or
//! by the zone's record of a send. Next diff builds them from the engine's per-record take. Its absence shows as
//! a panel listing only the Gaps tab.

use std::collections::{BTreeMap, HashMap};

/// How the engine came to know a value (solver/engine.h's engine_provenance_token).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Provenance {
    Observed,
    Derived,
    Forced,
}

impl Provenance {
    pub fn of_token(t: &str) -> Option<Provenance> {
        match t {
            "observed" => Some(Provenance::Observed),
            "derived" => Some(Provenance::Derived),
            "forced" => Some(Provenance::Forced),
            _ => None,
        }
    }
}

/// Which source a value's bytes entered through, a fact independent of its provenance: a location.hash value
/// is observed and attacker-rooted, a forced one may be either.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Root {
    /// A literal: no source.
    Literal,
    /// An attacker source, by its name (`location.hash`, `window.name`, a postMessage route).
    Attacker(String),
    /// A source no attacker sets (a server's bytes, app state), by its name.
    Other(String),
}

/// One span of a displayed value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Segment {
    pub text: String,
    pub provenance: Provenance,
    pub root: Root,
}

/// The colour a segment is drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shade {
    Observed,
    Derived,
    Forced,
    AttackerRooted,
}

/// The one colouring every column uses: an attacker root is what a reader must see first, so it wins over how
/// the value was learned.
pub fn colour(s: &Segment) -> Shade {
    match (&s.root, s.provenance) {
        (Root::Attacker(_), _) => Shade::AttackerRooted,
        (_, Provenance::Observed) => Shade::Observed,
        (_, Provenance::Derived) => Shade::Derived,
        (_, Provenance::Forced) => Shade::Forced,
    }
}

/// CLAUDE.md's four record classes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RecordClass {
    /// A request no attacker source roots, or one that can change or reach nothing.
    PlainApi,
    /// A request whose address, a header or its body an attacker source roots.
    SecurityApi,
    /// A request whose origin an attacker source chooses, as Fetch's same-origin test decides it.
    RequestFinding,
    /// An attacker source reaching a DOM or script sink, proven by firing.
    SinkFinding,
}

/// A gap's construct: the DFAIL site's file and its literal message (solver/gap_report.h's identity).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Construct {
    pub site_file: String,
    pub message: String,
}

/// A DFAIL construct a run crossed, in a partition.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GapRow {
    pub partition: String,
    pub construct: Construct,
    pub site_line: u32,
    /// How many crossings the instances of this partition reported.
    pub reached: u64,
}

/// What a row is, which keys it in the feed.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum RowKey {
    /// A gap, by its partition and construct.
    Gap(String, Construct),
}

/// A row of a panel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Row {
    Gap(GapRow),
}

impl Row {
    pub fn key(&self) -> RowKey {
        match self {
            Row::Gap(g) => RowKey::Gap(g.partition.clone(), g.construct.clone()),
        }
    }
}

/// One change since a revision: a row added or replaced, or a key whose row is gone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    Upsert(Row),
    Removed(RowKey),
}

/// The rows and their change order. Each change takes the next revision and moves its key to the end of the
/// order, so `changes_since` costs the changes after a revision, never the rows' count, and a removed key keeps
/// its place until it is upserted again, so a reader behind the removal is told of it.
#[derive(Default, Debug)]
pub struct Feed {
    revision: u64,
    order: BTreeMap<u64, RowKey>,
    rows: HashMap<RowKey, (u64, Option<Row>)>,
}

impl Feed {
    /// The revision of the last change, 0 before any.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn change(&mut self, key: RowKey, row: Option<Row>) {
        self.revision += 1;
        if let Some((at, _)) = self.rows.get(&key) {
            let moved = self.order.remove(at);
            debug_assert_eq!(
                moved.as_ref(),
                Some(&key),
                "a row's revision indexes its key"
            );
        }
        self.order.insert(self.revision, key.clone());
        self.rows.insert(key, (self.revision, row));
    }

    /// `row` added, or the row of its key replaced; an upsert of an equal row is no change.
    pub fn upsert(&mut self, row: Row) {
        let key = row.key();
        if matches!(self.rows.get(&key), Some((_, Some(r))) if *r == row) {
            return;
        }
        self.change(key, Some(row));
    }

    /// The row of `key` gone; a key with no row is no change.
    pub fn remove(&mut self, key: &RowKey) {
        if matches!(self.rows.get(key), Some((_, Some(_)))) {
            self.change(key.clone(), None);
        }
    }

    /// Every change after `revision`, oldest first, one per key at its latest state.
    pub fn changes_since(&self, revision: u64) -> Vec<Change> {
        self.order
            .range(revision + 1..)
            .map(|(_, key)| match &self.rows[key].1 {
                Some(row) => Change::Upsert(row.clone()),
                None => Change::Removed(key.clone()),
            })
            .collect()
    }

    /// The rows now, which every change since revision 0 folds to.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.values().filter_map(|(_, r)| r.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gap(file: &str, reached: u64) -> Row {
        Row::Gap(GapRow {
            partition: "https://a.test".to_owned(),
            construct: Construct {
                site_file: file.to_owned(),
                message: "unbuilt".to_owned(),
            },
            site_line: 7,
            reached,
        })
    }

    #[test]
    fn an_attacker_root_colours_every_provenance() {
        for p in [
            Provenance::Observed,
            Provenance::Derived,
            Provenance::Forced,
        ] {
            let s = Segment {
                text: "x".to_owned(),
                provenance: p,
                root: Root::Attacker("location.hash".to_owned()),
            };
            assert_eq!(colour(&s), Shade::AttackerRooted);
        }
        let s = Segment {
            text: "x".to_owned(),
            provenance: Provenance::Forced,
            root: Root::Other("{ytcfg.data_}".to_owned()),
        };
        assert_eq!(colour(&s), Shade::Forced);
    }

    /// A reader at a revision is told each changed key once, at its latest state; an equal upsert is no
    /// change; a removal reaches a reader behind it; the rows fold the whole feed.
    #[test]
    fn changes_since_a_revision() {
        let mut f = Feed::default();
        f.upsert(gap("a.c", 1));
        f.upsert(gap("b.c", 1));
        let seen = f.revision();
        assert_eq!(seen, 2);
        f.upsert(gap("a.c", 1));
        assert_eq!(f.revision(), 2, "an equal row is no change");
        assert!(f.changes_since(seen).is_empty());
        f.upsert(gap("a.c", 2));
        f.upsert(gap("a.c", 3));
        f.remove(&gap("b.c", 1).key());
        f.remove(&gap("c.c", 1).key());
        assert_eq!(
            f.changes_since(seen),
            vec![
                Change::Upsert(gap("a.c", 3)),
                Change::Removed(gap("b.c", 1).key())
            ]
        );
        assert_eq!(f.changes_since(0).len(), 2);
        assert_eq!(f.rows().collect::<Vec<_>>(), vec![&gap("a.c", 3)]);
    }
}

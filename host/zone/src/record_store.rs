//! The trusted zone's record store: the merged surface of every document and session, the one copy both of its
//! readers use. The scheduler's novelty against the product reads its identity sets (an instance is handed what
//! the product holds and pays a credit only for what it lacks), and the browser's solver panel reads the same
//! store's records.
//!
//! The identities are engine/host/solver/novelty.h's, kept per partition and per spelling. The partition is the
//! origin this zone stamped on the emitting instance's cluster, never anything the engine wrote: an engine runs
//! the page's bundle, so a set it could write into another origin's partition would let one page zero the
//! reward of another's discoveries. A spelling is the engine build's statement of how it digests, so two
//! spellings' sets are disjoint, and none is dropped: the product only grows.
//!
//! A set grows with novel identities, never with repeats: an identity is held once, and a counted identity (a
//! drive of uncalled code) holds one total that each reporter's rise adds to. Each change takes the store's next
//! sequence number, and an instance's handover reads the changes after the last one it was handed, so a
//! handover costs what changed, never the set's size.
//!
//! Named residual. Not covered: persistence across sessions, so each session starts from an empty product.
//! Next diff builds: each partition's set in the host's store, read when an instance of it is seated and
//! appended as it grows. Its absence shows as a second session's census paying every identity the first held.

use std::collections::{BTreeMap, HashMap};

use apiclient_view::identity::{Identity, Line};
use serde_json::Value;

/// A reporter of this store, numbered from 1.
type ReporterId = u32;

/// One identity's place in its set.
#[derive(Clone, Copy, Debug)]
struct Entry {
    /// The sequence number of its last change.
    seq: u64,
    /// The product's total, for a counted kind: the sum of every reporter's latest count.
    total: Option<u64>,
    /// The reporter that first filed it, which is never handed its own plain identity back.
    by: ReporterId,
}

/// One spelling's identities within a partition.
#[derive(Default, Debug)]
struct Set {
    /// Each identity by the sequence number of its last change: the order a handover walks.
    order: BTreeMap<u64, Identity>,
    at: HashMap<Identity, Entry>,
    /// How many of `at` are plain (not counted): the value identities.
    plain: usize,
}

/// One engine instance's account with the store: the partition the zone stamped on it, the sequence number its
/// last handover reached, and its own latest count of each counted identity, since the engine re-states its
/// counts whole in every result and adds its own drives to what it is handed.
#[derive(Debug)]
pub struct Reporter {
    id: ReporterId,
    partition: String,
    handed: u64,
    counted: HashMap<(String, Identity), u64>,
}

impl Reporter {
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

/// What one absorb did: how many lines changed the product, and each refused line.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Absorbed {
    pub added: usize,
    pub refused: Vec<Refusal>,
}

#[derive(Default, Debug)]
pub struct RecordStore {
    /// partition origin -> spelling -> set.
    parts: BTreeMap<String, BTreeMap<String, Set>>,
    /// The next change's sequence number.
    seq: u64,
    reporters: ReporterId,
}

/// A spelling as a set text's first line carries it: non-empty, with no whitespace or control character.
fn spelling_ok(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl RecordStore {
    pub fn new() -> RecordStore {
        RecordStore {
            seq: 1,
            ..RecordStore::default()
        }
    }

    /// A new instance's account, in the partition `partition` the zone stamped on its cluster (HTML §7.1.1's
    /// serialization of its origin). Its first handover is every set of the partition.
    pub fn reporter(&mut self, partition: &str) -> Reporter {
        self.reporters = self
            .reporters
            .checked_add(1)
            .expect("fewer than 2^32 instances report to one store");
        Reporter {
            id: self.reporters,
            partition: partition.to_owned(),
            handed: 0,
            counted: HashMap::new(),
        }
    }

    /// How many value identities the product holds across every partition and spelling: what Level 1's
    /// discount is keyed on. A counted identity is optimism about uncalled code, not value, and is not counted.
    pub fn product_size(&self) -> usize {
        self.parts
            .values()
            .flat_map(|sets| sets.values())
            .map(|s| s.plain)
            .sum()
    }

    /// Folds one result document's `_novelty` member (novelty.h's novelty_json: `{spelling, identities[], …}`)
    /// into `r`'s partition. A member of another shape is refused whole; a line outside the set grammar, or a
    /// count below the one `r` reported before, is refused alone. A counted line adds what `r`'s count rose by
    /// since its last report, so one drive is counted once however many results repeat it.
    pub fn absorb(&mut self, r: &mut Reporter, novelty: &Value) -> Absorbed {
        let shape = novelty
            .get("spelling")
            .and_then(Value::as_str)
            .zip(novelty.get("identities").and_then(Value::as_array));
        let Some((spelling, lines)) = shape.filter(|(s, _)| spelling_ok(s)) else {
            let shown: String = novelty.to_string().chars().take(200).collect();
            return Absorbed {
                added: 0,
                refused: vec![Refusal {
                    line: shown,
                    reason: "not a `_novelty` record {spelling, identities[]} with a spelling of one word"
                        .to_owned(),
                }],
            };
        };
        let set = self
            .parts
            .entry(r.partition.clone())
            .or_default()
            .entry(spelling.to_owned())
            .or_default();
        let mut out = Absorbed::default();
        for v in lines {
            let Some(text) = v.as_str() else {
                out.refused.push(Refusal {
                    line: v.to_string(),
                    reason: "an identity that is not a string".to_owned(),
                });
                continue;
            };
            let line = match Line::parse(text) {
                Ok(l) => l,
                Err(why) => {
                    out.refused.push(Refusal {
                        line: text.to_owned(),
                        reason: why.to_owned(),
                    });
                    continue;
                }
            };
            let (id, rise) = match line {
                Line::Plain(id) => {
                    if set.at.contains_key(&id) {
                        continue;
                    }
                    set.plain += 1;
                    (id, None)
                }
                Line::Counted(id, n) => {
                    let key = (spelling.to_owned(), id);
                    let last = r.counted.get(&key).copied().unwrap_or(0);
                    if n < last {
                        out.refused.push(Refusal {
                            line: text.to_owned(),
                            reason: format!(
                                "a count below the {last} this instance reported before"
                            ),
                        });
                        continue;
                    }
                    if n == last {
                        continue;
                    }
                    r.counted.insert(key, n);
                    (id, Some(n - last))
                }
            };
            let seq = self.seq;
            self.seq += 1;
            let prior = set.at.get(&id).copied();
            if let Some(p) = prior {
                let moved = set.order.remove(&p.seq);
                debug_assert_eq!(
                    moved,
                    Some(id),
                    "an entry's sequence number indexes its identity"
                );
            }
            let total = rise.map(|d| {
                prior
                    .and_then(|p| p.total)
                    .unwrap_or(0)
                    .checked_add(d)
                    .expect("a drive count below 2^64")
            });
            let by = prior.map_or(r.id, |p| p.by);
            set.at.insert(id, Entry { seq, total, by });
            set.order.insert(seq, id);
            out.added += 1;
        }
        out
    }

    /// What `r` has not yet been handed of its partition, as novelty.h's set texts (the spelling line, then one
    /// line per identity, each newline-terminated), one per spelling with a line owed; empty when nothing is
    /// owed. `r` is advanced here, so the caller hands every text in the same turn. A plain identity `r` filed
    /// first is not handed back to it; a counted one is handed at the product's total less `r`'s own count,
    /// since the engine adds its own drives to what it is handed, and not at all where that is zero; it is handed
    /// again whenever any reporter's count of it rose, at the same value where only `r`'s own did.
    pub fn owed(&self, r: &mut Reporter) -> Vec<String> {
        let mut texts = Vec::new();
        if let Some(sets) = self.parts.get(&r.partition) {
            for (spelling, set) in sets {
                let mut text = String::new();
                for (_, id) in set.order.range(r.handed..) {
                    let e = set.at[id];
                    match e.total {
                        None if e.by == r.id => {}
                        None => text.push_str(&format!("{}\n", Line::Plain(*id))),
                        Some(total) => {
                            let own = r
                                .counted
                                .get(&(spelling.clone(), *id))
                                .copied()
                                .unwrap_or(0);
                            debug_assert!(
                                own <= total,
                                "{id}'s own count {own} exceeds the product's total {total}, which sums every \
                                 reporter's latest count including this one's"
                            );
                            if total > own {
                                text.push_str(&format!("{}\n", Line::Counted(*id, total - own)));
                            }
                        }
                    }
                }
                if !text.is_empty() {
                    texts.push(format!("{spelling}\n{text}"));
                }
            }
        }
        r.handed = self.seq;
        texts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "endpoint 3f3cd10f7581604d87d28e192080bc3b";
    const B: &str = "endpoint 5a83af37d66c115d2c920bbefe05a03f";
    const H: &str = "header 35d83127707995eb9af9484e840c6cd3";
    const D: &str = "drive 8f1c30432055408df67b4da407278909";

    fn nov(lines: &[&str]) -> Value {
        json!({"spelling": "novelty/2", "scope": "https://a.test", "identities": lines})
    }

    /// One instance's identities reach a second instance of its partition, and no other partition's; the
    /// first is not handed its own identities back; a repeat changes nothing.
    #[test]
    fn identities_reach_the_partition_only() {
        let mut s = RecordStore::new();
        let mut one = s.reporter("https://a.test");
        let got = s.absorb(&mut one, &nov(&[A, H]));
        assert_eq!(
            got,
            Absorbed {
                added: 2,
                refused: vec![]
            }
        );
        assert_eq!(
            s.absorb(&mut one, &nov(&[A, H])).added,
            0,
            "a repeat is no growth"
        );
        assert_eq!(s.product_size(), 2);
        let mut two = s.reporter("https://a.test");
        assert_eq!(s.owed(&mut two), vec![format!("novelty/2\n{A}\n{H}\n")]);
        assert!(s.owed(&mut two).is_empty(), "a handover is not repeated");
        assert!(
            s.owed(&mut one).is_empty(),
            "an instance is not handed its own identities"
        );
        let mut other = s.reporter("https://b.test");
        assert!(
            s.owed(&mut other).is_empty(),
            "another origin's partition holds nothing"
        );
        // Growth after a handover is handed incrementally.
        assert_eq!(s.absorb(&mut two, &nov(&[A, B])).added, 1);
        assert_eq!(s.owed(&mut one), vec![format!("novelty/2\n{B}\n")]);
    }

    /// A counted identity's total sums each reporter's latest count, a re-stated count adds nothing, and each
    /// reporter is handed the total less its own.
    #[test]
    fn counts_add_once_per_rise() {
        let mut s = RecordStore::new();
        let (mut one, mut two) = (s.reporter("o"), s.reporter("o"));
        s.absorb(&mut one, &nov(&[&format!("{D} 2")]));
        s.absorb(&mut one, &nov(&[&format!("{D} 2")]));
        s.absorb(&mut two, &nov(&[&format!("{D} 3")]));
        assert_eq!(s.owed(&mut one), vec![format!("novelty/2\n{D} 3\n")]);
        assert_eq!(s.owed(&mut two), vec![format!("novelty/2\n{D} 2\n")]);
        s.absorb(&mut one, &nov(&[&format!("{D} 5")]));
        assert_eq!(s.owed(&mut two), vec![format!("novelty/2\n{D} 5\n")]);
        // Its own rise moved the identity, so it is handed again, at the others' unchanged count: the engine
        // raises a known count to the line's and never lowers it, so the repeat changes nothing there.
        assert_eq!(s.owed(&mut one), vec![format!("novelty/2\n{D} 3\n")]);
        let r = s.absorb(&mut one, &nov(&[&format!("{D} 4")]));
        assert_eq!(
            (r.added, r.refused.len()),
            (0, 1),
            "a count below its last is refused"
        );
        assert_eq!(s.product_size(), 0, "a drive is not a value identity");
    }

    /// The engine's statement is input: a malformed member is refused whole and a malformed line alone, and
    /// neither changes the product.
    #[test]
    fn statements_outside_the_grammar_are_refused() {
        let mut s = RecordStore::new();
        let mut r = s.reporter("o");
        for bad in [
            json!(null),
            json!({"identities": [A]}),
            json!({"spelling": "a b", "identities": [A]}),
            json!({"spelling": "novelty/2", "identities": A}),
        ] {
            let got = s.absorb(&mut r, &bad);
            assert_eq!(
                (got.added, got.refused.len()),
                (0, 1),
                "{bad} is refused whole"
            );
        }
        let got = s.absorb(&mut r, &json!({"spelling": "novelty/2",
                                           "identities": [A, 7, "endpoint 3F", &format!("{A} 2"), D]}));
        assert_eq!(got.added, 1);
        assert_eq!(got.refused.len(), 4, "{:?}", got.refused);
        assert_eq!(s.product_size(), 1);
    }

    /// Two spellings' sets are kept apart and both are handed.
    #[test]
    fn spellings_are_disjoint() {
        let mut s = RecordStore::new();
        let mut one = s.reporter("o");
        s.absorb(&mut one, &nov(&[A]));
        s.absorb(
            &mut one,
            &json!({"spelling": "novelty/3", "identities": [A]}),
        );
        assert_eq!(s.product_size(), 2);
        let mut two = s.reporter("o");
        assert_eq!(
            s.owed(&mut two),
            vec![format!("novelty/2\n{A}\n"), format!("novelty/3\n{A}\n")]
        );
    }
}

//! Attacks over two pages of one origin, joined by a piece of browser state (engine/host/solver/state_chain.h): one page's own
//! code stores an attacker's input in it, and another page uses it. Each instance states which pieces its page writes so, and
//! a sink search that only such a piece kept from proof says which one it lacks. This is where the two meet, by the
//! partition the zone stamped on each instance and the piece's name. A join is a proposal, which an instance of the writer
//! runs; nothing here says that it holds.
//!
//! One use of a piece is asked of one writer at a time, the shortest address first, and of the next where the run of the
//! first ended and the search still stands.

use std::collections::{BTreeMap, BTreeSet};

/// A piece of state: the partition of the pages that share it and its name as a read spells it (`localStorage["k"]`).
type Piece = (String, String);

/// A take page's row (solver/state_chain.h's STATE_TAKE_SPELLING).
pub const STATE_SPELLING: &str = "state-writes/1";

/// One run to make: `writer`'s page, whose code stores each of `reads`' pieces, which the page beside it uses.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Proposal {
    pub partition: String,
    pub writer: String,
    pub reads: Vec<(String, String)>,
}

#[derive(Default, Debug)]
pub struct StateChains {
    writers: BTreeMap<Piece, BTreeSet<String>>,
    /// The pages whose searches lack a piece, each with the searches' instances.
    readers: BTreeMap<(Piece, String), BTreeSet<u32>>,
    /// The writers each use was asked of, and the one whose run is out.
    asked: BTreeMap<(Piece, String), (BTreeSet<String>, Option<String>)>,
    changed: bool,
}

impl StateChains {
    /// The page at `page` writes a piece; answers whether nobody had said so.
    pub(crate) fn writes(&mut self, partition: &str, name: &str, page: &str) -> bool {
        let new = self
            .writers
            .entry((partition.to_owned(), name.to_owned()))
            .or_default()
            .insert(page.to_owned());
        self.changed |= new;
        new
    }

    /// The pages whose code stores an attacker's input in a piece.
    pub(crate) fn writers(&self, partition: &str, name: &str) -> impl Iterator<Item = &String> {
        self.writers
            .get(&(partition.to_owned(), name.to_owned()))
            .into_iter()
            .flatten()
    }

    /// Whether instance `by` solves the page at `page` and lacks some piece there.
    pub(crate) fn lacks_at(&self, partition: &str, page: &str, by: u32) -> bool {
        self.readers
            .iter()
            .any(|((piece, at), who)| piece.0 == partition && at == page && who.contains(&by))
    }

    /// The pieces instance `by`'s page at `page` lacks now, in place of what it said last.
    pub(crate) fn lacks(&mut self, partition: &str, page: &str, names: &BTreeSet<&str>, by: u32) {
        self.readers.retain(|(piece, _), who| {
            if !names.contains(piece.1.as_str()) || piece.0 != partition {
                who.remove(&by);
            }
            !who.is_empty()
        });
        for name in names {
            let of = ((partition.to_owned(), (*name).to_owned()), page.to_owned());
            self.changed |= self.readers.entry(of).or_default().insert(by);
        }
    }

    /// The runs to make now: every use of a piece that has none out and a writer it was not asked of, by writer. `held` is
    /// whether the zone holds the load of a page, without which it is not one of a chain. A page that both writes and
    /// uses a piece is its own instance's to solve.
    pub fn proposals(&mut self, held: impl Fn(&str) -> bool) -> Vec<Proposal> {
        let mut runs: BTreeMap<(String, String), Vec<(String, String)>> = BTreeMap::new();
        if !std::mem::take(&mut self.changed) {
            return Vec::new();
        }
        for (piece, reader) in self.readers.keys() {
            let of = self
                .asked
                .entry((piece.clone(), reader.clone()))
                .or_default();
            if of.1.is_some() || !held(reader) {
                continue;
            }
            let next = self
                .writers
                .get(piece)
                .into_iter()
                .flatten()
                .filter(|w| *w != reader && !of.0.contains(*w) && held(w))
                .min_by_key(|w| (w.len(), *w));
            if let Some(w) = next {
                of.0.insert(w.clone());
                of.1 = Some(w.clone());
                runs.entry((piece.0.clone(), w.clone()))
                    .or_default()
                    .push((piece.1.clone(), reader.clone()));
            }
        }
        runs.into_iter()
            .map(|((partition, writer), reads)| Proposal {
                partition,
                writer,
                reads,
            })
            .collect()
    }

    /// The run of `p` ended, or never began.
    pub fn ended(&mut self, p: &Proposal) {
        for (name, reader) in &p.reads {
            let of = ((p.partition.clone(), name.clone()), reader.clone());
            let out = &mut self
                .asked
                .get_mut(&of)
                .expect("a run is of a use that was asked")
                .1;
            debug_assert_eq!(
                out.as_deref(),
                Some(p.writer.as_str()),
                "a run ended that was not the one out"
            );
            *out = None;
        }
        self.changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: &str = "localStorage[\"k\"]";

    fn run(writer: &str, reads: &[&str]) -> Proposal {
        Proposal {
            partition: "o".to_owned(),
            writer: writer.to_owned(),
            reads: reads
                .iter()
                .map(|r| (K.to_owned(), (*r).to_owned()))
                .collect(),
        }
    }

    /// One writer at a time, the shortest address first; the next once the run ended and the search still stands.
    #[test]
    fn a_use_is_asked_of_one_writer_at_a_time() {
        let mut c = StateChains::default();
        c.writes("o", K, "https://o/long");
        c.writes("o", K, "https://o/w");
        c.writes("p", K, "https://p/w");
        assert_eq!(c.proposals(|_| true), []);
        c.lacks("o", "https://o/r", &BTreeSet::from([K]), 1);
        let first = run("https://o/w", &["https://o/r"]);
        assert_eq!(c.proposals(|_| true), std::slice::from_ref(&first));
        c.lacks("o", "https://o/r", &BTreeSet::from([K]), 2);
        assert_eq!(c.proposals(|_| true), []);
        c.ended(&first);
        let second = run("https://o/long", &["https://o/r"]);
        assert_eq!(c.proposals(|_| true), std::slice::from_ref(&second));
        c.lacks("o", "https://o/r", &BTreeSet::new(), 1);
        c.lacks("o", "https://o/r", &BTreeSet::new(), 2);
        c.ended(&second);
        c.writes("o", K, "https://o/third");
        assert_eq!(c.proposals(|_| true), []);
    }

    /// A page whose load the zone does not hold is in no chain until it does, and a page is no reader of its own.
    #[test]
    fn a_page_not_held_is_not_joined() {
        let mut c = StateChains::default();
        c.writes("o", K, "https://o/r");
        c.writes("o", K, "https://o/w");
        c.lacks("o", "https://o/r", &BTreeSet::from([K]), 1);
        assert_eq!(c.proposals(|p| p != "https://o/w"), []);
        c.writes("o", K, "https://o/more");
        let first = run("https://o/w", &["https://o/r"]);
        assert_eq!(c.proposals(|_| true), [first]);
    }
}

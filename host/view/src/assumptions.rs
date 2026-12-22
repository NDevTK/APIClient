//! What the paths of one engine instance assumed, each fact and each set of them held once (solver/assumption_log.h).
//! A set is the set it extends and one fact more, so the worlds of a long loop share what their paths share, and a
//! record's list is built when a person opens it. The depth of a chain is the page's choice, so it is walked by a loop.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, RwLock};

use crate::surface::{Assumed, Assumption};

/// One assumption: of a witness's flow at the act, or a priced decision a minimal set rests on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fact {
    Assumed(Assumed),
    Priced(Assumption),
}

/// Which of the two lists a set belongs to. A set holds facts of one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FactList {
    Assumed,
    Priced,
}

impl Fact {
    pub fn list(&self) -> FactList {
        match self {
            Fact::Assumed(_) => FactList::Assumed,
            Fact::Priced(_) => FactList::Priced,
        }
    }
}

#[derive(Default)]
struct Tables {
    facts: Vec<Fact>,
    /// The set each extends (0 for none) and the fact it adds, both by number from 1.
    sets: Vec<(u32, u32)>,
}

/// One instance's facts and sets, shared by the records that name them and gone with the last of them.
#[derive(Clone, Default)]
pub struct AssumptionLog(Arc<RwLock<Tables>>);

impl fmt::Debug for AssumptionLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let t = self.read();
        write!(
            f,
            "AssumptionLog({} facts, {} sets)",
            t.facts.len(),
            t.sets.len()
        )
    }
}

impl AssumptionLog {
    fn read(&self) -> std::sync::RwLockReadGuard<'_, Tables> {
        self.0
            .read()
            .expect("no writer of an assumption log panics")
    }

    /// Fact `n`, which must be the next number: a number of the instance's own choosing is input.
    pub fn state_fact(&self, n: u64, fact: Fact) -> Result<(), String> {
        let mut t = self
            .0
            .write()
            .expect("no writer of an assumption log panics");
        let next = t.facts.len() as u64 + 1;
        if n != next || u32::try_from(n).is_err() {
            return Err(format!("fact {n} was stated where fact {next} is due"));
        }
        t.facts.push(fact);
        Ok(())
    }

    /// Set `n`, which must be the next number, extending `from` (0 for none) by `fact`, both stated before, with a
    /// fact of the list `from` holds. So a chain only descends, and no list mixes two.
    pub fn state_set(&self, n: u64, from: u64, fact: u64) -> Result<(), String> {
        let mut t = self
            .0
            .write()
            .expect("no writer of an assumption log panics");
        let next = t.sets.len() as u64 + 1;
        if n != next || u32::try_from(n).is_err() {
            return Err(format!("set {n} was stated where set {next} is due"));
        }
        if from >= n {
            return Err(format!(
                "set {n} extends set {from}, which no earlier line states"
            ));
        }
        if fact == 0 || fact > t.facts.len() as u64 {
            return Err(format!(
                "set {n} adds fact {fact}, which no earlier line states"
            ));
        }
        let (from, fact) = (from as u32, fact as u32);
        if from > 0 && t.list(from) != t.facts[fact as usize - 1].list() {
            return Err(format!(
                "set {n} adds a fact of another list than set {from} holds"
            ));
        }
        t.sets.push((from, fact));
        Ok(())
    }

    /// Set `n` (0 for the empty set) as a list of `list`, or why it is none.
    pub fn set(&self, n: u64, list: FactList) -> Result<Assumptions, String> {
        let t = self.read();
        if n > t.sets.len() as u64 {
            return Err(format!("set {n} is named, which no earlier line states"));
        }
        if n > 0 && t.list(n as u32) != list {
            return Err(format!("set {n} is not a set of the list it is named for"));
        }
        Ok(Assumptions {
            log: self.clone(),
            set: n as u32,
        })
    }
}

impl Tables {
    fn list(&self, set: u32) -> FactList {
        let (_, fact) = self.sets[set as usize - 1];
        self.facts[fact as usize - 1].list()
    }
}

/// What one path assumed: a set of its instance's log.
#[derive(Clone)]
pub struct Assumptions {
    log: AssumptionLog,
    set: u32,
}

impl Assumptions {
    pub fn is_empty(&self) -> bool {
        self.set == 0
    }

    /// The distinct facts on the chain, nearest first: a fact about a source hides the earlier ones about it.
    fn facts(&self) -> Vec<Fact> {
        let t = self.log.read();
        let (mut seen, mut sources, mut out) = (HashSet::new(), HashSet::new(), Vec::new());
        let mut at = self.set;
        while at != 0 {
            let (from, fact) = t.sets[at as usize - 1];
            debug_assert!(from < at, "a set extends one stated before it");
            at = from;
            let f = &t.facts[fact as usize - 1];
            let fresh = match f {
                Fact::Assumed(Assumed::Pin { source, .. }) => sources.insert(source.as_str()),
                _ => seen.insert(fact),
            };
            if fresh {
                out.push(f.clone());
            }
        }
        out
    }

    /// A witness's assumptions, by kind (pins, branches, completions) and then text.
    pub fn assumed(&self) -> Vec<Assumed> {
        let mut v: Vec<Assumed> = self
            .facts()
            .into_iter()
            .filter_map(|f| match f {
                Fact::Assumed(a) => Some(a),
                Fact::Priced(_) => None,
            })
            .collect();
        v.sort_by(|a, b| a.order().cmp(&b.order()));
        v
    }

    /// A minimal set's priced decisions, by kind and then name.
    pub fn priced(&self) -> Vec<Assumption> {
        let mut v: Vec<Assumption> = self
            .facts()
            .into_iter()
            .filter_map(|f| match f {
                Fact::Priced(a) => Some(a),
                Fact::Assumed(_) => None,
            })
            .collect();
        v.sort_by(|a, b| (&a.kind, &a.name).cmp(&(&b.kind, &b.name)));
        v
    }
}

/// Two sets of one log are one when their numbers are; of two logs, when their facts are.
impl PartialEq for Assumptions {
    fn eq(&self, o: &Assumptions) -> bool {
        if Arc::ptr_eq(&self.log.0, &o.log.0) && self.set == o.set {
            return true;
        }
        self.assumed() == o.assumed() && self.priced() == o.priced()
    }
}
impl Eq for Assumptions {}

impl fmt::Debug for Assumptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.facts()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(source: &str, value: &str) -> Fact {
        Fact::Assumed(Assumed::Pin {
            source: source.to_owned(),
            value: value.to_owned(),
            kind: "string".to_owned(),
        })
    }

    fn branch(decision: &str, taken: bool) -> Fact {
        Fact::Assumed(Assumed::Branch {
            decision: decision.to_owned(),
            taken,
            over: vec![crate::surface::Over::Driven],
        })
    }

    /// A set's list is its chain's distinct facts in the record's order, the nearest pin of a source alone.
    #[test]
    fn a_chain_reads_as_its_list() {
        let log = AssumptionLog::default();
        for (i, f) in [
            pin("b", "1"),
            branch("z", true),
            pin("a", "1"),
            pin("b", "2"),
        ]
        .into_iter()
        .enumerate()
        {
            log.state_fact(i as u64 + 1, f).expect("the next fact");
        }
        for (n, from, fact) in [(1, 0, 1), (2, 1, 2), (3, 2, 3), (4, 3, 4), (5, 4, 2)] {
            log.state_set(n, from, fact).expect("the next set");
        }
        let got = log
            .set(5, FactList::Assumed)
            .expect("a stated set")
            .assumed();
        let want: Vec<Assumed> = [pin("a", "1"), pin("b", "2"), branch("z", true)]
            .into_iter()
            .map(|f| match f {
                Fact::Assumed(a) => a,
                Fact::Priced(_) => unreachable!("the test states none"),
            })
            .collect();
        assert_eq!(got, want);
        assert!(
            log.set(0, FactList::Priced)
                .expect("the empty set")
                .is_empty()
        );
    }

    /// Every number is input: one out of turn, one not stated before, a set extending itself or a later one, and a set
    /// of the other list are refused, and change nothing.
    #[test]
    fn a_number_no_earlier_line_states_is_refused() {
        let log = AssumptionLog::default();
        assert!(log.state_fact(2, pin("a", "1")).is_err());
        assert!(log.state_set(1, 0, 1).is_err());
        log.state_fact(1, pin("a", "1")).expect("the next fact");
        for (n, from, fact) in [(2, 0, 1), (1, 1, 1), (1, 2, 1), (1, 0, 0), (1, 0, 2)] {
            assert!(
                log.state_set(n, from, fact).is_err(),
                "set {n} from {from} by {fact}"
            );
        }
        log.state_set(1, 0, 1).expect("the next set");
        log.state_fact(
            2,
            Fact::Priced(Assumption {
                kind: "absent-arm".to_owned(),
                name: "x".to_owned(),
            }),
        )
        .expect("the next fact");
        assert!(log.state_set(2, 1, 2).is_err(), "a set of two lists");
        assert!(log.set(1, FactList::Priced).is_err());
        assert!(log.set(2, FactList::Assumed).is_err());
        assert!(log.set(1, FactList::Assumed).is_ok());
    }

    /// A chain as deep as a page likes is read, compared and dropped by a loop.
    #[test]
    fn a_deep_chain_needs_no_stack() {
        let log = AssumptionLog::default();
        for n in 1..=400_000u64 {
            log.state_fact(n, branch(&format!("d{n}"), true))
                .expect("the next fact");
            log.state_set(n, n - 1, n).expect("the next set");
        }
        let deep = log.set(400_000, FactList::Assumed).expect("a stated set");
        assert_eq!(deep.assumed().len(), 400_000);
    }
}

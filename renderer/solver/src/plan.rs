//! From the facts of a path to searches for a text: which units of which source are sought, and what every fact says of them.

use crate::fact::{Fact, Piece};
use crate::trail::Trail;
use crate::way::Source;
use renderer_base::Text;
use renderer_js::store::Name;
use renderer_string_domain::Question;
use std::rc::Rc;

/// The units `from` to `to` of what a source holds are sought, so that every question has its answer.
#[derive(Debug)]
pub(crate) struct Part {
    from: u32,
    to: u32,
    pub questions: Vec<Question>,
}

/// What is sought so that a source's text has every answer of a path.
#[derive(Debug)]
pub(crate) struct Plan {
    pub source: Name,
    /// Apart from each other, the last first.
    pub parts: Vec<Part>,
    /// Whether every question is one that any other text of the source would be asked, so that finding none proves that no
    /// text leads there.
    pub proves: bool,
}

/// The one run of this source's own units that a fact is about.
fn run(fact: &Fact, of: Name) -> Option<(u32, u32)> {
    let mut runs = fact.pieces.iter().filter_map(|piece| match *piece {
        Piece::Of { source, from, to } if source == of => Some((from, to)),
        _ => None,
    });
    runs.next().filter(|_| runs.next().is_none())
}

fn held(of: &[Source], name: Name) -> &Text {
    let source = of.iter().find(|source| source.name == name);
    &source
        .expect("a text says it came from a source the path has read")
        .held
}

impl Plan {
    /// What is sought for the last fact, one plan after the other: in each source it is about, the others staying as they are.
    /// None where it is about no one run of a source's own units.
    ///
    /// Residual: a pair of texts that leads there only together is not found, and the arm runs with its answer given. The diff
    /// that seeks the texts of a fact's sources at once finds it; the tests over scripts made by chance count such pages.
    pub fn all(last: &Fact, of: &[Source]) -> Vec<Plan> {
        let mut plans: Vec<Plan> = Vec::new();
        for piece in &last.pieces {
            let Piece::Of { source, .. } = *piece else {
                continue;
            };
            if plans.iter().any(|plan| plan.source == source) || run(last, source).is_none() {
                continue;
            }
            let facts = of.iter().find(|of| of.name == source);
            let facts = &facts.expect("a source the path has read").facts;
            let likely = Plan::likely(facts, source, of);
            let exact =
                (!likely.proves && is_exact(last, source)).then(|| Plan::exact(facts, source, of));
            plans.push(likely);
            plans.extend(exact);
        }
        plans
    }

    /// Seeks the units that the last fact is about, and those of every other fact that the source's text does not have: one
    /// whose answer was given. All other units stay as they are.
    fn likely(facts: &Trail<Rc<Fact>>, source: Name, of: &[Source]) -> Plan {
        let mut parts: Vec<Part> = Vec::new();
        let given = facts.iter().filter(|fact| fact.given);
        for (from, to) in given.filter_map(|fact| run(fact, source)) {
            let apart = |part: &Part| to <= part.from || part.to <= from;
            if parts.iter().all(apart) {
                parts.push(Part {
                    from,
                    to,
                    questions: Vec::new(),
                });
            }
        }
        // From the end, so that a text of another length moves no units that are still to be sought.
        parts.sort_by_key(|part| std::cmp::Reverse(part.from));
        let mut proves = true;
        for part in &mut parts {
            for fact in facts.iter() {
                if let Some(question) = question(fact, source, (part.from, part.to), of) {
                    part.questions.push(question);
                    proves &= is_exact(fact, source);
                }
            }
        }
        Plan {
            source,
            parts,
            proves,
        }
    }

    /// Seeks the whole text of the source by the exact facts alone. What the others say of a text of another length, only the
    /// page itself shows.
    fn exact(facts: &Trail<Rc<Fact>>, source: Name, of: &[Source]) -> Plan {
        let (from, to) = (0, held(of, source).len() as u32);
        let exact = facts.iter().filter(|fact| is_exact(fact, source));
        let questions = exact.filter_map(|fact| question(fact, source, (from, to), of));
        let part = Part {
            from,
            to,
            questions: questions.collect(),
        };
        Plan {
            source,
            parts: vec![part],
            proves: true,
        }
    }
}

/// Whether the fact asks the same of every text the source may hold, whatever other sources do.
fn is_exact(fact: &Fact, of: Name) -> bool {
    let other = |piece: &Piece| matches!(piece, Piece::Of { source, .. } if *source != of);
    fact.exact && !fact.pieces.iter().any(other)
}

impl Part {
    /// What the source holds with `text` in the place of the units sought.
    pub fn filled(&self, held: &Text, text: &Text) -> Text {
        let (from, to) = (self.from as usize, self.to as usize);
        let units = (0..from)
            .chain(to..held.len())
            .filter_map(|at| held.unit(at));
        let mut units: Vec<u16> = units.collect();
        units.splice(from..from, text.units());
        Text::from_units(&units)
    }
}

/// What a fact asks of the units sought. `None` where it asks nothing, or nothing that a question of the string domain asks:
/// a search without it takes more texts, never fewer.
fn question(fact: &Fact, source: Name, (from, to): (u32, u32), of: &[Source]) -> Option<Question> {
    let (mut before, mut after): (Vec<u16>, Vec<u16>) = (Vec::new(), Vec::new());
    let mut found = false;
    let own = held(of, source);
    let mut add = |found: bool, text: &Text, units: std::ops::Range<u32>| {
        let into = if found { &mut after } else { &mut before };
        into.extend(units.filter_map(|at| text.unit(at as usize)));
    };
    for piece in &fact.pieces {
        match *piece {
            Piece::Known(ref text) => add(found, text, 0..text.len() as u32),
            Piece::Of {
                source: other,
                from: first,
                to: last,
            } if other != source => add(found, held(of, other), first..last),
            Piece::Of {
                from: first,
                to: last,
                ..
            } => {
                let beside = if from == to {
                    // What stands at an empty place is the empty text there, or the source's whole.
                    !(fact.exact || (first, last) == (from, to))
                } else {
                    last <= from || first >= to
                };
                if beside {
                    add(found, own, first..last);
                    continue;
                }
                if found || first > from || last < to {
                    return None;
                }
                add(false, own, first..from);
                add(true, own, to..last);
                found = true;
            }
            // Units made of a source's, whose text this search does not know.
            Piece::Made => return None,
        }
    }
    if !found {
        return None;
    }
    let around = (Text::from_units(&before), Text::from_units(&after));
    let around = (!around.0.is_empty() || !around.1.is_empty()).then_some(around);
    Some(Question {
        test: fact.test.clone(),
        yes: fact.yes,
        around,
    })
}

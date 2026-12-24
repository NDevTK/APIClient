//! From the facts of a path to searches for a text: which units of which source are sought, and what every fact says of them.

use crate::fact::{Fact, Facts, Piece};
use renderer_base::Text;
use renderer_js::store::Name;
use renderer_string_domain::Question;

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

/// The one run of a source's own units that a fact is about.
fn run(fact: &Fact) -> Option<(Name, u32, u32)> {
    let mut runs = fact
        .pieces
        .iter()
        .filter(|piece| !matches!(piece, Piece::Known(_)));
    match (runs.next(), runs.next()) {
        (Some(&Piece::Of { source, from, to }), None) => Some((source, from, to)),
        _ => None,
    }
}

impl Plan {
    /// Seeks the units that the last fact is about, and those of every other fact that the source's text does not have: one
    /// whose answer was given. All other units stay as they are.
    ///
    /// `None` where the last fact is about no one run of a source's own units. `held` is what the source holds.
    pub fn likely(facts: &Facts, held: impl Fn(Name) -> Text) -> Option<Plan> {
        let (source, ..) = run(facts.iter().next()?)?;
        let held = held(source);
        let mut parts: Vec<Part> = Vec::new();
        for (of, from, to) in facts.iter().filter(|fact| fact.given).filter_map(run) {
            let apart = |part: &Part| to <= part.from || part.to <= from;
            if of == source && parts.iter().all(apart) {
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
                if let Some(question) = question(fact, source, (part.from, part.to), &held) {
                    part.questions.push(question);
                    proves &= fact.exact;
                }
            }
        }
        Some(Plan {
            source,
            parts,
            proves,
        })
    }

    /// Seeks the whole text of the source by the exact facts alone. What the others say of a text of another length, only the
    /// page itself shows.
    ///
    /// `None` where the last fact is not exact.
    pub fn exact(facts: &Facts, held: impl Fn(Name) -> Text) -> Option<Plan> {
        let last = facts.iter().next().filter(|fact| fact.exact)?;
        let (source, ..) = run(last)?;
        let held = held(source);
        let (from, to) = (0, held.len() as u32);
        let exact = facts.iter().filter(|fact| fact.exact);
        let questions = exact.filter_map(|fact| question(fact, source, (from, to), &held));
        let part = Part {
            from,
            to,
            questions: questions.collect(),
        };
        Some(Plan {
            source,
            parts: vec![part],
            proves: true,
        })
    }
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
fn question(fact: &Fact, source: Name, (from, to): (u32, u32), held: &Text) -> Option<Question> {
    let (mut before, mut after): (Vec<u16>, Vec<u16>) = (Vec::new(), Vec::new());
    let mut found = false;
    let mut add = |found: bool, text: &Text, units: std::ops::Range<u32>| {
        let into = if found { &mut after } else { &mut before };
        into.extend(units.filter_map(|at| text.unit(at as usize)));
    };
    for piece in &fact.pieces {
        match *piece {
            Piece::Known(ref text) => add(found, text, 0..text.len() as u32),
            Piece::Of {
                source: of,
                from: first,
                to: last,
            } if of == source => {
                let beside = if from == to {
                    // What stands at an empty place is the empty text there, or the source's whole.
                    !(fact.exact || (first, last) == (from, to))
                } else {
                    last <= from || first >= to
                };
                if beside {
                    add(found, held, first..last);
                    continue;
                }
                if found || first > from || last < to {
                    return None;
                }
                add(false, held, first..from);
                add(true, held, to..last);
                found = true;
            }
            // Units made of the source's, or another source's, whose text this search does not know.
            Piece::Made | Piece::Of { .. } => return None,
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

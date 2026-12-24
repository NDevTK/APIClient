//! How a text was put together from an unknown's: what stands beside its units, and between which places they were cut out. It
//! says where units stand, whatever text the unknown has, and nothing of what was done to them.

use crate::store::Store;
use crate::text;
use crate::unknown::Unknown;
use renderer_base::Text;
use renderer_heap::{Mem, Ref, Value, record};

record! {
    /// How a text was cut from another: the units that lie inside each of these places, whatever its length.
    pub struct Window = 41 {
        gap: u16,
        /// Not the first units, so many.
        pub skip: u32,
        /// Only the last units, so many, or `ALL`.
        pub last: u32,
        /// Only the first units, so many, or `ALL`.
        pub first: u32,
        /// Not the last units, so many.
        pub drop: u32,
        gap2: u32,
        /// The text it was cut from.
        pub from: Value,
    }
}

/// So many units that no text has them.
pub const ALL: u32 = u32::MAX;

/// A place in a text, counted from its start or from its end, and never past the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Start(u32),
    End(u32),
}

/// The numbers of a `Window`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places {
    pub skip: u32,
    pub last: u32,
    pub first: u32,
    pub drop: u32,
}

impl Places {
    /// From one place to another.
    pub fn between(from: Bound, to: Bound) -> Places {
        let (skip, last) = match from {
            Bound::Start(at) => (at, ALL),
            Bound::End(left) => (0, left),
        };
        let (first, drop) = match to {
            Bound::Start(at) => (at, 0),
            Bound::End(left) => (ALL, left),
        };
        Places {
            skip,
            last,
            first,
            drop,
        }
    }

    /// The first unit of a text of this length that lies inside, and how many do.
    pub fn of(self, length: u32) -> (u32, u32) {
        let start = self.skip.max(length.saturating_sub(self.last)).min(length);
        let end = self.first.min(length.saturating_sub(self.drop));
        (start, end.saturating_sub(start))
    }

    /// These places of what lies inside `self`, as places of the whole; `None` where four numbers do not say it.
    pub fn then(self, inner: Places) -> Option<Places> {
        let none = |places: u32| places == ALL;
        if !none(inner.last) && !none(self.first) || !none(inner.first) && !none(self.last) {
            // The end, or the start, that is counted from is one place of a short text and another of a long one.
            return None;
        }
        let more = |a: u32, b: u32| if none(a) { ALL } else { a.saturating_add(b) };
        let less = |a: u32, b: u32| if none(a) { ALL } else { a.saturating_sub(b) };
        Some(Places {
            skip: self.skip.saturating_add(inner.skip),
            last: less(self.last, inner.skip).min(more(inner.last, self.drop)),
            first: less(self.first, inner.drop).min(more(inner.first, self.skip)),
            drop: self.drop.saturating_add(inner.drop),
        })
    }
}

impl Window {
    pub fn places(&self) -> Places {
        Places {
            skip: self.skip,
            last: self.last,
            first: self.first,
            drop: self.drop,
        }
    }

    pub fn make(mem: &mut Mem, from: Value, places: Places) -> Ref<Window> {
        let (r, new) = mem.make::<Window>(0);
        (new.skip, new.last, new.first, new.drop) =
            (places.skip, places.last, places.first, places.drop);
        new.from = from;
        r
    }
}

/// What makes a text, in the order in which it is put together: each takes the texts made last and leaves one.
#[derive(Clone, Debug)]
pub enum Step {
    /// Units that no unknown gave.
    Known(Text),
    /// The text of an unknown.
    Of(Ref<Unknown>),
    /// So many units made of an unknown's text, which none of them is.
    Made(u32),
    /// The last text behind the one before.
    Join,
    /// The units inside of these places.
    Cut(Places),
}

/// The steps that make a text.
///
/// Residual: they are found in one go, and known units are copied out. The diff that gives the solver's own work a machine
/// finds them at the quantum and names a long text by its content; until then a question about a text of megabytes holds the
/// driver up for as long.
pub fn steps(store: &Store, mem: &Mem, v: Value) -> Vec<Step> {
    enum Next {
        Text(Value),
        Step(Step),
    }
    let mut steps = Vec::new();
    let mut next = vec![Next::Text(v)];
    while let Some(at) = next.pop() {
        let v = match at {
            Next::Step(step) => {
                steps.push(step);
                continue;
            }
            Next::Text(v) => v,
        };
        match text::pieces(store, mem, v) {
            text::Made::Known => steps.push(Step::Known(text::whole(store, mem, v))),
            text::Made::Of(unknown) => steps.push(Step::Of(unknown)),
            text::Made::Other => steps.push(Step::Made(text::len(store, mem, v))),
            text::Made::Join(left, right) => {
                next.extend([Next::Step(Step::Join), Next::Text(right), Next::Text(left)]);
            }
            text::Made::Cut(of, places) => {
                next.extend([Next::Step(Step::Cut(places)), Next::Text(of)]);
            }
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::{Bound, Places};

    #[test]
    fn a_cut_of_a_cut_is_a_cut() {
        let bounds = |n| [Bound::Start(n), Bound::End(n)];
        let all = (0..4).flat_map(bounds);
        let all: Vec<Places> = all
            .clone()
            .flat_map(|from| all.clone().map(move |to| Places::between(from, to)))
            .collect();
        let mut said = 0;
        for outer in &all {
            for inner in &all {
                let Some(both) = outer.then(*inner) else {
                    continue;
                };
                said += 1;
                for length in 0..12 {
                    let (from, inside) = outer.of(length);
                    let (then, count) = inner.of(inside);
                    let (start, len) = both.of(length);
                    let same = count == len && (len == 0 || start == from + then);
                    assert!(same, "{outer:?} then {inner:?} of {length}: {both:?}");
                }
            }
        }
        assert!(said > all.len() * all.len() / 2, "{said}");
    }
}

//! How a text was put together from an unknown's: what stands beside its units, and between which places they were cut out. It
//! says where units stand, whatever text the unknown has, and nothing of what was done to them.

use crate::spot::Spot;
use crate::store::{Name, Store};
use crate::text;
use crate::unknown::{self, as_unknown};
use renderer_base::Text;
use renderer_heap::{Mem, Ref, Value, record};

record! {
    /// How a text was cut from another: the units that lie inside each of these places, whatever its length.
    pub struct Window = 41 {
        /// The unit of a `Split`, whose places are then in `skip` and `first`, or the group of a `Grouped`: see there for the others.
        unit: u16,
        /// Not the first units, so many.
        pub skip: u32,
        /// Only the last units, so many, or `ALL`.
        pub last: u32,
        /// Only the first units, so many, or `ALL`.
        pub first: u32,
        /// Not the last units, so many.
        pub drop: u32,
        /// 1 for a `Split`, 2 for a `Grouped`.
        split: u32,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// Two places in a text counted by the units in it that are this one: 0 is the start, 2n - 1 stands before the n-th such unit
/// and 2n behind it. A text with fewer such units ends before the place, as it does before `ALL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Split {
    pub unit: u16,
    pub from: u32,
    pub to: u32,
}

impl Split {
    pub fn of(self, units: &[u16]) -> (u32, u32) {
        let place = |n: u32| {
            let Some(before) = n.checked_sub(1) else {
                return 0;
            };
            let mut at = (0..units.len()).filter(|at| units[*at] == self.unit);
            let at = at.nth(before as usize / 2);
            at.map_or(units.len(), |at| at + before as usize % 2) as u32
        };
        let (from, to) = (place(self.from), place(self.to));
        (from, to.saturating_sub(from))
    }

    /// See [`Places::then`].
    fn then(self, inner: Split) -> Option<Split> {
        // The first such unit inside is the one that the first place stands before or behind of.
        let outer = |n: u32| match n {
            ALL => ALL,
            0 => self.from,
            n => (self.from + self.from % 2).saturating_add(n) - 2 * (self.from % 2),
        };
        (self.unit == inner.unit).then(|| Split {
            unit: self.unit,
            from: outer(inner.from),
            to: outer(inner.to).min(self.to),
        })
    }
}

/// What a group has of the match of a pattern that was looked for from the unit `at` on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Grouped {
    pub pattern: u32,
    pub group: u16,
    pub at: u32,
    /// Its first unit in the text at hand, and how many it has there.
    pub from: u32,
    pub count: u32,
}

/// Between which places a text was cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cutting {
    Places(Places),
    Split(Split),
    /// Only the pattern says where another text has it.
    Group(Grouped),
}

impl Cutting {
    /// The one cut of a text that is `self` and then `inner`, if one says it.
    pub fn then(self, inner: Cutting) -> Option<Cutting> {
        match (self, inner) {
            (Cutting::Places(outer), Cutting::Places(inner)) => {
                outer.then(inner).map(Cutting::Places)
            }
            (Cutting::Split(outer), Cutting::Split(inner)) => outer.then(inner).map(Cutting::Split),
            _ => None,
        }
    }

    /// The first unit inside, and how many are: of a group, in the text at hand.
    pub fn of(self, units: &[u16]) -> (u32, u32) {
        match self {
            Cutting::Places(places) => places.of(units.len() as u32),
            Cutting::Split(split) => split.of(units),
            Cutting::Group(group) => (group.from, group.count),
        }
    }

    /// The units that lie inside of each text which begins with these, as far as they are the same in all, and whether nothing else does.
    pub fn beginning(self, begins: &[u16]) -> (&[u16], bool) {
        let length = begins.len();
        let (from, to) = match self {
            Cutting::Places(of) if of.last == ALL && of.drop == 0 => (of.skip, of.first),
            Cutting::Places(_) | Cutting::Group(_) => return (&[], false),
            Cutting::Split(split) => {
                let (from, count) = split.of(begins);
                let found = begins.iter().filter(|unit| **unit == split.unit).count();
                // Behind the last of those units that are known there may be more.
                let is_found = |place: u32| (place as usize).div_ceil(2) <= found;
                match (is_found(split.from), is_found(split.to)) {
                    (true, true) => (from, from + count),
                    (true, false) => (from, ALL),
                    (false, _) => return (&[], false),
                }
            }
        };
        let (from, to) = (from as usize, to as usize);
        (
            &begins[from.min(length)..to.max(from).min(length)],
            to <= length,
        )
    }
}

impl Window {
    pub fn cutting(&self) -> Cutting {
        if self.split == 2 {
            return Cutting::Group(Grouped {
                pattern: self.skip,
                group: self.unit,
                at: self.last,
                from: self.first,
                count: self.drop,
            });
        }
        if self.split != 0 {
            return Cutting::Split(Split {
                unit: self.unit,
                from: self.skip,
                to: self.first,
            });
        }
        Cutting::Places(Places {
            skip: self.skip,
            last: self.last,
            first: self.first,
            drop: self.drop,
        })
    }

    pub fn make(mem: &mut Mem, from: Value, cutting: Cutting) -> Ref<Window> {
        let (r, new) = mem.make::<Window>(0);
        new.from = from;
        match cutting {
            Cutting::Places(places) => {
                (new.skip, new.last, new.first, new.drop) =
                    (places.skip, places.last, places.first, places.drop);
            }
            Cutting::Split(split) => {
                (new.split, new.unit, new.skip, new.first) = (1, split.unit, split.from, split.to);
            }
            Cutting::Group(of) => {
                (new.split, new.unit, new.skip, new.last) = (2, of.group, of.pattern, of.at);
                (new.first, new.drop) = (of.from, of.count);
            }
        }
        r
    }
}

/// What makes a text, in the order in which it is put together: each takes the texts made last and leaves one.
#[derive(Clone, Debug)]
pub enum Step {
    /// Units that no unknown gave.
    Known(Text),
    /// The text of a source.
    Of(Name),
    /// The text that stands at a place of a JSON text.
    At(Ref<Spot>),
    /// Units that were made of an unknown on the path as it stands, and that say no more of it.
    Made(Text),
    /// The last text behind the one before.
    Join,
    /// The units between these places.
    Cut(Cutting),
    /// The text that it spells with escapes, where a `+` is a space if so.
    Decode { plus: bool },
}

/// Those that make the text of an unknown, of which there may be none at hand.
pub fn steps_of(store: &Store, mem: &Mem, v: Value) -> Vec<Step> {
    if let Some(text) = unknown::example(mem, v) {
        return steps(store, mem, text);
    }
    let unknown = mem.get(as_unknown(v).expect("a value that is none at hand"));
    vec![match (unknown.source(), unknown.spot.some()) {
        (Some(source), _) => Step::Of(source),
        (None, Some(spot)) => Step::At(spot),
        (None, None) => {
            let mut names = String::from("made of");
            let mut left: Vec<_> = unknown.made_of().collect();
            while let Some(r) = left.pop() {
                let of = mem.get(r);
                left.extend(of.made_of());
                if let Some(source) = of.source() {
                    names += &format!(" {}", store.text(source));
                }
            }
            Step::Made(Text::from(&names[..]))
        }
    }]
}

/// The steps that make a text.
///
/// Residual: they are found in one go, and known units are copied out. The diff that gives the solver's own work a machine
/// finds them at the quantum and names a long text by its content; until then a question about a text of megabytes holds the
/// driver up for as long.
pub fn steps(store: &Store, mem: &Mem, v: Value) -> Vec<Step> {
    enum Next {
        Text(Value),
        /// The units of a text from one place to another.
        Inside(Value, i64, i64),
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
            Next::Text(v) => match text::cut_by_hand(store, mem, v) {
                Some((of, start)) => {
                    let start = i64::from(start);
                    let end = start + i64::from(text::len(store, mem, v));
                    next.push(Next::Inside(of, start, end));
                    continue;
                }
                None => v,
            },
            Next::Inside(v, from, to) => {
                let length = i64::from(text::len(store, mem, v));
                if from > length || to < 0 {
                    steps.push(Step::Known(Text::from("")));
                    continue;
                }
                // What lies whole inside is there whatever its text is, an empty one at the edge too.
                if from <= 0 && to >= length {
                    next.push(Next::Text(v));
                    continue;
                }
                let [start, end] = [from, to].map(|at| at.clamp(0, length) as u32);
                match text::pieces(store, mem, v) {
                    text::Made::Known => {
                        let units = text::units(store, mem, v);
                        let units = &units[start as usize..end as usize];
                        steps.push(Step::Known(Text::from_units(units)));
                    }
                    text::Made::Join(left, right) => {
                        let middle = i64::from(text::len(store, mem, left));
                        let first = Next::Inside(left, from, to);
                        let second = Next::Inside(right, from - middle, to - middle);
                        next.extend([Next::Step(Step::Join), second, first]);
                    }
                    _ => {
                        let to = match to >= length {
                            true => Bound::End(0),
                            false => Bound::Start(end),
                        };
                        let places = Places::between(Bound::Start(start), to);
                        let cut = Next::Step(Step::Cut(Cutting::Places(places)));
                        next.extend([cut, Next::Text(v)]);
                    }
                }
                continue;
            }
        };
        match text::pieces(store, mem, v) {
            text::Made::Known => steps.push(Step::Known(text::whole(store, mem, v))),
            text::Made::Of(unknown) if let Some(source) = mem.get(unknown).source() => {
                steps.push(Step::Of(source));
            }
            text::Made::Of(unknown) if let Some(spot) = mem.get(unknown).spot.some() => {
                steps.push(Step::At(spot));
            }
            text::Made::Of(_) | text::Made::Other(_) => {
                steps.push(Step::Made(text::whole(store, mem, v)));
            }
            text::Made::Join(left, right) => {
                next.extend([Next::Step(Step::Join), Next::Text(right), Next::Text(left)]);
            }
            text::Made::Decoded(from, plus) => {
                next.extend([Next::Step(Step::Decode { plus }), Next::Text(from)]);
            }
            text::Made::Cut(of, cutting) => {
                next.extend([Next::Step(Step::Cut(cutting)), Next::Text(of)]);
            }
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::{ALL, Bound, Cutting, Places, Split};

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

    #[test]
    fn a_split_of_a_split_is_a_split() {
        let all = (0..6).flat_map(|from| (0..7).chain([ALL]).map(move |to| (from, to)));
        let all = all.map(|(from, to)| Split { unit: 1, from, to });
        let texts = (0..6)
            .flat_map(|len| (0..1 << len).map(move |bits| (0..len).map(move |i| bits >> i & 1)));
        let texts: Vec<Vec<u16>> = texts.map(Iterator::collect).collect();
        for outer in all.clone() {
            for inner in all.clone() {
                let both = outer.then(inner).expect("one unit parts both");
                for units in &texts {
                    let (from, inside) = outer.of(units);
                    let (then, count) = inner.of(&units[from as usize..][..inside as usize]);
                    let (start, len) = both.of(units);
                    let same = count == len && (len == 0 || start == from + then);
                    assert!(same, "{outer:?} then {inner:?} of {units:?}: {both:?}");
                }
            }
        }
    }

    #[test]
    fn a_cut_of_a_beginning_is_that_of_each_text_with_it() {
        let begins: Vec<u16> = "?a=b&?c".encode_utf16().collect();
        let bounds = |n| [Bound::Start(n), Bound::End(n)];
        let all: Vec<Bound> = (0..12).flat_map(bounds).collect();
        let pairs = all
            .iter()
            .flat_map(|from| all.iter().map(move |to| (*from, *to)));
        let places = pairs.map(|(from, to)| Cutting::Places(Places::between(from, to)));
        let splits = (0..8).flat_map(|from| (from..9).map(move |to| (from, to)));
        let unit = u16::from(b'?');
        let splits = splits.map(|(from, to)| Cutting::Split(Split { unit, from, to }));
        let mut said = 0;
        for cutting in places.chain(splits) {
            let (known, is_all) = cutting.beginning(&begins);
            said += known.len();
            for behind in ["", "x", "??", "x?y?z?w?"] {
                let whole: Vec<u16> = begins
                    .iter()
                    .copied()
                    .chain(behind.encode_utf16())
                    .collect();
                let (from, count) = cutting.of(&whole);
                let inside = &whole[from as usize..(from + count) as usize];
                assert!(inside.starts_with(known), "{cutting:?} of {behind}");
                assert!(!is_all || inside == known, "{cutting:?} of {behind}");
            }
        }
        assert!(said > 100);
    }
}

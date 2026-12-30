//! Numbers that are a place in an unknown's text: how long it is, or where a text first stands in it, and a whole number added
//! to that. Every question about such a number is one of the text, and a cut between such places says them.
//!
//! The number itself, with nothing added, is the root. All comparisons are asked of it as "is it `k` or more?", or whether it is
//! `k` where that is another question, so that `i !== -1`, `i > -1` and `i >= 0` are one, asked once.

use crate::object::tag;
use crate::operate;
use crate::origin::{self, ALL, Bound, Cutting, Grouped, Places, Split, Step};
use crate::pattern;
use crate::spot::Sort;
use crate::store::Store;
use crate::text;
use crate::unknown::{self, Holds, Made, Question, Unknown, as_unknown, example, known};
use renderer_base::Text;
use renderer_content::code::Compare;
use renderer_heap::{Mem, Ref, Value, record};

record! {
    /// In the unknown that is a text itself it says which one is its length.
    pub struct Measure = 42 {
        gap: u16,
        plus: i32,
        /// The text measured, or a hole in that text's own.
        of: Value,
        /// The text whose first place it is, -1 where it stands nowhere, or a hole for the length.
        sought: Value,
        /// The unknown without what was added, or none in that one's own.
        root: Ref<Unknown>,
    }
}

#[derive(Clone, Copy)]
pub struct Measured {
    pub root: Ref<Unknown>,
    pub plus: i32,
    pub of: Value,
    /// The text whose first place it is; `None` for the length.
    pub sought: Option<Value>,
}

/// What the unknown `v` measures, if it does.
pub fn measured(mem: &Mem, v: Value) -> Option<Measured> {
    let r = as_unknown(v)?;
    let measure = mem.get(mem.get(r).measure.some()?);
    (measure.of != Value::HOLE).then(|| Measured {
        root: measure.root.some().unwrap_or(r),
        plus: measure.plus,
        of: measure.of,
        sought: Some(measure.sought).filter(|sought| *sought != Value::HOLE),
    })
}

/// Says of the unknown `v` that it is the length of the text `of`, or with `sought`, a text, its first place there.
pub fn measure(mem: &mut Mem, v: Value, of: Value, sought: Option<Value>) {
    let Some(r) = as_unknown(v).filter(|_| example(mem, of).is_some_and(text::is_text)) else {
        return;
    };
    if sought.is_some_and(|v| !text::is_text(v)) {
        return;
    }
    unknown::always(mem, v, Sort::Number);
    let (measure, new) = mem.make::<Measure>(0);
    new.of = of;
    new.sought = sought.unwrap_or(Value::HOLE);
    mem.edit(r).measure = measure;
    let least = if sought.is_some() { -1.0 } else { 0.0 };
    unknown::at_least(mem, r, least);
}

/// The length of a text, an unknown where units of it are from outside.
pub fn length_of(store: &Store, mem: &mut Mem, text: Value) -> Value {
    let of = unknown::whole(store, mem, text);
    length(store, mem, of)
}

/// The length of a text that the path may not know: one number, however often it is asked for, so that what the path learns of it
/// holds wherever it is read.
pub fn length(store: &Store, mem: &mut Mem, of: Value) -> Value {
    let count = |mem: &Mem, text| Value::number(f64::from(text::len(store, mem, text)));
    if let Some(text) = known(mem, of) {
        return count(mem, text);
    }
    let r = as_unknown(of).expect("a text that is not known");
    if let Some(own) = mem.get(r).measure.some() {
        return Value::handle::<{ tag::UNKNOWN }, _>(mem.get(own).root);
    }
    let text = example(mem, of).filter(|text| text::is_text(*text));
    let example = text.map_or(Value::HOLE, |text| count(mem, text));
    let length = unknown::derived(mem, &[of], example);
    let Some(text) = text else {
        return length;
    };
    measure(mem, length, of, None);
    let root = as_unknown(length).expect("just made");
    if unknown::holds(mem, of) == Holds::ForEvery {
        let least = origin::edges(store, mem, text).least;
        unknown::at_least(mem, root, f64::from(least));
    }
    let (own, new) = mem.make::<Measure>(0);
    (new.of, new.sought, new.root) = (Value::HOLE, Value::HOLE, root);
    mem.edit(r).measure = own;
    length
}

/// Settles the length of a text that the path has settled.
pub fn settles(mem: &mut Mem, r: Ref<Unknown>, length: u32) {
    let own = mem.get(r).measure.some().map(|own| mem.get(own));
    if let Some(own) = own.filter(|own| own.of == Value::HOLE) {
        mem.edit(own.root).settled = Value::number(length.into());
    }
}

/// Says of `v`, which is `a + by`, that it measures what `a` does.
pub fn added(mem: &mut Mem, v: Value, a: Value, by: i32) {
    let (Some(r), Some(from)) = (as_unknown(v), measured(mem, a)) else {
        return;
    };
    let Some(plus) = from.plus.checked_add(by) else {
        return;
    };
    unknown::always(mem, v, Sort::Number);
    let (measure, new) = mem.make::<Measure>(0);
    (new.plus, new.of, new.root) = (plus, from.of, from.root);
    new.sought = from.sought.unwrap_or(Value::HOLE);
    mem.edit(r).measure = measure;
}

/// The number, where the path has settled the root.
pub fn settled(mem: &Mem, r: Ref<Unknown>) -> Option<Value> {
    let measure = mem.get(mem.get(r).measure.some()?);
    let root = measure.root.some().filter(|_| measure.of != Value::HOLE)?;
    let root = unknown::settled_number(mem, root)?;
    Some(Value::number(root + f64::from(measure.plus)))
}

/// The question about the root, and whether its answer is the other one; or `None` where the question is no comparison of
/// such a number with a known one, nor of two such numbers of one text.
pub fn behind(store: &Store, mem: &Mem, question: Question) -> Option<(Question, bool)> {
    let (compare, a, b) = match question {
        Question::Truth(v) => (Compare::StrictNotEqual, v, Value::int(0)),
        Question::Compare(compare, a, b) => (compare, a, b),
        Question::Nullish(_) | Question::Match(..) | Question::Json(_) | Question::Is(..) => {
            return None;
        }
    };
    let (compare, of, k) = match (known(mem, a), known(mem, b)) {
        (None, Some(k)) => (compare, measured(mem, a)?, k),
        (Some(k), None) => (unknown::turned(compare), measured(mem, b)?, k),
        (None, None) => {
            let places = [measured(mem, a)?, measured(mem, b)?];
            return between(store, mem, compare, places);
        }
        (Some(_), Some(_)) => return None,
    };
    let k = k.as_number().filter(|k| !k.is_nan())? - f64::from(of.plus);
    let root = Value::handle::<{ tag::UNKNOWN }, _>(of.root);
    let least = |k: f64| Question::Compare(Compare::GreaterEqual, root, Value::number(k));
    let (low, high) = unknown::ends(mem, of.root);
    let equal = if k < low || k > high || k.fract() != 0.0 {
        // More than any place is.
        (least(f64::INFINITY), false)
    } else if k == low {
        (least(k + 1.0), true)
    } else if k == high {
        (least(k), false)
    } else {
        let k = Value::number(k);
        (Question::Compare(Compare::StrictEqual, root, k), false)
    };
    Some(match compare {
        Compare::Less => (least(k.ceil()), true),
        Compare::GreaterEqual => (least(k.ceil()), false),
        Compare::LessEqual => (least(k.floor() + 1.0), true),
        Compare::Greater => (least(k.floor() + 1.0), false),
        Compare::Equal | Compare::StrictEqual => equal,
        Compare::NotEqual | Compare::StrictNotEqual => (equal.0, !equal.1),
    })
}

/// The question about a text that compares two numbers of it, and whether its answer is the other one; or `None` where they are no
/// numbers of one text, or the same one with something added.
fn between(
    store: &Store,
    mem: &Mem,
    compare: Compare,
    [a, b]: [Measured; 2],
) -> Option<(Question, bool)> {
    if !is_same(store, mem, a.of, b.of) || a.sought.is_none() && b.sought.is_none() {
        return None;
    }
    // Each unit is spelled by its number, so that none is an operator.
    let spelled = |of: &Measured| {
        let units = text::units(store, mem, of.sought?);
        Some(units.iter().map(|unit| format!("\\u{unit:04x}")).collect())
    };
    let sides: [Option<String>; 2] = [spelled(&a), spelled(&b)];
    let [first, second] = [0, 1].map(|at| sides[at].as_deref());
    let more = i64::from(a.plus) - i64::from(b.plus);
    let less = |is_turned| match is_turned {
        false => is_less(first, second, more),
        true => is_less(second, first, -more),
    };
    let (source, negated) = match compare {
        Compare::Less => less(false),
        Compare::GreaterEqual => not(less(false)),
        Compare::Greater => less(true),
        Compare::LessEqual => not(less(true)),
        Compare::Equal | Compare::StrictEqual => (is_equal(first, second, more), false),
        Compare::NotEqual | Compare::StrictNotEqual => (is_equal(first, second, more), true),
    };
    let pattern = pattern::ready(store, &source, "");
    Some((Question::Match(pattern, a.of, 0), negated))
}

fn not((source, negated): (String, bool)) -> (String, bool) {
    (source, !negated)
}

/// A pattern of the texts in which the first place of `a` and `more` is less than that of `b`, or its length where that is `None`, or
/// of all others if so. A text that stands nowhere has the place -1.
fn is_less(a: Option<&str>, b: Option<&str>, more: i64) -> (String, bool) {
    match (a, b) {
        (Some(a), Some(b)) if more >= 0 => (goes_before(a, b, more), false),
        // The numbers are whole: a + more < b where b - more - 1 < a is not.
        (Some(a), Some(b)) => (goes_before(b, a, -more - 1), true),
        (Some(a), None) => (longer(a, more), false),
        (None, Some(b)) => (longer(b, -more - 1), true),
        (None, None) => unreachable!("one of them is a place"),
    }
}

/// A pattern of the texts in which the first place of `a` and `more`, which is not less than 0, is less than that of `b`.
fn goes_before(a: &str, b: &str, more: i64) -> String {
    format!(
        "^(?:(?:(?!{a}|{b})[^])*(?={a})(?:(?!{b})[^]){{{}}}|(?![^]*{a})(?:(?!{b})[^]){{{more}}})[^]*{b}",
        more + 1
    )
}

/// A pattern of the texts in which the first place of `a` and `more` is less than the length.
fn longer(a: &str, more: i64) -> String {
    let [behind, all] = [more + 1, more].map(|units| units.max(0));
    format!("^(?:(?:(?!{a})[^])*(?={a})[^]{{{behind}}}|(?![^]*{a})[^]{{{all}}})")
}

/// A pattern of the texts in which the first place of `a` and `more` is that of `b`, or the length for the one that is `None`.
fn is_equal(a: Option<&str>, b: Option<&str>, more: i64) -> String {
    let (a, b, more) = match (a, b) {
        (Some(a), Some(b)) if more >= 0 => (a, b, more),
        (Some(a), Some(b)) => (b, a, -more),
        (Some(place), None) | (None, Some(place)) => {
            let more = if b.is_none() { more } else { -more };
            let units = |units: i64| match units {
                0.. => format!("[^]{{{units}}}$"),
                // No text has less than none.
                _ => "[]".to_string(),
            };
            let (behind, all) = (units(more), units(more - 1));
            return format!("^(?:(?:(?!{place})[^])*(?={place}){behind}|(?![^]*{place}){all})");
        }
        (None, None) => unreachable!("one of them is a place"),
    };
    let absent = match more {
        0 => format!("(?![^]*{b})"),
        _ => format!("(?:(?!{b})[^]){{{}}}{b}", more - 1),
    };
    format!("^(?:(?:(?!{a}|{b})[^])*(?={a})(?:(?!{b})[^]){{{more}}}{b}|(?![^]*{a}){absent})")
}

/// What a native function that cuts a text makes of a number that is less than 0.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Negative {
    /// ECMAScript §22.1.3.23 String.prototype.slice: it counts from the end.
    FromEnd,
    /// ECMAScript §22.1.3.25 String.prototype.substring: it is 0.
    Zero,
}

/// Whether the texts are one, whatever their sources hold: the same value, or made the same way, as where a page reads its
/// address once for the place and once for the cut.
fn is_same(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    if a == b {
        return true;
    }
    let steps = |v| {
        let text = example(mem, v).filter(|v| text::is_text(*v))?;
        let every = unknown::holds(mem, v) == Holds::ForEvery;
        every.then(|| origin::steps(store, mem, text))
    };
    let (Some(a), Some(b)) = (steps(a), steps(b)) else {
        return false;
    };
    let same = |(a, b): (&Step, &Step)| match (a, b) {
        (Step::Known(a), Step::Known(b)) => a == b,
        (Step::Of(a), Step::Of(b)) => a == b,
        (Step::Join, Step::Join) => true,
        (Step::Cut(a), Step::Cut(b)) => a == b,
        (Step::Decode { plus: a }, Step::Decode { plus: b }) => a == b,
        (Step::Case { upper: a }, Step::Case { upper: b }) => a == b,
        _ => false,
    };
    a.len() == b.len() && a.iter().zip(&b).all(same)
}

/// What has to be asked before the text `of` is cut at the place `v`: whether the text sought stands in it, or whether the
/// length is as much as was taken from it. Without that nobody knows on which side of the start the place is.
pub fn before_cut(store: &Store, mem: &Mem, of: Value, v: Value) -> Option<Question> {
    let place = measured(mem, v).filter(|_| known(mem, v).is_none())?;
    if !is_same(store, mem, place.of, of) {
        return None;
    }
    let least = match place.sought {
        Some(_) => 0,
        None => -place.plus,
    };
    let root = Value::handle::<{ tag::UNKNOWN }, _>(place.root);
    let question = Question::Compare(Compare::GreaterEqual, root, Value::int(least));
    unknown::fixed(store, mem, question)
        .is_none()
        .then_some(question)
}

/// What has to be asked before `substring` cuts between two places, behind another unit each: which of the units comes first.
/// The answer is yes where that is the one of `to`.
pub fn before_order(store: &Store, mem: &Mem, of: Value, places: [Value; 2]) -> Option<Question> {
    let [from, to] = places.map(|v| place(store, mem, of, v, Negative::Zero));
    let question = order(store, of, from?, to?)?;
    unknown::fixed(store, mem, question)
        .is_none()
        .then_some(question)
}

fn order(store: &Store, of: Value, from: Place, to: Place) -> Option<Question> {
    // With one unit more at most, what is behind the first is still not behind the second.
    let (Place::Behind { unit: a, by: 0 | 1 }, Place::Behind { unit: b, by: 0 | 1 }) = (from, to)
    else {
        return None;
    };
    if a == b {
        return None;
    }
    let first = format!("^[^\\u{a:04x}\\u{b:04x}]*\\u{b:04x}");
    Some(Question::Match(pattern::ready(store, &first, ""), of, 0))
}

/// A place as an argument gives it.
#[derive(Clone, Copy)]
enum Place {
    Counted(Bound),
    /// So many units behind where the first `unit` begins.
    Behind {
        unit: u16,
        by: u32,
    },
    /// So many units behind where the first of these texts begins, and no more than it has; `at` in the text at hand.
    BehindText {
        sought: Value,
        by: u32,
        at: u32,
    },
    /// Of the text at hand alone.
    AtHand(u32),
}

impl Place {
    /// How many units of a text stand before it.
    fn before(self, units: &[u16]) -> u32 {
        let length = units.len() as u32;
        let first = |unit| units.iter().position(|other| *other == unit);
        match self {
            Place::Counted(Bound::Start(at)) | Place::AtHand(at) | Place::BehindText { at, .. } => {
                at.min(length)
            }
            Place::Counted(Bound::End(left)) => length.saturating_sub(left),
            Place::Behind { unit, by } => {
                first(unit).map_or(length, |at| (at as u32 + by).min(length))
            }
        }
    }
}

fn place(store: &Store, mem: &Mem, of: Value, v: Value, negative: Negative) -> Option<Place> {
    let bound = |v: Value| {
        let v = operate::number(store, mem, v).unwrap_or(f64::NAN);
        // A text has fewer units than an `u32` counts.
        let v = if v.is_nan() { 0.0 } else { v.trunc() };
        match negative {
            _ if v >= f64::from(u32::MAX) => Bound::End(0),
            _ if v >= 0.0 => Bound::Start(v as u32),
            Negative::FromEnd => Bound::End(-v as u32),
            Negative::Zero => Bound::Start(0),
        }
    };
    if let Some(v) = known(mem, v) {
        return Some(Place::Counted(bound(v)));
    }
    if let Some(place) = measured(mem, v).filter(|place| is_same(store, mem, place.of, of)) {
        let least = unknown::ends(mem, place.root).0;
        let plus = place.plus.unsigned_abs();
        match place.sought {
            None if place.plus >= 0 => return Some(Place::Counted(Bound::End(0))),
            None if least >= plus.into() || negative == Negative::Zero => {
                return Some(Place::Counted(Bound::End(plus)));
            }
            Some(sought)
                if least >= 0.0 && place.plus >= 0 && text::len(store, mem, sought) == 1 =>
            {
                let mut unit = [0];
                text::read(store, mem, sought, 0, &mut unit);
                return Some(Place::Behind {
                    unit: unit[0],
                    by: plus,
                });
            }
            Some(sought)
                if least >= 0.0
                    && place.plus >= 0
                    && known(mem, sought).is_some()
                    && plus <= text::len(store, mem, sought) =>
            {
                // A path that was given an answer may have a text at hand without it.
                let at = example(mem, v)?.as_number()? as u32;
                return Some(Place::BehindText {
                    sought,
                    by: plus,
                    at: at.min(text::len(store, mem, example(mem, of)?)),
                });
            }
            _ => {}
        }
    }
    let length = text::len(store, mem, example(mem, of)?);
    let (start, count) = Places::between(Bound::Start(0), bound(example(mem, v)?)).of(length);
    Some(Place::AtHand(start + count))
}

/// What the page wrote itself in front of all that comes from outside, or behind it, if both places lie there.
fn written(
    store: &Store,
    mem: &mut Mem,
    (of, text, units): (Value, Value, &[u16]),
    places: [Place; 2],
) -> Option<Value> {
    if unknown::holds(mem, of) != Holds::ForEvery || known(mem, of).is_some() {
        return None;
    }
    let edges = origin::edges(store, mem, text);
    let [before, behind] = [&edges.begins, &edges.ends].map(|units| units.len() as u32);
    let is_written = |place: &Place| match (places[0], *place) {
        (Place::Counted(Bound::Start(_)), Place::Counted(Bound::Start(at))) => at <= before,
        (Place::Counted(Bound::End(_)), Place::Counted(Bound::End(left))) => left <= behind,
        _ => false,
    };
    if !places.iter().all(is_written) {
        return None;
    }
    let [from, to] = places.map(|place| place.before(units) as usize);
    Some(text::of_units(mem, units.get(from..to).unwrap_or(&[])))
}

/// The first `by` units of the text and the others, as a pattern has them.
fn halves(store: &Store, mem: &Mem, text: Value, by: u32) -> [String; 2] {
    let units: Vec<u16> = text::whole(store, mem, text).units().collect();
    let (first, last) = units.split_at(by as usize);
    [first, last].map(|units| pattern::literal(&Text::from_units(units)))
}

/// What the one group of a pattern of the engine's own holds.
fn group(store: &Store, source: &str, from: u32, count: u32) -> Cutting {
    Cutting::Group(Grouped {
        pattern: pattern::ready(store, source, ""),
        group: 1,
        at: 0,
        from,
        count,
    })
}

/// The units of the text `of` from one place to another, where one of the three is an unknown. `before_cut` was asked of both
/// places.
///
/// Residual: where a place is behind a unit, that is looked for in one go. The diff that gives the solver's own work a machine
/// looks at the quantum; until then a cut of a text of megabytes takes one step.
pub fn cut(
    store: &Store,
    mem: &mut Mem,
    of: Value,
    places: [Value; 2],
    negative: Negative,
) -> Value {
    let at = |mem: &Mem, v| place(store, mem, of, v, negative);
    let places_of = |mem: &Mem| Some((example(mem, of)?, at(mem, places[0])?, at(mem, places[1])?));
    let Some((text, mut from, mut to)) = places_of(mem) else {
        let of = [of, places[0], places[1]];
        return unknown::without_example(store, mem, &of, Sort::Text);
    };
    let units: Vec<u16> = text::whole(store, mem, text).units().collect();
    if let Some(v) = written(store, mem, (of, text, &units), [from, to]) {
        return v;
    }
    let at_hand = |place: Place| Place::AtHand(place.before(&units));
    let start = |place: Place| matches!(place, Place::Counted(Bound::Start(0)));
    let end = |place: Place| matches!(place, Place::Counted(Bound::End(0)));
    if negative == Negative::Zero && !start(from) && !end(to) {
        // §22.1.3.25 step 8 and 9: from the lesser to the greater, whichever that is.
        let turned = match (from, to) {
            (Place::Counted(Bound::Start(a)), Place::Counted(Bound::Start(b))) => Some(a > b),
            (Place::Behind { unit: a, by: first }, Place::Behind { unit: b, by: last })
                if a == b =>
            {
                Some(first > last)
            }
            _ if start(to) || end(from) => Some(true),
            _ => order(store, of, from, to).and_then(|asks| unknown::fixed(store, mem, asks)),
        };
        if turned.unwrap_or(from.before(&units) > to.before(&units)) {
            (from, to) = (to, from);
        }
        if turned.is_none() {
            // Another text may have them the other way round.
            (from, to) = (at_hand(from), at_hand(to));
        }
    }
    // Both behind one place of the text: counted from there.
    let behind = match (from, to) {
        (Place::Behind { unit: a, by: first }, Place::Behind { unit: b, by: last })
            if a == b && first <= last =>
        {
            Some((a, first, last))
        }
        _ => None,
    };
    if let (Place::Behind { by: 2.., .. }, None) = (to, behind) {
        to = at_hand(to);
    }
    if matches!(from, Place::Counted(Bound::End(1..))) && !matches!(to, Place::Counted(_)) {
        // Counted from an end that is cut off.
        from = at_hand(from);
    }
    // Behind a text it is a group that says where the page's text is cut, and one alone.
    if matches!(to, Place::BehindText { .. })
        && !matches!(from, Place::Counted(Bound::Start(_)) | Place::AtHand(_))
    {
        to = at_hand(to);
    }
    if matches!(from, Place::BehindText { .. }) && !matches!(to, Place::Counted(Bound::End(_))) {
        from = at_hand(from);
    }
    let every = ![from, to]
        .iter()
        .any(|place| matches!(place, Place::AtHand(_)));
    let whole = Bound::End(0);
    // The end first: that moves no place counted from the start.
    let mut cuts = Vec::new();
    match (from, to) {
        _ if let Some((unit, first, last)) = behind => {
            cuts.push(Cutting::Split(Split {
                unit,
                from: 1,
                to: ALL,
            }));
            let [first, last] = [first, last].map(Bound::Start);
            cuts.push(Cutting::Places(Places::between(first, last)));
        }
        (Place::Counted(from), Place::Counted(to)) => {
            cuts.push(Cutting::Places(Places::between(from, to)));
        }
        _ => {
            cuts.push(match to {
                Place::Counted(to) => Cutting::Places(Places::between(Bound::Start(0), to)),
                Place::AtHand(to) => {
                    Cutting::Places(Places::between(Bound::Start(0), Bound::Start(to)))
                }
                Place::Behind { unit, by } => Cutting::Split(Split {
                    unit,
                    from: 0,
                    to: by + 1,
                }),
                Place::BehindText { sought, by, at } => {
                    let [first, last] = halves(store, mem, sought, by);
                    group(store, &format!("^([^]*?{first}){last}"), 0, at)
                }
            });
            match from {
                Place::Counted(from) => cuts.push(Cutting::Places(Places::between(from, whole))),
                Place::AtHand(from) => {
                    cuts.push(Cutting::Places(Places::between(Bound::Start(from), whole)));
                }
                Place::BehindText { sought, by, at } => {
                    let [first, last] = halves(store, mem, sought, by);
                    let end = to.before(&units);
                    let source = format!("^[^]*?{first}({last}[^]*)$");
                    let from = at.min(end);
                    cuts.push(group(store, &source, from, end - from));
                }
                Place::Behind { unit, by } => {
                    let from = by.min(1) + 1;
                    cuts.push(Cutting::Split(Split {
                        unit,
                        from,
                        to: ALL,
                    }));
                    if by > 1 {
                        cuts.push(Cutting::Places(Places::between(
                            Bound::Start(by - 1),
                            whole,
                        )));
                    }
                }
            }
        }
    }
    // One that leaves the text as it is says nothing, and would stand between two that are one.
    let all = Cutting::Places(Places::between(Bound::Start(0), whole));
    if cuts.iter().any(|cutting| *cutting != all) {
        cuts.retain(|cutting| *cutting != all);
    }
    let example = cuts
        .into_iter()
        .fold(text, |v, cutting| text::cut_as(store, mem, v, cutting));
    if [of, places[0], places[1]]
        .iter()
        .all(|v| known(mem, *v).is_some())
    {
        return example;
    }
    let v = unknown::derived(mem, &[of, places[0], places[1]], example);
    unknown::made(store, mem, v, Made::Cut(of, every));
    v
}

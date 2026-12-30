//! Which unit of a source each unit of a text came from, on a path as it stands.

use crate::fact::{self, Named};
use crate::record::Kept;
use renderer_base::{Text, decode};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::text::in_case;
use renderer_js::object::tag;
use renderer_js::origin::Cutting;
use renderer_js::store::{Name, Store};
use renderer_js::text::{self, Made, Reading};
use renderer_js::unknown::{self, Unknown};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// Units of what a source held.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Stretch {
    pub source: Name,
    pub units: Range<u32>,
    pub kept: Kept,
}

/// Where a unit came from.
#[derive(Clone, PartialEq, Debug)]
enum Origin {
    Page,
    One(Stretch),
    /// It was made of all these, and which of them say it is not known.
    Many(Rc<[Stretch]>),
    /// The same, and no text of it is known.
    Unread(Rc<[Stretch]>),
}

/// A unit of a text and where it came from. One without a unit says where some would be that another text of its source has.
#[derive(Clone, PartialEq, Debug)]
struct Unit {
    is: Option<u16>,
    from: Origin,
}

/// Part of a text whose units came from the same place, one behind the other.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Part {
    /// `None` where the path has no units for it.
    pub text: Option<Text>,
    /// Empty for the page's own.
    pub from: Vec<Stretch>,
}

/// The texts that were put together so far, the last on top.
#[derive(Default)]
struct Texts(Vec<Vec<Unit>>);

impl Texts {
    fn page(&mut self, units: impl Iterator<Item = u16>) {
        let from = Origin::Page;
        let units = units.map(|unit| Unit {
            is: Some(unit),
            from: from.clone(),
        });
        self.0.push(units.collect());
    }

    /// The whole text of a source.
    fn source(&mut self, source: Name, held: &Text) {
        let stretch = |units| {
            Origin::One(Stretch {
                source,
                units,
                kept: Kept::Same,
            })
        };
        let units = held.units().zip(0..).map(|(unit, at)| Unit {
            is: Some(unit),
            from: stretch(at..at + 1),
        });
        let mut units: Vec<Unit> = units.collect();
        if units.is_empty() {
            let from = stretch(0..0);
            units.push(Unit { is: None, from });
        }
        self.0.push(units);
    }

    /// Units that were made of all these, or that nobody knows.
    fn made(&mut self, units: &Text, of: Vec<Stretch>, is_known: bool) {
        let from = match is_known {
            _ if of.is_empty() => Origin::Page,
            true => Origin::Many(of.into()),
            false => Origin::Unread(of.into()),
        };
        let mut all: Vec<Option<u16>> = units.units().map(Some).collect();
        if all.is_empty() {
            all.push(None);
        }
        let unit = |is| Unit {
            is,
            from: from.clone(),
        };
        self.0.push(all.into_iter().map(unit).collect());
    }

    fn last(&mut self) -> Vec<Unit> {
        self.0.pop().expect("a step has the texts it is about")
    }

    fn join(&mut self) {
        let mut right = self.last();
        let left = self.0.last_mut().expect("a join is of two texts");
        left.append(&mut right);
    }

    /// `places`: the first unit inside, and how many are.
    fn cut(&mut self, places: impl Fn(&[u16]) -> (u32, u32)) {
        let of = self.last();
        let units: Vec<u16> = of.iter().filter_map(|unit| unit.is).collect();
        let (from, length) = places(&units);
        let (mut at, mut inside) = (0, Vec::new());
        for unit in &of {
            let is_in = match unit.is {
                Some(_) => (from..from + length).contains(&at),
                None => (from..=from + length).contains(&at),
            };
            if is_in {
                inside.push(unit.clone());
            }
            at += u32::from(unit.is.is_some());
        }
        if inside.is_empty() {
            // The place where it was cut out is behind the unit before, or before the first.
            let beside = match from.checked_sub(1) {
                Some(before) => of
                    .iter()
                    .filter(|unit| unit.is.is_some())
                    .nth(before as usize),
                None => of.first(),
            };
            if let Some(Unit {
                from: Origin::One(of),
                ..
            }) = beside
            {
                let at = if from == 0 {
                    of.units.start
                } else {
                    of.units.end
                };
                let units = at..at;
                let from = Origin::One(Stretch {
                    units,
                    ..of.clone()
                });
                inside.push(Unit { is: None, from });
            } else if let Some(Unit { from, .. }) = beside.filter(|unit| unit.from != Origin::Page)
            {
                let from = from.clone();
                inside.push(Unit { is: None, from });
            }
        }
        self.0.push(inside);
    }

    fn case(&mut self, upper: bool) {
        let mut of = self.last();
        let units: Vec<u16> = of.iter().filter_map(|unit| unit.is).collect();
        let cased = in_case(&units, upper);
        if cased.len() != units.len() {
            let of = joined(of.iter().flat_map(|unit| stretches(&unit.from)));
            return self.made(&Text::from_units(&cased), of, true);
        }
        let known = of.iter_mut().filter(|unit| unit.is.is_some());
        for (unit, is) in known.zip(cased) {
            if unit.is.replace(is) != Some(is)
                && let Origin::One(stretch) = &mut unit.from
            {
                stretch.kept = stretch.kept.max(Kept::Decoded);
            }
        }
        self.0.push(of);
    }

    fn decode(&mut self, plus: bool) {
        let of = self.last();
        let known: Vec<&Unit> = of.iter().filter(|unit| unit.is.is_some()).collect();
        let units = known.iter().filter_map(|unit| unit.is);
        // A path that was told that its text spells one goes on without one.
        let Some(decoded) = decode::places(units, plus) else {
            let of = of.iter().flat_map(|unit| stretches(&unit.from));
            let of = joined(of);
            return self.made(&Text::from(""), of, true);
        };
        if decoded.is_empty() {
            self.0.push(of);
            return;
        }
        // The places where another text has units stay between those that stand beside them.
        let mut at = 0;
        let empty = of.iter().filter_map(|unit| {
            at += u32::from(unit.is.is_some());
            unit.is.is_none().then(|| (at, unit.clone()))
        });
        let mut empty = empty.collect::<Vec<_>>().into_iter().peekable();
        let mut spelled = Vec::new();
        for (unit, from) in decoded {
            while let Some((_, unit)) = empty.next_if(|(at, _)| *at <= from.start) {
                spelled.push(unit);
            }
            let spells = &known[from.start as usize..from.end as usize];
            if let [one] = spells
                && one.is == Some(unit)
            {
                spelled.push((*one).clone());
                continue;
            }
            let mut of = joined(spells.iter().flat_map(|unit| stretches(&unit.from)));
            for stretch in &mut of {
                stretch.kept = stretch.kept.max(Kept::Decoded);
            }
            let from = match of.len() {
                0 => Origin::Page,
                1 => Origin::One(of.remove(0)),
                _ => Origin::Many(of.into()),
            };
            spelled.push(Unit {
                is: Some(unit),
                from,
            });
        }
        spelled.extend(empty.map(|(_, unit)| unit));
        self.0.push(spelled);
    }

    /// The parts of the one text that is left.
    fn parts(mut self) -> Vec<Part> {
        let units = self.last();
        assert!(self.0.is_empty(), "the steps make one text");
        let mut parts: Vec<(Vec<u16>, Origin)> = Vec::new();
        for unit in units {
            if let Some((text, from)) = parts.last_mut()
                && let Some(both) = behind(from, &unit.from)
            {
                text.extend(unit.is);
                *from = both;
                continue;
            }
            parts.push((unit.is.into_iter().collect(), unit.from));
        }
        let part = |(units, from): (Vec<u16>, Origin)| Part {
            text: match from {
                Origin::Unread(_) => None,
                _ => Some(Text::from_units(&units)),
            },
            from: stretches(&from).cloned().collect(),
        };
        parts.into_iter().map(part).collect()
    }
}

fn stretches(from: &Origin) -> impl Iterator<Item = &Stretch> {
    match from {
        Origin::Page => [].iter(),
        Origin::One(one) => std::slice::from_ref(one).iter(),
        Origin::Many(all) | Origin::Unread(all) => all.iter(),
    }
}

/// The two as one, where the second goes on where the first ends.
fn behind(first: &Origin, second: &Origin) -> Option<Origin> {
    match (first, second) {
        (Origin::Page, Origin::Page) => Some(Origin::Page),
        (Origin::Many(a), Origin::Many(b)) | (Origin::Unread(a), Origin::Unread(b)) if a == b => {
            Some(first.clone())
        }
        (Origin::One(a), Origin::One(b))
            // The units that one escape spells name the same units.
            if a.source == b.source && (a.units.end == b.units.start || a == b) =>
        {
            Some(Origin::One(Stretch {
                source: a.source,
                units: a.units.start..b.units.end,
                kept: a.kept.max(b.kept),
            }))
        }
        _ => None,
    }
}

/// Each of them once, and those that go on where another ends with it.
fn joined<'a>(of: impl Iterator<Item = &'a Stretch>) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = Vec::new();
    for one in of {
        if all.contains(one) {
            continue;
        }
        if let Some(last) = all.last_mut()
            && last.source == one.source
            && last.units.end == one.units.start
        {
            last.units.end = one.units.end;
            last.kept = last.kept.max(one.kept);
            continue;
        }
        all.push(one.clone());
    }
    all
}

/// The parts of a text of the page, whose sources hold what `held` says. The values in JSON among those go into `named`.
///
/// Residual: every unit is looked at in one step. The diff that gives the solver's own work a machine does it at the quantum;
/// until then a request with a body of megabytes that an unknown had a part in holds the driver up.
pub(crate) fn parts(
    store: &Store,
    mem: &Mem,
    v: Value,
    held: &impl Fn(Name) -> Option<Text>,
    named: &mut Named,
) -> Vec<Part> {
    enum Next {
        Text(Value),
        Join,
        Cut(Cutting),
        Decode(Reading),
        /// The units of this text were made of an unknown, which was made of the last texts, so many, and of these.
        Made(Value, Ref<Unknown>, usize, Vec<Stretch>),
    }
    let mut texts = Texts::default();
    // What each unknown was made of, so that one that has a part in many is looked at once.
    let mut made: HashMap<Ref<Unknown>, Vec<Stretch>> = HashMap::new();
    let mut next = vec![Next::Text(v)];
    while let Some(at) = next.pop() {
        let v = match at {
            Next::Text(v) => v,
            Next::Join => {
                texts.join();
                continue;
            }
            Next::Cut(cutting) => {
                texts.cut(|of| cutting.of(of));
                continue;
            }
            Next::Decode(reading) => {
                match reading {
                    Reading::Escapes { plus } => texts.decode(plus),
                    Reading::Case { upper } => texts.case(upper),
                }
                continue;
            }
            Next::Made(v, unknown, count, mut of) => {
                for text in texts.0.split_off(texts.0.len() - count) {
                    of.extend(text.iter().flat_map(|unit| stretches(&unit.from)).cloned());
                }
                for one in &mut of {
                    one.kept = Kept::Made;
                }
                let of = joined(of.iter());
                texts.made(
                    &text::whole(store, mem, v),
                    of.clone(),
                    is_known(mem, unknown),
                );
                made.insert(unknown, of);
                continue;
            }
        };
        let (unknown, is_whole) = match text::pieces(store, mem, v) {
            Made::Known => {
                texts.page(text::whole(store, mem, v).units());
                continue;
            }
            Made::Join(left, right) => {
                next.extend([Next::Join, Next::Text(right), Next::Text(left)]);
                continue;
            }
            Made::Decoded(from, reading) => {
                next.extend([Next::Decode(reading), Next::Text(from)]);
                continue;
            }
            Made::Cut(of, cutting) => {
                next.extend([Next::Cut(cutting), Next::Text(of)]);
                continue;
            }
            Made::Of(unknown) => (unknown, true),
            Made::Other(unknown) => (unknown, false),
        };
        if let Some(of) = made.get(&unknown) {
            let is_known = is_known(mem, unknown);
            texts.made(&text::whole(store, mem, v), of.clone(), is_known);
            continue;
        }
        if let Some(spot) = mem.get(unknown).spot.some().filter(|_| is_whole) {
            named.name(store, mem, spot);
            texts.source(named.of[&spot].name, &text::whole(store, mem, v));
            continue;
        }
        let (of, from) = above(store, mem, unknown, is_whole, held, named);
        match &from[..] {
            [whole] if is_whole && mem.get(unknown).source() == Some(whole.source) => {
                let held = held(whole.source).expect("it was read");
                texts.source(whole.source, &held);
            }
            _ => {
                next.push(Next::Made(v, unknown, of.len(), from));
                next.extend(of.into_iter().map(Next::Text));
            }
        }
    }
    texts.parts()
}

/// Whether the text of an unknown is one that it may have: not where it was made of one that has no example.
fn is_known(mem: &Mem, unknown: Ref<Unknown>) -> bool {
    let of = mem
        .get(unknown)
        .made_of()
        .map(Value::handle::<{ tag::UNKNOWN }, _>);
    of.into_iter().all(|of| unknown::example(mem, of).is_some())
}

/// What an unknown was made of: texts that say it of their units, and sources. `is_whole`: its own text says nothing else than that
/// it is its own.
fn above(
    store: &Store,
    mem: &Mem,
    unknown: Ref<Unknown>,
    is_whole: bool,
    held: &impl Fn(Name) -> Option<Text>,
    named: &mut Named,
) -> (Vec<Value>, Vec<Stretch>) {
    let (mut left, mut seen) = (vec![unknown], HashSet::new());
    let (mut texts, mut sources) = (Vec::new(), Vec::new());
    while let Some(at) = left.pop() {
        if !seen.insert(at) {
            continue;
        }
        let of = mem.get(at);
        if let Some(source) = of.source() {
            // One that holds no text has no units to name.
            if let Some(held) = held(source) {
                let units = 0..held.units().count() as u32;
                let kept = Kept::Made;
                sources.push(Stretch {
                    source,
                    units,
                    kept,
                });
            }
            continue;
        }
        if let Some(spot) = of.spot.some() {
            named.name(store, mem, spot);
            sources.push(Stretch {
                source: named.of[&spot].name,
                units: 0..0,
                kept: Kept::Made,
            });
            continue;
        }
        match of
            .computed()
            .filter(|v| text::is_text(*v) && text::has_parts(store, mem, *v))
        {
            Some(text) if at != unknown || !is_whole => texts.push(text),
            _ => left.extend(of.made_of()),
        }
    }
    (texts, sources)
}

/// The parts of the text that a fact is about.
pub(crate) fn of_steps(steps: &[fact::Step], held: &impl Fn(Name) -> Option<Text>) -> Vec<Part> {
    let mut texts = Texts::default();
    for step in steps {
        match step {
            fact::Step::Known(text) | fact::Step::Made(text) => texts.page(text.units()),
            fact::Step::Of(source) => {
                texts.source(*source, &held(*source).expect("it was read"));
            }
            fact::Step::Join => texts.join(),
            fact::Step::Cut(cutting) => texts.cut(|of| cutting.of(of)),
            fact::Step::Group(group) => texts.cut(|of| group.place(of).unwrap_or_default()),
            fact::Step::Decode { plus } => texts.decode(*plus),
            fact::Step::Case { upper } => texts.case(*upper),
        }
    }
    texts.parts()
}

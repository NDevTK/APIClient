//! Web Animations §5.3 Keyframe effects: the keyframes as they are kept, and what lies between two of them.

use super::{cell, effect, item, items, row, word};
use renderer_base::Text;
use renderer_css::block::Of;
use renderer_css::cascade::{Flow, logical};
use renderer_css::easing::Curve;
use renderer_css::effects::{Composite, Layer};
use renderer_css::keyframes::Frame;
use renderer_css::motion;
use renderer_css::properties::{LONGHANDS, Property};
use renderer_heap::{Era, Mem, Value};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// The cells of a keyframe's row: its offset, or null, the computed one, the texts of its easing and of its composite operation, and a row
/// of its properties.
pub(super) mod frame {
    pub const OFFSET: u32 = 0;
    pub const COMPUTED: u32 = 1;
    pub const EASING: u32 = 2;
    pub const COMPOSITE: u32 = 3;
    pub const VALUES: u32 = 4;
}

/// How many cells a property has there: the name that a script has it by, that of CSS, and the text of its value.
pub(super) const EACH: usize = 3;

/// Why a text is no easing function.
pub(super) fn no_easing(text: &Text) -> String {
    match text.is_empty() {
        true => "Easing may not be the empty string".to_owned(),
        false => format!("'{text}' is not a valid value for easing"),
    }
}

/// The curve of an easing function whose text the CSSOM wrote.
pub(super) fn curve(store: &Store, mem: &Mem, text: Value) -> Curve {
    let text = text::whole(store, mem, text);
    if text.to_string() == "linear" {
        return Curve::Linear;
    }
    let read = motion::read_easing(store, &text);
    read.expect("it was read before it was kept").0
}

/// An easing function that is kept, as a script is told of it.
pub(super) fn short(store: &Store, mem: &mut Mem, kept: Value) -> Value {
    let text = motion::short_easing(store, &text::whole(store, mem, kept));
    text::of_units(mem, &text)
}

/// The text of an easing function as it is kept, or none where it is no such.
pub(super) fn easing(store: &Store, mem: &mut Mem, text: &Text) -> Option<Value> {
    let (_, text) = motion::read_easing(store, text)?;
    Some(text::of_units(mem, &text))
}

/// What a keyframe says of one longhand or custom property: its place, the text of the declaration, and the easing function up to the
/// next one. `of`: which keyframe it is.
pub(super) struct Point {
    pub place: f64,
    /// None where the value beneath is meant.
    pub text: Option<Text>,
    pub easing: Value,
    composite: Composite,
    of: usize,
}

pub(super) type Points = Vec<Point>;

/// The composite operation of a keyframe or an effect, or none for `auto`.
pub(super) fn composite(store: &Store, mem: &Mem, name: Value) -> Option<Composite> {
    match word(store, mem, name).as_str() {
        "replace" => Some(Composite::Replace),
        "add" => Some(Composite::Add),
        "accumulate" => Some(Composite::Accumulate),
        _ => None,
    }
}

type Said = Rc<[(Of, Points)]>;

thread_local! {
    /// That of the effects of an era, by their keyframes, whose rows are never written again, and their composite operation.
    static SAID: RefCell<(Era, HashMap<[Value; 2], Said>)> = RefCell::default();
}

/// See `member::lets_go`.
#[cfg(debug_assertions)]
pub fn lets_go() {
    SAID.take();
}

/// What the keyframes of an effect say of each longhand and custom property.
pub(super) fn points(store: &Store, mem: &Mem, of: Value) -> Said {
    let by = [effect::KEYFRAMES, effect::COMPOSITE].map(|at| cell(mem, of, at));
    SAID.with_borrow_mut(|(era, said)| {
        if *era != mem.era() {
            *era = mem.era();
            said.clear();
        }
        let new = || read_points(store, mem, by).into();
        said.entry(by).or_insert_with(new).clone()
    })
}

fn read_points(store: &Store, mem: &Mem, [frames, composite]: [Value; 2]) -> Vec<(Of, Points)> {
    let mut longhands: BTreeMap<u16, Points> = BTreeMap::new();
    let mut customs: Vec<(Name, Points)> = Vec::new();
    let pairs = logical(Flow::default());
    let whole = self::composite(store, mem, composite).unwrap_or(Composite::Replace);
    let keyframes = items(mem, frames).into_iter();
    for (of_all, keyframe) in keyframes.enumerate() {
        let place = item(mem, keyframe, frame::COMPUTED).as_number();
        let place = place.expect("a number");
        let easing = item(mem, keyframe, frame::EASING);
        let own = self::composite(store, mem, item(mem, keyframe, frame::COMPOSITE));
        let composite = own.unwrap_or(whole);
        let mut values: Vec<(Option<Property>, String, Value)> = Vec::new();
        for value in items(mem, item(mem, keyframe, frame::VALUES)).chunks(EACH) {
            let name = word(store, mem, value[1]);
            values.push((Property::of(&name), name, value[2]));
        }
        // §5.3.4: a longhand counts and not the shorthand that has it as well.
        let count = |of: &Option<Property>| of.map_or(0, |of| of.longhands().len());
        values.sort_by_key(|(property, ..)| std::cmp::Reverse(count(property)));
        for (property, name, value) in values {
            let text = (value != Value::HOLE).then(|| {
                let value = text::whole(store, mem, value);
                Text::from(format!("{name}: {value}").as_str())
            });
            // A longhand behind the shorthand takes its place.
            let put = |points: &mut Points| {
                points.retain(|point| point.of != of_all);
                points.push(Point {
                    place,
                    text: text.clone(),
                    easing,
                    composite,
                    of: of_all,
                });
            };
            let Some(property) = property else {
                let name = store.intern(Text::from(name.as_str()));
                let at = customs.iter().position(|(own, _)| *own == name);
                let at = at.unwrap_or_else(|| {
                    customs.push((name, Vec::new()));
                    customs.len() - 1
                });
                put(&mut customs[at].1);
                continue;
            };
            for longhand in property.longhands() {
                let pair = pairs.iter().find(|(own, _)| *own == longhand);
                put(longhands
                    .entry(pair.map_or(longhand, |pair| pair.1))
                    .or_default());
            }
        }
    }
    let longhands = longhands.into_iter();
    let longhands = longhands.map(|(of, frames)| (Of::Property(Property(of)), frames));
    let customs = customs.into_iter();
    longhands
        .chain(customs.map(|(name, frames)| (Of::Custom(name), frames)))
        .collect()
}

/// §5.3.4 The effect value of a keyframe effect: what each property that it has a value for is between, so far into an iteration.
pub(super) fn layers(
    store: &Store,
    mem: &Mem,
    of: Value,
    progress: f64,
    is_transition: bool,
    to: &mut Vec<Layer>,
) {
    for (of, frames) in &*points(store, mem, of) {
        let ([from, until], share) = between(store, mem, frames, progress);
        let composite = |of: Option<&Point>| of.map_or(Composite::Replace, |of| of.composite);
        to.push(Layer {
            of: *of,
            composites: [composite(from), composite(until)],
            from: from.and_then(|of| of.text.clone()),
            to: until.and_then(|of| of.text.clone()),
            share,
            is_transition,
        });
    }
}

/// The keyframes of a rule or of a transition as those of a script are: `easing` for one that says none.
pub fn of_rule(store: &Store, mem: &mut Mem, frames: &[Frame], easing: &[u16]) -> Value {
    let mut all = Vec::new();
    for frame in frames {
        let mut values = Vec::new();
        for (name, text) in &frame.values {
            values.push(Value::name(store.name(&attribute_of(name)).0));
            values.push(Value::name(store.name(name).0));
            values.push(match text {
                Some(text) => text::of_units(mem, text),
                None => Value::HOLE,
            });
        }
        let values = row(mem, values);
        let easing = text::of_units(mem, frame.easing.as_deref().unwrap_or(easing));
        let offset = Value::number(frame.offset);
        let composite = frame.composite.as_deref().unwrap_or("auto");
        let composite = Value::name(store.name(composite).0);
        all.push(row(mem, [offset, offset, easing, composite, values]));
    }
    row(mem, all)
}

/// §6.6.2 "animation property name to IDL attribute name".
pub(super) fn attribute_of(name: &str) -> String {
    match name {
        name if name.starts_with("--") => name.to_owned(),
        "float" => "cssFloat".to_owned(),
        "offset" => "cssOffset".to_owned(),
        name => {
            let mut parts = name.split('-').filter(|part| !part.is_empty());
            let mut to = parts.next().unwrap_or_default().to_owned();
            for part in parts {
                to.push(part.as_bytes()[0].to_ascii_uppercase() as char);
                to.push_str(&part[1..]);
            }
            to
        }
    }
}

/// The declarations of each keyframe for these properties.
pub(super) fn texts(store: &Store, mem: &Mem, of: Value, names: &[&str]) -> Vec<String> {
    let keyframes = items(mem, cell(mem, of, effect::KEYFRAMES)).into_iter();
    let texts = keyframes.map(|keyframe| {
        let values = items(mem, item(mem, keyframe, frame::VALUES));
        let own = values.chunks(EACH).filter(|value| value[2] != Value::HOLE);
        let own = own.map(|value| (word(store, mem, value[1]), value[2]));
        let own = own.filter(|(name, _)| names.contains(&name.as_str()));
        let own = own.map(|(name, value)| format!("{name}: {};", text::whole(store, mem, value)));
        own.collect()
    });
    texts.collect()
}

/// The names of what an effect has values for, each longhand of its own.
pub(super) fn names(store: &Store, mem: &Mem, of: Value) -> Vec<String> {
    let (mut names, pairs) = (Vec::new(), logical(Flow::default()));
    for keyframe in items(mem, cell(mem, of, effect::KEYFRAMES)) {
        for value in items(mem, item(mem, keyframe, frame::VALUES)).chunks(EACH) {
            let name = word(store, mem, value[1]);
            let own = match Property::of(&name) {
                Some(property) => {
                    let physical = |at: u16| {
                        let pair = pairs.iter().find(|(own, _)| *own == at);
                        pair.map_or(at, |pair| pair.1)
                    };
                    let longhands = property.longhands().into_iter().map(physical);
                    let names = longhands.map(|at| LONGHANDS[usize::from(at)].name.to_owned());
                    names.collect()
                }
                None => vec![name],
            };
            names.extend(
                own.into_iter()
                    .filter(|name| !names.contains(name))
                    .collect::<Vec<_>>(),
            );
        }
    }
    names
}

/// "Interval endpoints" and the "transformed distance" between them. Where no keyframe stands at an end it is that of the value beneath.
pub(super) fn between<'a>(
    store: &Store,
    mem: &Mem,
    points: &'a [Point],
    progress: f64,
) -> ([Option<&'a Point>; 2], f64) {
    let begins = points.iter().filter(|point| point.place == 0.0).count();
    let ends = points.iter().filter(|point| point.place == 1.0).count();
    if progress < 0.0 && begins > 1 {
        return ([points.first(); 2], 0.0);
    }
    if progress >= 1.0 && ends > 1 {
        return ([points.last(); 2], 1.0);
    }
    let before = points
        .iter()
        .rposition(|point| point.place <= progress && point.place < 1.0);
    let before = before.or_else(|| (begins > 0).then(|| begins - 1));
    let from = before.map(|at| &points[at]);
    let to = points.get(before.map_or(0, |at| at + 1));
    let start = from.map_or(0.0, |point| point.place);
    let end = to.map_or(1.0, |point| point.place);
    let distance = match end == start {
        true => 0.0,
        false => (progress - start) / (end - start),
    };
    let curve = from.map_or(Curve::Linear, |point| curve(store, mem, point.easing));
    ([from, to], curve.at(distance, false))
}

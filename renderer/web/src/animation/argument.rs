//! Web Animations §6.6.3 Processing a keyframes argument: what a script gives as keyframes becomes those that are kept.

use super::keyframes::{EACH, easing, no_easing};
use super::{items, row, word};
use crate::member::web;
use renderer_base::Text;
use renderer_css::block::Of;
use renderer_css::interpolate::is_animatable;
use renderer_css::motion;
use renderer_css::properties::Property;
use renderer_heap::{Mem, Value};
use renderer_idl::{DOUBLE_OR_NULL, TEXT, TEXTS};
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::{keys, operate, text};

/// The property that a member of a keyframe is of: "IDL attribute name to animation property name".
fn property_of(name: &str) -> Option<String> {
    if name.starts_with("--") {
        return Some(name.to_owned());
    }
    let is_own = name != "all" && !name.contains('-') && !name.to_lowercase().starts_with("webkit");
    let name = match name {
        "cssOffset" => "offset",
        "float" => return None,
        "cssFloat" => "float",
        "offset" => return None,
        name => Property::of_attribute(name).filter(|_| is_own)?.name(),
    };
    let is_of_all = ["animation", "transition"].contains(&name);
    (is_animatable(name) && !is_of_all).then(|| name.to_owned())
}

/// The `Row` of what an object says as a keyframe: its offset, easing and composite operation, and names and values by turns. Each is a
/// value, or a `Row` of many where `B` is true and the object says so.
pub fn read_one(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const KEYS: usize = OWN + 3;
    const ITERATES: usize = OWN + 4;
    const GETS: i32 = 1;
    const GOT: i32 = 2;
    const ASKED: i32 = 3;
    const DONE: i32 = 4;
    const NAMED: i32 = 5;
    /// The members in the order of their names, and the places that they go to.
    const MEMBERS: [(&str, u32); 3] = [("composite", 2), ("easing", 1), ("offset", 0)];
    let stage = s.stage();
    if stage == 0 {
        let out = row(s.mem, [Value::NULL, Value::HOLE, Value::HOLE]);
        s.set(OUT, out);
        s.set(KEYS, Value::HOLE);
        return s.give(AT, Value::int(0), GETS);
    }
    let at = s.at(AT).as_int().expect("a place") as usize;
    let out = s.row(OUT);
    if stage == NAMED {
        // "An alphabetical list of the names", of those that are properties.
        let mut names: Vec<(Vec<u16>, Value)> = Vec::new();
        for key in items(s.mem, s.at(KEYS)) {
            let name = word(s.interpreter.store, s.mem, key);
            if property_of(&name).is_some() {
                names.push((name.encode_utf16().collect(), key));
            }
        }
        names.sort_by(|a, b| a.0.cmp(&b.0));
        let names = row(s.mem, names.into_iter().map(|(_, key)| key));
        s.set(KEYS, names);
        return s.to(GETS);
    }
    let name = match at.checked_sub(MEMBERS.len()) {
        None => Value::name(s.interpreter.store.name(MEMBERS[at].0).0),
        Some(_) if s.at(KEYS) == Value::HOLE => {
            let wanted = i32::from(keys::TEXTS | keys::VISIBLE);
            return s.run(Machine::Keys, [s.at(A), Value::int(wanted)], KEYS, NAMED);
        }
        Some(at) => {
            let all = *s.mem.get(s.row(KEYS)).cells;
            match all.get(s.mem, at as u32) {
                Some(name) => name,
                None => return Next::Return(s.at(OUT)),
            }
        }
    };
    let is_offset = at == 2;
    match stage {
        GETS => s.get_name(s.at(A), Name(name.as_name().expect("a name")), NOW, GOT),
        GOT => {
            let v = s.at(NOW);
            let is_member = at < MEMBERS.len();
            if is_member && v == Value::UNDEFINED {
                return s.give(NOW, if is_offset { Value::NULL } else { Value::HOLE }, DONE);
            }
            if s.at(B) == Value::TRUE && v.as_object().is_some() {
                return s.get_name(v, Name::ITERATOR, ITERATES, ASKED);
            }
            s.give(ITERATES, Value::UNDEFINED, ASKED)
        }
        ASKED => {
            let v = s.at(NOW);
            // An offset may be a text as well.
            if is_offset && text::is_text(v) {
                return s.give(NOW, v, DONE);
            }
            let is_list = operate::is_callable(s.mem, s.at(ITERATES));
            let to = match (is_offset, is_list) {
                (_, true) => TEXTS,
                (true, false) => DOUBLE_OR_NULL,
                (false, false) => TEXT,
            };
            let machine = web(s.interpreter.store).convert;
            s.run(machine, [v, Value::int(i32::from(to)), s.at(C)], NOW, DONE)
        }
        _ => {
            let v = s.at(NOW);
            match MEMBERS.get(at) {
                Some((_, place)) => s.mem.get(out).cells.set(s.mem, *place, v),
                None => {
                    let cells = std::mem::take(&mut s.mem.edit(out).cells).extend(s.mem, [name, v]);
                    s.mem.edit(out).cells = cells;
                }
            }
            s.give(AT, Value::int(at as i32 + 1), GETS)
        }
    }
}

/// §6.6.3 Processing a keyframes argument: the object in `A`, or null, as a `Row` of keyframes. `C`: `member::context` of who asked.
pub fn read(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const ITERATOR: usize = OWN + 1;
    const NEXT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    const ASKED: i32 = 1;
    const BEGUN: i32 = 2;
    const STEPS: i32 = 3;
    const STEPPED: i32 = 4;
    const READ: i32 = 5;
    const WHOLE: i32 = 6;
    const REFUSED: &str = "Keyframes must be objects, or null or undefined";
    let machine = web(s.interpreter.store).keyframe;
    match s.stage() {
        0 => {
            let out = row(s.mem, []);
            if s.at(A) == Value::NULL {
                return Next::Return(out);
            }
            s.set(OUT, out);
            s.get_name(s.at(A), Name::ITERATOR, ITERATOR, ASKED)
        }
        ASKED if matches!(s.at(ITERATOR), Value::UNDEFINED | Value::NULL) => {
            s.run(machine, [s.at(A), Value::TRUE, s.at(C)], NOW, WHOLE)
        }
        ASKED => {
            let method = s.at(ITERATOR);
            s.call(method, s.at(A), &[], ITERATOR, BEGUN)
        }
        BEGUN if s.at(ITERATOR).as_object().is_none() => {
            s.type_error("Result of the Symbol.iterator method is not an object")
        }
        BEGUN => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, STEPS),
        STEPS => s.run(
            Machine::StepIterator,
            [s.at(ITERATOR), s.at(NEXT)],
            NOW,
            STEPPED,
        ),
        STEPPED => match s.at(NOW) {
            Value::HOLE => {
                let raw = items(s.mem, s.at(OUT));
                match listed(s.interpreter.store, s.mem, &raw) {
                    Ok(frames) => Next::Return(frames),
                    Err(why) => refused(s, &why),
                }
            }
            Value::NULL | Value::UNDEFINED => {
                let none = row(s.mem, [Value::NULL, Value::HOLE, Value::HOLE]);
                s.give(NOW, none, READ)
            }
            v if v.as_object().is_none() => refused(s, REFUSED),
            v => s.run(machine, [v, Value::FALSE, s.at(C)], NOW, READ),
        },
        READ => {
            let (out, now) = (s.row(OUT), s.at(NOW));
            Row::push(s.mem, out, now);
            s.to(STEPS)
        }
        _ => {
            let raw = items(s.mem, s.at(NOW));
            match indexed(s.interpreter.store, s.mem, &raw) {
                Ok(frames) => Next::Return(frames),
                Err(why) => refused(s, &why),
            }
        }
    }
}

/// A TypeError in the words of who was asked, whose context is in `C`.
fn refused(s: &mut Step<'_, '_>, why: &str) -> Next {
    let web = web(s.interpreter.store);
    let context = s.at(C).as_int().expect("a context");
    let why = web.refusal(context, why);
    s.type_error(&why)
}

/// A keyframe before its place is known.
struct Raw {
    offset: Option<f64>,
    computed: Option<f64>,
    easing: Option<Value>,
    composite: Option<Value>,
    /// Names, those of CSS, and values.
    values: Vec<Value>,
}

const COMPOSITES: [&str; 4] = ["replace", "add", "accumulate", "auto"];

/// The value of a property as the CSSOM writes it, or none where it is none of it. A text with a `var()` stays as it is.
fn valued(store: &Store, mem: &mut Mem, name: Value, value: Value) -> Option<[Value; EACH]> {
    let css = property_of(&word(store, mem, name))?;
    let given = word(store, mem, value);
    let block = Text::from(format!("{css}: {given}").as_str());
    let of = Of::named(store, &css.encode_utf16().collect::<Vec<u16>>())?;
    let block = renderer_css::block::read(store, &block, false);
    if block.declarations.is_empty() || block.is_important(of) {
        return None;
    }
    let text = text::of_units(mem, &block.text(store, of));
    let css = Value::name(store.name(&css).0);
    Some([name, css, text])
}

/// "Process each of the easings", and the rest of what is the same for both kinds of argument.
fn whole(store: &Store, mem: &mut Mem, mut raw: Vec<Raw>) -> Result<Value, String> {
    let mut last = f64::NEG_INFINITY;
    for offset in raw.iter().filter_map(|raw| raw.offset) {
        if offset < last {
            return Err("Offsets must be monotonically non-decreasing.".to_owned());
        }
        last = offset;
    }
    if raw
        .iter()
        .filter_map(|raw| raw.offset)
        .any(|of| !(0.0..=1.0).contains(&of))
    {
        return Err("Offsets must be null or in the range [0,1].".to_owned());
    }
    place(&mut raw);
    let mut frames = Vec::new();
    for raw in raw {
        let easing = match raw.easing {
            Some(easing) => easing_of(store, mem, easing)?,
            None => Value::name(store.name("linear").0),
        };
        let composite = match raw.composite {
            None => Value::name(store.name("auto").0),
            Some(composite) => {
                let name = word(store, mem, composite);
                if !COMPOSITES.contains(&name.as_str()) {
                    let of = "CompositeOperationOrAuto";
                    let member = "Failed to read the 'composite' property from 'BaseKeyframe'";
                    return Err(format!(
                        "{member}: The provided value '{name}' is not a valid enum value of type {of}."
                    ));
                }
                composite
            }
        };
        let mut values = Vec::new();
        for pair in raw.values.chunks(2) {
            values.extend(valued(store, mem, pair[0], pair[1]).into_iter().flatten());
        }
        let values = row(mem, values);
        let number = |of: Option<f64>| of.map_or(Value::NULL, Value::number);
        let cells = [
            number(raw.offset),
            number(raw.computed),
            easing,
            composite,
            values,
        ];
        frames.push(row(mem, cells));
    }
    Ok(row(mem, frames))
}

/// §5.3.3 Calculating computed keyframes, "missing keyframe offsets".
fn place(raw: &mut [Raw]) {
    for one in &mut *raw {
        one.computed = one.offset.or(one.computed);
    }
    let Some(last) = raw.last_mut() else {
        return;
    };
    last.computed.get_or_insert(1.0);
    raw[0].computed.get_or_insert(0.0);
    let mut before = 0;
    for at in 1..raw.len() {
        let Some(place) = raw[at].computed else {
            continue;
        };
        let from = raw[before].computed.expect("the one before has its place");
        let count = (at - before) as f64;
        for (i, one) in raw[before + 1..at].iter_mut().enumerate() {
            one.computed = Some(from + (place - from) * (i + 1) as f64 / count);
        }
        before = at;
    }
}

/// Of an array of keyframes.
fn listed(store: &Store, mem: &mut Mem, raw: &[Value]) -> Result<Value, String> {
    let given = |v: Value| (v != Value::HOLE).then_some(v);
    let one = |raw: &Value| {
        let cells = items(mem, *raw);
        Ok(Raw {
            offset: place_of(store, mem, cells[0])?,
            computed: None,
            easing: given(cells[1]),
            composite: given(cells[2]),
            values: cells[3..].to_vec(),
        })
    };
    let raw: Result<Vec<Raw>, String> = raw.iter().map(one).collect();
    whole(store, mem, raw?)
}

/// Of an object with a value or many for each property: "property-indexed keyframes".
fn indexed(store: &Store, mem: &mut Mem, raw: &[Value]) -> Result<Value, String> {
    let many = |mem: &Mem, v: Value| match v {
        Value::HOLE => Vec::new(),
        v if v.as_handle::<{ tag::STATE }, Row>().is_some() => items(mem, v),
        v => vec![v],
    };
    let mut frames: Vec<Raw> = Vec::new();
    for pair in raw[3..].chunks(2) {
        let values = many(mem, pair[1]);
        for (i, value) in values.iter().enumerate() {
            let place = match values.len() {
                1 => 1.0,
                count => i as f64 / (count - 1) as f64,
            };
            let at = frames.iter().position(|of| of.computed == Some(place));
            let at = at.unwrap_or_else(|| {
                let one = Raw {
                    offset: None,
                    computed: Some(place),
                    easing: None,
                    composite: None,
                    values: Vec::new(),
                };
                frames.push(one);
                frames.len() - 1
            });
            frames[at].values.extend([pair[0], *value]);
        }
    }
    let by = |of: &Raw| of.computed.unwrap_or_default();
    frames.sort_by(|a, b| by(a).total_cmp(&by(b)));
    let offsets = match raw[0] {
        Value::NULL => Vec::new(),
        v => many(mem, v),
    };
    let (easings, composites) = (many(mem, raw[1]), many(mem, raw[2]));
    // Those that no keyframe is there for are looked at as well.
    for easing in &easings {
        easing_of(store, mem, *easing)?;
    }
    for (i, one) in frames.iter_mut().enumerate() {
        one.computed = None;
        one.offset = match offsets.get(i) {
            Some(offset) => place_of(store, mem, *offset)?,
            None => None,
        };
        let turn = |all: &[Value]| (!all.is_empty()).then(|| all[i % all.len()]);
        (one.easing, one.composite) = (turn(&easings), turn(&composites));
    }
    whole(store, mem, frames)
}

/// An offset: a number, null, or the text of one or of a percentage.
fn place_of(store: &Store, mem: &Mem, v: Value) -> Result<Option<f64>, String> {
    if v == Value::NULL || v.as_number().is_some() {
        return Ok(v.as_number());
    }
    let text = text::whole(store, mem, v);
    // One of a list is a text where it was none.
    if text.to_string() == "null" {
        return Ok(None);
    }
    let why = "timeline offset must be of the form [timeline-range-name] <percentage>";
    let offset = motion::read_offset(store, &text);
    offset.map(Some).ok_or_else(|| why.to_owned())
}

/// The text of an easing function that a script gave, as the CSSOM writes it.
pub(super) fn easing_of(store: &Store, mem: &mut Mem, given: Value) -> Result<Value, String> {
    let own = text::whole(store, mem, given);
    easing(store, mem, &own).ok_or_else(|| no_easing(&own))
}

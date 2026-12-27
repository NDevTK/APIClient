//! XML Path Language 1.0: what a program gives for a context node. It runs in turns: between two of them its place, its stack and its
//! loops stand in the heap.
//!
//! A set is one node, or a `Row` whose first cell says whether the nodes behind it are in the order of the document. It keeps the
//! order in which they were found, as Chrome 159 does, until something asks for the other. The texts of a set are a `Row` as well,
//! whose first cell is null.
//!
//! Residual. Not covered: a text from outside among the values of a set that is compared with a set, turned to a number or cut goes by
//! its example. The next diff builds: the questions of those operations, as the ones of `asks` are. Absence shows as: a page whose
//! expression has a number of its address in it takes one way alone.

use super::parse::{Axis, Binary as Two, Function as F, Op, Program, Test, Walk};
use crate::node::name_of;
use renderer_base::Text;
use renderer_content::code::Compare;
use renderer_dom::name::Space;
use renderer_dom::node::{self, Node};
use renderer_dom::{Attributes, Kind, QName, Tree, attributes};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::operate::Fault;
use renderer_js::store::{Name, Store};
use renderer_js::unknown::{self, Question};
use renderer_js::{number, pattern, text};
use std::collections::{HashMap, HashSet};

/// Why a program does not go on.
pub enum Stop {
    Ask(Question),
    /// A text is longer than one may be.
    Fault(Fault),
    /// A value is not of the type that it has to be.
    Type,
    /// The value is no set, and one is asked for.
    NoSet,
}

/// What the expression is asked for: the types of an XPathResult.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    Any,
    Number,
    Text,
    Boolean,
    /// A set, in the order of the document or not.
    Set(bool),
}

/// A walk under way. `at` is the node of `from` that it is at.
struct Loop {
    /// `UNION` for the operator, which goes over both its sets.
    walk: u16,
    behind: u32,
    from: Value,
    at: u32,
    /// The node of the axis that was met last, or a hole.
    step: Value,
    /// The nodes that the next predicate is asked of, and which predicate and node that is, while `runs`.
    listed: List,
    part: u32,
    place: u32,
    runs: bool,
    kept: List,
    out: List,
    /// The nodes of `out` as keys, where one may be met twice.
    seen: Value,
}

const UNION: u16 = u16::MAX;
const LOOP: usize = 12;

/// What has to be made of the value in `slot` before the operator that is next can run.
struct Making {
    what: What,
    slot: u32,
    /// The item of the set, the node in that item, and what came of it so far.
    at: u32,
    node: Value,
    text: Value,
    out: Value,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    /// The set in the order of the document: the nodes are the keys of the map `out`, and this gathers them.
    Gathers = 1,
    /// The same, and this meets them in their order.
    Sorts,
    /// The texts of all its nodes.
    Texts,
    /// The elements that have the words of the text as their IDs.
    Ids,
}

pub struct Run<'a> {
    pub store: &'a Store,
    pub mem: &'a mut Mem,
    pub program: &'a Program,
    /// What the prefixes of the program stand for.
    pub spaces: &'a [Text],
    pub context: Ref<Node>,
    pub wants: Wants,
    place: u32,
    stack: Vec<Value>,
    loops: Vec<Loop>,
    making: Option<Making>,
}

/// The cells between two turns.
pub const CELLS: usize = 4;

fn row(mem: &mut Mem, cells: List) -> Value {
    Row::value(Row::of(mem, cells))
}

fn taken(mem: &mut Mem, v: Value) -> List {
    std::mem::take(&mut mem.edit(Row::at(v)).cells)
}

fn cells(mem: &Mem, v: Value) -> Cells {
    *mem.get(Row::at(v)).cells
}

fn is_set(v: Value) -> bool {
    v.as_object().is_some() || is_row(v)
}

fn is_row(v: Value) -> bool {
    v.as_handle::<{ tag::STATE }, Row>().is_some()
}

/// Whether the texts of a set were made.
fn are_texts(mem: &Mem, v: Value) -> bool {
    is_row(v) && cells(mem, v).get(mem, 0) == Some(Value::NULL)
}

/// The nodes of a set, or its texts.
pub fn len(mem: &Mem, set: Value) -> u32 {
    match set.as_object() {
        Some(_) => 1,
        None => cells(mem, set).len() - 1,
    }
}

pub fn item(mem: &Mem, set: Value, at: u32) -> Option<Value> {
    match set.as_object() {
        Some(_) => (at == 0).then_some(set),
        None => cells(mem, set).get(mem, at + 1),
    }
}

fn is_sorted(mem: &Mem, set: Value) -> bool {
    len(mem, set) < 2 || cells(mem, set).get(mem, 0) == Some(Value::TRUE)
}

fn is_space(unit: u16) -> bool {
    matches!(unit, 9 | 10 | 13 | 32)
}

fn map_of(v: Value) -> Ref<Map> {
    v.as_handle::<{ tag::STATE }, Map>().expect("a map")
}

fn lower(unit: u16) -> u16 {
    u8::try_from(unit).map_or(unit, |unit| unit.to_ascii_lowercase().into())
}

/// §4.4 round(): of two numbers as near the greater.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Where the units are first in others.
fn find(all: &[u16], other: &[u16]) -> Option<usize> {
    match other.len() {
        0 => Some(0),
        len => all.windows(len).position(|own| own == other),
    }
}

/// The parent of a node, and the element of an attribute.
fn above(mem: &Mem, r: Ref<Node>) -> Option<Ref<Node>> {
    match mem.get(r).is_a(Kind::Attribute) {
        true => node::attribute_element(mem, r).some(),
        false => mem.get(r).parent().some(),
    }
}

fn root_of(mem: &Mem, r: Ref<Node>) -> Ref<Node> {
    let around = std::iter::successors(Some(r), |r| above(mem, *r));
    around.last().expect("it begins with one")
}

fn units_of(store: &Store, mem: &Mem, v: Value) -> Vec<u16> {
    let v = unknown::of_text(mem, v);
    let example = unknown::example(mem, v).expect("a text has units");
    text::units(store, mem, example)
}

/// §5: the string-value of a node, where it is one text already.
fn text_now(mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let node = mem.get(r);
    if node.is_a(Kind::Attribute) {
        return Some(attributes::value_of(mem, r));
    }
    if node::has_data(node) {
        return Some(node.data());
    }
    let Some(first) = node.first().some() else {
        return Some(Value::name(Name::EMPTY.0));
    };
    let is_text = matches!(mem.get(first).kind(), Kind::Text | Kind::CDataSection);
    (first == node.last() && is_text).then(|| mem.get(first).data())
}

/// §4.4 number() of a text.
fn number_of(units: &[u16]) -> f64 {
    let from = units.iter().position(|unit| !is_space(*unit));
    let end = units.iter().rposition(|unit| !is_space(*unit));
    let (Some(from), Some(end)) = (from, end) else {
        return f64::NAN;
    };
    let own = &units[from..=end];
    let digits = own.strip_prefix(&[u16::from(b'-')]).unwrap_or(own);
    let is_digit = |unit: &u16| (48..58).contains(unit);
    let points = digits.iter().filter(|unit| **unit == u16::from(b'.'));
    let is_number = digits.iter().any(is_digit)
        && digits
            .iter()
            .all(|unit| is_digit(unit) || *unit == u16::from(b'.'))
        && points.count() < 2;
    match number::decimal(digits).filter(|_| is_number) {
        Some((value, _)) if digits.len() < own.len() => -value,
        Some((value, _)) => value,
        None => f64::NAN,
    }
}

/// §4.2 string() of a number, with the six digits that Chrome 159 gives.
fn text_of(v: f64) -> String {
    if !v.is_finite() {
        return number::text(v);
    }
    if v == 0.0 {
        return "0".into();
    }
    let digits = format!("{v:.5e}");
    let (mantissa, exponent) = digits.split_once('e').expect("it has an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    if !(-6..6).contains(&exponent) {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{}", exponent.abs());
    }
    let places = usize::try_from(5 - exponent).expect("it is below six");
    let text = format!("{v:.places$}");
    match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').into(),
        false => text,
    }
}

/// §3.4 and §3.5 of two numbers.
fn compares(two: Two, a: f64, b: f64) -> bool {
    match two {
        Two::Equal => a == b,
        Two::Unequal => a != b,
        Two::Less => a < b,
        Two::LessOrEqual => a <= b,
        Two::Greater => a > b,
        Two::GreaterOrEqual => a >= b,
        _ => unreachable!("no comparison"),
    }
}

/// The next node of an axis of §2.2 behind `at`, or its first.
fn along(mem: &Mem, axis: Axis, from: Ref<Node>, at: Option<Ref<Node>>) -> Option<Ref<Node>> {
    let is_attribute = mem.get(from).is_a(Kind::Attribute);
    let above = |r: Ref<Node>| above(mem, r);
    if is_attribute
        && matches!(
            axis,
            Axis::Child | Axis::Descendant | Axis::FollowingSibling | Axis::PrecedingSibling
        )
    {
        return None;
    }
    match axis {
        Axis::This => at.is_none().then_some(from),
        Axis::Parent => match at {
            None => above(from),
            Some(_) => None,
        },
        Axis::Ancestor => above(at.unwrap_or(from)),
        Axis::AncestorOrSelf => match at {
            None => Some(from),
            Some(at) => above(at),
        },
        Axis::Child => match at {
            None => mem.get(from).first().some(),
            Some(at) => mem.get(at).next().some(),
        },
        Axis::FollowingSibling => mem.get(at.unwrap_or(from)).next().some(),
        Axis::PrecedingSibling => mem.get(at.unwrap_or(from)).previous().some(),
        Axis::DescendantOrSelf if at.is_none() => Some(from),
        Axis::DescendantOrSelf if is_attribute => None,
        Axis::Descendant | Axis::DescendantOrSelf => {
            node::after(mem, from, at.unwrap_or(from)).map(|next| next.0)
        }
        Axis::Following => match at {
            Some(at) => node::after(mem, Ref::NONE, at).map(|next| next.0),
            // What is in the element is behind its attributes.
            None if is_attribute => node::after(mem, Ref::NONE, above(from)?).map(|next| next.0),
            None => {
                let around = std::iter::successors(Some(from), |r| above(*r));
                around.filter_map(|r| mem.get(r).next().some()).next()
            }
        },
        Axis::Preceding => {
            let from = if is_attribute { above(from)? } else { from };
            let is_around = |r: Ref<Node>| {
                let mut around = std::iter::successors(above(from), |r| above(*r));
                around.any(|other| other == r)
            };
            let mut at = at.unwrap_or(from);
            loop {
                // One that is gone up to may be around `from`.
                let goes_up = mem.get(at).previous().is_none();
                at = node::before(mem, Ref::NONE, at)?;
                if !goes_up || !is_around(at) {
                    return Some(at);
                }
            }
        }
        Axis::Attribute | Axis::Namespace | Axis::Filter => {
            unreachable!("they are gone along at once")
        }
    }
}

impl<'a> Run<'a> {
    pub fn new(
        store: &'a Store,
        mem: &'a mut Mem,
        program: &'a Program,
        spaces: &'a [Text],
        context: Ref<Node>,
        wants: Wants,
    ) -> Run<'a> {
        Run {
            store,
            mem,
            program,
            spaces,
            context,
            wants,
            place: 0,
            stack: Vec::new(),
            loops: Vec::new(),
            making: None,
        }
    }

    /// Goes on where `keep` left it.
    pub fn goes_on(&mut self, kept: [Value; CELLS]) {
        let mem = &mut *self.mem;
        let [place, stack, loops, making] = kept;
        self.place = place.as_int().expect("a number") as u32;
        self.stack = cells(mem, stack).iter(mem).collect();
        let number = |v: Value| v.as_int().expect("a number") as u32;
        let loops: Vec<Value> = cells(mem, loops).iter(mem).collect();
        let loops = loops.as_chunks::<LOOP>().0.iter().map(|of| Loop {
            walk: number(of[0]) as u16,
            behind: number(of[1]),
            from: of[2],
            at: number(of[3]),
            step: of[4],
            listed: taken(mem, of[5]),
            part: number(of[6]),
            place: number(of[7]),
            runs: of[8] == Value::TRUE,
            kept: taken(mem, of[9]),
            out: taken(mem, of[10]),
            seen: of[11],
        });
        self.loops = loops.collect();
        self.making = is_row(making).then(|| {
            let of: Vec<Value> = cells(mem, making).iter(mem).collect();
            let all = [What::Gathers, What::Sorts, What::Texts, What::Ids];
            let what = all.into_iter().find(|what| *what as u32 == number(of[0]));
            Making {
                what: what.expect("one of them"),
                slot: number(of[1]),
                at: number(of[2]),
                node: of[3],
                text: of[4],
                out: of[5],
            }
        });
    }

    pub fn keep(&mut self) -> [Value; CELLS] {
        let mem = &mut *self.mem;
        let number = |v: u32| Value::int(v as i32);
        let stack = List::default().extend(mem, self.stack.iter().copied());
        let mut all = Vec::new();
        for of in std::mem::take(&mut self.loops) {
            let [listed, kept, out] = [of.listed, of.kept, of.out].map(|list| row(mem, list));
            all.extend([
                number(u32::from(of.walk)),
                number(of.behind),
                of.from,
                number(of.at),
                of.step,
                listed,
                number(of.part),
                number(of.place),
                Value::boolean(of.runs),
                kept,
                out,
                of.seen,
            ]);
        }
        let loops = List::default().extend(mem, all);
        let making = self.making.as_ref().map_or(Value::HOLE, |of| {
            let [what, slot, at] = [of.what as u32, of.slot, of.at].map(number);
            let of = List::default().extend(mem, [what, slot, at, of.node, of.text, of.out]);
            row(mem, of)
        });
        [number(self.place), row(mem, stack), row(mem, loops), making]
    }

    /// One turn, over about so many nodes: the value, once it has it.
    pub fn turn(&mut self, piece: usize) -> Result<Option<Value>, Stop> {
        let mut left = piece;
        while left > 0 {
            left -= 1;
            if self.making.is_some() {
                self.makes(&mut left)?;
            } else if self.loops.last().is_some_and(|of| !of.runs) {
                self.walks(&mut left);
            } else if let Some(op) = self.program.ops.get(self.place as usize) {
                self.runs(op)?;
            } else if self.ends()? {
                return Ok(self.stack.pop());
            }
        }
        Ok(None)
    }

    /// The value as the type that is asked for: whether it is.
    fn ends(&mut self) -> Result<bool, Stop> {
        let v = self.stack[0];
        let v = match self.wants {
            Wants::Any => Some(v),
            Wants::Number => self.number(0).map(Value::number),
            Wants::Text => self.text(0),
            Wants::Boolean => Some(Value::boolean(self.truth(v))),
            Wants::Set(_) if !is_set(v) => return Err(Stop::NoSet),
            Wants::Set(true) => self.sorted(0).then_some(v),
            Wants::Set(false) => Some(v),
        };
        if let Some(v) = v {
            self.stack[0] = v;
        }
        Ok(v.is_some())
    }

    fn make(&mut self, what: What, slot: usize) {
        let out = match what {
            What::Gathers | What::Sorts => Value::handle::<{ tag::STATE }, _>(Map::new(self.mem)),
            What::Texts => {
                let out = List::default().push(self.mem, Value::NULL);
                row(self.mem, out)
            }
            What::Ids => Value::HOLE,
        };
        self.making = Some(Making {
            what,
            slot: slot as u32,
            at: 0,
            node: Value::HOLE,
            text: Value::name(Name::EMPTY.0),
            out,
        });
    }

    fn makes(&mut self, left: &mut usize) -> Result<(), Stop> {
        let making = self.making.as_ref().expect("something is made");
        match making.what {
            What::Gathers => self.gathers(),
            What::Sorts => self.sorts(),
            What::Texts => return self.reads(),
            What::Ids => self.finds(left),
        }
        Ok(())
    }

    /// Notes the next node of a set in the map: an element with whether it is in the set, and beside that its attributes that are.
    fn gathers(&mut self) {
        let (store, mem) = (self.store, &mut *self.mem);
        let making = self.making.as_mut().expect("something is made");
        let map = map_of(making.out);
        let Some(v) = item(mem, self.stack[making.slot as usize], making.at) else {
            let out = List::default().push(mem, Value::TRUE);
            (making.what, making.at, making.text) = (What::Sorts, 0, row(mem, out));
            return;
        };
        making.at += 1;
        let r = node::of_value(v);
        let element = match mem.get(r).is_a(Kind::Attribute) {
            true => node::attribute_element(mem, r).some(),
            false => None,
        };
        let key = element.map_or(v, Value::object);
        let position = Map::find(store, mem, map, key);
        let position =
            position.unwrap_or_else(|| Map::add(store, mem, map, key, Value::FALSE, Value::HOLE));
        let entry = Map::entry(mem, map, position).expect("it was found");
        match element {
            None => Map::set(mem, map, position, Value::TRUE, entry.beside),
            Some(_) => {
                let before = match entry.beside {
                    Value::HOLE => List::default(),
                    all => taken(mem, all),
                };
                let all = before.push(mem, v);
                let all = row(mem, all);
                Map::set(mem, map, position, entry.value, all);
            }
        }
    }

    /// Meets the next node of the tree, and takes what the map has of it.
    fn sorts(&mut self) {
        let (store, mem) = (self.store, &mut *self.mem);
        let making = self.making.as_mut().expect("something is made");
        let map = map_of(making.out);
        if making.at == mem.get(map).count() {
            let sorted = making.text;
            self.stack[making.slot as usize] = sorted;
            self.making = None;
            return;
        }
        let next = match making.node {
            Value::HOLE => None,
            at => node::after(mem, Ref::NONE, node::of_value(at)).map(|next| next.0),
        };
        let r = next.unwrap_or_else(|| {
            // The tree of one that was not met yet.
            let all = (0..mem.get(map).end()).filter_map(|i| Map::entry(mem, map, i));
            let mut others = all.filter(|entry| entry.value != Value::UNDEFINED);
            let other = others.next().expect("not all were met");
            root_of(mem, node::of_value(other.key))
        });
        making.node = Value::object(r);
        let Some(position) = Map::find(store, mem, map, making.node) else {
            return;
        };
        let entry = Map::entry(mem, map, position).expect("it was found");
        let mut met = Vec::new();
        if entry.value == Value::TRUE {
            met.push(making.node);
        }
        if entry.beside != Value::HOLE {
            let mut own: Vec<Value> = cells(mem, entry.beside).iter(mem).collect();
            let attributes = node::attributes(mem, r);
            own.sort_by_key(|v| {
                let name = mem.get(node::of_value(*v)).name();
                Attributes::place(mem, attributes, name)
            });
            met.extend(own);
        }
        let list = taken(mem, making.text).extend(mem, met);
        making.text = row(mem, list);
        making.at += 1;
        Map::set(mem, map, position, Value::UNDEFINED, Value::HOLE);
    }

    /// Goes on with the texts of a set's nodes.
    fn reads(&mut self) -> Result<(), Stop> {
        let (store, mem) = (self.store, &mut *self.mem);
        let making = self.making.as_mut().expect("something is made");
        let slot = making.slot as usize;
        let Some(of) = item(mem, self.stack[slot], making.at) else {
            self.stack[slot] = making.out;
            self.making = None;
            return Ok(());
        };
        let r = node::of_value(of);
        let done = match making.node {
            Value::HOLE => {
                making.node = of;
                text_now(mem, r)
            }
            at => match node::after(mem, r, node::of_value(at)) {
                Some((next, _)) => {
                    let node = mem.get(next);
                    if matches!(node.kind(), Kind::Text | Kind::CDataSection) {
                        let data = node.data();
                        let joined = text::join(store, mem, making.text, data);
                        making.text = joined.map_err(Stop::Fault)?;
                    }
                    making.node = Value::object(next);
                    None
                }
                None => Some(making.text),
            },
        };
        if let Some(text) = done {
            let list = taken(mem, making.out).push(mem, text);
            making.out = row(mem, list);
            making.at += 1;
            (making.node, making.text) = (Value::HOLE, Value::name(Name::EMPTY.0));
        }
        Ok(())
    }

    /// §4.1 id(): goes on through the document, and takes for each word the first element that has it.
    fn finds(&mut self, left: &mut usize) {
        let (store, mem) = (self.store, &mut *self.mem);
        let making = self.making.as_mut().expect("something is made");
        let slot = making.slot as usize;
        let of = self.stack[slot];
        let texts = match is_set(of) {
            true => (0..len(mem, of)).filter_map(|i| item(mem, of, i)).collect(),
            false => vec![of],
        };
        let mut words: Vec<Text> = Vec::new();
        for text in texts {
            let units = units_of(store, mem, text);
            let all = units.split(|unit| is_space(*unit));
            words.extend(all.filter(|word| !word.is_empty()).map(Text::from_units));
        }
        let mut places = HashMap::new();
        for (i, word) in words.iter().enumerate() {
            places.entry(word).or_insert(i);
        }
        let mut found = match making.out {
            Value::HOLE => vec![Value::HOLE; words.len()],
            out => cells(mem, out).iter(mem).collect(),
        };
        let document = mem.get(self.context).owner();
        let mut at = match making.node {
            Value::HOLE => document,
            at => node::of_value(at),
        };
        let name = QName::plain(store.name("id"));
        let mut is_done = making.at as usize == places.len();
        while *left > 0 && !is_done {
            *left -= 1;
            let Some((next, _)) = node::after(mem, document, at) else {
                is_done = true;
                break;
            };
            at = next;
            if !mem.get(at).is_a(Kind::Element) {
                continue;
            }
            let id = attributes::get(mem, at, name).map(|id| units_of(store, mem, id));
            let place = id.and_then(|id| places.get(&Text::from_units(&id)));
            if let Some(place) = place.filter(|place| found[**place] == Value::HOLE) {
                found[*place] = Value::object(at);
                making.at += 1;
                is_done = making.at as usize == places.len();
            }
        }
        if is_done {
            found.retain(|v| *v != Value::HOLE);
            let set = List::default().extend(mem, [Value::FALSE].into_iter().chain(found));
            self.stack[slot] = row(mem, set);
            self.making = None;
            self.place += 1;
            return;
        }
        let out = List::default().extend(mem, found);
        (making.out, making.node) = (row(mem, out), Value::object(at));
    }

    /// Goes on with the innermost walk, up to its next predicate or its end.
    fn walks(&mut self, left: &mut usize) {
        let (store, mem) = (self.store, &mut *self.mem);
        let of = self.loops.last_mut().expect("a walk that is under way");
        const BOTH: &Walk = &Walk {
            axis: Axis::This,
            test: Test::Any,
            predicates: Vec::new(),
            behind: 0,
            is_joined: false,
            asks: false,
        };
        let walk = match of.walk {
            UNION => BOTH,
            number => &self.program.walks[usize::from(number)],
        };
        if of.part > 0 {
            if of.place < of.listed.len() {
                of.runs = true;
                self.place = walk.predicates[of.part as usize - 1];
                return;
            }
            of.listed = std::mem::take(&mut of.kept);
            (of.place, of.part) = (0, of.part + 1);
            if of.part as usize <= walk.predicates.len() {
                return;
            }
        } else {
            let Some(from) = item(mem, of.from, of.at) else {
                let from = of.from;
                let is_sorted = match walk.axis {
                    Axis::Filter => true,
                    Axis::This | Axis::Attribute => of.walk != UNION && is_sorted(mem, from),
                    Axis::Ancestor
                    | Axis::AncestorOrSelf
                    | Axis::Preceding
                    | Axis::PrecedingSibling => false,
                    _ => len(mem, from) < 2,
                };
                of.out.set(mem, 0, Value::boolean(is_sorted));
                let set = match of.out.len() {
                    2 => of.out.get(mem, 1).expect("it has two"),
                    _ => row(mem, std::mem::take(&mut of.out)),
                };
                self.place = of.behind;
                self.stack.push(set);
                self.loops.pop();
                return;
            };
            let matcher = Matcher::of(store, mem, walk, self.spaces, self.context);
            let mut met: Vec<Value> = Vec::new();
            let mut is_done = true;
            match walk.axis {
                Axis::Filter => {
                    met.extend((0..len(mem, of.from)).filter_map(|i| item(mem, of.from, i)));
                    of.at = len(mem, of.from);
                }
                Axis::Namespace => {}
                Axis::Attribute => {
                    let r = node::of_value(from);
                    if mem.get(r).is_a(Kind::Element) {
                        let all = Attributes::all(mem, node::attributes(mem, r));
                        let names = all.map(|(name, _)| name);
                        let is_html = matcher.is_html && mem.get(r).name().is_html();
                        let has = |name: &QName| matcher.has_attribute(*name, is_html);
                        let names: Vec<QName> = names.filter(has).collect();
                        let nodes = names.into_iter().map(|name| attributes::node(mem, r, name));
                        met.extend(nodes.map(Value::object));
                    }
                }
                axis => loop {
                    let at = match of.step {
                        Value::HOLE => None,
                        at => Some(node::of_value(at)),
                    };
                    let Some(next) = along(mem, axis, node::of_value(from), at) else {
                        break;
                    };
                    of.step = Value::object(next);
                    if matcher.has(mem, next) {
                        met.push(of.step);
                    }
                    if *left == 0 {
                        is_done = false;
                        break;
                    }
                    *left -= 1;
                },
            }
            of.listed = std::mem::take(&mut of.listed).extend(mem, met);
            if !is_done {
                return;
            }
            of.step = Value::HOLE;
            if !walk.predicates.is_empty() {
                of.part = 1;
                return;
            }
        }
        // These are what the walk gives from this node.
        let listed: Vec<Value> = std::mem::take(&mut of.listed).iter(mem).collect();
        for v in listed {
            if of.seen != Value::HOLE {
                let seen = map_of(of.seen);
                if Map::find(store, mem, seen, v).is_some() {
                    continue;
                }
                Map::add(store, mem, seen, v, Value::TRUE, Value::HOLE);
            }
            of.out = std::mem::take(&mut of.out).push(mem, v);
        }
        (of.part, of.at) = (0, of.at + 1);
    }

    /// The context node, its position and the size of what it stands in.
    fn now(&self) -> (Value, u32, u32) {
        match self.loops.last() {
            Some(of) => {
                let node = of.listed.get(self.mem, of.place);
                let node = node.expect("a predicate is asked of a node");
                (node, of.place + 1, of.listed.len())
            }
            None => (Value::object(self.context), 1, 1),
        }
    }

    fn begins(&mut self, walk: u16, behind: u32, from: Value, may_repeat: bool) {
        let seen = match may_repeat {
            true => Value::handle::<{ tag::STATE }, _>(Map::new(self.mem)),
            false => Value::HOLE,
        };
        self.loops.push(Loop {
            walk,
            behind,
            from,
            at: 0,
            step: Value::HOLE,
            listed: List::default(),
            part: 0,
            place: 0,
            runs: false,
            kept: List::default(),
            out: List::default().push(self.mem, Value::TRUE),
            seen,
        });
    }

    /// Runs an operator, or has made of its operands what it needs, and then it is run again.
    fn runs(&mut self, op: &Op) -> Result<(), Stop> {
        let top = self.stack.len().wrapping_sub(1);
        let made = match op {
            Op::Number(v) => Value::number(*v),
            Op::Text(v) => Value::name(self.store.intern(v.clone()).0),
            Op::Variable => Value::name(Name::EMPTY.0),
            Op::Context => self.now().0,
            Op::Root => Value::object(root_of(self.mem, node::of_value(self.now().0))),
            Op::Walk(number) => {
                let program = self.program;
                let walk = &program.walks[usize::from(*number)];
                let from = self.stack[top];
                if !is_set(from) {
                    return Err(Stop::Type);
                }
                if walk.is_joined {
                    self.place = walk.behind;
                } else if walk.axis != Axis::Filter || self.sorted(top) {
                    self.stack.pop();
                    let is_once = matches!(
                        walk.axis,
                        Axis::Child | Axis::Attribute | Axis::This | Axis::Filter
                    );
                    let may_repeat = !is_once && len(self.mem, from) > 1;
                    self.begins(*number, walk.behind, from, may_repeat);
                }
                return Ok(());
            }
            Op::Keeps(_) => {
                let v = self.stack.pop().expect("a predicate has a value");
                let keeps = match v.as_number() {
                    Some(place) => place == f64::from(self.now().1),
                    None => self.truth(v),
                };
                let node = self.now().0;
                let of = self.loops.last_mut().expect("a predicate is a walk's");
                if keeps {
                    of.kept = std::mem::take(&mut of.kept).push(self.mem, node);
                }
                of.place += 1;
                of.runs = false;
                return Ok(());
            }
            Op::Settles(settles, end) => {
                if self.truth(self.stack[top]) == *settles {
                    self.stack[top] = Value::boolean(*settles);
                    self.place = *end;
                } else {
                    self.stack.pop();
                    self.place += 1;
                }
                return Ok(());
            }
            Op::Truth => {
                let truth = self.truth(self.stack[top]);
                self.stack.pop();
                Value::boolean(truth)
            }
            Op::Negate => {
                let Some(v) = self.number(top) else {
                    return Ok(());
                };
                self.stack.pop();
                Value::number(-v)
            }
            Op::Two(Two::Union) => {
                let (a, b) = (self.stack[top - 1], self.stack[top]);
                if !is_set(a) || !is_set(b) {
                    return Err(Stop::Type);
                }
                let mut both = vec![Value::FALSE];
                for set in [a, b] {
                    both.extend((0..len(self.mem, set)).filter_map(|i| item(self.mem, set, i)));
                }
                let both = List::default().extend(self.mem, both);
                let both = row(self.mem, both);
                self.stack.truncate(top - 1);
                self.begins(UNION, self.place + 1, both, true);
                return Ok(());
            }
            Op::Two(two) => {
                let Some(v) = self.both(*two, top - 1)? else {
                    return Ok(());
                };
                self.stack.truncate(top - 1);
                v
            }
            Op::Call(function, count) => {
                let from = self.stack.len() - *count as usize;
                let Some(v) = self.calls(*function, from)? else {
                    return Ok(());
                };
                self.stack.truncate(from);
                v
            }
        };
        self.stack.push(made);
        self.place += 1;
        Ok(())
    }

    /// Whether the set in the slot is in the order of the document. Otherwise it is put into it.
    fn sorted(&mut self, slot: usize) -> bool {
        let is_sorted = is_sorted(self.mem, self.stack[slot]);
        if !is_sorted {
            self.make(What::Gathers, slot);
        }
        is_sorted
    }

    /// Whether the set in the slot is one of texts. Otherwise they are made.
    fn texts(&mut self, slot: usize) -> bool {
        let set = self.stack[slot];
        if len(self.mem, set) == 0 || are_texts(self.mem, set) {
            return true;
        }
        self.make(What::Texts, slot);
        false
    }

    /// §4.3 boolean().
    fn truth(&self, v: Value) -> bool {
        if is_set(v) {
            return len(self.mem, v) > 0;
        }
        match (v.as_boolean(), v.as_number()) {
            (Some(v), _) => v,
            (_, Some(v)) => v != 0.0 && !v.is_nan(),
            _ => text::len(self.store, self.mem, v) > 0,
        }
    }

    /// §4.2 string() of the slot. None: what it takes is made first.
    fn text(&mut self, slot: usize) -> Option<Value> {
        let v = self.stack[slot];
        if is_set(v) {
            if len(self.mem, v) == 0 {
                return Some(Value::name(Name::EMPTY.0));
            }
            if !are_texts(self.mem, v) {
                if !self.sorted(slot) {
                    return None;
                }
                let first = item(self.mem, v, 0).expect("it has one");
                let text = text_now(self.mem, node::of_value(first));
                if text.is_none() {
                    self.stack[slot] = first;
                    self.make(What::Texts, slot);
                }
                return text;
            }
            return item(self.mem, v, 0);
        }
        Some(match (v.as_boolean(), v.as_number()) {
            (Some(v), _) => Value::name(self.store.name(if v { "true" } else { "false" }).0),
            (_, Some(v)) => text::of_str(self.mem, &text_of(v)),
            _ => v,
        })
    }

    /// §4.4 number() of the slot. None: what it takes is made first.
    fn number(&mut self, slot: usize) -> Option<f64> {
        let v = self.stack[slot];
        if let Some(v) = v.as_number() {
            return Some(v);
        }
        if let Some(v) = v.as_boolean() {
            return Some(f64::from(u8::from(v)));
        }
        let text = self.text(slot)?;
        Some(number_of(&self.units(text)))
    }

    fn units(&self, v: Value) -> Vec<u16> {
        units_of(self.store, self.mem, v)
    }

    /// What the path answers, or it is asked.
    fn asks(&self, question: Question) -> Result<bool, Stop> {
        unknown::fixed(self.store, self.mem, question).ok_or(Stop::Ask(question))
    }

    fn is_same(&self, a: Value, b: Value) -> Result<bool, Stop> {
        let [a, b] = [a, b].map(|v| unknown::of_text(self.mem, v));
        self.asks(Question::Compare(Compare::StrictEqual, a, b))
    }

    /// Whether the text has the other in it, or at its start.
    fn holds(&self, a: Value, b: Value, at_start: bool) -> Result<bool, Stop> {
        let a = unknown::of_text(self.mem, a);
        let other = self.units(b);
        if unknown::known(self.mem, a).is_none() {
            let other: String = other.iter().map(|unit| format!("\\u{unit:04x}")).collect();
            let pattern = format!("{}{other}", if at_start { "^" } else { "" });
            return self.asks(Question::Match(
                pattern::ready(self.store, &pattern, ""),
                a,
                0,
            ));
        }
        let place = find(&self.units(a), &other);
        Ok(if at_start {
            place == Some(0)
        } else {
            place.is_some()
        })
    }

    /// §3.4 and §3.5 of the slot and the one behind it. None: what it takes is made first.
    fn both(&mut self, two: Two, slot: usize) -> Result<Option<Value>, Stop> {
        let (a, b) = (self.stack[slot], self.stack[slot + 1]);
        let is_equality = matches!(two, Two::Equal | Two::Unequal);
        let calculates = |a: f64, b: f64| match two {
            Two::Add => a + b,
            Two::Subtract => a - b,
            Two::Multiply => a * b,
            Two::Divide => a / b,
            _ => a % b,
        };
        let is_number = matches!(
            two,
            Two::Add | Two::Subtract | Two::Multiply | Two::Divide | Two::Modulo
        );
        let is_boolean = a.as_boolean().is_some() || b.as_boolean().is_some();
        if !is_number && is_boolean && (is_equality || is_set(a) || is_set(b)) {
            let [a, b] = [a, b].map(|v| f64::from(u8::from(self.truth(v))));
            return Ok(Some(Value::boolean(compares(two, a, b))));
        }
        let is_plain = !is_set(a) && !is_set(b);
        if is_number || is_plain {
            let is_text = is_equality && a.as_number().is_none() && b.as_number().is_none();
            if is_text && !is_number {
                let is_same = self.is_same(a, b)?;
                return Ok(Some(Value::boolean(is_same == (two == Two::Equal))));
            }
            let (Some(a), Some(b)) = (self.number(slot), self.number_behind(slot)) else {
                return Ok(None);
            };
            return Ok(Some(match is_number {
                true => Value::number(calculates(a, b)),
                false => Value::boolean(compares(two, a, b)),
            }));
        }
        for (slot, v) in [(slot, a), (slot + 1, b)] {
            if is_set(v) && !self.texts(slot) {
                return Ok(None);
            }
        }
        let (a, b) = (self.stack[slot], self.stack[slot + 1]);
        let all = |of: &Run<'_>, v: Value| -> Vec<Value> {
            match is_set(v) {
                true => (0..len(of.mem, v))
                    .filter_map(|i| item(of.mem, v, i))
                    .collect(),
                false => vec![v],
            }
        };
        let (left, right) = (all(self, a), all(self, b));
        let is_text = is_equality && a.as_number().is_none() && b.as_number().is_none();
        if is_text && is_set(a) && is_set(b) {
            let [left, right] = [left, right].map(|all| -> HashSet<Vec<u16>> {
                all.into_iter().map(|v| self.units(v)).collect()
            });
            return Ok(Some(Value::boolean(match two {
                Two::Equal => left.iter().any(|v| right.contains(v)),
                // Two that differ are missing only where all are one text.
                _ => {
                    !left.is_empty()
                        && !right.is_empty()
                        && (left.len() > 1 || right.len() > 1 || left != right)
                }
            })));
        }
        if is_text {
            for a in &left {
                for b in &right {
                    if self.is_same(*a, *b)? == (two == Two::Equal) {
                        return Ok(Some(Value::TRUE));
                    }
                }
            }
            return Ok(Some(Value::FALSE));
        }
        let [left, right] = [left, right].map(|all| -> Vec<f64> {
            let numbers = all.into_iter();
            let numbers =
                numbers.map(|v| v.as_number().unwrap_or_else(|| number_of(&self.units(v))));
            numbers.collect()
        });
        // One of the two is a single number, or the order asks for the ends of both alone.
        let ends = |all: &[f64]| -> Vec<f64> {
            match is_equality {
                true => all.to_vec(),
                false => {
                    // What is no number is passed over.
                    let least = all.iter().copied().reduce(f64::min);
                    least
                        .into_iter()
                        .chain(all.iter().copied().reduce(f64::max))
                        .collect()
                }
            }
        };
        let (left, right) = (ends(&left), ends(&right));
        let holds = left
            .iter()
            .any(|a| right.iter().any(|b| compares(two, *a, *b)));
        Ok(Some(Value::boolean(holds)))
    }

    fn number_behind(&mut self, slot: usize) -> Option<f64> {
        self.number(slot + 1)
    }

    /// §4 Core Function Library, with the arguments from this slot on. None: what it takes is made first.
    fn calls(&mut self, function: F, from: usize) -> Result<Option<Value>, Stop> {
        /// The argument as a text or a number, once it is one.
        macro_rules! take {
            ($of:expr) => {
                match $of {
                    Some(v) => v,
                    None => return Ok(None),
                }
            };
        }
        let empty = Value::name(Name::EMPTY.0);
        let units = |of: &mut Run<'_>, units: &[u16]| text::of_units(of.mem, units);
        Ok(Some(match function {
            F::Last => Value::number(f64::from(self.now().2)),
            F::Position => Value::number(f64::from(self.now().1)),
            F::True => Value::TRUE,
            F::False => Value::FALSE,
            F::Boolean => Value::boolean(self.truth(self.stack[from])),
            F::Not => Value::boolean(!self.truth(self.stack[from])),
            F::Count => {
                let set = self.stack[from];
                if !is_set(set) {
                    return Err(Stop::Type);
                }
                Value::number(f64::from(len(self.mem, set)))
            }
            F::Sum => {
                let set = self.stack[from];
                if !is_set(set) {
                    return Ok(Some(Value::int(0)));
                }
                if !self.texts(from) {
                    return Ok(None);
                }
                let set = self.stack[from];
                let all = (0..len(self.mem, set)).filter_map(|i| item(self.mem, set, i));
                let numbers = all.map(|v| number_of(&units_of(self.store, self.mem, v)));
                Value::number(numbers.fold(0.0, |a, b| a + b))
            }
            F::Id => {
                if is_set(self.stack[from]) {
                    if !self.texts(from) {
                        return Ok(None);
                    }
                } else {
                    self.stack[from] = take!(self.text(from));
                }
                self.make(What::Ids, from);
                return Ok(None);
            }
            F::LocalName | F::NamespaceUri | F::Name => {
                let set = self.stack[from];
                if !is_set(set) || len(self.mem, set) == 0 {
                    return Ok(Some(empty));
                }
                if !self.sorted(from) {
                    return Ok(None);
                }
                let first = item(self.mem, set, 0).expect("it has one");
                let r = node::of_value(first);
                let node = self.mem.get(r);
                let name = match (node.kind(), function) {
                    (Kind::Element, F::Name) => {
                        node::written(self.store, self.mem, r).qualified(self.store)
                    }
                    (Kind::Attribute, F::Name) => node.name().qualified(self.store),
                    (Kind::Element | Kind::Attribute, F::LocalName) => node.name().local(),
                    (Kind::Element | Kind::Attribute, _) => {
                        let uri = node.name().uri(self.store);
                        uri.map_or(Name::EMPTY, |uri| self.store.intern(uri))
                    }
                    (Kind::ProcessingInstruction, F::Name | F::LocalName) => {
                        name_of(self.store, self.mem, r)
                    }
                    _ => Name::EMPTY,
                };
                Value::name(name.0)
            }
            F::String => take!(self.text(from)),
            F::Number => Value::number(take!(self.number(from))),
            F::Floor => Value::number(take!(self.number(from)).floor()),
            F::Ceiling => Value::number(take!(self.number(from)).ceil()),
            F::Round => Value::number(round(take!(self.number(from)))),
            F::Concat => {
                let mut all = empty;
                for slot in from..self.stack.len() {
                    let next = take!(self.text(slot));
                    // A set is not made to texts twice.
                    self.stack[slot] = next;
                    all = text::join(self.store, self.mem, all, next).map_err(Stop::Fault)?;
                }
                all
            }
            F::StartsWith | F::Contains => {
                let (a, b) = (take!(self.text(from)), take!(self.text(from + 1)));
                Value::boolean(self.holds(a, b, function == F::StartsWith)?)
            }
            F::SubstringBefore | F::SubstringAfter => {
                let (a, b) = (take!(self.text(from)), take!(self.text(from + 1)));
                let (a, b) = (self.units(a), self.units(b));
                let place = find(&a, &b);
                match place {
                    None => empty,
                    Some(at) if function == F::SubstringBefore => units(self, &a[..at]),
                    Some(at) => units(self, &a[at + b.len()..]),
                }
            }
            F::Substring => {
                let text = take!(self.text(from));
                let begin = round(take!(self.number(from + 1)));
                let end = match self.stack.len() - from {
                    2 => f64::INFINITY,
                    _ => begin + round(take!(self.number(from + 2))),
                };
                let all = self.units(text);
                let own = all.iter().enumerate().filter(|(i, _)| {
                    let place = *i as f64 + 1.0;
                    place >= begin && place < end
                });
                let own: Vec<u16> = own.map(|(_, unit)| *unit).collect();
                units(self, &own)
            }
            F::StringLength => {
                let text = take!(self.text(from));
                Value::number(self.units(text).len() as f64)
            }
            F::NormalizeSpace => {
                let text = take!(self.text(from));
                let all = self.units(text);
                let words = all.split(|unit| is_space(*unit));
                let words: Vec<&[u16]> = words.filter(|word| !word.is_empty()).collect();
                units(self, &words.join(&32))
            }
            F::Translate => {
                let text = take!(self.text(from));
                let (of, to) = (take!(self.text(from + 1)), take!(self.text(from + 2)));
                let (of, to) = (self.units(of), self.units(to));
                let mut changes: HashMap<u16, Option<u16>> = HashMap::new();
                for (i, unit) in of.iter().enumerate() {
                    changes.entry(*unit).or_insert(to.get(i).copied());
                }
                let all = self.units(text).into_iter();
                let all = all.filter_map(|unit| changes.get(&unit).copied().unwrap_or(Some(unit)));
                let all: Vec<u16> = all.collect();
                units(self, &all)
            }
            F::Lang => {
                let asked = take!(self.text(from));
                let asked = self.units(asked);
                let name = QName::new(Space::Xml, self.store.name("lang"));
                let mem = &*self.mem;
                let mut around =
                    std::iter::successors(Some(node::of_value(self.now().0)), |r| above(mem, *r));
                let own = around.find_map(|r| match mem.get(r).is_a(Kind::Element) {
                    true => attributes::get(mem, r, name),
                    false => None,
                });
                let is_it = own.is_some_and(|own| {
                    let own = self.units(own);
                    let begins = own.len() >= asked.len()
                        && own.iter().zip(&asked).all(|(a, b)| lower(*a) == lower(*b));
                    begins && matches!(own.get(asked.len()), None | Some(0x2D))
                });
                Value::boolean(is_it)
            }
        }))
    }
}

/// What a step's test asks of a node.
struct Matcher<'a> {
    store: &'a Store,
    test: &'a Test,
    /// The name of the test, and its namespace where it has a prefix.
    local: Option<Name>,
    space: Option<&'a Text>,
    is_html: bool,
}

impl<'a> Matcher<'a> {
    fn of(
        store: &'a Store,
        mem: &Mem,
        walk: &'a Walk,
        spaces: &'a [Text],
        context: Ref<Node>,
    ) -> Matcher<'a> {
        let (local, space) = match &walk.test {
            Test::Name(local, prefix) => (
                local.as_ref().map(|local| store.intern(local.clone())),
                prefix.map(|prefix| &spaces[usize::from(prefix)]),
            ),
            _ => (None, None),
        };
        Matcher {
            store,
            test: &walk.test,
            local,
            space,
            is_html: node::is_html_document(mem, mem.get(context).owner()),
        }
    }

    fn is_in(&self, name: QName) -> bool {
        name.uri(self.store).as_ref() == self.space
    }

    /// Whether it has the name of the test but for the case of its ASCII letters.
    fn is_like(&self, name: QName) -> bool {
        let local = self.local.expect("a test with a name");
        let [a, b] = [local, name.local()].map(|name| self.store.text(name));
        let mut both = a.units().zip(b.units());
        a.len() == b.len() && both.all(|(a, b)| lower(a) == lower(b))
    }

    /// §2.3 of an attribute: `node()` has them all. As Chrome 159 has it the case of a name's letters is none on an element of HTML in an
    /// HTML document, `folds`.
    fn has_attribute(&self, name: QName, folds: bool) -> bool {
        if name.space() == Space::Xmlns {
            return false;
        }
        match self.test {
            Test::Any => true,
            Test::Name(None, _) => self.space.is_none() || self.is_in(name),
            Test::Name(..) => {
                let is_named = self.local == Some(name.local()) || folds && self.is_like(name);
                is_named && self.is_in(name)
            }
            _ => false,
        }
    }

    /// §2.3 of any other node. As Chrome 159 has it a name without a prefix is one of HTML in an HTML document, whatever the case of
    /// its letters.
    fn has(&self, mem: &Mem, r: Ref<Node>) -> bool {
        let node = mem.get(r);
        match self.test {
            Test::Any => true,
            Test::Text => matches!(node.kind(), Kind::Text | Kind::CDataSection),
            Test::Comment => node.is_a(Kind::Comment),
            Test::Instruction(target) => {
                let is_it = |target: &Text| self.store.text(node.name().local()) == target;
                node.is_a(Kind::ProcessingInstruction) && target.as_ref().is_none_or(is_it)
            }
            // An attribute stands on another axis than its own for `self::node()` alone.
            Test::Name(..) if !node.is_a(Kind::Element) => false,
            Test::Name(None, _) => self.space.is_none() || self.is_in(node.name()),
            Test::Name(..) => {
                let name = node.name();
                let local = self.local.expect("a test with a name");
                if self.is_html && name.is_html() {
                    let is_named = local == name.local() || self.is_like(name);
                    return is_named && (self.space.is_none() || self.is_in(name));
                }
                local == name.local() && self.is_in(name)
            }
        }
    }
}

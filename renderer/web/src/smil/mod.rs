//! SMIL Animation 3 and SVG 2 §16 (SVG Animations 2): `animate`, `set`, `animateMotion` and `animateTransform`, as Blink's SMILTimeContainer and
//! SVGAnimationElement have them. `time` reads what the attributes say, `timing` finds when each is active, `values` what it makes of its target,
//! and this has all of it in the page: what an animation element keeps is a `Row`, and so are the clock of an `svg` and what a target shows.
//!
//! Residual. Not covered: the elements that a `use` shows, each of which has a timeline of its own in Blink; animations of a drawing that is an
//! image; and a clock that stands still while the page was not seen for a minute. The next diffs build: rows for what a `use` shows, and frames
//! of an image. Absence shows as: two `use` of one element that move as one where they should not, and a sign of loading that stands still.

pub mod members;
pub mod time;
pub mod timing;
pub mod values;

use crate::animation::{clock, item, items, kept, row, set_item};
use crate::member::web;
use crate::state::States;
use crate::{platform, rendering, target, tasks, window};
use renderer_base::Text;
use renderer_css::block::Of;
use renderer_css::effects::{Composite, Layer};
use renderer_css::properties::Property;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Space, Tree, attributes, shadow};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::ObjectValue;
use renderer_js::property::Key;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::collections::HashMap;
use time::{Base, Condition, Time};
use timing::{
    By, Clock, Element, Event, Interval, Link, Origin, Progress, Restart, State, Timeline, Times,
};
use values::{Change, Does};

record! {
    /// The animations in the drawings of a page.
    pub struct Moving = 155 {
        /// Whether something happened to one that its times do not know yet, or its clock does not run.
        is_stale: u16,
        /// One more than how many changes the document had when they were looked at last.
        seen: u32,
        /// The rows of the elements, and the targets that they have be other than their attributes say.
        timed: List<Value>,
        shown: List<Value>,
    }
}

fn moving(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Moving>> {
    mem.get(rendering::of(interpreter, mem)).drawings.some()
}

/// Has the next frame look at them again.
fn is_stale(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some(all) = moving(interpreter, mem) {
        mem.edit(all).is_stale = 1;
    }
}

/// The cells of an animation element's `Row`. A time is a number, or null where nobody knows it, and true where it never comes.
mod of {
    pub const ELEMENT: u32 = 0;
    /// The `svg` whose clock it goes by, and what it animates: null for none.
    pub const SVG: u32 = 1;
    pub const TARGET: u32 = 2;
    pub const STATE: u32 = 3;
    pub const WAITS: u32 = 4;
    pub const REPEAT: u32 = 5;
    /// `Element::interval` and `before`, and `next`.
    pub const INTERVAL: u32 = 6;
    pub const BEFORE: u32 = 8;
    pub const NEXT: u32 = 10;
    /// "Instance time lists": rows of times and their origins by turns.
    pub const BEGINS: u32 = 11;
    pub const ENDS: u32 = 12;
    pub const IS_NEW: u32 = 13;
    /// What happened to it that its times do not know yet, by the bits of `dirty`.
    pub const DIRTY: u32 = 14;
    /// A row of the elements that its conditions name, those of `begin` first, and of the path that an `mpath` in it names.
    pub const NAMED: u32 = 15;
    pub const PATH: u32 = 16;
    pub const COUNT: usize = 17;
}

mod dirty {
    pub const ENTERED: i32 = 1;
    pub const BEGIN: i32 = 2;
    pub const END: i32 = 4;
    pub const TIMING: i32 = 8;
}

/// Those of the clock of an `svg`: the time that its elements were brought to, that at which it began to run last, the page's time then or null
/// before it did, and whether it stands still.
mod on {
    pub const AT: u32 = 0;
    pub const FROM: u32 = 1;
    pub const SINCE: u32 = 2;
    pub const IS_PAUSED: u32 = 3;
}

/// Under which names an animation element, an `svg` and a target have their rows. That of the attributes is `attributes::animated_key`.
const TIMED: &str = "timed";
const CLOCK: &str = "clock";
const LAYERS: &str = "animated properties";

/// How many cells a layer has: the longhand, the two texts, how it goes with what is beneath, and how far it is.
const EACH: usize = 5;

fn of_time(time: Time) -> Value {
    match time {
        Time::UNRESOLVED => Value::NULL,
        Time::INDEFINITE => Value::TRUE,
        Time(time) => Value::number(time as f64),
    }
}

fn time_of(v: Value) -> Time {
    match v {
        Value::NULL => Time::UNRESOLVED,
        Value::TRUE => Time::INDEFINITE,
        v => Time(v.as_number().expect("a time") as i64).min(Time::LATEST),
    }
}

fn tag(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<String> {
    renderer_layout::drawing::tag(store, mem, r)
}

fn is_one(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let tag = tag(store, mem, r);
    let tag = tag.as_deref();
    matches!(
        tag,
        Some("animate" | "animateMotion" | "animateTransform" | "set")
    )
}

fn attribute(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<String> {
    let value = attributes::get(mem, r, QName::plain(store.name(name)))?;
    Some(text::whole(store, mem, value).to_string())
}

/// SVGURIReference::LegacyHrefString.
fn href(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<String> {
    let name = QName::new(Space::XLink, store.name("href"));
    let old = || Some(text::whole(store, mem, attributes::get(mem, r, name)?).to_string());
    attribute(store, mem, r, "href").or_else(old)
}

fn set_kept(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, key: Name, v: Value) {
    let store = interpreter.store;
    if renderer_js::property::kept(store, mem, r, key).is_some() {
        interpreter.delete(mem, r, Key::Name(key));
    }
    platform::keep(interpreter, mem, r, key, v);
}

fn mark(interpreter: &Interpreter<'_>, mem: &mut Mem, own: Value, bits: i32) {
    let before = item(mem, own, of::DIRTY).as_int().unwrap_or(0);
    set_item(mem, own, of::DIRTY, Value::int(before | bits));
    is_stale(interpreter, mem);
}

/// SVGSMILElement::InsertedInto: an element with its attributes came into a document.
pub fn entered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = mem.get(r);
    let is_svg = of.is_a(Kind::Element) && of.name().space() == Space::Svg;
    if !is_svg
        || !is_one(interpreter.store, mem, r)
        || of.owner() != window::document(interpreter, mem)
        || !node::is_connected(mem, r)
        || kept(interpreter.store, mem, r, TIMED).is_some_and(|own| own != Value::NULL)
    {
        return;
    }
    let mut cells = [Value::NULL; of::COUNT];
    cells[of::ELEMENT as usize] = Value::object(r);
    for at in [of::STATE, of::REPEAT, of::DIRTY] {
        cells[at as usize] = Value::int(0);
    }
    (cells[of::WAITS as usize], cells[of::IS_NEW as usize]) = (Value::TRUE, Value::FALSE);
    for at in [of::BEGINS, of::ENDS, of::NAMED] {
        cells[at as usize] = row(mem, []);
    }
    let own = row(mem, cells);
    let key = platform::own_name(interpreter.store, TIMED);
    set_kept(interpreter, mem, r, key, own);
    let frames = rendering::of(interpreter, mem);
    let all = moving(interpreter, mem).unwrap_or_else(|| {
        let (all, _) = mem.make::<Moving>(0);
        mem.edit(frames).drawings = all;
        all
    });
    let timed = std::mem::take(&mut mem.edit(all).timed).push(mem, own);
    mem.edit(all).timed = timed;
    mark(interpreter, mem, own, dirty::ENTERED);
}

/// SVGSMILElement::ParseAttribute.
pub fn changed(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    let store = interpreter.store;
    if mem.get(r).name().space() != Space::Svg || name.space() != Space::None {
        return;
    }
    let own = kept(store, mem, r, TIMED).filter(|own| *own != Value::NULL);
    let Some(own) = own else {
        return;
    };
    let bits = match store.text(name.local()).to_string().as_str() {
        "begin" => dirty::BEGIN,
        "end" => dirty::END,
        "dur" | "repeatDur" | "repeatCount" | "min" | "max" => dirty::TIMING,
        _ => 0,
    };
    mark(interpreter, mem, own, bits);
}

/// Whether a frame is due since something came that its times do not know yet, or since a clock begins to run.
pub fn waits(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    moving(interpreter, mem).is_some_and(|all| mem.get(all).is_stale != 0)
        && tasks::is_loaded(interpreter, mem)
        && window::showing(mem, window::document(interpreter, mem)).is_some()
}

/// All that moves by SMIL in a page, as numbers.
struct Page {
    timeline: Timeline,
    /// The rows of its elements, and of its clocks with their `svg`s.
    rows: Vec<Value>,
    svgs: Vec<Ref<Node>>,
    clocks: Vec<Value>,
    /// The page's time.
    now: f64,
}

/// What `begin` or `end` of an element says by others: those names, and whether it is of `begin`.
fn conditions(store: &Store, mem: &Mem, r: Ref<Node>) -> Vec<(Condition, bool)> {
    let read = |name: &str| {
        let text = attribute(store, mem, r, name).unwrap_or_default();
        time::Said::of(&text).conditions
    };
    let begins = read("begin").into_iter().map(|of| (of, true));
    let ends = read("end").into_iter().map(|of| (of, false));
    begins.chain(ends).collect()
}

/// The first element of each id in a tree.
#[derive(Default)]
struct Ids(HashMap<Ref<Node>, HashMap<Text, Ref<Node>>>);

impl Ids {
    fn find(&mut self, store: &Store, mem: &Mem, near: Ref<Node>, id: &str) -> Option<Ref<Node>> {
        let states = States { store, mem };
        let root = states.root(near);
        let all = self.0.entry(root).or_insert_with(|| {
            let mut all = HashMap::new();
            for r in states
                .tree(root)
                .filter(|r| mem.get(*r).is_a(Kind::Element))
            {
                if let Some(id) = attributes::get(mem, r, QName::plain(Name::ID)) {
                    all.entry(text::whole(store, mem, id)).or_insert(r);
                }
            }
            all
        });
        all.get(&Text::from(id)).copied()
    }

    fn by_href(&mut self, store: &Store, mem: &Mem, r: Ref<Node>, of: &str) -> Option<Ref<Node>> {
        self.find(store, mem, r, of.trim().strip_prefix('#')?)
    }
}

/// SVGSMILElement::RemovedFromTimeContainer: one that is active and goes by its clock no more has ended.
fn leaves(interpreter: &Interpreter<'_>, mem: &mut Mem, own: Value) {
    if item(mem, own, of::STATE) == Value::int(State::Active as i32) {
        tells(interpreter, mem, own, "endEvent");
    }
}

fn tells(interpreter: &Interpreter<'_>, mem: &mut Mem, own: Value, kind: &str) {
    let r = item(mem, own, of::ELEMENT);
    let kind = Value::name(interpreter.store.name(kind).0);
    tasks::queue(interpreter, mem, web(interpreter.store).fire, [r, kind]);
}

/// SVGSMILElement::BuildPendingResource: whose clock an element goes by, what it animates, and what it names.
fn resolve(interpreter: &Interpreter<'_>, mem: &mut Mem, own: Value, ids: &mut Ids) {
    let store = interpreter.store;
    let r = node::of_value(item(mem, own, of::ELEMENT));
    let svg = {
        let mut above = States { store, mem }.ancestors(r);
        above.find(|r| tag(store, mem, *r).as_deref() == Some("svg"))
    };
    let target = match href(store, mem, r) {
        Some(href) => ids.by_href(store, mem, r, &href),
        None => mem.get(r).parent().some(),
    };
    let is_svg = |r: &Ref<Node>| tag(store, mem, *r).is_some();
    let target = target.filter(is_svg);
    let mut named = Vec::new();
    for (condition, _) in conditions(store, mem, r) {
        named.push(match &condition.of {
            Some(id) => ids.find(store, mem, r, id),
            None => target,
        });
    }
    let mpath = node::children(mem, r).find(|r| tag(store, mem, *r).as_deref() == Some("mpath"));
    let path = mpath.and_then(|mpath| {
        let found = ids.by_href(store, mem, mpath, &href(store, mem, mpath)?);
        found.filter(|r| tag(store, mem, *r).as_deref() == Some("path"))
    });
    let value = |r: Option<Ref<Node>>| r.map_or(Value::NULL, Value::object);
    let is_other =
        item(mem, own, of::SVG) != value(svg) || item(mem, own, of::TARGET) != value(target);
    let named = row(mem, named.into_iter().map(value));
    if is_other {
        leaves(interpreter, mem, own);
    }
    for (at, v) in [
        (of::SVG, value(svg)),
        (of::TARGET, value(target)),
        (of::NAMED, named),
        (of::PATH, value(path)),
    ] {
        set_item(mem, own, at, v);
    }
    if is_other {
        let bits = item(mem, own, of::DIRTY).as_int().unwrap_or(0);
        set_item(mem, own, of::DIRTY, Value::int(bits | dirty::ENTERED));
    }
}

/// What the attributes of an element say of its time.
fn said(store: &Store, mem: &Mem, r: Ref<Node>) -> timing::Said {
    let of = |name: &str| attribute(store, mem, r, name);
    let clock = |name: &str| of(name).and_then(|text| time::clock(&text));
    let more = |name: &str| clock(name).filter(|time| *time > Time::ZERO);
    let repeat_count = of("repeatCount").and_then(|text| match text.trim() {
        "indefinite" => Some(f64::INFINITY),
        text => text.parse().ok().filter(|v| *v > 0.0 && f64::is_finite(*v)),
    });
    let conditions = conditions(store, mem, r);
    let is_open =
        |(of, is_begin): &(Condition, bool)| !is_begin && matches!(of.base, Base::Event(_));
    timing::Said {
        duration: more("dur").unwrap_or(Time::UNRESOLVED),
        repeat_duration: more("repeatDur").unwrap_or(Time::UNRESOLVED),
        repeat_count,
        least: clock("min").unwrap_or(Time::UNRESOLVED),
        most: clock("max").unwrap_or(Time::UNRESOLVED),
        restart: match of("restart").as_deref() {
            Some("never") => Restart::Never,
            Some("whenNotActive") => Restart::WhenNotActive,
            _ => Restart::Always,
        },
        freezes: of("fill").as_deref() == Some("freeze"),
        has_end: of("end").is_some(),
        has_open_end: conditions.iter().any(is_open),
    }
}

fn times(mem: &Mem, own: Value) -> Times {
    let cells = items(mem, own);
    let pairs = cells.chunks(2).map(|pair| {
        let origin = match pair[1].as_int() {
            Some(0) => Origin::Attribute,
            Some(1) => Origin::Script,
            _ => Origin::Other,
        };
        (time_of(pair[0]), origin)
    });
    pairs.collect()
}

impl Page {
    fn read(store: &Store, mem: &Mem, own: Value, of_clock: usize) -> Element {
        let r = node::of_value(item(mem, own, of::ELEMENT));
        let time = |at: u32| time_of(item(mem, own, at));
        let interval = |at: u32| Interval {
            begin: time(at),
            end: time(at + 1),
        };
        let mut element = Element::new(of_clock, said(store, mem, r));
        element.begins = times(mem, item(mem, own, of::BEGINS));
        element.ends = times(mem, item(mem, own, of::ENDS));
        (element.interval, element.before) = (interval(of::INTERVAL), interval(of::BEFORE));
        element.state = match item(mem, own, of::STATE).as_int() {
            Some(1) => State::Active,
            Some(2) => State::Frozen,
            _ => State::Inactive,
        };
        element.waits = item(mem, own, of::WAITS) == Value::TRUE;
        element.is_new = item(mem, own, of::IS_NEW) == Value::TRUE;
        element.repeat = item(mem, own, of::REPEAT).as_int().unwrap_or(0) as u32;
        element.next = time(of::NEXT);
        element
    }

    /// The page as it is now, with what came since it was read last.
    fn load(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Page {
        let store = interpreter.store;
        let mut page = Page {
            timeline: Timeline::default(),
            rows: Vec::new(),
            svgs: Vec::new(),
            clocks: Vec::new(),
            now: clock(interpreter, mem),
        };
        let Some(moving) = moving(interpreter, mem) else {
            return page;
        };
        let document = window::document(interpreter, mem);
        let count = Changes::count(mem, document);
        let timed = *mem.get(moving).timed;
        let mut rows: Vec<Value> = (0..timed.len()).filter_map(|i| timed.get(mem, i)).collect();
        let own = mem.get(moving);
        if own.seen != count.wrapping_add(1).max(1) || own.is_stale != 0 {
            let of = |mem: &Mem, own: Value| node::of_value(item(mem, own, of::ELEMENT));
            let is_there = |mem: &Mem, own: Value| {
                let r = of(mem, own);
                mem.get(r).owner() == document && node::is_connected(mem, r)
            };
            let gone = rows.iter().filter(|own| !is_there(mem, **own));
            let gone: Vec<Value> = gone.copied().collect();
            let key = platform::own_name(store, TIMED);
            for own in &gone {
                let r = of(mem, *own);
                leaves(interpreter, mem, *own);
                set_kept(interpreter, mem, r, key, Value::NULL);
            }
            rows.retain(|own| !gone.contains(own));
            let mut ids = Ids::default();
            for own in &rows {
                resolve(interpreter, mem, *own, &mut ids);
            }
            let is_new = |own: &Value| {
                let bits = item(mem, *own, of::DIRTY).as_int().unwrap_or(0);
                bits & dirty::ENTERED != 0
            };
            if rows.iter().any(is_new) {
                rows.sort_by(|a, b| {
                    let (a, b) = (of(mem, *a), of(mem, *b));
                    match shadow::precedes(mem, a, b) {
                        true => std::cmp::Ordering::Less,
                        false if a == b => std::cmp::Ordering::Equal,
                        false => std::cmp::Ordering::Greater,
                    }
                });
            }
            let timed = List::default().extend(mem, rows.iter().copied());
            mem.edit(moving).timed = timed;
        }
        rows.retain(|own| {
            let is_there = |at: u32| item(mem, *own, at) != Value::NULL;
            is_there(of::SVG) && is_there(of::TARGET)
        });
        page.rows = rows;
        for own in page.rows.clone() {
            let svg = node::of_value(item(mem, own, of::SVG));
            let at = page.clock_of(interpreter, mem, svg);
            let element = Page::read(store, mem, own, at);
            page.timeline.elements.push(element);
        }
        page.link(interpreter, mem);
        page.enter(interpreter, mem);
        page
    }

    /// The place of the clock of an `svg`.
    fn clock_of(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        svg: Ref<Node>,
    ) -> usize {
        if let Some(at) = self.svgs.iter().position(|r| *r == svg) {
            return at;
        }
        let own = clock_of(interpreter, mem, svg);
        self.svgs.push(svg);
        self.clocks.push(own);
        self.timeline.clocks.push(Clock {
            at: time_of(item(mem, own, on::AT)),
            is_started: item(mem, own, on::SINCE) != Value::NULL,
        });
        self.svgs.len() - 1
    }

    fn place(&self, mem: &Mem, r: Value) -> Option<usize> {
        self.rows
            .iter()
            .position(|own| item(mem, *own, of::ELEMENT) == r)
    }

    /// The conditions of the element at a place with what each names.
    fn named(&self, store: &Store, mem: &Mem, at: usize) -> Vec<(Condition, bool, Value)> {
        let own = self.rows[at];
        let r = node::of_value(item(mem, own, of::ELEMENT));
        let named = items(mem, item(mem, own, of::NAMED));
        let all = conditions(store, mem, r).into_iter().zip(named);
        all.map(|((of, is_begin), named)| (of, is_begin, named))
            .collect()
    }

    /// Has each know who goes by it.
    fn link(&mut self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
        let store = interpreter.store;
        let repeats = QName::plain(store.name("onrepeat"));
        for at in 0..self.rows.len() {
            for (condition, is_begin, named) in self.named(store, mem, at) {
                let by = match condition.base {
                    Base::Begin => By::Begin,
                    Base::End => By::End,
                    Base::Repeat(count) => By::Repeat(count),
                    Base::Event(_) => continue,
                };
                let Some(from) = self.place(mem, named) else {
                    continue;
                };
                let link = Link {
                    to: at,
                    is_begin,
                    by,
                    offset: condition.offset,
                };
                self.timeline.elements[from].links.push(link);
            }
        }
        for at in 0..self.rows.len() {
            // Whoever listens has a list, whatever it listens for.
            let r = node::of_value(item(mem, self.rows[at], of::ELEMENT));
            let links = &self.timeline.elements[at].links;
            let tells = links.iter().any(|link| matches!(link.by, By::Repeat(_)))
                || target::hears(interpreter, mem, r)
                || attributes::get(mem, r, repeats).is_some();
            self.timeline.elements[at].tells_repeats = tells;
        }
    }

    /// Has the timeline know what happened to its elements.
    fn enter(&mut self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
        let store = interpreter.store;
        let bits: Vec<i32> = self
            .rows
            .iter()
            .map(|own| item(mem, *own, of::DIRTY).as_int().unwrap_or(0))
            .collect();
        for clock in 0..self.clocks.len() {
            let all = self.timeline.elements.iter().zip(&bits);
            let mut own = all.filter(|(element, _)| element.of == clock);
            // One that comes to a clock with no other does not catch up with it.
            if own.all(|(_, bits)| bits & dirty::ENTERED != 0) {
                self.timeline.clocks[clock].at = self.elapsed(mem, clock);
            }
        }
        for (at, bits) in bits.into_iter().enumerate().filter(|(_, bits)| *bits != 0) {
            let own = self.rows[at];
            set_item(mem, own, of::DIRTY, Value::int(0));
            let r = node::of_value(item(mem, own, of::ELEMENT));
            for (name, bit) in [("begin", dirty::BEGIN), ("end", dirty::END)] {
                if bits & (bit | dirty::ENTERED) == 0 {
                    continue;
                }
                let text = attribute(store, mem, r, name);
                let element = &mut self.timeline.elements[at];
                let list = if bit == dirty::BEGIN {
                    &mut element.begins
                } else {
                    &mut element.ends
                };
                list.retain(|(_, from)| *from != Origin::Attribute);
                let said = time::Said::of(text.as_deref().unwrap_or_default());
                list.extend(said.times.into_iter().map(|time| (time, Origin::Attribute)));
                if bit == dirty::BEGIN
                    && text.is_none()
                    && bits & dirty::ENTERED != 0
                    && list.is_empty()
                {
                    list.push((Time::ZERO, Origin::Attribute));
                }
                list.sort_by_key(|(time, _)| *time);
                list.dedup();
            }
            if bits & dirty::ENTERED != 0 {
                self.timeline.enters(at);
            }
            if bits & (dirty::ENTERED | dirty::BEGIN | dirty::END) != 0 {
                for (condition, _, named) in self.named(store, mem, at) {
                    match condition.base {
                        Base::Event(kind) => listen(interpreter, mem, named, &kind),
                        _ => {
                            if let Some(from) = self.place(mem, named) {
                                self.timeline.joins(from, at);
                            }
                        }
                    }
                }
            }
            if bits & !dirty::ENTERED != 0 {
                self.timeline.elements[at].is_stale = true;
                self.timeline.changed(at);
            }
        }
    }

    /// SMILTimeContainer::Elapsed.
    fn elapsed(&self, mem: &Mem, clock: usize) -> Time {
        elapsed(mem, self.clocks[clock], self.now)
    }

    /// Brings each clock to the page's time, and begins those that did not run yet.
    fn advance(&mut self, interpreter: &Interpreter<'_>, mem: &mut Mem) {
        let is_loaded = tasks::is_loaded(interpreter, mem);
        for clock in 0..self.clocks.len() {
            let own = self.clocks[clock];
            if self.timeline.clocks[clock].is_started {
                let to = self.elapsed(mem, clock);
                self.timeline.advance(clock, to);
            } else if is_loaded {
                set_item(mem, own, on::SINCE, Value::number(self.now));
                self.timeline
                    .start(clock, time_of(item(mem, own, on::FROM)));
            }
        }
    }

    /// Keeps all of it, and has the events come that it told of.
    fn store(&mut self, interpreter: &Interpreter<'_>, mem: &mut Mem) {
        let put = |mem: &mut Mem, own: Value, at: u32, v: Value| {
            if item(mem, own, at) != v {
                set_item(mem, own, at, v);
            }
        };
        for (own, element) in self.rows.iter().zip(&self.timeline.elements) {
            for (at, time) in [
                (of::INTERVAL, element.interval.begin),
                (of::INTERVAL + 1, element.interval.end),
                (of::BEFORE, element.before.begin),
                (of::BEFORE + 1, element.before.end),
                (of::NEXT, element.next),
            ] {
                put(mem, *own, at, of_time(time));
            }
            put(mem, *own, of::STATE, Value::int(element.state as i32));
            put(mem, *own, of::WAITS, Value::boolean(element.waits));
            put(mem, *own, of::IS_NEW, Value::boolean(element.is_new));
            put(mem, *own, of::REPEAT, Value::number(element.repeat.into()));
            for (at, list) in [(of::BEGINS, &element.begins), (of::ENDS, &element.ends)] {
                if times(mem, item(mem, *own, at)) != *list {
                    let cells = list
                        .iter()
                        .flat_map(|(time, from)| [of_time(*time), Value::int(*from as i32)]);
                    let cells = row(mem, cells);
                    set_item(mem, *own, at, cells);
                }
            }
        }
        for (own, clock) in self.clocks.iter().zip(&self.timeline.clocks) {
            put(mem, *own, on::AT, of_time(clock.at));
        }
        for (at, event) in std::mem::take(&mut self.timeline.events) {
            let kinds: &[&str] = match event {
                Event::Begin => &["beginEvent"],
                Event::End => &["endEvent"],
                Event::Repeat => &["repeatEvent", "repeatn"],
            };
            for kind in kinds {
                tells(interpreter, mem, self.rows[at], kind);
            }
        }
    }

    /// SMILAnimationSandwich: what all of them together make of each target, the one that began last over the others.
    fn sandwiches(&self, store: &Store, mem: &Mem) -> Vec<(Ref<Node>, Shown)> {
        let mut all: Vec<(Time, usize)> = Vec::new();
        for (at, element) in self.timeline.elements.iter().enumerate() {
            let now = self.timeline.clocks[element.of].at;
            if self.timeline.clocks[element.of].is_started && element.contributes(now) {
                all.push((element.began(now), at));
            }
        }
        all.sort();
        let mut targets: Vec<(Ref<Node>, Shown)> = Vec::new();
        for (_, at) in all {
            let element = &self.timeline.elements[at];
            let progress = element.progress(self.timeline.clocks[element.of].at);
            let own = self.rows[at];
            let target = node::of_value(item(mem, own, of::TARGET));
            let Some(does) = saying(store, mem, own, progress, values::does) else {
                continue;
            };
            let place = targets.iter().position(|(r, _)| *r == target);
            let place = place.unwrap_or_else(|| {
                targets.push((target, Shown::default()));
                targets.len() - 1
            });
            let shown = &mut targets[place].1;
            match does {
                Does::Layers(layers) => shown.layers.extend(layers),
                Does::Attribute(name, change) => shown.change(store, mem, target, name, &change),
            }
        }
        targets
    }

    /// Has the targets be what the animations make of them, and the next frame come that something is due in.
    fn apply(&self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
        let store = interpreter.store;
        let Some(moving) = moving(interpreter, mem) else {
            return;
        };
        let shown = self.sandwiches(store, mem);
        let before = *mem.get(moving).shown;
        let before: Vec<Value> = (0..before.len())
            .filter_map(|i| before.get(mem, i))
            .collect();
        let targets: Vec<Value> = shown.iter().map(|(r, _)| Value::object(*r)).collect();
        let no_more = before.iter().filter(|r| !targets.contains(r));
        let no_more = no_more.map(|r| (node::of_value(*r), Shown::default()));
        for (r, shown) in no_more.chain(shown) {
            if shown != Shown::of(store, mem, r) {
                shown.keep(interpreter, mem, r);
                let before = Changes::count(mem, window::document(interpreter, mem));
                Changes::note(mem, r);
                rendering::has_moved(interpreter, mem, before);
            }
        }
        if before != targets {
            let targets = List::default().extend(mem, targets);
            mem.edit(moving).shown = targets;
        }
        let is_waiting = self.timeline.clocks.iter().any(|clock| !clock.is_started);
        let count = Changes::count(mem, window::document(interpreter, mem));
        let of = mem.edit(moving);
        (of.is_stale, of.seen) = (is_waiting.into(), count.wrapping_add(1).max(1));
        for (at, own) in self.clocks.iter().enumerate() {
            let next = self.timeline.next(at);
            let clock = self.timeline.clocks[at];
            let is_running = clock.is_started && item(mem, *own, on::IS_PAUSED) != Value::TRUE;
            if is_running && next.is_finite() {
                let due = self.now + next.less(clock.at).as_seconds().max(0.0) * 1000.0;
                rendering::ask_at(interpreter, mem, due);
            }
        }
    }

    fn finish(mut self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
        self.store(interpreter, mem);
        self.apply(interpreter, mem);
    }
}

/// What a target is by its animations: its attributes, and the layers of its style.
#[derive(Default, PartialEq)]
struct Shown {
    attributes: Vec<(String, String)>,
    layers: Vec<Layer>,
}

impl Shown {
    fn change(&mut self, store: &Store, mem: &Mem, r: Ref<Node>, name: String, change: &Change) {
        let own = self.attributes.iter().position(|(own, _)| *own == name);
        let base = match own {
            Some(at) => Some(self.attributes[at].1.clone()),
            None if name == "href" => href(store, mem, r),
            None => attribute(store, mem, r, &name),
        };
        let Some(text) = change.on(base.as_deref()) else {
            return;
        };
        match own {
            Some(at) => self.attributes[at].1 = text,
            None => self.attributes.push((name, text)),
        }
    }

    fn of(store: &Store, mem: &Mem, r: Ref<Node>) -> Shown {
        let whole = |v: Value| text::whole(store, mem, v).to_string();
        let all = renderer_js::property::kept(store, mem, r, attributes::animated_key(store));
        let all = all.map_or(Vec::new(), |all| items(mem, all));
        let attributes = all.chunks(2).map(|pair| (whole(pair[0]), whole(pair[1])));
        Shown {
            attributes: attributes.collect(),
            layers: layers(store, mem, r),
        }
    }

    fn keep(self, interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
        let store = interpreter.store;
        let mut cells = Vec::new();
        for (name, text) in &self.attributes {
            cells.extend([Value::name(store.name(name).0), text::of_str(mem, text)]);
        }
        let mut layers = Vec::new();
        for layer in self.layers {
            let longhand = layer.longhand().expect("only longhands move here");
            let mut text = |text: Option<Text>| {
                text.map_or(Value::NULL, |text| text::of_str(mem, &text.to_string()))
            };
            let adds = layer.composites[0] == Composite::Add;
            layers.extend([
                Value::int(longhand.into()),
                text(layer.from),
                text(layer.to),
                Value::boolean(adds),
                Value::number(layer.share),
            ]);
        }
        let own = platform::own_name(store, LAYERS);
        for (key, cells) in [(attributes::animated_key(store), cells), (own, layers)] {
            let is_kept = renderer_js::property::kept(store, mem, r, key).is_some();
            if is_kept {
                interpreter.delete(mem, r, Key::Name(key));
            }
            if !cells.is_empty() {
                let cells = row(mem, cells);
                platform::keep(interpreter, mem, r, key, cells);
            }
        }
    }
}

/// What the animations make of an element's style: they stand below those of a style and of a script.
pub fn layers(store: &Store, mem: &Mem, r: Ref<Node>) -> Vec<Layer> {
    if mem.get(r).name().space() != Space::Svg {
        return Vec::new();
    }
    let cells = kept(store, mem, r, LAYERS).map_or(Vec::new(), |own| items(mem, own));
    let all = cells.chunks(EACH).map(|of| {
        let text = |v: Value| (v != Value::NULL).then(|| text::whole(store, mem, v));
        let composite = match of[3] {
            Value::TRUE => Composite::Add,
            _ => Composite::Replace,
        };
        Layer {
            of: Of::Property(Property(of[0].as_int().expect("a longhand") as u16)),
            from: text(of[1]),
            to: text(of[2]),
            composites: [composite; 2],
            share: of[4].as_number().expect("a number"),
            is_transition: false,
        }
    });
    all.collect()
}

/// The clock of an `svg`, which is made when somebody asks for it first.
fn clock_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, svg: Ref<Node>) -> Value {
    if let Some(own) = kept(interpreter.store, mem, svg, CLOCK) {
        return own;
    }
    let own = row(
        mem,
        [Value::int(0), Value::int(0), Value::NULL, Value::FALSE],
    );
    let key = platform::own_name(interpreter.store, CLOCK);
    platform::keep(interpreter, mem, svg, key, own);
    own
}

fn elapsed(mem: &Mem, own: Value, now: f64) -> Time {
    let since = item(mem, own, on::SINCE).as_number();
    let from = time_of(item(mem, own, on::FROM));
    match since {
        None => Time::ZERO,
        Some(_) if item(mem, own, on::IS_PAUSED) == Value::TRUE => from,
        Some(since) => from.plus(Time::seconds(((now - since) / 1000.0).max(0.0))),
    }
}

/// What the attributes of the element of a row say its values are, so far in them.
fn saying<T>(
    store: &Store,
    mem: &Mem,
    own: Value,
    at: Progress,
    of: impl Fn(&values::Said<'_>) -> T,
) -> T {
    let r = node::of_value(item(mem, own, of::ELEMENT));
    let path = item(mem, own, of::PATH).as_object();
    of(&values::Said {
        tag: &tag(store, mem, r).expect("an element of a drawing"),
        attribute: &|name| attribute(store, mem, r, name),
        path: path.map(|path| attribute(store, mem, path, "d").unwrap_or_default()),
        share: at.share,
        repeat: at.repeat,
    })
}

/// The rows of the elements.
pub fn rows(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Value> {
    let timed = moving(interpreter, mem).map_or(Cells::default(), |all| *mem.get(all).timed);
    (0..timed.len()).filter_map(|i| timed.get(mem, i)).collect()
}

/// What the element of a row animates, and the `svg` whose clock it goes by.
pub fn animated(mem: &Mem, own: Value) -> Option<[Ref<Node>; 2]> {
    let [target, svg] = [of::TARGET, of::SVG].map(|at| item(mem, own, at));
    let is_there = target != Value::NULL && svg != Value::NULL;
    is_there.then(|| [target, svg].map(node::of_value))
}

/// How many milliseconds from now on the element of a row makes something else of its target, within its interval: the page has a frame at
/// its ends. None where it does not.
pub fn changes(interpreter: &Interpreter<'_>, mem: &Mem, own: Value) -> Option<f64> {
    let store = interpreter.store;
    let [_, svg] = animated(mem, own)?;
    let of_clock = kept(store, mem, svg, CLOCK)?;
    let is_running = item(mem, of_clock, on::SINCE) != Value::NULL
        && item(mem, of_clock, on::IS_PAUSED) != Value::TRUE;
    let element = Page::read(store, mem, own, 0);
    let now = elapsed(mem, of_clock, clock(interpreter, mem));
    let simple = element.simple();
    let is_moving = is_running
        && element.state == State::Active
        && element.interval.has(now)
        && simple.is_finite()
        && simple > Time::ZERO
        && now <= element.interval.begin.plus(element.repeating());
    if !is_moving {
        return None;
    }
    let progress = element.progress(now);
    let stands = saying(store, mem, own, progress, values::stands)?;
    Some(stands * simple.as_seconds() * 1000.0)
}

/// Before a style is asked, and in a frame: all of it is brought to the page's time.
pub fn update(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let is_any =
        |all: Ref<Moving>| !mem.get(all).timed.is_empty() || !mem.get(all).shown.is_empty();
    if !moving(interpreter, mem).is_some_and(is_any) {
        return;
    }
    let mut page = Page::load(interpreter, mem);
    page.advance(interpreter, mem);
    page.finish(interpreter, mem);
}

/// What `update` costs, by how much there is of it.
pub fn cost(interpreter: &Interpreter<'_>, mem: &Mem) -> u64 {
    const EACH: u64 = 256;
    let count = moving(interpreter, mem).map_or(0, |all| mem.get(all).timed.len());
    u64::from(count) * EACH
}

/// SVGSMILElement::Condition::ConnectEventBase. One that no condition is of any longer hears its event and does nothing.
fn listen(interpreter: &mut Interpreter<'_>, mem: &mut Mem, target: Value, kind: &str) {
    let Some(target) = target.as_object() else {
        return;
    };
    let document = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "animation listener");
    let function = kept(interpreter.store, mem, document, "animation listener");
    let function = function.unwrap_or_else(|| {
        let number = web(interpreter.store).animates;
        let function = Value::object(interpreter.native(mem, number, Value::HOLE));
        platform::keep(interpreter, mem, document, key, function);
        function
    });
    let kind = interpreter.store.name(kind);
    target::listen(interpreter, mem, target, kind, function);
}

/// ConditionEventListener::Invoke: the function that hears events that animations begin or end by.
pub fn heard(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let event = call.argument(0).as_object().expect("an event");
    let of = call.mem.get(crate::event::of(call.mem, event));
    let (kind, target) = (of.kind, of.current);
    let kind = Name(kind.as_name().expect("a type is a name"));
    let kind = call.interpreter.store.text(kind).to_string();
    let mut page = Page::load(call.interpreter, call.mem);
    let mut has = false;
    for at in 0..page.rows.len() {
        for (condition, is_begin, named) in page.named(call.interpreter.store, call.mem, at) {
            if named == target && condition.base == Base::Event(kind.clone()) {
                let now = page.elapsed(call.mem, page.timeline.elements[at].of);
                let time = now.plus(condition.offset);
                page.timeline.give(at, is_begin, time, Origin::Other);
                has = true;
            }
        }
    }
    page.store(call.interpreter, call.mem);
    if has {
        is_stale(call.interpreter, call.mem);
    }
    Ok(Value::UNDEFINED)
}

/// The animation that a link of a drawing names.
pub fn named(store: &Store, mem: &Mem, link: Ref<Node>, address: Value) -> Option<Ref<Node>> {
    if mem.get(link).name().space() != Space::Svg {
        return None;
    }
    let address = text::whole(store, mem, address).to_string();
    let found = Ids::default().by_href(store, mem, link, &address)?;
    is_one(store, mem, found).then_some(found)
}

/// SVGSMILElement::BeginByLinkActivation.
pub fn begins_by_link(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    members::give(interpreter, mem, r, true, 0.0, Origin::Other);
}

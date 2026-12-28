//! Selection API §3 `modify()` and the caret of a person's: the places at which a caret may stand, as Blink's VisiblePosition has them. A
//! `Flow` is what is seen between two edges of blocks, over all inline boxes, with one place for each two characters that stand side by
//! side: the end of the first of them, in whose text or behind whose box that is.
//!
//! Residual. Not covered: a first letter that floats, whose own places are those behind it; and a text beside a float, which Chrome 159
//! reads on over it. The next diff builds: the letter's lines as a run of its own, and floats beside the flow. Absence shows as: a caret
//! that goes by the first letter of an article in one step.

mod shape;

use crate::caret::Caret;
use crate::fragment::{Line, Piece, Shows};
use crate::justify::widened;
use crate::place::{Advances, Laid, Lined, text_places};
use crate::style::{BoxStyle, Outer, word};
use crate::tree::{Content, Inline, Item, OBJECT};
use renderer_base::hash::Seeded;
use renderer_dom::node::Node;
use renderer_dom::ranges::{index, length};
use renderer_dom::{Kind, QName, Tree, shadow};
use renderer_heap::Ref;
use std::collections::HashMap;
use std::ops::Range;
use unicode::segment::{self, Segment};

pub use shape::{Shape, Within};

const LINE_FEED: u16 = 0x0A;
const SPACE: u16 = 0x20;

/// Where a caret stands: DOM §5.2 "boundary point", or before a unit of the value of a field, which has no nodes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Tree(Caret),
    Field(Ref<Node>, u32),
}

impl Place {
    pub fn node(self) -> Ref<Node> {
        match self {
            Place::Tree((r, _)) | Place::Field(r, _) => r,
        }
    }
}

/// Between which nodes of the flat tree the walk is.
#[derive(Clone, Copy)]
enum Cursor {
    Before(Ref<Node>),
    Behind(Ref<Node>),
    /// In one that has nothing in it.
    In(Ref<Node>),
}

/// What an element is to a caret.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// Nothing of it is seen, or it cannot be selected.
    Nothing,
    Off,
    /// One thing, with what is in it, be it a block of its own.
    One(bool),
    Break,
    /// The caret goes into it, and it may be a block.
    Inside(bool),
    /// So, and stands before it and behind it as well.
    Table,
}

enum Of {
    /// With the unit of its lines that each of its own is.
    Text(Ref<Node>, Vec<u32>),
    Box(Ref<Node>),
    Field(Ref<Node>),
    /// A place beside a table, with nothing.
    Edge(Caret),
}

struct Run<'a> {
    of: Of,
    /// The first of its units in the flow.
    start: u32,
    count: u32,
    /// The lines that it is in, and between which of their units it is. A box is of one unit here, however many it has there.
    lines: Option<(&'a Inline, [u32; 2])>,
    /// What lies before it cannot be selected, so each side of that is a place.
    is_beyond: bool,
    /// The space at its end is not shown.
    is_cut: bool,
    /// It is a block of its own, or a place beside one.
    is_apart: bool,
    /// `IsOne` says so of it: a text behind it has the place between them.
    is_shut: bool,
}

impl Run<'_> {
    /// The unit of its lines that one of the flow is, which is of it or right behind it.
    fn in_lines(&self, at: u32) -> Option<u32> {
        let (_, [first, last]) = self.lines?;
        Some(match self.of {
            Of::Box(_) if at > self.start => last,
            _ => first + (at - self.start),
        })
    }

    fn node(&self) -> Ref<Node> {
        match self.of {
            Of::Text(r, _) | Of::Box(r) | Of::Field(r) | Of::Edge((r, _)) => r,
        }
    }

    /// The place before a unit of it, or behind the one before that.
    fn place(&self, laid: Laid<'_>, unit: u32, is_behind: bool) -> Place {
        match &self.of {
            Of::Text(r, places) => {
                let unit = places[0] + unit - u32::from(is_behind);
                let next = places.partition_point(|at| *at <= unit) as u32;
                Place::Tree((*r, next - u32::from(!is_behind)))
            }
            Of::Box(r) => Place::Tree((laid.mem.get(*r).parent(), index(laid.mem, *r) + unit)),
            Of::Field(r) => Place::Field(*r, unit),
            Of::Edge(at) => Place::Tree(*at),
        }
    }
}

/// A place in a flow, before the unit `at`.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub at: u32,
    pub place: Place,
}

pub struct Flow<'a> {
    runs: Vec<Run<'a>>,
    /// The text, in which a box is an `OBJECT` and what ends a line a line feed.
    pub units: Vec<u16>,
    pub stops: Vec<Stop>,
    /// Where the walk goes on, unless it is at the end.
    before: Option<Cursor>,
    behind: Option<Cursor>,
}

impl Flow<'_> {
    /// Where a walk goes on behind it, for `Walk::flow_from`, or none at the end.
    pub fn behind(&self) -> Option<(u32, Ref<Node>)> {
        Some(match self.behind? {
            Cursor::Before(r) => (0, r),
            Cursor::Behind(r) => (1, r),
            Cursor::In(r) => (2, r),
        })
    }

    /// The box that this unit stands for, if it is one.
    pub fn boxed(&self, unit: u32) -> Option<Ref<Node>> {
        let next = self.runs.partition_point(|run| run.start <= unit);
        match self.runs[..next].iter().rev().find(|run| run.count > 0)?.of {
            Of::Box(r) => Some(r),
            _ => None,
        }
    }

    /// The texts that some units are of, with which units of each those are.
    pub fn nodes(&self, laid: Laid<'_>, [from, to]: [u32; 2]) -> Vec<(Ref<Node>, [u32; 2])> {
        let parts = self.runs.iter().filter_map(|run| {
            let first = from.max(run.start);
            let last = to.min(run.start + run.count);
            let Of::Text(r, _) = &run.of else {
                return None;
            };
            let at = |unit: u32, is_behind| match run.place(laid, unit - run.start, is_behind) {
                Place::Tree((_, at)) | Place::Field(_, at) => at,
            };
            (first < last).then(|| (*r, [at(first, false), at(last, true)]))
        });
        parts.collect()
    }
}

/// A text or a box that lies between two places.
pub struct Between<'a> {
    /// The element that a text is in, or whose box it is.
    pub of: Ref<Node>,
    /// The units of its lines that are its own there, for a text and for a field.
    pub lines: Option<(&'a Inline, [u32; 2])>,
    /// It is the last of its block, and the other place is behind that.
    pub goes_on: bool,
}

/// A line of a flow, by the lines that it is one of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Row {
    inline: *const Inline,
    column: usize,
    line: usize,
}

/// Where the ends of the segments of a text are, its beginning too.
pub fn segments(units: &[u16], kind: segment::Kind) -> Vec<u32> {
    let mut all = vec![0];
    let mut from = 0;
    while from < units.len() {
        let mut segment = Segment::new(kind, false);
        let mut end = None;
        for c in char::decode_utf16(units[from..].iter().copied()) {
            let c = c.map_or_else(|half| half.unpaired_surrogate().into(), u32::from);
            // Residual. Not covered: the words of a language that has no spaces, each of whose letters is one here. The next diff builds: ICU's
            // dictionaries, for Intl.Segmenter too. Absence shows as: a double click that chooses one letter of a Chinese word.
            end = segment.push(c).unwrap_or(Some(segment.end()));
            if end.is_some() {
                break;
            }
        }
        from += end.unwrap_or(segment.end()) as usize;
        all.push(from as u32);
    }
    all
}

/// Whether an element is one thing to the caret, whatever is in it.
pub type IsOne = fn(Laid<'_>, Ref<Node>) -> bool;

/// Goes over what is seen of a document, or of what is in one element.
pub struct Walk<'a> {
    pub laid: Laid<'a>,
    root: Ref<Node>,
    is_one: IsOne,
    seen: HashMap<Ref<Node>, Seen, Seeded>,
    /// The first unit of each of the items of some lines.
    items: HashMap<*const Inline, Vec<u32>, Seeded>,
    lined: HashMap<Ref<Node>, Vec<Lined<'a>>, Seeded>,
    /// What cannot be selected counts as well.
    is_all: bool,
    /// How many nodes it came by.
    pub work: u64,
}

impl<'a> Walk<'a> {
    pub fn new(laid: Laid<'a>, root: Ref<Node>) -> Walk<'a> {
        Walk {
            laid,
            root,
            is_one: |_, _| false,
            seen: HashMap::default(),
            items: HashMap::default(),
            lined: HashMap::default(),
            is_all: false,
            work: 0,
        }
    }

    /// The same in an element, some of whose own are one thing each.
    pub fn within(laid: Laid<'a>, root: Ref<Node>, is_one: IsOne) -> Walk<'a> {
        Walk {
            is_one,
            ..Walk::new(laid, root)
        }
    }

    /// The same over all that is seen, whether it can be selected or not.
    pub fn over_all(laid: Laid<'a>, root: Ref<Node>) -> Walk<'a> {
        Walk {
            is_all: true,
            ..Walk::new(laid, root)
        }
    }

    fn is(&self, r: Ref<Node>, names: &[&str]) -> bool {
        let store = self.laid.store;
        let own = self.laid.mem.get(r).name();
        names
            .iter()
            .any(|name| own == QName::html(store.name(name)))
    }

    /// css-ui-4 §6.1 Controlling content selection: whether the used value of an element's `user-select` is `none`.
    fn is_off(&self, r: Ref<Node>) -> bool {
        let laid = self.laid;
        !self.is_all && word(&(laid.style)(r), "user-select") == "none"
    }

    fn seen(&mut self, r: Ref<Node>) -> Seen {
        if let Some(seen) = self.seen.get(&r) {
            return *seen;
        }
        self.work += 1;
        let seen = self.look(r);
        self.seen.insert(r, seen);
        seen
    }

    fn look(&self, r: Ref<Node>) -> Seen {
        const LEAVES: [&str; 13] = [
            "input", "textarea", "select", "meter", "progress", "img", "iframe", "canvas", "video",
            "audio", "object", "embed", "hr",
        ];
        let (laid, mem) = (self.laid, self.laid.mem);
        let is_visible = |r| word(&(laid.style)(r), "visibility") == "visible";
        if mem.get(r).is_a(Kind::Document) {
            return Seen::Inside(true);
        }
        if mem.get(r).is_a(Kind::Text) {
            let around = shadow::flat_parent(laid.store, mem, r);
            return match around {
                Some(around) if laid.boxes.items(r).is_some() && is_visible(around) => {
                    match self.is_off(around) {
                        true => Seen::Off,
                        false => Seen::One(false),
                    }
                }
                _ => Seen::Nothing,
            };
        }
        if !mem.get(r).is_a(Kind::Element) {
            return Seen::Nothing;
        }
        let style = BoxStyle::of(&(laid.style)(r));
        match style.outer {
            Outer::None => return Seen::Nothing,
            Outer::Contents => return Seen::Inside(false),
            _ => {}
        }
        if self.is(r, &["br"]) {
            return match laid.boxes.items(r) {
                Some(_) if self.is_off(r) => Seen::Off,
                Some(_) if is_visible(r) => Seen::Break,
                _ => Seen::Nothing,
            };
        }
        if !laid.is_shown(r) {
            return Seen::Nothing;
        }
        let own = laid.own(r);
        let is_apart = own.as_ref().is_some_and(|own| {
            own.style.outer != Outer::Inline
                || own.style.is_floating()
                || own.style.is_out_of_flow()
        });
        let content = own.map(|own| laid.content(own.id, own.fragment));
        let is_one = matches!(content, Some(Content::Replaced(..)))
            || self.is(r, &LEAVES)
            || (self.is_one)(laid, r);
        match content {
            _ if is_one && self.is_off(r) => Seen::Off,
            _ if is_one && !is_visible(r) => Seen::Nothing,
            _ if is_one => Seen::One(is_apart),
            Some(Content::Table(_)) => Seen::Table,
            _ => Seen::Inside(is_apart),
        }
    }

    /// The node beside one in the flat tree, if both have one parent there.
    fn beside(&self, r: Ref<Node>, is_on: bool) -> Option<Ref<Node>> {
        let (store, mem) = (self.laid.store, self.laid.mem);
        let around = shadow::flat_parent(store, mem, r)?;
        let own = mem.get(r);
        if own.parent() == around || !mem.get(own.parent()).is_a(Kind::Element) {
            return if is_on { own.next() } else { own.previous() }.some();
        }
        let all: Vec<Ref<Node>> = shadow::flat_children(store, mem, around).collect();
        let at = all.iter().position(|of| *of == r)?;
        if is_on {
            all.get(at + 1).copied()
        } else {
            all[..at].last().copied()
        }
    }

    fn child(&self, r: Ref<Node>, is_on: bool) -> Option<Ref<Node>> {
        let mut all = shadow::flat_children(self.laid.store, self.laid.mem, r);
        if is_on { all.next() } else { all.last() }
    }

    /// Goes on by one, and says over what: into an element, out of it, or by one as a whole.
    fn step(&mut self, at: Cursor, is_on: bool) -> Option<(Ref<Node>, bool, Cursor)> {
        let (r, is_at) = match (at, is_on) {
            (Cursor::Before(r), true) | (Cursor::Behind(r), false) => (r, true),
            (Cursor::Before(r) | Cursor::Behind(r), _) => (r, false),
            (Cursor::In(r), _) => return Some((r, false, beyond(r, is_on))),
        };
        let r = if is_at {
            r
        } else if r == self.root {
            return None;
        } else if let Some(next) = self.beside(r, is_on) {
            next
        } else {
            let around = shadow::flat_parent(self.laid.store, self.laid.mem, r)?;
            return Some((around, false, beyond(around, is_on)));
        };
        let is_in = matches!(self.seen(r), Seen::Inside(_) | Seen::Table);
        let to = match self.child(r, is_on).filter(|_| is_in) {
            Some(child) => ahead(child, is_on),
            None if is_in => Cursor::In(r),
            None => beyond(r, is_on),
        };
        Some((r, true, to))
    }

    /// The runs from a place to the edge of the block, in the order in which they were met, and where the walk is then. `stays`: not over the
    /// edge of one before the first. With where it was before the first.
    fn gather(
        &mut self,
        mut at: Cursor,
        is_on: bool,
        stays: bool,
    ) -> (Vec<Run<'a>>, Option<Cursor>, Option<Cursor>) {
        let mut first = None;
        let mut runs: Vec<Run<'a>> = Vec::new();
        let mut is_beyond = false;
        while let Some((r, enters, to)) = self.step(at, is_on) {
            let seen = self.seen(r);
            let ends = match seen {
                Seen::Inside(is_apart) | Seen::One(is_apart) => is_apart,
                Seen::Table => true,
                Seen::Nothing | Seen::Off | Seen::Break => false,
            };
            if ends && (!runs.is_empty() || stays && matches!(seen, Seen::Inside(_))) {
                return (runs, first, Some(at));
            }
            let last = std::mem::replace(&mut at, to);
            let run = match seen {
                Seen::Table => {
                    let index = index(self.laid.mem, r);
                    let is_behind = enters != is_on;
                    let of =
                        Of::Edge((self.laid.mem.get(r).parent(), index + u32::from(is_behind)));
                    Some(Run {
                        of,
                        start: 0,
                        count: 0,
                        lines: None,
                        is_beyond: false,
                        is_cut: false,
                        is_apart: false,
                        is_shut: false,
                    })
                }
                Seen::Inside(_) | Seen::Nothing => None,
                Seen::Off => {
                    is_beyond = true;
                    if !is_on && let Some(last) = runs.last_mut() {
                        last.is_beyond = true;
                    }
                    None
                }
                Seen::One(_) | Seen::Break => self.run(r),
            };
            if ends && run.is_none() {
                is_beyond = false;
                continue;
            }
            let Some(mut run) = run else {
                continue;
            };
            run.is_beyond = is_beyond && is_on;
            is_beyond = false;
            run.is_apart = ends;
            first = first.or(Some(last));
            runs.push(run);
            if ends {
                return (runs, first, Some(at));
            }
        }
        (runs, first, None)
    }

    fn run(&mut self, r: Ref<Node>) -> Option<Run<'a>> {
        let laid = self.laid;
        let lined = self.lined(r).first().copied();
        if laid.mem.get(r).is_a(Kind::Text) {
            let inline = lined?.inline;
            let places = text_places(laid, r, inline, laid.boxes.items(r)?)?;
            let (first, last) = (places[0], *places.last()?);
            // What the end of a line took is in no piece.
            let is_shown = |piece: &Piece| match piece.shows {
                Shows::Text(from, to) => (from..to).contains(&(last - 1)),
                _ => false,
            };
            let mut lines = self.lined(r).iter().flat_map(|lined| lined.lines);
            let is_cut = last > first && !lines.any(|line| line.pieces.iter().any(is_shown));
            return (first < last).then(|| Run {
                of: Of::Text(r, places),
                start: 0,
                count: last - first,
                lines: Some((inline, [first, last])),
                is_beyond: false,
                is_cut,
                is_apart: false,
                is_shut: false,
            });
        }
        let lines = lined.and_then(|lined| {
            let items = laid.boxes.items(r)?;
            let units = [items.start, items.end].map(|item| self.unit_of(lined.inline, item));
            Some((lined.inline, units))
        });
        Some(Run {
            of: Of::Box(r),
            start: 0,
            count: 1,
            lines,
            is_beyond: false,
            is_cut: false,
            is_apart: false,
            is_shut: (self.is_one)(laid, r),
        })
    }

    /// The unit of its lines that an item begins at, or behind the last.
    fn unit_of(&mut self, inline: &'a Inline, item: u32) -> u32 {
        let all = self.items.entry(inline).or_insert_with(|| {
            let mut at = 0;
            let next = |item: &Item| {
                let own = at;
                at = match item {
                    Item::Text(_, end, _) => *end,
                    Item::Open(..) | Item::Close | Item::Aside(_) => at,
                    Item::Atomic(_) | Item::Block(_) | Item::Break(_) | Item::Mark(..) => at + 1,
                };
                own
            };
            inline.items.iter().map(next).collect()
        });
        let behind = inline.units.len() as u32;
        all.get(item as usize).copied().unwrap_or(behind)
    }

    fn lined(&mut self, r: Ref<Node>) -> &[Lined<'a>] {
        let laid = self.laid;
        self.lined.entry(r).or_insert_with(|| laid.lined(r))
    }

    /// The flow of these runs, whose text and places are to be made.
    fn made(
        &self,
        mut runs: Vec<Run<'a>>,
        before: Option<Cursor>,
        behind: Option<Cursor>,
    ) -> Flow<'a> {
        let mut units: Vec<u16> = Vec::new();
        for run in &mut runs {
            run.start = units.len() as u32;
            match (&run.of, run.lines) {
                (Of::Text(..) | Of::Field(_), Some((inline, [first, _]))) => {
                    units.extend(&inline.units[first as usize..(first + run.count) as usize]);
                }
                (Of::Box(r), _) if self.is(*r, &["br"]) => units.push(LINE_FEED),
                (Of::Box(_), _) => units.push(OBJECT),
                _ => {}
            }
        }
        let mut flow = Flow {
            runs,
            units,
            stops: Vec::new(),
            before,
            behind,
        };
        flow.stops = flow.find_stops(self.laid);
        flow
    }

    /// The flow around a place, and which of its places that is.
    pub fn around(&mut self, place: Place) -> Option<(Flow<'a>, usize)> {
        let (at, own) = match place {
            Place::Field(field, unit) => {
                let flow = self.field(field)?;
                let at = flow.stops.partition_point(|stop| stop.at <= unit);
                return Some((flow, at.saturating_sub(1)));
            }
            Place::Tree(at) => self.settle(at),
        };
        let (mut before, _, mut start) = self.gather(at, false, true);
        let (mut behind, _, mut end) = self.gather(at, true, true);
        let is_edge = |runs: &[Run<'_>]| runs.first().is_some_and(|run| run.is_apart);
        if is_edge(&before) && own.is_some() {
            (before, start) = (Vec::new(), Some(at));
        }
        if is_edge(&before) || is_edge(&behind) && !before.is_empty() {
            (behind, end) = (Vec::new(), Some(at));
        }
        if let Some(first) = behind.first_mut().filter(|_| self.is_beyond(at)) {
            first.is_beyond = true;
        }
        before.reverse();
        let is_empty = before.is_empty() && behind.is_empty();
        let count: u32 = before.iter().map(|run| run.count).sum();
        let units = match (behind.first().map(|run| &run.of), own) {
            (Some(Of::Text(r, places)), Some((of, offset))) if *r == of => {
                places[(offset as usize).min(places.len() - 1)] - places[0]
            }
            _ => 0,
        };
        before.extend(behind);
        if !is_empty {
            let flow = self.made(before, start, end);
            if !flow.stops.is_empty() {
                let mut at = flow.stop_at(count + units);
                // Of the two beside what cannot be selected it is the one in its own text.
                let is_twin = |at: usize| flow.stops[at - 1].at == flow.stops[at].at;
                if at > 0 && is_twin(at) && flow.stops[at - 1].place.node() == place.node() {
                    at -= 1;
                }
                return Some((flow, at));
            }
        }
        // The nearest in the block that the place is in, the one behind it first.
        let mut around = std::iter::successors(Some(place.node()), |r| {
            shadow::around(self.laid.store, self.laid.mem, *r)
        });
        let block = around.find(|r| matches!(self.seen(*r), Seen::Inside(true) | Seen::Table));
        let next = self.beyond(at, true);
        let is_in = |flow: &Flow<'_>, walk: &Walk<'_>| {
            block.is_none_or(|block| flow.is_in(walk.laid, block))
        };
        if let Some(flow) = next.filter(|flow| is_in(flow, self)) {
            return Some((flow, 0));
        }
        let last = self.beyond(at, false);
        match last.filter(|flow| is_in(flow, self)) {
            Some(flow) => {
                let last = flow.stops.len() - 1;
                Some((flow, last))
            }
            None => {
                let next = self.beyond(at, true).map(|flow| (flow, 0));
                next.or_else(|| {
                    let flow = self.beyond(at, false)?;
                    let last = flow.stops.len() - 1;
                    Some((flow, last))
                })
            }
        }
    }

    /// Whether what cannot be selected lies right before a place.
    fn is_beyond(&mut self, mut at: Cursor) -> bool {
        while let Some((r, _, to)) = self.step(at, false) {
            match self.seen(r) {
                Seen::Nothing | Seen::Inside(false) => at = to,
                seen => return seen == Seen::Off,
            }
        }
        false
    }

    /// The flow behind a place, or before it, that has one.
    fn beyond(&mut self, mut at: Cursor, is_on: bool) -> Option<Flow<'a>> {
        loop {
            let (mut runs, first, end) = self.gather(at, is_on, false);
            if !runs.is_empty() {
                let (before, behind) = if is_on { (first, end) } else { (end, first) };
                if !is_on {
                    runs.reverse();
                }
                let flow = self.made(runs, before, behind);
                if !flow.stops.is_empty() {
                    return Some(flow);
                }
            }
            at = end?;
        }
    }

    /// The first flow from where `Flow::behind` says.
    pub fn flow_from(&mut self, (way, r): (u32, Ref<Node>)) -> Option<Flow<'a>> {
        let at = match way {
            0 => Cursor::Before(r),
            1 => Cursor::Behind(r),
            _ => Cursor::In(r),
        };
        self.beyond(at, true)
    }

    /// The flow beside another, or none behind the last. That of a field has none.
    pub fn next(&mut self, flow: &Flow<'a>, is_on: bool) -> Option<Flow<'a>> {
        let at = if is_on { flow.behind } else { flow.before };
        self.beyond(at?, is_on)
    }

    /// What lies between two places, the first in the tree's order.
    pub fn between(&mut self, [start, end]: [Place; 2]) -> Vec<Between<'a>> {
        let mut all = Vec::new();
        let Some(((mut flow, first), (last_flow, last))) = self.around(start).zip(self.around(end))
        else {
            return all;
        };
        let (mut from, to) = (flow.stops[first].at, last_flow.stops[last].at);
        let begins = |flow: &Flow<'_>| flow.runs.first().map(Run::node);
        loop {
            let is_last = begins(&flow) == begins(&last_flow);
            let to = if is_last { to } else { flow.units.len() as u32 };
            let count = flow.runs.len();
            for (i, run) in flow.runs.iter().enumerate() {
                let [first, last] = [from.max(run.start), to.min(run.start + run.count)];
                if first >= last {
                    continue;
                }
                let node = run.node();
                let goes_on = !is_last && i + 1 == count;
                let of = match run.of {
                    Of::Text(..) => shadow::flat_parent(self.laid.store, self.laid.mem, node),
                    _ => Some(node),
                };
                let (Some(of), Of::Text(..) | Of::Box(_) | Of::Field(_)) = (of, &run.of) else {
                    continue;
                };
                let is_box = matches!(run.of, Of::Box(_)) && !self.is(node, &["br"]);
                let inner = self.laid.field_lines(node).filter(|_| is_box);
                let lines = match (inner, run.lines) {
                    (Some(inner), _) => Some((inner.inline, [0, inner.inline.units.len() as u32])),
                    (None, Some((inline, [unit, _]))) if !is_box => {
                        Some((inline, [first, last].map(|at| unit + at - run.start)))
                    }
                    _ => None,
                };
                all.push(Between { of, lines, goes_on });
            }
            if is_last {
                return all;
            }
            match self.next(&flow, true) {
                Some(next) => (flow, from) = (next, 0),
                None => return all,
            }
        }
    }

    /// The first flow, or the last.
    pub fn end(&mut self, is_on: bool) -> Option<Flow<'a>> {
        let root = self.root;
        let at = self.child(root, !is_on)?;
        self.beyond(ahead(at, !is_on), !is_on)
    }

    /// The text of a field.
    fn field(&mut self, field: Ref<Node>) -> Option<Flow<'a>> {
        let lined = self.laid.field_lines(field)?;
        self.lined.insert(field, vec![lined]);
        let count = lined.inline.units.len() as u32;
        let run = Run {
            of: Of::Field(field),
            start: 0,
            count,
            lines: Some((lined.inline, [0, count])),
            is_beyond: false,
            is_cut: false,
            is_apart: false,
            is_shut: false,
        };
        Some(self.made(vec![run], None, None))
    }

    /// Where the walk is at a place of the tree, and the text and the offset, for one in a text.
    fn settle(&mut self, (r, offset): Caret) -> (Cursor, Option<Caret>) {
        let (store, mem) = (self.laid.store, self.laid.mem);
        // What an element shows as one, or not at all, holds the place as a whole.
        let around = std::iter::successors(Some(r), |r| shadow::around(store, mem, *r));
        let around: Vec<Ref<Node>> = around.take_while(|r| *r != self.root).collect();
        let is_shut = |walk: &mut Walk<'_>, r: Ref<Node>| {
            let is_element = walk.laid.mem.get(r).is_a(Kind::Element);
            is_element && !matches!(walk.seen(r), Seen::Inside(_) | Seen::Table)
        };
        if let Some(shut) = around.into_iter().rev().find(|r| is_shut(self, *r)) {
            return (Cursor::Before(shut), None);
        }
        if mem.get(r).is_a(Kind::Text) {
            return (Cursor::Before(r), Some((r, offset)));
        }
        let mut children = renderer_dom::node::children(mem, r);
        let at = match children.nth(offset as usize) {
            Some(child) => Cursor::Before(child),
            None => match mem.get(r).last().some() {
                Some(last) => Cursor::Behind(last),
                None => Cursor::In(r),
            },
        };
        (at, None)
    }

    /// The element whose lines a run stands in as the flow sees them: itself, or the box in the line that it is in.
    fn outer(&mut self, r: Ref<Node>) -> Ref<Node> {
        let (store, mem) = (self.laid.store, self.laid.mem);
        let mut found = r;
        let mut around = shadow::flat_parent(store, mem, r);
        while let Some(at) = around.filter(|at| self.seen(*at) == Seen::Inside(false)) {
            if self.laid.own(at).is_some() {
                found = at;
            }
            around = shadow::flat_parent(store, mem, at);
        }
        found
    }
}

fn ahead(r: Ref<Node>, is_on: bool) -> Cursor {
    match is_on {
        true => Cursor::Before(r),
        false => Cursor::Behind(r),
    }
}

fn beyond(r: Ref<Node>, is_on: bool) -> Cursor {
    ahead(r, !is_on)
}

impl<'a> Flow<'a> {
    /// Whether it ends in a line feed behind which nothing is shown.
    fn ends_line(&self) -> bool {
        let is_field = matches!(
            self.runs.first(),
            Some(Run {
                of: Of::Field(_),
                ..
            })
        );
        !is_field && self.units.last() == Some(&LINE_FEED)
    }

    /// Whether the unit before a place is a space that the end of its line took: css-text-3 §4.1.2.
    fn is_lost(&self, at: u32) -> bool {
        let is_end = self
            .units
            .get(at as usize)
            .is_none_or(|unit| *unit == LINE_FEED);
        let is_space = at > 0 && self.units[at as usize - 1] == SPACE;
        is_end && is_space && {
            let run = self.runs.partition_point(|run| run.start < at) - 1;
            self.runs[run].is_cut
        }
    }

    fn find_stops(&self, laid: Laid<'_>) -> Vec<Stop> {
        let mut stops = Vec::new();
        let count = self.units.len() as u32;
        let mut runs = 0;
        for at in segments(&self.units, segment::Kind::Grapheme) {
            if at == count && self.ends_line() || self.is_lost(at) {
                continue;
            }
            // The last that ends there, and the first that begins there.
            while self
                .runs
                .get(runs)
                .is_some_and(|run| run.start + run.count <= at && run.start < at)
            {
                runs += 1;
            }
            let before = self.runs[..self.runs.len().min(runs + 1)].iter().rev();
            let mut before = before.filter(|run| run.start < at && at <= run.start + run.count);
            let before = before.next();
            let behind = self.runs[runs.min(self.runs.len())..].iter();
            let mut behind = behind.take_while(|run| run.start <= at);
            let behind = behind.find(|run| at < run.start + run.count || run.count == 0);
            let is_broken = at > 0 && self.units[at as usize - 1] == LINE_FEED;
            let end = before.map(|run| run.place(laid, at - run.start, true));
            let start = behind.map(|run| run.place(laid, at - run.start, false));
            let is_field = matches!(end, Some(Place::Field(..)));
            let is_text = behind.is_some_and(|run| matches!(run.of, Of::Text(..)));
            let is_shut = is_text && before.is_some_and(|run| run.is_shut);
            let place = match (end, start) {
                (Some(_), Some(start)) if is_broken && !is_field || is_shut => start,
                (Some(end), _) => end,
                (None, Some(start)) => start,
                (None, None) => continue,
            };
            stops.push(Stop { at, place });
            if let (Some(run), Some(start), Some(_)) = (behind, start, end)
                && run.is_beyond
                && run.start == at
                && !is_broken
            {
                stops.push(Stop { at, place: start });
            }
        }
        stops
    }

    /// The last place that is no further than before a unit.
    pub fn stop_at(&self, unit: u32) -> usize {
        let at = self.stops.partition_point(|stop| stop.at <= unit);
        at.saturating_sub(1)
    }

    pub fn place_at(&self, unit: u32) -> Place {
        self.stops[self.stop_at(unit)].place
    }

    /// Whether what it begins with is in an element.
    fn is_in(&self, laid: Laid<'_>, block: Ref<Node>) -> bool {
        let first = self.runs.first().expect("a flow has a run").node();
        let above = |r: &Ref<Node>| shadow::flat_parent(laid.store, laid.mem, *r);
        std::iter::successors(Some(first), above).any(|r| r == block)
    }
}

impl<'a> Walk<'a> {
    /// The run that a place is shown in: that of what stands behind it, or the last.
    fn shown<'b>(&self, flow: &'b Flow<'a>, stop: usize) -> Option<&'b Run<'a>> {
        let at = flow.stops[stop].at;
        let next = flow.runs.partition_point(|run| run.start <= at);
        let mut before = flow.runs[..next].iter().rev();
        before.find(|run| run.count > 0).or(flow.runs.last())
    }

    /// The line that a place is in. None beside a block that is one thing.
    pub fn row(&mut self, flow: &Flow<'a>, stop: usize) -> Option<Row> {
        let run = self.shown(flow, stop)?;
        let at = flow.stops[stop].at;
        let (node, own) = (run.node(), run.in_lines(at));
        let is_field = matches!(run.of, Of::Field(_));
        let outer = if is_field { node } else { self.outer(node) };
        let unit = match (outer == node, own) {
            (true, Some(unit)) => unit,
            (true, None) => return None,
            (false, _) => {
                let inline = self.lined(outer).first()?.inline;
                let item = self.laid.boxes.items(outer)?.start;
                self.unit_of(inline, item)
            }
        };
        let all = self.lined(outer);
        let inline: *const Inline = all.first()?.inline;
        let found = all.iter().enumerate().rev().find_map(|(column, lined)| {
            let line = lined.lines.partition_point(|line| line.unit <= unit);
            Some((column, line.checked_sub(1)?))
        });
        let (column, line) = found.unwrap_or((0, 0));
        Some(Row {
            inline,
            column,
            line,
        })
    }

    /// Where a place is on the page: as far right as `across` has it, and in the middle of its line.
    pub fn corner(
        &mut self,
        flow: &Flow<'a>,
        stop: usize,
        advances: Advances<'_>,
    ) -> Option<[f64; 2]> {
        let row = self.row(flow, stop)?;
        let run = self.shown(flow, stop)?;
        let node = run.node();
        let is_field = matches!(run.of, Of::Field(_));
        let outer = if is_field { node } else { self.outer(node) };
        let lined = *self.lined(outer).get(row.column)?;
        let line = lined.lines.get(row.line)?;
        let middle = lined.origin[1] + line.top;
        let across = self.across(flow, stop, advances);
        Some([across, middle.pixels() + line.height.pixels() / 2.0])
    }

    /// How far right a place is on the page, as its text would stand without a transform.
    pub fn across(&mut self, flow: &Flow<'a>, stop: usize, advances: Advances<'_>) -> f64 {
        let Some(run) = self.shown(flow, stop) else {
            return 0.0;
        };
        let at = flow.stops[stop].at;
        let (node, start) = (run.node(), run.start);
        let Some(unit) = run.in_lines(at) else {
            let place = match &run.of {
                Of::Edge(at) => {
                    renderer_dom::node::children(self.laid.mem, at.0).nth(at.1 as usize)
                }
                _ => Some(node),
            };
            let area = place.and_then(|r| self.laid.own(r)).map(|own| own.area);
            return area.map_or(0.0, |[corner, size]| {
                let is_behind = at > start;
                corner[0].pixels() + if is_behind { size[0].pixels() } else { 0.0 }
            });
        };
        let all = self.lined(node);
        let found = all.iter().rev().find_map(|lined| {
            let line = lined.lines.partition_point(|line| line.unit <= unit);
            Some((*lined, &lined.lines[line.checked_sub(1)?]))
        });
        let Some((lined, line)) = found else {
            return 0.0;
        };
        let own = self.across_line(lined, line, unit, advances);
        lined.origin[0].pixels() + own
    }

    /// The same from where the lines are, before a unit of them.
    fn across_line(
        &mut self,
        lined: Lined<'a>,
        line: &Line,
        unit: u32,
        advances: Advances<'_>,
    ) -> f64 {
        // The nearest end of a piece before the unit, or the nearest beginning behind it.
        let mut end: Option<(u32, f64)> = None;
        let mut begin: Option<(u32, f64)> = None;
        for piece in &line.pieces {
            let (left, right) = (piece.at[0].pixels(), (piece.at[0] + piece.size[0]).pixels());
            let sides = if piece.is_rtl() {
                [right, left]
            } else {
                [left, right]
            };
            let (from, to) = match (piece.shows, &lined.inline.items[piece.item as usize]) {
                (Shows::Text(from, to), Item::Text(.., style)) => {
                    if (from..to).contains(&unit) {
                        let widths = advances(style, &lined.inline.units, piece.units());
                        let widths = widened(std::slice::from_ref(line), from, widths);
                        let before: f32 = widths[..(unit - from) as usize].iter().sum();
                        let before = f64::from(before);
                        return if piece.is_rtl() {
                            right - before
                        } else {
                            left + before
                        };
                    }
                    (from, to)
                }
                (Shows::Text(from, to), Item::Break(_)) => (from, to),
                (Shows::Box(_), Item::Atomic(_) | Item::Block(_)) => {
                    let from = self.unit_of(lined.inline, piece.item);
                    if from == unit {
                        return sides[0];
                    }
                    (from, from + 1)
                }
                _ => continue,
            };
            if to <= unit && end.is_none_or(|(at, _)| at < to) {
                end = Some((to, sides[1]));
            }
            if from >= unit && begin.is_none_or(|(at, _)| at > from) {
                begin = Some((from, sides[0]));
            }
        }
        let start = || line.span[usize::from(line.is_rtl)].pixels();
        end.or(begin).map_or_else(start, |(_, at)| at)
    }

    /// The places of a flow that are in a line, which are none where nothing in the line is chosen.
    pub fn in_row(&mut self, flow: &Flow<'a>, row: Row) -> Range<usize> {
        let mut first = |is_before: &dyn Fn(Row) -> bool| {
            let (mut from, mut to) = (0, flow.stops.len());
            while from < to {
                let middle = usize::midpoint(from, to);
                match self.row(flow, middle).is_some_and(is_before) {
                    true => from = middle + 1,
                    false => to = middle,
                }
            }
            from
        };
        let place = |row: Row| (row.column, row.line);
        first(&|of| place(of) < place(row))..first(&|of| place(of) <= place(row))
    }

    /// The place as the beginning of what is selected: before what stands behind it.
    pub fn as_start(&self, flow: &Flow<'a>, stop: usize) -> Place {
        let own = flow.stops[stop];
        match self.shown(flow, stop) {
            Some(run) if own.at < run.start + run.count => {
                run.place(self.laid, own.at - run.start, false)
            }
            _ => own.place,
        }
    }

    /// The place as its end: at the beginning of a block that is before all in that.
    pub fn as_end(&mut self, flow: &Flow<'a>, stop: usize) -> Place {
        let own = flow.stops[stop];
        // Behind what ends a line, and not at the beginning of the next.
        if own.at > 0 && flow.units[own.at as usize - 1] == LINE_FEED {
            let run = flow.runs.partition_point(|run| run.start < own.at) - 1;
            let run = &flow.runs[run];
            return run.place(self.laid, own.at - run.start, true);
        }
        // Behind what cannot be selected, that is at the end of it.
        let run = flow
            .runs
            .iter()
            .find(|run| run.start == own.at && run.is_beyond);
        if let Some(run) = run.filter(|run| run.node() == own.place.node()) {
            let mut at = Cursor::Before(run.node());
            while let Some((r, enters, to)) = self.step(at, false) {
                let is_text = self.laid.mem.get(r).is_a(Kind::Text);
                if enters && is_text && self.seen(r) == Seen::Off {
                    return Place::Tree((r, length(self.laid.store, self.laid.mem, r)));
                }
                at = to;
            }
        }
        let Some(before) = flow
            .before
            .filter(|_| own.at == 0 && !flow.units.is_empty())
        else {
            return own.place;
        };
        let mut at = before;
        while let Some((r, enters, to)) = self.step(at, false) {
            match self.seen(r) {
                Seen::Inside(true) if !enters => return Place::Tree((r, 0)),
                Seen::Inside(true) | Seen::Table | Seen::One(true) => break,
                _ => at = to,
            }
        }
        own.place
    }

    /// The line behind that of a place, or before it, among the same lines.
    pub fn beside_row(&mut self, flow: &Flow<'a>, stop: usize, is_on: bool) -> Option<Row> {
        let row = self.row(flow, stop)?;
        self.beside_line(flow, stop, row, is_on)
    }

    /// The same of another line of those that a place is in.
    pub fn beside_line(
        &mut self,
        flow: &Flow<'a>,
        stop: usize,
        row: Row,
        is_on: bool,
    ) -> Option<Row> {
        let run = self.shown(flow, stop)?.node();
        let is_field = matches!(flow.runs[0].of, Of::Field(_));
        let outer = if is_field { run } else { self.outer(run) };
        let all = self.lined(outer);
        let Row { column, line, .. } = row;
        let (column, line) = match is_on {
            true if line + 1 < all[column].lines.len() => (column, line + 1),
            true => (column + 1, 0),
            false if line > 0 => (column, line - 1),
            false => {
                let column = column.checked_sub(1)?;
                (column, all[column].lines.len().checked_sub(1)?)
            }
        };
        (column < all.len()).then_some(Row {
            column,
            line,
            ..row
        })
    }

    /// Whether the paragraph of a place goes from the right.
    pub fn is_rtl(&mut self, flow: &Flow<'a>, stop: usize) -> bool {
        let Some(row) = self.row(flow, stop) else {
            return false;
        };
        let run = self.shown(flow, stop).expect("it has a line").node();
        let is_field = matches!(flow.runs[0].of, Of::Field(_));
        let outer = if is_field { run } else { self.outer(run) };
        let all = self.lined(outer);
        let line = all
            .get(row.column)
            .and_then(|lined| lined.lines.get(row.line));
        line.is_some_and(|line| line.is_rtl)
    }
}

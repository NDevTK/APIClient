//! What of a document the person's pointer is on, and what its button went down on: Pointer Events §4.2 and selectors-4 §9 "User Action
//! Pseudo-classes".

use crate::node::{self, Changes, Node, Tree};
use crate::shadow;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::store::Store;

record! {
    /// What a document has once the pointer was over it.
    pub struct Pointed = 97 {
        /// Whether the page canceled the `pointerdown` of the press that is on, which then has no events of a mouse.
        pub is_quiet: u16,
        /// 1 once `was` is somewhere.
        has_moved: u16,
        /// 1 while a task waits that looks what is under the pointer, since that is there no more.
        pub is_sought: u16,
        /// 1 where `over` is what was around the element that the pointer was on, which left the document.
        is_lost: u16,
        /// 1 once a wheel scrolled something of it by which nobody looks for the pointer anew: see `is_turned`.
        is_turned: u16,
        /// Which buttons were down as the document heard of the pointer last.
        pub buttons: u32,
        /// Whether it has all that the pointer does until its last button is up, over what another renderer shows as well: its page did not cancel the
        /// `mousedown`, or has an element have the pointer.
        pub has_all: u32,
        /// Which part of the control that is under the pointer that is, and of the one that the button went down on: `fields::Part::number`.
        over_part: u32,
        active_part: u32,
        /// How many changes the document has that say no more than what the pointer is on.
        noted: u32,
        /// How many it had without these as it was laid out last, and as it had been before the pointer was looked for under last.
        laid: u32,
        looked: u32,
        /// 1 while something is dragged from the document, whose pointer is on nothing then though its mouse is where it was.
        pub is_out: u32,
        /// 1 behind a `dragenter`, by which the next act of the drag is told by `dragover` alone.
        pub is_only_over: u32,
        /// What a drag is over: Blink's `drag_target_`.
        pub dragged_over: Ref<Node>,
        /// What is under the pointer, or none.
        over: Ref<Node>,
        /// What the button went down on that is down: what is `:active`.
        active: Ref<Node>,
        /// The target of the last `mousedown`, which a click needs as well.
        pub pressed: Ref<Node>,
        /// What a script has the pointer sent to, and what it was sent to with its last event: Pointer Events 4 §9's "pending pointer capture
        /// target override" and "pointer capture target override".
        pub asks: Ref<Node>,
        pub holds: Ref<Node>,
        /// Where the pointer was on the screen as the document heard of it last, of one whose container is none of this renderer.
        was: [f64; 2],
        /// The container that has the pointer wherever it goes until all buttons are up: a press went to the document that it shows.
        pub keeps: Ref<Node>,
        /// The scroll bar that a press holds, if one does.
        slide: Ref<Slides>,
        /// What the wheel scrolled last, or the document for the window: Chrome's "scroll latching". With where the pointer was on the screen as
        /// that began, or what is no number where another renderer's window told of it, and the time of the last turn.
        latch: Ref<Node>,
        latched_from: [f64; 2],
        latched_last: f64,
        /// The last act of the pointer, as `renderer_web::pointer` writes it, of one whose container is none of this renderer.
        pub last: Value,
    }
}

record! {
    pub struct Slides = 164 {
        what: u16,
        axis: u32,
        of: Ref<Node>,
        way: f64,
        begins: f64,
        grabbed: f64,
        from: f64,
        at: f64,
        timer: Value,
    }
}

/// A turn of the wheel in a document: its time, and where the pointer is on the screen.
#[derive(Clone, Copy)]
pub struct Turned {
    pub at: f64,
    pub place: Option<[f64; 2]>,
}

/// What a turn of the wheel goes on with though the pointer may be over something else by now, as Chrome 159 has it: until half a second has
/// no turn, or the pointer is further away than its slop.
pub fn latched(mem: &Mem, document: Ref<Node>, turned: Turned) -> Option<Ref<Node>> {
    const PAUSE: f64 = 500.0;
    const SLOP: f64 = 10.0;
    let of = of(mem, document)?;
    let is_far = turned.place.is_some_and(|[left, top]| {
        let [from_left, from_top] = of.latched_from;
        let (x, y) = (left - from_left, top - from_top);
        x * x + y * y > SLOP * SLOP
    });
    let is_on = !is_far && turned.at - of.latched_last < PAUSE;
    let is_whole = |r: &Ref<Node>| *r == document || is_there(mem, document, *r).is_some();
    of.latch.some().filter(|_| is_on).filter(is_whole)
}

/// The wheel scrolled this box of the document, or the document for the window.
pub fn latches(mem: &mut Mem, document: Ref<Node>, turned: Turned, r: Ref<Node>) {
    let goes_on = latched(mem, document, turned) == Some(r);
    let of = edit(mem, document);
    of.latched_last = turned.at;
    if !goes_on {
        of.latch = r;
        of.latched_from = turned.place.unwrap_or([f64::NAN; 2]);
    }
}

/// What a press holds of a scroll bar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    Thumb = 1,
    Arrow = 2,
    Track = 3,
}

/// A press that holds a scroll bar.
#[derive(Clone, Copy)]
pub struct Slide {
    /// The box that it scrolls, or the document for the window, and along which axis.
    pub of: Ref<Node>,
    pub axis: u32,
    /// One of `Holds`.
    pub what: u16,
    /// The way that it goes on, or how far each pixel of a thumb goes.
    pub way: f64,
    /// Where the bar begins in the window, how far along it the press was, and how far it was scrolled then.
    pub begins: f64,
    pub grabbed: f64,
    pub from: f64,
    /// How far along it the pointer is.
    pub at: f64,
    /// The task that goes on, or a hole.
    pub timer: Value,
}

/// The scroll bar that a press in the document holds.
pub fn held(mem: &Mem, document: Ref<Node>) -> Option<Slide> {
    let r = of(mem, document)?.slide.some()?;
    let Slides {
        of,
        axis,
        what,
        way,
        begins,
        grabbed,
        from,
        at,
        timer,
        ..
    } = *mem.get(r);
    Some(Slide {
        of,
        axis,
        what,
        way,
        begins,
        grabbed,
        from,
        at,
        timer,
    })
}

pub fn hold(mem: &mut Mem, document: Ref<Node>, of: Slide) {
    let r = edit(mem, document).slide.some();
    let r = r.unwrap_or_else(|| mem.make::<Slides>(0).0);
    let own = mem.edit(r);
    (own.of, own.axis, own.what, own.way) = (of.of, of.axis, of.what, of.way);
    (own.begins, own.grabbed, own.from) = (of.begins, of.grabbed, of.from);
    (own.at, own.timer) = (of.at, of.timer);
    edit(mem, document).slide = r;
}

/// The press is over. Its task, if one waits.
pub fn lets_go(mem: &mut Mem, document: Ref<Node>) -> Value {
    let timer = held(mem, document).map_or(Value::HOLE, |of| of.timer);
    if of(mem, document).is_some() {
        edit(mem, document).slide = Ref::NONE;
    }
    timer
}

/// Whether the pointer is over the document, whose container is none of this renderer.
pub fn has_pointer(mem: &Mem, document: Ref<Node>) -> bool {
    of(mem, document).is_some_and(|of| of.has_moved != 0)
}

/// Whether what it was on in the document is there no more: see `leaves`.
pub fn is_lost(mem: &Mem, document: Ref<Node>) -> bool {
    of(mem, document).is_some_and(|of| of.is_lost != 0)
}

/// The same, once.
pub fn takes_lost(mem: &mut Mem, document: Ref<Node>) -> bool {
    is_lost(mem, document) && std::mem::take(&mut edit(mem, document).is_lost) != 0
}

/// A node is to leave its parent. Where the pointer is on it or on something in it, it is on what is around it from then on, of which nobody
/// hears: Blink's `MouseEventManager::NodeWillBeRemoved`.
pub fn leaves(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    let Some(over) = over(mem, document) else {
        return;
    };
    if is_around(store, mem, r, Some(over)) {
        let around =
            shadow::flat_parent(store, mem, r).filter(|r| mem.get(*r).is_a(node::Kind::Element));
        let of = edit(mem, document);
        (of.over, of.is_lost) = (around.unwrap_or(Ref::NONE), 1);
    }
}

/// The document is laid out as it is now, by which something else may be under the pointer: Blink's `MarkHoverStateDirty`, which its layout calls.
/// What of its changes says no more than what the pointer is on is none of these.
pub fn is_laid(mem: &mut Mem, document: Ref<Node>) {
    let Some(of) = of(mem, document) else {
        return;
    };
    let now = Changes::count(mem, document).wrapping_sub(of.noted);
    if of.laid != now {
        edit(mem, document).laid = now;
    }
}

/// A wheel scrolled something in a document whose container another renderer has. Chrome 159 looks for the pointer there no sooner than by
/// another layout, scroll or move.
pub fn is_turned(mem: &mut Mem, document: Ref<Node>) {
    if of(mem, document).is_some() {
        edit(mem, document).is_turned = 1;
    }
}

/// Whether that was so, once.
pub fn takes_turned(mem: &mut Mem, document: Ref<Node>) -> bool {
    let is = of(mem, document).is_some_and(|of| of.is_turned != 0);
    is && std::mem::take(&mut edit(mem, document).is_turned) != 0
}

/// Whether it was laid out anew since the pointer was looked for last.
pub fn is_other(mem: &Mem, document: Ref<Node>) -> bool {
    of(mem, document).is_some_and(|of| of.laid != of.looked)
}

pub fn is_looked(mem: &mut Mem, document: Ref<Node>) {
    let of = edit(mem, document);
    of.looked = of.laid;
}

/// `note` noted a change of the node.
fn noted(mem: &mut Mem, r: Ref<Node>, note: fn(&mut Mem, Ref<Node>)) {
    note(mem, r);
    let document = mem.get(r).owner();
    let of = edit(mem, document);
    of.noted = of.noted.wrapping_add(1);
}

/// The boxes of the element are others by a part that is pressed or no more.
pub fn note(mem: &mut Mem, r: Ref<Node>) {
    noted(mem, r, Changes::note);
}

/// The pointer is over the document no more: see `moved`.
pub fn is_left(mem: &mut Mem, document: Ref<Node>) {
    if of(mem, document).is_some() {
        edit(mem, document).has_moved = 0;
    }
}

/// How far the pointer came since the document heard of it last, which hears now that it is there on the screen: nothing as it
/// comes.
pub fn moved(mem: &mut Mem, document: Ref<Node>, to: [f64; 2]) -> [f64; 2] {
    let of = edit(mem, document);
    let was = if of.has_moved == 0 { to } else { of.was };
    (of.has_moved, of.was) = (1, to);
    [0, 1].map(|axis: usize| to[axis] - was[axis])
}

pub fn of(mem: &Mem, document: Ref<Node>) -> Option<&Pointed> {
    node::pointed(mem, document).some().map(|r| mem.get(r))
}

pub fn edit(mem: &mut Mem, document: Ref<Node>) -> &mut Pointed {
    let r = node::pointed(mem, document).some().unwrap_or_else(|| {
        let r = mem.make::<Pointed>(0).0;
        node::set_pointed(mem, document, r);
        r
    });
    mem.edit(r)
}

/// The node with what is around it in the flat tree, itself first.
pub fn around(store: &Store, mem: &Mem, r: Option<Ref<Node>>) -> Vec<Ref<Node>> {
    let path = std::iter::successors(r, |r| shadow::flat_parent(store, mem, *r));
    path.filter(|r| mem.get(*r).is_a(node::Kind::Element))
        .collect()
}

fn is_there(mem: &Mem, document: Ref<Node>, r: Ref<Node>) -> Option<Ref<Node>> {
    let is_its = |r: &Ref<Node>| mem.get(*r).owner() == document && node::is_connected(mem, *r);
    r.some().filter(is_its)
}

/// What is under the pointer. An element that left the document since is under it no more.
pub fn over(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    is_there(mem, document, of(mem, document)?.over)
}

pub fn active(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    is_there(mem, document, of(mem, document)?.active)
}

/// The styles of those that are under the pointer now or were may be others by it.
fn tell(store: &Store, mem: &mut Mem, old: Option<Ref<Node>>, new: Option<Ref<Node>>) {
    let [old, new] = [old, new].map(|r| around(store, mem, r));
    let differ = |a: &[Ref<Node>], b: &[Ref<Node>]| {
        let only = a.iter().filter(|r| !b.contains(r));
        only.copied().collect::<Vec<_>>()
    };
    for r in [differ(&old, &new), differ(&new, &old)].concat() {
        noted(mem, r, Changes::note_pointed);
    }
}

pub fn set_over(store: &Store, mem: &mut Mem, document: Ref<Node>, new: Option<Ref<Node>>) {
    let old = over(mem, document);
    edit(mem, document).over = new.unwrap_or(Ref::NONE);
    tell(store, mem, old, new);
}

/// The pointer is on this part of what it is over.
pub fn set_over_part(mem: &mut Mem, document: Ref<Node>, part: u32) {
    let over = over(mem, document);
    let of = edit(mem, document);
    if std::mem::replace(&mut of.over_part, part) != part
        && let Some(over) = over
    {
        noted(mem, over, Changes::note);
    }
}

/// The part of this element that the pointer is over, and the one that the button went down on.
pub fn parts(mem: &Mem, r: Ref<Node>) -> [Option<u32>; 2] {
    let Some(of) = of(mem, mem.get(r).owner()) else {
        return [None; 2];
    };
    [(of.over, of.over_part), (of.active, of.active_part)]
        .map(|(on, part)| (on == r).then_some(part))
}

pub fn set_active(store: &Store, mem: &mut Mem, document: Ref<Node>, new: Option<Ref<Node>>) {
    let old = active(mem, document);
    let of = edit(mem, document);
    of.active = new.unwrap_or(Ref::NONE);
    of.active_part = of.over_part;
    tell(store, mem, old, new);
}

/// What `:hover` and `:active` ask: whether the found node is this element or in it, in the flat tree.
pub fn is_around(store: &Store, mem: &Mem, r: Ref<Node>, found: Option<Ref<Node>>) -> bool {
    let mut path = std::iter::successors(found, |r| shadow::flat_parent(store, mem, *r));
    path.any(|of| of == r)
}

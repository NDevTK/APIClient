//! What lies over a document: CSS Positioned Layout 4 §3 Top Layer, HTML §4.11.4 The dialog element and §6.12 The popover attribute, and who
//! hears of a close request, §6.10.2 Close watcher infrastructure, and Fullscreen §2 Model. Here is what is kept of them; `renderer_web` has the algorithms.

use crate::node::{self, Changes, Node, Tree};
use crate::shadow;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_js::object::tag;

record! {
    /// What a document has once something was to lie over it, or something waits for a close request.
    pub struct Layers = 130 {
        /// §6.12 "showing popover".
        pub is_showing: u16,
        /// §6.12 "hiding popover nesting count".
        pub hides: u32,
        /// The "top layer", the lowest first.
        all: List<Value>,
        /// §4.11.4 "open dialogs list".
        dialogs: List<Value>,
        /// §6.12 "hint stack parent".
        pub hint_parent: Ref<Node>,
        /// A popover that is shown and whose attribute became another, until who made the change hides it.
        pub undone: Ref<Node>,
        /// What the button went down on: "dialog pointerdown target" and "popover pointerdown target".
        pub pressed: [Ref<Node>; 2],
        /// The close watchers that are active, each with the number of its group. That of the last is the highest.
        watchers: List<Value>,
        /// "Allowed number of groups" but for the first.
        pub allowed: u32,
        /// "Next user interaction allows a new group" is false.
        pub is_spent: u32,
        /// Fullscreen §2 "list of pending fullscreen events": by turns a number of `renderer_web::fullscreen` and an element.
        pub screen_events: List<Value>,
        /// What waits for the answer whether an element has the screen, or for it to be given back: rows of the same.
        pub screen_asks: List<Value>,
        /// An element that had the screen left the document, which is still to give it back.
        pub is_screen_left: u32,
        /// How many rows were put into the `screen_asks` of this document and of those below it, where none is around it here.
        pub screen_count: u32,
        /// Who waits for the next frame of this document to be laid out: by turns a number and an element with a frame in it or in a document below.
        pub screen_waits: List<Value>,
    }
}

record! {
    /// What an element that is a dialog or a popover keeps.
    pub struct Raised = 129 {
        /// Of `flag`.
        flags: u16,
        gap: u32,
        /// "Previously focused element" of the dialog, and of the popover.
        pub before: [Ref<Node>; 2],
        /// "Popover trigger".
        pub trigger: Ref<Node>,
        /// The close watcher of the dialog, and that of the popover.
        pub watchers: [Ref<Watcher>; 2],
        /// The task that is to fire `toggle` for each of the two, or a hole.
        pub toggles: [Value; 2],
        /// `returnValue`, or a hole for the empty text.
        pub result: Value,
        /// "Request close return value" and "request close source element", or a hole.
        pub asked: Value,
        pub asker: Value,
    }
}

record! {
    /// A close watcher.
    pub struct Watcher = 131 {
        /// "Is running cancel action".
        pub is_asking: u16,
        group: u32,
        /// The CloseWatcher that a script made, or the element: a dialog, or with `is_popover` a popover.
        pub of: Value,
        pub is_popover: Value,
    }
}

/// What an element is, a bit each.
pub mod flag {
    /// "Is modal" of a dialog.
    pub const MODAL: u16 = 1;
    /// The "popover visibility state" is showing.
    pub const SHOWS: u16 = 2;
    /// "Popover hiding".
    pub const HIDES: u16 = 4;
    /// The "opened in popover mode": "auto" or "hint".
    pub const AUTO: u16 = 8;
    pub const HINT: u16 = 16;
    /// "Enable close watcher for request close".
    pub const FORCED: u16 = 32;
    /// Fullscreen §2 "fullscreen flag" and "iframe fullscreen flag", which one that was asked for itself has, and not for what it shows.
    pub const FULL: u16 = 64;
    pub const FRAME_FULL: u16 = 128;
    /// It was asked for by a name of `webkit`, which the events of it have too.
    pub const PREFIXED: u16 = 256;
    /// Something that this frame shows has the screen.
    pub const AROUND: u16 = 512;
}

/// The places in `Raised::watchers`, `Raised::toggles` and `Layers::pressed`.
pub const DIALOG: usize = 0;
pub const POPOVER: usize = 1;

pub fn of(mem: &Mem, r: Ref<Node>) -> Option<&Raised> {
    node::raised(mem, r).some().map(|r| mem.get(r))
}

pub fn edit(mem: &mut Mem, r: Ref<Node>) -> &mut Raised {
    let of = node::raised(mem, r).some().unwrap_or_else(|| {
        let (of, new) = mem.make::<Raised>(0);
        new.toggles = [Value::HOLE; 2];
        (new.result, new.asked, new.asker) = (Value::HOLE, Value::HOLE, Value::HOLE);
        node::set_raised(mem, r, of);
        of
    });
    mem.edit(of)
}

pub fn has(mem: &Mem, r: Ref<Node>, flag: u16) -> bool {
    of(mem, r).is_some_and(|of| of.flags & flag != 0)
}

/// Styles hear of it, since selectors ask for most of these.
pub fn set(mem: &mut Mem, r: Ref<Node>, flag: u16, on: bool) {
    if has(mem, r, flag) == on {
        return;
    }
    let of = edit(mem, r);
    of.flags = if on {
        of.flags | flag
    } else {
        of.flags & !flag
    };
    Changes::note(mem, r);
}

pub fn layers(mem: &Mem, document: Ref<Node>) -> Option<&Layers> {
    node::layers(mem, document).some().map(|r| mem.get(r))
}

pub fn edit_layers(mem: &mut Mem, document: Ref<Node>) -> &mut Layers {
    let of = node::layers(mem, document).some().unwrap_or_else(|| {
        let of = mem.make::<Layers>(0).0;
        node::set_layers(mem, document, of);
        of
    });
    mem.edit(of)
}

fn nodes(mem: &Mem, of: Option<Cells<Value>>) -> Vec<Ref<Node>> {
    let all = of.unwrap_or_default();
    all.iter(mem).map(node::of_value).collect()
}

/// The top layer of a document, the lowest first.
pub fn top(mem: &Mem, document: Ref<Node>) -> Vec<Ref<Node>> {
    nodes(mem, layers(mem, document).map(|of| *of.all))
}

/// Whether its box lies over the others. As in Chrome 159 that of the root element stays what all others are in, though it has the screen.
pub fn is_on_top(mem: &Mem, r: Ref<Node>) -> bool {
    let document = mem.get(r).owner();
    if mem.get(r).parent() == document {
        return false;
    }
    let all = layers(mem, document).map(|of| *of.all);
    all.is_some_and(|all| all.iter(mem).any(|of| of == node::value(r)))
}

fn others(mem: &mut Mem, of: Cells<Value>, r: Ref<Node>) -> List<Value> {
    let rest: Vec<Value> = of.iter(mem).filter(|v| *v != node::value(r)).collect();
    List::default().extend(mem, rest)
}

/// "Add an element to the top layer", over all that is there.
pub fn add(mem: &mut Mem, r: Ref<Node>) {
    remove(mem, r);
    let document = mem.get(r).owner();
    let all = std::mem::take(&mut edit_layers(mem, document).all).push(mem, node::value(r));
    edit_layers(mem, document).all = all;
    Changes::note(mem, r);
}

/// The elements of a document with the "fullscreen flag" in its top layer, the lowest first. The last is its "fullscreen element".
pub fn full(mem: &Mem, document: Ref<Node>) -> Vec<Ref<Node>> {
    let mut all = top(mem, document);
    all.retain(|r| has(mem, *r, flag::FULL));
    all
}

/// Fullscreen §2 "fullscreen an element", but for the popovers that it hides before.
pub fn fills(mem: &mut Mem, r: Ref<Node>, is_prefixed: bool) {
    let was = full(mem, mem.get(r).owner()).last().copied();
    add(mem, r);
    set(mem, r, flag::FULL, true);
    set(mem, r, flag::PREFIXED, is_prefixed);
    for r in was.into_iter().chain([r]) {
        around_is_other(mem, r);
    }
}

/// "Unfullscreen an element".
pub fn fills_no_more(mem: &mut Mem, r: Ref<Node>) {
    around_is_other(mem, r);
    for flag in [flag::FULL, flag::FRAME_FULL, flag::AROUND] {
        set(mem, r, flag, false);
    }
    remove(mem, r);
    if let Some(now) = full(mem, mem.get(r).owner()).last() {
        around_is_other(mem, *now);
    }
}

/// What the elements around the fullscreen element are is another: `:-webkit-full-screen-ancestor`.
fn around_is_other(mem: &mut Mem, r: Ref<Node>) {
    let mut around = shadow::above(mem, r);
    while let Some(r) = around {
        Changes::note(mem, r);
        around = shadow::above(mem, r);
    }
}

/// "Append" to the "list of pending fullscreen events".
pub fn notes_screen(mem: &mut Mem, document: Ref<Node>, kind: i32, r: Ref<Node>) {
    let events = std::mem::take(&mut edit_layers(mem, document).screen_events);
    let events = events.extend(mem, [Value::int(kind), node::value(r)]);
    edit_layers(mem, document).screen_events = events;
}

/// "Remove an element from the top layer immediately".
///
/// Residual. Not covered: "request an element to be removed", behind which it stays there until its `overlay` says `none`, as in a transition
/// of that. The next diff builds: the pending top layer removals, that the rendering takes away. Absence shows as: a dialog that fades
/// when it closes and is behind the page while it does.
pub fn remove(mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    let Some(all) = layers(mem, document).map(|of| *of.all) else {
        return;
    };
    let rest = others(mem, all, r);
    if rest.len() != all.len() {
        edit_layers(mem, document).all = rest;
        Changes::note(mem, r);
    }
}

/// "Open dialogs list".
pub fn dialogs(mem: &Mem, document: Ref<Node>) -> Vec<Ref<Node>> {
    nodes(mem, layers(mem, document).map(|of| *of.dialogs))
}

/// §4.11.4 "dialog setup steps", which "set the dialog close watcher".
pub fn begins_dialog(mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    let all = std::mem::take(&mut edit_layers(mem, document).dialogs);
    let all = all.push(mem, node::value(r));
    edit_layers(mem, document).dialogs = all;
    let watcher = watch(mem, document, node::value(r), false);
    edit(mem, r).watchers[DIALOG] = watcher;
}

/// §4.11.4 "dialog cleanup steps".
pub fn ends_dialog(mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    let Some(all) = layers(mem, document).map(|of| *of.dialogs) else {
        return;
    };
    let rest = others(mem, all, r);
    edit_layers(mem, document).dialogs = rest;
    ends_watcher(mem, r, DIALOG);
}

fn ends_watcher(mem: &mut Mem, r: Ref<Node>, place: usize) {
    let watcher = std::mem::replace(&mut edit(mem, r).watchers[place], Ref::NONE);
    if let Some(watcher) = watcher.some() {
        unwatch(mem, mem.get(r).owner(), watcher);
    }
}

/// "Showing auto popover list", or that of hints.
pub fn popovers(mem: &Mem, document: Ref<Node>, mode: u16) -> Vec<Ref<Node>> {
    let mut all = top(mem, document);
    all.retain(|r| has(mem, *r, mode) && has(mem, *r, flag::SHOWS));
    all
}

/// The popovers that are hidden before this one, in their order: those that came over it in its list, and all hints for the "hint stack
/// parent".
pub fn above(mem: &Mem, document: Ref<Node>, r: Ref<Node>) -> Vec<Ref<Node>> {
    let hints = popovers(mem, document, flag::HINT);
    let parent = layers(mem, document).map_or(Ref::NONE, |of| of.hint_parent);
    let mut out = Vec::new();
    for (all, is_whole) in [
        (hints, parent == r),
        (popovers(mem, document, flag::AUTO), false),
    ] {
        let from = match all.iter().position(|of| *of == r) {
            Some(at) => at + 1,
            None if is_whole => 0,
            None => continue,
        };
        out.extend(all[from..].iter().rev());
    }
    out
}

/// What "hide a popover" does once nothing keeps it: the element that had the focus before it was shown, or none.
pub fn ends_popover(mem: &mut Mem, r: Ref<Node>) -> Ref<Node> {
    let document = mem.get(r).owner();
    remove(mem, r);
    for flag in [flag::AUTO, flag::HINT, flag::SHOWS] {
        set(mem, r, flag, false);
    }
    let is_last = popovers(mem, document, flag::HINT).is_empty();
    let layers = edit_layers(mem, document);
    if layers.hint_parent == r || is_last {
        layers.hint_parent = Ref::NONE;
    }
    ends_watcher(mem, r, POPOVER);
    let of = edit(mem, r);
    of.trigger = Ref::NONE;
    std::mem::replace(&mut of.before[POPOVER], Ref::NONE)
}

/// What the "removing steps" do for each dialog and popover in a node that leaves the document. Nothing is told of it, and nothing of the
/// page runs.
pub fn leaves(mem: &mut Mem, root: Ref<Node>) {
    let document = mem.get(root).owner();
    if node::layers(mem, document).is_none() {
        return;
    }
    let mut gone = top(mem, document);
    gone.extend(dialogs(mem, document));
    gone.retain(|r| shadow::includes(mem, root, *r));
    // Fullscreen §3 "removing steps": the event is one of the document, which gives the screen back with its next frame.
    let screens: Vec<_> = { gone.iter().copied() }
        .filter(|r| has(mem, *r, flag::FULL))
        .collect();
    for r in screens {
        let kind = i32::from(has(mem, r, flag::PREFIXED));
        fills_no_more(mem, r);
        notes_screen(mem, document, kind, r);
        edit_layers(mem, document).is_screen_left = 1;
    }
    for r in gone {
        if has(mem, r, flag::SHOWS) {
            for over in above(mem, document, r) {
                ends_popover(mem, over);
            }
            ends_popover(mem, r);
        }
        ends_dialog(mem, r);
        remove(mem, r);
        set(mem, r, flag::MODAL, false);
    }
}

/// §6.3.1: the dialog by which the document is "blocked".
pub fn modal(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    let mut all = top(mem, document).into_iter().rev();
    all.find(|r| has(mem, *r, flag::MODAL))
}

/// A close watcher as a value.
pub fn watcher_value(watcher: Ref<Watcher>) -> Value {
    Value::handle::<{ tag::STATE }, _>(watcher)
}

/// The close watcher that a value is.
pub fn watcher_of(v: Value) -> Ref<Watcher> {
    v.as_handle::<{ tag::STATE }, _>().expect("a watcher")
}

/// The watchers that are active, the first made first.
pub fn watchers(mem: &Mem, document: Ref<Node>) -> Vec<Ref<Watcher>> {
    let all = layers(mem, document).map_or(Cells::default(), |of| *of.watchers);
    all.iter(mem).map(watcher_of).collect()
}

pub fn is_active(mem: &Mem, document: Ref<Node>, watcher: Ref<Watcher>) -> bool {
    watchers(mem, document).contains(&watcher)
}

/// How many groups there are.
fn groups(mem: &Mem, document: Ref<Node>) -> u32 {
    let mut all = watchers(mem, document);
    all.dedup_by_key(|r| mem.get(*r).group);
    all.len() as u32
}

/// Whether there may be one more.
pub fn may_group(mem: &Mem, document: Ref<Node>) -> bool {
    groups(mem, document) <= layers(mem, document).map_or(0, |of| of.allowed)
}

/// "Establish a close watcher" for the CloseWatcher or the element.
pub fn watch(mem: &mut Mem, document: Ref<Node>, of: Value, is_popover: bool) -> Ref<Watcher> {
    let last = watchers(mem, document).last().map(|r| mem.get(*r).group);
    let is_new = may_group(mem, document);
    let (watcher, new) = mem.make::<Watcher>(0);
    (new.of, new.is_popover) = (of, Value::boolean(is_popover));
    new.group = last.map_or(0, |last| last + u32::from(is_new));
    let all =
        std::mem::take(&mut edit_layers(mem, document).watchers).push(mem, watcher_value(watcher));
    let layers = edit_layers(mem, document);
    (layers.watchers, layers.is_spent) = (all, 0);
    watcher
}

/// "Destroy" a close watcher.
pub fn unwatch(mem: &mut Mem, document: Ref<Node>, watcher: Ref<Watcher>) {
    let rest: Vec<Value> = watchers(mem, document)
        .into_iter()
        .filter(|r| *r != watcher)
        .map(watcher_value)
        .collect();
    let rest = List::default().extend(mem, rest);
    edit_layers(mem, document).watchers = rest;
}

/// The last group, the last made first: those that one close request closes.
pub fn last_group(mem: &Mem, document: Ref<Node>) -> Vec<Ref<Watcher>> {
    let mut all = watchers(mem, document);
    let last = all.last().map(|r| mem.get(*r).group);
    all.retain(|r| Some(mem.get(*r).group) == last);
    all.reverse();
    all
}

/// "Notify the close watcher manager about user activation".
pub fn touched(mem: &mut Mem, document: Ref<Node>) {
    let layers = edit_layers(mem, document);
    if layers.is_spent == 0 {
        layers.allowed += 1;
    }
    layers.is_spent = 1;
}

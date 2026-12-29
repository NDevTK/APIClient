//! Which document an act of the pointer is for, where a page's documents are in several renderers: that of the tab has it first, and says where it is
//! over a frame. The one that a press went to may have all until the last button is let go, wherever that is: Chromium's
//! RenderWidgetHostInputEventRouter of 159, `mouse_capture_target_` and `SendMouseEnterOrLeaveEvents`.

use std::collections::BTreeSet;
use std::time::Instant;

use apiclient_messages::picture::Number;
use apiclient_messages::visit::{Act, Did, Input, Place, Pointer};
use apiclient_messages::windows::Navigable;

use super::{ACTIVE, PageId, Root, Solving};

/// An act of the pointer that a page was given.
pub struct Passing {
    pub root: Root,
    pub pointer: Pointer,
    /// The windows of its frames that it went into.
    pub to: BTreeSet<Navigable>,
}

impl Passing {
    /// More than a page is behind with where it answers at all.
    pub const MOST: usize = 256;
}

/// How far the person turned the wheel for a document, each way along each axis, less what it said that it has no use for.
#[derive(Default)]
pub struct Turned([[f64; 2]; 2]);

impl Turned {
    fn way(&mut self, axis: usize, by: f64) -> &mut f64 {
        &mut self.0[axis][usize::from(by > 0.0)]
    }

    pub fn adds(&mut self, by: Place) {
        for (axis, by) in [by.0, by.1].into_iter().enumerate() {
            *self.way(axis, by) += by.abs();
        }
    }

    /// As much of this as there was, or none where that is nothing.
    pub fn takes(&mut self, by: Place) -> Option<Place> {
        let mut take = |axis: usize, by: f64| {
            let left = self.way(axis, by);
            let some = by.abs().min(*left);
            *left -= some;
            some.copysign(by)
        };
        let by = Place(take(0, by.0), take(1, by.1));
        (by != Place(0.0, 0.0)).then_some(by)
    }
}

/// The document that the last press went to.
pub struct Held {
    /// That of the tab, which has the acts by itself.
    tab: Root,
    /// The way from there to it: each document with the window of its frame that the next is in, and where that stands in the tab.
    way: Vec<Step>,
    /// Whether it asks for all acts from then on, once it has said so: see `is_held`.
    says: Option<bool>,
    /// How many inputs its page had with the press, and when that was.
    inputs: u32,
    pressed: Instant,
}

#[derive(Clone)]
struct Step {
    container: Root,
    window: Navigable,
    shown: Root,
    space: Space,
}

/// The two axes of a document in the window of its tab.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Axes([f64; 4]);

impl Default for Axes {
    fn default() -> Axes {
        Axes([1.0, 0.0, 0.0, 1.0])
    }
}

impl Axes {
    /// By the map that the window wants its picture by.
    pub fn of(map: Option<&[Number; 6]>) -> Axes {
        map.map_or_else(Axes::default, |[a, b, c, d, ..]| {
            Axes([a, b, c, d].map(|of| of.0.into()))
        })
    }

    /// How much larger it is: by so much less a wheel scrolls it. The bounds are those of Chrome 159, which measured has a turn of 120 move a frame
    /// by 480 at `scale(.1)` and by 24 at `scale(8)`, and by the longer axis of the two.
    pub fn scale(&self) -> f64 {
        let Axes([a, b, c, d]) = self;
        a.hypot(*b).max(c.hypot(*d)).clamp(0.25, 5.0)
    }

    fn out(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let Axes([a, b, c, d]) = self;
        [a * x + c * y, b * x + d * y]
    }

    /// A way in the window as one in the document. One that it shows from its side has none.
    fn into(self, [x, y]: [f64; 2]) -> [f64; 2] {
        let Axes([a, b, c, d]) = self;
        let size = a * d - b * c;
        let own = [(d * x - c * y) / size, (a * y - b * x) / size];
        match own.iter().all(|side| side.is_finite()) {
            true => own,
            false => [0.0; 2],
        }
    }
}

/// Where a document is in the window of its tab.
#[derive(Clone, Copy, Default, Debug)]
pub struct Space {
    corner: [f64; 2],
    axes: Axes,
}

impl Space {
    pub(super) fn out(&self, at: [f64; 2]) -> [f64; 2] {
        let by = self.axes.out(at);
        [0, 1].map(|axis: usize| self.corner[axis] + by[axis])
    }

    pub(super) fn into(self, at: [f64; 2]) -> [f64; 2] {
        self.axes
            .into([0, 1].map(|axis: usize| at[axis] - self.corner[axis]))
    }
}

impl Held {
    pub(super) fn tab(&self) -> Root {
        self.tab
    }

    /// Where the document stands in the tab.
    pub(super) fn space(&self) -> Space {
        self.way.last().map_or(Space::default(), |step| step.space)
    }

    pub(super) fn to(&self) -> Root {
        self.way.last().map_or(self.tab, |step| step.shown)
    }
}

/// Where a page says that an act is for a frame: see `Did::Passes`.
pub struct Passed {
    pub act: u32,
    pub window: Navigable,
    pub at: Place,
    pub enters: bool,
    pub leaves: bool,
}

impl Solving {
    /// Gives an act of the pointer at the document of a tab to the one that holds the pointer. Whether that takes it, or none where nobody does.
    pub(super) fn holds(&mut self, tab: Root, pointer: &Pointer) -> Option<bool> {
        let is_over = pointer.buttons == 0;
        let is_let_go = matches!(pointer.act, Act::Release { .. });
        let is_its = |held: &Held| held.tab == tab && self.is_held(held);
        if let Some(held) = self.held.as_ref().filter(|held| is_its(held)) {
            let way = held.way.clone();
            let step = way.last().expect("just seen").clone();
            if is_over {
                self.held = None;
                if is_let_go {
                    self.comes_back(tab, &way, pointer);
                }
            }
            if !is_over || is_let_go {
                return Some(self.points_at(step.shown, step.space, pointer.clone()));
            }
        }
        if is_over {
            self.held = None;
        }
        if matches!(pointer.act, Act::Press { .. }) {
            self.held = Some(Held {
                tab,
                way: Vec::new(),
                says: None,
                inputs: self.inputs(tab.0).wrapping_add(1),
                pressed: Instant::now(),
            });
        }
        None
    }

    /// Whether the document of a frame that the press went to has the pointer. It has it from the press on, before it says anything: most say so, since a
    /// page leaves a press to the browser, and it hears what comes then in its order. One that has rested behind the press and did not has it not.
    fn is_held(&self, held: &Held) -> bool {
        let is_open = || !self.has_said(held.to().0, held.inputs);
        !held.way.is_empty() && held.says.unwrap_or_else(is_open)
    }

    /// The pointer is let go where it may be out of the frame that held it: that frame and those around it which it is out of hear that it leaves
    /// them, and the one around those that it is over something there.
    fn comes_back(&mut self, tab: Root, way: &[Step], pointer: &Pointer) {
        let is_in = |step: &&Step| {
            let size = self.shown_with(step.shown.0, step.shown.1);
            let size = size.map(|of| [of.sizes.page.width, of.sizes.page.height]);
            size.is_none_or(|size| {
                let at = step.space.into([pointer.at.0, pointer.at.1]);
                (0..2).all(|axis| (0.0..f64::from(size[axis])).contains(&at[axis]))
            })
        };
        let left = way
            .iter()
            .rposition(|step| is_in(&step))
            .map_or(0, |at| at + 1);
        for (at, step) in way.iter().enumerate().skip(left).rev() {
            let leaves = Pointer {
                act: Act::Leave,
                moved: Place(0.0, 0.0),
                ..pointer.clone()
            };
            self.points_at(step.shown, step.space, leaves);
            // What is in it heard that before.
            if let Some(next) = way.get(at + 1) {
                self.is_passed(step.shown, next.window);
            }
        }
        if let Some(step) = way.get(left) {
            let around = left.checked_sub(1).map(|at| way[at].space);
            let over = Pointer {
                act: Act::Over,
                moved: Place(0.0, 0.0),
                ..pointer.clone()
            };
            debug_assert!(
                around.is_some() || step.container == tab,
                "the first is in the tab"
            );
            self.points_at(step.container, around.unwrap_or_default(), over);
            self.is_passed(step.container, step.window);
        }
    }

    /// The page leaves this turn of the wheel to the browser. How far down it went, where the person turned it with Ctrl over this document, once.
    pub fn leaves_wheel(&mut self, root: Root, act: u32) -> Option<f64> {
        let is_it = |own: &Passing| {
            own.root == root && own.pointer.number == act && own.pointer.keys.control
        };
        let at = self.hand.iter().position(is_it)?;
        let Act::Wheel { by, .. } = self.hand[at].pointer.act else {
            return None;
        };
        self.hand.remove(at);
        Some(by.1)
    }

    /// The last act that this document was given is not for the frame of that window any more.
    fn is_passed(&mut self, root: Root, window: Navigable) {
        let mut all = self.hand.iter_mut().rev();
        if let Some(act) = all.find(|act| act.root == root) {
            act.to.insert(window);
        }
    }

    /// Gives an act at a place of the tab to a document that stands there.
    fn points_at(&mut self, root: Root, space: Space, mut pointer: Pointer) -> bool {
        let shown = self.shown_with(root.0, root.1);
        let Some((window, axes)) = shown.map(|of| (of.window, of.axes)) else {
            return false;
        };
        let [x, y] = space.into([pointer.at.0, pointer.at.1]);
        pointer.at = Place(x, y);
        scrolls_by(&mut pointer, axes);
        self.person_at(root.0, (window, root.1), Input::Pointer { pointer })
    }

    /// A document asks for all acts of the pointer until its last button is let go, or for that no more. One that the last press did not go to
    /// has none by that.
    pub fn captures(&mut self, (page, of): Root, is_held: bool) {
        let of = self.pages.get(&page).map_or(of, |page| page.outer_of(of));
        let held = self.held.as_mut();
        if let Some(held) = held.filter(|held| held.to() == (page, of)) {
            held.says = Some(is_held);
        }
    }

    /// The page says that an act of the pointer is for the document in this window, which another renderer has, and whose container is in the
    /// document that says so. The act is the one that the person did; the place is the container's word, which places the frame as well. Each goes
    /// into a window once.
    pub fn passes(&mut self, (page, of): Root, passed: Passed) {
        let Some(root) = self.pages.get(&page).map(|page| page.outer_of(of)) else {
            return;
        };
        let mut all = self.hand.iter_mut();
        let act = all.find(|own| own.root == (page, root) && own.pointer.number == passed.act);
        // Those around the document, that which opened it and those that it opened are windows that it knows too, and no act is for them by its word.
        let own = self.pages[&page].roots.get(&root).map(|of| of.window);
        let around = self.windows.root_around(page, passed.window);
        let to = self.windows.shows_document(page, passed.window);
        let to = to.filter(|_| around.is_some() && around == own);
        let (Some(act), Some((shown, window))) = (act, to) else {
            return;
        };
        if shown == page || !act.to.insert(passed.window) {
            return;
        }
        let mut pointer = act.pointer.clone();
        if matches!(pointer.act, Act::Drag | Act::DragLeave | Act::Drop) {
            let document = self.root_at(shown, window);
            let at = [passed.at.0, passed.at.1];
            if let Some(document) = document.filter(|_| matches!(pointer.act, Act::Drag)) {
                self.drag_passes(((page, root), passed.act), ((shown, document), at));
            }
            return;
        }
        let from = std::mem::replace(&mut pointer.at, passed.at);
        if passed.leaves {
            pointer.act = Act::Leave;
        }
        if passed.enters {
            pointer.moved = Place(0.0, 0.0);
        }
        if let Some(document) = self.root_at(shown, window) {
            let axes = self.shown_with(shown, document);
            let axes = axes.map_or_else(Axes::default, |of| of.axes);
            scrolls_by(&mut pointer, axes);
            let is_press = matches!(pointer.act, Act::Press { .. });
            if let Some(held) = self.held.as_mut()
                && held.to() == (page, root)
                && is_press
            {
                let around = held.way.last().map(|step| step.space);
                let from = around.unwrap_or_default().out([from.0, from.1]);
                let by = axes.out([passed.at.0, passed.at.1]);
                held.way.push(Step {
                    container: (page, root),
                    window: passed.window,
                    shown: (shown, document),
                    space: Space {
                        corner: [from[0] - by[0], from[1] - by[1]],
                        axes,
                    },
                });
            }
            self.person_at(shown, (window, document), Input::Pointer { pointer });
            let inputs = self.inputs(shown);
            if let Some(held) = self.held.as_mut().filter(|_| is_press) {
                held.inputs = inputs;
            }
        }
    }

    /// Whether what the person does with the pointer behind a press waits: until the document that has the press, and that has a frame of another renderer
    /// in it, has said whether it is for that. No act is for another document before, and the tab, its window and the other ones have their own.
    /// One that answers nobody ends it as the person leaves its page: see `silent`.
    fn is_awaited(&self, tab: Root) -> bool {
        let Some(held) = self.held.as_ref().filter(|held| held.tab == tab) else {
            return false;
        };
        let to = held.to();
        !self.has_said(to.0, held.inputs) && self.has_far_frame(to)
    }

    /// Whether the page has rested behind so many inputs, and the zone has all that it said of the pointer.
    fn has_said(&self, page: PageId, inputs: u32) -> bool {
        let Some(page) = self.pages.get(&page) else {
            return true;
        };
        let is_of_it = |did: &Did| matches!(did, Did::Passes { .. } | Did::Captures { .. });
        let visit = page.visit.as_ref();
        visit.is_none_or(|visit| visit.has_had(inputs))
            && !page.acts.iter().any(|of| is_of_it(&of.2))
    }

    /// Whether a document of another renderer stands in this one.
    fn has_far_frame(&self, (page, document): Root) -> bool {
        let Some(window) = self.shown_with(page, document).map(|of| of.window) else {
            return false;
        };
        let tab = self.windows.tab_of(page, window);
        let mut all = tab
            .map_or(Vec::new(), |tab| self.windows.roots(tab))
            .into_iter();
        all.any(|(of, inner)| {
            let container = self.windows.container(of, inner);
            container.is_some_and(|(by, window_of)| {
                by == page && self.windows.root_around(by, window_of) == Some(window)
            })
        })
    }

    /// Keeps an act of the pointer that waits, with the moment that it was done at. None for one that does not.
    pub(super) fn keeps_behind(&mut self, tab: Root, input: &Input) -> Option<()> {
        let waits = self.behind.iter().any(|of| of.0 == tab) || self.is_awaited(tab);
        let is_one = waits && matches!(input, Input::Pointer { .. });
        is_one.then(|| (self.behind).push_back((tab, input.clone(), Instant::now())))
    }

    /// Gives the documents what waited behind a press, as far as nothing else does.
    pub fn gives_pointer(&mut self) {
        while let Some((tab, ..)) = self.behind.front()
            && !self.is_awaited(*tab)
        {
            let (tab, input, at) = self.behind.pop_front().expect("just seen");
            self.acted = Some(at);
            self.gives_person(tab, input);
            self.acted = None;
        }
    }

    /// Until when a key waits for the press before it, which may give another document the focus. The browser's own keys are among them, so no longer
    /// than what the press leads to may come.
    pub(super) fn next_key_behind(&self, now: Instant) -> Option<Instant> {
        let held = self.held.as_ref()?;
        let until = held.pressed + ACTIVE;
        (until > now && self.is_awaited(held.tab)).then_some(until)
    }
}

fn scrolls_by(pointer: &mut Pointer, axes: Axes) {
    if let Act::Wheel { by, scrolls } = &mut pointer.act {
        let scale = axes.scale();
        *scrolls = Place(by.0 / scale, by.1 / scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_more_is_left_to_the_one_around_than_the_person_turned() {
        let mut of = Turned::default();
        assert_eq!(of.takes(Place(0.0, 9.0)), None);
        of.adds(Place(0.0, 120.0));
        of.adds(Place(-30.0, 0.0));
        assert_eq!(of.takes(Place(0.0, 100.0)), Some(Place(0.0, 100.0)));
        assert_eq!(of.takes(Place(30.0, -5.0)), None);
        assert_eq!(of.takes(Place(-40.0, 100.0)), Some(Place(-30.0, 20.0)));
        assert_eq!(of.takes(Place(-1.0, 1.0)), None);
    }

    #[test]
    fn a_place_of_the_tab_is_one_of_a_document_that_is_turned() {
        // A quarter turn, twice as large.
        let map = [0.0, 2.0, -2.0, 0.0, 9.0, 9.0].map(Number);
        let space = Space {
            corner: [100.0, 50.0],
            axes: Axes::of(Some(&map)),
        };
        assert_eq!(space.out([10.0, 5.0]), [90.0, 70.0]);
        assert_eq!(space.into([90.0, 70.0]), [10.0, 5.0]);
        assert_eq!(space.axes.scale(), 2.0);
        assert_eq!(Axes([0.1, 0.0, 0.0, 0.1]).scale(), 0.25);
        assert_eq!(Axes([1.0, 0.0, 0.0, 9.0]).scale(), 5.0);
        // One that is seen from its side.
        assert_eq!(Axes([1.0, 1.0, 1.0, 1.0]).into([3.0, 4.0]), [0.0; 2]);
    }
}

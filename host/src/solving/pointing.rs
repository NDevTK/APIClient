//! Which document an act of the pointer is for, where a page's documents are in several renderers: that of the tab has it first, and says where it is
//! over a frame. The one that a press went to may have all until the last button is let go, wherever that is: Chromium's
//! RenderWidgetHostInputEventRouter of 159, `mouse_capture_target_` and `SendMouseEnterOrLeaveEvents`.

use std::collections::BTreeSet;

use apiclient_messages::visit::{Act, Input, Place, Pointer};
use apiclient_messages::windows::Navigable;

use super::{Root, Solving};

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
    /// Whether it asks for all acts from then on.
    is_held: bool,
}

#[derive(Clone)]
struct Step {
    container: Root,
    window: Navigable,
    shown: Root,
    at: [f64; 2],
}

impl Held {
    fn to(&self) -> Root {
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
        let is_its = |held: &Held| held.is_held && held.tab == tab && !held.way.is_empty();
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
                return Some(self.points_at(step.shown, step.at, pointer.clone()));
            }
        }
        if is_over {
            self.held = None;
        }
        if matches!(pointer.act, Act::Press { .. }) {
            self.held = Some(Held {
                tab,
                way: Vec::new(),
                is_held: false,
            });
        }
        None
    }

    /// The pointer is let go where it may be out of the frame that held it: that frame and those around it which it is out of hear that it leaves
    /// them, and the one around those that it is over something there.
    fn comes_back(&mut self, tab: Root, way: &[Step], pointer: &Pointer) {
        let is_in = |step: &&Step| {
            let size = self.shown_with(step.shown.0, step.shown.1);
            let size = size.map(|of| [of.sizes.page.width, of.sizes.page.height]);
            size.is_none_or(|size| {
                let at = [pointer.at.0 - step.at[0], pointer.at.1 - step.at[1]];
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
            self.points_at(step.shown, step.at, leaves);
            // What is in it heard that before.
            if let Some(next) = way.get(at + 1) {
                self.is_passed(step.shown, next.window);
            }
        }
        if let Some(step) = way.get(left) {
            let around = left.checked_sub(1).map(|at| way[at].at);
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
        let Act::Wheel { by } = self.hand[at].pointer.act else {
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
    fn points_at(&mut self, root: Root, at: [f64; 2], mut pointer: Pointer) -> bool {
        let Some(window) = self.shown_with(root.0, root.1).map(|of| of.window) else {
            return false;
        };
        pointer.at = Place(pointer.at.0 - at[0], pointer.at.1 - at[1]);
        self.person_at(root.0, (window, root.1), Input::Pointer { pointer })
    }

    /// A document asks for all acts of the pointer until its last button is let go, or for that no more. One that the last press did not go to
    /// has none by that.
    pub fn captures(&mut self, (page, of): Root, is_held: bool) {
        let of = self.pages.get(&page).map_or(of, |page| page.outer_of(of));
        let held = self.held.as_mut();
        if let Some(held) = held.filter(|held| held.to() == (page, of)) {
            held.is_held = is_held;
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
        let from = std::mem::replace(&mut pointer.at, passed.at);
        if passed.leaves {
            pointer.act = Act::Leave;
        }
        if passed.enters {
            pointer.moved = Place(0.0, 0.0);
        }
        if let Some(document) = self.root_at(shown, window) {
            let is_press = matches!(pointer.act, Act::Press { .. });
            if let Some(held) = self.held.as_mut()
                && held.to() == (page, root)
                && is_press
            {
                let around = held.way.last().map_or([0.0; 2], |step| step.at);
                held.way.push(Step {
                    container: (page, root),
                    window: passed.window,
                    shown: (shown, document),
                    at: [
                        around[0] + from.0 - passed.at.0,
                        around[1] + from.1 - passed.at.1,
                    ],
                });
            }
            self.person_at(shown, (window, document), Input::Pointer { pointer });
        }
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
}

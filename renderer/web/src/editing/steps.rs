//! Where a caret comes to from any place, by a character, a word, a line of the layout and so on. It moves nothing.
//!
//! Residual. Not covered: a place in a box of a line that has nothing in it but a size, as an empty `button` that is edited. The next diff builds:
//! the case of an atomic box in Blink's EndsOfNodeAreVisuallyDistinctPositions. Absence shows as: a letter that comes before the box.

use crate::editing::edits;
use crate::editing::frame_selection::order;
use crate::state::States;
use crate::view::{asked, asked_with_faces};
use crate::window;
use renderer_dom::node::Node;
use renderer_heap::Ref;
use renderer_js::machine::{Early, Step};
use renderer_layout::caret_flow::Walk;
use renderer_layout::caret_steps::{self, Steps};
use renderer_layout::place::Laid;

pub use renderer_layout::caret_flow::Place;
pub use renderer_layout::caret_steps::By;

/// Which way it goes. Left and right are back and forward by how the paragraph goes, as in Chrome 159, whatever the letters between do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Back,
    Forward,
    Left,
    Right,
}

/// Goes over the document, or over the host of edits that the place is in, in which what is not edited is one thing.
pub fn walk<'a>(laid: Laid<'a>, document: Ref<Node>, place: Option<Place>) -> Walk<'a> {
    let states = States {
        store: laid.store,
        mem: laid.mem,
    };
    let is_shut = |laid: Laid<'_>, r| {
        let (store, mem) = (laid.store, laid.mem);
        States { store, mem }.says_edited(r) == Some(false)
    };
    match place.and_then(|place| edits::host_of(states, place)) {
        Some(host) => Walk::within(laid, host, is_shut),
        None => Walk::new(laid, document),
    }
}

/// The ends of what is selected between two places, the first in the tree's order, as Blink's SelectionAdjuster gives them to scripts.
pub fn ends(s: &mut Step<'_, '_>, [start, end]: [Place; 2]) -> Early<[Place; 2]> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        let mut walk = Walk::new(view.laid(), document);
        let first = walk
            .around(start)
            .map(|(flow, stop)| walk.as_start(&flow, stop));
        let last = walk
            .around(end)
            .map(|(flow, stop)| walk.as_end(&flow, stop));
        [first.unwrap_or(start), last.unwrap_or(end)]
    })?;
    Ok(found.unwrap_or([start, end]))
}

/// The word or the paragraph that a place is in, as a double and a triple click choose them.
pub fn unit(s: &mut Step<'_, '_>, place: Place, by: By) -> Early<Option<[Place; 2]>> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        caret_steps::unit(&mut walk(view.laid(), document, Some(place)), place, by)
    })?;
    Ok(found.flatten())
}

/// The place of the caret for any place, or itself where nothing holds one.
pub fn canonical(s: &mut Step<'_, '_>, place: Place) -> Early<Place> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        caret_steps::flow_place(&mut walk(view.laid(), document, Some(place)), place)
    })?;
    Ok(found.flatten().unwrap_or(place))
}

/// The same for a place beside a host that is in none: the next one, or the last before it, which has to be in none either. None where both are.
pub fn canonical_outside(s: &mut Step<'_, '_>, place: Place) -> Early<Option<Place>> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked_with_faces(s, document, |view, advances| {
        let laid = view.laid();
        let states = States {
            store: laid.store,
            mem: laid.mem,
        };
        let is_outside = |place: &Place| edits::host_of(states, *place).is_none();
        let mut walk = Walk::new(laid, document);
        let on = caret_steps::flow_place(&mut walk, place)?;
        if is_outside(&on) {
            return Some(on);
        }
        let mut steps = Steps {
            walk: &mut walk,
            advances,
        };
        let mut beside = |is_on| {
            let found = steps.next(on, By::Character, is_on, None);
            found.map(|found| found.0).filter(is_outside)
        };
        // The host may be the one that ends before the place.
        let is_before = order(laid.mem, on, place).is_lt();
        let next = if is_before { beside(true) } else { None };
        next.or_else(|| beside(false))
    })?;
    Ok(found.flatten())
}

/// Where in the window the caret is at a place: its side at which the text begins, in the middle of its line. None where that is not seen.
pub fn corner(s: &mut Step<'_, '_>, place: Place) -> Early<Option<[f64; 2]>> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked_with_faces(s, document, |view, advances| {
        let mut walk = walk(view.laid(), document, Some(place));
        let (flow, stop) = walk.around(place)?;
        let at = walk.corner(&flow, stop, advances)?;
        let port = view.window();
        let at = [0, 1].map(|axis: usize| (at[axis] - port.at[axis].pixels()) / view.zoom());
        port.sees(at).then_some(at)
    })?;
    Ok(found.flatten())
}

/// From the first place of the document to the last, or of the host that this place is in.
pub fn all(s: &mut Step<'_, '_>, at: Option<Place>) -> Early<Option<[Place; 2]>> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        let mut walk = walk(view.laid(), document, at);
        let (first, last) = (walk.end(false)?, walk.end(true)?);
        let start = walk.as_start(&first, 0);
        let end = walk.as_end(&last, last.stops.len() - 1);
        Some([start, end])
    })?;
    Ok(found.flatten())
}

/// The place that a step from another leads to, and how far right the next one by lines goes on from, given what the last one gave for that.
/// None where nothing holds a caret.
pub fn next(
    s: &mut Step<'_, '_>,
    place: Place,
    by: By,
    way: Way,
    across: Option<f64>,
) -> Early<Option<(Place, Option<f64>)>> {
    let document = window::document(s.interpreter, s.mem);
    let mut work = 0;
    let found = asked_with_faces(s, document, |view, advances| {
        let mut walk = walk(view.laid(), document, Some(place));
        let is_on = match way {
            Way::Back => false,
            Way::Forward => true,
            Way::Left | Way::Right => {
                let is_rtl = walk
                    .around(place)
                    .is_some_and(|(flow, stop)| walk.is_rtl(&flow, stop));
                (way == Way::Right) != is_rtl
            }
        };
        let mut steps = Steps {
            walk: &mut walk,
            advances,
        };
        let found = steps.next(place, by, is_on, across);
        work = walk.work;
        found
    });
    s.work.charge(work);
    Ok(found?.flatten())
}

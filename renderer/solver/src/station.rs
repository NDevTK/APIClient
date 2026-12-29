//! The worlds that a path leaves behind on its way, from which it, or what parted from it later, is made again: docs/scheduler-policy.md.

use crate::explorer::{Explorer, Here};
use crate::way::Way;
use renderer_heap::Root;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// How much work a path does from one of them to the next, in units.
///
/// A placeholder: a path that ran did about 5000 units where that was counted, on Open WebUI, and a way back is half of this where none went.
const APART: u64 = 1 << 16;

/// A world that a path was in.
pub(crate) struct Station {
    /// `None` once it went. Taken while a fork of it is made.
    root: RefCell<Option<Root>>,
    /// What the path was then. Its own `station` is the one before.
    way: Way,
}

impl Drop for Station {
    /// One by one: each has the one before, and a long path has many.
    fn drop(&mut self) {
        let mut next = self.way.station.take();
        while let Some(mut station) = next.and_then(Rc::into_inner) {
            next = station.way.station.take();
        }
    }
}

impl Station {
    /// The last before it on its way that stands.
    fn before(&self) -> Option<&Rc<Station>> {
        let mut at = self.way.station.as_ref();
        while let Some(of) = at.filter(|of| !of.stands()) {
            at = of.way.station.as_ref();
        }
        at
    }

    fn stands(&self) -> bool {
        self.root.borrow().is_some()
    }
}

/// All of them, each behind those that it has before it.
#[derive(Default)]
pub(crate) struct Stations(Vec<Weak<Station>>);

impl Stations {
    /// Lets them go until there is room, those first without which the least is made again: as many units as lie between it and the one before for
    /// each of the paths behind it.
    pub fn let_go(&mut self, has_room: &mut impl FnMut() -> bool) -> bool {
        loop {
            self.0.retain(|of| of.strong_count() > 0);
            let all: Vec<_> = self.0.iter().filter_map(Weak::upgrade).collect();
            let mut behind: HashMap<*const Station, u64> = HashMap::new();
            let mut costs = Vec::new();
            for (at, of) in all.iter().enumerate().rev() {
                // The paths and stations that have it for their last, but for the one here.
                let own = Rc::strong_count(of) as u64 - 1;
                let paths = own + behind.remove(&Rc::as_ptr(of)).unwrap_or(0);
                if let Some(before) = &of.way.station {
                    // It is one of those that this has itself.
                    *behind.entry(Rc::as_ptr(before)).or_default() += paths.saturating_sub(1);
                }
                if of.stands() {
                    let way = of.way.work - of.before().map_or(0, |of| of.way.work);
                    costs.push((paths.saturating_mul(way), at));
                }
            }
            if costs.is_empty() {
                return false;
            }
            costs.sort_unstable();
            for (_, at) in &costs[..costs.len().div_ceil(2)] {
                all[*at].root.borrow_mut().take();
                all[*at].way.let_go();
                if has_room() {
                    return true;
                }
            }
        }
    }
}

impl Explorer<'_> {
    /// The path that is about to go on leaves its world behind, where the last one is far enough back.
    pub(crate) fn leaves_station(&mut self, here: &mut Here) {
        // A person's visit is not made again, and neither is a path that makes a request again. One on its way back has not come to its own yet.
        let is_none = here.is_made_again() || here.way.composing.of.is_some();
        if self.person.is_some() || is_none || !self.heap.has_room() {
            return;
        }
        let before = here.way.station.as_ref().map_or(0, |of| of.way.work);
        if here.way.work - before < APART {
            return;
        }
        let root = RefCell::new(Some(self.world.fork()));
        let way = here.way.clone();
        let station = Rc::new(Station { root, way });
        self.stations.0.push(Rc::downgrade(&station));
        here.way.station = Some(station);
    }

    /// The path as it stood at the last station on its way that stands, with what it is to find and what is to be done to it from there, and that
    /// world. `way`: the path at its start, as [`Way::start`] gives it.
    pub(crate) fn from_station(&mut self, way: &Way) -> Option<(Root, Way)> {
        let mut at = way.station.as_ref();
        while let Some(station) = at {
            let Some(kept) = station.root.borrow_mut().take() else {
                at = station.way.station.as_ref();
                continue;
            };
            self.enter(kept);
            let other = self.world.fork();
            *station.root.borrow_mut() = Some(self.leave());
            let way = way.starts_at(&station.way, station.clone());
            return Some((other, way));
        }
        None
    }
}

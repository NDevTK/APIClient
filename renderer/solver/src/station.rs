//! The worlds that a path leaves behind on its way, from which it, or what parted from it later, is made again: docs/scheduler-policy.md.

use crate::explorer::{Explorer, Here};
use crate::way::{Past, Way};
use renderer_heap::Root;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// How much work a path does from one of them to the next, in units.
///
/// A placeholder: a path that ran did about 5000 units where that was counted, on Open WebUI, and a way back is half of this where none went.
const APART: u64 = 1 << 16;

/// How long before where one stood that went a path which is made again may leave its world in the place of that, in units.
///
/// A placeholder: a turn is of a thousand, and one that is longer than this comes past.
const NEAR: u64 = APART / 32;

/// Where on the way of a path a world of it is kept.
pub(crate) struct Station {
    /// How much work the path had done there. All that has this one on its way came from there, or from further on.
    work: Cell<u64>,
    /// The world and the path as they were. `None` once they went.
    stood: RefCell<Option<(Root, Past)>>,
    before: Option<Rc<Station>>,
}

impl Drop for Station {
    /// One by one: each has the one before, and a long path has many.
    fn drop(&mut self) {
        let mut next = self.before.take();
        while let Some(mut station) = next.and_then(Rc::into_inner) {
            next = station.before.take();
        }
    }
}

impl Station {
    /// All on the way to this one, the last first.
    fn all(self: &Rc<Station>) -> impl Iterator<Item = &Rc<Station>> {
        std::iter::successors(Some(self), |of| of.before.as_ref())
    }

    fn stands(&self) -> bool {
        self.stood.borrow().is_some()
    }

    /// How much is made again of a path that was here, where this one does not stand.
    fn saves(&self) -> u64 {
        let before = self.before.iter().flat_map(Station::all);
        let from = before
            .filter(|of| of.stands())
            .map(|of| of.work.get())
            .next();
        self.work.get() - from.unwrap_or(0)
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
                if let Some(before) = &of.before {
                    // It is one of those that this has itself.
                    *behind.entry(Rc::as_ptr(before)).or_default() += paths.saturating_sub(1);
                }
                if of.stands() {
                    costs.push((paths.saturating_mul(of.saves()), at));
                }
            }
            if costs.is_empty() {
                return false;
            }
            costs.sort_unstable();
            for (_, at) in &costs[..costs.len().div_ceil(2)] {
                all[*at].stood.borrow_mut().take();
                if has_room() {
                    return true;
                }
            }
        }
    }
}

impl Explorer<'_> {
    /// The path that is about to go on leaves its world behind, where the last one is far enough back. One that is made again does so where it left one
    /// before that went since.
    pub(crate) fn leaves_station(&mut self, here: &mut Here) {
        // A person's visit is not made again, and neither is a path that makes a request again.
        if self.person.is_some() || here.way.composing.of.is_some() {
            return;
        }
        if let Some(last) = here.last_station().cloned() {
            let is_behind = |of: &&Rc<Station>| of.work.get() <= here.way.work;
            let ahead = last.all().take_while(|of| !is_behind(of)).last();
            here.way.station = last.all().find(is_behind).cloned();
            let near = ahead.filter(|of| of.work.get() - here.way.work < NEAR && !of.stands());
            if let Some(of) = near.filter(|_| self.heap.has_room()) {
                *of.stood.borrow_mut() = Some((self.world.fork(), here.way.clone().into()));
                of.work.set(here.way.work);
                here.way.station = Some(of.clone());
            }
            return;
        }
        let before = here.way.station.as_ref().map_or(0, |of| of.work.get());
        if here.is_made_again() || here.way.work - before < APART {
            return;
        }
        let has_room = self.heap.has_room();
        let stood = has_room.then(|| (self.world.fork(), here.way.clone().into()));
        let station = Rc::new(Station {
            work: here.way.work.into(),
            stood: stood.into(),
            before: here.way.station.clone(),
        });
        self.stations.0.push(Rc::downgrade(&station));
        here.way.station = Some(station);
    }

    /// The path `way`, which is at its start, as it stood at the last station on the way to `last` that stands, with what it is to find and what is to
    /// be done to it from there, and that world.
    pub(crate) fn at_station(&mut self, way: &Way, last: &Rc<Station>) -> Option<(Root, Way)> {
        let station = last.all().find(|of| of.stands())?;
        let (root, there) = station.stood.borrow_mut().take()?;
        let mut stands = Some(root);
        let other = self.other_of(&mut stands);
        let way = way.starts_at(&there, station.clone());
        *station.stood.borrow_mut() = stands.map(|root| (root, there));
        Some((other?, way))
    }
}

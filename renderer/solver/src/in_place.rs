//! Where else a function is called that asked for nothing where it was found: docs/scheduler-policy.md. In the place of another that the page
//! calls, since who calls a component or a hook has made the ground that it stands on, and does with what it gives what is to be done with it;
//! and from other moments of the page, since what it needs may be there only later, or no more.

use crate::act::{Act, Does};
use crate::explorer::{Explorer, Here, Waiting};
use crate::queue::Rank;
use crate::stand::Stand;
use crate::tally::RETURNED;
use crate::uncalled::{Base, Called, For, MADE, Of, Place, is_naming};
use crate::way::Makes;
use renderer_heap::{Mem, Value};
use renderer_js::closures::{Closure, closures};
use renderer_js::object::ObjectValue;
use renderer_js::store::{Name, Store};
use renderer_page::Held;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// A call of the visit.
struct Meets {
    base: Base,
    /// The number of the code of the function that is called.
    code: u32,
}

/// A place in the page's code where the visit calls functions that have this name where they are taken from: the code, the instruction in it, and
/// the number of the name.
type Site = (u32, u32, Option<u32>);

/// Where a function may be called: at a moment of the page, by the number of its base, or in the place of the calls at a site.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Ground {
    Moment(usize),
    Site(Site),
}

/// In which order they are: whether it names an address, makes one that does, or neither, and when it came.
type Order = (u8, u32);

/// What came of the calls on a ground.
struct Stood {
    ground: Ground,
    /// The number of the moment, or 0.
    moment: usize,
    calls: u32,
    /// How many of them asked for something, or went further there than before: see [`InPlace::went`].
    went: u32,
    /// Those that were not called there, first those that have that name too.
    left: BTreeSet<(bool, Order)>,
}

#[derive(Default)]
pub(crate) struct InPlace {
    /// How many functions the visit called first at each place in its code.
    sites: HashMap<(u32, u32), u32>,
    /// The last call at each site, of those where it called more than one function.
    meets: BTreeMap<Site, Meets>,
    /// Those that are to be called elsewhere.
    wants: BTreeMap<Order, Called>,
    grounds: Vec<Stood>,
    count: u32,
    /// By the name where a function was taken from, how many were called by themselves and ended, and how many of them threw.
    ended: HashMap<Name, (u32, u32)>,
}

/// How many functions of a name have to throw before the others are taken to do so.
///
/// A placeholder.
const FUTILE: u32 = 10;

/// The name of a function in the object that holds it.
pub(crate) fn name_of(store: &Store, mem: &Mem, closure: &Closure) -> Option<Name> {
    let function = Value::object(closure.function);
    Held::of(store, mem, closure.this, function).map(|held| held.name)
}

/// How many calls on other grounds of its sort a ground has to its credit before it has any.
///
/// A placeholder.
const LIKE: f64 = 5.0;

impl Stood {
    /// What part of the calls there goes further, where of those on all grounds of its sort this one does.
    fn value(&self, all: f64) -> f64 {
        (f64::from(self.went) + LIKE * all) / (f64::from(self.calls) + LIKE)
    }

    fn is_site(&self) -> bool {
        matches!(self.ground, Ground::Site(..))
    }
}

impl Ground {
    /// Whether it is there for others than this one: a site where the page calls functions of another name, or of none.
    fn is_unlike(self, called: &Called) -> bool {
        match self {
            Ground::Moment(_) => false,
            Ground::Site((.., name)) => name.is_none() || name != called.name.map(|name| name.0),
        }
    }
}

impl InPlace {
    /// The functions that are next: at each other moment the first that names an address, one of the others, and in the place of another one that
    /// has its name and one that has not.
    pub fn next(&self) -> Vec<(For, Place)> {
        let names = self.grounds.iter().filter_map(|of| {
            let (_, order) = of.left.first().filter(|(_, (tier, _))| *tier == 0)?;
            let why = For::NamesAgain(of.moment);
            (!of.is_site()).then(|| (why, self.wants[order].place))
        });
        let others = [For::Again, For::InPlace, For::Elsewhere].into_iter();
        let others = others.filter_map(|why| {
            let (_, order) = self.ground(why)?;
            Some((why, self.wants[&order].place))
        });
        names.chain(others).collect()
    }

    /// The ground that is worth the most of those that have one left for this reason, and the first of those.
    fn ground(&self, why: For) -> Option<(usize, Order)> {
        let first = (0, 0);
        let (is_site, left) = match why {
            // Those that name an address are for themselves.
            For::Again => (false, (false, (1, 0))..(true, first)),
            For::InPlace => (true, (false, first)..(true, first)),
            For::Elsewhere => (true, (true, first)..(true, (u8::MAX, 0))),
            _ => unreachable!("{why:?} is no reason for another ground"),
        };
        let all = self.grounds.iter().enumerate();
        let like = all.filter(|(_, of)| of.is_site() == is_site);
        let sums = like.clone();
        let (went, calls) = sums.fold((1, 2), |sum, (_, of)| (sum.0 + of.went, sum.1 + of.calls));
        let rate = f64::from(went) / f64::from(calls);
        let like = like.filter_map(|(i, of)| Some((i, of, of.left.range(left.clone()).next()?.1)));
        let best = like.max_by(|(i, a, _), (j, b, _)| {
            let (one, other) = (a.value(rate), b.value(rate));
            one.total_cmp(&other).then(i.cmp(j))
        });
        best.map(|(i, _, order)| (i, order))
    }

    /// Whether one like this is not worth a call by itself: nearly all that have its name threw, and there is a place where they do not.
    pub fn is_futile(&self, name: Option<Name>) -> bool {
        let Some(name) = name else {
            return false;
        };
        let (ended, threw) = self.ended.get(&name).copied().unwrap_or_default();
        let has_place = || self.meets.keys().any(|site| site.2 == Some(name.0));
        threw >= FUTILE && threw * 10 >= ended * 9 && has_place()
    }

    pub fn bases(&mut self) -> impl Iterator<Item = &mut Base> {
        self.meets.values_mut().map(|meets| &mut meets.base)
    }

    /// There is one more ground, which is the moment of this number or a site.
    pub fn stands(&mut self, ground: Ground, moment: usize) {
        let is_site = matches!(ground, Ground::Site(..));
        let all = self.wants.iter().filter(|(_, of)| !is_site || of.threw);
        self.grounds.push(Stood {
            ground,
            moment,
            calls: 0,
            went: 0,
            left: all
                .map(|(order, of)| (ground.is_unlike(of), *order))
                .collect(),
        });
    }

    /// The ground is another moment by now, and something new came since: what asked for nothing there may ask for something.
    pub fn goes_on(&mut self, ground: Ground) {
        let all: BTreeSet<_> = self.wants.keys().map(|order| (false, *order)).collect();
        if let Some(of) = self.at(ground) {
            of.left = all;
        }
    }

    fn at(&mut self, ground: Ground) -> Option<&mut Stood> {
        self.grounds.iter_mut().find(|of| of.ground == ground)
    }

    pub fn calls(&mut self, ground: Ground) {
        if let Some(of) = self.at(ground) {
            of.calls += 1;
        }
    }

    /// The function asked for something on this ground, or returned there where it threw when it was called by itself.
    pub fn went(&mut self, ground: Ground) {
        if let Some(of) = self.at(ground) {
            of.went += 1;
        }
    }

    /// The function asked for something, and needs no other place.
    pub fn has_asked(&mut self, called: &Called) {
        self.went(called.ground);
        let of = self.wants.iter().find(|(_, of)| of.place == called.place);
        if let Some(order) = of.map(|(order, _)| *order) {
            self.forgets(order);
        }
    }

    fn forgets(&mut self, order: Order) {
        self.wants.remove(&order);
        for of in &mut self.grounds {
            of.left.remove(&(false, order));
            of.left.remove(&(true, order));
        }
    }
}

impl Explorer<'_> {
    /// The path is about to call a function that none called before. Where the visit does, at a place in its code where it called others before,
    /// and has the function from an object, others may be called there: those of the page, which no worker has.
    ///
    /// Residual. Not covered: a place in the code of a worker, for the functions of that. The next diff builds: the agent of a [`Ground::Site`], beside
    /// that of the function. Absence shows as: a function of a worker that needs what its caller sets up and says nothing of what it asks for.
    pub(crate) fn meets(&mut self, here: &Here, code: u32) {
        let is_pages = self.world.stack.agent() == 0;
        if !is_pages || !self.calls_uncalled || !here.is_visits() || self.person.is_some() {
            return;
        }
        let Some(met) = self.pages.met(&self.world) else {
            return;
        };
        let count = self.uncalled.in_place.sites.entry(met.site).or_default();
        *count += 1;
        if *count < 2 {
            return;
        }
        let site = (met.site.0, met.site.1, met.held.map(|held| held.name.0));
        let base = self.base(here);
        let in_place = &mut self.uncalled.in_place;
        if in_place.meets.insert(site, Meets { base, code }).is_none() {
            in_place.stands(Ground::Site(site), 0);
        }
        self.waits_to_call();
    }

    /// The path of a call by itself had its first turn, or ended, and the function asked for nothing.
    pub(crate) fn wants_place(&mut self, here: &Here, is_over: bool) {
        let called = here.way.called().expect("a path of a call");
        if called.again.is_some() || called.inside.is_some() {
            return;
        }
        let called = (**called).clone();
        let threw = is_over && self.pages.has_thrown(&mut self.world);
        let was_futile = self.uncalled.in_place.is_futile(called.name);
        if let Some(name) = called.name.filter(|_| is_over) {
            let of = self.uncalled.in_place.ended.entry(name).or_default();
            *of = (of.0 + 1, of.1 + u32::from(threw));
        }
        let is_futile = !was_futile && self.uncalled.in_place.is_futile(called.name);
        self.wants(Called { threw, ..called });
        if is_futile {
            self.leaves_out();
        }
    }

    /// All that wait to be called and are not worth a call by themselves are to be called on other grounds at once.
    pub(crate) fn leaves_out(&mut self) {
        let in_place = &self.uncalled.in_place;
        let is_futile = |of: &Of| matches!(of, Of::Waits(waits) if in_place.is_futile(waits.name));
        let all = self.uncalled.all.iter().filter(|(_, of)| is_futile(of));
        let all: Vec<Place> = all.map(|(place, _)| *place).collect();
        for place in all {
            let Some(Of::Waits(waits)) = self.uncalled.all.insert(place, Of::Over) else {
                unreachable!("it was seen to wait");
            };
            let called = self.called(place, waits, true);
            self.wants(called);
        }
    }

    /// The function is to be called on other grounds.
    pub(crate) fn wants(&mut self, called: Called) {
        let is_class = called.closure.takes(self.store) < 0;
        let of = match is_naming(&self.uncalled.naming, called.place) {
            Some(true) => 0,
            Some(false) => 1,
            None => 2,
        };
        let in_place = &mut self.uncalled.in_place;
        in_place.count += 1;
        let order = (of, in_place.count);
        for of in &mut in_place.grounds {
            // Who returned has what it needs, and no other calls a class in the place of a function.
            if of.ground != called.ground && (!of.is_site() || called.threw && !is_class) {
                of.left.insert((of.ground.is_unlike(&called), order));
            }
        }
        in_place.wants.insert(order, called);
    }

    fn calls_at(&mut self, site: Site, called: Called, why: For) -> Option<Box<Waiting>> {
        let in_place = &mut self.uncalled.in_place;
        let ground = Ground::Site(site);
        let mut of = in_place.meets.remove(&site).expect("it has a place");
        let stand = self.there(&mut of.base, &called.closure);
        let (instead, number) = (Some(of.code), of.base.number);
        let in_place = &mut self.uncalled.in_place;
        in_place.meets.insert(site, of);
        let (stand, at) = stand?;
        in_place.calls(ground);
        let called = Called {
            instead,
            by: None,
            ground,
            again: Some(number),
            ..called
        };
        Some(self.goes_with(stand, at, called, why))
    }

    /// Another path goes on from the ground that is worth the most, and calls the first function there that was not called there. `None` where that
    /// function is not there.
    pub(crate) fn calls_on(&mut self, why: For) -> Option<Box<Waiting>> {
        let in_place = &mut self.uncalled.in_place;
        let (ground, order) = match why {
            For::NamesAgain(moment) => {
                let mut all = in_place.grounds.iter();
                let is_it = |of: &Stood| !of.is_site() && of.moment == moment;
                let ground = all.position(is_it).expect("just seen");
                let first = in_place.grounds[ground].left.first();
                (ground, first.expect("one is next").1)
            }
            _ => {
                let next = in_place.ground(why);
                next.expect("one is next")
            }
        };
        let of = &mut in_place.grounds[ground];
        of.left.remove(&(false, order));
        of.left.remove(&(true, order));
        let ground = of.ground;
        let called = in_place.wants[&order].clone();
        let base = match ground {
            Ground::Site(site) => return self.calls_at(site, called, why),
            Ground::Moment(base) => base,
        };
        let mut bases = std::mem::take(&mut self.uncalled.bases);
        let stand = self.there(&mut bases[base], &called.closure);
        let number = bases[base].number;
        self.uncalled.bases = bases;
        let (stand, at) = stand?;
        let called = Called {
            instead: None,
            by: None,
            ground,
            again: Some(number),
            ..called
        };
        self.uncalled.in_place.calls(ground);
        Some(self.goes_with(stand, at, called, why))
    }

    /// Where the path is to have a call in the place of the one that it is about to do, of the function of this code, it does. Whether it could.
    pub(crate) fn takes_place(&mut self, here: &mut Here, code: u32) -> Option<bool> {
        let is_pages = self.world.stack.agent() == 0;
        here.way
            .meets()
            .filter(|meets| is_pages && *meets == code)?;
        let act = here.way.due.remove(0);
        let Does::Call(called) = &act.does else {
            unreachable!("it calls a function")
        };
        here.way.before = Rc::new(Some(self.world.fork()).into());
        let of = self.finds(called);
        let source = called.source;
        if !of.is_some_and(|of| self.pages.call_in_place(&mut self.world, &of, source)) {
            return Some(false);
        }
        here.way.placed = self.world.now();
        here.way.makes = Makes::default();
        here.way.requests.sets_aside();
        here.way.force();
        here.way.acts.push(act);
        here.way.invites = None;
        here.way.offered = here.way.work;
        Some(true)
    }

    /// The function returned that was called in the place of another. What it made is there by now, and what it needs is set, whatever the page
    /// does with it in the end: those that nothing called are called from here, by paths that leave the rest out.
    pub(crate) fn gave(&mut self, here: &mut Here) {
        if here.way.is_due_inside() {
            let act = here.way.due.remove(0);
            debug_assert!(matches!(act.does, Does::Drops), "it is met by now");
            here.way.acts.push(act);
            return self.drops();
        }
        if here.aim.is_some() || here.is_made_again() {
            return;
        }
        let called = here.way.called().expect("it returned");
        let arm = self.queue.arm(called.to());
        if self.queue.is_to_ask(arm) {
            self.queue.is_of_kind(arm, RETURNED);
        }
        if called.threw {
            self.uncalled.in_place.went(called.ground);
        }
        if !here.way.makes.iter().any(|code| self.is_unknown(code)) {
            return;
        }
        let is_wanted = |code: u32| self.is_unknown(code);
        let before = here.way.before.borrow();
        let (found, looked) = closures(
            &self.world,
            here.way.placed,
            before.as_ref(),
            is_wanted,
            &mut |_, _| (),
        );
        drop(before);
        self.walked += looked as u64;
        self.looked += looked as u64;
        if found.is_empty() {
            return;
        }
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        let at = self.moment(here);
        way.acts.push(Act {
            at,
            does: Does::Drops,
        });
        let other = self.world.fork();
        let mine = self.world.switch(other);
        self.drops();
        let other = self.world.switch(mine);
        let base = self.uncalled.bases.len();
        let number = self.uncalled.number();
        self.uncalled.bases.push(Base {
            at,
            by: self.queue.stage,
            number,
            stand: Stand::at(other, way),
        });
        self.wait_to_be_called(found, base, MADE);
    }

    fn drops(&mut self) {
        self.pages.abandon(&mut self.world);
        self.pages.waits_again(&mut self.world);
    }

    /// The path that goes on from there and has the call at once.
    pub(crate) fn goes_with(
        &mut self,
        mut stand: Stand,
        at: u32,
        called: Called,
        why: For,
    ) -> Box<Waiting> {
        let arm = self.queue.arm(called.to());
        let goes = Of::Goes {
            arm,
            why,
            has_passed: false,
        };
        let place = called.place;
        self.uncalled.all.insert(place, goes);
        let (kind, also) = (self.uncalled).kinds_of_call(why, place, &self.queue.tally);
        self.queue.is_of_kind(arm, kind);
        self.queue.is_also(arm, also);
        self.queue.counts_turn(arm);
        let does = Does::Call(Rc::new(called));
        // One whose world went has all that was done to it before this still ahead.
        debug_assert!(stand.root.is_none() || stand.way.due.is_empty());
        stand.way.due.push(Act { at, does });
        let mut path = Waiting::at(stand);
        path.rank = Rank::of_call(arm);
        self.waits_to_call();
        path.into()
    }
}

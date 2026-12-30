//! What somebody outside of a page does to it once it stands, where nothing of its own is due: the attacker's page posts a message to it,
//! and the person clicks, or fills fields and sends them. A path that stands goes on in one other for each such act, in the order that all paths have. None is ever cut off.

use crate::explorer::{Explorer, Here, Item, Waiting};
use crate::queue::{Arm, Rank, To};
use crate::stand::Stand;
use crate::step::{ATTACKER, Key, Step};
use crate::talk::Proposal;
use crate::uncalled::Called;
use crate::way::{Acting, Way};
use renderer_js::store::{Name, Store};
use renderer_page::service_workers::made::Made;
use renderer_page::source::unnumbered;
use renderer_page::{By, Entered};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// What is done to the page, and when: between two tasks, as it waits or has nothing left to do, at this `Explorer::moment`.
#[derive(Clone, Debug)]
pub(crate) struct Act {
    pub at: u32,
    pub does: Does,
}

#[derive(Clone, Debug)]
pub(crate) enum Does {
    /// The attacker's page, which opened this one, posts a message to it. It is the one of this number on its path.
    Post(u32),
    /// The page hears what a path of another document said: see talk.rs.
    Hears(Rc<Proposal>),
    /// The service worker that is solved hears this, of this number on its path among all of these.
    ///
    /// Residual. Not covered: whose act that is, so its path is taken for one that nobody makes, and is in no finding. The next diff builds: the
    /// link below the scope as a step of an attack. Absence shows as: a worker that answers a link with a text of its address as HTML, of which nothing is said.
    Serve(Made, u32),
    /// The person clicks an element, with the pointer until it is known where that stands. `None`: nobody can.
    Click(Rc<Target>, Option<By>),
    /// They fill the fields first. The way is of the click, and none else is where nobody can do it.
    Fill(Rc<Filled>, Option<By>),
    /// Nobody does it: a function of the page is called that nothing in it was seen to call.
    Call(Rc<Called>),
    /// The page goes on with what it was about to do before that call.
    TakesUp,
    /// What the page would do with what a function gave that was called in the place of another is left out.
    Drops,
    /// One of these, which the page takes there, each with its arm: the one that the path's rank has come for.
    Any(Rc<[(Does, Arm)]>),
}

/// How many milliseconds behind the load of the page, or behind what was done to it last, somebody does something; then after twice as
/// many, and so on. Before the load, and while the page waits for an answer or a worker computes, it is by the work of the path instead.
///
/// A placeholder: what a page does in its first moment, as taking up its markup, is done by then. What settles it is when the last listener of
/// a load stands on the live pages, by their own clocks.
const LOOKS: f64 = 1000.0;

/// The round of the acts on a page that is loaded: all of them are one.
const LOADED: u32 = u32::MAX;

/// How a page stands where somebody may do something to it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Stands {
    /// It has nothing left to do.
    Over,
    /// It waits for its own clock, so many milliseconds.
    Passes(f64),
    /// It waits for an answer, or none of its tasks runs, or a worker of it computes.
    Between,
}

/// An element.
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Target {
    /// Where it stands: see `Pages::takes_clicks`.
    place: Vec<u32>,
    selector: String,
}

/// Fields that the person fills, and what they do then.
#[derive(Debug)]
pub(crate) struct Filled {
    /// Each with how it is filled and the source of what it is given.
    fields: Vec<(Target, Entered, Name)>,
    /// The button that they click, or none where they press Enter in the last field of a text.
    button: Option<Target>,
}

/// The name of a message or of a reply, or of a value in one, without its number; any other name as it is.
pub(crate) fn of_any(store: &Store, name: Name) -> Name {
    let text = store.text(name).to_string();
    let reply = |text: &str| {
        let rest = text.strip_prefix("reply ")?;
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        Some(format!("reply{rest}"))
    };
    let without = unnumbered(&text).or_else(|| reply(&text));
    without.map_or(name, |text| store.name(&text))
}

impl Way {
    /// The page takes these acts now.
    fn takes(&mut self, all: &[(Does, Arm)]) {
        let mut digest = DefaultHasher::new();
        for (does, _) in all {
            match does {
                Does::Click(target, _) => target.selector.hash(&mut digest),
                Does::Fill(filled, _) => {
                    for (target, _, _) in &filled.fields {
                        target.selector.hash(&mut digest);
                    }
                    let button = filled.button.as_ref();
                    button.map(|of| &of.selector).hash(&mut digest);
                }
                Does::Post(_) => "a message".hash(&mut digest),
                Does::Serve(of, _) => of.hash(&mut digest),
                _ => unreachable!("nobody outside of the page does it"),
            }
        }
        let digest = digest.finish();
        let (last, count) = self.takes;
        self.takes = (digest, if last == digest { count + 1 } else { 0 });
    }
}

impl Target {
    fn click(&self, by: Option<By>) -> Step {
        let on = self.selector.clone();
        match by.expect("a finding is made of what somebody can do") {
            By::Pointer => Step::Click { on },
            By::Enter => Step::Press {
                on,
                key: Key::Enter,
            },
            By::Space => Step::Press {
                on,
                key: Key::Space,
            },
        }
    }
}

impl Act {
    /// Whether it is one that somebody can do.
    pub fn is_done(&self) -> bool {
        !matches!(
            self.does,
            Does::Click(_, None)
                | Does::Fill(_, None)
                | Does::Hears(_)
                | Does::Serve(..)
                | Does::Call(_)
                | Does::TakesUp
                | Does::Drops
        )
    }

    /// The sources that are there by it alone.
    pub fn sources(&self, store: &Store) -> Vec<Name> {
        match &self.does {
            Does::Post(number) => renderer_page::message(*number)
                .map(|name| store.name(&name))
                .into(),
            Does::Fill(filled, _) => filled.fields.iter().map(|(_, _, source)| *source).collect(),
            _ => Vec::new(),
        }
    }

    /// The data and the origin of the message that it posts, once a listener of the path has heard that. Until then the path is one that has none.
    pub fn heard(&self, store: &Store, way: &Way) -> Option<[String; 2]> {
        let Does::Post(number) = self.does else {
            return None;
        };
        let held = |name: String| Some(way.source(store.name(&name))?.held.to_string());
        let [data, from] = renderer_page::message(number).map(held);
        data.zip(from).map(<[String; 2]>::from)
    }

    /// The act as steps of a path on which it was done: none for a message that nobody heard, by which nothing went.
    pub fn steps(&self, store: &Store, way: &Way) -> Vec<Step> {
        vec![match &self.does {
            Does::Post(_) => match self.heard(store, way) {
                Some([data, from]) => Step::Post { data, from },
                None => return Vec::new(),
            },
            Does::Click(target, by) => target.click(*by),
            Does::Fill(filled, by) => {
                let mut all = Vec::new();
                let mut last = None;
                for (target, how, source) in &filled.fields {
                    let on = target.selector.clone();
                    let text = way.source(*source).map(|of| of.held.to_string());
                    match (how, text) {
                        (Entered::Tick, _) => all.push(Step::Click { on }),
                        (_, None) => {}
                        (Entered::Choice, Some(text)) => all.push(Step::Choose { on, text }),
                        (Entered::Text | Entered::Moment, Some(text)) => {
                            last = (*how == Entered::Text).then(|| on.clone()).or(last);
                            all.push(Step::Type { on, text });
                        }
                    }
                }
                let key = Key::Enter;
                all.extend(match &filled.button {
                    Some(target) => Some(target.click(*by)),
                    None => last.map(|on| Step::Press { on, key }),
                });
                return all;
            }
            Does::Hears(_) | Does::Serve(..) | Does::Call(_) | Does::TakesUp | Does::Drops => {
                unreachable!("a finding is made of what somebody can do")
            }
            Does::Any(_) => unreachable!("a path has the act that was done"),
        }]
    }
}

/// What came of the next act that a path is to have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Next {
    /// It is to have none.
    Nothing,
    Done,
    /// The page does not take it where it stands: another text led it past that.
    Lost,
}

impl Explorer<'_> {
    /// How much happened on the path that something can be done behind: tasks that began, and waits and acts that it went on from.
    pub(crate) fn moment(&self, here: &Here) -> u32 {
        self.pages.begun(&self.world) + here.way.stood
    }

    /// Has the page rest between two tasks where the next act is due, or where somebody may do something.
    pub(crate) fn rests_between(&mut self, here: &Here) {
        self.rests_where_due(here);
        if here.way.due.is_empty()
            && here.way.acting == Acting::Over
            && self.takes_acts(here)
            && Self::is_time(here)
        {
            self.pages.between = Some(here.looked);
        }
    }

    /// Has the page rest between two tasks where the next act that the path is to have is due.
    pub(crate) fn rests_where_due(&mut self, here: &Here) {
        let meets = here.way.meets();
        self.pages.interpreter.meets = meets.map_or(-1, i64::from);
        let due = here.way.due.first().filter(|_| !here.way.is_due_inside());
        let due = due.map(|next| next.at.saturating_sub(here.way.stood));
        // The task of the last act is over with the next rest between two.
        let is_task = here.way.acting == Acting::Task;
        let acted = here.way.acts.last().filter(|_| is_task);
        let acted = acted.map(|act| act.at + 2 - here.way.stood);
        self.pages.between = acted.or(due);
    }

    fn takes_acts(&self, here: &Here) -> bool {
        self.person.is_none() && here.aim.is_none() && !here.is_made_again()
    }

    /// Whether the path did twice the work since somebody might have done something last.
    fn is_time(here: &Here) -> bool {
        here.way.work >= 2 * here.way.offered
    }

    /// Does the next act that the path is to have, if this is when it had it. `is_over`: nothing comes any more that would be waited for.
    pub(crate) fn acts(&mut self, here: &mut Here, is_over: bool) -> Next {
        let Some(next) = here.way.due.first() else {
            return Next::Nothing;
        };
        if here.way.is_due_inside() {
            return match is_over {
                true => Next::Lost,
                false => Next::Nothing,
            };
        }
        if !is_over && next.at > self.moment(here) {
            return Next::Nothing;
        }
        let mut does = here.way.due.remove(0).does;
        if let Does::Any(all) = does {
            let mut left = all.to_vec();
            (does, _) = left.remove(here.rank.chosen());
            self.waits_for(here, left);
            here.rank.takes();
        }
        let is_done = match &does {
            Does::Post(number) => {
                let origin = format!("https://{ATTACKER}");
                self.pages.post(&mut self.world, *number, &origin);
                self.has_posted = true;
                true
            }
            Does::Hears(of) => {
                let number = here.way.heard().count() + 1;
                self.threw
                    .push((format!("TALK ran {:?} {number}", of.is.place), false));
                let name = format!("said {number} by {}", of.origin);
                if of.is_forced {
                    here.way.force();
                }
                here.way.talks = true;
                let given = (&of.origin[..], &of.value[..], &name[..]);
                self.pages
                    .hears_said(&mut self.world, (of.windows, of.is), given)
            }
            Does::Serve(of, number) => {
                self.pages.makes(&mut self.world, *of, *number);
                here.way.force();
                true
            }
            Does::Click(target, _) => {
                self.has_clicked = true;
                self.pages.click(&mut self.world, &target.place)
            }
            Does::Fill(filled, _) => {
                self.has_filled = true;
                let fields = filled.fields.iter();
                let fields = fields.map(|(target, _, source)| (&target.place[..], *source));
                let button = filled.button.as_ref().map(|target| &target.place[..]);
                self.pages.fill(&mut self.world, fields, button)
            }
            Does::Call(called) => {
                let called = called.clone();
                self.call(here, &called)
            }
            Does::TakesUp => {
                here.way.requests.takes_up();
                self.pages.takes_aside(&mut self.world);
                true
            }
            Does::Any(_) | Does::Drops => {
                unreachable!("it is due elsewhere, or one was found for it")
            }
        };
        if !is_done {
            return Next::Lost;
        }
        let at = self.moment(here);
        here.way.acting = match does {
            Does::Call(_) | Does::TakesUp | Does::Any(_) | Does::Drops => Acting::Over,
            _ if here.way.rounds == LOADED => Acting::Stood,
            Does::Post(_) | Does::Hears(_) | Does::Serve(..) | Does::Click(..) | Does::Fill(..) => {
                Acting::Task
            }
        };
        here.way.acts.push(Act { at, does });
        here.way.stood += 1;
        here.way.invites = None;
        here.way.offered = here.way.work;
        Next::Done
    }

    /// How the last act is done, now that it is known where its element stands. What the page does at an element that nobody can click is
    /// of a forced path. Whether the path goes on: an attack does not that way.
    pub(crate) fn acts_by(&mut self, here: &mut Here, by: Option<By>) -> bool {
        let act = here.way.acts.last_mut().map(|act| &mut act.does);
        let (target, way) = match act {
            Some(Does::Click(target, way)) => (&**target, way),
            Some(Does::Fill(filled, way)) => {
                (filled.button.as_ref().expect("Enter is no click"), way)
            }
            _ => unreachable!("a click was asked for"),
        };
        *way = by;
        let on = target.selector.clone();
        if by.is_some() {
            self.reached.insert(on);
        } else {
            self.unreached.insert(on);
            here.way.force();
        }
        by.is_some() || here.attack().is_none()
    }

    /// What may be done to the page as it stands, and the arm that each is.
    fn taken(&mut self, here: &Here) -> Vec<(Does, Arm)> {
        let mut all = Vec::new();
        let round = here.way.rounds;
        if !self.is_apart && self.pages.hears_messages(&mut self.world) {
            let acts = here.way.acts.iter();
            let posts = acts.filter(|act| matches!(act.does, Does::Post(_)));
            let arm = self.queue.arm(To::Message(round));
            all.push((Does::Post(posts.count() as u32 + 1), arm));
        }
        for of in self.pages.serves(&mut self.world) {
            let acts = here.way.acts.iter();
            let served = acts.filter(|act| matches!(act.does, Does::Serve(..)));
            let arm = self.queue.arm(To::Serve(of, round));
            all.push((Does::Serve(of, served.count() as u32 + 1), arm));
        }
        // An arm that had no turn goes by its age: what a page asks a person to fill in is what they came for.
        for entries in self.pages.takes_entries(&mut self.world) {
            let target = |(place, selector): (&Vec<u32>, &String)| Target {
                place: place.clone(),
                selector: selector.clone(),
            };
            let fields = || {
                let fields = entries.fields.iter();
                fields.map(|of| (target((&of.place, &of.selector)), of.how, of.source))
            };
            for of in &entries.fields {
                let offers = of.offers.clone().map(|offers| (of.source, offers));
                self.offers.extend(offers);
            }
            let buttons = entries.buttons.iter();
            let buttons =
                buttons.map(|(place, selector, kind)| (Some(target((place, selector))), *kind));
            let has_text = fields().any(|(_, how, _)| how == Entered::Text);
            let enter = has_text.then_some((None, entries.kind));
            for (button, kind) in buttons.chain(enter) {
                let arm = self.queue.arm(To::Fill(kind, button.is_some(), round));
                let fields = fields().collect();
                let filled = Rc::new(Filled { fields, button });
                all.push((Does::Fill(filled, Some(By::Pointer)), arm));
            }
        }
        for (place, selector, kind) in self.pages.takes_clicks(&mut self.world) {
            let target = Rc::new(Target { place, selector });
            let arm = self.queue.arm(To::Click(kind, round));
            all.push((Does::Click(target, Some(By::Pointer)), arm));
        }
        all
    }

    /// The page stands on this path. Another goes on from here for each thing that may be done to it, if this is when somebody would do
    /// something: docs/scheduler-policy.md.
    pub(crate) fn invites(&mut self, here: &mut Here, stands: Stands) {
        if !self.takes_acts(here) {
            return;
        }
        let is_over = stands == Stands::Over;
        if is_over {
            self.stands_in_talk(here);
        }
        self.finds_uncalled(here, stands);
        if is_over && here.is_visits() {
            self.sees_end(here);
        }
        // What somebody does to the page behind a call that nobody made is nobody's either.
        if here.way.called().is_some() {
            return;
        }
        let is_loaded = self.pages.is_loaded(&self.world);
        match stands {
            Stands::Over => here.way.rounds = LOADED,
            Stands::Passes(time) if is_loaded => {
                let now = self.since();
                let (at, wait) = here.way.invites.unwrap_or((now + LOOKS, LOOKS));
                let is_now = at <= now + time;
                here.way.invites = Some(match is_now {
                    true => (at.max(now) + 2.0 * wait, 2.0 * wait),
                    false => (at, wait),
                });
                if !is_now {
                    return;
                }
                here.way.rounds = LOADED;
                self.stands_in_talk(here);
            }
            // The more its scripts did since the last time, the more of what is there hears by now.
            _ => {
                if !Self::is_time(here) || !self.pages.is_shown(&mut self.world) {
                    return;
                }
                here.way.offered = here.way.work;
                let all = self.taken(here);
                here.way.takes(&all);
                if !all.is_empty() {
                    here.way.rounds += u32::from(here.way.rounds < LOADED - 1);
                    self.waits_for(here, all);
                }
                return;
            }
        }
        self.has_stood |= here.is_visits();
        self.tells_attacked();
        let all = self.taken(here);
        here.way.takes(&all);
        self.waits_for(here, all);
    }

    /// Has a path wait that does one of these acts here.
    fn waits_for(&mut self, here: &Here, all: Vec<(Does, Arm)>) {
        if all.is_empty() {
            return;
        }
        let arms: Rc<[Arm]> = all.iter().map(|(_, arm)| *arm).collect();
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        way.repeats = way.takes.1;
        way.due = vec![Act {
            at: self.moment(here),
            does: Does::Any(all.into()),
        }]
        .into();
        let other = self.world.fork();
        let mine = self.world.switch(other);
        self.pages.waits_again(&mut self.world);
        let other = self.world.switch(mine);
        let rank = Rank::of(arms, &way);
        let mut path = Waiting::at(Stand::at(other, way));
        path.rank = rank;
        self.queue.put(Item::World(path.into()));
    }
}

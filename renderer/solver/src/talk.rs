//! What the paths of a page say to the documents of other renderers, and what they hear of the paths of those: docs/renderer-design.md section 12 "What the solver
//! does with them". Beside what the visits of two documents said to each other, which each of them is told (told.rs), a path of the one says what it does,
//! and a path of the other that stood where this is the next word goes on with that. Neither waits: each stays where it stood too, for another next word.
//!
//! Residual. Not covered: whose text an unknown one in such a message is. It is a source of its own here, held to what the sender's path had there. The next
//! diff builds: the question to the sender which text leads it to one. Absence shows as: a text of an attacker that goes through one document into another, and
//! is in no finding there.
//!
//! Residual. Not covered: what is said back to a path of a function that nobody called. The next diff builds: such a path as one that others go on from. Absence shows
//! as: a call that asks a frame for something, and nothing of what the page does with it.

use crate::act::{Act, Does};
use crate::explorer::{Explorer, Here, Item, Waiting};
use crate::queue::{Rank, To};
use crate::uncalled::Base;
use renderer_page::{Asked, Event, Said, Talk, Use};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// A message that a path posted which the visit does not take.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Proposal {
    /// The number of the window of this renderer, and of the other one.
    pub windows: [u32; 2],
    /// The origin of who is to have it, or `*`. Where it comes, that of who said it, by the zone's record.
    pub origin: String,
    pub value: Vec<u8>,
    pub is: Event,
    /// What was said there before it, and the last that its path had heard from there.
    pub before: Event,
    pub heard: Event,
    /// Whether somebody forced the path, or nobody knew a text in it.
    pub is_forced: bool,
    /// The origins of the documents that this path had heard, each of which has to be there for it.
    pub with: Vec<String>,
}

impl Proposal {
    /// What tells it from messages of another kind: its texts without their digits, as far as they are short.
    ///
    /// A placeholder: what a kind of message is, no real page was asked.
    fn kind(&self) -> u64 {
        const SHORT: usize = 40;
        let mut digest = DefaultHasher::new();
        self.windows.hash(&mut digest);
        for (_, text) in renderer_page::texts_of(&self.value) {
            let is_short = text.len() <= SHORT;
            let letters = text.into_iter().filter(|unit| !(48..58).contains(unit));
            let letters: Vec<u16> = letters.take(SHORT).collect();
            is_short.then_some(letters).hash(&mut digest);
        }
        digest.finish()
    }
}

/// Where a path stands, for another to go on from there with what is said next.
struct Stood {
    base: Base,
    talks: Vec<Talk>,
    is_visits: bool,
}

impl Stood {
    fn talk(&self, windows: [u32; 2]) -> Talk {
        let mut all = self.talks.iter();
        let none = Talk {
            windows,
            count: 0,
            heard: Event::default(),
        };
        all.find(|of| of.windows == windows)
            .copied()
            .unwrap_or(none)
    }
}

#[derive(Default)]
pub(crate) struct Talks {
    /// What tells the messages of the visit's path from any others, one after the other: see `Pages::posted_behind`.
    visit: Vec<u32>,
    /// Each window that a document of the visit has a container for, with the places of the requests that it was led to.
    frames: HashMap<u32, Vec<u32>>,
    /// The places of the messages that the visit heard, by the windows.
    told: HashMap<[u32; 2], Vec<u32>>,
    /// What was said by now, each with the last that was heard before, and whether by none but paths that somebody forced.
    is_said: HashMap<(Event, Event), bool>,
    says: Vec<Proposal>,
    come: Vec<Rc<Proposal>>,
    /// Those that come behind this one.
    behind: HashMap<([u32; 2], Event), Vec<usize>>,
    /// Those that come behind one of the visit.
    behind_visits: HashMap<[u32; 2], Vec<usize>>,
    stood: Vec<Stood>,
    /// The place of the one that stands so, and of those that heard this last.
    lines: HashMap<(bool, u64), usize>,
    heard: HashMap<([u32; 2], Event), Vec<usize>>,
    /// Which of the messages went to which of those that stand, and where each went last.
    went: HashSet<(usize, usize)>,
    last: HashMap<usize, usize>,
    /// Those that may go to one that stands since this turn, each with its place.
    owed: Vec<(usize, usize)>,
}

impl Talks {
    /// The last that the visit heard by the one with this place.
    fn told_by(&self, windows: [u32; 2], place: u32) -> Event {
        let all = self.told.get(&windows).map_or(&[][..], |all| all);
        let count = all.partition_point(|of| *of <= place);
        Event {
            place: count.checked_sub(1).map_or(0, |last| all[last]),
            digest: None,
        }
    }

    /// Whether this is the next word where that path stands: it heard what was said there before it, and said what this may answer. One that answers nothing but
    /// what the visit said is for the path that did as the visit.
    fn fits(&self, of: &Proposal, stood: &Stood) -> bool {
        let talk = stood.talk(of.windows);
        let before = match of.before.digest {
            Some(_) => of.before,
            None => self.told_by(of.windows, of.before.place),
        };
        let has_said = match of.heard.digest {
            Some(digest) => stood.base.stand.way.said.get(digest).is_some(),
            None => {
                let is_its = stood.is_visits || of.before.digest.is_some();
                is_its && talk.count >= of.heard.place
            }
        };
        talk.heard == before && has_said
    }

    /// All that hold a world.
    pub fn bases(&mut self) -> impl Iterator<Item = &mut Base> {
        self.stood.iter_mut().map(|of| &mut of.base)
    }
}

impl Explorer<'_> {
    /// What paths said since this was asked last. Each goes to the solver of the document that is to have it, and comes there by [`Explorer::is_proposed`].
    pub fn proposes(&mut self) -> Vec<Proposal> {
        std::mem::take(&mut self.talks.says)
    }

    /// A path of another document's solver said this.
    pub fn is_proposed(&mut self, of: Proposal) {
        let (at, windows) = (self.talks.come.len(), of.windows);
        let texts: Vec<String> = renderer_page::texts_of(&of.value)
            .into_iter()
            .take(12)
            .map(|(_, of)| String::from_utf16_lossy(&of).chars().take(12).collect())
            .collect();
        self.threw.push((
            format!(
                "TALK come {at} {:?} b{:?} h{:?} f{} {}",
                of.windows,
                (of.before.place, of.before.digest.is_some()),
                (of.heard.place, of.heard.digest.is_some()),
                of.is_forced,
                texts.join("|")
            ),
            false,
        ));
        let talks = &mut self.talks;
        match of.before.digest {
            Some(_) => {
                let behind = talks.behind.entry((windows, of.before));
                behind.or_default().push(at);
            }
            None => {
                let behind = talks.behind_visits.entry(windows);
                behind.or_default().push(at);
            }
        }
        let before = match of.before.digest {
            Some(_) => of.before,
            None => talks.told_by(windows, of.before.place),
        };
        talks.come.push(of.into());
        let mut all = match talks.heard.get(&(windows, before)) {
            Some(all) => all.clone(),
            // No window had heard anything of that one there.
            None if before == Event::default() => (0..talks.stood.len()).collect(),
            None => Vec::new(),
        };
        // The last that stood so heard most.
        all.reverse();
        for stood in all {
            self.goes_to(at, stood);
        }
    }

    /// The visit was told of a message.
    pub(crate) fn was_told(&mut self, windows: [u32; 2], place: u32) {
        self.threw
            .push((format!("TALK told {windows:?} {place}"), false));
        let all = self.talks.told.entry(windows).or_default();
        debug_assert!(
            all.last().is_none_or(|last| *last < place),
            "it comes later"
        );
        all.push(place);
    }

    /// Between two turns: what had come before goes to those that stood in the last.
    pub(crate) fn goes_to_owed(&mut self) {
        for (message, at) in std::mem::take(&mut self.talks.owed) {
            self.goes_to(message, at);
        }
    }

    /// Another path goes on from there with this message, if it is the next word. One that answers something goes to all that said that. Any other goes to
    /// one: what a third document said to the page meanwhile is not what it is about.
    fn goes_to(&mut self, message: usize, at: usize) {
        let of = self.talks.come[message].clone();
        let is_there = |at: &usize| {
            let stands = &self.talks.stood[*at].base.stand;
            !stands.way.is_replaced(self.marked)
        };
        if of.heard.digest.is_none() && self.talks.last.get(&message).is_some_and(is_there) {
            return;
        }
        let stood = &self.talks.stood[at];
        let why = format!(
            "TALK try {message} at {at} v{} r{} fits {} {:?} by {:?}",
            stood.is_visits,
            stood.base.stand.way.is_replaced(self.marked),
            self.talks.fits(&of, stood),
            stood.talk(of.windows),
            self.talks.told_by(of.windows, of.before.place)
        );
        self.threw.push((why, false));
        let stood = &self.talks.stood[at];
        if stood.base.stand.way.is_replaced(self.marked)
            || !self.talks.fits(&of, stood)
            || !self.talks.went.insert((message, at))
        {
            return;
        }
        self.talks.last.insert(message, at);
        self.threw.push((
            format!(
                "TALK went {message} to {at} v{}",
                self.talks.stood[at].is_visits
            ),
            false,
        ));
        let mut all = std::mem::take(&mut self.talks.stood);
        let base = &mut all[at].base;
        let mut stand = self.beside(&mut base.stand);
        let act = Act {
            at: base.at,
            does: Does::Hears(of.clone()),
        };
        self.talks.stood = all;
        // One whose world went has all that was done to it before this still ahead.
        debug_assert!(stand.root.is_none() || stand.way.due.is_empty());
        stand.way.due.push(act);
        let arm = self.queue.arm(To::Said(of.kind()));
        let rank = Rank::of([arm].into(), &stand.way);
        let mut path = Waiting::at(stand);
        path.rank = rank;
        self.queue.put(Item::World(path.into()));
    }

    /// The path has nothing of its own to do now, or is about to hear more: what is said next to one that stands so goes on from here.
    pub(crate) fn stands_in_talk(&mut self, here: &Here) {
        let is_visits = here.is_visits();
        if self.person.is_some()
            || here.is_made_again()
            || here.attack().is_some()
            || here.way.called().is_some()
            || !(is_visits || here.way.talks)
            || !self.pages.has_others(&self.world)
        {
            return;
        }
        let talks = self.pages.talks(&self.world);
        self.threw.push((
            format!(
                "TALK stands v{is_visits} t{} {:?}",
                self.since(),
                talks
                    .iter()
                    .map(|of| (of.windows, of.count, of.heard.place))
                    .collect::<Vec<_>>()
            ),
            false,
        ));
        let mut digest = DefaultHasher::new();
        talks.hash(&mut digest);
        let line = digest.finish();
        let base = self.base(here);
        let stood = Stood {
            base,
            is_visits,
            talks,
        };
        if let Some(at) = self.talks.lines.get(&(is_visits, line)) {
            let other = &mut self.talks.stood[*at];
            if is_visits {
                *other = stood;
                return;
            }
            // Where a text leads now to where that one had to be given an answer, this one goes on in its place.
            if !other.base.stand.way.is_replaced(self.marked) {
                return;
            }
        }
        let at = self.talks.stood.len();
        self.talks.lines.insert((is_visits, line), at);
        let mut waits = Vec::new();
        for of in &stood.talks {
            let heard = self.talks.heard.entry((of.windows, of.heard));
            heard.or_default().push(at);
            let behind = match of.heard.digest {
                Some(_) => self.talks.behind.get(&(of.windows, of.heard)),
                None => self.talks.behind_visits.get(&of.windows),
            };
            waits.extend(behind.into_iter().flatten().copied());
        }
        let is_known = |windows: &[u32; 2]| stood.talks.iter().any(|of| of.windows == *windows);
        let others = self.talks.behind_visits.iter();
        let others = others.filter(|(windows, _)| !is_known(windows));
        waits.extend(others.flat_map(|(_, all)| all));
        waits.sort_unstable();
        self.talks.stood.push(stood);
        let waits = waits.into_iter().map(|message| (message, at));
        self.talks.owed.extend(waits);
    }

    /// Notes what the path posted in this step.
    pub(crate) fn has_said(&mut self, here: &mut Here) {
        if here.is_visits() {
            let behind = self.talks.visit.len() as u32;
            let new = self.pages.posted_behind(&self.world, behind);
            self.talks.visit.extend(new);
        }
        for said in self.pages.takes_said() {
            self.says_on(here, said);
        }
    }

    fn says_on(&mut self, here: &mut Here, said: Said) {
        let Said {
            windows,
            target,
            value,
            is,
            count,
            before,
            heard,
        } = said;
        let is_known = windows
            .iter()
            .all(|window| self.is_visits_window(here, *window));
        if !is_known || self.person.is_some() || here.attack().is_some() {
            return;
        }
        let is_visits = |of: Event| {
            let at = (of.place as usize).checked_sub(1);
            at.is_none_or(|at| self.talks.visit.get(at).copied() == of.digest)
        };
        if is_visits(is) {
            return;
        }
        let before = match is_visits(before) {
            true => Event {
                place: count,
                digest: None,
            },
            false => before,
        };
        here.way.talks = true;
        let digest = is.digest.expect("it is no message of the visit");
        here.way.said.set(digest, ());
        if here.is_made_again() {
            return;
        }
        let mut texts = renderer_page::texts_of(&value).into_iter();
        let is_forced = here.way.given() > 0 || texts.any(|(is_sought, _)| is_sought);
        // One that a visit may say after all is said once more.
        let known = self.talks.is_said.get(&(is, heard));
        if known.is_some_and(|was| !was || is_forced) {
            return;
        }
        self.talks.is_said.insert((is, heard), is_forced);
        self.threw.push((
            format!(
                "TALK says {windows:?} b{:?} h{:?} f{is_forced} w{}",
                (before.place, before.digest.is_some()),
                (heard.place, heard.digest.is_some()),
                here.way.heard().count()
            ),
            false,
        ));
        self.talks.says.push(Proposal {
            windows,
            origin: target,
            value,
            is,
            before,
            heard,
            is_forced,
            with: here.way.heard_of(),
        });
    }

    /// The page asks for the document of a frame.
    pub(crate) fn has_frame(&mut self, here: &mut Here, asked: Asked, entry: Option<u32>) {
        let sent = self.pages.sent(&self.world, asked);
        let (Some(frame), Some(entry)) =
            (sent.frame.filter(|_| asked.purpose == Use::Frame), entry)
        else {
            return;
        };
        let all = self.talks.frames.entry(frame.window);
        if here.is_visits() {
            all.or_default().push(entry);
        } else if !all.or_default().contains(&entry) {
            here.way.own_frames.set(frame.window, ());
        }
    }

    /// Whether the path has the window that the visit knows by this number.
    fn is_visits_window(&self, here: &Here, window: u32) -> bool {
        let is_own = (self.talks.frames.get(&window)).is_some_and(|all| !all.is_empty());
        renderer_page::is_given(window)
            || window == 0
            || is_own && here.way.own_frames.get(window).is_none()
    }
}

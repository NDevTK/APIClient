//! What the visit heard of the page's other renderers: the windows there, what they post, and what other tabs store. A path that nobody forced hears each as the
//! visit did, at the moment that it came or once it stands behind that, and in their order. It is an answer that nothing on the path asked for by itself, so
//! it is one of a request that every path has open from its beginning (`TOLD`).
//!
//! What another document says may answer what this one said to it. So the solver's own path of the visit hears a thing once it has posted as many messages as
//! the visit had, and any other path only what that one had, if it posted the same until there.
//!
//! Residual. Not covered: what the visit posted because the person did something, and what is answered to that. The next diff builds: the zone says of a message
//! which ones it was posted behind. Absence shows as: a button that opens a sign-in in a frame, and nothing of what the page does with its word.
//!
//! What a path says that is not the visit's is no input of these: see talk.rs.
//!
//! Residual. Not covered: a document of this origin that comes into a frame of another renderer. The next diff builds: it is opened and read on the paths as on
//! the visit. Absence shows as: an endpoint that only the second document of an embedded site asks for.

use crate::act::Stands;
use crate::explorer::{Explorer, Here, Waiting, is_visits};
use crate::network::{Given, Marks, TOLD};
use crate::person::{Input, Posted};
use crate::way::Way;
use renderer_page::{Became, Comes};

#[derive(Default)]
pub(crate) struct Told {
    all: Vec<Input>,
    /// Of each that the path of the visit had by now, what that one had posted to other renderers by then: `Pages::posted_first`.
    fits: Vec<u32>,
}

impl Told {
    pub fn get(&self, number: u32) -> &Input {
        &self.all[number as usize]
    }

    /// Whether who posts this had posted before it.
    fn is_again(&self, number: u32) -> bool {
        let from = |of: &Input| match of {
            Input::Posted(Posted { from, .. }) => Some(from.clone()),
            _ => None,
        };
        let (before, rest) = self.all.split_at(number as usize);
        let own = rest.first().and_then(from);
        own.is_some() && before.iter().any(|of| from(of) == own)
    }
}

/// The windows that have to be there for this to be heard.
fn windows(of: &Input) -> [u32; 2] {
    match of {
        Input::Windows(became) => match became {
            Became::Enters { around, .. } => [*around, 0],
            Became::Opens { opener, .. } => [opener.unwrap_or(0), 0],
            Became::Opener { window, opener } => [*window, opener.unwrap_or(0)],
            Became::Named { window, .. }
            | Became::Leaves { window }
            | Became::Local { window }
            | Became::Shows { window, .. } => [*window, 0],
        },
        Input::Posted(Posted {
            from: crate::Sender::Window(windows),
            ..
        }) => *windows,
        _ => [0; 2],
    }
}

impl Explorer<'_> {
    /// The visit heard this of other renderers, so many milliseconds after the page began.
    pub fn is_told(&mut self, at: f64, input: Input) {
        let is_heard = matches!(
            input,
            Input::Windows(_) | Input::Posted(_) | Input::PortCloses(_) | Input::Stored { .. }
        );
        if !is_heard {
            return;
        }
        if let Input::Posted(Posted {
            from: crate::Sender::Window([from, to]),
            place,
            ..
        }) = &input
        {
            self.was_told([*to, *from], *place);
        }
        let number = u32::try_from(self.told.all.len()).expect("what is in memory");
        self.told.all.push(input);
        let at = self.pages.interpreter.start + at;
        let is_window = matches!(self.told.get(number), Input::Windows(_));
        self.network.has_told(Comes::Told(number), at);
        // No script hears of a window. Who looks at it does so at a moment of its own.
        if !is_window {
            self.wakes_told(is_visits);
        }
    }

    /// Lets the paths go on that wait, of those that hear what the visit did and are such.
    fn wakes_told(&mut self, is_such: impl Fn(&Way) -> bool) {
        let hears = |path: &mut Waiting| {
            let way = &path.stand.way;
            !Marks::of(way).forced && is_such(way)
        };
        for (is_at_end, mut path) in self.network.lets_go(hears) {
            path.rank.hears = is_at_end;
            self.counts.heard[1] += u64::from(is_at_end);
            self.goes_on(path.into());
        }
    }

    /// Whether the path may hear the one of this number now.
    pub(crate) fn may_hear(&self, here: &Here, number: u32) -> bool {
        let next = self.told.all.get(number as usize);
        let is_forced = Marks::of(&here.way).forced;
        // What the visit heard next was said to who had not heard this.
        let Some(next) = next.filter(|_| !is_forced && here.way.heard().next().is_none()) else {
            return false;
        };
        let read = match next {
            Input::Posted(of) => of.read,
            _ => 0,
        };
        let is_there = |window: u32| self.pages.has_window(&self.world, window);
        let posted = self.pages.posted_first(&self.world, read);
        windows(next).into_iter().all(is_there)
            && match self.told.fits.get(number as usize) {
                Some(fits) => posted == Some(*fits),
                None => here.is_visits() && posted.is_some(),
            }
    }

    /// The path has nothing left to do by itself. Whether it hears what comes next of these, which it does where it did as it is made again.
    pub(crate) fn hears_told(&mut self, here: &mut Here) -> bool {
        let next = match here.is_made_again() {
            true => here.given_next(),
            false => self.next_answer(here),
        };
        let Some(given) = next.filter(|given| given.id() == TOLD) else {
            return false;
        };
        self.passes_to_told(here, &given);
        self.give_answer(here, given);
        here.ticks |= self.was_told_again(&given);
        here.way.stood += 1;
        true
    }

    /// Until this one comes the page stands, and somebody may do something to it.
    pub(crate) fn passes_to_told(&mut self, here: &mut Here, given: &Given) {
        let passes = given.at - self.time();
        if given.id() != TOLD {
            return;
        }
        if passes > 0.0 {
            self.invites(here, Stands::Passes(passes));
        }
        if matches!(self.told.get(given.heard()), Input::Posted(_)) {
            self.stands_in_talk(here);
        }
    }

    /// Whether it is a further word of who had said something before.
    pub(crate) fn was_told_again(&self, given: &Given) -> bool {
        given.id() == TOLD && self.told.is_again(given.heard())
    }

    /// The path has this one next. The others that posted the same hear it behind the visit's own.
    pub(crate) fn has_heard(&mut self, here: &Here, number: u32) {
        if self.told.fits.len() != number as usize {
            return;
        }
        debug_assert!(
            here.is_visits(),
            "a path heard of another renderer what that of the visit had not"
        );
        let read = match self.told.get(number) {
            Input::Posted(Posted { read, .. }) => *read,
            _ => 0,
        };
        let posted = self.pages.posted_first(&self.world, read);
        let posted = posted.expect("it had posted what this may answer");
        self.told.fits.push(posted);
        if !matches!(self.told.get(number), Input::Windows(_)) {
            self.wakes_told(|way| !is_visits(way));
        }
    }

    /// Whether the path, which has nothing left to do, goes on once another renderer says something: it is one that hears it, there is one, and a script of it
    /// listens. That of the visit goes on in any case, since the others hear only what that one had.
    pub(crate) fn hears_later(&mut self, here: &Here) -> bool {
        self.person.is_none()
            && here.aim.is_none()
            && here.way.called().is_none()
            && here.way.composing.of.is_none()
            && !Marks::of(&here.way).forced
            && self.pages.has_others(&self.world)
            && (here.is_visits() || self.pages.listens_to_others(&mut self.world))
    }
}

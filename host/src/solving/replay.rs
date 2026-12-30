//! The requests of a visit, for the solver's own run of the same path in another renderer: a request that the visit made too has the
//! visit's answer, which took as long, so the two paths go on alike (renderer/solver/src/network.rs). Nothing leaves a second time.

use super::requests::Namer;
use super::seen;
use apiclient_messages::Request;
use apiclient_messages::own::Own;
use apiclient_messages::sockets::Hears;
use apiclient_renderer::{Answer, Asked, Comes};
use crypto::digest::EvpMd;

/// What comes of a request that has more than one answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Came {
    Socket(Hears),
    Stream(Comes),
    /// The document of a frame that is elsewhere is loaded.
    FrameLoaded,
}

impl Came {
    /// Whether nothing comes behind it.
    pub fn is_last(&self) -> bool {
        match self {
            Came::Socket(hears) => hears.is_last(),
            Came::Stream(comes) => matches!(comes, Comes::Ends(..) | Comes::Forbidden(_)),
            Came::FrameLoaded => true,
        }
    }

    /// How many bytes it has, about.
    fn weight(&self) -> usize {
        const BESIDE: usize = 64;
        BESIDE
            + match self {
                Came::Socket(Hears::Piece { bytes, .. }) => bytes.len(),
                Came::Stream(Comes::Bytes(bytes)) => bytes.len(),
                _ => 0,
            }
    }
}

/// One that the visit made.
struct Made {
    asked: Asked,
    /// With how many milliseconds it took, and the style sheet or script that it brought.
    answer: Option<(Answer, u32, Option<Namer>)>,
    /// Whether the solver's path made it too.
    is_taken: bool,
    /// Whether the solver was told of it: see [`Replay::untold`].
    is_told: bool,
    /// What came of it, one thing after another, and the solver was not told, each so many milliseconds behind the asking, and the
    /// solver's request that is told.
    heard: Vec<(Came, u32)>,
    told: Option<Request>,
    /// Whether it is for a frame whose document is elsewhere, and whether the solver was told that this was loaded.
    is_elsewhere: bool,
    is_loaded: bool,
}

/// What a request of the solver's path has.
#[derive(PartialEq, Eq, Debug)]
pub enum Has {
    /// The answer to the visit's, how long it took, and the style sheet or script that it is.
    Answer(Box<Answer>, u32, Option<Namer>),
    /// What `Replay::heard` says from now on.
    More,
    /// No visit made it, so it is the solver's own.
    Nothing,
}

/// How many milliseconds the visit may be behind the solver on the page's clock. That one counts work, and has the document, which the visit reads as it
/// comes, from the first moment on: it asks for a style sheet before the visit does, whose clock was past that moment as it read the line.
///
/// A placeholder.
/// On a machine that takes longer to begin a renderer the visit is as far behind as the requests that both made say: `Replay::lag`.
const BEHIND: u32 = 1000;

#[derive(Default)]
pub struct Replay {
    /// In the order of the visit's path.
    made: Vec<Made>,
    /// The solver's that nothing came of yet, each with its place among the visit's once that has one.
    waits: Vec<(Box<Asked>, Option<usize>)>,
    /// The last moment that the visit spoke of, on the page's clock.
    at: u32,
    /// By how much the visit was later than the solver with a request that both made, at the most.
    lag: u32,
    /// The last at which it did nothing and waited for nothing that is on its way: what it did before is all known.
    rested: Option<u32>,
    /// Whether the visit makes no more.
    is_over: bool,
    /// How many bytes more are kept of what comes one thing after another, of a worker whose solvers have it all from the beginning, or none where the
    /// solver takes it as it comes.
    room: Option<usize>,
    /// Whether what there was of it is with somebody else, who wants nothing of what comes yet: see `hands_on`.
    is_handed_on: bool,
}

/// Whether two renderers ask the same, each by numbers of its own.
fn is_same(a: &Asked, b: &Asked) -> bool {
    let as_b = || Asked {
        document: b.document,
        request: b.request,
        way: b.way.clone(),
        at: b.at,
        by: b.by,
        ..a.clone()
    };
    match (&a.own, &b.own) {
        (Some(Own::Caches { does: a }), Some(Own::Caches { does: b })) => a.is_like(b),
        _ => a.address == b.address && as_b() == *b,
    }
}

/// One with a digest in the place of each body that is to be kept: what two are compared by, and all that there is of one for as long as the page.
pub fn summed(asked: &Asked) -> Asked {
    let sum = |body: &[u8]| EvpMd::Sha256.digest(body);
    Asked {
        own: asked.own.as_ref().map(|own| own.summed(sum)),
        ..asked.clone()
    }
}

impl Replay {
    /// The visit makes this one. Its place, by which its answer is given.
    pub fn makes(&mut self, asked: Asked) -> usize {
        self.passes(asked.at);
        self.made.push(Made {
            asked,
            answer: None,
            is_taken: false,
            is_told: false,
            heard: Vec::new(),
            told: None,
            is_elsewhere: false,
            is_loaded: false,
        });
        self.made.len() - 1
    }

    pub fn answered(&mut self, place: usize, answer: Answer, took: u32, namer: Option<Namer>) {
        if self.is_handed_on {
            return;
        }
        let of = &mut self.made[place];
        of.is_elsewhere = answer == Answer::Elsewhere;
        let was = of.answer.replace((answer, took, namer));
        debug_assert!(was.is_none(), "a request of the visit was answered twice");
    }

    /// This came of a request of the visit's that has more than one answer.
    pub fn hears(&mut self, place: usize, came: Came, took: u32) {
        if self.is_handed_on {
            return;
        }
        let of = &mut self.made[place];
        if came == Came::FrameLoaded && std::mem::replace(&mut of.is_loaded, true) {
            // `ends` said it: a visit that rested for good goes on where a message of another page comes.
            return;
        }
        if let Some(room) = &mut self.room {
            let Some(left) = room.checked_sub(came.weight()) else {
                return;
            };
            *room = left;
        }
        of.heard.push((came, took));
    }

    /// One that has so many bytes of room for what its requests hear.
    pub fn with_room(room: usize) -> Replay {
        Replay {
            room: Some(room),
            ..Replay::default()
        }
    }

    /// All that there is of it, of a page that ends: what it asked for may have its answer behind that.
    pub fn hands_on(&mut self) -> Replay {
        let handed_on = Replay {
            is_handed_on: true,
            ..Replay::default()
        };
        std::mem::replace(self, handed_on)
    }

    /// No solver asks any more.
    pub fn is_for_none(&mut self) {
        self.room = None;
    }

    /// What the visit asked for that has an answer, or that can have none any more, and that the solver was not told of as a source of values, in the
    /// bytes of its messages.
    pub fn untold(&mut self) -> Vec<Vec<u8>> {
        let is_over = self.is_over;
        let is_due = |of: &&mut Made| !of.is_told && (of.answer.is_some() || is_over);
        let mut all = Vec::new();
        for of in self.made.iter_mut().filter(is_due) {
            of.is_told = true;
            let answer = of.answer.as_ref().map(|(answer, ..)| answer);
            all.extend(seen::asked(&of.asked, answer).map(|of| of.bytes()));
        }
        all
    }

    /// Whether what comes of its requests is kept for solvers that ask later.
    pub fn is_kept(&self) -> bool {
        self.room.is_some()
    }

    /// What came of the request at this place so far.
    pub fn heard_at(&self, place: usize) -> &[(Came, u32)] {
        &self.made[place].heard
    }

    /// What the solver is to be told of its requests of which more comes.
    pub fn heard(&mut self) -> Vec<(Request, Came, u32)> {
        let told = self.made.iter_mut().filter_map(|of| Some((of.told?, of)));
        let all = told.flat_map(|(request, of)| {
            let heard = std::mem::take(&mut of.heard);
            heard
                .into_iter()
                .map(move |(came, took)| (request, came, took))
        });
        all.collect()
    }

    /// The place of a request of the visit's.
    pub fn place_of(&self, request: Request) -> Option<usize> {
        self.made.iter().position(|of| of.asked.request == request)
    }

    /// The visit did something at this moment of the page's clock.
    pub fn passes(&mut self, at: u32) {
        self.at = self.at.max(at);
    }

    /// Where one stands that is the same as this one and that `is_free` allows.
    pub fn place(&self, asked: &Asked, is_free: impl Fn(usize) -> bool) -> Option<usize> {
        let mut made = self.made.iter().enumerate();
        made.find(|(place, of)| is_free(*place) && is_same(&of.asked, asked))
            .map(|(place, _)| place)
    }

    /// The answer of the one at this place, once it has one that nobody took.
    pub fn answer_at(&self, place: usize) -> Option<&(Answer, u32, Option<Namer>)> {
        self.made[place].answer.as_ref()
    }

    /// The visit does nothing at this moment until something comes that nobody knows of.
    pub fn rests(&mut self, at: u32) {
        self.passes(at);
        self.rested = self.rested.max(Some(at));
    }

    /// Whether the visit did all that is before this moment.
    pub fn is_past(&self, at: u32) -> bool {
        let has_rested = self.rested.is_some_and(|rested| rested > at);
        let behind = self.lag.saturating_add(BEHIND);
        self.is_over || has_rested || self.at > at.saturating_add(behind)
    }

    /// The visit makes no more, and what of it has no answer has none for good.
    pub fn ends(&mut self) {
        if std::mem::replace(&mut self.is_over, true) {
            return;
        }
        // Nobody hears any more when such a document would have been loaded.
        let at = self.at;
        for of in &mut self.made {
            if of.is_elsewhere && !std::mem::replace(&mut of.is_loaded, true) {
                of.heard
                    .push((Came::FrameLoaded, at.saturating_sub(of.asked.at)));
            }
        }
    }

    /// Where those of the solver's go that nothing came of yet.
    pub fn open(&self) -> impl Iterator<Item = &str> {
        self.waits.iter().map(|(asked, _)| &*asked.address)
    }

    /// The solver's run of the path makes this one.
    pub fn asks(&mut self, asked: Box<Asked>) {
        self.waits.push((asked, None));
    }

    /// Those of the solver's of which it is known now what they have.
    pub fn known(&mut self) -> Vec<(Box<Asked>, Has)> {
        let mut known = Vec::new();
        let mut waits = Vec::new();
        for (asked, mut place) in std::mem::take(&mut self.waits) {
            if place.is_none() {
                let is_its = |of: &Made| !of.is_taken && is_same(&of.asked, &asked);
                place = self.made.iter().position(is_its);
                if let Some(place) = place {
                    let of = &mut self.made[place];
                    of.is_taken = true;
                    self.lag = self.lag.max(of.asked.at.saturating_sub(asked.at));
                }
            }
            if let Some(of) = place.map(|place| &mut self.made[place])
                && !of.heard.is_empty()
                && !matches!(of.answer, Some((Answer::Elsewhere, ..)))
            {
                of.told = Some(asked.request);
                known.push((asked, Has::More));
                continue;
            }
            let answer = place.and_then(|place| self.made[place].answer.take());
            // A visit that is past the moment without it will not make it any more.
            let is_past = place.is_none() && self.is_past(asked.at);
            match answer {
                Some((answer, took, namer)) => {
                    if let Some(place) = place.filter(|_| answer == Answer::Elsewhere) {
                        self.made[place].told = Some(asked.request);
                    }
                    known.push((asked, Has::Answer(Box::new(answer), took, namer)));
                }
                None if self.is_over || is_past => known.push((asked, Has::Nothing)),
                None => waits.push((asked, place)),
            }
        }
        self.waits = waits;
        known
    }
}

#[cfg(test)]
mod tests {
    use super::super::requests::tests::asked;
    use super::*;

    fn at(at: u32, address: &str) -> Asked {
        Asked {
            address: address.to_owned(),
            at,
            ..asked()
        }
    }

    fn numbers(known: &[(Box<Asked>, Has)]) -> Vec<(u32, bool)> {
        let one = |(asked, has): &(Box<Asked>, Has)| (asked.request.0, *has != Has::Nothing);
        known.iter().map(one).collect()
    }

    /// A worker ends with requests that have no answer yet.
    #[test]
    fn what_was_handed_on_takes_no_more() {
        let mut replay = Replay::with_room(9);
        let place = replay.makes(at(3, "https://a.test/1"));
        let kept = replay.hands_on();
        replay.answered(place, Answer::Failed, 9, None);
        replay.hears(place, Came::FrameLoaded, 9);
        assert_eq!(kept.answer_at(place), None);
        assert!(kept.heard_at(place).is_empty());
    }

    /// Whichever of the two renderers comes to it first.
    #[test]
    fn the_solver_has_the_answers_of_the_visit() {
        let mut replay = Replay::default();
        let first = replay.makes(at(3, "https://a.test/1"));
        let ask = |request, moment, address| {
            Box::new(Asked {
                request: Request(request),
                ..at(moment, address)
            })
        };
        replay.asks(ask(7, 3, "https://a.test/1"));
        replay.asks(ask(8, 3, "https://a.test/1"));
        assert_eq!(replay.known(), []);
        let second = replay.makes(at(3, "https://a.test/1"));
        replay.answered(second, Answer::Failed, 9, None);
        let known = replay.known();
        assert_eq!(known.len(), 1);
        assert_eq!(
            (known[0].0.request, &known[0].1),
            (Request(8), &Has::Answer(Box::new(Answer::Failed), 9, None))
        );
        replay.answered(first, Answer::Unsent, 0, None);
        assert_eq!(numbers(&replay.known()), [(7, true)]);
    }

    /// The visit's socket is the solver's, from its beginning on.
    #[test]
    fn the_solver_hears_the_socket_of_the_visit() {
        let mut replay = Replay::default();
        let address = "wss://a.test/live";
        let place = replay.makes(at(3, address));
        replay.asks(Box::new(at(3, address)));
        assert_eq!((replay.known().len(), replay.heard().len()), (0, 0));
        let [closing, failed] = [Hears::Closing, Hears::Failed].map(Came::Socket);
        replay.hears(place, closing.clone(), 4);
        assert_eq!(replay.known(), [(Box::new(at(3, address)), Has::More)]);
        replay.hears(place, failed.clone(), 5);
        let request = Request(1);
        let all = [(request, closing, 4), (request, failed, 5)];
        assert_eq!(replay.heard(), all);
        assert_eq!(replay.heard(), []);
    }

    /// Of a frame's document in another renderer the solver hears once that it is loaded, also where the visit rested for good before.
    #[test]
    fn a_document_elsewhere_is_loaded_once() {
        let address = "https://b.test/frame";
        for rests_first in [true, false] {
            let mut replay = Replay::default();
            let place = replay.makes(at(3, address));
            replay.answered(place, Answer::Elsewhere, 0, None);
            replay.asks(Box::new(at(3, address)));
            assert_eq!(numbers(&replay.known()), [(1, true)]);
            assert_eq!(replay.heard(), []);
            replay.passes(10);
            for does_rest in [rests_first, !rests_first] {
                match does_rest {
                    true => replay.ends(),
                    false => replay.hears(place, Came::FrameLoaded, 9),
                }
            }
            let took = if rests_first { 7 } else { 9 };
            assert_eq!(replay.heard(), [(Request(1), Came::FrameLoaded, took)]);
        }
    }

    /// The solver has the whole document at once, and the visit reads it as it comes.
    #[test]
    fn what_the_visit_asks_for_later_is_waited_for() {
        let mut replay = Replay::default();
        replay.passes(40);
        replay.asks(Box::new(at(2, "https://a.test/sheet")));
        assert_eq!(replay.known(), []);
        let place = replay.makes(at(45, "https://a.test/sheet"));
        replay.answered(place, Answer::Failed, 3, None);
        assert_eq!(numbers(&replay.known()), [(1, true)]);
        replay.asks(Box::new(at(50, "https://a.test/other")));
        // The sheet came 43 later than the solver asked for it.
        replay.passes(50 + 43 + BEHIND);
        assert_eq!(replay.known(), []);
        replay.passes(51 + 43 + BEHIND);
        assert_eq!(numbers(&replay.known()), [(1, false)]);
    }

    /// A renderer that takes long to begin has its first request at a moment far behind the solver's.
    #[test]
    fn a_visit_that_begins_late_is_waited_for() {
        let mut replay = Replay::default();
        replay.asks(Box::new(at(3, "https://a.test/app.js")));
        let place = replay.makes(at(3 + 3 * BEHIND, "https://a.test/app.js"));
        replay.answered(place, Answer::Failed, 20, None);
        assert_eq!(numbers(&replay.known()), [(1, true)]);
        replay.asks(Box::new(at(23, "https://a.test/me")));
        assert_eq!(replay.known(), []);
        let place = replay.makes(at(23 + 3 * BEHIND, "https://a.test/me"));
        replay.answered(place, Answer::Failed, 5, None);
        assert_eq!(numbers(&replay.known()), [(1, true)]);
        replay.asks(Box::new(at(30, "https://a.test/no")));
        replay.passes(30 + 4 * BEHIND);
        assert_eq!(replay.known(), []);
        replay.passes(31 + 4 * BEHIND);
        assert_eq!(numbers(&replay.known()), [(1, false)]);
    }

    /// One that the visit did not make is not waited for longer than it can come, and one whose answer never came is not either.
    #[test]
    fn what_the_visit_did_not_ask_is_the_solvers() {
        let mut replay = Replay::default();
        replay.asks(Box::new(at(5, "https://a.test/no")));
        replay.passes(5);
        assert_eq!(replay.known(), []);
        replay.makes(at(6, "https://a.test/open"));
        assert_eq!(replay.known(), []);
        replay.rests(6);
        assert_eq!(numbers(&replay.known()), [(1, false)]);
        replay.asks(Box::new(at(6, "https://a.test/open")));
        assert_eq!(replay.known(), []);
        replay.ends();
        assert_eq!(numbers(&replay.known()), [(1, false)]);
    }
}

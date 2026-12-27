//! The requests of a visit, for the solver's own run of the same path in another renderer: a request that the visit made too has the
//! visit's answer, which took as long, so the two paths go on alike (renderer/solver/src/network.rs). Nothing leaves a second time.

use super::requests::Sheet;
use apiclient_messages::Request;
use apiclient_messages::sockets::Hears;
use apiclient_renderer::{Answer, Asked, Comes};

/// What comes of a request that has more than one answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Came {
    Socket(Hears),
    Stream(Comes),
}

/// One that the visit made.
struct Made {
    asked: Asked,
    /// With how many milliseconds it took, and the style sheet that it brought.
    answer: Option<(Answer, u32, Option<Sheet>)>,
    /// Whether the solver's path made it too.
    is_taken: bool,
    /// What came of it, one thing after another, and the solver was not told, each so many milliseconds behind the asking, and the
    /// solver's request that is told.
    heard: Vec<(Came, u32)>,
    told: Option<Request>,
}

/// What a request of the solver's path has.
#[derive(PartialEq, Eq, Debug)]
pub enum Has {
    /// The answer to the visit's, how long it took, and the style sheet that it is.
    Answer(Answer, u32, Option<Sheet>),
    /// What `Replay::heard` says from now on.
    More,
    /// No visit made it, so it is the solver's own.
    Nothing,
}

#[derive(Default)]
pub struct Replay {
    /// In the order of the visit's path.
    made: Vec<Made>,
    /// The solver's that nothing came of yet, each with its place among the visit's once that has one.
    waits: Vec<(Box<Asked>, Option<usize>)>,
    /// The last moment that the visit spoke of, on the page's clock: what it did before is all known.
    at: u32,
    /// Whether the visit makes no more.
    is_over: bool,
}

/// Whether two renderers ask the same, each by numbers of its own.
fn is_same(a: &Asked, b: &Asked) -> bool {
    let as_b = || Asked {
        document: b.document,
        request: b.request,
        way: b.way.clone(),
        at: b.at,
        sheet: b.sheet,
        ..a.clone()
    };
    a.address == b.address && as_b() == *b
}

impl Replay {
    /// The visit makes this one. Its place, by which its answer is given.
    pub fn makes(&mut self, asked: Asked) -> usize {
        self.passes(asked.at);
        self.made.push(Made {
            asked,
            answer: None,
            is_taken: false,
            heard: Vec::new(),
            told: None,
        });
        self.made.len() - 1
    }

    pub fn answered(&mut self, place: usize, answer: Answer, took: u32, sheet: Option<Sheet>) {
        let was = self.made[place].answer.replace((answer, took, sheet));
        debug_assert!(was.is_none(), "a request of the visit was answered twice");
    }

    /// This came of a request of the visit's that has more than one answer.
    pub fn hears(&mut self, place: usize, came: Came, took: u32) {
        self.made[place].heard.push((came, took));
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

    /// The visit did something at this moment of the page's clock.
    pub fn passes(&mut self, at: u32) {
        self.at = self.at.max(at);
    }

    /// The visit makes no more, and what of it has no answer has none for good.
    pub fn ends(&mut self) {
        self.is_over = true;
    }

    /// Where those of the solver's go that nothing came of yet.
    pub fn open(&self) -> impl Iterator<Item = &str> {
        self.waits.iter().map(|(asked, _)| &*asked.address)
    }

    /// The solver's run of the path makes this one.
    pub fn asks(&mut self, asked: Box<Asked>) {
        self.waits.push((asked, None));
    }

    /// The solver's path wants no answer to this one any more: what it asked, where nothing came of it yet.
    pub fn gives_up(&mut self, request: Request) -> Option<Box<Asked>> {
        let mut waits = self.waits.iter();
        let at = waits.position(|(asked, _)| asked.request == request)?;
        Some(self.waits.remove(at).0)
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
                    self.made[place].is_taken = true;
                }
            }
            if let Some(of) = place.map(|place| &mut self.made[place])
                && !of.heard.is_empty()
            {
                of.told = Some(asked.request);
                known.push((asked, Has::More));
                continue;
            }
            let answer = place.and_then(|place| self.made[place].answer.take());
            // A visit that is past the moment without it will not make it any more.
            let is_past = place.is_none() && self.at > asked.at;
            match answer {
                Some((answer, took, sheet)) => {
                    known.push((asked, Has::Answer(answer, took, sheet)));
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
            (Request(8), &Has::Answer(Answer::Failed, 9, None))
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

    /// One that the visit did not make is not waited for longer than it can come, and one whose answer never came is not either.
    #[test]
    fn what_the_visit_did_not_ask_is_the_solvers() {
        let mut replay = Replay::default();
        replay.asks(Box::new(at(5, "https://a.test/no")));
        replay.passes(5);
        assert_eq!(replay.known(), []);
        replay.makes(at(6, "https://a.test/open"));
        assert_eq!(numbers(&replay.known()), [(1, false)]);
        replay.asks(Box::new(at(6, "https://a.test/open")));
        assert_eq!(replay.known(), []);
        replay.ends();
        assert_eq!(numbers(&replay.known()), [(1, false)]);
    }
}

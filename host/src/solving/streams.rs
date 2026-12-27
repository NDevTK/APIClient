//! The answers that a page's renderers want as they come, between them and the network process, which goes no further ahead than
//! `apiclient_net::stream::CAPACITY` of what is taken: by the visit as its page reads, and at once for the solver, which may hold as much as
//! it has memory for. What the visit's brought the solver hears too (replay.rs).

use std::collections::BTreeMap;
use std::time::Instant;

use apiclient_messages::Request;
use apiclient_messages::streams::Ends;
use apiclient_net::stream::FromStream;
use apiclient_renderer::{Answer, Comes};

use super::replay::Came;
use super::requests;
use super::{Heard, Owed, Visited, Zone, took};
use crate::fetch::Outcome;

/// One whose head came.
pub struct Stream {
    is_visits: bool,
    request: Request,
    /// Its place among the visit's requests, and when it was asked for.
    place: Option<usize>,
    since: Instant,
}

/// Those of a page, by their sends.
#[derive(Default)]
pub struct Streams {
    pub all: BTreeMap<u64, Stream>,
}

impl Streams {
    /// How many are the visit's.
    pub fn of_visit(&self) -> usize {
        self.all.values().filter(|of| of.is_visits).count()
    }

    /// The send of a request of one of the two renderers.
    pub fn of(&self, is_visits: bool, request: Request) -> Option<u64> {
        let is_it = |of: &Stream| (of.is_visits, of.request) == (is_visits, request);
        let found = self.all.iter().find(|(_, of)| is_it(of));
        found.map(|(send, _)| *send)
    }

    /// Takes out those of one of the two.
    pub fn take_of(&mut self, is_visits: bool) -> Vec<u64> {
        let of = self.all.extract_if(.., |_, of| of.is_visits == is_visits);
        of.map(|(send, _)| send).collect()
    }
}

/// What a fetch came to whose answer is wanted as it comes.
pub struct Begun {
    pub first: Comes,
    /// `Response::stream`, or the whole body where the zone had the response itself.
    pub stream: Option<u64>,
    pub body: Vec<u8>,
}

impl Visited {
    /// The fetch for a request whose answer is wanted as it comes ended with its head, or without one.
    pub(super) fn begins(&mut self, owed: Owed, outcome: Outcome, zone: &mut Zone<'_>) {
        let (is_visits, took) = (owed.who.is_visits, took(owed.since));
        let Some(begun) = requests::begins(&owed.asked, outcome) else {
            if let Some(place) = owed.place {
                self.replay.answered(place, Answer::Unsent, took, None);
            }
            return self.answers(is_visits, &owed.asked, Answer::Unsent, took);
        };
        let of = Stream {
            is_visits,
            request: owed.asked.request,
            place: owed.place,
            since: owed.since,
        };
        if let (false, Some(solver)) = (is_visits, &mut self.solver) {
            solver.open -= 1;
        }
        let is_head = matches!(begun.first, Comes::Head(_));
        self.tells(&of, begun.first, took);
        match begun.stream {
            Some(send) if is_head => {
                self.streams.all.insert(send, of);
            }
            Some(send) => zone.net.drop_stream(send),
            None if is_head => {
                for piece in Comes::bytes(&begun.body) {
                    self.tells(&of, piece, took);
                }
                self.tells(&of, Comes::Ends(Ends::Whole), took);
            }
            None => {}
        }
    }

    /// Tells who asked, and the solver what the visit was told.
    fn tells(&mut self, of: &Stream, comes: Comes, took: u32) {
        let is_last = matches!(comes, Comes::Ends(_));
        if let Some(place) = of.place.filter(|_| self.solver.is_some()) {
            let came = Came::Stream(comes.clone());
            self.replay.hears(place, came, took);
        }
        if let Some(worker) = self.worker(of.is_visits) {
            worker.open -= usize::from(of.is_visits && is_last);
            worker.hears(of.request, Came::Stream(comes), took);
        }
    }

    pub(super) fn streams_on(&mut self, send: u64, event: FromStream, zone: &mut Zone<'_>) {
        let of = self.streams.all.remove(&send).expect("it is of this page");
        let took = took(of.since);
        let end = match event {
            FromStream::Bytes(bytes) => {
                for piece in Comes::bytes(&bytes) {
                    self.tells(&of, piece, took);
                }
                if !of.is_visits {
                    zone.net.stream_taken(send, bytes.len());
                }
                self.streams.all.insert(send, of);
                return;
            }
            FromStream::Ended(Ok(())) => Ends::Whole,
            FromStream::Ended(Err(_)) => Ends::Failed,
        };
        self.tells(&of, Comes::Ends(end), took);
    }

    /// One of the two wants no answer to its request any more.
    pub(super) fn cancels(
        &mut self,
        is_visits: bool,
        request: Request,
        zone: &mut Zone<'_>,
        heard: &mut Heard,
    ) {
        if let Some(send) = self.streams.of(is_visits, request) {
            zone.net.drop_stream(send);
            let of = self.streams.all.remove(&send).expect("just seen");
            // What the server would have said to a path that goes on is not known.
            let of = Stream { place: None, ..of };
            return self.tells(&of, Comes::Ends(Ends::Failed), took(of.since));
        }
        if !is_visits && let Some(asked) = self.replay.gives_up(request) {
            return self.answers(false, &asked, Answer::Failed, 0);
        }
        heard.cancels.push(request);
    }
}

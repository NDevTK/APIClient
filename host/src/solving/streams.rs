//! The answers that a page's renderers want as they come, between them and the network process, which goes no further ahead than
//! `apiclient_net::stream::CAPACITY` of what is taken: by the visit as its page reads, and at once for the solver, which may hold as much as
//! it has memory for. What the visit's brought the solver hears too (replay.rs).

use std::collections::BTreeMap;
use std::time::Instant;

use apiclient_messages::Request;
use apiclient_messages::streams::Ends;
use apiclient_net::Header;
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
    /// The head that waits for as much of the body as tells its type, and that.
    held: Option<(Comes, Vec<u8>)>,
    /// Whether nobody is told what comes, and whether the page may not know how much.
    is_silent: bool,
    is_kept: bool,
}

/// Those of a page, by their sends.
#[derive(Default)]
pub struct Streams {
    pub all: BTreeMap<u64, Stream>,
}

impl Streams {
    /// How many are the visit's.
    pub fn of_visit(&self) -> usize {
        let of = |of: &&Stream| of.is_visits && !of.is_silent;
        self.all.values().filter(of).count()
    }

    /// The send of a request of the visit's.
    pub fn of(&self, request: Request) -> Option<u64> {
        let is_it = |of: &Stream| of.is_visits && !of.is_silent && of.request == request;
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
    /// Whether the head waits for as much of the body as tells its type.
    pub waits: bool,
    /// Whether no script may read the body: the answer is told at once, and what comes is for the HTTP cache and for `opaque_bodies`.
    pub is_opaque: bool,
}

/// As many bytes tell the type of a body: `net::kMaxBytesToSniff`.
const SNIFFED: usize = 1024;

/// Whether Chrome looks into the body for the type, as `net::ShouldSniffMimeType` has it.
///
/// Residual. Not covered: a body whose first bytes tell enough, as the magic number of an image does, waits for all of [`SNIFFED`]. The next
/// diff builds: what `net::SniffMimeType` says of having enough. Absence shows as: an XMLHttpRequest for a short file without a type
/// whose server pauses in it, which is told of the head later than in Chrome.
pub fn is_sniffed(headers: &[Header]) -> bool {
    let of = |name: &str| {
        let mut all = headers.iter();
        all.find(|of| of.name.eq_ignore_ascii_case(name.as_bytes()))
    };
    let options = of("x-content-type-options");
    if options.is_some_and(|of| of.value.eq_ignore_ascii_case(b"nosniff")) {
        return false;
    }
    let kind = of("content-type").map(|of| String::from_utf8_lossy(&of.value).to_ascii_lowercase());
    let kind = kind.unwrap_or_default();
    let kind = kind.split(';').next().expect("a first part").trim();
    const KINDS: [&str; 21] = [
        "text/plain",
        "application/octet-stream",
        "text/xml",
        "application/xml",
        "unknown/unknown",
        "application/unknown",
        "*/*",
        "application/msword",
        "application/vnd.ms-excel",
        "application/vnd.ms-powerpoint",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "application/vnd.ms-excel.sheet.macroenabled.12",
        "application/vnd.ms-word.document.macroenabled.12",
        "application/vnd.ms-powerpoint.presentation.macroenabled.12",
        "application/mspowerpoint",
        "application/msexcel",
        "application/vnd.ms-word",
        "application/vnd.ms-word.document.12",
        "application/vnd.msword",
    ];
    !kind.contains('/') || KINDS.contains(&kind)
}

impl Visited {
    /// The fetch for a request whose answer is wanted as it comes ended with its head, or without one.
    pub(super) fn begins(&mut self, owed: Owed, outcome: Outcome, zone: &mut Zone<'_>) {
        let (is_visits, took) = (owed.who.is_visits, took(owed.since));
        self.has_head(&owed, &outcome);
        let Some(begun) = requests::begins(&owed.asked, outcome) else {
            if let Some(place) = owed.place {
                self.replay.answered(place, Answer::Unsent, took, None);
            }
            self.answers(is_visits, &owed.asked, Answer::Unsent, took);
            return;
        };
        let of = Stream {
            is_visits,
            request: owed.asked.request,
            place: owed.place,
            since: owed.since,
            held: None,
            is_silent: false,
            is_kept: match &begun.first {
                Comes::Head(head) => head.load.timing.is_none(),
                _ => true,
            },
        };
        let length = match &begun.first {
            Comes::Head(head) => head.load.length,
            _ => 0,
        };
        if let (false, Some(solver)) = (is_visits, &mut self.solver) {
            solver.open -= 1;
        }
        let is_head = matches!(begun.first, Comes::Head(_));
        if let (Some(send), true, true) = (begun.stream, begun.waits, is_head) {
            let held = Some((begun.first, Vec::new()));
            self.streams.all.insert(send, Stream { held, ..of });
            return;
        }
        self.tells(&of, begun.first, took);
        if is_head && begun.is_opaque {
            self.tells(&of, Comes::Ends(Ends::Whole, 0), took);
            let request = of.request.0;
            if is_visits {
                self.opaque_bodies.begins(request);
                self.opaque_bodies.goes_on(request, &begun.body);
                if begun.stream.is_none() {
                    self.has_opaque(request, true);
                }
            }
            if let Some(send) = begun.stream {
                let is_silent = true;
                self.streams.all.insert(send, Stream { is_silent, ..of });
            }
            return;
        }
        match begun.stream {
            Some(send) if is_head => {
                self.streams.all.insert(send, of);
            }
            Some(send) => zone.fetch.drop_stream(zone.net, send),
            None if is_head => {
                for piece in Comes::bytes(&begun.body) {
                    self.tells(&of, piece, took);
                }
                self.tells(&of, Comes::Ends(Ends::Whole, length), took);
            }
            None => {}
        }
    }

    /// The body of an opaque reply is there, or failed.
    fn has_opaque(&mut self, request: u32, is_whole: bool) {
        self.opaque_bodies.ends(request, is_whole);
        if let Some(had) = self.heads.get_mut(&request) {
            self.opaque_bodies.judges(request, had);
        }
    }

    /// Tells who asked, and the solver what the visit was told.
    fn tells(&mut self, of: &Stream, comes: Comes, took: u32) {
        let is_last = matches!(comes, Comes::Ends(..) | Comes::Forbidden(_));
        if let Some(place) = of.place.filter(|_| self.has_solver()) {
            let came = Came::Stream(comes.clone());
            self.replay.hears(place, came, took);
        }
        if let Some(worker) = self.worker(of.is_visits) {
            worker.open -= usize::from(of.is_visits && is_last);
            worker.hears(of.request, Came::Stream(comes), took);
        }
    }

    pub(super) fn streams_on(&mut self, send: u64, event: FromStream, zone: &mut Zone<'_>) {
        let mut of = self.streams.all.remove(&send).expect("it is of this page");
        let took = took(of.since);
        if of.is_silent {
            let request = of.request.0;
            match event {
                FromStream::Bytes(bytes) => {
                    zone.fetch.stream_taken(zone.net, send, bytes.len());
                    if of.is_visits {
                        self.opaque_bodies.goes_on(request, &bytes);
                    }
                    self.streams.all.insert(send, of);
                }
                FromStream::Ended(how) if of.is_visits => {
                    self.has_opaque(request, how.is_ok());
                }
                FromStream::Ended(_) => {}
            }
            return;
        }
        let mut event = event;
        if let Some((head, mut held)) = of.held.take() {
            if let FromStream::Bytes(bytes) = &mut event {
                held.append(bytes);
                if held.len() < SNIFFED {
                    of.held = Some((head, held));
                    self.streams.all.insert(send, of);
                    return;
                }
                *bytes = held;
                self.tells(&of, head, took);
            } else {
                self.tells(&of, head, took);
                for piece in Comes::bytes(&held) {
                    self.tells(&of, piece, took);
                }
            }
        }
        let end = match event {
            FromStream::Bytes(bytes) => {
                for piece in Comes::bytes(&bytes) {
                    self.tells(&of, piece, took);
                }
                if !of.is_visits && !self.budget.has_bytes() {
                    zone.fetch.drop_stream(zone.net, send);
                    return self.tells(&of, Comes::Ends(Ends::Failed, 0), took);
                }
                if !of.is_visits {
                    zone.fetch.stream_taken(zone.net, send, bytes.len());
                }
                self.streams.all.insert(send, of);
                return;
            }
            FromStream::Ended(Ok(length)) => {
                let length = if of.is_kept { 0 } else { length };
                Comes::Ends(Ends::Whole, length)
            }
            FromStream::Ended(Err(_)) => Comes::Ends(Ends::Failed, 0),
        };
        self.tells(&of, end, took);
    }

    /// The visit wants no answer to its request any more.
    pub(super) fn cancels(&mut self, request: Request, zone: &mut Zone<'_>, heard: &mut Heard) {
        if let Some(send) = self.streams.of(request) {
            zone.fetch.drop_stream(zone.net, send);
            let of = self.streams.all.remove(&send).expect("just seen");
            // What the server would have said to a path that goes on is not known.
            let of = Stream { place: None, ..of };
            return self.tells(&of, Comes::Ends(Ends::Failed, 0), took(of.since));
        }
        heard.cancels.push(request);
    }
}

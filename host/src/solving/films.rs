//! The films of a page's visit, with the process that makes pictures of them (host/films). The file of one is a reply that the zone kept from when it came,
//! so its renderer says nothing of it but the number of the request; what a page has itself, its renderer says in pieces.
//!
//! To the window a film is as a document in a frame is, whose page is one that nobody else has ([`Reels::name`]).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use apiclient_films::{Films, Gone, Heard as Said};
use apiclient_loudspeaker::{Heard, Loudspeaker};
use apiclient_messages::films::{Break, Clock, Does, Film, Kind, Times, tiles_of};
use apiclient_messages::picture::{Frame, Number, Whose};
use apiclient_messages::visit::{Input, Size};
use apiclient_messages::{Destination, Document, Request};
use apiclient_net_stack::json_object;
use apiclient_renderer::{Answer, Asked};
use apiclient_sandbox::platform;
use apiclient_sandbox::pump::{PeerEvent, Pump};
use apiclient_sandbox::read_only::ReadOnlyMemory;

use super::{PageId, Root, Solving, State, Visited, WindowId};
use crate::page_view::{Picture, Sees};

/// What the films of all pages in a tab weigh together at the most, beside that they count against the memory that its visits have. What a page plays beyond
/// that has no pictures. A placeholder: it is what 25 films of five minutes have at a megabit a second.
///
/// Residual. Not covered: a page that shows more than that in its life, as one does that scrolls on and on. The next diff builds: a file that is let go
/// as its film is far from what is seen, and asked for again of the cache. Absence shows as: `@FILMS` with "full", and a video that stays empty.
const MOST: u64 = 1 << 30;

/// What each thing weighs that a page names here, beside its bytes: more than what is kept of it by the zone and by the process.
const ENTRY: u64 = 256;
const SHOT: u64 = 64;
const STRETCH: u64 = 32;

/// What the frames of a process may have: a quarter of what is left, so that the next frame of a page has some of it too, and no more than several films
/// in 4K need for what H.264 lets them refer to.
const DECODERS: std::ops::RangeInclusive<u64> = 32 << 20..=256 << 20;

#[derive(Default)]
pub struct Reels {
    /// What came for videos: each until the last film of it ends.
    files: BTreeMap<Request, ReadOnlyMemory>,
    /// One came that was not held against what there is room for.
    has_files: bool,
    /// The visit asked for one, whose film the process is to be there for by the time that it comes.
    is_wanted: bool,
    /// What those weigh, the films, and what the process may have for its frames.
    weight: u64,
    /// The page that the window has the films under, and their process, once there is one.
    name: Option<PageId>,
    process: Option<Films>,
    /// That what the process mixes is heard.
    heard: Option<Heard>,
    films: BTreeMap<Film, Own>,
    /// What the visit said that the process was not told.
    waiting: Vec<(Document, Film, Does)>,
    /// The pictures that the window did not get yet.
    frames: VecDeque<(Film, Frame)>,
    /// Those that canvases are to have, each with where its tiles are, and when the next of them is copied at the earliest.
    shows: VecDeque<(Film, u64, Size, Vec<u32>, Times)>,
    rests: Option<Instant>,
}

/// A film of a page.
struct Own {
    document: Document,
    /// The request that its file came by, where it is one.
    request: Option<Request>,
    /// How it goes by what the page said last.
    clock: Option<Clock>,
    /// What each of its pieces weighs, and those that are named by the part of a line that came.
    pieces: BTreeMap<(Kind, u32), u64>,
    named: BTreeSet<(Kind, u32)>,
    /// What its line of pictures weighs and that of its sound, and the parts of the next one of each.
    lines: [[u64; 2]; 2],
    /// The pictures that canvases wait for, by a time of it and a size, and whether it ends once they are there.
    asked: VecDeque<(u64, Size)>,
    is_over: bool,
    weight: u64,
}

/// What a picture for a canvas weighs from when it is asked for until it is given.
fn weight_of(size: &Size) -> u64 {
    ENTRY + 4 * u64::from(size.width) * u64::from(size.height)
}

/// Of the zone's time no more than one part in so many goes into copying the pictures of a page for its canvases.
const PART: u32 = 4;

impl Own {
    fn new(document: Document, request: Option<Request>) -> Own {
        Own {
            document,
            request,
            clock: None,
            pieces: BTreeMap::new(),
            named: BTreeSet::new(),
            lines: [[0; 2]; 2],
            asked: VecDeque::new(),
            is_over: false,
            weight: ENTRY,
        }
    }

    /// What canvases wait for of it in vain.
    fn unseen(self, film: Film) -> impl Iterator<Item = (Document, Film, u64, Size)> {
        let document = self.document;
        let all = self.asked.into_iter();
        all.map(move |(at, size)| (document, film, at, size))
    }

    /// Weighs what the page says of it. Whether that means anything: a piece is one from its first pictures on.
    fn hears(&mut self, does: &Does) -> bool {
        match does {
            Does::Head { record, .. } => self.weight += ENTRY + record.len() as u64,
            Does::Part { bytes, .. } => self.weight += bytes.len() as u64,
            Does::Shots {
                of, piece, shots, ..
            } => {
                let more = shots.len() as u64 * SHOT;
                let new = || {
                    self.weight += ENTRY;
                    ENTRY
                };
                *self.pieces.entry((*of, *piece)).or_insert_with(new) += more;
                self.weight += more;
            }
            Does::Bytes { of, piece, bytes } => {
                let Some(weight) = self.pieces.get_mut(&(*of, *piece)) else {
                    return false;
                };
                *weight += bytes.len() as u64;
                self.weight += bytes.len() as u64;
            }
            Does::Line {
                of,
                stretches,
                is_last,
            } => {
                let all = stretches.iter().map(|stretch| (*of, stretch.piece));
                self.named
                    .extend(all.filter(|of| self.pieces.contains_key(of)));
                let size = stretches.len() as u64 * STRETCH;
                let line = &mut self.lines[*of as usize];
                line[1] += size;
                self.weight += size;
                if *is_last {
                    let [old, new] = *line;
                    *line = [new, 0];
                    self.weight -= old;
                    let is_named = |piece: &(Kind, u32)| piece.0 == *of;
                    let named: BTreeSet<_> = self.named.extract_if(.., is_named).collect();
                    let gone = |piece: &(Kind, u32)| piece.0 == *of && !named.contains(piece);
                    let gone = self.pieces.extract_if(.., |piece, _| gone(piece));
                    self.weight -= gone.map(|(_, weight)| weight).sum::<u64>();
                }
            }
            Does::Shows { at, size } => {
                self.asked.push_back((*at, size.clone()));
                self.weight += weight_of(size);
            }
            Does::File { .. } | Does::Goes { .. } | Does::Ends | Does::Opens => {}
        }
        true
    }
}

impl Reels {
    /// The visit asks for this.
    pub fn asks(&mut self, asked: &Asked) {
        self.is_wanted |= matches!(asked.destination, Destination::Video | Destination::Audio)
            && self.process.is_none();
    }

    /// Keeps the file of a reply to the visit, where it may be one of a film.
    pub fn came(&mut self, asked: &Asked, answer: &Answer) {
        let Answer::Reply(reply) = answer else { return };
        let size = reply.body.len() as u64;
        let is_one = matches!(asked.destination, Destination::Video | Destination::Audio)
            && (200..300).contains(&reply.status)
            && size > 0;
        if !is_one {
            return;
        }
        if self.weight + size > MOST {
            return eprintln!("[host] @FILMS {}", json_object!("full": self.weight));
        }
        match ReadOnlyMemory::of(&reply.body) {
            Ok(file) => {
                self.weight += ENTRY + size;
                self.files.insert(asked.request, file);
                self.has_files = true;
            }
            Err(why) => eprintln!("[host] no memory for a film of {size} bytes: {why}"),
        }
    }

    fn has_more(&self) -> bool {
        self.has_files || self.is_wanted || !self.waiting.is_empty()
    }

    pub fn does(&mut self, document: Document, film: Film, does: Does) {
        self.waiting.push((document, film, does));
    }

    fn lets_go(&mut self, request: Request) {
        if let Some(file) = self.files.remove(&request) {
            self.weight -= ENTRY + file.len() as u64;
        }
    }

    /// The first picture whose moment has come, or else when the next one is due.
    fn next(&mut self, moment: impl Fn(u32) -> Instant, now: Instant) -> Next {
        while let Some((film, frame)) = self.frames.front() {
            let when = moment(frame.at);
            if when > now {
                return Err(Some(when));
            }
            // One that another of the same film is behind already is not seen any more.
            let mut others = self.frames.iter().skip(1);
            let is_old = others.any(|(of, new)| of == film && moment(new.at) <= now);
            let next = self.frames.pop_front().expect("just seen");
            if !is_old {
                return Ok(next);
            }
        }
        Err(None)
    }

    /// Nothing more is had for a film, if there is one.
    fn ends(&mut self, film: Film) -> Option<Own> {
        let own = self.films.remove(&film)?;
        self.weight -= own.weight;
        if let Some(request) = own.request
            && !self.films.values().any(|of| of.request == own.request)
        {
            self.lets_go(request);
        }
        self.frames.retain(|(of, _)| *of != film);
        self.shows.retain(|(of, ..)| *of != film);
        self.process
            .iter_mut()
            .for_each(|of| of.does(film, Does::Ends));
        Some(own)
    }

    /// The film goes so, but for its sound where its tab `is_silent`.
    fn goes(&mut self, film: Film, is_silent: bool) {
        let own = self.films.get(&film).and_then(|of| of.clock);
        let Some((mut clock, process)) = own.zip(self.process.as_mut()) else {
            return;
        };
        if is_silent {
            clock.loud = Number(0.0);
        }
        process.goes(film, clock);
    }

    /// Lets go of files that no film is of, the last first, until it weighs no more than this.
    fn fits(&mut self, may: u64) {
        let used: BTreeSet<_> = self.films.values().filter_map(|of| of.request).collect();
        let files = self.files.keys().rev();
        let unused: Vec<_> = files.filter(|of| !used.contains(of)).copied().collect();
        for request in unused {
            if self.weight <= may {
                return;
            }
            self.lets_go(request);
        }
    }
}

type Next = Result<(Film, Frame), Option<Instant>>;

fn root(name: PageId, film: Film) -> Root {
    (name, Document(film.0))
}

fn program() -> std::path::PathBuf {
    std::env::current_exe().expect("the host's own program")
}

impl Solving {
    /// What the visits of the documents in the page's tab hold, and what the films of these weigh.
    pub(super) fn held(&self, page: PageId) -> [u64; 2] {
        let tab = self.tab_of((page, super::DOCUMENT));
        let its = tab.map(|tab| self.windows.pages(tab)).unwrap_or_default();
        let its = its.iter().filter_map(|page| self.pages.get(page));
        its.fold([0; 2], |[visits, films], page| {
            let visit = page.visit.as_ref().map(|of| of.holds.max(super::FRAME));
            let visits = visits.saturating_add(visit.unwrap_or(0));
            [visits, films.saturating_add(page.reels.weight)]
        })
    }

    /// Whether a page has more for `run_films`.
    pub fn has_films(&self) -> bool {
        self.pages.values().any(|page| page.reels.has_more())
    }

    /// Has the processes do what the visits did with their films, and starts those that are wanted, each as its page asks for the first file: it takes a while, and the
    /// first sound waits for it. A document hears of each film that there is no room for, as
    /// of one that breaks. `room`: how many bytes the machine has left for the browser.
    pub fn run_films(&mut self, pump: &Pump, room: u64) {
        let mut more = Vec::new();
        for (id, page) in &mut self.pages {
            if page.reels.has_more() {
                page.reels.has_files = false;
                more.push(*id);
            }
        }
        for id in more {
            // Of the one budget that all visits of a tab have, and of what its films may have of that.
            let [visits, films] = self.held(id);
            let held = visits.saturating_add(films);
            let all = super::share(platform::machine_memory(), held.saturating_add(room));
            let left = all.saturating_sub(held).min(MOST.saturating_sub(films));
            self.run_page(pump, id, left);
        }
    }

    /// The same for a page whose films may weigh so much more than they do.
    fn run_page(&mut self, pump: &Pump, id: PageId, left: u64) {
        let waiting = &self.pages.get(&id).expect("just seen").reels.waiting;
        let silent = self.silent_of(id, waiting.iter().map(|of| of.0).collect());
        let page = self.pages.get_mut(&id).expect("just seen");
        let reels = &mut page.reels;
        let may = reels.weight.saturating_add(left);
        let is_new = |of: &(_, _, Does)| matches!(of.2, Does::File { .. } | Does::Opens);
        let is_wanted = std::mem::take(&mut reels.is_wanted) || reels.waiting.iter().any(is_new);
        let least = *DECODERS.start();
        if is_wanted && reels.process.is_none() && reels.weight + ENTRY + least <= may {
            let most = (may - reels.weight) / 4;
            let room = most.clamp(least, *DECODERS.end());
            let process = Films::start(pump, &program(), room, page.began, &[]);
            self.last += 1;
            reels.name = Some(PageId(self.last));
            let process = process.unwrap_or_else(|why| crate::refused(&why));
            let waker = pump.waker();
            let new = || Loudspeaker::new(move || waker.wake());
            let loudspeaker = self.loudspeaker.get_or_insert_with(new);
            let memory = process.memory().clone();
            reels.heard = Some(loudspeaker.hears(memory, page.began));
            reels.process = Some(process);
            reels.weight += room;
        }
        let mut broken = Vec::new();
        let mut unseen = Vec::new();
        for (document, film, does) in std::mem::take(&mut reels.waiting) {
            let own = match &does {
                Does::File { request } => Some(Some(*request)),
                Does::Opens => Some(None),
                _ => None,
            };
            // What canvases are to have of it comes yet.
            if does == Does::Ends
                && let Some(own) = reels.films.get_mut(&film)
                && !own.asked.is_empty()
            {
                own.is_over = true;
                continue;
            }
            // A number that it has already is one of its renderer's making.
            if (own.is_some() || does == Does::Ends)
                && let Some(old) = reels.ends(film)
            {
                self.lost.extend(reels.name.map(|name| root(name, film)));
                unseen.extend(old.unseen(film));
            }
            if let Some(request) = own {
                let file = request.map(|request| reels.files.get(&request));
                // The file of a reply that was too large is not here.
                let has_none = file.is_some_and(|file| file.is_none());
                let process = reels.process.as_mut().filter(|_| !has_none);
                let Some(process) = process.filter(|_| reels.weight + ENTRY <= may) else {
                    broken.push((document, film));
                    continue;
                };
                match file.flatten() {
                    Some(file) => process.opens(film, file),
                    None => process.does(film, Does::Opens),
                }
                let own = Own::new(document, request);
                reels.weight += own.weight;
                reels.films.insert(film, own);
                continue;
            }
            let own = reels.films.get_mut(&film).zip(reels.process.as_mut());
            // It may say more of one that was ended here.
            let Some((own, process)) = own else {
                if let Does::Shows { at, size } = does {
                    unseen.push((document, film, at, size));
                }
                continue;
            };
            if let Does::Goes { clock } = does {
                own.clock = Some(clock);
                let is_silent = silent.contains(&document);
                if clock.rate.0 > 0.0 && clock.loud.0 > 0.0 && !is_silent {
                    let loudspeaker = self.loudspeaker.as_ref();
                    loudspeaker.expect("each process is heard").wakes();
                }
                reels.goes(film, is_silent);
                continue;
            }
            let before = own.weight;
            // A size that nobody makes would weigh what it likes. For one more than there is room for its film does not end.
            if let Does::Shows { at, size } = &does
                && (tiles_of(size).is_none() || reels.weight + weight_of(size) > may)
            {
                unseen.push((document, film, *at, size.clone()));
                continue;
            }
            if own.hears(&does) {
                process.does(film, does);
            }
            reels.weight = reels.weight - before + own.weight;
            if reels.weight > may {
                eprintln!("[host] @FILMS {}", json_object!("full": reels.weight));
                let old = reels.ends(film);
                unseen.extend(old.into_iter().flat_map(|old| old.unseen(film)));
                self.lost.extend(reels.name.map(|name| root(name, film)));
                broken.push((document, film));
            }
        }
        reels.fits(may);
        for (document, film) in broken {
            self.film_breaks((id, document), film, Break::GONE);
        }
        for (document, film, at, size) in unseen {
            self.gives_picture(id, (document, film, at, size), None);
        }
        self.silences(id);
    }

    /// Which of these documents of a page are in a tab that the person has be silent.
    fn silent_of(&self, page: PageId, all: BTreeSet<Document>) -> BTreeSet<Document> {
        let is_silent = |of: &Document| {
            let tab = self.tab_of((page, *of));
            tab.is_some_and(|tab| self.silent.contains(&tab))
        };
        match self.silent.is_empty() {
            true => BTreeSet::new(),
            false => all.into_iter().filter(is_silent).collect(),
        }
    }

    /// A page whose films are all in silent tabs is not heard at all, whatever their process does.
    fn silences(&self, id: PageId) {
        let Some(heard) = self
            .pages
            .get(&id)
            .and_then(|page| page.reels.heard.as_ref())
        else {
            return;
        };
        let all = &self.pages[&id].reels.films;
        let mut all: BTreeSet<Document> = all.values().map(|of| of.document).collect();
        // One without a film has its own document, for a process that says something all the same.
        if all.is_empty() {
            all.insert(super::DOCUMENT);
        }
        let silent = self.silent_of(id, all.clone());
        heard.silences(silent == all);
    }

    /// Has a tab be silent, or heard again. The page hears nothing of that: Chrome's `WebContents::SetAudioMuted`.
    pub fn has_silent(&mut self, tab: WindowId, is_silent: bool) {
        let is_other = match is_silent {
            true => self.silent.insert(tab),
            false => self.silent.remove(&tab),
        };
        if !is_other {
            return;
        }
        for id in self.windows.pages(tab) {
            let Some(page) = self.pages.get(&id) else {
                continue;
            };
            let films = page.reels.films.iter();
            let films: Vec<(Film, Document)> =
                films.map(|(film, of)| (*film, of.document)).collect();
            for (film, document) in films {
                if self.tab_of((id, document)) == Some(tab) {
                    let page = self.pages.get_mut(&id).expect("just seen");
                    page.reels.goes(film, is_silent);
                }
            }
            self.silences(id);
        }
        if let Some(loudspeaker) = &self.loudspeaker {
            loudspeaker.wakes();
        }
    }

    /// Whether something was heard of a tab a moment ago.
    pub fn is_heard(&self, tab: WindowId) -> bool {
        if self.loudspeaker.is_none() {
            return false;
        }
        let is_loud = |of: &Own| of.clock.is_some_and(|clock| clock.loud.0 > 0.0);
        self.windows.pages(tab).into_iter().any(|id| {
            let reels = self.pages.get(&id).map(|page| &page.reels);
            let reels = reels.filter(|of| of.heard.as_ref().is_some_and(Heard::is_loud));
            let mut films = reels.into_iter().flat_map(|of| of.films.values());
            films.any(|of| is_loud(of) && self.tab_of((id, of.document)) == Some(tab))
        })
    }

    /// Gives the visit of a page what a film shows at a time, which a path may rest for.
    fn gives_picture(
        &mut self,
        id: PageId,
        (document, film, at, size): (Document, Film, u64, Size),
        shown: Option<(Times, &[u8])>,
    ) {
        let page = self.pages.get_mut(&id).expect("just seen");
        if let Some(visit) = page.visit.as_mut().filter(|of| of.state != State::Ends) {
            let renderer = &mut visit.renderer;
            renderer.film_picture((document, film), (at, size), shown);
            visit.goes_on();
        }
    }

    /// Gives a page the pictures of its films that its canvases wait for, as far as there is time for them. When there is for the next.
    fn gives_pictures(&mut self, id: PageId, now: Instant) -> Option<Instant> {
        loop {
            let reels = &mut self.pages.get_mut(&id).expect("just seen").reels;
            if let (Some(rests), false) = (reels.rests, reels.shows.is_empty())
                && rests > now
            {
                return Some(rests);
            }
            let (film, at, size, places, times) = reels.shows.pop_front()?;
            let (own, process) = reels.films.get_mut(&film).zip(reels.process.as_mut())?;
            let weight = weight_of(&size);
            own.asked.pop_front();
            own.weight -= weight;
            let is_over = own.is_over && own.asked.is_empty();
            let document = own.document;
            let began = Instant::now();
            let pixels = process.takes(film, &size, &places);
            reels.rests = Some(Instant::now() + (PART - 1) * began.elapsed());
            reels.weight -= weight;
            if is_over && reels.ends(film).is_some() {
                self.lost.extend(reels.name.map(|name| root(name, film)));
            }
            let shown = (!places.is_empty()).then_some((times, &pixels[..]));
            self.gives_picture(id, (document, film, at, size), shown);
        }
    }

    fn film_breaks(&mut self, (page, document): Root, film: Film, at: Break) {
        self.tells(page, document, Input::FilmBreaks { film, at });
    }

    /// Takes what came of the process of a page's films, which this peer is, or was.
    pub fn hears_films(&mut self, peer: u64, event: PeerEvent) {
        let is_its = |page: &Visited| {
            let process = page.reels.process.as_ref();
            process.is_some_and(|of| of.id() == peer)
        };
        let Some((id, page)) = self.pages.iter_mut().find(|(_, page)| is_its(page)) else {
            // Its page has gone, and it is let go of with that.
            return;
        };
        let id = *id;
        let reels = &mut page.reels;
        let process = reels.process.as_mut().expect("just seen");
        let mut broken = Vec::new();
        match process.hear(event) {
            Ok(all) => {
                for heard in all {
                    match heard {
                        Said::Drawn(film, frame) => reels.frames.push_back((film, frame)),
                        Said::Shows(film, at, size, places, times) => {
                            reels.shows.push_back((film, at, size, places, times));
                        }
                        Said::Breaks(film, at) => {
                            let of = reels.films.get(&film);
                            broken.extend(of.map(|of| (of.document, film, at)));
                        }
                    }
                }
            }
            Err(gone) => {
                let why = format!("{gone:?}");
                let url = page.document.url();
                eprintln!("[host] @FILMSGONE {}", json_object!("url": url, "why": why));
                if matches!(gone, Gone::Ended(_)) {
                    let all = reels.films.iter();
                    broken.extend(all.map(|(film, of)| (of.document, *film, Break::GONE)));
                    self.loses_films(id);
                }
            }
        }
        for (document, film, at) in broken {
            self.film_breaks((id, document), film, at);
        }
    }

    /// The visit of a page is there no more, or the process of its films.
    pub(super) fn loses_films(&mut self, id: PageId) {
        let Some(page) = self.pages.get_mut(&id) else {
            return;
        };
        let reels = std::mem::take(&mut page.reels);
        let mut unseen = Vec::new();
        for (film, own) in reels.films {
            self.lost.extend(reels.name.map(|name| root(name, film)));
            unseen.extend(own.unseen(film));
        }
        for (document, film, at, size) in unseen {
            self.gives_picture(id, (document, film, at, size), None);
        }
    }

    /// The next picture of any film, or else when it is due.
    pub(super) fn next_film(&mut self, now: Instant) -> Result<Picture, Option<Instant>> {
        let mut next: Option<Instant> = None;
        let pages: Vec<PageId> = self.pages.keys().copied().collect();
        for id in pages {
            let rests = self.gives_pictures(id, Instant::now());
            next = next.into_iter().chain(rests).min();
            let page = self.pages.get_mut(&id).expect("just seen");
            let began = page.began;
            let moment = |at: u32| began + Duration::from_millis(at.into());
            let (film, frame) = match page.reels.next(moment, now) {
                Ok(next) => next,
                Err(when) => {
                    next = next.into_iter().chain(when).min();
                    continue;
                }
            };
            let page = &self.pages[&id];
            let reels = &page.reels;
            let named = reels.name.zip(reels.process.as_ref());
            let own = reels.films.get(&film);
            let document = own.map(|own| page.outer_of(own.document));
            let top = document.and_then(|of| self.top_of((id, of)));
            if let Some(((name, process), top)) = named.zip(top) {
                return Ok(Picture {
                    of: root(name, film),
                    top,
                    within: Some((id, Whose::Film { film })),
                    is_picker: false,
                    memory: process.memory().clone(),
                    frame: Arc::new(frame),
                });
            }
        }
        Err(next)
    }

    /// The window shows this of a film, if it is one.
    pub(super) fn sees_film(&mut self, sees: &Sees) {
        let (name, document) = sees.of;
        let mut pages = self.pages.values_mut();
        let reels =
            pages.find_map(|page| (page.reels.name == Some(name)).then_some(&mut page.reels));
        if let Some(process) = reels.and_then(|of| of.process.as_mut()) {
            process.shown(Film(document.0), sees.frame, sees.size(), sees.wants());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::films::{Shot, Stretch};
    use apiclient_messages::{Bytes, List};

    #[test]
    fn a_picture_that_another_is_behind_is_passed_over() {
        let began = Instant::now();
        let moment = |at: u32| began + Duration::from_millis(at.into());
        let of = |film: u32, number: u32, at: u32| {
            let frame = Frame {
                number,
                at,
                ..crate::page_view::tests::picture(number, 100, (0, 0), Vec::new())
                    .frame
                    .as_ref()
                    .clone()
            };
            (Film(film), frame)
        };
        let mut reels = Reels {
            frames: [of(1, 1, 10), of(2, 1, 15), of(1, 2, 20), of(1, 3, 50)].into(),
            ..Reels::default()
        };
        let mut next = |at: u32| {
            let next = reels.next(moment, moment(at));
            next.map(|(film, frame)| (film.0, frame.number))
        };
        assert_eq!(next(5), Err(Some(moment(10))));
        assert_eq!(next(30), Ok((2, 1)));
        assert_eq!(next(30), Ok((1, 2)));
        assert_eq!(next(30), Err(Some(moment(50))));
        assert_eq!(next(50), Ok((1, 3)));
        assert_eq!(next(50), Err(None));
    }

    fn says(own: &mut Own, does: &Does) -> (bool, u64) {
        (own.hears(does), own.weight - ENTRY)
    }

    #[test]
    fn whatever_a_page_names_of_a_film_weighs_something() {
        let bytes = |count: usize| Bytes::new(vec![0; count]).expect("short");
        let shot = Shot {
            shown: 0,
            duration: 1,
            length: 1,
            is_sync: true,
        };
        let shots = |piece, count| Does::Shots {
            of: Kind::Pictures,
            piece,
            head: 0,
            shots: List::new(vec![shot; count]).expect("short"),
        };
        let line = |pieces: &[u32], is_last| {
            let stretch = |piece: &u32| Stretch {
                piece: *piece,
                from: 0,
                to: 1,
            };
            let stretches = List::new(pieces.iter().map(stretch).collect()).expect("short");
            Does::Line {
                of: Kind::Pictures,
                stretches,
                is_last,
            }
        };
        let mut own = Own::new(Document(1), None);
        let more = Does::Bytes {
            of: Kind::Pictures,
            piece: 1,
            bytes: bytes(100),
        };
        assert_eq!(says(&mut own, &more), (false, 0), "there is no such piece");
        assert_eq!(says(&mut own, &shots(1, 0)), (true, ENTRY));
        assert_eq!(says(&mut own, &shots(2, 1)), (true, 2 * ENTRY + SHOT));
        let one = 2 * ENTRY + SHOT + 100;
        assert_eq!(says(&mut own, &more), (true, one));
        // Parts of a line that has no end, and of what is none.
        for part in 1..5 {
            let weight = one + part * 2 * STRETCH;
            assert_eq!(says(&mut own, &line(&[1, 9], false)), (true, weight));
        }
        assert!(own.named.len() == 1);
        let left = ENTRY + 100 + 9 * STRETCH;
        assert_eq!(says(&mut own, &line(&[1], true)), (true, left));
        assert_eq!(says(&mut own, &line(&[], true)), (true, 0));
        assert!(own.pieces.is_empty() && own.named.is_empty());
    }
}

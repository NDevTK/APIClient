//! The films of a page's visit, with the process that makes pictures of them (host/films). The file of one is a reply that the zone kept from when it came,
//! so its renderer says nothing of it but the number of the request; what a page has itself, its renderer says in pieces.
//!
//! To the window a film is as a document in a frame is, whose page is one that nobody else has ([`Reels::name`]).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use apiclient_films::{Films, Gone, Heard};
use apiclient_messages::films::{Break, Does, Film};
use apiclient_messages::picture::{Frame, Whose};
use apiclient_messages::visit::Input;
use apiclient_messages::{Destination, Document, Request};
use apiclient_net_stack::json_object;
use apiclient_renderer::{Answer, Asked};
use apiclient_sandbox::pump::{PeerEvent, Pump};
use apiclient_sandbox::read_only::ReadOnlyMemory;

use super::{PageId, Root, Solving, Visited};
use crate::page_view::{Picture, Sees};

/// How many bytes the zone keeps for the films of a page, and how many of these it has. What a page plays beyond that has no pictures. A placeholder: it is
/// what 25 films of five minutes have at a megabit a second.
///
/// Residual. Not covered: a page that shows more than that in its life, as one does that scrolls on and on. The next diff builds: a file that is let go
/// as its film is far from what is seen, and asked for again of the cache. Absence shows as: `@FILMS` with "full", and a video that stays empty.
const MOST: u64 = 1 << 30;
const COUNT: usize = 1000;

#[derive(Default)]
pub struct Reels {
    /// What came for videos, and how many bytes all of that has: each until the last film of it ends.
    files: BTreeMap<Request, ReadOnlyMemory>,
    size: u64,
    /// The page that the window has the films under, and their process, once there is one.
    name: Option<PageId>,
    process: Option<Films>,
    films: BTreeMap<Film, Own>,
    /// What the visit said that the process was not told.
    waiting: Vec<(Document, Film, Does)>,
    /// The pictures that the window did not get yet.
    frames: VecDeque<(Film, Frame)>,
}

/// A film of a page.
struct Own {
    document: Document,
    /// The request that its file came by, where it is one.
    request: Option<Request>,
    /// How many bytes each of its pieces has, and which are named by the part of a line that came.
    pieces: BTreeMap<u32, u64>,
    named: BTreeSet<u32>,
}

impl Own {
    fn new(document: Document, request: Option<Request>) -> Own {
        Own {
            document,
            request,
            pieces: BTreeMap::new(),
            named: BTreeSet::new(),
        }
    }

    /// Notes what a message does to its size, which is another by so much then.
    fn grows(&mut self, does: &Does) -> i64 {
        match does {
            Does::Bytes { bytes, .. } | Does::Part { bytes, .. } => {
                let piece = match does {
                    Does::Bytes { piece, .. } => *piece,
                    _ => 0,
                };
                *self.pieces.entry(piece).or_default() += bytes.len() as u64;
                bytes.len() as i64
            }
            Does::Line { stretches, is_last } => {
                self.named.extend(stretches.iter().map(|of| of.piece));
                if !is_last {
                    return 0;
                }
                let named = std::mem::take(&mut self.named);
                let before = self.size();
                self.pieces.retain(|piece, _| named.contains(piece));
                -((before - self.size()) as i64)
            }
            _ => 0,
        }
    }

    fn size(&self) -> u64 {
        self.pieces.values().sum()
    }
}

impl Reels {
    /// Keeps the file of a reply to the visit, where it may be one of a film.
    pub fn came(&mut self, asked: &Asked, answer: &Answer) {
        let Answer::Reply(reply) = answer else { return };
        let size = reply.body.len() as u64;
        let is_one = asked.destination == Destination::Video
            && (200..300).contains(&reply.status)
            && size > 0;
        if !is_one {
            return;
        }
        if self.size + size > MOST || self.films.len() >= COUNT {
            return eprintln!("[host] @FILMS {}", json_object!("full": self.size));
        }
        match ReadOnlyMemory::of(&reply.body) {
            Ok(file) => {
                self.size += size;
                self.files.insert(asked.request, file);
            }
            Err(why) => eprintln!("[host] no memory for a film of {size} bytes: {why}"),
        }
    }

    pub fn does(&mut self, document: Document, film: Film, does: Does) {
        self.waiting.push((document, film, does));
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

    fn ends(&mut self, film: Film) -> bool {
        let Some(own) = self.films.remove(&film) else {
            return false;
        };
        self.size -= own.size();
        if let Some(request) = own.request
            && !self.films.values().any(|of| of.request == own.request)
            && let Some(file) = self.files.remove(&request)
        {
            self.size -= file.len() as u64;
        }
        self.frames.retain(|(of, _)| *of != film);
        self.process
            .iter_mut()
            .for_each(|of| of.does(film, Does::Ends));
        true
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
    /// Has the processes do what the visits did with their films, and starts those that are wanted.
    ///
    /// A document hears of each film that there is no room for, as of one that breaks.
    pub fn run_films(&mut self, pump: &Pump) {
        let mut broken = Vec::new();
        for (id, page) in &mut self.pages {
            let now = page.at(Instant::now());
            let reels = &mut page.reels;
            for (document, film, does) in std::mem::take(&mut reels.waiting) {
                let own = match &does {
                    Does::File { request } => Some(Some(*request)),
                    Does::Opens => Some(None),
                    _ => None,
                };
                // A number that it has already is one of its renderer's making.
                let is_over = own.is_some() || does == Does::Ends;
                if is_over && reels.ends(film) {
                    self.lost.extend(reels.name.map(|name| root(name, film)));
                }
                if let Some(request) = own {
                    let file = request.map(|request| reels.files.get(&request));
                    // The file of a reply that was too large is not here.
                    if file.is_some_and(|file| file.is_none()) || reels.films.len() >= COUNT {
                        broken.push(((*id, document), film));
                        continue;
                    }
                    if reels.process.is_none() {
                        let process = Films::start(pump, &program(), &[]);
                        self.last += 1;
                        reels.name = Some(PageId(self.last));
                        reels.process = Some(process.unwrap_or_else(|why| crate::refused(&why)));
                    }
                    let process = reels.process.as_mut().expect("just seen");
                    match file.flatten() {
                        Some(file) => process.opens(film, file),
                        None => process.does(film, Does::Opens),
                    }
                    reels.films.insert(film, Own::new(document, request));
                    continue;
                }
                let own = reels.films.get_mut(&film).zip(reels.process.as_mut());
                let Some((own, process)) = own else { continue };
                if let Does::Goes { clock } = does {
                    process.goes(film, now, clock);
                    continue;
                }
                reels.size = reels.size.saturating_add_signed(own.grows(&does));
                process.does(film, does);
                if reels.size > MOST {
                    eprintln!("[host] @FILMS {}", json_object!("full": reels.size));
                    reels.ends(film);
                    self.lost.extend(reels.name.map(|name| root(name, film)));
                    broken.push(((*id, document), film));
                }
            }
        }
        for (root, film) in broken {
            self.film_breaks(root, film, Break::GONE);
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
                        Heard::Drawn(film, frame) => reels.frames.push_back((film, frame)),
                        Heard::Breaks(film, at) => {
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
        if let Some(name) = reels.name {
            let films = reels.films.into_keys();
            self.lost.extend(films.map(|film| root(name, film)));
        }
    }

    /// The next picture of any film, or else when it is due.
    pub(super) fn next_film(&mut self, now: Instant) -> Result<Picture, Option<Instant>> {
        let mut next: Option<Instant> = None;
        let pages: Vec<PageId> = self.pages.keys().copied().collect();
        for id in pages {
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
}

//! The films of a page (messages/src/films.rs), which a process in the sandbox makes pictures of (film_process.rs): the zone's side of that. A page has one
//! of its own once its visit has a film. What the process says is a stranger's word, and one that says what it must not is ended.

mod crew;
mod draw;
pub mod film_process;
mod reel;
mod screen;
mod sound;
mod strip;

use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use apiclient_messages::films::{Break, Clock, Does, Film, FromFilms, Times, ToFilms, tiles_of};
use apiclient_messages::fonts::Shared;
use apiclient_messages::picture::{Frame, Ground, Layer, TILE, TILE_BYTES, TILES, UNSHOWN, Wanted};
use apiclient_messages::sounds;
use apiclient_messages::visit::Size;
use apiclient_messages::{Bytes, Reader, frame};
use apiclient_sandbox::platform::monotonic_ns;
use apiclient_sandbox::pump::{Peer, PeerEvent, Pump};
use apiclient_sandbox::read_only::ReadOnlyMemory;
use apiclient_sandbox::region::Region;
use apiclient_sandbox::{Exit, Priority, Refused, Role, Sandboxed, Spec, channel};

/// How a process broke the conversation, or ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Gone {
    /// It said what is no message, or a frame that may not be.
    Broke(String),
    Crashed(String),
    Ended(Exit),
}

/// What it says of a film.
#[derive(Clone, PartialEq, Eq, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "a frame is moved to where it stays at once"
)]
pub enum Heard {
    Drawn(Film, Frame),
    /// The film stops at this picture, which is broken. Once of each.
    Breaks(Film, Break),
    /// What a canvas is to have: the time that was named, the size, where the tiles are until `Films::takes`, or none of a picture that is not, and its times.
    Shows(Film, u64, Size, Vec<u32>, Times),
}

/// So many messages may wait that it did not read.
const UNREAD: usize = 4096;

pub struct Films {
    peer: Peer,
    memory: Arc<Region>,
    said: Said,
    is_ended: bool,
}

/// What it said, and may say.
#[derive(Default)]
struct Said {
    reader: Reader<FromFilms>,
    /// What it is told of a film has a number of its own, which goes up with each. So one that it has no more is one below `next` that is not here: it
    /// may have said something of that before it heard so.
    next: u32,
    films: BTreeMap<Film, Its>,
    /// By the page's own number.
    numbers: BTreeMap<Film, Film>,
}

/// A film that it has.
struct Its {
    of: Film,
    /// The numbers of its last frame and of the one that is shown.
    last: u32,
    shown: u32,
    is_broken: bool,
    /// The pictures that it was asked for and has not given yet.
    asked: VecDeque<(u64, Size)>,
}

impl Said {
    /// Its number for a new film, or none where there is no other any more.
    fn opens(&mut self, of: Film) -> Option<Film> {
        self.ends(of);
        self.next = self.next.checked_add(1)?;
        let film = Film(self.next);
        self.numbers.insert(of, film);
        let new = Its {
            of,
            last: 0,
            shown: 0,
            is_broken: false,
            asked: VecDeque::new(),
        };
        self.films.insert(film, new);
        Some(film)
    }

    fn ends(&mut self, of: Film) -> Option<Film> {
        let film = self.numbers.remove(&of)?;
        self.films.remove(&film);
        Some(film)
    }

    fn hear(&mut self, bytes: &[u8]) -> Result<Vec<Heard>, Gone> {
        self.reader.push(bytes);
        let mut all = Vec::new();
        while let Some(message) = (self.reader.take()).map_err(|why| broke(format!("{why:?}")))? {
            match message {
                FromFilms::Drawn { film, frame } => {
                    let Some(own) = self.its(film)? else { continue };
                    let is_next = own.last.checked_add(1) == Some(frame.number);
                    let is_in_time = frame.number.wrapping_sub(own.shown) <= UNSHOWN;
                    let is_right = frame.names_what_it_has() && is_no_page(&frame);
                    if !is_next || !is_in_time || !is_right {
                        return Err(broke(format!("frame {} of {film:?}", frame.number)));
                    }
                    own.last = frame.number;
                    all.push(Heard::Drawn(own.of, frame));
                }
                FromFilms::Breaks { film, at } => {
                    let Some(own) = self.its(film)? else { continue };
                    if std::mem::replace(&mut own.is_broken, true) {
                        return Err(broke(format!("{film:?} is broken twice")));
                    }
                    all.push(Heard::Breaks(own.of, at));
                }
                FromFilms::Shows {
                    film,
                    places,
                    times,
                } => {
                    let Some(own) = self.its(film)? else { continue };
                    let what = || broke(format!("a picture of {film:?} that nobody asked for so"));
                    let (at, size) = own.asked.pop_front().ok_or_else(what)?;
                    let count =
                        tiles_of(&size).map_or(0, |[across, down]| (across * down) as usize);
                    let is_there = |of: &u32| (*of as usize) < TILES;
                    if !(places.is_empty() || places.len() == count && places.iter().all(is_there))
                    {
                        return Err(what());
                    }
                    all.push(Heard::Shows(own.of, at, size, places.to_vec(), times));
                }
                FromFilms::Crashed { what } => return Err(Gone::Crashed(what.to_string())),
            }
        }
        Ok(all)
    }

    /// The film that it means, or none of one that it has no more.
    fn its(&mut self, film: Film) -> Result<Option<&mut Its>, Gone> {
        match (1..=self.next).contains(&film.0) {
            true => Ok(self.films.get_mut(&film)),
            false => Err(broke(format!("a word of {film:?}, which it never had"))),
        }
    }
}

fn broke(what: String) -> Gone {
    Gone::Broke(what)
}

/// Whether nothing is in this frame but one layer of tiles. What the window takes from a page beside that has a meaning for what the person does there: where
/// they write and whether that is a password, what scrolls, and which documents are within it. A film has none of it.
fn is_no_page(frame: &Frame) -> bool {
    let Frame {
        number: _,
        at: _,
        width: _,
        height: _,
        map: _,
        tiles: _,
        left,
        top,
        wheels,
        across,
        down,
        thumb,
        track,
        bars,
        ground,
        holds,
        writes,
        lines,
        letters,
        scrollers,
        stickies,
        layers,
        groups,
        backdrops,
        embeds,
    } = frame;
    let numbers = [left, top, wheels, across, down, thumb, track, ground];
    numbers.into_iter().all(|of| *of == 0)
        && matches!(
            &layers[..],
            [Layer {
                on: Ground::Page,
                ..
            }]
        )
        && bars.is_none()
        && (holds.is_empty() && writes.is_none() && lines.is_empty() && letters.is_empty())
        && (scrollers.is_empty() && stickies.is_empty() && groups.is_empty())
        && (backdrops.is_empty() && embeds.is_empty())
}

impl Films {
    /// Starts the process, which `program` is with these arguments behind its name. `room`: how many bytes the frames of its decoders may have. `began`: when the
    /// page's time did.
    pub fn start(
        pump: &Pump,
        program: &Path,
        room: u64,
        began: Instant,
        args: &[&OsStr],
    ) -> Result<Films, Refused> {
        let memory = Region::new(sounds::MEMORY);
        let (ours, theirs) = channel();
        let room = format!("{}{room}", film_process::ROOM);
        let own = [program.as_os_str(), OsStr::new(film_process::SWITCH)];
        let before = u64::try_from(began.elapsed().as_nanos()).expect("no page is so old");
        let began = monotonic_ns().saturating_sub(before);
        let began = format!("{}{began}", film_process::BEGAN);
        let args = args.iter().copied();
        let args = args.chain([OsStr::new(&room), OsStr::new(&began)]);
        let args: Vec<_> = own.into_iter().chain(args).collect();
        let child = Sandboxed::spawn(Spec {
            role: Role::Films,
            program,
            args: &args,
            env: &[],
            read: &[],
            channel: theirs,
            region: Some(&memory),
            priority: Priority::UserBlocking,
        })?;
        Ok(Films {
            peer: pump.add(child, ours),
            memory: Arc::new(memory),
            said: Said::default(),
            is_ended: false,
        })
    }

    /// The peer's id, by which the pump names it in what it reports.
    pub fn id(&self) -> u64 {
        self.peer.id()
    }

    pub fn pids(&self) -> Vec<u32> {
        self.peer.pids()
    }

    /// Where it draws.
    pub fn memory(&self) -> &Arc<Region> {
        &self.memory
    }

    pub fn has(&self, film: Film) -> bool {
        self.said.numbers.contains_key(&film)
    }

    fn say(&mut self, message: &ToFilms) {
        if self.is_ended {
            return;
        }
        if self.peer.unsent() > UNREAD {
            // It reads nothing for long, though it does nothing else on that thread.
            return self.stop();
        }
        self.peer.send(frame(message));
    }

    /// Gives it a new film with the file of that.
    pub fn opens(&mut self, of: Film, file: &ReadOnlyMemory) {
        // Its process has ended where it takes nothing, of which the pump tells.
        let Ok(beside) = self.peer.hand_memory(file) else {
            return;
        };
        let shared = Shared {
            length: u32::try_from(file.len()).expect("a reply is no longer"),
            handle: Bytes::new(&beside.bytes[..]).expect("a handle has 8 bytes at most"),
        };
        let Some(film) = self.said.opens(of) else {
            return self.stop();
        };
        let message = frame(&ToFilms::File { film, file: shared });
        self.peer.send_handing(message, beside);
    }

    /// Has it do this with a film, that is, neither of the two that have a word of their own here.
    pub fn does(&mut self, of: Film, does: Does) {
        let film = match does {
            Does::File { .. } | Does::Goes { .. } => unreachable!("{does:?} is said otherwise"),
            Does::Opens => match self.said.opens(of) {
                None => return self.stop(),
                film => film,
            },
            Does::Ends => self.said.ends(of),
            _ => self.said.numbers.get(&of).copied(),
        };
        if let (Does::Shows { at, size }, Some(film)) = (&does, &film) {
            let own = self.said.films.get_mut(film);
            let asked = &mut own.expect("each number has its film").asked;
            asked.push_back((*at, size.clone()));
        }
        if let Some(film) = film {
            self.say(&ToFilms::Does { film, does });
        }
    }

    /// The pixels of a picture that it gave, row by row, whose places are free with this.
    pub fn takes(&mut self, of: Film, size: &Size, places: &[u32]) -> Vec<u8> {
        let [across, _] = tiles_of(size).expect("it was asked for");
        let [width, height] = [size.width, size.height].map(|side| side as usize);
        const WIDE: usize = TILE as usize;
        let mut all = vec![[0; 4]; width * height];
        for (at, place) in places.iter().enumerate() {
            let [left, top] = [at % across as usize, at / across as usize].map(|at| at * WIDE);
            let count = WIDE.min(width - left);
            for y in 0..WIDE.min(height - top) {
                let from = *place as usize * TILE_BYTES + y * WIDE * 4;
                let to = &mut all[(top + y) * width + left..][..count];
                self.memory.read(from, to);
            }
        }
        if let Some(film) = self.said.numbers.get(&of).copied() {
            self.say(&ToFilms::Took { film });
        }
        all.into_flattened()
    }

    /// Tells it the clock of a film.
    pub fn goes(&mut self, of: Film, clock: Clock) {
        if let Some(film) = self.said.numbers.get(&of).copied() {
            self.say(&ToFilms::Goes { film, clock });
        }
    }

    /// The window shows this frame of a film, and wants this of a picture of this size.
    pub fn shown(&mut self, of: Film, shown: u32, size: Size, wants: Wanted) {
        let Some(film) = self.said.numbers.get(&of).copied() else {
            return;
        };
        let own = self.said.films.get_mut(&film);
        own.expect("each number has its film").shown = shown;
        self.say(&ToFilms::Shown {
            film,
            frame: shown,
            size,
            wants,
        });
    }

    /// What an event of its peer says, or how it is gone.
    pub fn hear(&mut self, event: PeerEvent) -> Result<Vec<Heard>, Gone> {
        let heard = match event {
            PeerEvent::Ended(exit) => return Err(Gone::Ended(exit)),
            PeerEvent::Closed => return Ok(Vec::new()),
            PeerEvent::Bytes(_) if self.is_ended => return Ok(Vec::new()),
            PeerEvent::Bytes(bytes) => self.said.hear(&bytes),
        };
        if heard.is_err() {
            self.stop();
        }
        heard
    }

    /// Ends it at once: nobody wants anything more of it.
    pub fn stop(&mut self) {
        self.is_ended = true;
        self.peer.end(Duration::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_kept_of_a_film_that_ended() {
        let mut said = Said::default();
        for of in 0..1000 {
            let film = said.opens(Film(of)).expect("a number");
            assert_eq!((film, said.ends(Film(of))), (Film(of + 1), Some(film)));
        }
        assert!(said.films.is_empty() && said.numbers.is_empty());
        let breaks = |film| {
            frame(&FromFilms::Breaks {
                film: Film(film),
                at: Break::GONE,
            })
        };
        assert_eq!(
            said.hear(&breaks(1000)),
            Ok(Vec::new()),
            "it may not know yet"
        );
        assert!(said.hear(&breaks(1001)).is_err(), "it never had one");
    }
}

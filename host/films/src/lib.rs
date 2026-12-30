//! The films of a page (messages/src/films.rs), which a process in the sandbox makes pictures of (film_process.rs): the zone's side of that. A page has one
//! of its own once its visit has a film. What the process says is a stranger's word, and one that says what it must not is ended.

mod draw;
pub mod film_process;
mod reel;
mod screen;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use apiclient_messages::films::{Break, Clock, Does, Film, FromFilms, ToFilms};
use apiclient_messages::fonts::Shared;
use apiclient_messages::picture::{Frame, Ground, Layer, MEMORY, UNSHOWN, Wanted};
use apiclient_messages::visit::Size;
use apiclient_messages::{Bytes, Reader, frame};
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
    /// The films that it has, each with the numbers of its last frame and of the one that is shown.
    films: BTreeMap<Film, [u32; 2]>,
    /// Those that it has no more, of which it may have said a frame before it heard that.
    ended: BTreeSet<Film>,
    /// Those of which it said that they are broken.
    broken: BTreeSet<Film>,
}

impl Said {
    fn opens(&mut self, film: Film) {
        self.ended.remove(&film);
        self.broken.remove(&film);
        self.films.insert(film, [0; 2]);
    }

    fn hear(&mut self, bytes: &[u8]) -> Result<Vec<Heard>, Gone> {
        let broke = |what: String| Gone::Broke(what);
        self.reader.push(bytes);
        let mut all = Vec::new();
        while let Some(message) = (self.reader.take()).map_err(|why| broke(format!("{why:?}")))? {
            let (film, frame) = match message {
                FromFilms::Drawn { film, frame } => (film, frame),
                FromFilms::Breaks { film, at } => {
                    let is_new = self.broken.insert(film);
                    let is_its = self.films.contains_key(&film) || self.ended.contains(&film);
                    if !is_its || !is_new {
                        return Err(broke(format!("a word of {film:?}, which it has not")));
                    }
                    if self.films.contains_key(&film) {
                        all.push(Heard::Breaks(film, at));
                    }
                    continue;
                }
                FromFilms::Crashed { what } => return Err(Gone::Crashed(what.to_string())),
            };
            if self.ended.contains(&film) {
                continue;
            }
            let Some([last, shown]) = self.films.get_mut(&film) else {
                return Err(broke(format!("a frame of {film:?}, which it has not")));
            };
            let is_next = last.checked_add(1) == Some(frame.number);
            let is_in_time = frame.number.wrapping_sub(*shown) <= UNSHOWN;
            let is_right = frame.names_what_it_has() && is_no_page(&frame);
            if !is_next || !is_in_time || !is_right {
                return Err(broke(format!("frame {} of {film:?}", frame.number)));
            }
            *last = frame.number;
            all.push(Heard::Drawn(film, frame));
        }
        Ok(all)
    }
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
        && (holds.is_empty() && writes.is_none() && lines.is_empty() && letters.is_empty())
        && (scrollers.is_empty() && stickies.is_empty() && groups.is_empty())
        && (backdrops.is_empty() && embeds.is_empty())
}

impl Films {
    /// Starts the process, which `program` is with these arguments behind its name.
    pub fn start(pump: &Pump, program: &Path, args: &[&OsStr]) -> Result<Films, Refused> {
        let memory = Region::new(MEMORY);
        let (ours, theirs) = channel();
        let own = [program.as_os_str(), OsStr::new(film_process::SWITCH)];
        let args: Vec<_> = own.into_iter().chain(args.iter().copied()).collect();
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
        self.said.films.contains_key(&film)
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
    pub fn opens(&mut self, film: Film, file: &ReadOnlyMemory) {
        // Its process has ended where it takes nothing, of which the pump tells.
        let Ok(beside) = self.peer.hand_memory(file) else {
            return;
        };
        let shared = Shared {
            length: u32::try_from(file.len()).expect("a reply is no longer"),
            handle: Bytes::new(&beside.bytes[..]).expect("a handle has 8 bytes at most"),
        };
        self.said.opens(film);
        let message = frame(&ToFilms::File { film, file: shared });
        self.peer.send_handing(message, beside);
    }

    /// Has it do this with a film, that is, neither of the two that have a word of their own here.
    pub fn does(&mut self, film: Film, does: Does) {
        match does {
            Does::File { .. } | Does::Goes { .. } => unreachable!("{does:?} is said otherwise"),
            Does::Opens => self.said.opens(film),
            Does::Ends => {
                if self.said.films.remove(&film).is_none() {
                    return;
                }
                self.said.ended.insert(film);
            }
            _ if !self.has(film) => return,
            _ => {}
        }
        self.say(&ToFilms::Does { film, does });
    }

    /// Tells it the clock of a film. `now`: the time of the page.
    pub fn goes(&mut self, film: Film, now: u32, clock: Clock) {
        if self.has(film) {
            self.say(&ToFilms::Goes { film, now, clock });
        }
    }

    /// The window shows this frame of a film, and wants this of a picture of this size.
    pub fn shown(&mut self, film: Film, shown: u32, size: Size, wants: Wanted) {
        let Some(own) = self.said.films.get_mut(&film) else {
            return;
        };
        own[1] = shown;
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

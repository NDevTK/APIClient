//! What the visit does with its films, in the zone's terms, and the pictures of them that its canvases have.

use apiclient_messages::films::{Break, Clock, Coding, Does, Film, Kind, Shot, Stretch};
use apiclient_messages::picture::Number;
use apiclient_messages::visit::Size;
use apiclient_messages::{Bytes, Document, List, Request, ToHost};
use media::track::Codec;
use raster::Pixel;
use raster::image::Pixels;
use renderer_page::FilmPicture;
use renderer_solver::{FilmBreak, FilmDoes, Shot as OfPage};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::Poll;

/// What a canvas waits for.
enum Asked {
    /// Nobody was asked yet, as the zone may not know the film.
    Waits,
    Comes,
    Is(Option<Pixels>),
}

/// The pictures of films that canvases are to have, of all documents of this process.
#[derive(Default)]
pub struct Pictures(Mutex<Shown>);

#[derive(Default)]
struct Shown {
    all: HashMap<FilmPicture, Asked>,
    /// The document of each film that the zone was told of.
    films: HashMap<u32, Document>,
}

impl Pictures {
    fn shown(&self) -> MutexGuard<'_, Shown> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whoever asks first gets it.
    pub fn takes(&self, of: FilmPicture) -> Poll<Option<Pixels>> {
        let mut shown = self.shown();
        match shown.all.entry(of) {
            Entry::Occupied(own) if matches!(own.get(), Asked::Is(_)) => match own.remove() {
                Asked::Is(pixels) => Poll::Ready(pixels),
                _ => unreachable!("just seen"),
            },
            Entry::Occupied(_) => Poll::Pending,
            Entry::Vacant(own) => {
                own.insert(Asked::Waits);
                Poll::Pending
            }
        }
    }

    /// The zone was told of a film of this document.
    pub fn has(&self, film: u32, document: Document) {
        self.shown().films.insert(film, document);
    }

    /// What the zone is to be asked now: of the films that it knows.
    pub fn questions(&self) -> Vec<ToHost> {
        let Shown { all, films } = &mut *self.shown();
        let waits = all.iter_mut().filter(|(_, of)| matches!(of, Asked::Waits));
        let known = waits.filter_map(|(of, state)| {
            let document = *films.get(&of.film)?;
            *state = Asked::Comes;
            let [width, height] = of.size.map(|side| side.unsigned_abs());
            Some(ToHost::Film {
                document,
                film: Film(of.film),
                does: Does::Shows {
                    at: of.at,
                    size: Size { width, height },
                },
            })
        });
        known.collect()
    }

    /// The answer to one.
    pub fn came(&self, of: FilmPicture, pixels: Option<Vec<Pixel>>) {
        if let Some(own) = self.shown().all.get_mut(&of) {
            *own = Asked::Is(pixels.map(|pixels| Pixels::multiplied(of.size, pixels)));
        }
    }
}

/// Where a film goes on from.
fn clock([since, at, rate, end]: [f64; 4], loud: f64, is_shifted: bool) -> Clock {
    // In microseconds, in which no film is longer.
    let micros = |seconds: f64| (seconds.clamp(0.0, 1e12) * 1e6).round() as u64;
    Clock {
        since: since.max(0.0) as u32,
        at: micros(at),
        end: micros(end),
        rate: Number(rate as f32),
        loud: Number(loud as f32),
        is_shifted,
    }
}

/// The parts of what is as long as it is, each with whether it is the last: one at least.
fn parts<T>(all: &[T], most: usize) -> impl Iterator<Item = (&[T], bool)> {
    let count = all.len().div_ceil(most).max(1);
    (0..count).map(move |at| {
        let from = at * most;
        let to = all.len().min(from + most);
        (&all[from..to], at + 1 == count)
    })
}

fn bytes(of: &[u8]) -> Bytes<{ Does::PART }> {
    Bytes::new(of).expect("a part is no longer")
}

/// Where a film stops, in the page's terms.
pub fn broken(at: &Break) -> FilmBreak {
    let Shot {
        shown,
        duration,
        length,
        is_sync,
    } = at.shot;
    FilmBreak {
        shot: OfPage {
            shown,
            duration,
            length,
            is_sync,
        },
        is_cut: at.is_cut,
    }
}

fn kind(is_sound: bool) -> Kind {
    if is_sound {
        Kind::Sound
    } else {
        Kind::Pictures
    }
}

/// Says it in as many messages as it takes. `request`: the zone's number of one of the page's.
pub fn does(of: FilmDoes, request: impl Fn(u32) -> Option<Request>, say: impl Fn(Does)) {
    match of {
        FilmDoes::File(number) => {
            // One that did not leave has no file.
            if let Some(request) = request(number - 1) {
                say(Does::File { request });
            }
        }
        FilmDoes::Opens => say(Does::Opens),
        FilmDoes::Whole(file) => {
            for (part, is_last) in parts(&file, Does::PART) {
                let bytes = bytes(part);
                say(Does::Part { bytes, is_last });
            }
        }
        FilmDoes::Head { head, codec } => {
            let of = kind(!codec.is_video());
            let (coding, record) = match codec {
                Codec::Avc(record) => (Coding::Avc, record),
                Codec::Vp9 => (Coding::Vp9, Box::default()),
                Codec::Aac(record) => (Coding::Aac, record),
                Codec::Mp3 => (Coding::Mp3, Box::default()),
                Codec::Pcm(record) => (Coding::Pcm, record),
                Codec::Opus(record) => (Coding::Opus, record),
                Codec::Vorbis(record) => (Coding::Vorbis, record),
                _ => (Coding::Other, Box::default()),
            };
            // One that is so long is none.
            if let Some(record) = Bytes::new(record) {
                say(Does::Head {
                    of,
                    head,
                    coding,
                    record,
                });
            }
        }
        FilmDoes::Piece {
            is_sound,
            piece,
            head,
            shots,
            bytes: all,
        } => {
            let of = kind(is_sound);
            let shot = |of: &OfPage| Shot {
                shown: of.shown,
                duration: of.duration,
                length: of.length,
                is_sync: of.is_sync,
            };
            for (part, _) in parts(&shots, Does::SHOTS) {
                let shots = part.iter().map(shot).collect();
                let shots = List::new(shots).expect("a part is no longer");
                say(Does::Shots {
                    of,
                    piece,
                    head,
                    shots,
                });
            }
            for (part, _) in parts(&all, Does::PART) {
                let bytes = bytes(part);
                say(Does::Bytes { of, piece, bytes });
            }
        }
        FilmDoes::Line {
            is_sound,
            stretches: line,
        } => {
            let of = kind(is_sound);
            let stretch = |[piece, from, to]: &[u32; 3]| Stretch {
                piece: *piece,
                from: *from,
                to: *to,
            };
            for (part, is_last) in parts(&line, Does::SHOTS) {
                let stretches = part.iter().map(stretch).collect();
                let stretches = List::new(stretches).expect("a part is no longer");
                say(Does::Line {
                    of,
                    stretches,
                    is_last,
                });
            }
        }
        FilmDoes::Goes {
            loud,
            is_shifted,
            since,
            at,
            rate,
            end,
        } => say(Does::Goes {
            clock: clock([since, at, rate, end], loud, is_shifted),
        }),
        FilmDoes::Ends => say(Does::Ends),
    }
}

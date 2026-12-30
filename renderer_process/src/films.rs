//! What the visit does with its films, in the zone's terms.

use apiclient_messages::films::{Break, Clock, Does, Shot, Stretch};
use apiclient_messages::picture::Number;
use apiclient_messages::{Bytes, List, Request};
use renderer_solver::{FilmBreak, FilmDoes, Shot as OfPage};

/// Where a film goes on from.
fn clock([since, at, rate, end]: [f64; 4]) -> Clock {
    // In microseconds, in which no film is longer.
    let micros = |seconds: f64| (seconds.clamp(0.0, 1e12) * 1e6).round() as u64;
    Clock {
        since: since.max(0.0) as u32,
        at: micros(at),
        end: micros(end),
        rate: Number(rate as f32),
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
        FilmDoes::Head { head, record } => {
            // One that is so long is none.
            if let Some(record) = Bytes::new(record) {
                say(Does::Head { head, record });
            }
        }
        FilmDoes::Piece {
            piece,
            head,
            shots,
            bytes: all,
        } => {
            let shot = |of: &OfPage| Shot {
                shown: of.shown,
                duration: of.duration,
                length: of.length,
                is_sync: of.is_sync,
            };
            for (part, _) in parts(&shots, Does::SHOTS) {
                let shots = part.iter().map(shot).collect();
                let shots = List::new(shots).expect("a part is no longer");
                say(Does::Shots { piece, head, shots });
            }
            for (part, _) in parts(&all, Does::PART) {
                let bytes = bytes(part);
                say(Does::Bytes { piece, bytes });
            }
        }
        FilmDoes::Line(line) => {
            let stretch = |[piece, from, to]: &[u32; 3]| Stretch {
                piece: *piece,
                from: *from,
                to: *to,
            };
            for (part, is_last) in parts(&line, Does::SHOTS) {
                let stretches = part.iter().map(stretch).collect();
                let stretches = List::new(stretches).expect("a part is no longer");
                say(Does::Line { stretches, is_last });
            }
        }
        FilmDoes::Goes {
            since,
            at,
            rate,
            end,
        } => say(Does::Goes {
            clock: clock([since, at, rate, end]),
        }),
        FilmDoes::Ends => say(Does::Ends),
    }
}

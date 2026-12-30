//! The films of a page, which are its videos: what its visit says of each, by a number that the page has for it, and what the zone and the process that
//! makes pictures of them (host/films) say to each other. That process has the bytes and decodes them. The page's renderer has the clock, and says where
//! a film stands only when that is not what the last word of it comes to.

use crate::field::{choice, record};
use crate::fonts::Shared;
use crate::picture::{Frame, MEMORY, Number, TILE, TILES, Wanted};
use crate::visit::Size;
use crate::{Bytes, Field, List, Piece, Request, Str, Wrong};

/// A film of a page, by the number that its renderer gave it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Film(pub u32);

impl Field for Film {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Film, Wrong> {
        u32::read(from).map(Film)
    }
}

record! {
    /// From `since` on, in milliseconds since the page began, a film goes on from the place `at` of itself, so many times as fast as it is, up to `end`,
    /// where it stands. Both places are in microseconds. Its sound is so loud, of which 1 is as it was made, and as high as it is, however fast it goes, or
    /// `is_shifted`: as much higher as it is faster.
    #[derive(Copy)]
    pub struct Clock {
        pub since: u32,
        pub at: u64,
        pub end: u64,
        pub rate: Number,
        pub loud: Number,
        pub is_shifted: bool,
    }
}

impl Clock {
    /// Where the film is at a moment of the page.
    pub fn at(&self, now: f64) -> u64 {
        let gone = (now - f64::from(self.since)).max(0.0) * 1000.0;
        let gone = (gone * f64::from(self.rate.0.max(0.0))) as u64;
        self.at.saturating_add(gone).min(self.end.max(self.at))
    }

    /// The moment at which it comes to a place that is ahead, or none where it does not.
    pub fn when(&self, at: u64) -> Option<f64> {
        if at <= self.at {
            return Some(f64::from(self.since));
        }
        let rate = f64::from(self.rate.0);
        let is_ahead = at <= self.end && rate > 0.0;
        is_ahead.then(|| f64::from(self.since) + (at - self.at) as f64 / 1000.0 / rate)
    }
}

choice! {
    /// What a visit does with a film.
    pub enum Does {
        /// It is a new one, whose pictures are in the file that this request was answered with.
        File { request: Request, } = 1,
        Goes { clock: Clock, } = 2,
        /// Nothing shows it any more.
        Ends = 3,
        /// It is a new one, whose pictures the page itself has: they come by the next ones, as a file or in pieces.
        Opens = 4,
        /// The next bytes of its file, which the page has itself, and whether they are the last.
        Part { bytes: Bytes<{ Does::PART }>, is_last: bool, } = 9,
        /// By what the samples of the pieces that name this are decoded, and what an MP4 file has for that decoder. Its pictures and its sound have pieces of their own.
        Head { of: Kind, head: u32, coding: Coding, record: Bytes<{ Does::PART }>, } = 5,
        /// The next samples of a piece, whose first ones make it, in the order in which they are decoded.
        Shots { of: Kind, piece: u32, head: u32, shots: List<Shot, { Does::SHOTS }>, } = 6,
        /// The next bytes of a piece: those of one sample behind the other.
        Bytes { of: Kind, piece: u32, bytes: Bytes<{ Does::PART }>, } = 7,
        /// The next stretches of all that the film has from now on, and whether they are the last. A piece that none of them names is gone.
        Line { of: Kind, stretches: List<Stretch, { Does::SHOTS }>, is_last: bool, } = 8,
        /// A canvas is to have the picture that the film shows at this time, in microseconds, so large. `ToRenderer::FilmPicture` answers it.
        Shows { at: u64, size: Size, } = 10,
        /// The first picture of those that has tiles and was not taken yet is, and their places are free again.
        Took = 11,
    }
}

choice! {
    #[derive(Copy, PartialOrd, Ord)]
    pub enum Kind {
        Pictures = 0,
        Sound = 1,
    }
}

choice! {
    /// How samples are coded: see `media::track::Codec`, whose records these have.
    #[derive(Copy)]
    pub enum Coding {
        Avc = 0,
        Aac = 1,
        Mp3 = 2,
        Pcm = 4,
        Opus = 5,
        Vorbis = 6,
        Vp9 = 7,
        Flac = 8,
        Av1 = 9,
        /// One that nothing here decodes.
        Other = 3,
    }
}

record! {
    /// From when until before when a film shows a picture, in microseconds.
    #[derive(Copy)]
    pub struct Times {
        pub begins: u64,
        pub ends: u64,
    }
}

/// How many bytes the memory has in which the process of a page's films gives the pictures that canvases are to have, in tiles as those of `picture::MEMORY`.
///
/// - The process of the films writes there and reads nothing of it. The renderer has it to read alone. The zone hands it to both and looks at none of it.
/// - What is there may be another thing at each look, whatever the writer said of it. The renderer copies a picture once, and any bytes are a colour: it is no way in.
/// - It is of the visit of one page: the zone has it made with the process of that page's films, which nobody else has, and gives it to that visit's renderer alone.
/// - Where the process ends, whatever was asked of it is answered with no picture, and the renderer's view shows what was drawn last until the next process brings memory
///   of its own. Where the visit ends, its films' process is ended too. The memory goes with the last of the three that has it.
pub const SHEET: usize = MEMORY;

/// How many tiles a picture of this size has across and down, or none of one that nobody makes: it has a side of none, or more tiles than half of all.
pub fn tiles_of(size: &Size) -> Option<[u32; 2]> {
    let all = [size.width, size.height].map(|side| side.div_ceil(TILE));
    let count = u64::from(all[0]) * u64::from(all[1]);
    (1..=TILES as u64 / 2).contains(&count).then_some(all)
}

impl Does {
    /// The most bytes, or pictures, that one message brings.
    pub const PART: usize = 60 * 1024;
    pub const SHOTS: usize = 2048;
}

record! {
    /// A picture of a piece: when it is shown and for how long, in microseconds, how many bytes it has, and whether a decoder can begin with it.
    #[derive(Copy)]
    pub struct Shot {
        pub shown: i64,
        pub duration: i64,
        pub length: u32,
        pub is_sync: bool,
    }
}

record! {
    /// The pictures of a piece from one on up to another.
    #[derive(Copy)]
    pub struct Stretch {
        pub piece: u32,
        pub from: u32,
        pub to: u32,
    }
}

choice! {
    /// What the zone says to the process of a page's films, which ends where the stream does.
    pub enum ToFilms {
        /// A new film, whose file comes beside this.
        File { film: Film, file: Shared, } = 1,
        /// The memory comes beside this that the pictures of `Does::Shows` go into: `SHEET`.
        Sheet { sheet: Shared, } = 6,
        /// Its page does this with it, which is neither `Does::File` nor `Does::Goes`.
        Does { film: Film, does: Does, } = 4,
        /// Its clock is this one from now on.
        Goes { film: Film, clock: Clock, } = 2,
        /// The window shows this frame, and wants this of a picture of this size, as `ToRenderer::Shown` has it.
        Shown { film: Film, frame: u32, size: Size, wants: Wanted, } = 3,
    }
}

record! {
    /// What a film is broken at: the picture that comes to the decoder behind the one of which it makes nothing, or none where the bytes end there.
    #[derive(Copy)]
    pub struct Break {
        pub shot: Shot,
        pub is_cut: bool,
    }
}

impl Break {
    /// At its end, or as its decoder ended.
    pub const GONE: Break = Break {
        shot: Shot {
            shown: 0,
            duration: 0,
            length: 0,
            is_sync: false,
        },
        is_cut: true,
    };
}

choice! {
    // One is alive at a time, so its size is nobody's room.
    #[allow(clippy::large_enum_variant)]
    pub enum FromFilms {
        /// As `ToHost::Drawn`.
        Drawn { film: Film, frame: Frame, } = 1,
        /// The answer to the first `Does::Shows` of the film without one: the places in the sheet of the tiles of that picture, row by row, or none of one that is not, and from when until
        /// before when the film shows it.
        Shows { film: Film, places: List<u32, TILES>, times: Times, } = 4,
        /// The film goes no further.
        Breaks { film: Film, at: Break, } = 3,
        /// A check failed, by which it ends.
        Crashed { what: Str<4096>, } = 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_says_when_and_where() {
        let clock = Clock {
            since: 100,
            at: 2_000_000,
            end: 5_000_000,
            rate: Number(2.0),
            loud: Number(1.0),
            is_shifted: false,
        };
        assert_eq!(clock.at(0.0), 2_000_000);
        assert_eq!(clock.at(600.0), 3_000_000);
        assert_eq!(clock.at(9999.0), 5_000_000);
        assert_eq!(clock.when(3_000_000), Some(600.0));
        assert_eq!(clock.when(1), Some(100.0));
        assert_eq!(clock.when(5_000_001), None);
        let stands = Clock {
            rate: Number(0.0),
            ..clock
        };
        assert_eq!((stands.at(1e9), stands.when(2_000_001)), (2_000_000, None));
    }
}

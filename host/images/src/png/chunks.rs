//! PNG §5 Datastream structure: a file's chunks, what they state, and which fault of one ends the decode. A fault in a critical chunk
//! does; an ancillary chunk with one is passed over as if it were not there, but for `fcTL` and the two faults the png crate answers
//! as the input's: a `cICP` of values PNG does not take, and an indexed image's `bKGD` before its `PLTE`. A chunk is read only where
//! all of it and its checksum are there.

use std::ops::Range;
use std::sync::Arc;

use apiclient_compression::zlib::contrib::optimizations::inflate::InflateState;
use apiclient_compression::zlib::{MAX_WBITS, Z_OK, Z_STREAM_END};

use super::adam7;
use super::datastream::Datastream;
use crate::animation::{Disposal, Place};
use crate::crc32::Crc32;
use crate::{Color, exif};

const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// The png crate's default limit on what it holds of one file, which the largest chunk it keeps and an inflated profile stay in.
const HELD_MAX: usize = 64 << 20;

/// The reader Skia gives the png crate hands it the file this many bytes at a time.
const READ: usize = 32 * 1024;

/// What ends a decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The work given is done, and the same call goes on with more.
    Rest,
    /// The file ends.
    Cut,
    Broken(&'static str),
}

/// PNG §11.2.1's colour types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Grey,
    Rgb,
    Indexed,
    GreyAlpha,
    Rgba,
}

impl Kind {
    pub fn is_grey(self) -> bool {
        matches!(self, Kind::Grey | Kind::GreyAlpha)
    }

    fn channels(self) -> usize {
        match self {
            Kind::Grey | Kind::Indexed => 1,
            Kind::GreyAlpha => 2,
            Kind::Rgb => 3,
            Kind::Rgba => 4,
        }
    }
}

/// PNG §11.2.1 IHDR Image header.
#[derive(Clone, Copy, Debug)]
pub struct Ihdr {
    pub width: u32,
    pub height: u32,
    pub depth: u8,
    pub kind: Kind,
    pub interlaced: bool,
}

impl Ihdr {
    fn read(d: &[u8]) -> Result<Ihdr, Stop> {
        let (width, height) = (be32(d, 0), be32(d, 4));
        if width == 0 || height == 0 {
            return Err(Stop::Broken("a side of no pixels"));
        }
        let depth = d[8];
        let (kind, depths): (_, &[u8]) = match d[9] {
            0 => (Kind::Grey, &[1, 2, 4, 8, 16]),
            2 => (Kind::Rgb, &[8, 16]),
            3 => (Kind::Indexed, &[1, 2, 4, 8]),
            4 => (Kind::GreyAlpha, &[8, 16]),
            6 => (Kind::Rgba, &[8, 16]),
            _ => return Err(Stop::Broken("an unknown colour type")),
        };
        if !depths.contains(&depth) {
            return Err(Stop::Broken("a bit depth its colour type has not"));
        }
        if d[10] != 0 || d[11] != 0 || d[12] > 1 {
            return Err(Stop::Broken(
                "an unknown compression, filter or interlace method",
            ));
        }
        Ok(Ihdr {
            width,
            height,
            depth,
            kind,
            interlaced: d[12] == 1,
        })
    }

    /// The bytes of a row of `columns` pixels, without its filter type.
    pub fn row_len(&self, columns: u32) -> usize {
        (columns as usize * self.kind.channels() * self.depth as usize).div_ceil(8)
    }

    pub fn filter_distance(&self) -> usize {
        (self.kind.channels() * self.depth as usize).div_ceil(8)
    }

    /// The bytes that `frame`'s image data inflates to and are read. The png crate counts a filter type for each line of a pass
    /// without columns, which has no line (PNG §8.1): so what such a frame's datastream holds waits for its end.
    pub fn data_len(&self, frame: &Place) -> u64 {
        let pass =
            |(columns, lines): (u32, u32)| (self.row_len(columns) as u64 + 1) * u64::from(lines);
        if self.interlaced {
            adam7::sizes(frame.width, frame.height).map(pass).sum()
        } else {
            pass((frame.width, frame.height))
        }
    }
}

/// PNG §11.3.6.2 `fcTL` Frame Control Chunk.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub place: Place,
    pub duration_ms: u32,
    pub disposal: Disposal,
    pub over: bool,
}

/// The run of image data chunks a frame is in. A run is of one type, `IDAT` or `fdAT`, and any other chunk ends it.
struct Run {
    kind: [u8; 4],
    /// The chunk being read: from its type to its checksum, and where in it the reader is.
    chunk: Range<usize>,
    at: usize,
    /// PNG §11.3.6.3 `fdAT` Frame Data Chunk: its sequence number, which goes before its data, is still to be read.
    numbered: bool,
}

/// A checksum on its way over a chunk that starts at `from`.
struct Sum {
    from: usize,
    at: usize,
    crc: Crc32,
}

pub struct Chunks {
    bytes: Arc<[u8]>,
    /// The bytes that may still be read, checked or made before the reader rests.
    pub work: usize,
    sum: Option<Sum>,
    profile: Option<ProfileReader>,
    /// The next chunk, between runs.
    at: usize,
    ihdr: Option<Ihdr>,
    run: Option<Run>,
    /// Whether an `IDAT` was met, whether a run of them may start, and whether one of `fdAT`.
    idat: bool,
    idat_may_start: bool,
    fdat_may_start: bool,
    /// The last sequence number of an `fcTL` or `fdAT`.
    sequence: Option<u32>,
    pub palette: Option<Vec<u8>>,
    pub transparency: Option<Vec<u8>>,
    pub color: Color,
    iccp: bool,
    pub exif: Option<exif::Exif>,
    /// The number of frames an `acTL` states, and how often they are played, 0 for without end.
    pub animation: Option<u32>,
    pub plays: u32,
    pub frame: Option<Control>,
}

/// A fault that makes an ancillary chunk count as absent.
struct Faulty;

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

fn is_critical(kind: [u8; 4]) -> bool {
    kind[0] & 0x20 == 0
}

impl Chunks {
    pub fn new(bytes: Arc<[u8]>) -> Chunks {
        Chunks {
            bytes,
            work: 0,
            sum: None,
            profile: None,
            at: 0,
            ihdr: None,
            run: None,
            idat: false,
            idat_may_start: true,
            fdat_may_start: false,
            sequence: None,
            palette: None,
            transparency: None,
            color: Color::default(),
            iccp: false,
            exif: None,
            animation: None,
            plays: 1,
            frame: None,
        }
    }

    /// The header, once `find_image_data` found any.
    pub fn ihdr(&self) -> &Ihdr {
        self.ihdr.as_ref().expect("IHDR goes before any image data")
    }

    /// `n` bytes from `at`.
    fn there(&self, at: usize, n: usize) -> Result<&[u8], Stop> {
        let end = at.checked_add(n).ok_or(Stop::Cut)?;
        self.bytes.get(at..end).ok_or(Stop::Cut)
    }

    /// The length and type of the chunk at `at`.
    fn head(&self, at: usize) -> Result<(usize, [u8; 4]), Stop> {
        let b = self.there(at, 8)?;
        Ok((be32(b, 0) as usize, [b[4], b[5], b[6], b[7]]))
    }

    /// Rests where the work given is done.
    pub fn rest(&self) -> Result<(), Stop> {
        if self.work == 0 {
            Err(Stop::Rest)
        } else {
            Ok(())
        }
    }

    /// Whether the checksum after `chunk`, which goes from its type to the end of its data, is right.
    fn checked(&mut self, chunk: &Range<usize>) -> Result<bool, Stop> {
        let stated = be32(self.there(chunk.end, 4)?, 0);
        let mut sum = self
            .sum
            .take()
            .filter(|s| s.from == chunk.start)
            .unwrap_or(Sum {
                from: chunk.start,
                at: chunk.start,
                crc: Crc32::new(),
            });
        let end = chunk.end.min(sum.at.saturating_add(self.work.max(1)));
        sum.crc.update(&self.bytes[sum.at..end]);
        self.work = self.work.saturating_sub(end - sum.at);
        sum.at = end;
        if end < chunk.end {
            self.sum = Some(sum);
            return Err(Stop::Rest);
        }
        Ok(sum.crc.value() == stated)
    }

    /// Reads the chunks up to the next image data.
    pub fn find_image_data(&mut self) -> Result<(), Stop> {
        debug_assert!(self.run.is_none(), "image data is left to read");
        if self.at == 0 {
            if self.there(0, 8)? != SIGNATURE {
                return Err(Stop::Broken("no PNG signature"));
            }
            self.at = 8;
        }
        loop {
            self.rest()?;
            if let Some(profile) = &mut self.profile {
                self.color.icc = profile.read(&mut self.work)?;
                self.profile = None;
            }
            let (len, kind) = self.head(self.at)?;
            if self.ihdr.is_none() && kind != *b"IHDR" {
                return Err(Stop::Broken("a chunk before IHDR"));
            }
            if matches!(&kind, b"IDAT" | b"fdAT") {
                return self.start_run(self.at, len, kind);
            }
            let keep = keeps(kind, len)?;
            let data = self.at + 8;
            self.there(data, len)?;
            let whole = self.checked(&(self.at + 4..data + len))?;
            self.at = data + len + 4;
            if !whole {
                if is_critical(kind) {
                    return Err(Stop::Broken("a critical chunk with a wrong checksum"));
                }
            } else if keep {
                let bytes = self.bytes.clone();
                self.read(kind, &bytes[data..data + len])?;
            }
        }
    }

    /// Reads a kept chunk's data.
    fn read(&mut self, kind: [u8; 4], d: &[u8]) -> Result<(), Stop> {
        // An ancillary chunk's fault passes it over.
        let _ = match &kind {
            b"IHDR" => {
                if self.ihdr.is_some() {
                    return Err(Stop::Broken("a second IHDR"));
                }
                self.ihdr = Some(Ihdr::read(d)?);
                Ok(())
            }
            b"PLTE" => {
                if self.palette.is_some() {
                    return Err(Stop::Broken("a second PLTE"));
                }
                self.palette = Some(d.to_vec());
                Ok(())
            }
            b"IEND" => return Err(Stop::Broken("no image data")),
            b"fcTL" => return self.read_frame(d),
            b"cICP" => return self.read_cicp(d),
            b"bKGD" => {
                if !self.idat && self.palette.is_none() && self.ihdr().kind == Kind::Indexed {
                    return Err(Stop::Broken("a background of no palette"));
                }
                Ok(())
            }
            b"tRNS" => self.read_transparency(d),
            b"acTL" => self.read_animation(d),
            b"eXIf" => {
                self.exif.get_or_insert_with(|| exif::parse(d));
                Ok(())
            }
            // The rest are of the image's colour, which is read before its first image data.
            _ if self.idat => Err(Faulty),
            b"iCCP" => {
                if !std::mem::replace(&mut self.iccp, true) {
                    self.profile = ProfileReader::new(d);
                }
                Ok(())
            }
            b"sRGB" => {
                self.color.srgb |= d[0] <= 3;
                Ok(())
            }
            b"gAMA" => {
                let gamma = Some(be32(d, 0)).filter(|gamma| *gamma != 0);
                self.color.gamma = self.color.gamma.or(gamma);
                Ok(())
            }
            b"cHRM" => {
                let read = || std::array::from_fn(|i| be32(d, 4 * i));
                self.color.chromaticities.get_or_insert_with(read);
                Ok(())
            }
            _ => unreachable!("a chunk kept for no reader"),
        };
        Ok(())
    }

    /// PNG §11.3.2.6 cICP.
    fn read_cicp(&mut self, d: &[u8]) -> Result<(), Stop> {
        if self.color.cicp.is_some() || self.palette.is_some() || self.idat {
            return Ok(());
        }
        if d[2] != 0 || d[3] > 1 {
            return Err(Stop::Broken(
                "a cICP of a matrix or a range PNG does not take",
            ));
        }
        self.color.cicp = Some([d[0], d[1], d[2], d[3]]);
        Ok(())
    }

    /// PNG §11.3.1.1 tRNS Transparency.
    fn read_transparency(&mut self, d: &[u8]) -> Result<(), Faulty> {
        let fits = match self.ihdr().kind {
            Kind::Grey => d.len() >= 2,
            Kind::Rgb => d.len() >= 6,
            Kind::Indexed => self.palette.is_some() && !self.idat,
            Kind::GreyAlpha | Kind::Rgba => false,
        };
        if !fits || self.transparency.is_some() {
            return Err(Faulty);
        }
        self.transparency = Some(d.to_vec());
        Ok(())
    }

    /// PNG §11.3.6.1 `acTL` Animation Control Chunk.
    fn read_animation(&mut self, d: &[u8]) -> Result<(), Faulty> {
        const MAX: u32 = i32::MAX as u32;
        let (frames, plays) = (be32(d, 0), be32(d, 4));
        if self.idat || self.animation.is_some() || !(1..=MAX).contains(&frames) || plays > MAX {
            return Err(Faulty);
        }
        self.animation = Some(frames);
        self.plays = plays;
        Ok(())
    }

    /// The next number of the sequence the `fcTL` and `fdAT` chunks are in.
    fn follow(&mut self, number: u32) -> Result<(), Stop> {
        if number != self.sequence.map_or(0, |n| n.wrapping_add(1)) {
            return Err(Stop::Broken("an animation's chunk out of sequence"));
        }
        self.sequence = Some(number);
        Ok(())
    }

    /// PNG §11.3.6.2 `fcTL` Frame Control Chunk, for the image data that follows.
    fn read_frame(&mut self, d: &[u8]) -> Result<(), Stop> {
        self.follow(be32(d, 0))?;
        self.fdat_may_start = self.idat;
        let disposal = match d[24] {
            0 => Disposal::Keep,
            1 => Disposal::Clear,
            2 => Disposal::Restore,
            _ => return Err(Stop::Broken("an unknown disposal")),
        };
        if d[25] > 1 {
            return Err(Stop::Broken("an unknown blend"));
        }
        let part = |at: usize| u64::from(u16::from_be_bytes([d[at], d[at + 1]]));
        // A denominator of 0 is 100.
        let per_second = if part(22) == 0 { 100 } else { part(22) };
        let ihdr = self.ihdr();
        let f = Place {
            width: be32(d, 4),
            height: be32(d, 8),
            x: be32(d, 12),
            y: be32(d, 16),
        };
        let within = |at: u32, size: u32, of: u32| {
            size > 0 && of.checked_sub(at).is_some_and(|room| size <= room)
        };
        if !within(f.x, f.width, ihdr.width) || !within(f.y, f.height, ihdr.height) {
            return Err(Stop::Broken("a frame outside the image"));
        }
        if !self.idat && (f.width, f.height) != (ihdr.width, ihdr.height) {
            return Err(Stop::Broken(
                "a frame for the default image that is not all of it",
            ));
        }
        self.frame = Some(Control {
            place: f,
            duration_ms: (part(20) * 1000 / per_second) as u32,
            disposal,
            over: d[25] == 1,
        });
        Ok(())
    }

    /// The reader stands in the data of the image data chunk at `at`.
    fn start_run(&mut self, at: usize, len: usize, kind: [u8; 4]) -> Result<(), Stop> {
        let data = at + 8;
        // The chunk may go past the end of the file.
        let end = data.checked_add(len).ok_or(Stop::Cut)?;
        let mut run = Run {
            numbered: false,
            kind,
            chunk: at + 4..end,
            at: data,
        };
        if kind == *b"IDAT" {
            if !self.idat_may_start {
                return Err(Stop::Broken("image data in two parts"));
            }
            self.idat = true;
        } else {
            if !self.fdat_may_start {
                return Err(Stop::Broken("a frame's data without its fcTL"));
            }
            if len < 4 {
                return Err(Stop::Broken("an fdAT without its sequence number"));
            }
            run.numbered = true;
        }
        self.run = Some(run);
        Ok(())
    }

    /// Reads on in the image data, giving `sink` what it takes of the bytes there; None passes them over. A step ends where the
    /// reader's bytes do or the chunk's, so that a fault costs the rows it costs in Chrome. True once the run is over.
    pub fn step(&mut self, sink: Option<&mut Datastream>) -> Result<bool, Stop> {
        if self.run.is_none() {
            return Ok(true);
        }
        self.rest()?;
        let bytes = self.bytes.clone();
        let run = self.run.as_mut().expect("a run");
        if std::mem::take(&mut run.numbered) {
            let at = run.at;
            run.at += 4;
            let number = be32(self.there(at, 4)?, 0);
            self.follow(number)?;
            return Ok(false);
        }
        if run.at < run.chunk.end {
            let end = run
                .chunk
                .end
                .min(bytes.len())
                .min((run.at / READ + 1) * READ);
            let there = bytes.get(run.at..end).unwrap_or(&[]);
            if there.is_empty() {
                return Err(Stop::Cut);
            }
            run.at += match sink {
                Some(sink) => {
                    let (read, made) = sink.inflate(there)?;
                    // A call that did nothing is work too.
                    self.work = self.work.saturating_sub(1 + read + made);
                    read
                }
                // What is passed over is read for its checksum.
                None => there.len(),
            };
            return Ok(false);
        }
        let (chunk, kind) = (run.chunk.clone(), run.kind);
        if !self.checked(&chunk)? && is_critical(kind) {
            return Err(Stop::Broken("image data with a wrong checksum"));
        }
        let next = chunk.end + 4;
        let (len, next_kind) = self.head(next)?;
        if next_kind == kind {
            self.start_run(next, len, kind)?;
            return Ok(false);
        }
        if let Some(sink) = sink
            && !sink.finish()?
        {
            return Ok(false);
        }
        self.run = None;
        self.at = next;
        self.idat_may_start = false;
        self.fdat_may_start = false;
        Ok(true)
    }

    /// Reads the rest of the image data for its faults alone.
    pub fn pass_image_data(&mut self) -> Result<(), Stop> {
        while !self.step(None)? {}
        Ok(())
    }
}

/// Whether a chunk's data is read at all; an error where its length or its type is a fault that ends the decode.
fn keeps(kind: [u8; 4], len: usize) -> Result<bool, Stop> {
    let lengths = match &kind {
        b"IHDR" => 13..=13,
        b"PLTE" => 3..=768,
        b"IEND" => 0..=0,
        b"fcTL" => 26..=26,
        b"acTL" => 8..=8,
        b"cHRM" => 32..=32,
        b"bKGD" => 1..=6,
        b"cICP" | b"gAMA" => 4..=4,
        b"sRGB" => 1..=1,
        b"tRNS" => 1..=256,
        b"eXIf" | b"iCCP" => 0..=i32::MAX as usize,
        _ if is_critical(kind) => return Err(Stop::Broken("an unknown critical chunk")),
        _ => return Ok(false),
    };
    let keep = lengths.contains(&len);
    if !keep && (is_critical(kind) || kind == *b"fcTL") {
        return Err(Stop::Broken("a chunk of a wrong length"));
    }
    if keep && len > HELD_MAX {
        return Err(Stop::Broken("a chunk over what Chrome holds"));
    }
    Ok(keep)
}

/// PNG §11.3.2.3 iCCP Embedded ICC profile, inflated: whole and within HELD_MAX, or none.
struct ProfileReader {
    inflate: InflateState,
    from: Vec<u8>,
    read: usize,
    out: Vec<u8>,
}

impl ProfileReader {
    /// None where the chunk's keyword or its compression method is none.
    fn new(d: &[u8]) -> Option<ProfileReader> {
        let keyword = d.iter().take(80).position(|b| *b == 0).filter(|n| *n > 0)?;
        let (method, from) = d[keyword + 1..].split_first()?;
        (*method == 0).then(|| ProfileReader {
            inflate: InflateState::new(MAX_WBITS).expect("a zlib stream's window bits"),
            from: from.to_vec(),
            read: 0,
            out: Vec::new(),
        })
    }

    fn read(&mut self, work: &mut usize) -> Result<Option<Vec<u8>>, Stop> {
        loop {
            if *work == 0 {
                return Err(Stop::Rest);
            }
            let old = self.out.len();
            self.out.resize((old + READ).min(HELD_MAX), 0);
            let mut input = &self.from[self.read..];
            let mut room = &mut self.out[old..];
            let had = room.len();
            let answer = self.inflate.inflate(&mut input, &mut room);
            let made = had - room.len();
            let read = self.from.len() - self.read - input.len();
            self.read += read;
            self.out.truncate(old + made);
            *work = work.saturating_sub(read + made);
            match answer {
                Z_STREAM_END => return Ok(Some(std::mem::take(&mut self.out))),
                Z_OK if read + made > 0 && self.out.len() < HELD_MAX => (),
                _ => return Ok(None),
            }
        }
    }
}

//! The making of a frame, on whichever thread: its tiles are read, what is known then is left to the frames behind it, and its rows are made; and the making of what is
//! shown of one that has grain.

use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::task::{Poll, ready};

use super::blocks::Blocks;
use super::cdfs::Cdfs;
use super::grain::Synthesis;
use super::header::{Grain, Header, KEPT, Known};
use super::motion_field::{Field, Vectors};
use super::rebuild::{Desk, Reference, Rows};
use super::sequence::{Color, Sequence};
use super::tile::{Reading, Tile};
use crate::frame::BAND;
use crate::{Budget, Frame, Plane, Sample, Wrong};

/// What a frame leaves to those behind it once its blocks are read, before its samples are there.
struct State {
    cdfs: Arc<Cdfs>,
    /// None of a frame that is made from no other.
    vectors: Option<Vectors>,
    /// SavedSegmentIds, or none while all are 0.
    segments: Option<Arc<Vec<u8>>>,
}

/// None in it where the frame is broken.
type Slot = Arc<OnceLock<Option<State>>>;

/// A frame that others may be made from.
#[derive(Clone)]
pub struct Held {
    pub known: Arc<Known>,
    pub frame: Arc<Frame>,
    after: Slot,
}

impl Held {
    pub fn new(known: Arc<Known>, frame: Arc<Frame>) -> Held {
        Held {
            known,
            frame,
            after: Slot::default(),
        }
    }

    /// Waits for what it leaves.
    fn state(&self) -> Result<&State, Wrong> {
        self.after.wait().as_ref().ok_or(Wrong::Broken)
    }
}

/// Those that no picture is made at now, by the kind of their samples.
#[derive(Default)]
pub struct Desks {
    bytes: Mutex<Vec<Desk<u8>>>,
    words: Mutex<Vec<Desk<u16>>>,
}

/// One that a picture is made at.
pub enum OneDesk {
    Bytes(Box<Desk<u8>>),
    Words(Box<Desk<u16>>),
}

impl OneDesk {
    fn blocks(&mut self) -> &mut Blocks {
        match self {
            OneDesk::Bytes(of) => &mut of.blocks,
            OneDesk::Words(of) => &mut of.blocks,
        }
    }
}

fn locked<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Desks {
    /// How much of the budget one has.
    pub fn weight(of: &Color, size: [usize; 2]) -> usize {
        match of.depth {
            8 => Desk::<u8>::weight(size),
            _ => Desk::<u16>::weight(size),
        }
    }

    pub fn takes(&self, of: &Color, size: [usize; 2], budget: &Budget) -> Result<OneDesk, Wrong> {
        Ok(match of.depth {
            8 => {
                let desk = Desk::of(&mut locked(&self.bytes), size, budget)?;
                OneDesk::Bytes(Box::new(desk))
            }
            _ => {
                let desk = Desk::of(&mut locked(&self.words), size, budget)?;
                OneDesk::Words(Box::new(desk))
            }
        })
    }

    /// Keeps no more than one of each.
    pub fn lets_go(&self) {
        locked(&self.bytes).truncate(1);
        locked(&self.words).truncate(1);
    }

    fn has_back(&self, desk: OneDesk) {
        match desk {
            OneDesk::Bytes(of) => locked(&self.bytes).push(*of),
            OneDesk::Words(of) => locked(&self.words).push(*of),
        }
    }
}

/// Some of the making of a picture. It waits there for what others leave to it, all of which are of works that began before it.
pub struct Work(Kind);

enum Kind {
    Frame(Box<Making>),
    Grain(Box<Grained>),
}

impl Work {
    pub fn frame(of: Making) -> Work {
        Work(Kind::Frame(Box::new(of)))
    }

    /// What is shown of a frame, into another.
    pub fn grain(of: &Held, to: Arc<Frame>, grain: Grain, color: Color) -> Work {
        Work(Kind::Grain(Box::new(Grained {
            from: of.frame.clone(),
            to,
            size: [of.known.upscaled_width, of.known.height],
            grain,
            color,
            synthesis: None,
            band: 0,
        })))
    }

    pub fn run(mut self) -> Result<(), Wrong> {
        loop {
            let mut work = usize::MAX;
            if let Poll::Ready(made) = self.goes_on(&mut work) {
                return made;
            }
        }
    }

    /// Goes on by about `work` bytes read and made.
    pub fn goes_on(&mut self, work: &mut usize) -> Poll<Result<(), Wrong>> {
        match &mut self.0 {
            Kind::Frame(of) => of.goes_on(work),
            Kind::Grain(of) => of.goes_on(work),
        }
    }
}

pub struct Making {
    sequence: Arc<Sequence>,
    header: Header,
    bytes: Arc<[u8]>,
    /// Where in the bytes each of its tiles is.
    tiles: Vec<Range<usize>>,
    /// The frames that it is made from, by their names, and the one that it goes on from.
    kept: Box<[Option<Held>; KEPT]>,
    references: [Option<Reference>; KEPT],
    before: Option<Held>,
    after: Slot,
    frame: Arc<Frame>,
    at: At,
    begun: Option<Begun>,
    desk: Option<OneDesk>,
    desks: Arc<Desks>,
}

enum At {
    Begins,
    /// So many tiles are read, and some of the next.
    Tiles(usize, Option<Box<Tile>>),
    /// So many rows of superblocks are made.
    Rows(usize),
}

/// What the reading of its tiles begins with, and what the last one leaves.
struct Begun {
    cdfs: Arc<Cdfs>,
    field: Option<Field>,
    segments: Option<Arc<Vec<u8>>>,
    /// Those of the tile that the frames behind it go on from.
    left: Option<Arc<Cdfs>>,
}

/// The frames that one is made from, by their names, as they are kept and as its samples are taken from them; and the one that it goes on from.
type Before = (
    Box<[Option<Held>; KEPT]>,
    [Option<Reference>; KEPT],
    Option<Held>,
);

impl Making {
    /// `tiles`: the bytes, and where in them each tile is. `held`: what it will be.
    pub fn new(
        sequence: Arc<Sequence>,
        header: Header,
        (bytes, tiles): (Arc<[u8]>, Vec<Range<usize>>),
        (kept, references, before): Before,
        held: &Held,
        desk: OneDesk,
        desks: &Arc<Desks>,
    ) -> Making {
        Making {
            sequence,
            header,
            bytes,
            tiles,
            kept,
            references,
            before,
            after: held.after.clone(),
            frame: held.frame.clone(),
            at: At::Begins,
            begun: None,
            desk: Some(desk),
            desks: desks.clone(),
        }
    }

    fn goes_on(&mut self, work: &mut usize) -> Poll<Result<(), Wrong>> {
        while *work > 0 {
            match &self.at {
                At::Begins => {
                    if let Err(wrong) = self.begins() {
                        return Poll::Ready(Err(wrong));
                    }
                }
                At::Tiles(number, _) if *number == self.tiles.len() => {
                    self.leaves();
                    self.at = At::Rows(0);
                }
                At::Tiles(..) => {
                    if let Err(wrong) = ready!(self.reads(work)) {
                        return Poll::Ready(Err(wrong));
                    }
                }
                At::Rows(_) => return self.makes(work),
            }
        }
        Poll::Pending
    }

    /// What it takes from the frames before it.
    fn begins(&mut self) -> Result<(), Wrong> {
        let (mut cdfs, mut segments) = (None, None);
        if let Some(before) = &self.before {
            let state = before.state()?;
            let mut own = Cdfs::clone(&state.cdfs);
            own.forgets();
            cdfs = Some(Arc::new(own));
            let is_same = before.known.units() == self.header.units();
            let has_some = is_same && self.header.segmentation.is_enabled;
            segments = state.segments.clone().filter(|_| has_some);
        }
        let mut field = None;
        if self.header.motion_fields {
            let mut kept = [None; KEPT];
            for (to, held) in kept.iter_mut().zip(&*self.kept) {
                if let Some(held) = held
                    && let Some(vectors) = &held.state()?.vectors
                {
                    *to = Some((&*held.known, vectors));
                }
            }
            field = Some(Field::new(&self.header, &self.sequence, &kept));
        }
        let desk = self.desk.as_mut().expect("one that is at work has a desk");
        desk.blocks().begin(&self.sequence, &self.header);
        match desk {
            OneDesk::Bytes(of) => of.begins(&self.sequence, &self.header, &self.frame),
            OneDesk::Words(of) => of.begins(&self.sequence, &self.header, &self.frame),
        }
        self.begun = Some(Begun {
            cdfs: cdfs.unwrap_or_else(|| Cdfs::new(self.header.quantizer.base).into()),
            field,
            segments,
            left: None,
        });
        self.at = At::Tiles(0, None);
        Ok(())
    }

    /// Goes on in a tile, and is done with that at its end.
    fn reads(&mut self, work: &mut usize) -> Poll<Result<(), Wrong>> {
        let At::Tiles(number, tile) = &mut self.at else {
            unreachable!("not in a tile");
        };
        let begun = self.begun.as_mut().expect("it has begun");
        let header = &self.header;
        let across = header.tiles.columns.len() - 1;
        let tile = tile.get_or_insert_with(|| {
            let at = [*number % across, *number / across];
            let part = self.tiles[*number].clone();
            Box::new(Tile::new(self.bytes.clone(), part, header, at, &begun.cdfs))
        });
        let desk = self.desk.as_mut().expect("one that is at work has a desk");
        let is_scaled = |of: &Option<Reference>| of.as_ref().is_some_and(Reference::is_scaled);
        let mut reading = Reading {
            sequence: &self.sequence,
            header,
            blocks: desk.blocks(),
            tile,
            field: begun.field.as_ref(),
            segments: begun.segments.as_ref().map(|of| &of[..]),
            scaled: self.references.each_ref().map(is_scaled),
        };
        let side = if self.sequence.is_large { 128 } else { 64 };
        while *work > 0 {
            // As much as its samples are.
            *work = work.saturating_sub(side * side * 2);
            let Some(is_last) = reading.superblock() else {
                return Poll::Ready(Err(Wrong::Broken));
            };
            if is_last {
                if header.leaves_cdfs && *number == header.tiles.last {
                    begun.left = Some(reading.tile.cdfs.clone().into());
                }
                self.at = At::Tiles(*number + 1, None);
                return Poll::Ready(Ok(()));
            }
        }
        Poll::Pending
    }

    /// Leaves what is known now to the frames behind it.
    fn leaves(&mut self) {
        let begun = self.begun.take().expect("it has begun");
        let desk = self.desk.as_mut().expect("one that is at work has a desk");
        let (blocks, header) = (desk.blocks(), &self.header);
        let segmentation = &header.segmentation;
        let segments = match (segmentation.is_enabled, segmentation.has_map) {
            (false, _) => None,
            (true, false) => begun.segments,
            (true, true) => Some(Arc::new(blocks.segments())),
        };
        let vectors = || Vectors::of(blocks, header, &self.sequence);
        let state = State {
            cdfs: begun.left.unwrap_or(begun.cdfs),
            vectors: (!header.known.is_intra).then(vectors),
            segments,
        };
        _ = self.after.set(Some(state));
    }

    /// Goes on with its samples.
    fn makes(&mut self, work: &mut usize) -> Poll<Result<(), Wrong>> {
        let mut desk = self.desk.take().expect("one that is at work has a desk");
        let made = match &mut desk {
            OneDesk::Bytes(of) => self.rows(of, work),
            OneDesk::Words(of) => self.rows(of, work),
        };
        match made.is_pending() {
            true => self.desk = Some(desk),
            false => self.desks.has_back(desk),
        }
        made
    }

    fn rows<S: Sample>(&mut self, desk: &mut Desk<S>, work: &mut usize) -> Poll<Result<(), Wrong>> {
        let At::Rows(row) = &mut self.at else {
            unreachable!("not in the rows");
        };
        let mut rows = Rows {
            sequence: &self.sequence,
            header: &self.header,
            references: &self.references,
            frame: &self.frame,
            desk,
        };
        let count = rows.count();
        while *row < count {
            if *work == 0 {
                return Poll::Pending;
            }
            // Its samples, with what goes over them more than once.
            *work = work.saturating_sub(self.header.upscaled_width * 64 * 8);
            if let Err(wrong) = rows.row(*row) {
                return Poll::Ready(Err(wrong));
            }
            *row += 1;
        }
        Poll::Ready(Ok(()))
    }
}

impl Drop for Making {
    fn drop(&mut self) {
        // Of one that is whole nothing is left to say.
        _ = self.after.set(None);
        self.frame.breaks();
    }
}

struct Grained {
    from: Arc<Frame>,
    to: Arc<Frame>,
    /// UpscaledWidth and FrameHeight.
    size: [usize; 2],
    grain: Grain,
    color: Color,
    synthesis: Option<Synthesis>,
    /// How many bands are given.
    band: usize,
}

impl Grained {
    fn goes_on(&mut self, work: &mut usize) -> Poll<Result<(), Wrong>> {
        let color = self.color;
        let synthesis = match &mut self.synthesis {
            Some(of) => of,
            of => of.insert(Synthesis::new(&self.grain, color)),
        };
        while self.band < self.to.bands() {
            if *work == 0 {
                return Poll::Pending;
            }
            *work = work.saturating_sub(self.from.width * BAND * 4);
            let last = ((self.band + 1) * BAND).min(self.from.height) - 1;
            if !self.from.has(last) {
                return Poll::Ready(Err(Wrong::Broken));
            }
            match color.depth {
                8 => gives::<u8>(synthesis, &self.from, &self.to, self.size, self.band),
                _ => gives::<u16>(synthesis, &self.from, &self.to, self.size, self.band),
            }
            self.band += 1;
        }
        Poll::Ready(Ok(()))
    }
}

/// Gives a band of a frame with its grain, which goes by 32 rows.
fn gives<S: Sample>(of: &mut Synthesis, from: &Frame, to: &Frame, size: [usize; 2], band: usize) {
    let mut planes: [Plane<S>; 3] = [0, 1, 2].map(|plane| Plane {
        samples: from.band(plane, band).to_vec(),
        stride: from.stride(plane),
    });
    for i in 0..BAND / 32 {
        let number = band * BAND / 32 + i;
        if number * 32 < size[1] {
            of.stripe(&mut planes, size, number, i * 32);
        }
    }
    to.gives_rows(band, planes.each_ref().map(|of| &of.samples[..]));
}

impl Drop for Grained {
    fn drop(&mut self) {
        self.to.breaks();
    }
}

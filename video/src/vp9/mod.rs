//! VP9 Bitstream & Decoding Process Specification, version 0.7: pictures of profile 0, which have 4:2:0 samples of 8 bits.
//!
//! Residual. Not covered: the profiles 1 to 3, of other samples than 4:2:0 and of 10 and 12 bits. The next diff builds: planes of 16 bits for each sample, with
//! colours beyond those of a common screen. Absence shows as: `Wrong::Unknown`.

mod bits;
mod blocks;
mod filter;
mod header;
mod inter;
mod intra;
mod probabilities;
mod rebuild;
mod scans;
mod tables;
mod transform;

use crate::{Budget, Frame, Wrong};
use bits::Reader;
use blocks::{Before, Blocks};
use filter::Filter;
use header::{First, Header, Kept, QUANTIZER};
use probabilities::{Adapts, Probabilities};
use rebuild::{Desk, Making, Reference};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use tables::{AC, DC};

/// What a frame leaves to the next when its blocks are read, before its samples are there.
#[derive(Clone)]
struct State {
    /// By `frame_context_idx`.
    contexts: [Probabilities; 4],
    /// `PrevMvs` and `PrevRefFrames`.
    blocks: Arc<Blocks>,
    /// `PrevSegmentIds`, or none while all are 0.
    segments: Option<Arc<Vec<u8>>>,
}

/// None in it where the frame is broken.
type Slot = Arc<OnceLock<Option<State>>>;

/// What is known of the frames before as the next begins.
#[derive(Clone, Default)]
struct Now {
    kept: Kept,
    held: [Option<Arc<Frame>>; 8],
    last: Option<Last>,
    /// What a sample shows that says nothing of it.
    shown: Option<Arc<Frame>>,
}

#[derive(Clone)]
struct Last {
    size: [usize; 2],
    is_key: bool,
    is_shown: bool,
    after: Slot,
}

pub struct Decoder {
    now: Now,
    budget: Budget,
    /// Those that no picture is made at now.
    desks: Desks,
}

type Desks = Arc<Mutex<Vec<Desk>>>;

/// The making of a picture, on whichever thread. It waits there for what others leave to it, all of which are of works that began before it.
pub struct Work {
    header: Header,
    kept: Kept,
    /// Behind the uncompressed header.
    bytes: Vec<u8>,
    references: [Option<Reference>; 3],
    /// The frame before it, where it takes something from that.
    before: Option<Last>,
    after: Slot,
    frame: Arc<Frame>,
    desk: Option<Desk>,
    desks: Desks,
}

impl Work {
    pub fn run(mut self) -> Result<(), Wrong> {
        let mut desk = self.desk.take().expect("it is not taken before");
        let made = self.makes(&mut desk);
        let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
        desks.push(desk);
        made
    }

    /// §8.6.1 get_dc_quant and get_ac_quant of each segment.
    fn quantizers(&self) -> blocks::Quantizers {
        let Header {
            quantizer, deltas, ..
        } = self.header;
        std::array::from_fn(|segment| {
            let own = self.kept.features[segment][QUANTIZER];
            let own = match own.filter(|_| self.header.segments.is_some()) {
                Some(own) if self.kept.is_absolute => own,
                Some(own) => quantizer + own,
                None => quantizer,
            };
            let own = own.clamp(0, 255);
            let one =
                |of: &[i16; 256], more: i32| i32::from(of[(own + more).clamp(0, 255) as usize]);
            let [dc, uv_dc, uv_ac] = deltas;
            [
                [one(&DC, dc), one(&AC, 0)],
                [one(&DC, uv_dc), one(&AC, uv_ac)],
            ]
        })
    }

    fn makes(&self, desk: &mut Desk) -> Result<(), Wrong> {
        let header = &self.header;
        // §7.2.6 Compute image size semantics.
        let same = self.before.as_ref().filter(|of| of.size == header.size);
        let before = match &self.before {
            Some(of) => Some(of.after.wait().as_ref().ok_or(Wrong::Broken)?),
            None => None,
        };
        let is_free = header.is_intra || header.is_resilient;
        let mut contexts = match before {
            Some(of) => of.contexts.clone(),
            None => Default::default(),
        };
        match header.resets {
            3 if header.is_intra => contexts = Default::default(),
            2 if header.is_intra => contexts[header.context] = Probabilities::default(),
            _ => {}
        }
        let context = if is_free { 0 } else { header.context };
        let begin = &contexts[context];
        let (first, tiles) =
            (self.bytes.split_at_checked(header.compressed)).ok_or(Wrong::Broken)?;
        let mut own = begin.clone();
        let modes = own.reads(&mut Reader::new(first)?, header)?;
        let [columns, rows] = header.eights();
        let segments = before.and_then(|of| of.segments.clone());
        let segments = segments.filter(|_| same.is_some() && !is_free);
        let none = match (&segments, &header.segments) {
            (None, Some(_)) => vec![0; columns * rows],
            _ => Vec::new(),
        };
        let has_motion = !is_free && same.is_some_and(|of| of.is_shown);
        let of = blocks::Frame {
            header,
            modes: &modes,
            features: &self.kept.features,
            probabilities: &own,
            quantizers: &self.quantizers(),
            before: Before {
                blocks: before.filter(|_| has_motion).map(|of| &*of.blocks),
                segments: segments.as_deref().unwrap_or(&none),
            },
        };
        let (blocks, residuals, counts) = blocks::read(&of, tiles)?;
        let blocks = Arc::new(blocks);
        // §6.1.2 Refresh probs syntax.
        if !header.is_resilient && !header.is_parallel {
            let adapts = Adapts {
                counts: &counts,
                header,
                is_behind_key: self.before.as_ref().is_some_and(|of| of.is_key),
                is_selected: modes.is_selected,
            };
            own = adapts.from(begin, own);
        }
        if header.keeps {
            contexts[context] = own;
        }
        let map = header.segments.as_ref().and_then(|of| of.map);
        let state = State {
            contexts,
            segments: match map {
                Some(_) => Some(Arc::new(blocks.segments([columns, rows]))),
                None => segments,
            },
            blocks: blocks.clone(),
        };
        _ = self.after.set(Some(state));
        let making = Making {
            header,
            blocks: &blocks,
            residuals: &residuals,
            references: &self.references,
            filter: Filter::new(header, &self.kept),
            frame: &self.frame,
            desk,
        };
        making.makes()
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        // Of one that is whole nothing is left to say.
        _ = self.after.set(None);
        self.frame.breaks();
    }
}

/// Annex B: the frames of a sample.
fn frames(sample: &[u8]) -> Vec<&[u8]> {
    let of = || {
        let last = *sample.last()?;
        if last >> 5 != 6 {
            return None;
        }
        let (wide, count) = (usize::from(last >> 3 & 3) + 1, usize::from(last & 7) + 1);
        let (mut rest, index) =
            sample.split_at_checked(sample.len().checked_sub(2 + wide * count)?)?;
        if index[0] != last {
            return None;
        }
        let mut all = Vec::new();
        for size in index[1..=wide * count].chunks(wide) {
            let size = size
                .iter()
                .rev()
                .fold(0, |all, of| all << 8 | usize::from(*of));
            let (own, more) = rest.split_at_checked(size)?;
            if !own.is_empty() {
                all.push(own);
            }
            rest = more;
        }
        Some(all)
    };
    of().unwrap_or_else(|| vec![sample])
}

/// That of the superblocks that a picture of this size lies in.
fn whole(size: [usize; 2]) -> [usize; 2] {
    size.map(|of| of.next_multiple_of(64))
}

impl Decoder {
    /// `budget`: what its frames may have.
    pub fn new(budget: Budget) -> Decoder {
        Decoder {
            now: Now::default(),
            budget,
            desks: Desks::default(),
        }
    }

    /// The picture that a sample of the file is.
    pub fn decode(&mut self, sample: &[u8]) -> Result<Arc<Frame>, Wrong> {
        let (frame, works) = self.begins(sample)?;
        works.into_iter().try_for_each(Work::run)?;
        Ok(frame)
    }

    /// For how many more pictures of the last one's size there is room.
    pub fn fits(&self) -> usize {
        let size = self.now.last.as_ref().map(|of| whole(of.size));
        let each = size.map(|size| Frame::weight(size) + Desk::weight(size));
        each.map_or(usize::MAX, |each| self.budget.left() / each)
    }

    /// The picture that is shown from a sample on, which is the last one where the sample shows none, and the works that make its frames, which run in this order: what
    /// the next sample needs of them is known already. All is as before where there is no room for them (`Wrong::Full`).
    pub fn begins(&mut self, sample: &[u8]) -> Result<(Arc<Frame>, Vec<Work>), Wrong> {
        let mut now = self.now.clone();
        let mut works = Vec::new();
        for bytes in frames(sample) {
            let sizes = now
                .held
                .each_ref()
                .map(|of| of.as_deref().map(rebuild::shown));
            match Header::read(bytes, &mut now.kept, &sizes)? {
                First::Shown(of) => {
                    now.shown = Some(now.held[of].clone().ok_or(Wrong::Broken)?);
                }
                First::Frame(header, rest) => {
                    let is_shown = header.is_shown;
                    let work = self.work(&mut now, *header, rest)?;
                    if is_shown {
                        now.shown = Some(work.frame.clone());
                    }
                    works.push(work);
                }
            }
        }
        let shown = now.shown.clone().ok_or(Wrong::Broken)?;
        self.now = now;
        Ok((shown, works))
    }

    fn work(&self, now: &mut Now, header: Header, bytes: &[u8]) -> Result<Work, Wrong> {
        let size = whole(header.size);
        let (taken, desk) = {
            let mut desks = self.desks.lock().unwrap_or_else(PoisonError::into_inner);
            let mut taken = self.budget.takes(Frame::weight(size));
            if taken.is_none() {
                // More pictures were made at once before than there is room for now.
                desks.truncate(1);
                taken = self.budget.takes(Frame::weight(size));
            }
            let taken = taken.ok_or(Wrong::Full)?;
            (taken, Desk::of(&mut desks, size, &self.budget)?)
        };
        let mut frame = Frame::new(size, Some(taken));
        frame.crop = [0, size[0] - header.size[0], 0, size[1] - header.size[1]].map(|of| of as u32);
        let first = header.references.map(|of| now.held[of].as_ref());
        // An inter frame has the colours of those that it is made from.
        let color = header.color.or(first[0].map(|of| of.color));
        frame.color = color.ok_or(Wrong::Broken)?;
        let references = match header.is_intra {
            true => [None, None, None],
            false => first.map(|of| Some(Reference::new(of?.clone(), header.size))),
        };
        let frame = Arc::new(frame);
        for (i, held) in now.held.iter_mut().enumerate() {
            if header.refreshes >> i & 1 != 0 {
                *held = Some(frame.clone());
            }
        }
        let after = Slot::default();
        let last = Last {
            size: header.size,
            is_key: header.is_key,
            is_shown: header.is_shown,
            after: after.clone(),
        };
        let before = now.last.replace(last);
        Ok(Work {
            // What it takes from none is nothing that it could wait for.
            before: before.filter(|_| !header.is_key && !header.is_resilient),
            header,
            kept: now.kept.clone(),
            bytes: bytes.to_vec(),
            references,
            after,
            frame,
            desk: Some(desk),
            desks: self.desks.clone(),
        })
    }

    /// The next sample is one that needs no other, from another place of the film.
    pub fn resets(&mut self) {
        self.now = Now::default();
    }
}

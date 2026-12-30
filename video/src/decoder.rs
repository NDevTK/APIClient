//! A decoder of whichever coding a film has.

use crate::{Budget, Frame, Wrong, av1, h264, vp9};
use std::sync::Arc;

pub enum Decoder {
    H264(Box<h264::Decoder>),
    Vp9(Box<vp9::Decoder>),
    Av1(Box<av1::Decoder>),
}

/// Some of the making of a picture, on whichever thread. It waits there for what it takes from others, all of which are of works that began before it.
pub enum Work {
    H264(Box<h264::Work>),
    Vp9(Box<vp9::Work>),
    Av1(Box<av1::Work>),
}

impl Work {
    pub fn run(self) -> Result<(), Wrong> {
        match self {
            Work::H264(of) => of.run(),
            Work::Vp9(of) => of.run(),
            Work::Av1(of) => of.run(),
        }
    }
}

impl Decoder {
    /// Begins the picture that is shown from a sample of the file on. It is made as the works run that come with it: what the next sample needs of this one is known already.
    /// All is as before where there is no room for it (`Wrong::Full`).
    pub fn begins(&mut self, sample: &[u8]) -> Result<(Arc<Frame>, Vec<Work>), Wrong> {
        Ok(match self {
            Decoder::H264(of) => {
                let (frame, work) = of.begins(sample)?;
                (frame, vec![Work::H264(Box::new(work))])
            }
            Decoder::Vp9(of) => {
                let (frame, works) = of.begins(sample)?;
                let works = works.into_iter().map(|of| Work::Vp9(Box::new(of)));
                (frame, works.collect())
            }
            Decoder::Av1(of) => {
                let (frame, works) = of.begins(sample)?;
                let works = works.into_iter().map(|of| Work::Av1(Box::new(of)));
                (frame, works.collect())
            }
        })
    }

    /// For how many more pictures of the last one's size there is room.
    pub fn fits(&self) -> usize {
        match self {
            Decoder::H264(of) => of.fits(),
            Decoder::Vp9(of) => of.fits(),
            Decoder::Av1(of) => of.fits(),
        }
    }

    /// Whether nothing misses a sample that is left out. One of VP9 leaves at least the counts of what it had to the next.
    pub fn is_last(&self, sample: &[u8]) -> bool {
        match self {
            Decoder::H264(of) => of.is_last(sample),
            Decoder::Vp9(_) => false,
            Decoder::Av1(of) => of.is_last(sample),
        }
    }

    /// The next sample is one that needs no other, from another place of the film.
    pub fn resets(&mut self) {
        match self {
            Decoder::H264(of) => of.resets(),
            Decoder::Vp9(of) => of.resets(),
            Decoder::Av1(of) => of.resets(),
        }
    }

    /// `record`: of H.264 its AVCDecoderConfigurationRecord. `budget`: what its frames may have.
    pub fn h264(record: &[u8], budget: Budget) -> Result<Decoder, Wrong> {
        Ok(Decoder::H264(Box::new(h264::Decoder::new(record, budget)?)))
    }

    pub fn vp9(budget: Budget) -> Decoder {
        Decoder::Vp9(Box::new(vp9::Decoder::new(budget)))
    }

    pub fn av1(budget: Budget) -> Decoder {
        Decoder::Av1(Box::new(av1::Decoder::new(budget)))
    }
}

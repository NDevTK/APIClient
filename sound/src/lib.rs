//! Decoders of sound: what each frame of a sound is as samples, from the bytes that its container gives for it. All state is the decoder's, and no byte
//! of a stranger's ends it with more than a [`Wrong`].
#![allow(
    clippy::excessive_precision,
    reason = "the numbers of the standards stand here with their digits"
)]

pub mod aac;
mod bits;
mod codes;
mod mdct;
pub mod mp3;
pub mod pcm;
pub mod resampler;

/// Why bytes are no sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wrong {
    /// They break the rules of their format.
    Broken,
    /// They are of a part of it that nobody here reads: which.
    Unknown(&'static str),
}

/// A sample of the left channel and of the right one.
pub type Pair = [f32; 2];

/// Some sound: of each channel as many samples, one where the loudest that a format has is.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sound {
    /// Samples a second.
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
}

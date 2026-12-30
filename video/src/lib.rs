//! Decoders of moving pictures: what each frame of a film is as samples, from the bytes that its container gives for it. All state is the decoder's,
//! and no byte of a stranger's ends it with more than a [`Wrong`].

pub mod av1;
mod budget;
mod decoder;
mod frame;
pub mod h264;
mod lanes;
mod sample;
pub mod vp9;

pub use budget::{Budget, Taken};
pub use decoder::{Decoder, Work};
pub use frame::Frame;
pub use sample::Sample;

/// Why bytes are no picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wrong {
    /// They break the rules of their format.
    Broken,
    /// They end before their picture does.
    Cut,
    /// They are of a part of it that nobody here reads: which.
    Unknown(&'static str),
    /// Their picture is larger than what the `Budget` has yet.
    Full,
}

/// How samples stand for colours: the numbers of ITU-T H.273 for the primaries, the transfer and the matrix, and whether they use all of their range.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color {
    pub is_full: bool,
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
}

/// One plane of a picture, row by row.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plane<S = u8> {
    pub samples: Vec<S>,
    pub stride: usize,
}

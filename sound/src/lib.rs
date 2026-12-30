//! Decoders of sound: what each frame of a sound is as samples, from the bytes that its container gives for it. All state is the decoder's, and no byte
//! of a stranger's ends it with more than a [`Wrong`].
#![allow(
    clippy::excessive_precision,
    reason = "the numbers of the standards stand here with their digits"
)]

pub mod aac;
mod bits;
mod codes;
pub mod flac;
mod low;
mod mdct;
pub mod mp3;
pub mod opus;
pub mod pcm;
pub mod resampler;
pub mod vorbis;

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

/// The channels of a sound that has them as Vorbis does (Vorbis I §4.3.9 output channel order), eight at most, in the order that all others here have them in: left,
/// right, the middle, the low one where there are six or more, and those at the sides and behind. Four of them have none in the middle.
fn placed(mut channels: Vec<Vec<f32>>) -> Vec<Vec<f32>> {
    let order: &[usize] = match channels.len() {
        0..=2 => return channels,
        3 => &[0, 2, 1],
        4 => {
            channels.push(vec![0.0; channels[0].len()]);
            &[0, 1, 4, 2, 3]
        }
        5 => &[0, 2, 1, 3, 4],
        6 => &[0, 2, 1, 5, 3, 4],
        7 => &[0, 2, 1, 6, 3, 4, 5],
        _ => &[0, 2, 1, 7, 3, 4, 5, 6],
    };
    let own = order.iter().map(|at| std::mem::take(&mut channels[*at]));
    own.collect()
}

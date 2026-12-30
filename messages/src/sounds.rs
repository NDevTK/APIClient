//! Sound that a sandboxed process makes for a page: behind its tiles in the memory that it shares with the zone, by the moments of the page's clock. So a process writes what
//! is heard next before that moment, and again what is another after all, and the zone reads at each moment what stands there. Nobody waits for the other.

use crate::picture;

/// Samples a second, of two channels each, as floats of which 1 is the loudest.
pub const RATE: u32 = 48_000;
/// How many the memory has room for: that of the moment n, counted from the page's beginning, stands at n modulo these.
pub const FRAMES: usize = 32_768;

/// Where the sound begins in the memory: with two words, from which moment on there is some and up to which, both modulo 2^32.
pub const AT: usize = picture::MEMORY;
pub const HEAD: usize = 8;
const FRAME: usize = 8;

/// The memory of a process that makes both pictures and sound.
pub const MEMORY: usize = AT + HEAD + FRAMES * FRAME;

/// Where the sound of a moment stands.
pub fn place(moment: u32) -> usize {
    AT + HEAD + moment as usize % FRAMES * FRAME
}

/// The moment of so many milliseconds of the page.
pub fn moment(millis: f64) -> u64 {
    (millis.max(0.0) * f64::from(RATE) / 1000.0) as u64
}

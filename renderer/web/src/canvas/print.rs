//! What tells what was drawn from all else that was: a hash of the acts and of all that they go by, which is a function of the path. So
//! the pixels that one world made of them serve every other whose acts are the same.

use renderer_heap::Value;

/// A hash that is a whole number which a double holds.
#[derive(Clone, Copy, Default)]
pub struct Print(u64);

const BITS: u32 = 53;

impl Print {
    /// Goes on from another.
    pub fn from(v: Value) -> Print {
        Print(print_of(v))
    }

    pub fn word(&mut self, word: u64) {
        let wide = u128::from(self.0 ^ word ^ 0xA076_1D64_78BD_642F) * 0xE703_7ED1_A0B4_28DB;
        self.0 = ((wide >> 64) as u64 ^ wide as u64).rotate_left(23);
    }

    pub fn text(&mut self, units: &[u16]) {
        self.word(units.len() as u64);
        for part in units.chunks(4) {
            let word = part.iter();
            self.word(word.fold(0, |word, unit| word << 16 | u64::from(*unit)));
        }
    }

    pub fn value(self) -> Value {
        Value::number((self.0 >> (u64::BITS - BITS)) as f64)
    }
}

/// The print that a value is.
pub fn print_of(v: Value) -> u64 {
    number(v) as u64
}

pub fn number(v: Value) -> f64 {
    v.as_number().expect("a number of the canvas's own")
}

//! The bits of a pixel that are one of its colours, as a mask states them.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// The lowest of the bits that count, of which there are eight at most, and how many they are.
    shift: u32,
    bits: u32,
}

const fn field(shift: u32, bits: u32) -> Field {
    Field { shift, bits }
}

/// Red, green, blue and no alpha, without masks: of 16 bits, and of 24 or 32.
pub const HIGH_COLOR: [Field; 4] = [field(10, 5), field(5, 5), field(0, 5), field(0, 0)];
pub const TRUE_COLOR: [Field; 4] = [field(16, 8), field(8, 8), field(0, 8), field(0, 0)];
pub const LAST_BYTE: Field = field(24, 8);

impl Field {
    /// None for bits that are apart.
    pub fn of(mask: u32) -> Option<Field> {
        if mask == 0 {
            return Some(Field::default());
        }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).trailing_ones();
        let over = bits.saturating_sub(8);
        (bits == mask.count_ones()).then_some(field(shift + over, bits - over))
    }

    pub fn is_none(self) -> bool {
        self.bits == 0
    }

    /// The colour, whose most is 255.
    pub fn value(self, pixel: u32) -> u8 {
        if self.bits == 0 {
            return 0;
        }
        let most = (1 << self.bits) - 1;
        let value = pixel >> self.shift & most;
        ((2 * value * 255 + most) / (2 * most)) as u8
    }
}

/// A pixel's bytes as its number.
pub fn pixel(bytes: &[u8]) -> u32 {
    let mut of = [0; 4];
    of[..bytes.len()].copy_from_slice(bytes);
    u32::from_le_bytes(of)
}

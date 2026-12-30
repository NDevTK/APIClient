//! The sizes of blocks and of transforms (AV1 §6.10.4 "Decode partition semantics", §6.10.15 "TX size semantics"), whose
//! conversion tables of §9.3 are what is computed here.

/// The base 2 logarithms of the sides of a block or a transform, in units of four samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub w: u8,
    pub h: u8,
}

pub const TX_4X4: Size = Size::new(0, 0);

impl Size {
    pub const fn new(w: u8, h: u8) -> Size {
        Size { w, h }
    }

    /// Its sides in units of four samples.
    pub const fn units(self) -> [usize; 2] {
        [1 << self.w, 1 << self.h]
    }

    /// Its sides in samples.
    pub const fn samples(self) -> [usize; 2] {
        [4 << self.w, 4 << self.h]
    }

    /// The longer and the shorter side.
    pub fn long(self) -> u8 {
        self.w.max(self.h)
    }

    pub fn short(self) -> u8 {
        self.w.min(self.h)
    }

    /// Whether its number is not below that of 8 by 8 samples, as those four times as long as wide are.
    pub fn is_8x8_or_more(self) -> bool {
        self.w + self.h > 1
    }

    pub fn is_4x4(self) -> bool {
        self.long() == 0
    }

    /// The number the specification has for a block of this size.
    pub fn block_number(self) -> usize {
        let (short, is_tall, is_wide) = (self.short(), self.w < self.h, self.w > self.h);
        usize::from(match self.long() - short {
            0 => 3 * short,
            1 => 3 * short + 1 + u8::from(is_wide),
            _ => {
                debug_assert!(is_tall || is_wide);
                16 + 2 * short + u8::from(is_wide)
            }
        })
    }

    /// Max_Tx_Size_Rect: the largest transform in a block.
    pub fn largest_transform(self) -> Size {
        Size::new(self.w.min(4), self.h.min(4))
    }

    /// Split_Tx_Size.
    pub fn split(self) -> Size {
        let to = self.short().max(self.long().saturating_sub(1));
        match self.w == self.h {
            true => Size::new(self.w.saturating_sub(1), self.h.saturating_sub(1)),
            false => Size::new(self.w.min(to), self.h.min(to)),
        }
    }

    /// Subsampled_Size: a block's size in a plane whose sides are halved where `by` says so. None is a block that must not be.
    pub fn subsampled(self, by: [u8; 2]) -> Option<Size> {
        let is_valid = by != [1, 0] || self.w >= self.h;
        is_valid.then_some(Size::new(
            self.w.saturating_sub(by[0]),
            self.h.saturating_sub(by[1]),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Size;

    #[test]
    fn a_block_has_the_number_of_the_specification() {
        let sides = [
            "4x4", "4x8", "8x4", "8x8", "8x16", "16x8", "16x16", "16x32", "32x16", "32x32",
            "32x64", "64x32", "64x64", "64x128", "128x64", "128x128", "4x16", "16x4", "8x32",
            "32x8", "16x64", "64x16",
        ];
        for (number, sides) in sides.iter().enumerate() {
            let (w, h) = sides.split_once('x').expect("two sides");
            let log = |side: &str| side.parse::<u32>().expect("a side").ilog2() as u8 - 2;
            assert_eq!(Size::new(log(w), log(h)).block_number(), number);
        }
    }

    #[test]
    fn a_transform_is_split_along_its_longer_side() {
        for (of, to) in [
            ((4, 4), (3, 3)),
            ((2, 4), (2, 3)),
            ((1, 0), (0, 0)),
            ((3, 1), (2, 1)),
            ((0, 0), (0, 0)),
        ] {
            assert_eq!(Size::new(of.0, of.1).split(), Size::new(to.0, to.1));
        }
    }
}

//! RFC 6716 §4.1 Range Decoder, and the raw bits that a frame has at its end.

pub struct Range<'a> {
    bytes: &'a [u8],
    /// How many bytes from the front it has taken, and how many bits from the end.
    at: usize,
    raw: usize,
    /// §4.1.6: how many bits it has read, with those that it holds.
    total: usize,
    range: u32,
    value: u32,
    /// The last byte, of which one bit is left.
    last: u8,
}

/// §1.1.10 ilog: how many bits a number needs.
pub fn ilog(of: u32) -> u32 {
    32 - of.leading_zeros()
}

impl<'a> Range<'a> {
    /// §4.1.1 Range Decoder Initialization
    pub fn new(bytes: &'a [u8]) -> Range<'a> {
        let mut own = Range {
            bytes,
            at: 0,
            raw: 0,
            total: 9,
            range: 128,
            value: 0,
            last: 0,
        };
        own.last = own.byte();
        own.value = 127 - u32::from(own.last >> 1);
        own.fills();
        own
    }

    /// How many bits all of it has.
    pub fn size(&self) -> usize {
        8 * self.bytes.len()
    }

    /// Its last bytes are something else's (§4.5.1.3).
    pub fn shortens(&mut self, by: usize) {
        self.bytes = &self.bytes[..self.bytes.len() - by];
    }

    fn byte(&mut self) -> u8 {
        let own = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        own
    }

    /// §4.1.2.1 Renormalization
    #[inline]
    fn fills(&mut self) {
        while self.range <= 1 << 23 {
            let next = self.byte();
            let symbol = (self.last << 7) | (next >> 1);
            self.last = next;
            self.total += 8;
            self.range <<= 8;
            self.value = (self.value << 8 | u32::from(255 - symbol)) & 0x7FFF_FFFF;
        }
    }

    /// Where of `of` parts the next symbol lies. [`Range::takes`] is told then which it was.
    #[inline]
    pub fn place(&self, of: u32) -> u32 {
        let part = self.range / of;
        of - (self.value / part + 1).min(of)
    }

    /// It was the one from this part up to that, of so many.
    #[inline]
    pub fn takes(&mut self, from: u32, to: u32, of: u32) {
        let part = self.range / of;
        let above = part * (of - to);
        self.value -= above;
        self.range = match from {
            0 => self.range - above,
            _ => part * (to - from),
        };
        self.fills();
    }

    /// §4.1.3.2: a bit that is 1 as rarely as once in two to the power of this.
    #[inline]
    pub fn bit(&mut self, rare: u32) -> bool {
        let part = self.range >> rare;
        let is_one = self.value < part;
        if is_one {
            self.range = part;
        } else {
            self.value -= part;
            self.range -= part;
        }
        self.fills();
        is_one
    }

    /// §4.1.3.3: which of these it is, where each number says how many of 2 to the power of `wide` parts are behind it. The last is 0.
    #[inline]
    pub fn symbol(&mut self, behind: &[u8], wide: u32) -> usize {
        let part = self.range >> wide;
        let mut above = self.range;
        for (at, own) in behind.iter().enumerate() {
            let own = part * u32::from(*own);
            if self.value >= own {
                self.value -= own;
                self.range = above - own;
                self.fills();
                return at;
            }
            above = own;
        }
        unreachable!("nothing is behind the last");
    }

    /// §4.1.4 Decoding Raw Bits, 25 at most.
    pub fn raw(&mut self, count: u32) -> u32 {
        let from = self.raw / 8;
        let four = (0..4).fold(0, |all, at| {
            let place = self.bytes.len().checked_sub(from + at + 1);
            all | place.map_or(0, |of| u32::from(self.bytes[of])) << (8 * at)
        });
        let own = (four >> (self.raw % 8)) & ((1 << count) - 1);
        self.raw += count as usize;
        self.total += count as usize;
        own
    }

    /// §4.1.5 Decoding Uniformly Distributed Integers: one below `of`.
    pub fn uniform(&mut self, of: u32) -> u32 {
        let most = of - 1;
        let more = ilog(most).saturating_sub(8);
        let parts = (most >> more) + 1;
        let own = self.place(parts);
        self.takes(own, own + 1, parts);
        match more {
            0 => own,
            // What is above that is an error, of which nothing is known but where it is.
            _ => (own << more | self.raw(more)).min(most),
        }
    }

    /// §4.1.6.1: how many bits are used by now, or one more.
    pub fn tell(&self) -> usize {
        self.total - ilog(self.range) as usize
    }

    /// §4.1.6.2: the same in eighths of a bit.
    pub fn tell_eighths(&self) -> i32 {
        let mut held = ilog(self.range);
        let mut rest = self.range >> (held - 16);
        for _ in 0..3 {
            rest = (rest * rest) >> 15;
            let bit = rest >> 16;
            held = 2 * held + bit;
            rest >>= bit;
        }
        8 * self.total as i32 - held as i32
    }

    /// All of it is used.
    pub fn ends(&mut self) {
        self.total += self.size().saturating_sub(self.tell());
    }

    /// What the next noise begins with.
    pub fn seed(&self) -> u32 {
        self.range
    }
}

//! §7.2 and §9.1: what is read of a raw byte sequence payload, a bit after the other from the highest on.

/// §7.3.1 "NAL unit syntax": the payload without the bytes that keep a start code out of it.
pub fn payload(unit: &[u8]) -> Vec<u8> {
    let mut all = Vec::with_capacity(unit.len() + 8);
    let mut from = 0;
    while let Some(at) = unit[from..].windows(3).position(|of| of == [0, 0, 3]) {
        all.extend_from_slice(&unit[from..from + at + 2]);
        from += at + 3;
    }
    all.extend_from_slice(&unit[from..]);
    all
}

/// Zeros are read behind the last byte, and `is_over` says so.
pub struct Bits<'a> {
    bytes: &'a [u8],
    /// The next bits, the first of them the highest, and how many are there.
    kept: u64,
    count: u32,
    /// Which byte comes behind those.
    next: usize,
}

impl<'a> Bits<'a> {
    pub fn new(bytes: &'a [u8]) -> Bits<'a> {
        Bits::from(bytes, 0)
    }

    /// Those behind so many.
    pub fn from(bytes: &'a [u8], at: usize) -> Bits<'a> {
        let mut new = Bits {
            bytes,
            kept: 0,
            count: 0,
            next: at / 8,
        };
        new.fills();
        new.skip(at as u32 % 8);
        new
    }

    /// Has 57 bits there at least.
    #[inline]
    fn fills(&mut self) {
        if let Some(eight) = self.bytes.get(self.next..self.next + 8) {
            let eight = u64::from_be_bytes(eight.try_into().expect("eight bytes"));
            self.kept |= eight >> self.count;
            let more = (64 - self.count) / 8;
            self.next += more as usize;
            self.count += 8 * more;
        } else {
            while self.count <= 56 {
                let byte = self.bytes.get(self.next).copied().unwrap_or(0);
                self.kept |= u64::from(byte) << (56 - self.count);
                self.next += 1;
                self.count += 8;
            }
        }
        // What stands behind the bits that count was read of a byte that is read again.
        self.kept &= !(u64::MAX.checked_shr(self.count).unwrap_or(0));
    }

    /// The next bits, 32 at most, which stay.
    #[inline]
    pub fn peek(&mut self, count: u32) -> u32 {
        debug_assert!(
            (1..=32).contains(&count),
            "no more than 32 are read at once"
        );
        if self.count < count {
            self.fills();
        }
        (self.kept >> (64 - count)) as u32
    }

    #[inline]
    pub fn skip(&mut self, count: u32) {
        if self.count < count {
            self.fills();
        }
        self.kept <<= count;
        self.count -= count;
    }

    /// u(n).
    #[inline]
    pub fn read(&mut self, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let bits = self.peek(count);
        self.skip(count);
        bits
    }

    #[inline]
    pub fn flag(&mut self) -> bool {
        self.read(1) == 1
    }

    /// §9.1 ue(v).
    #[inline]
    pub fn unsigned(&mut self) -> u32 {
        let zeros = self.peek(32).leading_zeros();
        if zeros >= 32 {
            self.skip(32);
            return u32::MAX;
        }
        self.skip(zeros + 1);
        (1 << zeros) - 1 + self.read(zeros)
    }

    /// §9.1.1 se(v).
    #[inline]
    pub fn signed(&mut self) -> i32 {
        let code = self.unsigned();
        let half = (code / 2 + code % 2) as i32;
        if code % 2 == 1 { half } else { -half }
    }

    /// How many bits were read.
    pub fn at(&self) -> usize {
        8 * self.next - self.count as usize
    }

    pub fn is_over(&self) -> bool {
        self.at() > 8 * self.bytes.len()
    }

    /// §7.2 more_rbsp_data(): there is something before the last bit that is 1.
    pub fn has_more(&self) -> bool {
        let last = self.bytes.iter().rposition(|byte| *byte != 0);
        last.is_some_and(|i| {
            let end = 8 * i + 7 - self.bytes[i].trailing_zeros() as usize;
            self.at() < end
        })
    }

    /// The bytes from the next whole one on.
    pub fn rest(&self) -> &'a [u8] {
        let at = self.at().div_ceil(8);
        &self.bytes[at.min(self.bytes.len())..]
    }

    /// Goes on behind so many bytes of those.
    pub fn passes(&mut self, count: usize) {
        let at = self.at().div_ceil(8) + count;
        (self.kept, self.count, self.next) = (0, 0, at);
        self.fills();
    }
}

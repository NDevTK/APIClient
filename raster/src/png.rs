//! Portable Network Graphics (Third Edition): a picture as a file, with RFC 1950's format around the blocks of RFC 1951.
//!
//! Residual. Not covered: the bytes that Chrome's encoder makes of the same pixels, which chooses among filters and has codes made for the
//! picture; and JPEG and WebP. The next diff builds: that choice and those codes, measured. Absence shows as: a file that shows the same
//! and is longer, and `image/png` where a page asked for another kind.

use crate::tile::{Pixel, straight};

/// The bits of a block, the lowest of each byte first.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, bits: u32, count: u32) {
        self.held |= u64::from(bits) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.bytes.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    /// A code, whose highest bit comes first.
    fn code(&mut self, code: u32, count: u32) {
        self.put(code.reverse_bits() >> (32 - count), count);
    }

    /// RFC 1951 §3.2.6: a literal or a length in the fixed codes.
    fn symbol(&mut self, symbol: u32) {
        match symbol {
            0..=143 => self.code(0x30 + symbol, 8),
            144..=255 => self.code(0x190 + symbol - 144, 9),
            256..=279 => self.code(symbol - 256, 7),
            _ => self.code(0xC0 + symbol - 280, 8),
        }
    }

    /// §3.2.5: so many bytes as there are so far back.
    fn copy(&mut self, length: u32, back: u32) {
        let (symbol, more, bits) = match length {
            258 => (285, 0, 0),
            _ => {
                let (group, more, bits) = parted(length - 3, 4);
                (257 + group, more, bits)
            }
        };
        self.symbol(symbol);
        self.put(more, bits);
        let (group, more, bits) = parted(back - 1, 2);
        self.code(group, 5);
        self.put(more, bits);
    }
}

/// Which group of its table a number is in, where on that, and with how many bits that is said. `each`: how many groups have as many.
fn parted(number: u32, each: u32) -> (u32, u32, u32) {
    if number < 2 * each {
        return (number, 0, 0);
    }
    let high = number.ilog2();
    let bits = high - each.ilog2();
    let group = (number >> bits) - each + each * (bits + 1);
    (group, number & ((1 << bits) - 1), bits)
}

const LONGEST: usize = 258;
const WINDOW: usize = 32768;
const PLACES: usize = 1 << 15;

/// A block of the fixed codes: at each place the last one with the same three bytes is tried, which is in the same block.
fn block(bits: &mut Bits, last: &mut [usize], data: &[u8], is_last: bool) {
    bits.put(u32::from(is_last) | 0b010, 3);
    last.fill(usize::MAX);
    let place = |at: usize| {
        let word = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], 0]);
        (word.wrapping_mul(0x9E37_79B1) >> 17) as usize
    };
    let mut at = 0;
    while at < data.len() {
        let mut length = 0;
        let mut from = 0;
        if at + 3 <= data.len() {
            from = std::mem::replace(&mut last[place(at)], at);
            if from != usize::MAX && at - from <= WINDOW {
                let most = LONGEST.min(data.len() - at);
                let same = data[from..].iter().zip(&data[at..at + most]);
                length = same.take_while(|(a, b)| a == b).count();
            }
        }
        if length < 3 {
            bits.symbol(data[at].into());
            at += 1;
            continue;
        }
        bits.copy(length as u32, (at - from) as u32);
        at += length;
    }
    bits.symbol(256);
}

/// RFC 1950 §8.
fn adler([mut a, mut b]: [u32; 2], data: &[u8]) -> [u32; 2] {
    // So many are added before one has to be taken from.
    for part in data.chunks(5552) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    [a, b]
}

/// PNG §D: what each byte makes of the check of a chunk.
const CHECKS: [u32; 256] = {
    let mut all = [0; 256];
    let mut at = 0;
    while at < 256 {
        let mut crc = at as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = crc >> 1 ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            bit += 1;
        }
        all[at] = crc;
        at += 1;
    }
    all
};

fn chunk(file: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let step = |crc: u32, byte: &u8| crc >> 8 ^ CHECKS[(crc as u8 ^ byte) as usize];
    file.extend((data.len() as u32).to_be_bytes());
    file.extend(kind);
    file.extend(data);
    let check = !kind.iter().chain(data).fold(!0, step);
    file.extend(check.to_be_bytes());
}

/// A file that is made of some rows after the others.
pub struct Encoder {
    file: Vec<u8>,
    size: [usize; 2],
    /// Its pixels say no alpha, for a picture that lets nothing through.
    is_opaque: bool,
    rows: usize,
    above: Vec<u8>,
    bits: Bits,
    last: Vec<usize>,
    sum: [u32; 2],
}

impl Encoder {
    pub fn new(size: [u32; 2], is_opaque: bool) -> Encoder {
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut header = size.map(u32::to_be_bytes).concat();
        header.extend([8, if is_opaque { 2 } else { 6 }, 0, 0, 0]);
        chunk(&mut file, b"IHDR", &header);
        let size = size.map(|side| side as usize);
        let mut bits = Bits::default();
        bits.bytes.extend([0x78, 0x01]);
        Encoder {
            file,
            size,
            is_opaque,
            rows: 0,
            above: vec![0; size[0] * if is_opaque { 3 } else { 4 }],
            bits,
            last: vec![usize::MAX; PLACES],
            sum: [1, 0],
        }
    }

    /// The rows after those that it has, of pixels that are multiplied by their alpha.
    pub fn rows(&mut self, pixels: &[Pixel]) {
        let [width, height] = self.size;
        let (rows, rest) = (pixels.len() / width, pixels.len() % width);
        assert!(rest == 0 && rows <= height - self.rows, "rows of the size");
        self.rows += rows;
        // Each byte is written as what it is more than that above it: filter type 2.
        let mut data = Vec::with_capacity(rows * (self.above.len() + 1));
        let parts = if self.is_opaque { 3 } else { 4 };
        for row in pixels.chunks_exact(width) {
            data.push(2);
            for (pixel, above) in row.iter().zip(self.above.chunks_exact_mut(parts)) {
                let pixel = straight(*pixel);
                data.extend(pixel.iter().zip(&*above).map(|(v, of)| v.wrapping_sub(*of)));
                above.copy_from_slice(&pixel[..parts]);
            }
        }
        self.sum = adler(self.sum, &data);
        let is_last = self.rows == height;
        block(&mut self.bits, &mut self.last, &data, is_last);
        if is_last {
            self.bits.put(0, 7);
            let [a, b] = self.sum;
            self.bits.bytes.extend((b << 16 | a).to_be_bytes());
        }
        chunk(
            &mut self.file,
            b"IDAT",
            &std::mem::take(&mut self.bits.bytes),
        );
    }

    /// The file, once it has every row.
    pub fn file(mut self) -> Option<Vec<u8>> {
        (self.rows == self.size[1]).then(|| {
            chunk(&mut self.file, b"IEND", &[]);
            self.file
        })
    }
}

/// The file of pixels that are multiplied by their alpha.
pub fn encoded(size: [i32; 2], pixels: &[Pixel], is_opaque: bool) -> Vec<u8> {
    let mut of = Encoder::new(size.map(|side| side as u32), is_opaque);
    of.rows(pixels);
    of.file().expect("it was given every row")
}

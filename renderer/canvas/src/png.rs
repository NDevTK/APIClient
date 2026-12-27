//! Portable Network Graphics (Third Edition): a picture as a file, with RFC 1950's format around the blocks of RFC 1951.
//!
//! Residual. Not covered: the bytes that Chrome's encoder makes of the same pixels, which chooses among filters and has codes made for the
//! picture; and JPEG and WebP. The next diff builds: that choice and those codes, measured. Absence shows as: a file that shows the same
//! and is longer, and `image/png` where a page asked for another kind.

use raster::Pixel;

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

/// RFC 1951, in one block of the fixed codes: at each place the last one with the same three bytes is tried.
fn deflated(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(0b011, 3);
    let mut last = vec![usize::MAX; PLACES];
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
    bits.put(0, 7);
    bits.bytes
}

/// RFC 1950 §8.
fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // So many are added before one has to be taken from.
    for part in data.chunks(5552) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    b << 16 | a
}

/// PNG §D: the check of a chunk.
fn check(parts: [&[u8]; 2]) -> u32 {
    let step = |crc: u32, byte: &u8| {
        let mut crc = crc ^ u32::from(*byte);
        for _ in 0..8 {
            crc = crc >> 1 ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
        crc
    };
    !parts.concat().iter().fold(!0, step)
}

fn chunk(file: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    file.extend((data.len() as u32).to_be_bytes());
    file.extend(kind);
    file.extend(data);
    file.extend(check([kind, data]).to_be_bytes());
}

/// The file of pixels that are multiplied by their alpha.
pub fn encoded([width, height]: [i32; 2], pixels: &[Pixel]) -> Vec<u8> {
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = [width as u32, height as u32].map(u32::to_be_bytes).concat();
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut file, b"IHDR", &header);
    // Each byte is written as what it is more than that above it: filter type 2.
    let mut data = Vec::with_capacity(pixels.len() * 4 + height as usize);
    let mut above = vec![0; width as usize * 4];
    for row in pixels.chunks(width as usize) {
        let row = row.iter().map(|pixel| crate::straight(*pixel));
        let row: Vec<u8> = row.flatten().collect();
        data.push(2);
        data.extend(
            row.iter()
                .zip(&above)
                .map(|(v, above)| v.wrapping_sub(*above)),
        );
        above = row;
    }
    let mut body = vec![0x78, 0x01];
    body.extend(deflated(&data));
    body.extend(adler(&data).to_be_bytes());
    chunk(&mut file, b"IDAT", &body);
    chunk(&mut file, b"IEND", &[]);
    file
}

//! "Encoded ICC stream" (ISO/IEC 18181-1, Annex E): a colour profile as commands that build it, and the bytes that they build it of.

use super::Fault;
use super::bits::Bits;
use super::entropy::{Code, Symbols};

const BROKEN: Fault = Fault::Broken("a colour profile");
const HEADER: usize = 128;

struct Stream<'a>(&'a [u8]);

impl<'a> Stream<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Fault> {
        let (own, rest) = self.0.split_at_checked(count).ok_or(BROKEN)?;
        self.0 = rest;
        Ok(own)
    }

    fn byte(&mut self) -> Result<u8, Fault> {
        Ok(self.take(1)?[0])
    }

    /// `Varint`.
    fn number(&mut self) -> Result<usize, Fault> {
        let mut value = 0;
        for shift in (0..63).step_by(7) {
            let byte = self.byte()?;
            value |= usize::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                break;
            }
        }
        Ok(value)
    }

    fn short(&mut self) -> Result<u32, Fault> {
        u32::try_from(self.number()?).map_err(|_| BROKEN)
    }
}

/// Which distribution a byte has, by the two before it.
fn context(at: usize, [last, before]: [u8; 2]) -> usize {
    if at <= HEADER {
        return 0;
    }
    let last = match last {
        b'a'..=b'z' | b'A'..=b'Z' => 0,
        b'0'..=b'9' | b'.' | b',' => 1,
        0 | 1 => 2 + usize::from(last),
        2..=15 => 4,
        241..=254 => 5,
        255 => 6,
        _ => 7,
    };
    let before = match before {
        b'a'..=b'z' | b'A'..=b'Z' => 0,
        b'0'..=b'9' | b'.' | b',' => 1,
        0..=15 => 2,
        241..=255 => 3,
        _ => 4,
    };
    1 + last + 8 * before
}

/// Reads a profile.
pub fn read(bits: &mut Bits) -> Result<Vec<u8>, Fault> {
    let len = bits.long()?;
    if len > 1 << 24 {
        return Err(BROKEN);
    }
    let code = Code::next(bits, 41)?;
    let mut symbols = Symbols::new(&code, bits, 0)?;
    let mut all: Vec<u8> = Vec::new();
    let mut last = [0; 2];
    for at in 0..len as usize {
        let value = symbols.read(&code, bits, context(at, last));
        symbols.check(bits)?;
        let byte = u8::try_from(value).map_err(|_| BROKEN)?;
        all.push(byte);
        last = [byte, last[0]];
    }
    symbols.end(&code, bits)?;
    built(&all)
}

/// What a byte of a profile's header most often is.
fn usual(at: usize, len: u32, header: &[u8]) -> u8 {
    let is = |i: usize, of: u8| header.get(i) == Some(&of);
    match at {
        0..=3 => len.to_be_bytes()[at],
        8 => 4,
        12..=23 => b"mntrRGB XYZ "[at - 12],
        36..=39 => b"acsp"[at - 36],
        41 | 42 if is(40, b'A') => b'P',
        43 if is(40, b'A') => b'L',
        41 if is(40, b'M') => b'S',
        42 if is(40, b'M') => b'F',
        43 if is(40, b'M') => b'T',
        42 if is(40, b'S') && is(41, b'G') => b'I',
        43 if is(40, b'S') && is(41, b'G') => b' ',
        42 if is(40, b'S') && is(41, b'U') => b'N',
        43 if is(40, b'S') && is(41, b'U') => b'W',
        70 => 246,
        71 => 214,
        73 => 1,
        78 => 211,
        79 => 45,
        80..=83 => header[at - 76],
        _ => 0,
    }
}

fn built(all: &[u8]) -> Result<Vec<u8>, Fault> {
    let mut data = Stream(all);
    let len = data.number()?;
    let count = data.number()?;
    if len > 1 << 28 || len + 65_536 < all.len() {
        return Err(BROKEN);
    }
    let mut commands = Stream(data.take(count)?);
    let header = data.take(len.min(HEADER))?;
    let each = |(at, byte): (usize, &u8)| byte.wrapping_add(usual(at, len as u32, header));
    let mut made: Vec<u8> = header.iter().enumerate().map(each).collect();
    if len > HEADER {
        if let Some(tags) = commands.number()?.checked_sub(1) {
            if (len - HEADER) / 12 < tags {
                return Err(BROKEN);
            }
            made.extend((tags as u32).to_be_bytes());
            read_tags(&mut commands, &mut data, &mut made, tags as u32, len as u64)?;
        }
        while let Ok(command) = commands.byte() {
            command_of(command, &mut commands, &mut data, &mut made)?;
            if made.len() > len {
                return Err(BROKEN);
            }
        }
        if made.len() != len {
            return Err(BROKEN);
        }
    }
    match data.0 {
        [] => Ok(made),
        _ => Err(BROKEN),
    }
}

fn read_tags(
    commands: &mut Stream,
    data: &mut Stream,
    made: &mut Vec<u8>,
    count: u32,
    len: u64,
) -> Result<(), Fault> {
    const NAMES: [&[u8; 4]; 19] = [
        b"rTRC", b"rXYZ", b"cprt", b"wtpt", b"bkpt", b"rXYZ", b"gXYZ", b"bXYZ", b"kXYZ", b"rTRC",
        b"gTRC", b"bTRC", b"kTRC", b"chad", b"desc", b"chrm", b"dmnd", b"dmdd", b"lumi",
    ];
    let (mut start, mut size) = (count * 12 + HEADER as u32, 0u32);
    while let Ok(command) = commands.byte() {
        let which = command & 63;
        let name: [u8; 4] = match which {
            0 => break,
            1 => *data.take(4)?.first_chunk().expect("four bytes"),
            _ => **NAMES.get(usize::from(which) - 2).ok_or(BROKEN)?,
        };
        start = match command & 64 {
            0 => start.checked_add(size).ok_or(BROKEN)?,
            _ => commands.short()?,
        };
        size = match &name {
            _ if command & 128 != 0 => commands.short()?,
            b"rXYZ" | b"gXYZ" | b"bXYZ" | b"kXYZ" | b"wtpt" | b"bkpt" | b"lumi" => 20,
            _ => size,
        };
        if u64::from(start) + u64::from(size) > len {
            return Err(BROKEN);
        }
        let at = |i: u32| start.checked_add(size.checked_mul(i)?);
        let two = [at(1).ok_or(BROKEN)?, at(2).ok_or(BROKEN)?];
        let mut tag = |name: &[u8; 4], start: u32| {
            made.extend(name);
            made.extend(start.to_be_bytes());
            made.extend(size.to_be_bytes());
        };
        tag(&name, start);
        if which == 2 {
            tag(b"gTRC", start);
            tag(b"bTRC", start);
        } else if which == 3 {
            tag(b"gXYZ", two[0]);
            tag(b"bXYZ", two[1]);
        }
        if made.len() as u64 > len {
            return Err(BROKEN);
        }
    }
    Ok(())
}

/// Bytes of numbers of `width` bytes, which came with the first of each before the second.
fn shuffled(bytes: &[u8], width: usize) -> Vec<u8> {
    let rows = bytes.len().div_ceil(width);
    // The first ones have one more where they do not come out even.
    let more = match bytes.len() % width {
        0 => width,
        rest => rest,
    };
    let at = |i: usize| {
        (0..i % width)
            .map(|part| rows - usize::from(part >= more))
            .sum::<usize>()
            + i / width
    };
    (0..bytes.len()).map(|i| bytes[at(i)]).collect()
}

fn command_of(
    command: u8,
    commands: &mut Stream,
    data: &mut Stream,
    made: &mut Vec<u8>,
) -> Result<(), Fault> {
    const KINDS: [&[u8; 4]; 8] = [
        b"XYZ ", b"desc", b"text", b"mluc", b"para", b"curv", b"sf32", b"gbd ",
    ];
    match command {
        1..=3 => {
            let count = commands.number()?;
            made.extend(shuffled(data.take(count)?, 1 << (command - 1)));
        }
        4 => {
            let flags = commands.byte()?;
            let width = usize::from(flags & 3) + 1;
            let order = flags >> 2 & 3;
            if width == 3 || order == 3 {
                return Err(BROKEN);
            }
            let stride = match flags & 16 {
                0 => width,
                _ => commands.number()?,
            };
            if stride < width || stride.saturating_mul(4) >= made.len() {
                return Err(BROKEN);
            }
            let count = commands.number()?;
            for bytes in shuffled(data.take(count)?, width).chunks(width) {
                let before = |i: usize| {
                    let own = &made[made.len() - stride * i..][..width];
                    own.iter()
                        .fold(0u32, |sum, byte| sum << 8 | u32::from(*byte))
                };
                let guess = match order {
                    0 => before(1),
                    1 => before(1).wrapping_mul(2).wrapping_sub(before(2)),
                    _ => before(1)
                        .wrapping_sub(before(2))
                        .wrapping_mul(3)
                        .wrapping_add(before(3)),
                };
                let parts = guess.to_be_bytes();
                let own = bytes.iter().zip(&parts[4 - width..]);
                let own: Vec<u8> = own.map(|(a, b)| a.wrapping_add(*b)).collect();
                made.extend(own);
            }
        }
        10 => {
            made.extend(b"XYZ \0\0\0\0");
            made.extend(data.take(12)?);
        }
        16..=23 => {
            made.extend(KINDS[usize::from(command) - 16]);
            made.extend([0; 4]);
        }
        _ => return Err(BROKEN),
    }
    Ok(())
}

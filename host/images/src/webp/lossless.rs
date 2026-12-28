//! RFC 9649 §3 "WebP Lossless Bitstream", as libwebp's vp8l_dec.c and lossless.c decode it. The picture is whole or there is none.

use std::mem::take;
use std::ops::Range;
use std::sync::Arc;
use std::task::{Poll, ready};

use super::bits::Bits;
use super::prefix;
use crate::prefix::Code;

/// Alpha, red, green and blue, the first highest.
type Pixel = u32;

const BLACK: Pixel = 0xFF00_0000;
const LITERALS: usize = 256;
const LENGTHS: usize = 24;
const DISTANCES: usize = 40;

/// §3.6.2.2 "LZ77 Backward Reference": the distances of the pixels around, `kCodeToPlane`'s rows above and columns to the right.
const NEAR: [u8; 120] = [
    0x18, 0x07, 0x17, 0x19, 0x28, 0x06, 0x27, 0x29, 0x16, 0x1a, 0x26, 0x2a, 0x38, 0x05, 0x37, 0x39,
    0x15, 0x1b, 0x36, 0x3a, 0x25, 0x2b, 0x48, 0x04, 0x47, 0x49, 0x14, 0x1c, 0x35, 0x3b, 0x46, 0x4a,
    0x24, 0x2c, 0x58, 0x45, 0x4b, 0x34, 0x3c, 0x03, 0x57, 0x59, 0x13, 0x1d, 0x56, 0x5a, 0x23, 0x2d,
    0x44, 0x4c, 0x55, 0x5b, 0x33, 0x3d, 0x68, 0x02, 0x67, 0x69, 0x12, 0x1e, 0x66, 0x6a, 0x22, 0x2e,
    0x54, 0x5c, 0x43, 0x4d, 0x65, 0x6b, 0x32, 0x3e, 0x78, 0x01, 0x77, 0x79, 0x53, 0x5d, 0x11, 0x1f,
    0x64, 0x6c, 0x42, 0x4e, 0x76, 0x7a, 0x21, 0x2f, 0x75, 0x7b, 0x31, 0x3f, 0x63, 0x6d, 0x52, 0x5e,
    0x00, 0x74, 0x7c, 0x41, 0x4f, 0x10, 0x20, 0x62, 0x6e, 0x30, 0x73, 0x7d, 0x51, 0x5f, 0x40, 0x72,
    0x7e, 0x61, 0x6f, 0x50, 0x71, 0x7f, 0x60, 0x70,
];

/// The file is damaged, or ends too soon.
pub struct Broken;

/// §3.6.2.3 "Color Cache Coding".
struct Cache {
    bits: u32,
    colors: Vec<Pixel>,
}

impl Cache {
    fn put(&mut self, pixel: Pixel) {
        let at = 0x1E35_A7BDu32.wrapping_mul(pixel) >> (32 - self.bits);
        self.colors[at as usize] = pixel;
    }
}

/// §3.7.2.1: the codes of a block: green with the lengths and the cache, red, blue, alpha, and the distances.
type Codes = [Code; 5];

/// A picture that is read, of one of the roles of §3.5.
struct Coded {
    size: [usize; 2],
    cache: Option<Cache>,
    /// §3.7.2.2 "Decoding of Meta Prefix Codes": the side of a block in bits, and the place of its codes.
    blocks: Option<(u32, Vec<u16>)>,
    codes: Vec<Option<Codes>>,
    /// The place in `codes` of each of the file's codes, none for one that no block has, and how many of these were read.
    kept: Vec<Option<u16>>,
    read: usize,
    pixels: Vec<Pixel>,
}

fn blocks(side: usize, bits: u32) -> usize {
    side.div_ceil(1 << bits)
}

/// The number that a symbol and its bits behind it stand for: §3.6.2.2.
fn number(symbol: usize, bits: &mut Bits) -> usize {
    if symbol < 4 {
        return symbol + 1;
    }
    let more = (symbol - 2) >> 1;
    ((2 + (symbol & 1)) << more) + bits.read(more as u32) as usize + 1
}

fn distance(code: usize, across: usize) -> usize {
    let Some(near) = NEAR.get(code - 1) else {
        return code - NEAR.len();
    };
    let (up, left) = (usize::from(near >> 4), 8 - isize::from(near & 15));
    (up * across).saturating_add_signed(left).max(1)
}

impl Coded {
    /// Reads its cache's size. Its codes follow, and before them those of the blocks where it is the main picture.
    fn new(bits: &mut Bits, size: [usize; 2]) -> Result<Coded, Broken> {
        let cache = match bits.read(1) {
            0 => None,
            _ => match bits.read(4) {
                bits @ 1..=11 => Some(Cache {
                    bits,
                    colors: vec![0; 1 << bits],
                }),
                _ => return Err(Broken),
            },
        };
        Ok(Coded {
            size,
            cache,
            blocks: None,
            codes: vec![None],
            kept: vec![Some(0)],
            read: 0,
            pixels: Vec::new(),
        })
    }

    /// Takes the picture that says which codes each block has.
    fn has_blocks(&mut self, bits: u32, of: &[Pixel]) {
        let mut names: Vec<u16> = of.iter().map(|pixel| (pixel >> 8) as u16).collect();
        let count = names.iter().max().map_or(0, |last| usize::from(*last) + 1);
        self.kept = vec![None; count];
        let mut next = 0;
        for name in &mut names {
            let kept = &mut self.kept[usize::from(*name)];
            *name = *kept.get_or_insert_with(|| {
                next += 1;
                next - 1
            });
        }
        self.codes = (0..next).map(|_| None).collect();
        self.blocks = Some((bits, names));
    }

    /// Reads its codes and then its pixels.
    fn step(&mut self, bits: &mut Bits, work: &mut usize) -> Poll<Result<(), Broken>> {
        while let Some(kept) = self.kept.get(self.read) {
            if *work == 0 {
                return Poll::Pending;
            }
            let cache = self.cache.as_ref().map_or(0, |cache| cache.colors.len());
            let alphabets = [
                LITERALS + LENGTHS + cache,
                LITERALS,
                LITERALS,
                LITERALS,
                DISTANCES,
            ];
            let mut of = alphabets.map(|_| None);
            for (code, alphabet) in of.iter_mut().zip(alphabets) {
                *code = prefix::next(bits, alphabet);
                *work = work.saturating_sub(alphabet);
                if code.is_none() {
                    return Poll::Ready(Err(Broken));
                }
            }
            if let Some(kept) = kept {
                self.codes[usize::from(*kept)] = Some(of.map(|code| code.expect("just seen")));
            }
            self.read += 1;
        }
        self.pixels(bits, work)
    }

    /// §3.6.2 "Decoding of Entropy-Coded Image Data".
    fn pixels(&mut self, bits: &mut Bits, work: &mut usize) -> Poll<Result<(), Broken>> {
        let [across, down] = self.size;
        let all = across * down;
        let Coded {
            pixels,
            cache,
            blocks,
            codes,
            ..
        } = self;
        while pixels.len() < all {
            if *work == 0 {
                return Poll::Pending;
            }
            let (row, column) = (pixels.len() / across, pixels.len() % across);
            // Those up to the end of the block's row have the same codes.
            let (own, end) = match blocks {
                Some((side, names)) => {
                    let wide = self::blocks(across, *side);
                    let at = (row >> *side) * wide + (column >> *side);
                    let end = ((column >> *side) + 1) << *side;
                    (names[at], end.min(across))
                }
                None => (0, across),
            };
            let own = codes[usize::from(own)].as_ref();
            let [green, red, blue, alpha, distances] = own.expect("each that a block has was read");
            let end = row * across + end;
            *work = work.saturating_sub(end - pixels.len());
            while pixels.len() < end {
                let symbol = prefix::read(green, bits);
                if let Some(length) = symbol.checked_sub(LITERALS).filter(|of| *of < LENGTHS) {
                    let length = number(length, bits);
                    let symbol = prefix::read(distances, bits);
                    let back = distance(number(symbol, bits), across);
                    let from = pixels.len().checked_sub(back);
                    let from = from.filter(|_| length <= all - pixels.len() && !bits.is_over());
                    let Some(from) = from else {
                        return Poll::Ready(Err(Broken));
                    };
                    for at in from..from + length {
                        let pixel = pixels[at];
                        pixels.push(pixel);
                        cache.iter_mut().for_each(|cache| cache.put(pixel));
                    }
                    *work = work.saturating_sub(length);
                    continue;
                }
                let pixel = match symbol.checked_sub(LITERALS + LENGTHS) {
                    Some(at) => cache.as_ref().expect("its codes are of a cache").colors[at],
                    None => {
                        let of = [red, blue, alpha].map(|code| prefix::read(code, bits) as u32);
                        let [red, blue, alpha] = of;
                        alpha << 24 | red << 16 | (symbol as u32) << 8 | blue
                    }
                };
                if bits.is_over() {
                    return Poll::Ready(Err(Broken));
                }
                pixels.push(pixel);
                cache.iter_mut().for_each(|cache| cache.put(pixel));
            }
        }
        Poll::Ready(Ok(()))
    }
}

/// §3.5 "Transforms", each with its picture and the bits of a block's side.
enum Transform {
    Predictor(u32, Vec<Pixel>),
    Color(u32, Vec<Pixel>),
    SubtractGreen,
    /// With the bits of how many pixels stand in one.
    Indexing(u32, Vec<Pixel>),
}

/// What the picture that is read is for.
#[derive(Clone, Copy)]
enum Role {
    Predictor(u32),
    Color(u32),
    Indexing,
    Blocks(u32),
    Main,
}

enum At {
    /// Before the next transform.
    Transforms,
    Reads(Role, Coded),
    /// The transforms are undone, the last first, and in the first of these as many rows as this.
    Undoes(usize),
    Done,
}

pub struct Lossless {
    bits: Bits,
    size: [usize; 2],
    /// The width of the main picture, in which one pixel may hold more than one.
    across: usize,
    transforms: Vec<Transform>,
    /// The main one, while that of its blocks is read.
    main: Option<Coded>,
    at: At,
    /// Whether the rows are written sixteen at a time, as those of a picture of its own are: where it is damaged, fewer of them show.
    is_alone: bool,
    pub pixels: Vec<Pixel>,
}

/// §3.4 "RIFF Header" and what follows: the size, and whether the picture says to have an alpha channel.
pub fn header(bytes: &[u8]) -> Option<([u32; 2], bool)> {
    let of: &[u8; 5] = bytes.first_chunk()?;
    let word = u32::from_le_bytes([of[1], of[2], of[3], of[4]]);
    let size = [word & 0x3FFF, word >> 14 & 0x3FFF].map(|side| side + 1);
    (of[0] == 0x2F && word >> 29 == 0).then_some((size, word >> 28 & 1 == 1))
}

impl Lossless {
    /// `has_header`: a picture of its own, and not the alpha channel of another.
    pub fn new(bytes: Arc<[u8]>, of: Range<usize>, size: [u32; 2], has_header: bool) -> Lossless {
        let mut bits = Bits::new(bytes, of);
        bits.skip(if has_header { 40 } else { 0 });
        let size = size.map(|side| side as usize);
        Lossless {
            bits,
            size,
            across: size[0],
            transforms: Vec::new(),
            main: None,
            at: At::Transforms,
            is_alone: has_header,
            pixels: Vec::new(),
        }
    }

    /// Goes on. Once it is done, how many rows there are, which are less than all where the pixels are damaged.
    pub fn step(&mut self, work: &mut usize) -> Poll<Result<usize, Broken>> {
        loop {
            match &mut self.at {
                At::Transforms => {
                    let next = self.transform()?;
                    self.at = next;
                }
                At::Reads(role, of) => {
                    if ready!(of.step(&mut self.bits, work)).is_err() {
                        if !matches!(role, Role::Main) {
                            return Poll::Ready(Err(Broken));
                        }
                        let every = if self.is_alone { 16 } else { 1 };
                        let rows = of.pixels.len() / self.across / every * every;
                        of.pixels.truncate(rows * self.across);
                        self.size[1] = rows;
                    }
                    // The main picture may end with its last bit read twice, and no other.
                    if self.bits.is_over() && !matches!(role, Role::Main) {
                        return Poll::Ready(Err(Broken));
                    }
                    let (role, pixels) = (*role, take(&mut of.pixels));
                    self.at = self.has_read(role, pixels)?;
                }
                At::Undoes(row) => {
                    let Some(transform) = self.transforms.last() else {
                        self.at = At::Done;
                        continue;
                    };
                    if self.size[1] == 0 {
                        return Poll::Ready(Ok(0));
                    }
                    if *work == 0 {
                        return Poll::Pending;
                    }
                    let across = self.size[0];
                    if let Transform::Indexing(bits, colors) = transform {
                        self.pixels = unpacked(&self.pixels, self.size, *bits, colors);
                        *work = work.saturating_sub(self.pixels.len());
                    } else {
                        transform.undo(&mut self.pixels, self.across, *row);
                        *work = work.saturating_sub(self.across);
                        *row += 1;
                        if *row < self.size[1] {
                            continue;
                        }
                    }
                    let was = self.transforms.pop();
                    if matches!(was, Some(Transform::Indexing(..))) {
                        self.across = across;
                    }
                    self.at = At::Undoes(0);
                }
                At::Done => return Poll::Ready(Ok(self.size[1])),
            }
        }
    }

    /// Reads the next transform as far as its picture, or that there is none.
    fn transform(&mut self) -> Result<At, Broken> {
        let bits = &mut self.bits;
        if bits.read(1) == 0 {
            let mut main = Coded::new(bits, [self.across, self.size[1]])?;
            if bits.read(1) == 0 {
                return Ok(At::Reads(Role::Main, main));
            }
            let side = 2 + bits.read(3);
            let size = main.size.map(|of| blocks(of, side));
            main.pixels = Vec::new();
            self.main = Some(main);
            return Ok(At::Reads(Role::Blocks(side), Coded::new(bits, size)?));
        }
        let kind = bits.read(2);
        let is_there = self.transforms.iter().any(|of| of.kind() == kind);
        if is_there || bits.is_over() {
            return Err(Broken);
        }
        let (role, size) = match kind {
            0 | 1 => {
                let side = 2 + bits.read(3);
                let size = [self.across, self.size[1]].map(|of| blocks(of, side));
                let role = if kind == 0 {
                    Role::Predictor(side)
                } else {
                    Role::Color(side)
                };
                (role, size)
            }
            2 => {
                self.transforms.push(Transform::SubtractGreen);
                return Ok(At::Transforms);
            }
            _ => (Role::Indexing, [bits.read(8) as usize + 1, 1]),
        };
        Ok(At::Reads(role, Coded::new(bits, size)?))
    }

    fn has_read(&mut self, role: Role, mut pixels: Vec<Pixel>) -> Result<At, Broken> {
        self.transforms.push(match role {
            Role::Main => {
                self.pixels = pixels;
                return Ok(At::Undoes(0));
            }
            Role::Blocks(side) => {
                let mut main = self.main.take().expect("it waits for this");
                main.has_blocks(side, &pixels);
                return Ok(At::Reads(Role::Main, main));
            }
            Role::Predictor(side) => Transform::Predictor(side, pixels),
            Role::Color(side) => Transform::Color(side, pixels),
            Role::Indexing => {
                // §3.5.4 "Color Indexing Transform": each colour is what it differs by from the one before.
                for at in 1..pixels.len() {
                    pixels[at] = added(pixels[at], pixels[at - 1]);
                }
                let packed = match pixels.len() {
                    0..=2 => 3,
                    3..=4 => 2,
                    5..=16 => 1,
                    _ => 0,
                };
                self.across = blocks(self.across, packed);
                Transform::Indexing(packed, pixels)
            }
        });
        Ok(At::Transforms)
    }
}

/// Each channel's sum by itself.
fn added(a: Pixel, b: Pixel) -> Pixel {
    let (high, low) = (0xFF00_FF00, 0x00FF_00FF);
    (a & high).wrapping_add(b & high) & high | (a & low).wrapping_add(b & low) & low
}

fn mean(a: Pixel, b: Pixel) -> Pixel {
    ((a ^ b) & 0xFEFE_FEFE) / 2 + (a & b)
}

fn channels<const N: usize>(of: [Pixel; N], to: impl Fn([i32; N]) -> i32) -> Pixel {
    let of = of.map(u32::to_be_bytes);
    u32::from_be_bytes([0, 1, 2, 3].map(|at| to(of.map(|of| of[at].into())).clamp(0, 255) as u8))
}

/// §3.5.1 "Predictor Transform": Select.
fn select(left: Pixel, top: Pixel, corner: Pixel) -> Pixel {
    let far = |a: Pixel| {
        let (a, corner) = (a.to_be_bytes(), corner.to_be_bytes());
        a.iter()
            .zip(corner)
            .map(|(a, c)| u32::from(a.abs_diff(c)))
            .sum::<u32>()
    };
    if far(top) < far(left) { left } else { top }
}

/// The colour that a pixel of this mode is to differ from, by those to its left, above it, and above to the left and the right.
fn predicted(mode: u32, [left, top, corner, right]: [Pixel; 4]) -> Pixel {
    match mode {
        1 => left,
        2 => top,
        3 => right,
        4 => corner,
        5 => mean(mean(left, right), top),
        6 => mean(left, corner),
        7 => mean(left, top),
        8 => mean(corner, top),
        9 => mean(top, right),
        10 => mean(mean(left, corner), mean(top, right)),
        11 => select(left, top, corner),
        12 => channels([left, top, corner], |[l, t, c]| l + t - c),
        13 => channels([mean(left, top), corner], |[a, c]| a + (a - c) / 2),
        _ => BLACK,
    }
}

impl Transform {
    /// Its number in the file.
    fn kind(&self) -> u32 {
        match self {
            Transform::Predictor(..) => 0,
            Transform::Color(..) => 1,
            Transform::SubtractGreen => 2,
            Transform::Indexing(..) => 3,
        }
    }

    /// Undoes it in one row of a picture of this width.
    fn undo(&self, pixels: &mut [Pixel], across: usize, row: usize) {
        let from = row * across;
        let block =
            |side: u32, column: usize| (row >> side) * blocks(across, side) + (column >> side);
        match self {
            Transform::Predictor(side, modes) => {
                for column in 0..across {
                    let at = from + column;
                    let by = match (row, column) {
                        (0, 0) => BLACK,
                        (0, _) => pixels[at - 1],
                        (_, 0) => pixels[at - across],
                        _ => {
                            let above = at - across;
                            // That to the right of a row's last is its own first.
                            let of = [
                                pixels[at - 1],
                                pixels[above],
                                pixels[above - 1],
                                pixels[above + 1],
                            ];
                            predicted(modes[block(*side, column)] >> 8 & 15, of)
                        }
                    };
                    pixels[at] = added(pixels[at], by);
                }
            }
            Transform::Color(side, by) => {
                for (column, pixel) in pixels[from..][..across].iter_mut().enumerate() {
                    let [_, from_red, from_green, to_red] = by[block(*side, column)].to_be_bytes();
                    let part =
                        |by: u8, of: u8| ((i32::from(by as i8) * i32::from(of as i8)) >> 5) as u8;
                    let [alpha, red, green, blue] = pixel.to_be_bytes();
                    let red = red.wrapping_add(part(to_red, green));
                    let blue = blue.wrapping_add(part(from_green, green));
                    let blue = blue.wrapping_add(part(from_red, red));
                    *pixel = u32::from_be_bytes([alpha, red, green, blue]);
                }
            }
            Transform::SubtractGreen => {
                for pixel in &mut pixels[from..][..across] {
                    let green = *pixel >> 8 & 0xFF;
                    *pixel = added(*pixel, green << 16 | green);
                }
            }
            Transform::Indexing(..) => unreachable!("it gives the picture another width"),
        }
    }
}

/// §3.5.4: the colours that the green of each pixel names, more than one where they are packed.
fn unpacked(
    from: &[Pixel],
    [across, down]: [usize; 2],
    packed: u32,
    colors: &[Pixel],
) -> Vec<Pixel> {
    let (each, width) = (1 << packed, 8 >> packed);
    let mut to = Vec::with_capacity(across * down);
    for row in from.chunks_exact(blocks(across, packed)) {
        let pixels = row.iter().flat_map(|pixel| {
            let green = pixel >> 8 & 0xFF;
            (0..each).map(move |at| green >> (at * width) & ((1 << width) - 1))
        });
        let pixels = pixels.take(across);
        // One that no colour has is transparent.
        to.extend(pixels.map(|name| colors.get(name as usize).copied().unwrap_or(0)));
    }
    to
}

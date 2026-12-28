//! BMP files (Microsoft's Windows GDI, "Bitmap Storage"), as Chrome 159 has them from the image crate through Skia's SkBmpRustCodec: what is
//! wrong in a header makes the file no image, and in the picture's own bytes only their end is an error. A cut file shows the rows that are
//! whole. A bitmap inside an icon (ico.rs) has no file header before it, and a mask below it, which its height counts too.

use std::ops::Range;
use std::sync::Arc;
use std::task::Poll;

use crate::color::Conversion;
use crate::{Converter, End, Image, Samples};

pub mod field;

use field::Field;

/// Colours of a table: red, green and blue.
type Colors = Vec<[u8; 3]>;

/// "BA", an array of bitmaps, is a BMP file for Chrome too, and one that it does not read.
pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"BM") || bytes.starts_with(b"BA")
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let of = bytes.get(at..)?.first_chunk()?;
    Some(u16::from_le_bytes(*of))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let of = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*of))
}

/// The colours of a table at `at`, whose entries are blue, green, red and what fills them up to `size` bytes.
fn colors(bytes: &[u8], at: usize, count: usize, size: usize) -> Option<Colors> {
    let table = bytes.get(at..)?.get(..count * size)?;
    Some(table.chunks(size).map(|of| [of[2], of[1], of[0]]).collect())
}

/// The bytes of a row, which are filled up to four.
fn row_len(bits: u32, width: u32) -> usize {
    (u64::from(bits) * u64::from(width)).div_ceil(32) as usize * 4
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Numbers of colours in the table.
    Indexed,
    /// Red, green, blue and alpha as bits of a pixel.
    Fields([Field; 4]),
    /// Runs of numbers, or of colours where a pixel has 24 bits.
    Runs,
}

struct Header {
    size: [u32; 2],
    is_top_down: bool,
    bits: u32,
    kind: Kind,
    colors: Colors,
    profile: Option<Range<usize>>,
    is_in_icon: bool,
    /// Where the picture's bytes begin.
    data: usize,
}

const FILE_HEADER: usize = 14;
const MAX_SIDE: i32 = 0xFFFF;
/// A profile inside the file: LOGCOLORSPACE's PROFILE_EMBEDDED.
const EMBEDDED: u32 = 0x4D42_4544;

impl Header {
    fn read(bytes: &[u8], is_in_icon: bool) -> Result<Header, End> {
        const CUT: End = End::Incomplete;
        let bad = |why| Err(End::Corrupt(why));
        let start = if is_in_icon { 0 } else { FILE_HEADER };
        if !is_in_icon && bytes.len() >= FILE_HEADER && !bytes.starts_with(b"BM") {
            return bad("an array of bitmaps");
        }
        let stated = if is_in_icon {
            0
        } else {
            u32_at(bytes, 10).ok_or(CUT)?
        };
        let len = u32_at(bytes, start).ok_or(CUT)? as usize;
        let is_core = len == 12;
        let is_info = matches!(len, 40 | 52 | 56 | 108 | 124);
        // OS/2's second header, which may end behind any of its members.
        let is_os2 = !is_info && matches!(len, 16..=64) && (len % 4 == 0 || matches!(len, 42 | 46));
        if !is_core && !is_info && !is_os2 {
            return bad("a header of no known length");
        }
        let header = bytes.get(start..start + len).ok_or(CUT)?;
        let word = |at| u32_at(header, at).unwrap_or(0);
        let half = |at| u32::from(u16_at(header, at).unwrap_or(0));
        let mut kind = Kind::Indexed;
        // What stands between the header and the picture where nothing says where that is.
        let mut behind = 0;
        let (size, is_top_down, bits, method, used) = if is_core {
            let bits = half(10);
            if !matches!(bits, 1 | 4 | 8 | 24) {
                return bad("bits of a pixel");
            }
            ([half(4), half(6)], false, bits, 0, 0)
        } else {
            let [width, height] = [4, 8].map(|at| word(at).cast_signed());
            // One that is top down may have more rows.
            if width < 0 || width.max(height) > MAX_SIDE || height == i32::MIN {
                return bad("a size that is none");
            }
            let size = [width.unsigned_abs(), height.unsigned_abs()];
            (size, height < 0, half(14), word(16), word(32))
        };
        if size.contains(&0) || !crate::size_fits(size[0], size[1]) {
            return bad("a size Chrome does not decode");
        }
        match (method, bits) {
            (0, 1 | 2 | 4 | 8) => {}
            (0, 16) => kind = Kind::Fields(field::HIGH_COLOR),
            (0, 24 | 32) => kind = Kind::Fields(field::TRUE_COLOR),
            (1, 8) | (2, 4) => kind = Kind::Runs,
            (4, 24) if is_os2 => kind = Kind::Runs,
            (3 | 6, 16 | 32) => {
                let at = start + if is_os2 { len } else { 40 };
                let has_alpha = len >= 56 && !is_os2 || method == 6 && !is_os2;
                let mut fields = [Field::default(); 4];
                for (i, field) in fields[..if has_alpha { 4 } else { 3 }]
                    .iter_mut()
                    .enumerate()
                {
                    let mask = u32_at(bytes, at + 4 * i).ok_or(CUT)?;
                    match Field::of(mask).filter(|_| u64::from(mask) < 1 << bits) {
                        Some(of) => *field = of,
                        None => {
                            return bad("a mask of bits that are apart, or of none of the pixel");
                        }
                    }
                }
                kind = Kind::Fields(fields);
                if matches!(len, 40 | 108 | 124) {
                    behind += if method == 6 { 16 } else { 12 };
                }
            }
            _ => return bad("a compression that is not read"),
        }
        // The mask says that there is alpha, and the last byte of a pixel is it.
        if let (Kind::Fields(fields), 0, 32) = (&mut kind, method, bits)
            && (len >= 108 && word(52) != 0 || is_in_icon)
        {
            fields[3] = field::LAST_BYTE;
        }
        let mut colors = Colors::new();
        let has_table = match kind {
            Kind::Indexed => true,
            Kind::Runs => bits < 24,
            Kind::Fields(_) => false,
        };
        if has_table {
            let most = 1 << bits;
            let count = if used == 0 { most } else { used.min(most) };
            let at = start + len;
            let each = if is_core { 3 } else { 4 };
            behind = count as usize * each;
            colors = self::colors(bytes, at, count as usize, each).ok_or(CUT)?;
            colors.resize(256, [0; 3]);
        }
        let profile = (len == 124 && word(56) == EMBEDDED && word(112) != 0 && word(116) != 0)
            .then(|| {
                let at = start + word(112) as usize;
                at..at + word(116) as usize
            });
        if profile.as_ref().is_some_and(|at| at.end > bytes.len()) {
            return Err(CUT);
        }
        let (mut size, mut data) = (size, stated as usize);
        if is_in_icon {
            (size[1], data) = (size[1] / 2, len + behind);
        }
        Ok(Header {
            size,
            is_top_down,
            bits,
            kind,
            colors,
            profile,
            is_in_icon,
            data,
        })
    }

    fn has_alpha(&self) -> bool {
        matches!(self.kind, Kind::Fields([.., alpha]) if !alpha.is_none())
    }

    /// A colour of a run, or none of them, where a file's picture is black. Neither is seen in an icon.
    fn in_run(&self, color: [u8; 3]) -> [u8; 4] {
        let [red, green, blue] = color;
        [red, green, blue, if self.is_in_icon { 0 } else { 255 }]
    }

    fn first_of(&self, row: u32) -> usize {
        let row = if self.is_top_down {
            row
        } else {
            self.size[1] - 1 - row
        };
        row as usize
    }
}

pub struct Reader {
    bytes: Arc<[u8]>,
    is_in_icon: bool,
    of: Option<Header>,
    to_srgb: Option<Converter>,
    /// Where the next byte is, the row that is drawn in the file's order, its next pixel, and of runs how many rows are black at first.
    at: usize,
    row: u32,
    x: usize,
    begun: u32,
    /// The runs are over: what is left of the picture is black.
    is_over: bool,
}

impl Reader {
    /// `is_in_icon`: it is a bitmap inside an icon, all of whose bytes these are.
    pub fn new(bytes: Arc<[u8]>, is_in_icon: bool) -> Reader {
        Reader {
            bytes,
            is_in_icon,
            of: None,
            to_srgb: None,
            at: 0,
            row: 0,
            x: 0,
            begun: 0,
            is_over: false,
        }
    }

    pub fn open(&mut self) -> Poll<Result<Image, End>> {
        let of = match Header::read(&self.bytes, self.is_in_icon) {
            Ok(of) => of,
            Err(end) => return Poll::Ready(Err(end)),
        };
        let profile = of.profile.clone();
        self.to_srgb = profile.and_then(|at| Converter::new(&self.bytes[at], Samples::Rgb));
        self.at = of.data;
        let [width, height] = of.size;
        self.of = Some(of);
        Poll::Ready(Ok(Image {
            width,
            height,
            frames: 1,
            ..Image::default()
        }))
    }

    pub fn to_srgb(&self) -> &[Conversion] {
        self.to_srgb.as_ref().map_or(&[], |of| &of.0)
    }

    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let of = self.of.take().expect("an open reader");
        let end = loop {
            if *work == 0 {
                break Poll::Pending;
            }
            let done = match of.kind {
                Kind::Runs => self.runs(&of, work, rgba, stride),
                _ => self.draws_row(&of, work, rgba, stride),
            };
            if let Some(end) = done {
                break Poll::Ready(end);
            }
        };
        self.of = Some(of);
        end
    }

    /// Draws one row, and answers once there is none, or not all of it.
    fn draws_row(
        &mut self,
        of: &Header,
        work: &mut usize,
        rgba: &mut [u8],
        stride: usize,
    ) -> Option<End> {
        if self.row == of.size[1] {
            return Some(End::Done);
        }
        let len = row_len(of.bits, of.size[0]);
        let Some(row) = self.bytes.get(self.at..).and_then(|of| of.get(..len)) else {
            return Some(End::Incomplete);
        };
        let first = of.first_of(self.row) * stride;
        let to = &mut rgba[first..][..of.size[0] as usize * 4];
        *work = work.saturating_sub(len + to.len());
        let pixels = to.as_chunks_mut::<4>().0.iter_mut();
        match of.kind {
            Kind::Fields(fields) => {
                let is_opaque = !of.has_alpha();
                for (pixel, of) in pixels.zip(row.chunks(of.bits as usize / 8)) {
                    let of = field::pixel(of);
                    *pixel = fields.map(|field| field.value(of));
                    pixel[3] |= if is_opaque { 255 } else { 0 };
                }
            }
            _ => {
                let bits = of.bits as usize;
                for (x, pixel) in pixels.enumerate() {
                    *pixel = opaque(of.colors[index(row, bits, x)]);
                }
            }
        }
        (self.at, self.row) = (self.at + len, self.row + 1);
        None
    }

    /// Follows one of the runs, or makes a row black for them. A picture whose runs lead over its last row is whole.
    fn runs(
        &mut self,
        of: &Header,
        work: &mut usize,
        rgba: &mut [u8],
        stride: usize,
    ) -> Option<End> {
        let (width, height) = (of.size[0] as usize, of.size[1]);
        let row =
            |of_file: u32| of.first_of(of_file) * stride..of.first_of(of_file) * stride + width * 4;
        if self.begun < height && (self.is_over || self.begun <= self.row) {
            let black = rgba[row(self.begun)].as_chunks_mut::<4>().0;
            black.fill(of.in_run([0; 3]));
            *work = work.saturating_sub(width * 4);
            self.begun += 1;
            return None;
        }
        if self.is_over || self.row >= height {
            self.is_over = true;
            return (self.begun >= height).then_some(End::Done);
        }
        let to = &mut rgba[row(self.row)];
        let Some((len, drawn, does)) = self.run(of, to.as_chunks_mut::<4>().0) else {
            // It is not shown, as it is not whole.
            to.fill(0);
            return Some(End::Incomplete);
        };
        *work = work.saturating_sub(len + drawn * 4);
        self.at += len;
        match does {
            Does::Run => self.x += drawn,
            Does::EndsRow => (self.row, self.x) = (self.row + 1, 0),
            Does::Ends => self.is_over = true,
            Does::Goes(right, down) => (self.row, self.x) = (self.row + down, self.x + right),
        }
        None
    }

    /// The next of the runs: its bytes, its pixels, which are written where the row has them, and what it does.
    fn run(&self, of: &Header, row: &mut [[u8; 4]]) -> Option<(usize, usize, Does)> {
        let bytes = self.bytes.get(self.at..)?;
        let bits = of.bits as usize;
        let row = row.get_mut(self.x..).unwrap_or_default();
        let color = |from: &[u8], i: usize| match bits {
            24 => of.in_run([from[3 * i + 2], from[3 * i + 1], from[3 * i]]),
            _ => of.in_run(of.colors[index(from, bits, i)]),
        };
        let [first, second] = *bytes.first_chunk()?;
        Some(match (first, second) {
            (0, 0) => (2, 0, Does::EndsRow),
            (0, 1) => (2, 0, Does::Ends),
            (0, 2) => {
                let [right, down] = *bytes[2..].first_chunk()?;
                (4, 0, Does::Goes(right.into(), down.into()))
            }
            (0, count) => {
                let count = usize::from(count);
                let len = (count * bits).div_ceil(16) * 2;
                let from = bytes[2..].get(..len)?;
                row.iter_mut()
                    .take(count)
                    .enumerate()
                    .for_each(|(i, pixel)| *pixel = color(from, i));
                (2 + len, count, Does::Run)
            }
            (count, _) => {
                let len = bits.div_ceil(8);
                let from = bytes[1..].get(..len)?;
                // The two numbers of a byte take turns.
                let each = if bits == 4 { 2 } else { 1 };
                let pixels = row.iter_mut().take(count.into()).enumerate();
                pixels.for_each(|(i, pixel)| *pixel = color(from, i % each));
                (1 + len, count.into(), Does::Run)
            }
        })
    }
}

/// What one of the runs does.
enum Does {
    Run,
    EndsRow,
    Ends,
    /// It passes over pixels to the right, and rows.
    Goes(usize, u32),
}

fn opaque([red, green, blue]: [u8; 3]) -> [u8; 4] {
    [red, green, blue, 255]
}

/// The number of a row's pixel, the first in a byte's highest bits.
fn index(row: &[u8], bits: usize, x: usize) -> usize {
    let each = 8 / bits;
    let byte = usize::from(row[x / each]);
    byte >> (8 - bits - x % each * bits) & ((1 << bits) - 1)
}

/// Makes the pixels transparent that the mask of a bitmap inside an icon says, which stands behind as many colours and rows as its bits of a
/// pixel may have, whatever the header says of them. One of 32 bits has none.
pub fn mask(bytes: &[u8], [width, height]: [usize; 2], rgba: &mut [u8], stride: usize) {
    let (Some(len), Some(bits)) = (u32_at(bytes, 0), u16_at(bytes, 14)) else {
        return;
    };
    if bits == 32 {
        return;
    }
    let colors = if bits <= 8 { 4 << bits } else { 0 };
    let rows = row_len(bits.into(), width as u32) * height;
    let each = row_len(1, width as u32);
    let mask = bytes
        .get(len as usize + colors + rows..)
        .unwrap_or_default();
    for (y, row) in mask.chunks(each).take(height).enumerate() {
        let first = (height - 1 - y) * stride;
        let pixels = rgba[first..][..width * 4].as_chunks_mut::<4>().0;
        for (x, pixel) in pixels.iter_mut().enumerate().take(row.len() * 8) {
            if index(row, 1, x) == 1 {
                *pixel = [0; 4];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn as_chrome() {
        crate::as_chrome(include_str!("bmp/testdata/cases.txt"));
    }
}

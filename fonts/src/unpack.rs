//! WOFF File Format 1.0 and 2.0: a font as pages have it, made into the tables that OpenType has. What does not hold together is no font.

use crate::table::Bytes;
use apiclient_compression::brotli::dec::decode::{BrotliDecoderResult, brotli_decoder_decompress};
use apiclient_compression::zlib::contrib::optimizations::inflate::InflateState;

/// The most that the tables of a font may have together, as OTS has it, which Chrome 159 reads each font of a page with.
const MOST: usize = 30 * 1024 * 1024;

type Tag = [u8; 4];

/// WOFF 2.0 §4.1 Table directory format: the tags that a number stands for.
const KNOWN: &[u8] = b"cmapheadhheahmtxmaxpnameOS/2postcvt fpgmglyflocaprepCFF VORGEBDTEBLCgasphdmxkernLTSHPCLTVDMXvheavmtxBASEGDEFGPOSGSUB\
EBSCJSTFMATHCBDTCBLCCOLRCPALSVG sbixacntavarbdatblocbslncvarfdscfeatfmtxfvargvarhstyjustlcarmortmorxopbdproptrakZapfSilfGlatGlocFeatSill";

/// The font's own bytes, where it is packed.
pub fn unpacked(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes.get(..4)? {
        b"wOFF" => first(Bytes(bytes)),
        b"wOF2" => second(Bytes(bytes)),
        _ => None,
    }
}

/// OpenType 1.9.1 "Organization of an OpenType Font": the tables behind their directory, in the order of their tags.
fn whole(flavor: u32, mut tables: Vec<(Tag, Vec<u8>)>) -> Option<Vec<u8>> {
    tables.sort_by_key(|table| table.0);
    let count = u16::try_from(tables.len()).ok()?;
    let mut to = flavor.to_be_bytes().to_vec();
    to.extend(count.to_be_bytes());
    // What a search in the directory would go by, which nobody here does.
    to.extend([0; 6]);
    let mut at = 12 + 16 * tables.len();
    for (tag, table) in &tables {
        to.extend(tag);
        to.extend([0; 4]);
        to.extend(u32::try_from(at).ok()?.to_be_bytes());
        to.extend(u32::try_from(table.len()).ok()?.to_be_bytes());
        at += table.len().next_multiple_of(4);
    }
    for (_, table) in tables {
        to.extend(&table);
        to.resize(to.len().next_multiple_of(4), 0);
    }
    Some(to)
}

/// WOFF 1.0 §6 Font Data Tables: each table deflated by itself.
fn first(all: Bytes<'_>) -> Option<Vec<u8>> {
    let mut tables = Vec::new();
    let mut size = 0;
    for i in 0..usize::from(all.u16(12)?) {
        let row = all.from(44 + 20 * i)?;
        let [from, packed, length] = [4, 8, 12].map(|at| row.u32(at).map(|v| v as usize));
        let (from, packed, length) = (from?, packed?, length?);
        let bytes = all.0.get(from..from.checked_add(packed)?)?;
        size += length;
        if packed > length || size > MOST {
            return None;
        }
        let table = match packed == length {
            true => bytes.to_vec(),
            false => {
                let mut table = vec![0; length];
                let mut inflate = InflateState::new(15).ok()?;
                let (mut input, mut room) = (bytes, &mut table[..]);
                while !room.is_empty() {
                    let left = room.len();
                    inflate.inflate(&mut input, &mut room);
                    if room.len() == left {
                        return None;
                    }
                }
                table
            }
        };
        tables.push((*row.0.first_chunk()?, table));
    }
    whole(all.u32(4)?, tables)
}

/// Bytes that are read one behind the other.
struct Stream<'a>(&'a [u8]);

impl<'a> Stream<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (own, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(own)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|own| own[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|own| u16::from_be_bytes([own[0], own[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        Bytes(self.take(4)?).u32(0)
    }

    /// WOFF 2.0 §3.1 Data types: UIntBase128.
    fn base_128(&mut self) -> Option<usize> {
        let mut all: u32 = 0;
        for i in 0..5 {
            let byte = self.u8()?;
            if i == 0 && byte == 0x80 || all & 0xFE00_0000 != 0 {
                return None;
            }
            all = all << 7 | u32::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                return Some(all as usize);
            }
        }
        None
    }

    /// WOFF 2.0 §3.1 Data types: 255UInt16.
    fn short(&mut self) -> Option<u16> {
        Some(match self.u8()? {
            253 => self.u16()?,
            254 => u16::from(self.u8()?) + 506,
            255 => u16::from(self.u8()?) + 253,
            code => code.into(),
        })
    }
}

struct Row {
    tag: Tag,
    is_transformed: bool,
    /// How much of the stream it has.
    length: usize,
}

/// WOFF 2.0 §5 Compressed data format: all tables in one compressed stream.
///
/// Residual. Not covered: a collection of fonts, which no page's address can choose one of. The next diff builds: the directory of a
/// collection. Absence shows as: a text in such a font that is written in the next family.
fn second(all: Bytes<'_>) -> Option<Vec<u8>> {
    let flavor = all.u32(4)?;
    let (count, packed) = (usize::from(all.u16(12)?), all.u32(20)? as usize);
    let mut directory = Stream(all.0.get(48..)?);
    let mut rows: Vec<Row> = Vec::new();
    let mut size = 0;
    for _ in 0..count {
        let flags = directory.u8()?;
        let tag: Tag = match flags & 0x3F {
            63 => *directory.take(4)?.first_chunk()?,
            known => *KNOWN.get(4 * usize::from(known)..)?.first_chunk()?,
        };
        let version = flags >> 6;
        // §4.1: of these two 3 is the version of a table that stands as it is.
        let is_transformed = match matches!(&tag, b"glyf" | b"loca") {
            true => version != 3,
            false => version != 0,
        };
        let own = directory.base_128()?;
        let length = match is_transformed {
            true => directory.base_128()?,
            false => own,
        };
        size += length;
        if size > MOST || rows.iter().any(|row| row.tag == tag) {
            return None;
        }
        rows.push(Row {
            tag,
            is_transformed,
            length,
        });
    }
    let mut bytes = vec![0; size];
    let (result, made) = brotli_decoder_decompress(directory.take(packed)?, &mut bytes);
    if result != BrotliDecoderResult::Success || made != size {
        return None;
    }
    let mut stream = Stream(&bytes);
    let mut found = Vec::new();
    for row in rows {
        found.push((stream.take(row.length)?, row));
    }
    let get = |tag: &Tag| found.iter().find(|(_, row)| row.tag == *tag);
    let glyphs = match get(b"glyf") {
        Some((bytes, row)) if row.is_transformed => Some(glyphs(bytes)?),
        _ => None,
    };
    let mut tables = Vec::new();
    for (bytes, row) in &found {
        let table = match (&row.tag, &glyphs) {
            (b"glyf", Some(glyphs)) => glyphs.table.clone(),
            (b"loca", Some(glyphs)) => glyphs.places.iter().flat_map(|v| v.to_be_bytes()).collect(),
            (b"head", Some(_)) => {
                // Its places are of 32 bits here.
                let mut head = bytes.to_vec();
                head.get_mut(50..52)?.copy_from_slice(&[0, 1]);
                head
            }
            (b"hmtx", glyphs) if row.is_transformed => {
                let count = Bytes(get(b"hhea")?.0).u16(34)?;
                widths(bytes, count.into(), glyphs.as_ref()?)?
            }
            _ if row.is_transformed => return None,
            _ => bytes.to_vec(),
        };
        tables.push((row.tag, table));
    }
    whole(flavor, tables)
}

struct Glyphs {
    table: Vec<u8>,
    /// Where each begins, and the end of the last.
    places: Vec<u32>,
    /// The left side of each.
    sides: Vec<i16>,
}

/// §5.1 Transformed glyf table format. Points are written in full, which `glyf` may have as well.
fn glyphs(bytes: &[u8]) -> Option<Glyphs> {
    let mut head = Stream(bytes);
    head.u16()?;
    let options = head.u16()?;
    let count = usize::from(head.u16()?);
    head.u16()?;
    let mut sizes = [0; 7];
    for size in &mut sizes {
        *size = head.u32()? as usize;
    }
    let mut part = |i: usize| head.take(sizes[i]).map(Stream);
    let (mut contours, mut points) = (part(0)?, part(1)?);
    let (mut flags, mut places) = (part(2)?, part(3)?);
    let (mut composites, mut boxes, mut programs) = (part(4)?, part(5)?, part(6)?);
    let has_box = boxes.take(count.div_ceil(32) * 4)?;
    let overlaps = match options & 1 {
        0 => &[][..],
        _ => head.take(count.div_ceil(8))?,
    };
    let is_set = |bits: &[u8], i: usize| bits.get(i / 8).is_some_and(|v| v & 0x80 >> (i % 8) != 0);
    let mut made = Glyphs {
        table: Vec::new(),
        places: vec![0],
        sides: Vec::new(),
    };
    for glyph in 0..count {
        let to = &mut made.table;
        let start = to.len();
        let contour_count = contours.u16()?;
        let own = is_set(has_box, glyph);
        match contour_count {
            0 if own => return None,
            0 => {}
            0xFFFF => {
                if !own {
                    return None;
                }
                to.extend([0xFF; 2]);
                to.extend(boxes.take(8)?);
                let mut has_program = false;
                loop {
                    let from = composites.0;
                    let (flags, _) = (composites.u16()?, composites.u16()?);
                    let mut size = if flags & 1 != 0 { 4 } else { 2 };
                    size += match () {
                        () if flags & 0x8 != 0 => 2,
                        () if flags & 0x40 != 0 => 4,
                        () if flags & 0x80 != 0 => 8,
                        () => 0,
                    };
                    composites.take(size)?;
                    to.extend(&from[..size + 4]);
                    has_program |= flags & 0x100 != 0;
                    if flags & 0x20 == 0 {
                        break;
                    }
                }
                if has_program {
                    let size = places.short()?;
                    to.extend(size.to_be_bytes());
                    to.extend(programs.take(size.into())?);
                }
            }
            contour_count => {
                let mut ends = Vec::new();
                let mut whole = 0u16;
                for _ in 0..contour_count {
                    whole = whole.checked_add(points.short()?)?;
                    ends.push(whole.checked_sub(1)?);
                }
                let mut path: Vec<(bool, [i16; 2])> = Vec::with_capacity(whole.into());
                for _ in 0..whole {
                    path.push(point(flags.u8()?, &mut places)?);
                }
                let size = places.short()?;
                let program = programs.take(size.into())?;
                to.extend(contour_count.to_be_bytes());
                match own {
                    true => to.extend(boxes.take(8)?),
                    false => to.extend(around(&path).iter().flat_map(|v| v.to_be_bytes())),
                }
                to.extend(ends.iter().flat_map(|v| v.to_be_bytes()));
                to.extend(size.to_be_bytes());
                to.extend(program);
                for (i, (is_on, _)) in path.iter().enumerate() {
                    let overlaps = i == 0 && is_set(overlaps, glyph);
                    to.push(u8::from(*is_on) | u8::from(overlaps) << 6);
                }
                for axis in 0..2 {
                    to.extend(path.iter().flat_map(|(_, by)| by[axis].to_be_bytes()));
                }
            }
        }
        to.resize(to.len().next_multiple_of(4), 0);
        if to.len() > MOST {
            return None;
        }
        let side = Bytes(&to[start..]).i16(2).unwrap_or(0);
        made.places.push(to.len() as u32);
        made.sides.push(side);
    }
    Some(made)
}

/// §5.2 Decoding of variable-length X and Y coordinates: whether the point is on the curve, and how far it is from the one before.
fn point(flag: u8, places: &mut Stream<'_>) -> Option<(bool, [i16; 2])> {
    let code = i32::from(flag & 0x7F);
    let mut next = || places.u8().map(i32::from);
    let signed = |bit: i32, v: i32| if code & bit != 0 { v } else { -v };
    let by = match code {
        0..10 => [0, signed(1, ((code & 14) << 7) + next()?)],
        10..20 => [signed(1, (((code - 10) & 14) << 7) + next()?), 0],
        20..84 => {
            let (high, low) = (code - 20, next()?);
            [
                signed(1, 1 + (high & 0x30) + (low >> 4)),
                signed(2, 1 + ((high & 0x0C) << 2) + (low & 0x0F)),
            ]
        }
        84..120 => {
            let high = code - 84;
            let x = 1 + ((high / 12) << 8) + next()?;
            let y = 1 + (((high % 12) >> 2) << 8) + next()?;
            [signed(1, x), signed(2, y)]
        }
        120..124 => {
            let (one, two, three) = (next()?, next()?, next()?);
            [
                signed(1, (one << 4) + (two >> 4)),
                signed(2, ((two & 0x0F) << 8) + three),
            ]
        }
        _ => {
            let x = (next()? << 8) + next()?;
            let y = (next()? << 8) + next()?;
            [signed(1, x), signed(2, y)]
        }
    };
    Some((flag & 0x80 == 0, by.map(|v| v as i16)))
}

/// The least rectangle around the points: its left, lower, right and upper side.
fn around(path: &[(bool, [i16; 2])]) -> [i16; 4] {
    let mut at = [0i16; 2];
    let mut sides: Option<[i16; 4]> = None;
    for (_, by) in path {
        at = [at[0].wrapping_add(by[0]), at[1].wrapping_add(by[1])];
        let old = sides.unwrap_or([at[0], at[1], at[0], at[1]]);
        sides = Some([
            old[0].min(at[0]),
            old[1].min(at[1]),
            old[2].max(at[0]),
            old[3].max(at[1]),
        ]);
    }
    sides.unwrap_or_default()
}

/// §5.4 Transformed hmtx table format: the left sides that are left out are those of the glyphs' own boxes.
fn widths(bytes: &[u8], count: usize, glyphs: &Glyphs) -> Option<Vec<u8>> {
    let mut stream = Stream(bytes);
    let flags = stream.u8()?;
    if flags & 3 == 0 || flags & !3 != 0 || count > glyphs.sides.len() {
        return None;
    }
    let widths = Bytes(stream.take(2 * count)?);
    let mut sides = Vec::new();
    for (i, side) in glyphs.sides.iter().enumerate() {
        let is_left_out = flags & if i < count { 1 } else { 2 } != 0;
        sides.push(match is_left_out {
            true => *side,
            false => stream.u16()?.cast_signed(),
        });
    }
    let mut table = Vec::new();
    for (i, side) in sides.into_iter().enumerate() {
        if i < count {
            table.extend(widths.u16(2 * i)?.to_be_bytes());
        }
        table.extend(side.to_be_bytes());
    }
    Some(table)
}

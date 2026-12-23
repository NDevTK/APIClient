//! What a font file states about itself: the tables of an sfnt that name it, say how it looks and which characters it has
//! (OpenType's name, OS/2, head, maxp, fvar, cmap and the bitmap tables' headers), read as fontconfig reads them through FreeType
//! (fcfreetype.c). It runs in the font process alone. The file is a stranger's: each read is checked against the file, and what does
//! not hold together is as absent as in a file without it.
//!
//! Named residual. Not covered: Type 1, PCF, WOFF and data-fork suitcase files, which are no font here, and the Unicode characters
//! FreeType makes of glyph names where an sfnt has no Unicode cmap. Next diff builds: a reader of Type 1's font dictionary beside
//! this one, once the engine draws its glyphs. Absence shows as: `skipped` in the visit's @FONTTABLE record.

use std::fs::File;

use crate::coverage::Coverage;
use crate::face::{FontFace, Instance, postscript_of};
use crate::languages::Orthographies;
use crate::text::fold;

/// Where a font's bytes are read from.
pub trait Source {
    /// Fills `b` from `at`; false where the source has fewer bytes.
    fn read_at(&self, at: u64, b: &mut [u8]) -> bool;
}

impl Source for File {
    #[cfg(unix)]
    fn read_at(&self, at: u64, b: &mut [u8]) -> bool {
        std::os::unix::fs::FileExt::read_exact_at(self, b, at).is_ok()
    }
    #[cfg(windows)]
    fn read_at(&self, mut at: u64, mut b: &mut [u8]) -> bool {
        while !b.is_empty() {
            match std::os::windows::fs::FileExt::seek_read(self, b, at) {
                Ok(n) if n > 0 => {
                    at += n as u64;
                    b = &mut b[n..];
                }
                _ => return false,
            }
        }
        true
    }
}

impl Source for [u8] {
    fn read_at(&self, at: u64, b: &mut [u8]) -> bool {
        let from = usize::try_from(at).ok().and_then(|at| self.get(at..));
        let from = from.and_then(|rest| rest.get(..b.len()));
        from.map(|from| b.copy_from_slice(from)).is_some()
    }
}

/// The most bytes read of one table: a cmap of a group for every character there is. A name table's offsets reach a megabyte.
const TABLE_MAX: u32 = 16 << 20;
/// The most sizes read of a bitmap font.
const STRIKES_MAX: usize = 256;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(*b.get(at..)?.first_chunk()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*b.get(at..)?.first_chunk()?))
}

/// A 16.16 number.
fn fixed_at(b: &[u8], at: usize) -> Option<f64> {
    u32_at(b, at).map(|v| f64::from(v as i32) / 65536.0)
}

/// One font's table directory.
struct Font<'a, S: Source + ?Sized> {
    source: &'a S,
    /// Each table's tag, offset and length.
    tables: Vec<([u8; 4], u32, u32)>,
}

impl<S: Source + ?Sized> Font<'_, S> {
    fn has(&self, tag: &[u8; 4]) -> bool {
        self.tables.iter().any(|t| t.0 == *tag && t.2 > 0)
    }

    /// The table's bytes, no more than `most` of them.
    fn table(&self, tag: &[u8; 4], most: u32) -> Option<Vec<u8>> {
        let &(_, at, len) = self.tables.iter().find(|t| t.0 == *tag && t.2 > 0)?;
        let mut b = vec![0; len.min(most).min(TABLE_MAX) as usize];
        self.source.read_at(at.into(), &mut b).then_some(b)
    }
}

/// The fonts in `source`, none where it is no sfnt this reads.
pub fn read<S: Source + ?Sized>(source: &S, orthographies: &Orthographies) -> Vec<FontFace> {
    let mut head = [0; 12];
    if !source.read_at(0, &mut head) {
        return Vec::new();
    }
    if &head[..4] != b"ttcf" {
        return font(source, 0, 0, orthographies).into_iter().collect();
    }
    let count = u32_at(&head, 8).expect("twelve bytes").min(1 << 16) as usize;
    let mut offsets = vec![0; 4 * count];
    if !source.read_at(12, &mut offsets) {
        return Vec::new();
    }
    (0..count)
        .filter_map(|i| {
            let at = u32_at(&offsets, 4 * i)?;
            font(source, at, u16::try_from(i).ok()?, orthographies)
        })
        .collect()
}

fn font<S: Source + ?Sized>(
    source: &S,
    at: u32,
    place: u16,
    orthographies: &Orthographies,
) -> Option<FontFace> {
    let mut head = [0; 12];
    source.read_at(at.into(), &mut head).then_some(())?;
    let kinds = [[0, 1, 0, 0], [0, 2, 0, 0], *b"true", *b"OTTO"];
    kinds.contains(head.first_chunk()?).then_some(())?;
    let mut rows = vec![0; 16 * usize::from(u16_at(&head, 4)?)];
    source
        .read_at(u64::from(at) + 12, &mut rows)
        .then_some(())?;
    let font = Font {
        source,
        tables: rows
            .chunks_exact(16)
            .map(|r| {
                let tag = *r.first_chunk().expect("sixteen bytes");
                let n = |at| u32_at(r, at).expect("sixteen bytes");
                (tag, n(8), n(12))
            })
            .collect(),
    };
    let cff = font.has(b"CFF ") || font.has(b"CFF2");
    let outline = cff || font.has(b"glyf");
    let strikes = if font.has(b"CBLC") { b"CBLC" } else { b"EBLC" };
    let color = font.has(b"CBLC") || font.has(b"sbix") || (font.has(b"COLR") && font.has(b"CPAL"));
    let pixel_sizes = match outline {
        true => Vec::new(),
        false => strike_sizes(&font, strikes),
    };
    if !outline && pixel_sizes.is_empty() {
        return None;
    }
    let os2 = Os2::read(&font.table(b"OS/2", 100).unwrap_or_default());
    let head = font.table(b"head", 54).unwrap_or_default();
    let glyphs = font.table(b"maxp", 6).and_then(|b| u16_at(&b, 4))?;
    let (coverage, symbol) = font
        .table(b"cmap", TABLE_MAX)
        .and_then(|b| characters(&b, glyphs.into()))
        .unwrap_or_default();
    let names = font.table(b"name", TABLE_MAX).unwrap_or_default();
    let names = Names::read(&names);
    let axes = font.table(b"fvar", TABLE_MAX).and_then(|b| Axes::read(&b));
    let looks = Looks {
        weight: os2.as_ref().map(|o| f64::from(o.weight)),
        width: os2.as_ref().and_then(|o| {
            let classes = [50.0, 63.0, 75.0, 87.0, 100.0, 113.0, 125.0, 150.0, 200.0];
            let class = usize::from(o.width).checked_sub(1)?;
            classes.get(class).copied()
        }),
        size: os2.as_ref().and_then(|o| o.size),
        // OS/2's fsSelection says how an outline font looks, and head's macStyle where there is none.
        italic: match &os2 {
            Some(o) if outline => o.selection & (1 << 9 | 1) != 0,
            _ => u16_at(&head, 44).is_some_and(|s| s & 2 != 0),
        },
        bold: match &os2 {
            Some(o) if outline => o.selection & (1 << 5) != 0,
            _ => u16_at(&head, 44).is_some_and(|s| s & 1 != 0),
        },
    };
    Some(FontFace {
        place,
        // Symbol fonts cover no language, though their characters are doubled over Latin's.
        languages: match symbol {
            true => Default::default(),
            false => orthographies.covered_by(&coverage, os2.as_ref().map_or(0, |o| o.code_pages)),
        },
        coverage,
        foundry: os2.map(|o| o.vendor).unwrap_or_default(),
        revision: u32_at(&head, 4).unwrap_or(0) as i32,
        outline,
        cff,
        color,
        symbol,
        pixel_sizes,
        instances: instances(&names, axes.as_ref(), &looks),
    })
}

/// The heights in pixels of a bitmap font's sizes: `strikes` or sbix's.
fn strike_sizes<S: Source + ?Sized>(font: &Font<'_, S>, strikes: &[u8; 4]) -> Vec<f64> {
    if let Some(b) = font.table(strikes, 8 + 48 * STRIKES_MAX as u32) {
        let count = u32_at(&b, 4).unwrap_or(0) as usize;
        let sizes = b.get(8..).unwrap_or_default().chunks_exact(48).take(count);
        return sizes.map(|s| f64::from(s[45])).collect();
    }
    let Some(&(_, at, _)) = font.tables.iter().find(|t| &t.0 == b"sbix") else {
        return Vec::new();
    };
    let b = font
        .table(b"sbix", 8 + 4 * STRIKES_MAX as u32)
        .unwrap_or_default();
    let count = u32_at(&b, 4).unwrap_or(0) as usize;
    let offsets = b.get(8..).unwrap_or_default().chunks_exact(4).take(count);
    offsets
        .filter_map(|o| {
            let mut ppem = [0; 2];
            let strike = u64::from(at) + u64::from(u32_at(o, 0)?);
            font.source.read_at(strike, &mut ppem).then_some(())?;
            Some(f64::from(u16::from_be_bytes(ppem)))
        })
        .collect()
}

/// OpenType's OS/2 table.
struct Os2 {
    weight: u16,
    width: u16,
    selection: u16,
    vendor: String,
    code_pages: u32,
    /// The points it is drawn for, of version 5.
    size: Option<(f64, f64)>,
}

impl Os2 {
    fn read(b: &[u8]) -> Option<Os2> {
        let version = u16_at(b, 0).filter(|v| *v != 0xffff)?;
        let vendor = b.get(58..62)?;
        let vendor = vendor.split(|c| *c == 0).next().unwrap_or_default();
        let points = |at| u16_at(b, at).map(|v| f64::from(v) / 20.0);
        Some(Os2 {
            weight: u16_at(b, 4)?,
            width: u16_at(b, 6)?,
            selection: u16_at(b, 62)?,
            vendor: match version {
                0 => String::new(),
                _ => vendor.iter().map(|&c| char::from(c)).collect(),
            },
            code_pages: match version {
                0 => 0,
                _ => u32_at(b, 78)?,
            },
            size: match version {
                0..5 => None,
                _ => points(96).zip(points(98)),
            },
        })
    }
}

/// fcfreetype.c's fcMacRomanNonASCIIToUnicode, from Apple's ROMAN.TXT.
const MAC_ROMAN: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";

const APPLE: u16 = 0;
const MAC: u16 = 1;
const ISO: u16 = 2;
const MICROSOFT: u16 = 3;

/// A name of OpenType's name table.
struct Name<'a> {
    platform: u16,
    encoding: u16,
    language: u16,
    id: u16,
    bytes: &'a [u8],
}

impl Name<'_> {
    /// FcSfntNameLanguage: whether it is an English name.
    fn is_english(&self) -> bool {
        match self.platform {
            MAC => self.language == 0 && !(self.encoding == 0 && self.looks_japanese()),
            MICROSOFT => self.language & 0x3ff == 9,
            _ => false,
        }
    }

    /// FcLooksLikeSJIS: whether more than a third of the bytes are past ASCII.
    fn looks_japanese(&self) -> bool {
        let high = self.bytes.iter().filter(|b| **b >= 0x80).count();
        high * 2 > self.bytes.len() - high
    }

    /// FcSfntNameTranscode, of a fontconfig built without iconv as Linux systems ship it, which takes a name in an East Asian
    /// encoding for UTF-16. Its blanks at both ends are cut; None for a name of nothing.
    fn text(&self) -> Option<String> {
        let utf16 = || -> Option<String> {
            let units = self.bytes.chunks(2).map(|u| match u {
                [a, b] => Some(u16::from_be_bytes([*a, *b])),
                _ => None,
            });
            String::from_utf16(&units.collect::<Option<Vec<_>>>()?).ok()
        };
        let latin1 = || Some(self.bytes.iter().map(|&b| char::from(b)).collect());
        let mac_roman = || {
            let high = |b: u8| MAC_ROMAN.chars().nth(usize::from(b) - 128);
            let chars = self.bytes.iter().map(|&b| match b {
                0..128 => Some(char::from(b)),
                _ => high(b),
            });
            chars.collect()
        };
        let text: String = match (self.platform, self.encoding) {
            (APPLE, _) | (MICROSOFT, 0..=6 | 10) | (ISO, 1) => utf16(),
            (MAC, 0) => match self.language {
                0 if self.looks_japanese() => utf16(),
                // Language ids of Microsoft's, which some fonts state here.
                11 | 0x411 => utf16(),
                0x409 => latin1(),
                0x100.. => None,
                _ => mac_roman(),
            },
            (MAC, 1) => utf16(),
            (ISO, 0 | 2) => latin1(),
            _ => None,
        }?;
        let text = text.split('\0').next()?.trim_matches(' ');
        (!text.is_empty()).then(|| text.to_owned())
    }
}

struct Names<'a>(Vec<Name<'a>>);

/// The name ids read (OpenType "Name IDs").
const FAMILY: u16 = 1;
const SUBFAMILY: u16 = 2;
const FULL_NAME: u16 = 4;
const POSTSCRIPT: u16 = 6;
const TYPOGRAPHIC_FAMILY: u16 = 16;
const TYPOGRAPHIC_SUBFAMILY: u16 = 17;
const MAC_FULL_NAME: u16 = 18;
const WWS_FAMILY: u16 = 21;
const WWS_SUBFAMILY: u16 = 22;
const VARIATIONS_PREFIX: u16 = 25;

/// Texts found under one kind of name, each once whatever its case and blanks, and the first English one's place.
#[derive(Default)]
struct Found {
    all: Vec<String>,
    folded: Vec<String>,
    english: Option<usize>,
}

impl Found {
    fn add(&mut self, text: String, english: bool) {
        let folded = fold(&text).replace(' ', "");
        if self.folded.contains(&folded) {
            return;
        }
        if english && self.english.is_none() {
            self.english = Some(self.all.len());
        }
        self.all.push(text);
        self.folded.push(folded);
    }

    fn english(&self) -> Option<&str> {
        self.all.get(self.english.unwrap_or(0)).map(String::as_str)
    }
}

impl<'a> Names<'a> {
    fn read(b: &'a [u8]) -> Names<'a> {
        let count = u16_at(b, 2).unwrap_or(0);
        let texts = usize::from(u16_at(b, 4).unwrap_or(0));
        let name = |i: u16| -> Option<Name<'a>> {
            let row = b.get(6 + 12 * usize::from(i)..)?;
            let n = |at| u16_at(row, at);
            let from = texts + usize::from(n(10)?);
            Some(Name {
                platform: n(0)?,
                encoding: n(2)?,
                language: n(4)?,
                id: n(6)?,
                bytes: b.get(from..from + usize::from(n(8)?))?,
            })
        };
        let mut all: Vec<Name> = (0..count)
            .filter_map(name)
            .filter(|n| !n.bytes.is_empty())
            .collect();
        // name_mapping_cmp: of one platform, id and encoding, the American English one first.
        all.sort_by_key(|n| {
            let english = matches!((n.platform, n.language), (MAC, 0) | (MICROSOFT, 0x409));
            (n.platform, n.id, n.encoding, !english, n.language)
        });
        Names(all)
    }

    /// The names under `ids`, each platform's in turn as fontconfig prefers them.
    fn found(&self, ids: &[u16]) -> Found {
        let mut found = Found::default();
        for platform in [MICROSOFT, APPLE, MAC, ISO] {
            for id in ids {
                for n in &self.0 {
                    if n.platform != platform || n.id != *id {
                        continue;
                    }
                    if let Some(text) = n.text() {
                        found.add(text, n.is_english());
                    }
                }
            }
        }
        found
    }

    /// FreeType's sfnt_get_name_id, get_win_string and get_apple_string: the ASCII of a name's American English, Windows' and
    /// then the Macintosh's, whose characters `has` takes. One it does not is passed over, or where `strict` is no name.
    fn ascii(&self, id: u16, strict: bool, has: impl Fn(char) -> bool) -> Option<String> {
        let of = |platform, encodings: &[u16], language, wide| {
            let n = self.0.iter().rev().find(|n| {
                n.id == id
                    && n.platform == platform
                    && encodings.contains(&n.encoding)
                    && n.language == language
            })?;
            let mut out = String::new();
            for unit in n.bytes.chunks_exact(if wide { 2 } else { 1 }) {
                let (high, low) = if wide {
                    (unit[0], unit[1])
                } else {
                    (0, unit[0])
                };
                let c = char::from(low);
                if high == 0 && has(c) {
                    out.push(c);
                } else if strict {
                    return None;
                }
            }
            (!out.is_empty()).then_some(out)
        };
        of(MICROSOFT, &[0, 1], 0x409, true).or_else(|| of(MAC, &[0], 0, false))
    }
}

/// FreeType's sfnt_is_postscript.
fn is_postscript(c: char) -> bool {
    c.is_ascii_graphic() && !"()<>[]{}/%".contains(c)
}

/// A variable font's axes and named instances (OpenType's fvar table).
struct Axes {
    /// Each axis' tag and default.
    axes: Vec<([u8; 4], f64)>,
    /// Each instance's subfamily name id and its place on each axis.
    instances: Vec<(u16, Vec<f64>)>,
}

impl Axes {
    fn read(b: &[u8]) -> Option<Axes> {
        let n = |at| u16_at(b, at).map(usize::from);
        let (from, axes, axis, instances, instance) = (n(4)?, n(8)?, n(10)?, n(12)?, n(14)?);
        if axis != 20 || axes == 0 || instance < 4 * axes + 4 {
            return None;
        }
        let axis_at = |i: usize| -> Option<([u8; 4], f64)> {
            let row = b.get(from + axis * i..)?;
            Some((*row.first_chunk()?, fixed_at(row, 8)?))
        };
        let instance_at = |i: usize| {
            let row = b
                .get(from + axis * axes + instance * i..)?
                .get(..instance)?;
            let at = |a| fixed_at(row, 4 + 4 * a);
            Some((u16_at(row, 0)?, (0..axes).map(at).collect::<Option<_>>()?))
        };
        Some(Axes {
            axes: (0..axes).map(axis_at).collect::<Option<_>>()?,
            instances: (0..instances).map(instance_at).collect::<Option<_>>()?,
        })
    }
}

/// The shortest decimal that is the 16.16 number `v` (FreeType's fixed2float).
fn decimal(v: f64) -> String {
    let fixed = |v: f64| (v * 65536.0).round();
    let texts = (0..5).map(|digits| format!("{v:.digits$}"));
    let is_it = |s: &String| s.parse().is_ok_and(|read: f64| fixed(read) == fixed(v));
    let mut texts = texts.filter(is_it);
    texts.next().unwrap_or_else(|| format!("{v:.5}"))
}

/// How the font looks by its tables; None where they do not say.
struct Looks {
    weight: Option<f64>,
    width: Option<f64>,
    size: Option<(f64, f64)>,
    italic: bool,
    bold: bool,
}

/// fcweight.c's map: OpenType's weights and fontconfig's, linear between two.
const WEIGHTS: [(f64, f64); 13] = [
    (0.0, 0.0),
    (100.0, 0.0),
    (200.0, 40.0),
    (300.0, 50.0),
    (350.0, 55.0),
    (380.0, 75.0),
    (400.0, 80.0),
    (500.0, 100.0),
    (600.0, 180.0),
    (700.0, 200.0),
    (800.0, 205.0),
    (900.0, 210.0),
    (1000.0, 215.0),
];

/// FcWeightFromOpenTypeDouble.
fn weight_of(opentype: f64) -> Option<f64> {
    let w = opentype.min(1000.0);
    WEIGHTS.windows(2).find_map(|pair| {
        let [(a, x), (b, y)] = pair else {
            unreachable!("windows of two")
        };
        (*a <= w && w <= *b).then(|| x + (w - a) * (y - x) / (b - a))
    })
}

/// The words of a style's name that say how it looks, the first that is there: fcfreetype.c's weightConsts, whose `<ultra` is a
/// word of its own, widthConsts and slantConsts.
const WEIGHT_WORDS: [(&str, f64); 23] = [
    ("thin", 0.0),
    ("extralight", 40.0),
    ("ultralight", 40.0),
    ("demilight", 55.0),
    ("semilight", 55.0),
    ("light", 50.0),
    ("book", 75.0),
    ("regular", 80.0),
    ("normal", 80.0),
    ("medium", 100.0),
    ("demibold", 180.0),
    ("demi", 180.0),
    ("semibold", 180.0),
    ("extrabold", 205.0),
    ("superbold", 205.0),
    ("ultrabold", 205.0),
    ("bold", 200.0),
    ("ultrablack", 215.0),
    ("superblack", 215.0),
    ("extrablack", 215.0),
    ("<ultra", 205.0),
    ("black", 210.0),
    ("heavy", 210.0),
];
const WIDTH_WORDS: [(&str, f64); 10] = [
    ("ultracondensed", 50.0),
    ("extracondensed", 63.0),
    ("semicondensed", 87.0),
    ("condensed", 75.0),
    ("normal", 100.0),
    ("semiexpanded", 113.0),
    ("extraexpanded", 150.0),
    ("ultraexpanded", 200.0),
    ("expanded", 125.0),
    ("extended", 125.0),
];
const SLANT_WORDS: [(&str, f64); 3] = [("italic", 100.0), ("kursiv", 100.0), ("oblique", 110.0)];
const DECORATIVE_WORDS: [(&str, f64); 6] = [
    ("shadow", 1.0),
    ("caps", 1.0),
    ("antiqua", 1.0),
    ("romansc", 1.0),
    ("embosed", 1.0),
    ("dunhill", 1.0),
];

/// FcStringContainsConst over each style in turn.
fn said_by(styles: &[String], words: &[(&str, f64)]) -> Option<f64> {
    styles.iter().find_map(|style| {
        let folded = fold(style);
        let tight = folded.replace(' ', "");
        words
            .iter()
            .find(|(word, _)| match word.strip_prefix('<') {
                Some(word) => folded
                    .split(|c: char| c.is_ascii() && !c.is_ascii_alphanumeric())
                    .any(|w| w == word),
                None => tight.contains(word),
            })
            .map(|w| w.1)
    })
}

/// The default instance, and each named one that is another place on the axes. Fontconfig makes a pattern of a variable font's whole
/// range as well, which stands behind the default instance for every pattern that does not ask for `variable`, and none here does.
fn instances(names: &Names, axes: Option<&Axes>, looks: &Looks) -> Vec<Instance> {
    let mut all = vec![instance(names, looks, axes, None)];
    let Some(axes) = axes else {
        return all;
    };
    for i in 0..axes.instances.len().min(0x7fff) {
        let at = &axes.instances[i].1;
        if at.iter().zip(&axes.axes).any(|(at, axis)| *at != axis.1) {
            all.push(instance(names, looks, Some(axes), Some(i)));
        }
    }
    all
}

/// One instance: the default, or the named one at `named`. Its weight and width are the font's own, taken as far as its place on
/// the axis is from the axis' default.
fn instance(names: &Names, looks: &Looks, axes: Option<&Axes>, named: Option<usize>) -> Instance {
    let named = named.map(|i| {
        let axes = axes.expect("a named instance has axes");
        (i, axes, &axes.instances[i])
    });
    let on = |tag: &[u8; 4]| {
        let axis = axes?.axes.iter().position(|a| a.0 == *tag)?;
        let default = axes?.axes[axis].1;
        Some((named.map_or(default, |(_, _, row)| row.1[axis]), default))
    };
    let times = |tag| match on(tag) {
        Some((at, default)) if default != 0.0 => at / default,
        _ => 1.0,
    };
    let families = names.found(&[WWS_FAMILY, TYPOGRAPHIC_FAMILY, FAMILY]);
    let mut full_names = match named {
        Some(_) => names.found(&[MAC_FULL_NAME]),
        None => names.found(&[MAC_FULL_NAME, FULL_NAME]),
    };
    let mut styles = match named {
        Some((_, _, row)) => names.found(&[row.0]),
        None => names.found(&[WWS_SUBFAMILY, TYPOGRAPHIC_SUBFAMILY, SUBFAMILY]),
    };
    if styles.all.is_empty() {
        styles.add("Regular".to_owned(), true);
    }
    let family = families.english().unwrap_or_default();
    if full_names.all.is_empty() && !families.all.is_empty() {
        let style = styles.english().expect("a style");
        full_names.add(format!("{family} {style}"), true);
    }
    let postscript = match named {
        None => names.ascii(POSTSCRIPT, true, is_postscript),
        // sfnt_get_var_ps_name, of an instance set by its place as fontconfig sets it: the axes it is off the default of.
        Some((_, axes, row)) => {
            let word = |id| names.ascii(id, false, |c| c.is_ascii_alphanumeric());
            let prefix = [VARIATIONS_PREFIX, TYPOGRAPHIC_FAMILY, FAMILY]
                .into_iter()
                .find_map(word);
            let off = axes.axes.iter().zip(&row.1).filter(|(a, at)| a.1 != **at);
            prefix.map(|prefix| {
                off.fold(prefix, |name, ((tag, _), at)| {
                    let tag = tag.iter().map(|&c| char::from(c));
                    let tag: String = tag.filter(char::is_ascii_alphanumeric).collect();
                    format!("{name}_{}{tag}", decimal(*at))
                })
            })
        }
    };
    let styles = styles.all;
    let weight = looks.weight.and_then(|w| weight_of(w * times(b"wght")));
    let width = looks.width.map(|w| w * times(b"wdth"));
    let slant = said_by(&styles, &SLANT_WORDS);
    Instance {
        number: named.map_or(0, |(i, ..)| i as u16 + 1),
        weight: weight
            .or_else(|| said_by(&styles, &WEIGHT_WORDS))
            .unwrap_or(if looks.bold { 200.0 } else { 100.0 }),
        width: width
            .or_else(|| said_by(&styles, &WIDTH_WORDS))
            .unwrap_or(100.0),
        slant: slant.unwrap_or(if looks.italic { 100.0 } else { 0.0 }) as i32,
        size: on(b"opsz").map(|(at, _)| (at, at)).or(looks.size),
        decorative: said_by(&styles, &DECORATIVE_WORDS).is_some(),
        postscript: postscript.unwrap_or_else(|| postscript_of(family)),
        families: families.all,
        full_names: full_names.all,
        styles,
    }
}

/// The characters the font has a glyph for, of `glyphs` glyphs, and whether they are a symbol font's. The cmap subtable is
/// FreeType's choice (find_unicode_charmap): the last one of all of Unicode, else the last of its first plane, else a symbol one,
/// whose characters are Latin's too, 0xf000 lower. Control characters are left out: a page draws none, and fontconfig counts
/// one only where its glyph has an outline.
fn characters(b: &[u8], glyphs: u32) -> Option<(Coverage, bool)> {
    let count = usize::from(u16_at(b, 2)?);
    let subtables = || {
        (0..count).rev().filter_map(|i| {
            let row = b.get(4 + 8 * i..)?;
            let at = u32_at(row, 4)? as usize;
            Some((u16_at(row, 0)?, u16_at(row, 2)?, b.get(at..)?))
        })
    };
    let read = |of: &dyn Fn(u16, u16) -> bool| {
        subtables()
            .filter(|(platform, encoding, _)| of(*platform, *encoding))
            .find_map(|(.., table)| subtable(table, glyphs))
    };
    let whole = |p, e| matches!((p, e), (MICROSOFT, 10) | (APPLE, 4));
    let plane = |p, e| matches!((p, e), (MICROSOFT, 1) | (ISO, 1)) || (p == APPLE && e != 5);
    let controls = Coverage::of(vec![(0, 0x1f)]);
    if let Some(all) = read(&whole).or_else(|| read(&plane)) {
        return Some((all.without(&controls), false));
    }
    let own = read(&|p, e| (p, e) == (MICROSOFT, 0))?;
    let doubled = own.ranges().iter().filter_map(|&(a, b)| {
        let (a, b) = (a.max(0xf000), b.min(0xf0ff));
        (a <= b).then(|| (a - 0xf000, b - 0xf000))
    });
    let doubled = Coverage::of(doubled.collect());
    Some((own.with(&doubled).without(&controls), true))
}

/// The characters of a cmap subtable of one of the formats Unicode is stated in; None for another or a broken one.
fn subtable(b: &[u8], glyphs: u32) -> Option<Coverage> {
    use crate::coverage::LAST;
    let has = |glyph: u32| glyph != 0 && glyph < glyphs;
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    let mut add = |c: u32| match ranges.last_mut() {
        Some(last) if last.1 + 1 == c => last.1 = c,
        _ => ranges.push((c, c)),
    };
    match u16_at(b, 0)? {
        0 => {
            for (c, &glyph) in b.get(6..262)?.iter().enumerate() {
                if has(glyph.into()) {
                    add(c as u32);
                }
            }
        }
        4 => {
            let segments = usize::from(u16_at(b, 6)?) / 2;
            let row = |of: usize, i: usize| {
                // The end codes, two bytes of padding, and then the start codes, the deltas and the offsets.
                let pad = if of > 0 { 2 } else { 0 };
                let at = 14 + 2 * segments * of + pad + 2 * i;
                u16_at(b, at).map(|v| (v, at))
            };
            let mut next = 0;
            for i in 0..segments {
                let (end, start) = (u32::from(row(0, i)?.0), u32::from(row(1, i)?.0));
                let (delta, (offset, at)) = (row(2, i)?.0, row(3, i)?);
                // Segments are in order, so none is read twice.
                for c in start.max(next)..=end {
                    let glyph = match offset {
                        0 => c as u16,
                        0xffff => break,
                        _ => {
                            let of = at + usize::from(offset) + 2 * (c - start) as usize;
                            match u16_at(b, of) {
                                Some(0) => continue,
                                Some(glyph) => glyph,
                                None => break,
                            }
                        }
                    };
                    if has(glyph.wrapping_add(delta).into()) {
                        add(c);
                    }
                }
                next = next.max(end + 1);
            }
        }
        6 => {
            let first = u32::from(u16_at(b, 6)?);
            for i in 0..u32::from(u16_at(b, 8)?) {
                if has(u16_at(b, 10 + 2 * i as usize)?.into()) {
                    add(first + i);
                }
            }
        }
        10 => {
            let (first, count) = (u32_at(b, 12)?, u32_at(b, 16)?);
            for i in 0..count {
                let glyph = u16_at(b, 20 + 2 * i as usize)?;
                match first.checked_add(i).filter(|c| *c <= LAST) {
                    Some(c) if has(glyph.into()) => add(c),
                    Some(_) => {}
                    None => break,
                }
            }
        }
        format @ (12 | 13) => {
            let count = u32_at(b, 12)? as usize;
            for group in b.get(16..)?.chunks_exact(12).take(count) {
                let n = |at| u32_at(group, at);
                let (mut start, mut end, mut glyph) = (n(0)?, n(4)?.min(LAST), n(8)?);
                if start > end {
                    continue;
                }
                if format == 13 {
                    if has(glyph) {
                        ranges.push((start, end));
                    }
                    continue;
                }
                if glyph == 0 {
                    (start, glyph) = (start + 1, 1);
                }
                let left = glyphs.saturating_sub(glyph);
                end = end.min(start.saturating_add(left).saturating_sub(1));
                if left > 0 && start <= end {
                    ranges.push((start, end));
                }
            }
        }
        _ => return None,
    }
    Some(Coverage::of(ranges))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::languages::{LangSet, Near};

    fn be(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    }

    /// A cmap of one subtable for `platform` and `encoding`.
    fn cmap(platform: u16, encoding: u16, table: &[u8]) -> Vec<u8> {
        [&be(&[0, 1, platform, encoding, 0, 12]), table].concat()
    }

    /// Format 4 over `segments` of (start, end, delta), and its closing one.
    fn format4(segments: &[(u16, u16, u16)]) -> Vec<u8> {
        let all: Vec<_> = segments
            .iter()
            .copied()
            .chain([(0xffff, 0xffff, 1)])
            .collect();
        let of = |f: &dyn Fn(&(u16, u16, u16)) -> u16| all.iter().map(f).collect::<Vec<_>>();
        let head = [4, 0, 0, 2 * all.len() as u16, 0, 0, 0];
        let parts = [
            &head[..],
            &of(&|s| s.1),
            &[0],
            &of(&|s| s.0),
            &of(&|s| s.2),
            &of(&|_| 0),
        ];
        be(&parts.concat())
    }

    fn names(rows: &[(u16, u16, u16, u16, &str)]) -> Vec<u8> {
        let mut table = be(&[0, rows.len() as u16, 6 + 12 * rows.len() as u16]);
        let mut texts = Vec::new();
        for (platform, encoding, language, id, text) in rows {
            let bytes = match platform {
                1 => text.bytes().collect(),
                _ => be(&text.encode_utf16().collect::<Vec<_>>()),
            };
            let (len, at) = (bytes.len() as u16, texts.len() as u16);
            table.extend(be(&[*platform, *encoding, *language, *id, len, at]));
            texts.extend(bytes);
        }
        [table, texts].concat()
    }

    /// An outline font of `extra` tables besides the ones every font has.
    fn sfnt(extra: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut os2 = vec![0; 96];
        os2[1] = 1;
        os2[4..8].copy_from_slice(&be(&[700, 3]));
        os2[58..62].copy_from_slice(b"TEST");
        let mut tables = vec![
            (b"OS/2", os2),
            (b"glyf", vec![0; 4]),
            (
                b"head",
                [vec![0; 4], be(&[1, 0x8000]), vec![0; 46]].concat(),
            ),
            (b"maxp", be(&[1, 0, 200])),
        ];
        tables.extend(extra.iter().cloned());
        let mut head = be(&[1, 0, tables.len() as u16, 0, 0, 0]);
        let mut body = Vec::new();
        for (tag, b) in tables {
            let at = 12 + 16 * (extra.len() + 4) + body.len();
            head.extend_from_slice(tag);
            for v in [0, at as u32, b.len() as u32] {
                head.extend_from_slice(&v.to_be_bytes());
            }
            body.extend(b);
        }
        [head, body].concat()
    }

    fn a_font() -> Vec<u8> {
        let fixed = |v: u16| be(&[v, 0]);
        let axis = [
            b"wght".to_vec(),
            fixed(100),
            fixed(400),
            fixed(900),
            vec![0; 4],
        ]
        .concat();
        let at = |name: u16, v: u16| [be(&[name, 0]), fixed(v)].concat();
        let fvar = [
            be(&[1, 0, 16, 2, 1, 20, 3, 8]),
            axis,
            at(300, 100),
            at(301, 400),
            at(302, 900),
        ]
        .concat();
        sfnt(&[
            (
                b"cmap",
                cmap(
                    3,
                    1,
                    &format4(&[
                        (0x20, 0x7e, 0u16.wrapping_sub(0x1f)),
                        (0xa0, 0xff, 0u16.wrapping_sub(0x3f)),
                    ]),
                ),
            ),
            (
                b"name",
                names(&[
                    (1, 0, 0, 1, "Old Test"),
                    (3, 1, 0x409, 1, " Test Bold "),
                    (3, 1, 0x411, 16, "テスト"),
                    (3, 1, 0x409, 16, "Test"),
                    (3, 1, 0x409, 17, "Bold Italic"),
                    (3, 1, 0x409, 6, "Test-Bold"),
                    (3, 1, 0x409, 300, "Thin"),
                    (3, 1, 0x409, 302, "Black"),
                ]),
            ),
            (b"fvar", fvar),
        ])
    }

    fn one(b: &[u8]) -> FontFace {
        let mut all = read(b, &Orthographies::read());
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    #[test]
    fn a_font_says_what_it_is() {
        let f = one(&a_font());
        assert_eq!(f.coverage.ranges(), [(0x20, 0x7e), (0xa0, 0xff)]);
        assert_eq!(LangSet::of_rows(f.languages).near("en"), Near::Equal);
        assert_eq!((f.foundry.as_str(), f.revision), ("TEST", 0x1_8000));
        assert!(f.outline && !f.cff && !f.color && !f.symbol);
        let i = &f.instances[0];
        assert_eq!(i.families, ["Test", "テスト", "Test Bold", "Old Test"]);
        assert_eq!(i.styles, ["Bold Italic"]);
        assert_eq!(i.full_names, ["Test Bold Italic"]);
        assert_eq!(i.postscript, "Test-Bold");
        assert_eq!((i.weight, i.width, i.slant), (200.0, 75.0, 100));
        // The instance at the axis' default is the font itself.
        let named: Vec<_> = f.instances[1..]
            .iter()
            .map(|i| {
                (
                    i.number,
                    i.styles[0].as_str(),
                    i.postscript.as_str(),
                    i.weight,
                )
            })
            .collect();
        assert_eq!(
            named,
            [
                (1, "Thin", "Test_100wght", 30.0),
                (3, "Black", "Test_900wght", 215.0)
            ]
        );
    }

    #[test]
    fn cmaps() {
        let read = |table: Vec<u8>| characters(&table, 100).expect("a cmap");
        // A symbol font's characters are Latin's too.
        let (chars, symbol) = read(cmap(
            3,
            0,
            &format4(&[(0xf020, 0xf030, 0u16.wrapping_sub(0xf01f))]),
        ));
        assert!(symbol);
        assert_eq!(chars.ranges(), [(0x20, 0x30), (0xf020, 0xf030)]);
        // Glyph 0 and glyphs past the last are none.
        let groups = |format: u16, rows: &[[u32; 3]]| {
            let mut t = be(&[format, 0, 0, 0, 0, 0, 0, rows.len() as u16]);
            t.extend(rows.iter().flatten().flat_map(|v| v.to_be_bytes()));
            cmap(3, 10, &t)
        };
        let (chars, _) = read(groups(
            12,
            &[[0x40, 0x4f, 0], [0x1f600, 0x1f6ff, 90], [0x90, 0x80, 1]],
        ));
        assert_eq!(chars.ranges(), [(0x41, 0x4f), (0x1f600, 0x1f609)]);
        let (chars, _) = read(groups(13, &[[0x40, u32::MAX, 5], [0x20, 0x21, 0]]));
        assert_eq!(chars.ranges(), [(0x40, 0x10_ffff)]);
        let trimmed = be(&[6, 0, 0, 0x30, 3, 1, 0, 2]);
        assert_eq!(
            read(cmap(0, 3, &trimmed)).0.ranges(),
            [(0x30, 0x30), (0x32, 0x32)]
        );
    }

    #[test]
    fn a_collection() {
        let font = a_font();
        // Its tables' offsets are from the file's start, so one font stands twice.
        let mut b = [b"ttcf".to_vec(), be(&[1, 0, 0, 2]), vec![0; 8]].concat();
        let at = b.len() as u32;
        for i in 0..2 {
            b[12 + 4 * i..16 + 4 * i].copy_from_slice(&at.to_be_bytes());
        }
        let mut font = font;
        for row in 0..7 {
            let offset = 12 + 16 * row + 8;
            let was = u32_at(&font, offset).expect("a row");
            font[offset..offset + 4].copy_from_slice(&(was + at).to_be_bytes());
        }
        b.extend(font);
        let all = read(b.as_slice(), &Orthographies::read());
        assert_eq!(all.iter().map(|f| f.place).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(all[0].instances, all[1].instances);
    }

    /// Every byte of a font made each of a few others, and every shorter font: read or refused, and its record of the form.
    #[test]
    fn a_font_is_input() {
        let good = a_font();
        let o = Orthographies::read();
        let check = |b: &[u8]| {
            let faces = read(b, &o);
            let record = crate::face::write(&faces);
            assert_eq!(crate::face::read(&record), Some(faces));
        };
        for n in 0..good.len() {
            check(&good[..n]);
        }
        for at in 0..good.len() {
            for v in [0, 1, 0x7f, 0x80, 0xff] {
                let mut b = good.clone();
                b[at] = v;
                check(&b);
            }
        }
    }
}

//! OpenType 1.9.1 "OpenType Layout Common Table Formats": which lookups of GSUB and GPOS a script asks for, and which glyphs they are about.

use crate::table::Bytes;

/// The number of a glyph in a coverage table: "Coverage table".
pub fn covered(table: Bytes<'_>, glyph: u16) -> Option<usize> {
    let ranges = match table.u16(0)? {
        1 => false,
        2 => true,
        _ => return None,
    };
    let (mut low, mut high) = (0, usize::from(table.u16(2)?));
    while low < high {
        let middle = usize::midpoint(low, high);
        let at = 4 + if ranges { 6 } else { 2 } * middle;
        let start = table.u16(at)?;
        let end = if ranges { table.u16(at + 2)? } else { start };
        if glyph < start {
            high = middle;
        } else if glyph > end {
            low = middle + 1;
        } else if ranges {
            return Some(usize::from(table.u16(at + 4)?) + usize::from(glyph - start));
        } else {
            return Some(middle);
        }
    }
    None
}

/// "Class definition table": 0 for a glyph that it does not name.
pub fn class(table: Bytes<'_>, glyph: u16) -> u16 {
    let of = || match table.u16(0)? {
        1 => {
            let at = glyph.checked_sub(table.u16(2)?)?;
            (at < table.u16(4)?).then_some(())?;
            table.u16(6 + 2 * usize::from(at))
        }
        2 => {
            let (mut low, mut high) = (0, usize::from(table.u16(2)?));
            while low < high {
                let middle = usize::midpoint(low, high);
                let at = 4 + 6 * middle;
                if glyph < table.u16(at)? {
                    high = middle;
                } else if glyph > table.u16(at + 2)? {
                    low = middle + 1;
                } else {
                    return table.u16(at + 4);
                }
            }
            None
        }
        _ => None,
    };
    of().unwrap_or(0)
}

/// A set of glyphs that may hold more than were put into it, by which most lookups are passed over for most texts.
#[derive(Clone, Copy, Default, Debug)]
pub struct Digest([u64; 3]);

impl Digest {
    const SHIFTS: [u32; 3] = [0, 4, 9];

    pub fn add(&mut self, glyph: u16) {
        self.add_range(glyph, glyph);
    }

    pub fn add_range(&mut self, first: u16, last: u16) {
        for (bits, shift) in self.0.iter_mut().zip(Digest::SHIFTS) {
            let (first, last) = (u32::from(first) >> shift, u32::from(last) >> shift);
            *bits |= match last.saturating_sub(first) {
                64.. => u64::MAX,
                more => (u64::MAX >> (63 - more.min(63))).rotate_left(first & 63),
            };
        }
    }

    fn add_covered(&mut self, table: Bytes<'_>) -> Option<()> {
        let count = usize::from(table.u16(2)?);
        for i in 0..count {
            match table.u16(0)? {
                1 => self.add(table.u16(4 + 2 * i)?),
                2 => self.add_range(table.u16(4 + 6 * i)?, table.u16(6 + 6 * i)?),
                _ => return None,
            }
        }
        Some(())
    }

    pub fn may_have(&self, glyph: u16) -> bool {
        let glyph = u32::from(glyph);
        let has = |(bits, shift): (&u64, u32)| bits >> (glyph >> shift & 63) & 1 != 0;
        self.0.iter().zip(Digest::SHIFTS).all(has)
    }

    pub fn may_meet(&self, other: &Digest) -> bool {
        self.0.iter().zip(other.0).all(|(a, b)| a & b != 0)
    }
}

/// The bits of a LookupFlag, with the number of a mark filtering set in the upper half.
pub mod flag {
    pub const FROM_RIGHT: u32 = 1;
    /// Those that pass over glyphs of a class, which `props` has at the same places.
    pub const IGNORES: u32 = 0xE;
    pub const IGNORES_MARKS: u32 = 8;
    pub const HAS_SET: u32 = 0x10;
    pub const ATTACHES: u32 = 0xFF00;
}

/// "Lookup table".
#[derive(Clone, Debug)]
pub struct Lookup {
    pub kind: u16,
    pub flags: u32,
    /// Where each subtable begins in the table.
    pub subtables: Box<[usize]>,
    /// The glyphs that it may begin at.
    pub digest: Digest,
}

/// Which of the two tables a lookup is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of {
    Gsub,
    Gpos,
}

impl Of {
    pub const BOTH: [Of; 2] = [Of::Gsub, Of::Gpos];

    pub fn tag(self) -> &'static [u8; 4] {
        match self {
            Of::Gsub => b"GSUB",
            Of::Gpos => b"GPOS",
        }
    }

    /// The type of a subtable that is an offset to another one: 7 of GSUB, 9 of GPOS.
    fn extension(self) -> u16 {
        match self {
            Of::Gsub => 7,
            Of::Gpos => 9,
        }
    }

    /// The types of "Contextual" and "Chained contexts" lookups.
    pub fn contexts(self) -> [u16; 2] {
        match self {
            Of::Gsub => [5, 6],
            Of::Gpos => [7, 8],
        }
    }
}

/// All lookups of a table, none for one that does not hold together.
pub fn lookups(table: Bytes<'_>, of: Of) -> Box<[Option<Lookup>]> {
    let read = || {
        let list = table.at_u16(8)?;
        let lookup = |i: usize| lookup(table, of, list.at_u16(2 + 2 * i)?);
        Some((0..usize::from(list.u16(0)?)).map(lookup).collect())
    };
    read().unwrap_or_default()
}

fn lookup(whole: Bytes<'_>, of: Of, table: Bytes<'_>) -> Option<Lookup> {
    let (mut kind, flags, count) = (table.u16(0)?, table.u16(2)?, usize::from(table.u16(4)?));
    let set = match u32::from(flags) & flag::HAS_SET {
        0 => 0,
        _ => table.u16(6 + 2 * count)?,
    };
    let is_extension = kind == of.extension();
    let mut subtables = Vec::with_capacity(count);
    let mut digest = Digest::default();
    for i in 0..count {
        let Some(mut subtable) = table.at_u16(6 + 2 * i) else {
            continue;
        };
        if is_extension {
            let Some(to) = subtable.at_u32(4) else {
                continue;
            };
            kind = subtable.u16(2)?;
            subtable = to;
        }
        let covers = match (kind == of.contexts()[0], kind == of.contexts()[1]) {
            (true, _) if subtable.u16(0) == Some(3) => subtable.at_u16(6),
            (_, true) if subtable.u16(0) == Some(3) => {
                let before = usize::from(subtable.u16(2)?);
                subtable.at_u16(6 + 2 * before)
            }
            _ => subtable.at_u16(2),
        };
        if covers
            .and_then(|covers| digest.add_covered(covers))
            .is_some()
        {
            subtables.push(whole.0.len() - subtable.0.len());
        }
    }
    Some(Lookup {
        kind,
        flags: u32::from(flags) | u32::from(set) << 16,
        subtables: subtables.into(),
        digest,
    })
}

/// The features of one script and language of a table.
#[derive(Clone, Default, Debug)]
pub struct Features {
    /// The tag of the script that was taken, if one was.
    pub script: Option<[u8; 4]>,
    /// "Required feature", by its number.
    pub required: Option<u16>,
    /// Those of the language system by their tags, each with its number.
    pub own: Vec<([u8; 4], u16)>,
}

/// "ScriptList table" and "LangSys table": the default language of the first script that is there, or else of the one that stands for all.
///
/// Residual. Not covered: another language than the default one, which no style has yet. The next diff builds: the language systems, by the
/// tags of a language. Absence shows as: a Serbian italic text with Russian forms.
pub fn features(table: Bytes<'_>, scripts: &[[u8; 4]]) -> Features {
    let mut features = Features::default();
    let list = table.at_u16(4).unwrap_or_default();
    let count = usize::from(list.u16(0).unwrap_or(0));
    let tag = |i: usize| list.part(2 + 6 * i, 4).map(|tag| tag.0);
    let place = |of: &[u8; 4]| (0..count).find(|i| tag(*i) == Some(of));
    let others = [*b"DFLT", *b"dflt", *b"latn"];
    let mut all = scripts.iter().chain(&others);
    let Some((script, at)) = all.find_map(|script| Some((*script, place(script)?))) else {
        return features;
    };
    features.script = Some(script);
    let read = |features: &mut Features| {
        let language = list.at_u16(6 + 6 * at)?.at_u16(0)?;
        let required = language.u16(2)?;
        features.required = (required != 0xFFFF).then_some(required);
        for i in 0..usize::from(language.u16(4)?) {
            let number = language.u16(6 + 2 * i)?;
            if let Some(tag) = name(table, number) {
                features.own.push((tag, number));
            }
        }
        Some(())
    };
    read(&mut features);
    features
}

/// The tag of a feature by its number.
pub fn name(table: Bytes<'_>, number: u16) -> Option<[u8; 4]> {
    let list = table.at_u16(6)?;
    (number < list.u16(0)?).then_some(())?;
    list.from(2 + 6 * usize::from(number))?
        .0
        .first_chunk()
        .copied()
}

/// "Feature table": the numbers of its lookups, at a place of a variable font.
pub fn of_feature(table: Bytes<'_>, number: u16, place: &[i16]) -> Vec<u16> {
    let read = || {
        let own = || {
            table
                .at_u16(6)?
                .at_u16(2 + 6 * usize::from(number) + 4)
                .filter(|_| name(table, number).is_some())
        };
        let feature = varied(table, number, place).or_else(own)?;
        let count = usize::from(feature.u16(2)?);
        let all = (0..count).map_while(|i| feature.u16(4 + 2 * i));
        Some(all.collect())
    };
    read().unwrap_or_default()
}

/// "FeatureVariations table": the feature that stands for this one at a place.
fn varied<'a>(table: Bytes<'a>, number: u16, place: &[i16]) -> Option<Bytes<'a>> {
    (table.u16(2)? >= 1 && !place.is_empty()).then_some(())?;
    let all = table.at_u32(10)?;
    let holds = |set: Option<Bytes<'_>>| {
        let Some(set) = set else {
            return Some(true);
        };
        for i in 0..usize::from(set.u16(0)?) {
            let condition = set.at_u32(2 + 4 * i)?;
            let axis = usize::from(condition.u16(2)?);
            let at = place.get(axis).copied().unwrap_or(0);
            let within = condition.i16(4)? <= at && at <= condition.i16(6)?;
            if condition.u16(0)? != 1 || !within {
                return Some(false);
            }
        }
        Some(true)
    };
    let row = (0..all.u32(4)? as usize).find(|i| {
        let at = 8 + 8 * i;
        all.u32(at).is_some() && holds(all.at_u32(at)) == Some(true)
    })?;
    let to = all.at_u32(12 + 8 * row)?;
    let count = usize::from(to.u16(4)?);
    let at = (0..count).find(|i| to.u16(6 + 6 * i) == Some(number))?;
    to.at_u32(8 + 6 * at)
}

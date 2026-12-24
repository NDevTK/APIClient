//! The distance between two glyphs that stand beside each other: the feature `kern` of OpenType 1.9.1 GPOS, lookup type 2, or the table
//! `kern` of a font that has none there.
//!
//! Residual. Not covered: the lookup flags that pass over marks, and the lookups that no feature `kern` names. The next diff that builds
//! GPOS takes this file's place. Absence shows as: two letters with an accent between them that stand as if there were none.

use crate::Shaped;
use crate::table::{Bytes, Tables};

/// Where in `GPOS` the subtables of pairs are, lookup by lookup.
#[derive(Clone, Default, Debug)]
pub struct Kerning {
    lookups: Vec<Vec<usize>>,
    /// Where in `kern` the pairs begin and how many there are, for a font without the feature.
    pairs: Option<(usize, usize)>,
}

impl Kerning {
    pub fn read(tables: &Tables) -> Kerning {
        let gpos = tables.get(b"GPOS");
        let lookups = lookups(gpos).unwrap_or_default();
        let pairs = lookups.is_empty().then(|| old_pairs(tables.get(b"kern")));
        Kerning {
            lookups,
            pairs: pairs.flatten(),
        }
    }

    /// Moves the glyphs of a text, each by what it is beside.
    pub fn apply(&self, tables: &Tables, shaped: &mut Shaped, scale: f32) {
        let gpos = tables.get(b"GPOS");
        for lookup in &self.lookups {
            let mut at = 0;
            while at + 1 < shaped.glyphs.len() {
                let pair = [shaped.glyphs[at].glyph, shaped.glyphs[at + 1].glyph];
                shaped.work += 1;
                let mut found = lookup
                    .iter()
                    .filter_map(|table| pair_of(gpos.from(*table)?, pair));
                let Some((first, has_second)) = found.next() else {
                    at += 1;
                    continue;
                };
                if first != 0 {
                    shaped.glyphs[at].advance[0] += f32::from(first) * scale;
                    shaped.glyphs[at + 1].is_safe_to_break = false;
                }
                at += if has_second { 2 } else { 1 };
            }
        }
        if let Some((start, count)) = self.pairs {
            let table = tables.get(b"kern").from(start).unwrap_or_default();
            for at in 1..shaped.glyphs.len() {
                shaped.work += 1;
                let pair = [shaped.glyphs[at - 1].glyph, shaped.glyphs[at].glyph];
                let value = old_pair(table, count, pair).unwrap_or(0);
                if value != 0 {
                    shaped.glyphs[at - 1].advance[0] += f32::from(value) * scale;
                    shaped.glyphs[at].is_safe_to_break = false;
                }
            }
        }
    }
}

/// The subtables of pairs of the lookups that `kern` names, for the script Latin or the font's default one.
fn lookups(gpos: Bytes<'_>) -> Option<Vec<Vec<usize>>> {
    let (scripts, features, all) = (gpos.at_u16(4)?, gpos.at_u16(6)?, gpos.at_u16(8)?);
    let record = |tag: &[u8; 4]| {
        let count = usize::from(scripts.u16(0)?);
        let at = (0..count).map(|i| 2 + 6 * i);
        let mut at = at.filter(|at| scripts.0.get(*at..*at + 4) == Some(tag));
        scripts.at_u16(at.next()? + 4)
    };
    let script = record(b"latn").or_else(|| record(b"DFLT"))?;
    let language = script.at_u16(0)?;
    let count = usize::from(language.u16(4)?);
    let mut numbers = Vec::new();
    for i in 0..count {
        let at = 2 + 6 * usize::from(language.u16(6 + 2 * i)?);
        if features.0.get(at..at + 4) == Some(b"kern") {
            let feature = features.at_u16(at + 4)?;
            let count = usize::from(feature.u16(2)?);
            numbers.extend((0..count).filter_map(|i| feature.u16(4 + 2 * i)));
        }
    }
    numbers.sort_unstable();
    numbers.dedup();
    let place = |bytes: Bytes<'_>| gpos.0.len() - bytes.0.len();
    let tables = |number: u16| {
        let lookup = all.at_u16(2 + 2 * usize::from(number))?;
        let (kind, count) = (lookup.u16(0)?, usize::from(lookup.u16(4)?));
        let subtables = (0..count).filter_map(|i| lookup.at_u16(6 + 2 * i));
        let subtables = subtables.filter_map(|table| match kind {
            2 => Some(table),
            // Lookup type 9: Positioning extension.
            9 if table.u16(2)? == 2 => table.at_u32(4),
            _ => None,
        });
        Some(subtables.map(place).collect::<Vec<usize>>())
    };
    let found = numbers.into_iter().filter_map(tables);
    Some(found.filter(|tables| !tables.is_empty()).collect())
}

/// The number of a glyph in a coverage table: OpenType 1.9.1 "Coverage table".
fn covered(table: Bytes<'_>, glyph: u16) -> Option<usize> {
    let ranges = table.u16(0)? == 2;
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

/// OpenType 1.9.1 "Class definition table": 0 for a glyph that it does not name.
fn class(table: Bytes<'_>, glyph: u16) -> u16 {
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

/// How much further the first of the pair goes, and whether the subtable says something of the second: lookup type 2, Pair adjustment
/// positioning. None where the subtable is about other glyphs.
fn pair_of(table: Bytes<'_>, [first, second]: [u16; 2]) -> Option<(i16, bool)> {
    let row = covered(table.at_u16(2)?, first)?;
    let formats = [table.u16(4)?, table.u16(6)?];
    let [size, other] = formats.map(|format| 2 * format.count_ones() as usize);
    // The advance stands behind the placements that are there.
    let advance = |record: Bytes<'_>, at: usize| {
        let has = formats[0] & 4 != 0;
        let at = at + 2 * (formats[0] & 3).count_ones() as usize;
        if has { record.i16(at) } else { Some(0) }
    };
    match table.u16(0)? {
        1 => {
            let set = table.at_u16(10 + 2 * row)?;
            let wide = 2 + size + other;
            let (mut low, mut high) = (0, usize::from(set.u16(0)?));
            while low < high {
                let middle = usize::midpoint(low, high);
                let at = 2 + wide * middle;
                match set.u16(at)?.cmp(&second) {
                    std::cmp::Ordering::Less => low = middle + 1,
                    std::cmp::Ordering::Greater => high = middle,
                    std::cmp::Ordering::Equal => {
                        return Some((advance(set, at + 2)?, formats[1] != 0));
                    }
                }
            }
            None
        }
        2 => {
            let of = |at: usize, glyph: u16| table.at_u16(at).map_or(0, |of| class(of, glyph));
            let (row, column) = (of(8, first), of(10, second));
            let counts = [table.u16(12)?, table.u16(14)?];
            (row < counts[0] && column < counts[1]).then_some(())?;
            let at = usize::from(row) * usize::from(counts[1]) + usize::from(column);
            Some((advance(table, 16 + at * (size + other))?, formats[1] != 0))
        }
        _ => None,
    }
}

/// The pairs of the first horizontal subtable of format 0: OpenType 1.9.1 kern.
fn old_pairs(kern: Bytes<'_>) -> Option<(usize, usize)> {
    (kern.u16(0)? == 0).then_some(())?;
    let mut at = 4;
    for _ in 0..kern.u16(2)? {
        let (len, coverage) = (usize::from(kern.u16(at + 2)?), kern.u16(at + 4)?);
        if coverage & 0xFF07 == 1 {
            return Some((at + 14, usize::from(kern.u16(at + 6)?)));
        }
        at += len.max(6);
    }
    None
}

fn old_pair(table: Bytes<'_>, count: usize, [first, second]: [u16; 2]) -> Option<i16> {
    let wanted = u32::from(first) << 16 | u32::from(second);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = usize::midpoint(low, high);
        match table.u32(6 * middle)?.cmp(&wanted) {
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
            std::cmp::Ordering::Equal => return table.i16(6 * middle + 4),
        }
    }
    None
}

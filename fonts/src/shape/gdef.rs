//! OpenType 1.9.1 GDEF: what a glyph is, and which marks a lookup looks at.

use super::buffer::{Info, props};
use super::layout::{class, covered, flag};
use crate::table::{Bytes, Tables};

pub struct Gdef<'a> {
    classes: Option<Bytes<'a>>,
    attachments: Bytes<'a>,
    sets: Bytes<'a>,
    /// "ItemVariationStore table"
    pub store: Bytes<'a>,
}

impl<'a> Gdef<'a> {
    pub fn read(tables: &'a Tables) -> Gdef<'a> {
        let table = tables.get(b"GDEF");
        let minor = table.u16(2).unwrap_or(0);
        let from = |least: u16, of: Option<Bytes<'a>>| of.filter(|_| minor >= least);
        Gdef {
            classes: table.at_u16(4),
            attachments: table.at_u16(10).unwrap_or_default(),
            sets: from(2, table.at_u16(12)).unwrap_or_default(),
            store: from(3, table.at_u32(14)).unwrap_or_default(),
        }
    }

    /// What it says of a glyph, or none where it says nothing of any: "Glyph Class Definition table".
    pub fn props(&self, glyph: u16) -> Option<u16> {
        Some(match class(self.classes?, glyph) {
            1 => props::BASE,
            2 => props::LIGATURE,
            3 => props::MARK | class(self.attachments, glyph) << 8,
            _ => 0,
        })
    }

    /// The flags of a lookup without a set of marks that is not there.
    pub fn flags(&self, flags: u32) -> u32 {
        let has = |set: u32| set < self.sets.u16(2).unwrap_or(0).into();
        match flags & flag::HAS_SET != 0 && !has(flags >> 16) {
            true => flags & !flag::HAS_SET,
            false => flags,
        }
    }

    /// Whether a lookup with these flags looks at a glyph.
    pub fn passes(&self, info: &Info, flags: u32) -> bool {
        let own = u32::from(info.props);
        if own & flags & flag::IGNORES != 0 {
            return false;
        }
        if !info.is_mark_glyph() {
            return true;
        }
        if flags & flag::HAS_SET != 0 {
            let set = self.sets.at_u32(4 + 4 * (flags >> 16) as usize);
            return set.is_some_and(|set| covered(set, info.glyph).is_some());
        }
        flags & flag::ATTACHES == 0 || flags & flag::ATTACHES == own & flag::ATTACHES
    }
}

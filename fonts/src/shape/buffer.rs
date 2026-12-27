//! The glyphs of a run while lookups go over them. A pass of GSUB has those that it is through with in `out`, and what is left in `info`
//! from `at` on; one of GPOS leaves them where they are and changes their positions.

use super::layout::Digest;
use unicode::character::{Category, category};
use unicode::normal;

/// What GDEF says of a glyph, at the places that a LookupFlag has for what it passes over; the class of its attachment is in the upper byte.
pub mod props {
    pub const BASE: u16 = 2;
    pub const LIGATURE: u16 = 4;
    pub const MARK: u16 = 8;
    /// What was done to it.
    pub const SUBSTITUTED: u16 = 0x10;
    pub const LIGATED: u16 = 0x20;
    pub const MULTIPLIED: u16 = 0x40;
    pub const DONE: u16 = SUBSTITUTED | LIGATED | MULTIPLIED;
}

/// What a character is beside its category.
pub mod is {
    /// Default_Ignorable_Code_Point, as far as it is not shown.
    pub const IGNORABLE: u8 = 1;
    /// One that lookups do not pass over all the same.
    pub const HIDDEN: u8 = 2;
    pub const NON_JOINER: u8 = 4;
    pub const JOINER: u8 = 8;
    /// It is of one cluster with the character before it.
    pub const CONTINUES: u8 = 0x10;
    /// A space that the font has no glyph for, which is as wide as its character says.
    pub const SPACE: u8 = 0x20;
}

#[derive(Clone, Copy, Debug)]
pub struct Info {
    /// The character that it was, or the first of those.
    pub c: u32,
    pub glyph: u16,
    /// The least unit of the text that it is of.
    pub cluster: u32,
    /// The features that are on for it, by the bits that a plan gives them.
    pub mask: u32,
    pub category: Category,
    /// The class that marks are ordered by.
    pub class: u8,
    pub is: u8,
    /// Whether another shape would come of it if the text were cut before its cluster.
    pub is_unsafe: bool,
    pub props: u16,
    /// Of a ligature its number and how many parts it has; of a mark on one the number and its part, from 1 on; of one of several glyphs
    /// that one became its place among them.
    lig: u8,
    pub syllable: u8,
    /// What the shaper of a script keeps of it.
    pub own: [u8; 2],
}

const IS_LIGATURE: u8 = 0x10;

impl Info {
    pub fn new(c: u32, cluster: u32) -> Info {
        let mut info = Info {
            c,
            glyph: 0,
            cluster,
            mask: 0,
            category: Category::Cn,
            class: 0,
            is: 0,
            is_unsafe: false,
            props: 0,
            lig: 0,
            syllable: 0,
            own: [0; 2],
        };
        info.become_character(c);
        info
    }

    /// Takes what Unicode says of a character.
    pub fn become_character(&mut self, c: u32) {
        (self.c, self.category) = (c, category(c));
        (self.is, self.class) = (0, 0);
        if c < 0x80 {
            return;
        }
        if is_ignorable(c) {
            self.is |= is::IGNORABLE;
            self.is |= match c {
                0x200C => is::NON_JOINER,
                0x200D => is::JOINER,
                // Mongolian selectors, tags, and the grapheme joiner.
                0x180B..=0x180D | 0x180F | 0xE0020..=0xE007F | 0x034F => is::HIDDEN,
                _ => 0,
            };
        }
        if self.is_mark() {
            self.is |= is::CONTINUES;
            self.class = class(c);
        }
    }

    /// Whether it shows nothing, and nothing was put for it.
    pub fn is_ignored(&self) -> bool {
        self.has(is::IGNORABLE) && self.props & props::SUBSTITUTED == 0
    }

    pub fn has(&self, what: u8) -> bool {
        self.is & what != 0
    }

    /// Whether Unicode has it for a mark.
    pub fn is_mark(&self) -> bool {
        self.category.is_mark()
    }

    pub fn is_mark_glyph(&self) -> bool {
        self.props & props::MARK != 0
    }

    /// The number of the ligature that it is or stands on, or 0.
    pub fn lig_id(&self) -> u8 {
        self.lig >> 5
    }

    pub fn lig_part(&self) -> u8 {
        match self.lig & IS_LIGATURE {
            0 => self.lig & 15,
            _ => 0,
        }
    }

    pub fn lig_parts(&self) -> u8 {
        let is_one = self.props & props::LIGATURE != 0 && self.lig & IS_LIGATURE != 0;
        if is_one { self.lig & 15 } else { 1 }
    }

    /// How many parts it adds to a ligature: none where it is a later one of the glyphs that one became.
    pub fn parts_in_ligature(&self) -> u8 {
        let is_later = self.props & props::MULTIPLIED != 0 && self.lig_part() > 0;
        if is_later { 0 } else { self.lig_parts() }
    }

    pub fn set_ligature(&mut self, id: u8, parts: u8) {
        self.lig = id << 5 | IS_LIGATURE | parts & 15;
    }

    pub fn set_part(&mut self, id: u8, part: u8) {
        self.lig = id << 5 | part & 15;
    }
}

/// Default_Ignorable_Code_Point without those that fonts have as spaces: the fillers of Hangul and the controls of shorthand.
fn is_ignorable(c: u32) -> bool {
    matches!(c,
        0xAD | 0x34F | 0x61C | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F
        | 0xFE00..=0xFE0F | 0xFEFF | 0xFFF0..=0xFFF8 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF)
}

/// The class by which marks are put into the order that fonts are made for, from their Canonical_Combining_Class.
fn class(c: u32) -> u8 {
    match c {
        0x1A60 | 0x0FC6 => return 254,
        0x0F39 => return 127,
        _ => {}
    }
    match normal::class(c) {
        // Hebrew: the points of SBL Hebrew's order.
        class @ 10..=26 => [
            22, 15, 16, 17, 23, 18, 19, 20, 21, 14, 24, 12, 25, 13, 10, 11, 26,
        ][usize::from(class) - 10],
        // Arabic: a shadda before the vowels.
        class @ 27..=33 => [28, 29, 30, 31, 32, 33, 27][usize::from(class) - 27],
        84 => 4,
        91 => 5,
        103 => 3,
        130 => 132,
        132 => 131,
        class => class,
    }
}

/// Where a glyph stands, in 1/65536 of a pixel, y growing upwards.
#[derive(Clone, Copy, Default, Debug)]
pub struct Position {
    pub advance: i32,
    pub offset: [i32; 2],
    /// How far from it the glyph is that it stands on, or 0, and whether that is as a mark or as a letter that goes on from another.
    pub chain: i32,
    pub is_on: bool,
}

#[derive(Default, Debug)]
pub struct Buffer {
    pub info: Vec<Info>,
    pub at: usize,
    pub out: Vec<Info>,
    /// Whether `out` is where they go.
    pub is_apart: bool,
    pub pos: Vec<Position>,
    /// The glyphs that there are, or were.
    pub digest: Digest,
    /// The number of the last ligature.
    last: u8,
    /// How many glyphs there may be: a font that makes ever more of them ends there, as in HarfBuzz.
    pub most: usize,
    pub is_full: bool,
}

impl Buffer {
    pub fn now(&mut self) -> &mut Info {
        &mut self.info[self.at]
    }

    /// What is before the glyph in turn, the last one next to it.
    pub fn before(&self) -> &[Info] {
        match self.is_apart {
            true => &self.out,
            false => &self.info[..self.at.min(self.info.len())],
        }
    }

    /// How many glyphs there are before the one in turn, and from it on.
    pub fn sides(&self) -> [usize; 2] {
        let before = if self.is_apart {
            self.out.len()
        } else {
            self.at
        };
        [before, self.info.len() - self.at]
    }

    pub fn begin(&mut self) {
        self.out.clear();
        self.is_apart = true;
        self.at = 0;
    }

    pub fn end(&mut self) {
        debug_assert!(self.is_apart, "a pass that ends has begun");
        self.out.extend_from_slice(&self.info[self.at..]);
        std::mem::swap(&mut self.info, &mut self.out);
        self.is_apart = false;
        self.at = 0;
    }

    pub fn next(&mut self) {
        if self.is_apart {
            self.out.push(self.info[self.at]);
        }
        self.at += 1;
    }

    /// Puts a glyph before the one in turn, which it is like otherwise.
    pub fn put(&mut self, glyph: u16) {
        if self.out.len() + self.info.len() - self.at >= self.most {
            self.is_full = true;
            return;
        }
        let new = Info {
            glyph,
            ..self.info[self.at]
        };
        self.out.push(new);
    }

    pub fn replace(&mut self, glyph: u16) {
        self.now().glyph = glyph;
        self.next();
    }

    /// Takes the glyph in turn away, whose cluster goes to the one beside it.
    pub fn delete(&mut self) {
        let cluster = self.info[self.at].cluster;
        let next = self.info.get(self.at + 1).map(|info| info.cluster);
        let last = self.out.last().map(|info| info.cluster);
        if next != Some(cluster) && last != Some(cluster) {
            match last {
                Some(last) if cluster < last => {
                    let own = self.out.iter_mut().rev();
                    own.take_while(|info| info.cluster == last)
                        .for_each(|info| info.cluster = cluster);
                }
                Some(_) => {}
                None if next.is_some() => self.merge(self.at, self.at + 2),
                None => {}
            }
        }
        self.at += 1;
    }

    /// Has the glyph be in turn that has so many before it.
    pub fn go_to(&mut self, before: usize) {
        if !self.is_apart {
            self.at = before;
        } else if self.out.len() <= before {
            let end = self.at + before - self.out.len();
            self.out.extend_from_slice(&self.info[self.at..end]);
            self.at = end;
        } else {
            let start = self.at.saturating_sub(self.out.len() - before);
            let back = self.out.drain(before..);
            self.info.splice(start..self.at, back);
            self.at = start;
        }
    }

    /// The number of a new ligature.
    pub fn number(&mut self) -> u8 {
        self.last = self.last % 7 + 1;
        self.last
    }

    /// Makes one cluster of these.
    pub fn merge(&mut self, mut start: usize, mut end: usize) {
        if end - start < 2 {
            return;
        }
        let all = &self.info[start..end];
        let cluster = all.iter().map(|info| info.cluster).min().expect("two");
        if cluster != self.info[end - 1].cluster {
            while end < self.info.len() && self.info[end - 1].cluster == self.info[end].cluster {
                end += 1;
            }
        }
        if cluster != self.info[start].cluster {
            while self.at < start && self.info[start - 1].cluster == self.info[start].cluster {
                start -= 1;
            }
        }
        let first = self.info[start].cluster;
        if self.is_apart && self.at == start && first != cluster {
            let own = self.out.iter_mut().rev();
            own.take_while(|info| info.cluster == first)
                .for_each(|info| info.cluster = cluster);
        }
        for info in &mut self.info[start..end] {
            info.cluster = cluster;
        }
    }

    /// The same of those that the pass is through with.
    pub fn merge_out(&mut self, mut start: usize, end: usize) {
        if end - start < 2 {
            return;
        }
        let all = &self.out[start..end];
        let cluster = all.iter().map(|info| info.cluster).min().expect("two");
        while start > 0 && self.out[start - 1].cluster == self.out[start].cluster {
            start -= 1;
        }
        let last = self.out[end - 1].cluster;
        let mut after = end;
        while after < self.out.len() && self.out[after].cluster == last {
            after += 1;
        }
        if after == self.out.len() {
            let own = self.info[self.at..].iter_mut();
            own.take_while(|info| info.cluster == last)
                .for_each(|info| info.cluster = cluster);
        }
        for info in &mut self.out[start..after] {
            info.cluster = cluster;
        }
    }

    /// The text may not be cut between these without another shape.
    pub fn hold(&mut self, start: usize, end: usize) {
        let end = end.min(self.info.len());
        if end.saturating_sub(start) >= 2 {
            hold(&mut self.info[start..end], &mut []);
        }
    }

    /// The same from a glyph before the one in turn, as `before` counts them, to one behind it.
    pub fn hold_from(&mut self, start: usize, end: usize) {
        if !self.is_apart {
            return self.hold(start, end);
        }
        let end = end.min(self.info.len());
        hold(&mut self.out[start..], &mut self.info[self.at..end]);
    }

    pub fn reverse(&mut self) {
        self.info.reverse();
        self.pos.reverse();
    }

    /// Turns the order of the clusters around, and not that of the glyphs in one.
    pub fn reverse_clusters(&mut self) {
        self.info.reverse();
        let mut start = 0;
        while start < self.info.len() {
            let mut end = start + 1;
            while end < self.info.len() && self.info[end - 1].has(is::CONTINUES) {
                end += 1;
            }
            self.info[start..end].reverse();
            start = end;
        }
    }
}

fn hold(first: &mut [Info], second: &mut [Info]) {
    // HarfBuzz leaves longer ones, so that it is not done over and over.
    if first.len() + second.len() > 255 {
        return;
    }
    let least = first.iter().chain(&*second).map(|info| info.cluster).min();
    for info in first.iter_mut().chain(second) {
        info.is_unsafe |= Some(info.cluster) != least;
    }
}

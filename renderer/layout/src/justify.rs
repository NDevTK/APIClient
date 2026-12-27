//! css-text-4 §6.1 `text-align: justify` and §6.4 `text-justify`: the room that is left in a line goes between its words or its letters, as
//! Blink's justification_utils.cc, JustificationContext and ShapeResultSpacing share it out: every place gets as many 65536ths of a pixel,
//! and the last one what is left.

use crate::fragment::Line;
use crate::lines::{Breaker, Measured, Raw, collapses, hangs, is_space};
use crate::tree::letter::Characters;
use crate::tree::{Item, OBJECT};
use crate::unit::LayoutUnit;
use std::ops::Range;
use unicode::character::{is_ignorable, script};

/// `text-justify`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Justify {
    Auto,
    None,
    Words,
    Letters,
}

/// What a justified line adds to its letters.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Spread {
    /// The first unit of a letter, and how many pixels come before it and behind it, in the order of the text.
    letters: Vec<(u32, [f32; 2])>,
}

impl Spread {
    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// Adds so much behind a unit that comes later than all that are there.
    pub(crate) fn put(&mut self, unit: u32, behind: f32) {
        debug_assert!(self.letters.last().is_none_or(|(last, _)| *last < unit));
        self.letters.push((unit, [0.0, behind]));
    }

    /// Each unit is there once, in the order of the text.
    fn settle(&mut self) {
        self.letters.sort_by_key(|(unit, _)| *unit);
        self.letters.dedup_by(|(unit, own), (last, all)| {
            let is_same = unit == last;
            if is_same {
                *all = [all[0] + own[0], all[1] + own[1]];
            }
            is_same
        });
    }

    fn within(&self, units: Range<u32>) -> &[(u32, [f32; 2])] {
        let at = |unit: u32| self.letters.partition_point(|(own, _)| *own < unit);
        &self.letters[at(units.start)..at(units.end)]
    }

    /// Adds it to how wide the units of a text are from this one on.
    pub fn widen(&self, start: u32, advances: &mut [f32]) {
        for (unit, [before, behind]) in self.within(start..start + advances.len() as u32) {
            advances[(unit - start) as usize] += before + behind;
        }
    }

    /// How far right each unit's own glyphs are moved by it, in a part of the text that goes one way.
    pub fn moves(&self, units: Range<u32>, is_rtl: bool) -> Vec<f32> {
        let mut own = vec![[0.0; 2]; units.len()];
        for (unit, sides) in self.within(units.clone()) {
            own[(unit - units.start) as usize] = *sides;
        }
        let mut moved = 0.0;
        let mut turn = |[before, behind]: [f32; 2]| {
            let at = moved + before;
            moved = at + behind;
            at
        };
        if is_rtl {
            let mut all: Vec<f32> = own.into_iter().rev().map(&mut turn).collect();
            all.reverse();
            all
        } else {
            own.into_iter().map(turn).collect()
        }
    }

    pub(crate) fn sum(&self, units: Range<u32>) -> f32 {
        let all = self.within(units).iter();
        all.map(|(_, [before, behind])| before + behind).sum()
    }

    fn before(&self, unit: u32) -> LayoutUnit {
        let own = self.within(unit..unit + 1).first();
        own.map_or(LayoutUnit::ZERO, |(_, [before, _])| LayoutUnit::of(*before))
    }

    /// How far right a box in the line is moved, by its unit.
    pub(crate) fn before_box(of: Option<&Spread>, unit: u32) -> LayoutUnit {
        of.map_or(LayoutUnit::ZERO, |spread| spread.before(unit))
    }
}

/// Adds to the widths of a piece's units what its line does.
pub fn widened(lines: &[Line], start: u32, mut advances: Vec<f32>) -> Vec<f32> {
    let at = lines.partition_point(|line| line.unit <= start);
    let line = at.checked_sub(1).map(|at| &lines[at]);
    if let Some(spread) = line.and_then(|line| line.spread.as_ref()) {
        spread.widen(start, &mut advances);
    }
    advances
}

/// How wide texts are in a line.
#[derive(Clone, Copy)]
pub(crate) struct Widths<'a> {
    pub measured: &'a Measured,
    pub spread: Option<&'a Spread>,
}

impl Widths<'_> {
    pub fn width(&self, units: Range<u32>) -> LayoutUnit {
        self.measured.width_with(units, self.spread)
    }
}

/// What the letter before was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Letter,
    Box,
    /// Of a script whose letters are joined.
    Joined,
}

/// JustificationContext.
#[derive(Clone, Copy)]
struct Context {
    /// There is a place behind the last letter, or the line begins.
    is_open: bool,
    before: Before,
}

impl Context {
    const FIRST: Context = Context {
        is_open: true,
        before: Before::Letter,
    };

    /// Whether there is a place before the letter, and one behind it.
    fn places(&mut self, by: Justify, c: u32) -> [bool; 2] {
        if is_ignorable(c) {
            return [false; 2];
        }
        let own = match c {
            _ if c == u32::from(OBJECT) => Before::Box,
            _ if is_joined(c) => Before::Joined,
            _ => Before::Letter,
        };
        let before = std::mem::replace(&mut self.before, own);
        let is_space = matches!(c, 0x20 | 0x9 | 0xA | 0xA0);
        let [is_before, is_behind] = match by {
            Justify::None => [false; 2],
            Justify::Letters if own != Before::Letter => [!self.is_open && before != own, false],
            Justify::Letters => [!self.is_open, true],
            _ if is_space => [false, true],
            Justify::Auto if is_symbol(c) => [!self.is_open, true],
            Justify::Auto | Justify::Words => [false; 2],
        };
        self.is_open = is_behind;
        [is_before, is_behind]
    }
}

/// unicode::IsCursiveScript.
fn is_joined(c: u32) -> bool {
    let code = script(c).code();
    matches!(
        code,
        b"Arab" | b"Rohg" | b"Mand" | b"Mong" | b"Nkoo" | b"Phag" | b"Syrc"
    )
}

/// What stands for the unit of the hyphen at the end of a line, which is no letter of the text.
const HYPHEN: u32 = u32::MAX;

/// A letter of a line, by its first unit and its first character.
struct Letter {
    /// The part of the line that it is of.
    part: usize,
    unit: u32,
    c: u32,
    by: Justify,
}

/// What is left of the room of a line, in 65536ths of a pixel, and for how many places.
struct Shares {
    left: i64,
    count: u32,
    each: i64,
}

impl Shares {
    /// NextExpansion.
    fn next(&mut self) -> f32 {
        self.count -= 1;
        let own = if self.count == 0 {
            self.left
        } else {
            self.each
        };
        self.left -= own;
        own as f32 / 65536.0
    }
}

impl Breaker<'_> {
    /// Shares the room out that is left in a line, whose parts get wider by it and by what is in `spread`. False where there is no place for
    /// it. `is_rtl`: the way that the line's paragraph goes, from whose end on the places are counted.
    pub(crate) fn justify(
        &self,
        raw: &mut [Raw],
        room: LayoutUnit,
        is_rtl: bool,
        spread: &mut Spread,
    ) -> bool {
        let mut all = self.letters_of(raw);
        let mut context = Context::FIRST;
        let mut count = 0;
        let mut take = |own: &Letter| {
            count += context
                .places(own.by, own.c)
                .map(u32::from)
                .iter()
                .sum::<u32>();
        };
        match is_rtl {
            true => all.iter().rev().for_each(&mut take),
            false => all.iter().for_each(&mut take),
        }
        all.retain(|own| own.unit != HYPHEN);
        // Nothing goes behind the last letter.
        count -= u32::from(context.is_open && count > 0);
        if count == 0 {
            return false;
        }
        let left = (room.pixels() * 65536.0) as i64;
        let mut shares = Shares {
            left,
            count,
            each: left / i64::from(count),
        };
        // The letters of a part that goes from the right get theirs from the left on.
        let levels = &self.measured.levels;
        for own in
            all.chunk_by_mut(|a, b| a.part == b.part && levels.at(a.unit) == levels.at(b.unit))
        {
            if levels.at(own[0].unit) & 1 == 1 {
                own.reverse();
            }
        }
        let mut context = Context::FIRST;
        for Letter { by, unit, c, .. } in all {
            let sides = context
                .places(by, c)
                .map(|is_one| match is_one && shares.count > 0 {
                    true => shares.next(),
                    false => 0.0,
                });
            if sides != [0.0; 2] {
                spread.letters.push((unit, sides));
            }
        }
        spread.settle();
        self.widen(raw, spread);
        true
    }

    fn widen(&self, raw: &mut [Raw], spread: &Spread) {
        let mut by = LayoutUnit::ZERO;
        for part in raw {
            part.left += by;
            let (start, end) = part.units;
            let width = match &self.inline.items[part.item as usize] {
                Item::Text(..) => self.measured.width_with(start..end, Some(spread)) + part.hyphen,
                Item::Atomic(_) => {
                    let [before, behind] = spread
                        .within(start..end)
                        .first()
                        .map_or([0.0; 2], |own| own.1);
                    part.width + LayoutUnit::of(before) + LayoutUnit::of(behind)
                }
                _ => continue,
            };
            by += width - part.width;
            part.width = width;
        }
    }

    /// Up to the spaces at the end of the line that take nothing there or hang behind it.
    fn letters_of(&self, raw: &[Raw]) -> Vec<Letter> {
        let mut all = Vec::new();
        let units = &self.inline.units;
        let mut end = None;
        for part in raw.iter().rev() {
            match &self.inline.items[part.item as usize] {
                Item::Text(_, _, style) if collapses(style) || hangs(style) => {
                    let (start, last) = part.units;
                    let shown = (start..last).rfind(|at| !is_space(units[*at as usize], style));
                    if let Some(shown) = shown {
                        end = Some(shown + 1);
                        break;
                    }
                    end = Some(start);
                }
                Item::Close | Item::Open(..) | Item::Aside(_) | Item::Break(_) => {}
                _ => break,
            }
        }
        for (part, of) in raw.iter().enumerate() {
            let (start, last) = of.units;
            let last = end.map_or(last, |end| last.min(end));
            if start >= last {
                continue;
            }
            match &self.inline.items[of.item as usize] {
                Item::Text(_, _, style) => {
                    let mut letters = Characters::of(&units[start as usize..last as usize]);
                    let mut unit = start;
                    while let Some(c) = letters.next() {
                        let by = style.justify;
                        all.push(Letter { part, unit, c, by });
                        unit = start + letters.at as u32;
                    }
                    if !of.hyphen.is_zero() {
                        let (unit, c, by) = (HYPHEN, 0x2D, style.justify);
                        all.push(Letter { part, unit, c, by });
                    }
                }
                Item::Atomic(_) => all.push(Letter {
                    part,
                    unit: start,
                    c: OBJECT.into(),
                    by: self.boxed(of.item as usize).justify,
                }),
                _ => {}
            }
        }
        all
    }
}

/// unicode::IsCjkIdeographOrSymbol: the ranges of character_property_data.h, with what is shown as a picture by itself or in a sequence of
/// UTS #51.
fn is_symbol(c: u32) -> bool {
    let at = SYMBOLS.partition_point(|(from, _)| *from <= c);
    at > 0 && c <= SYMBOLS[at - 1].1
}

#[rustfmt::skip]
const SYMBOLS: [(u32, u32); 133] = [
    (0x2C7, 0x2C7), (0x2CA, 0x2CB), (0x2D9, 0x2D9), (0x2020, 0x2021), (0x2030, 0x2030), (0x203B, 0x203C), (0x2042, 0x2042), (0x2047,
    0x2049), (0x2051, 0x2051), (0x20DD, 0x20DE), (0x2100, 0x2100), (0x2103, 0x2103), (0x2105, 0x2105), (0x2109, 0x210A), (0x2113,
    0x2113), (0x2116, 0x2116), (0x2121, 0x2121), (0x212B, 0x212B), (0x213B, 0x213B), (0x2150, 0x2152), (0x2156, 0x215A), (0x2160,
    0x216B), (0x2170, 0x217B), (0x217F, 0x217F), (0x2189, 0x2189), (0x2194, 0x2195), (0x2307, 0x2307), (0x2312, 0x2312), (0x231A,
    0x231B), (0x23BE, 0x23CC), (0x23CE, 0x23CE), (0x23E9, 0x23EC), (0x23F0, 0x23F0), (0x23F3, 0x23F3), (0x2423, 0x2423), (0x2460,
    0x2492), (0x249C, 0x24FF), (0x25A0, 0x25A2), (0x25AA, 0x25AB), (0x25B1, 0x25B3), (0x25B6, 0x25B7), (0x25BC, 0x25BD), (0x25C0,
    0x25C1), (0x25C6, 0x25C7), (0x25C9, 0x25C9), (0x25CB, 0x25CC), (0x25CE, 0x25D3), (0x25E2, 0x25E6), (0x25EF, 0x25EF), (0x25FD,
    0x25FE), (0x2600, 0x2603), (0x2605, 0x2606), (0x260E, 0x260E), (0x2614, 0x2617), (0x261D, 0x261D), (0x2620, 0x2620), (0x2640,
    0x2640), (0x2642, 0x2642), (0x2648, 0x2653), (0x2660, 0x266F), (0x2672, 0x267D), (0x267F, 0x267F), (0x2693, 0x2693), (0x2695,
    0x2696), (0x26A0, 0x26A1), (0x26A7, 0x26A7), (0x26AA, 0x26AB), (0x26BD, 0x26BE), (0x26C4, 0x26C5), (0x26CE, 0x26CE), (0x26D3,
    0x26D4), (0x26EA, 0x26EA), (0x26F2, 0x26F3), (0x26F5, 0x26F5), (0x26F9, 0x26FA), (0x26FD, 0x26FD), (0x2705, 0x2705), (0x2708,
    0x2708), (0x270A, 0x270D), (0x2713, 0x2713), (0x271A, 0x271A), (0x2728, 0x2728), (0x273F, 0x2740), (0x2744, 0x2744), (0x274C,
    0x274C), (0x274E, 0x274E), (0x2753, 0x2757), (0x2763, 0x2764), (0x2776, 0x277F), (0x2795, 0x2797), (0x27A1, 0x27A1), (0x27B0,
    0x27B0), (0x27BF, 0x27BF), (0x2B1A, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55), (0x2E80, 0x2FDF), (0x2FF0, 0x302D), (0x3031,
    0x312F), (0x3190, 0x31EF), (0x3200, 0x9FFF), (0xF860, 0xF862), (0xF900, 0xFAFF), (0xFE10, 0xFE12), (0xFE19, 0xFE19), (0xFE30,
    0xFE6F), (0xFF00, 0xFF0C), (0xFF0E, 0xFF1A), (0xFF1D, 0xFF1D), (0xFF1F, 0xFFEF), (0x16FE0, 0x18AFF), (0x1B000, 0x1B12F), (0x1B170,
    0x1B2FF), (0x1F004, 0x1F004), (0x1F0CF, 0x1F0CF), (0x1F100, 0x1F100), (0x1F110, 0x1F129), (0x1F130, 0x1F149), (0x1F150, 0x1F169),
    (0x1F170, 0x1F189), (0x1F18E, 0x1F18E), (0x1F191, 0x1F19A), (0x1F1E6, 0x1F6FF), (0x1F7E0, 0x1F7EB), (0x1F7F0, 0x1F7F0), (0x1F900,
    0x1F9FF), (0x1FA70, 0x1FA7C), (0x1FA80, 0x1FA8A), (0x1FA8E, 0x1FAC6), (0x1FAC8, 0x1FADC), (0x1FADF, 0x1FAEA), (0x1FAEF, 0x1FAFA),
    (0x20000, 0x2FFFF),
];

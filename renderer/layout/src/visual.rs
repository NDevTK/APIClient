//! css-writing-modes-4 §2.4 Applying the Bidirectional Reordering Algorithm: the levels of the texts of an inline formatting context, and the
//! parts of a line in the order in which they stand from the left.

use crate::justify::Widths;
use crate::lines::{Raw, Units, edge};
use crate::style::{LEFT, RIGHT, TextStyle};
use crate::tree::{Inline, Item, OBJECT};
use crate::unit::LayoutUnit;
use std::ops::Range;
use unicode::bidi;

const LINE_FEED: u32 = 0x0A;

/// Of each unit its level. Nothing where all goes from the left.
#[derive(Default)]
pub(crate) struct Levels {
    all: Vec<u8>,
    /// Where each paragraph begins, and whether it goes from the right.
    paragraphs: Vec<(u32, bool)>,
}

/// Whether a unit may go from the right or have others do so: what is in the blocks of the scripts that do, and controls.
fn may_turn(unit: u16) -> bool {
    matches!(unit, 0x590..=0x8FF | 0x200F | 0x202B | 0x202E | 0x2067 | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC
        | 0xD802 | 0xD803 | 0xD83A | 0xD83B)
}

/// The controls that stand for `unicode-bidi` where an inline box begins and ends: §2.4.2.
fn controls(style: &TextStyle) -> [&'static [u32]; 2] {
    match (style.bidi, style.is_rtl) {
        ("embed", false) => [&[0x202A], &[0x202C]],
        ("embed", true) => [&[0x202B], &[0x202C]],
        ("bidi-override", false) => [&[0x202D], &[0x202C]],
        ("bidi-override", true) => [&[0x202E], &[0x202C]],
        ("isolate", false) => [&[0x2066], &[0x2069]],
        ("isolate", true) => [&[0x2067], &[0x2069]],
        ("isolate-override", false) => [&[0x2066, 0x202D], &[0x202C, 0x2069]],
        ("isolate-override", true) => [&[0x2067, 0x202E], &[0x202C, 0x2069]],
        ("plaintext", _) => [&[0x2068], &[0x2069]],
        _ => [&[], &[]],
    }
}

/// A paragraph while its characters are gathered.
#[derive(Default)]
struct Paragraph {
    text: Vec<u32>,
    /// The first unit of each character and how many it has, none for a control that is no unit.
    units: Vec<(u32, u32)>,
}

impl Paragraph {
    fn put(&mut self, controls: &[u32]) {
        self.text.extend(controls);
        self.units.resize(self.text.len(), (0, 0));
    }
}

impl Levels {
    /// Those of a block container's text, whose own style is this.
    pub fn of(inline: &Inline, style: &TextStyle) -> Levels {
        let turns = |item: &Item| matches!(item, Item::Open(_, text) if text.is_rtl);
        let is_any = style.is_rtl
            || inline.units.iter().any(|unit| may_turn(*unit))
            || inline.items.iter().any(turns);
        if !is_any {
            return Levels::default();
        }
        let mut levels = Levels {
            all: vec![0; inline.units.len()],
            paragraphs: Vec::new(),
        };
        let mut open: Vec<&TextStyle> = Vec::new();
        let mut now = Paragraph::default();
        let mut place = 0;
        levels.begin(&mut now, place, style, &open);
        for item in &inline.items {
            match item {
                Item::Text(start, end, _) => {
                    let units = &inline.units[*start as usize..*end as usize];
                    let mut at = *start;
                    for c in char::decode_utf16(units.iter().copied()) {
                        let (c, count) = c.map_or((0xFFFD, 1), |c| (c.into(), c.len_utf16()));
                        now.text.push(c);
                        now.units.push((at, count as u32));
                        at += count as u32;
                        if c == LINE_FEED {
                            levels.end(&mut now, style);
                            levels.begin(&mut now, at, style, &open);
                        }
                    }
                    place = *end;
                }
                Item::Open(_, text) => {
                    now.put(controls(text)[0]);
                    open.push(text);
                }
                Item::Close => {
                    let text = open.pop().expect("what ends has begun");
                    now.put(controls(text)[1]);
                }
                Item::Atomic(_) | Item::Mark(..) => {
                    now.text.push(OBJECT.into());
                    now.units.push((place, 1));
                    place += 1;
                }
                // "If an inline box is broken around a bidi paragraph boundary", its controls end there and begin again.
                Item::Break(_) | Item::Block(_) => {
                    now.text.push(LINE_FEED);
                    now.units.push((place, 1));
                    place += 1;
                    levels.end(&mut now, style);
                    levels.begin(&mut now, place, style, &open);
                }
                Item::Aside(_) => {}
            }
        }
        levels.end(&mut now, style);
        levels
    }

    fn begin(&mut self, now: &mut Paragraph, place: u32, style: &TextStyle, open: &[&TextStyle]) {
        self.paragraphs.push((place, style.is_rtl));
        if matches!(style.bidi, "bidi-override" | "isolate-override") {
            now.put(&[if style.is_rtl { 0x202E } else { 0x202D }]);
        }
        open.iter().for_each(|text| now.put(controls(text)[0]));
    }

    fn end(&mut self, now: &mut Paragraph, style: &TextStyle) {
        let Paragraph { text, units } = std::mem::take(now);
        let own = self.paragraphs.last_mut().expect("it began");
        if style.bidi == "plaintext" {
            own.1 = bidi::base(&text).unwrap_or(own.1);
        }
        for (level, (start, count)) in bidi::levels(&text, Some(own.1)).into_iter().zip(units) {
            self.all[start as usize..(start + count) as usize].fill(level);
        }
    }

    pub fn at(&self, unit: u32) -> u8 {
        self.all.get(unit as usize).copied().unwrap_or(0)
    }

    /// Whether the paragraph that a unit is in goes from the right.
    pub fn is_rtl(&self, unit: u32) -> bool {
        let behind = self.paragraphs.partition_point(|(start, _)| *start <= unit);
        behind > 0 && self.paragraphs[behind - 1].1
    }

    /// The ends of the parts of one level that a range has.
    pub fn ends(&self, units: (u32, u32)) -> impl Iterator<Item = u32> {
        let mut at = units.0;
        std::iter::from_fn(move || {
            let first = self.at(at);
            let own = (at < units.1).then(|| match self.all.is_empty() {
                true => units.1,
                false => {
                    let mut rest = at + 1..units.1;
                    rest.find(|at| self.at(*at) != first).unwrap_or(units.1)
                }
            })?;
            at = own;
            Some(own)
        })
    }
}

/// The parts of a text that is one line, from the left on.
pub fn runs(text: &[u16], is_rtl: bool) -> Vec<Units> {
    if !is_rtl && !text.iter().any(|unit| may_turn(*unit)) {
        return vec![Units::is_from_left(0..text.len())];
    }
    let read = char::decode_utf16(text.iter().copied());
    let read: Vec<(u32, usize)> = read
        .map(|c| c.map_or((0xFFFD, 1), |c| (c.into(), c.len_utf16())))
        .collect();
    let all: Vec<u32> = read.iter().map(|(c, _)| *c).collect();
    let mut runs: Vec<(u8, Range<usize>)> = Vec::new();
    let mut at = 0;
    for (level, (_, count)) in bidi::levels(&all, Some(is_rtl)).into_iter().zip(read) {
        let end = at + count;
        match runs.last_mut().filter(|last| last.0 == level) {
            Some(last) => last.1.end = end,
            None => runs.push((level, at..end)),
        }
        at = end;
    }
    let levels: Vec<u8> = runs.iter().map(|(level, _)| *level).collect();
    let unit = |at: usize| Units {
        range: runs[at].1.clone(),
        is_rtl: runs[at].0 & 1 == 1,
    };
    bidi::order(&levels).into_iter().map(unit).collect()
}

/// What stands in a line from the left on.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Part {
    /// A part of the inline box of an item begins or ends, and whether an edge of that is there. Anything else has its level.
    Begin(u32, bool),
    End(u32, bool),
    One(Raw, u8),
}

/// What nothing goes into, and the level that it has.
#[derive(Clone, Copy)]
struct Leaf {
    /// The inline box around it, by its number in the line.
    of: Option<usize>,
    /// None for an inline box without anything in it.
    raw: Option<Raw>,
    level: u8,
}

/// An inline box of the line, which begins and ends in it or goes on.
struct Own {
    item: u32,
    around: Option<usize>,
    /// How many leaves there were before it.
    before: usize,
    begins: bool,
    ends: bool,
    /// Its first and its last part's place in the line.
    parts: Option<[usize; 2]>,
}

/// A line whose parts are put into their order.
pub(crate) struct Order<'a> {
    inline: &'a Inline,
    widths: Widths<'a>,
    /// The level of its paragraph.
    base: u8,
    boxes: Vec<Own>,
    now: Option<usize>,
    /// The unit that is behind what was taken.
    place: u32,
    leaves: Vec<Leaf>,
}

impl Order<'_> {
    /// UAX #9 L1 and L2, and CSS 2 §8.6 The box model for inline elements in bidirectional context: the parts of a line, each with where it
    /// stands from the left, an inline box in as many as it comes to. `unit`: where it begins in the text. `begins`: where its left end is. `begun`:
    /// the inline boxes that do so before it. `whole`: what the edges of boxes go by.
    pub fn of(
        (inline, widths): (&Inline, Widths<'_>),
        (unit, begins, whole): (u32, LayoutUnit, LayoutUnit),
        begun: &[u32],
        raw: &[Raw],
    ) -> Vec<(LayoutUnit, Part)> {
        let is_rtl = widths.measured.levels.is_rtl(unit);
        let mut line = Order {
            inline,
            widths,
            base: is_rtl.into(),
            boxes: Vec::new(),
            now: None,
            place: unit,
            leaves: Vec::with_capacity(raw.len()),
        };
        for item in begun {
            line.open(*item, false);
        }
        for part in raw {
            line.take(part);
        }
        while let Some(own) = line.now {
            line.leave(own);
        }
        line.end();
        let mut x = begins;
        let edge = |item: u32, side: usize, has_edge: bool| match &inline.items[item as usize] {
            Item::Open(style, _) if has_edge => edge(style, side, whole),
            _ => LayoutUnit::ZERO,
        };
        let place = |part: Part| {
            let left = x;
            x += match part {
                Part::Begin(item, has_edge) => edge(item, LEFT, has_edge),
                Part::End(item, has_edge) => edge(item, RIGHT, has_edge),
                Part::One(raw, _) => raw.width,
            };
            (
                if matches!(part, Part::End(..)) {
                    x
                } else {
                    left
                },
                part,
            )
        };
        line.parts().into_iter().map(place).collect()
    }

    fn open(&mut self, item: u32, begins: bool) {
        self.boxes.push(Own {
            item,
            around: self.now,
            before: self.leaves.len(),
            begins,
            ends: false,
            parts: None,
        });
        self.now = Some(self.boxes.len() - 1);
    }

    /// Nothing more is in the box that began last.
    fn leave(&mut self, own: usize) {
        if self.boxes[own].before == self.leaves.len() {
            self.put(None, self.beside(self.place));
        }
        self.now = self.boxes[own].around;
    }

    fn put(&mut self, raw: Option<Raw>, level: u8) {
        self.leaves.push(Leaf {
            of: self.now,
            raw,
            level,
        });
    }

    fn cut(&self, raw: &Raw, units: (u32, u32)) -> Raw {
        let hyphen = match units.1 == raw.units.1 {
            true => raw.hyphen,
            false => LayoutUnit::ZERO,
        };
        Raw {
            units,
            width: self.widths.width(units.0..units.1) + hyphen,
            hyphen,
            ..*raw
        }
    }

    /// The level of what has no unit: that of what is before it in the text and behind it, where these are of one.
    fn beside(&self, unit: u32) -> u8 {
        let level = |at: u32| self.widths.measured.levels.at(at);
        let before = unit.checked_sub(1).map_or(self.base, level);
        if before == level(unit) {
            before
        } else {
            self.base
        }
    }

    fn take(&mut self, part: &Raw) {
        let units = part.units;
        if !matches!(self.inline.items[part.item as usize], Item::Close) {
            self.place = units.1;
        }
        match &self.inline.items[part.item as usize] {
            Item::Open(..) => self.open(part.item, true),
            Item::Close => {
                let own = self.now.expect("what ends has begun");
                self.boxes[own].ends = true;
                self.leave(own);
            }
            Item::Text(..) if units.0 < units.1 => {
                let mut start = units.0;
                let measured = self.widths.measured;
                for end in measured.levels.ends(units) {
                    let raw = self.cut(part, (start, end));
                    self.put(Some(raw), self.widths.measured.levels.at(start));
                    start = end;
                }
            }
            Item::Atomic(_) | Item::Mark(..) => {
                self.put(Some(*part), self.widths.measured.levels.at(units.0))
            }
            Item::Aside(_) => self.put(Some(*part), self.beside(units.0)),
            _ => self.put(Some(*part), self.base),
        }
    }

    /// L1: spaces that hang stand at the end of the line, whatever their level is. As in Chrome 159 those that have room do not.
    fn end(&mut self) {
        for leaf in self.leaves.iter_mut().rev() {
            match leaf.raw {
                Some(raw) if raw.hangs => leaf.level = self.base,
                None => {}
                Some(_) => return,
            }
        }
    }

    /// All from the left on.
    fn parts(mut self) -> Vec<Part> {
        let levels: Vec<u8> = self.leaves.iter().map(|leaf| leaf.level).collect();
        let order = match levels.iter().any(|level| *level > 0) {
            true => bidi::order(&levels),
            false => (0..levels.len()).collect(),
        };
        let mut parts = Vec::with_capacity(self.leaves.len() + 2 * self.boxes.len());
        let mut open: Vec<usize> = Vec::new();
        let mut is_open = vec![false; self.boxes.len()];
        for at in order {
            let leaf = self.leaves[at];
            let mut new = Vec::new();
            let mut around = leaf.of;
            while let Some(of) = around.filter(|of| !is_open[*of]) {
                new.push(of);
                around = self.boxes[of].around;
            }
            while let Some(last) = open.pop_if(|last| Some(*last) != around) {
                is_open[last] = false;
                self.close(last, &mut parts);
            }
            for of in new.into_iter().rev() {
                let own = &mut self.boxes[of];
                own.parts.get_or_insert([parts.len(); 2]);
                parts.push(Part::Begin(own.item, false));
                is_open[of] = true;
                open.push(of);
            }
            let level = |raw: Raw| match raw.hangs {
                true => self.widths.measured.levels.at(raw.units.0),
                false => leaf.level,
            };
            parts.extend(leaf.raw.map(|raw| Part::One(raw, level(raw))));
        }
        while let Some(last) = open.pop() {
            self.close(last, &mut parts);
        }
        for own in &self.boxes {
            let Item::Open(_, text) = &self.inline.items[own.item as usize] else {
                unreachable!("only what begins is open");
            };
            let [left, right] = match text.is_rtl {
                true => [own.ends, own.begins],
                false => [own.begins, own.ends],
            };
            let [first, last] = own
                .parts
                .expect("each has something in it, or a leaf that is nothing");
            parts[first] = Part::Begin(own.item, left);
            parts[last] = Part::End(own.item, right);
        }
        parts
    }

    fn close(&mut self, of: usize, parts: &mut Vec<Part>) {
        let own = &mut self.boxes[of];
        own.parts.as_mut().expect("it has begun")[1] = parts.len();
        parts.push(Part::End(own.item, false));
    }
}

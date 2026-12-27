//! What of a text is as wide as its place in the line has it: css-text-3 §4.2 `tab-size`, and css-text-4 §5.1 and §5.2, the hyphen at the end
//! of a line that ends in a word, as Blink's LineBreaker and Font::TabWidth have them.
//!
//! Residual. Not covered: `hyphens: auto`, which is as `manual`: words are parted where the text says so alone. Chrome for Testing 159 parts
//! them by the patterns that it brings with it. The next diff builds: the patterns of a language, once some of a license that fits are
//! chosen. Absence shows as: narrow columns of a text in German with more ragged ends.

use crate::justify::Spread;
use crate::lines::{Breaker, Faces, Measured, Raw};
use crate::style::{LineHeight, TextStyle};
use crate::tree::{Inline, Item};
use crate::unit::LayoutUnit;
use std::sync::Arc;

pub const TAB: u16 = 0x9;
const SOFT_HYPHEN: u16 = 0xAD;

/// How wide what depends on the line is, by the items of a formatting context.
#[derive(Default)]
pub(crate) struct Stops {
    /// How wide a space is without what the style adds to it, where there is a tab.
    space: Option<f32>,
    /// The hyphen of each text that has a place for one.
    hyphens: Vec<(u32, LayoutUnit)>,
}

impl Stops {
    /// `style`: that of the block container, by whose font a tab goes.
    pub fn of(inline: &Inline, style: &TextStyle, faces: &mut dyn Faces) -> Stops {
        let has = |unit: u16| inline.units.contains(&unit);
        let space = has(TAB).then(|| {
            let (_, width) = faces.line(style, &[0x20, 0x20]);
            let (_, less) = faces.line(style, &[0x20]);
            width - less - style.letter_spacing.get() - style.word_spacing.get()
        });
        let mut hyphens = Vec::new();
        if has(SOFT_HYPHEN) {
            for (at, item) in inline.items.iter().enumerate() {
                if let Item::Text(start, end, style) = item
                    && style.is_hyphened
                    && inline.units[*start as usize..*end as usize].contains(&SOFT_HYPHEN)
                {
                    let text = hyphen(style, faces);
                    let (_, width) = faces.line(style, &text);
                    hyphens.push((at as u32, LayoutUnit::ceil_of(width)));
                }
            }
        }
        Stops { space, hyphens }
    }

    /// How wide the hyphen is that a line has behind this unit of an item, if that is where a word is parted.
    pub fn hyphen(&self, inline: &Inline, item: usize, end: u32) -> LayoutUnit {
        if self.hyphens.is_empty() || end == 0 || inline.units[end as usize - 1] != SOFT_HYPHEN {
            return LayoutUnit::ZERO;
        }
        let at = self
            .hyphens
            .binary_search_by_key(&(item as u32), |(own, _)| *own);
        at.map_or(LayoutUnit::ZERO, |at| self.hyphens[at].1)
    }
}

/// ComputedStyle::HyphenString: `hyphenate-character`, whose `auto` is U+2010 where the font has it.
pub fn hyphen(style: &TextStyle, faces: &mut dyn Faces) -> Arc<[u16]> {
    if let Some(own) = &style.hyphen {
        return own.clone();
    }
    let has_one = faces
        .first(style)
        .is_some_and(|face| face.glyph('\u{2010}').is_some());
    Arc::new([if has_one { 0x2010 } else { 0x2D }])
}

impl Measured {
    /// Has the tabs of an item go to the next stop each, the first of which begins so far from the start of the line. `own`: the style of the
    /// block container.
    pub(crate) fn stop_at(
        &self,
        (inline, own): (&Inline, &TextStyle),
        (start, end, style): (u32, u32, &TextStyle),
        x: LayoutUnit,
        to: &mut Spread,
    ) {
        let is_one = start < end && inline.units[start as usize] == TAB;
        let Some(space) = self.stops.space.filter(|_| is_one) else {
            return;
        };
        let spacing = own.letter_spacing.get();
        let base = match style.tab_size {
            LineHeight::Of(width) => width.float(),
            LineHeight::Times(count) => count.get() * (space + spacing + own.word_spacing.get()),
            LineHeight::Normal => 8.0 * space,
        };
        // The leftmost of them takes what is left to its stop.
        let first = match self.levels.at(start) & 1 == 1 {
            true => end - 1,
            false => start,
        };
        for unit in start..end {
            let mut width = match base > 0.0 {
                true if unit == first => base - x.float().rem_euclid(base),
                true => base,
                false => spacing,
            };
            // ShapeResult::CreateForTabulationCharacters: those behind the first are as wide as `tab-size` says, however little that is.
            if base > 0.0 && unit == first && width < space / 2.0 {
                width += base;
            }
            to.put(unit, width - self.advance(unit));
        }
    }
}

impl Breaker<'_> {
    /// How wide the hyphen is where the line would end with what it has.
    pub(crate) fn hyphen_behind(&self, raw: &[Raw]) -> LayoutUnit {
        let mut texts = raw.iter().rev();
        let last = texts.find(|part| {
            let item = &self.inline.items[part.item as usize];
            !matches!(item, Item::Open(..) | Item::Close | Item::Aside(_))
        });
        last.map_or(LayoutUnit::ZERO, |last| {
            self.measured
                .stops
                .hyphen(self.inline, last.item as usize, last.units.1)
        })
    }

    /// The line ends in a word: its last text gets a hyphen, and what stands behind it moves.
    pub(crate) fn hyphened(&self, raw: &mut [Raw]) -> LayoutUnit {
        let width = self.hyphen_behind(raw);
        if width.is_zero() {
            return width;
        }
        for part in raw.iter_mut().rev() {
            if matches!(self.inline.items[part.item as usize], Item::Text(..)) {
                part.width += width;
                part.hyphen = width;
                break;
            }
            part.left += width;
        }
        width
    }
}

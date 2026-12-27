//! css-overflow-4 §4 Overflow Ellipsis and §5.4 Legacy compatibility: -webkit-line-clamp: a line that is cut before its end and says so.
//!
//! What is cut stands where it stood, for whoever asks for places. Nothing of it is painted, and no pointer finds its text.
//!
//! Residual. Not covered: a second rectangle that Chrome 159 has a Range say for a text that is cut, that of what is left of it, and an
//! element that is edited and has the focus, which is not cut. The next diff builds: that piece among those of the text, and the focus
//! among what makes boxes. Absence shows as: `getClientRects()` with one rectangle less, and an ellipsis in a line that is written in.

use crate::fragment::{Line, Piece, Shows};
use crate::lines::{Breaker, Drawn, Faces};
use crate::style::TextStyle;
use crate::tree::Item;
use crate::unit::LayoutUnit;
use std::sync::Arc;
use unicode::segment::{Kind, Segment};

/// The sign at the end of a line, and what is left of that.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ellipsis {
    pub text: Arc<[u16]>,
    /// From the corner of the box, on the line's baseline.
    pub left: LayoutUnit,
    pub width: LayoutUnit,
    /// The piece that it stands behind, by its place in the line, and what is left of that where it is cut.
    pub behind: u32,
    pub cut: Option<Cut>,
    /// The pieces that are not painted at all.
    pub hides: Vec<u32>,
}

/// Which units of a text are left, and where.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cut {
    pub units: (u32, u32),
    /// How far right of the piece they begin.
    pub shift: LayoutUnit,
    pub width: LayoutUnit,
}

/// The line that is cut: where its content begins, from its own end or from its right where its text comes from there, and how much room
/// it has.
pub(crate) struct Room {
    pub start: LayoutUnit,
    pub width: LayoutUnit,
    /// It ends here for `-webkit-line-clamp`, whatever room there is.
    pub is_last: bool,
}

impl Ellipsis {
    /// What is painted for one of the pieces of the line: it, what is left of it, or nothing.
    pub fn left_of(&self, at: usize, piece: &Piece) -> Option<Piece> {
        let at = at as u32;
        if self.hides.contains(&at) {
            return None;
        }
        let cut = self.cut.filter(|_| at == self.behind);
        Some(cut.map_or(*piece, |cut| cut.of(piece)))
    }
}

impl Cut {
    pub fn of(&self, piece: &Piece) -> Piece {
        Piece {
            at: [piece.at[0] + self.shift, piece.at[1]],
            size: [self.width, piece.size[1]],
            shows: Shows::Text(self.units.0, self.units.1),
            ..*piece
        }
    }
}

impl Breaker<'_> {
    /// As LineTruncator of Blink has it: from the end of the line on, the first piece counts that leaves room for the sign, or a text that
    /// does once it is cut. The first one of the line stays, and at least a letter of it. None where nothing is in the room at all.
    pub(crate) fn ellipsis(
        &self,
        faces: &mut dyn Faces,
        line: &Line,
        room: &Room,
    ) -> Option<Ellipsis> {
        let text = match self.ellipsis {
            Some(text) if !text.is_empty() && !room.is_last => text.clone(),
            _ => {
                let has_sign = faces.first(self.style);
                let has_sign = has_sign.is_some_and(|face| face.glyph('\u{2026}').is_some());
                let sign = if has_sign { "\u{2026}" } else { "..." };
                sign.encode_utf16().collect()
            }
        };
        let (_, width) = sign(faces, self.style, &text, line.is_rtl);
        // From where to where the margin box of each goes that is in the flow of the line.
        let area = |piece: &Piece| match (piece.shows, &self.inline.items[piece.item as usize]) {
            (Shows::Text(..), _) => Some([piece.at[0], piece.at[0] + piece.size[0]]),
            (Shows::Box(_), Item::Atomic(_)) => {
                let left = piece.at[0] - self.margin_left(piece.item as usize);
                Some([left, left + self.wide(piece.item as usize)])
            }
            _ => None,
        };
        let pieces = line.pieces.iter().enumerate();
        let pieces = pieces.filter_map(|(at, piece)| Some((at, piece, area(piece)?)));
        let mut pieces: Vec<(usize, &Piece, [LayoutUnit; 2])> = pieces.collect();
        if !line.is_rtl {
            pieces.reverse();
        }
        let zero = LayoutUnit::ZERO;
        let mut hides = Vec::new();
        let count = pieces.len();
        for (number, (at, piece, [from, to])) in pieces.into_iter().enumerate() {
            let is_first = number + 1 == count;
            let gone = match line.is_rtl {
                true => room.start - to,
                false => from - room.start,
            };
            let rest = room.width - gone;
            let cut = match rest <= zero {
                true => None,
                false if rest - width >= to - from => Some(None),
                false if rest <= width && !is_first => None,
                false => match self.inline.items[piece.item as usize] {
                    Item::Text(..) => self.cut_text(line, piece, rest - width, is_first).map(Some),
                    _ => is_first.then_some(None),
                },
            };
            let Some(cut) = cut else {
                if !is_first {
                    hides.push(at as u32);
                }
                continue;
            };
            let ends = cut.map_or([from, to], |cut| {
                let left = piece.at[0] + cut.shift;
                [left, left + cut.width]
            });
            return Some(Ellipsis {
                text,
                left: if line.is_rtl {
                    ends[0] - width
                } else {
                    ends[1]
                },
                width,
                behind: at as u32,
                cut,
                hides,
            });
        }
        None
    }

    /// What of a text goes into so much room, or none where that is nothing of it or all: of one that is the first of its line it is a
    /// letter at least, and one less than all.
    fn cut_text(
        &self,
        line: &Line,
        piece: &Piece,
        room: LayoutUnit,
        is_first: bool,
    ) -> Option<Cut> {
        let Shows::Text(start, end) = piece.shows else {
            unreachable!("it is a text");
        };
        // The text begins at the edge that the line does, or ends there.
        let is_along = piece.is_rtl() == line.is_rtl;
        let of = |count: u32| match is_along {
            true => (start, start + count),
            false => (end - count, end),
        };
        let mut counts = self.letters(start, end);
        if !is_along {
            // From behind the first letter on, and all.
            counts.pop();
            let behind = counts.iter().rev().map(|count| end - start - count);
            counts = behind.chain([end - start]).collect();
        }
        let fits = |count: &u32| {
            let (from, to) = of(*count);
            self.measured.width(from..to) <= room
        };
        let count = match counts.partition_point(fits) {
            0 if is_first => counts[0],
            all if is_first && all == counts.len() => all.checked_sub(2).map_or(0, |at| counts[at]),
            0 => return None,
            all if all == counts.len() => return None,
            some => counts[some - 1],
        };
        let units = of(count);
        let width = self.measured.width(units.0..units.1);
        Some(Cut {
            units,
            shift: match line.is_rtl {
                true => piece.size[0] - width,
                false => LayoutUnit::ZERO,
            },
            width,
        })
    }

    /// UAX #29 §3 Grapheme Cluster Boundaries: how many units there are to the end of each letter of a text. What has no width stands on
    /// the one before it.
    fn letters(&self, start: u32, end: u32) -> Vec<u32> {
        let mut ends = Vec::new();
        let mut segment = Segment::new(Kind::Grapheme, false);
        let mut at = start;
        let units = &self.inline.units[start as usize..end as usize];
        for c in char::decode_utf16(units.iter().copied()) {
            let c = c.map_or_else(|half| half.unpaired_surrogate().into(), u32::from);
            if segment
                .push(c)
                .expect("a character is found without words")
                .is_some()
            {
                if self.measured.has_width(at) {
                    ends.push(at - start);
                }
                segment = Segment::new(Kind::Grapheme, false);
                segment.push(c).expect("it begins with this one");
            }
            at += if c > 0xFFFF { 2 } else { 1 };
        }
        ends.push(end - start);
        ends
    }
}

/// The glyphs of a sign on its line, from the left on, and its width: each part that goes one way takes a whole number of the least units.
/// It goes the way that the line does.
pub fn sign(
    faces: &mut dyn Faces,
    style: &TextStyle,
    text: &[u16],
    is_rtl: bool,
) -> (Vec<Drawn>, LayoutUnit) {
    let mut all = Vec::new();
    let mut end = LayoutUnit::ZERO;
    for (glyphs, width) in faces.runs(style, text, is_rtl) {
        let left = end.float();
        all.extend(glyphs.into_iter().map(|glyph| glyph.moved(left)));
        end += LayoutUnit::ceil_of(width);
    }
    (all, end)
}

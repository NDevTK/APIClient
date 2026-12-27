//! css-overflow-4 §4 Overflow Ellipsis and §5.4 Legacy compatibility: -webkit-line-clamp: a line that is cut before its end and says so.
//!
//! What is cut stands where it stood, for whoever asks for places. Nothing of it is painted, and no pointer finds its text.
//!
//! Residual. Not covered: a second rectangle that Chrome 159 has a Range say for a text that is cut, that of what is left of it. The next
//! diff builds: that piece among those of the text. Absence shows as: `getClientRects()` with one rectangle less.

use crate::fragment::{Line, Piece, Shows};
use crate::lines::{Breaker, Faces};
use crate::tree::Item;
use crate::unit::LayoutUnit;
use std::sync::Arc;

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
        let (_, width) = faces.line(self.style, &text);
        let width = LayoutUnit::ceil_of(width);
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
        let count = self.measured.fitting(start..end, room, is_along);
        let count = match count {
            0 if is_first => self.measured.letter(start..end, is_along),
            all if is_first && all == end - start => {
                all - self.measured.letter(start..end, !is_along)
            }
            0 => return None,
            all if all == end - start => return None,
            count => count,
        };
        let units = match is_along {
            true => (start, start + count),
            false => (end - count, end),
        };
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
}

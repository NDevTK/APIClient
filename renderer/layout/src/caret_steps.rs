//! Selection API §3 `modify()`: where a caret comes to by a character, a word, a line and so on, which the keys of a person ask for too. The
//! words and sentences are those of UAX #29; what a step comes to at the edge of a block is what Chrome 159 does.
//!
//! Residual. Not covered: a place at which a line is broken with nothing between, which is at the end of the one and the beginning of the
//! other: here it is the beginning. The next diff builds: the side with the place, as Blink's TextAffinity has it. Absence shows as: a caret
//! that stands before the last letter of such a line for the key End.

use crate::caret_flow::{Flow, Place, Row, Walk, segments};
use crate::place::Advances;
use unicode::segment::Kind;

const LINE_FEED: u16 = 0x0A;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    Character,
    Word,
    Sentence,
    Line,
    Paragraph,
    /// The end of the one that the place is in.
    LineEnd,
    SentenceEnd,
    ParagraphEnd,
    DocumentEnd,
}

fn is_space(units: &[u16], at: u32) -> bool {
    char::from_u32(units[at as usize].into()).is_some_and(char::is_whitespace)
}

fn feeds(units: &[u16], at: u32) -> bool {
    units.get(at as usize) == Some(&LINE_FEED)
}

/// The end of a word that is behind a unit, or the beginning of the one before it.
fn word(units: &[u16], at: u32, last: u32, is_on: bool) -> u32 {
    if feeds(units, if is_on { at } else { at - 1 }) {
        return if is_on { at + 1 } else { at - 1 };
    }
    let ends = segments(units, Kind::Word);
    if is_on {
        let mut ends = ends.into_iter().filter(|end| *end > at);
        let end = ends.find(|end| !is_space(units, end - 1) || feeds(units, *end));
        return end.unwrap_or(last).min(last);
    }
    let mut starts = ends.into_iter().rev().filter(|start| *start < at);
    let start =
        starts.find(|start| !is_space(units, *start) || *start > 0 && feeds(units, start - 1));
    start.unwrap_or(0)
}

fn sentence(units: &[u16], at: u32, last: u32, is_on: bool) -> u32 {
    let ends = segments(units, Kind::Sentence);
    if is_on {
        ends.into_iter()
            .find(|end| *end > at)
            .unwrap_or(last)
            .min(last)
    } else {
        ends.into_iter().rfind(|start| *start < at).unwrap_or(0)
    }
}

/// The end or the beginning of the paragraph that a unit is in.
fn paragraph(units: &[u16], at: u32, last: u32, is_on: bool) -> u32 {
    let at = at as usize;
    let is_end = |unit: &u16| *unit == LINE_FEED;
    if is_on {
        let end = units[at..].iter().position(is_end);
        end.map_or(last, |end| (at + end) as u32)
    } else {
        units[..at]
            .iter()
            .rposition(is_end)
            .map_or(0, |end| end as u32 + 1)
    }
}

/// What goes from one place to the next.
pub struct Steps<'w, 'a> {
    pub walk: &'w mut Walk<'a>,
    pub advances: Advances<'w>,
}

impl<'a> Steps<'_, 'a> {
    /// Where the caret comes to from a place, and how far right it goes on from there by lines, given how far right it came from the last.
    /// None where nothing holds a caret.
    pub fn next(
        &mut self,
        place: Place,
        by: By,
        is_on: bool,
        across: Option<f64>,
    ) -> Option<(Place, Option<f64>)> {
        let (flow, stop) = self.walk.around(place)?;
        let is_by_line = matches!(by, By::Line | By::Paragraph);
        if is_by_line {
            let across =
                across.unwrap_or_else(|| self.walk.across(&flow, stop, &mut *self.advances));
            let found = match by {
                By::Line => self.line(flow, stop, is_on, across),
                _ => self.paragraph(flow, stop, is_on, across),
            };
            let found = found.or_else(|| self.document_end(place, is_on))?;
            return Some((found, Some(across)));
        }
        let found = match by {
            By::Character => self.character(&flow, stop, is_on),
            By::Word | By::Sentence => self.segment(flow, stop, (by, is_on)),
            By::SentenceEnd => Some(self.sentence_end(flow, stop, is_on)),
            By::LineEnd => {
                let row = self.walk.row(&flow, stop);
                let row = row.map(|row| self.walk.in_row(&flow, row));
                let row = row.unwrap_or(stop..stop + 1);
                let at = if is_on { row.end - 1 } else { row.start };
                Some(flow.stops[at].place)
            }
            By::ParagraphEnd => {
                let (at, last) = (flow.stops[stop].at, last(&flow));
                Some(flow.place_at(paragraph(&flow.units, at, last, is_on)))
            }
            By::DocumentEnd => self.document_end(place, is_on),
            By::Line | By::Paragraph => unreachable!("they were asked before"),
        };
        let own = flow_place(self.walk, place);
        Some((found.or(own)?, None))
    }

    fn document_end(&mut self, from: Place, is_on: bool) -> Option<Place> {
        let flow = match from {
            Place::Field(..) => self.walk.around(from)?.0,
            Place::Tree(_) => self.walk.end(is_on)?,
        };
        let end = if is_on {
            flow.stops.last()
        } else {
            flow.stops.first()
        };
        end.map(|stop| stop.place)
    }

    fn character(&mut self, flow: &Flow<'a>, stop: usize, is_on: bool) -> Option<Place> {
        let own = match is_on {
            true => flow.stops.get(stop + 1),
            false => flow.stops[..stop].last(),
        };
        if let Some(own) = own {
            return Some(own.place);
        }
        let next = self.walk.next(flow, is_on)?;
        let stop = if is_on {
            next.stops.first()
        } else {
            next.stops.last()
        };
        stop.map(|stop| stop.place)
    }

    /// The next flow with a text, or with a line that is empty.
    fn beyond(&mut self, flow: Flow<'a>, is_on: bool) -> Option<Flow<'a>> {
        let mut flow = self.walk.next(&flow, is_on)?;
        while flow.units.is_empty() {
            flow = self.walk.next(&flow, is_on)?;
        }
        Some(flow)
    }

    fn segment(&mut self, flow: Flow<'a>, stop: usize, (by, is_on): (By, bool)) -> Option<Place> {
        let find = if by == By::Word { word } else { sentence };
        let (at, end) = (flow.stops[stop].at, last(&flow));
        if at != if is_on { end } else { 0 } {
            return Some(flow.place_at(find(&flow.units, at, end, is_on)));
        }
        let is_edge = flow.units.is_empty();
        let next = self.beyond(flow, is_on)?;
        let end = last(&next);
        let from = if is_on { 0 } else { end };
        // Beside a table it is as if one stood in what is behind, and before a sentence it is that one's beginning.
        let goes_on = end > 0 && (is_edge || !is_on && by == By::Sentence);
        Some(next.place_at(match goes_on {
            true => find(&next.units, from, end, is_on),
            false => from,
        }))
    }

    fn sentence_end(&mut self, flow: Flow<'a>, stop: usize, is_on: bool) -> Place {
        let own = flow.stops[stop];
        let (flow, at) = match flow.units.is_empty() {
            true => match self.beyond(flow, is_on) {
                Some(next) => {
                    let at = if is_on { 0 } else { last(&next) };
                    (next, at)
                }
                None => return own.place,
            },
            false => (flow, own.at),
        };
        let last = last(&flow);
        if at == if is_on { last } else { 0 } {
            return own.place;
        }
        flow.place_at(sentence(&flow.units, at, last, is_on))
    }

    /// The place in a line that is the nearest to this far right.
    fn nearest(&mut self, flow: &Flow<'a>, row: Row, across: f64) -> Option<Place> {
        let mut found: Option<(f64, Place)> = None;
        for stop in self.walk.in_row(flow, row) {
            let away = (self.walk.across(flow, stop, &mut *self.advances) - across).abs();
            if found.is_none_or(|(least, _)| away < least) {
                found = Some((away, flow.stops[stop].place));
            }
        }
        found.map(|(_, place)| place)
    }

    /// The same in the line that a place is in, or that place, where it is in none.
    fn nearest_by(&mut self, flow: &Flow<'a>, stop: usize, across: f64) -> Option<Place> {
        match self.walk.row(flow, stop) {
            Some(row) => self.nearest(flow, row, across),
            None => Some(flow.stops[stop].place),
        }
    }

    fn line(&mut self, flow: Flow<'a>, stop: usize, is_on: bool, across: f64) -> Option<Place> {
        let mut row = self.walk.beside_row(&flow, stop, is_on);
        while let Some(next) = row {
            if let Some(found) = self.nearest(&flow, next, across) {
                return Some(found);
            }
            row = self.walk.beside_line(&flow, stop, next, is_on);
        }
        let next = self.beyond(flow, is_on)?;
        let stop = if is_on { 0 } else { next.stops.len() - 1 };
        self.nearest_by(&next, stop, across)
    }

    fn paragraph(
        &mut self,
        flow: Flow<'a>,
        stop: usize,
        is_on: bool,
        across: f64,
    ) -> Option<Place> {
        let (at, last) = (flow.stops[stop].at, last(&flow));
        let edge = paragraph(&flow.units, at, last, is_on);
        let next = match is_on {
            true if edge < last => Some(edge + 1),
            false if edge > 0 => Some(edge - 1),
            _ => None,
        };
        if let Some(next) = next {
            let stop = flow.stop_at(next);
            return self.nearest_by(&flow, stop, across);
        }
        let next = self.beyond(flow, is_on)?;
        let stop = if is_on { 0 } else { next.stops.len() - 1 };
        self.nearest_by(&next, stop, across)
    }
}

/// The ends of the word or the paragraph that a place is in, as a double and a triple click choose them: at the end of a paragraph the word
/// before that, and a paragraph with what ends it. Places as `Walk::as_start` and `Walk::as_end` have them.
pub fn unit(walk: &mut Walk<'_>, place: Place, by: By) -> Option<[Place; 2]> {
    let (flow, stop) = walk.around(place)?;
    let (at, last) = (flow.stops[stop].at, last(&flow));
    let [from, to] = match by {
        By::Word => {
            let begins = paragraph(&flow.units, at, last, false);
            let is_end = at == last || feeds(&flow.units, at);
            let at = at - u32::from(is_end && at > begins);
            let ends = segments(&flow.units, Kind::Word);
            let behind = ends.partition_point(|end| *end <= at);
            let to = ends.get(behind).copied().unwrap_or(last);
            [ends[behind - 1], to.min(last)]
        }
        By::Paragraph => [false, true].map(|is_on| paragraph(&flow.units, at, last, is_on)),
        _ => [at, at],
    };
    let start = walk.as_start(&flow, flow.stop_at(from));
    let end = match by {
        By::Paragraph if to < last => walk.as_end(&flow, flow.stop_at(to + 1)),
        By::Paragraph => match walk.next(&flow, true) {
            Some(next) => walk.as_end(&next, 0),
            None => walk.as_end(&flow, flow.stop_at(to)),
        },
        _ => walk.as_end(&flow, flow.stop_at(to)),
    };
    Some([start, end])
}

/// The last unit of a flow that a caret may stand before.
fn last(flow: &Flow<'_>) -> u32 {
    flow.stops.last().expect("a flow has a place").at
}

/// The place of a caret for any place: Blink's CanonicalPosition.
pub fn flow_place(walk: &mut Walk<'_>, place: Place) -> Option<Place> {
    let (flow, stop) = walk.around(place)?;
    Some(flow.stops[stop].place)
}

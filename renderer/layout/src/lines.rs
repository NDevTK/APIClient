//! css-inline-3 §2 Inline Layout Model and css-text-3 §5 Line Breaking and Word Boundaries: the lines that an inline formatting context
//! is cut into, and where on them each item stands.
//!
//! Residual. Not covered: a rest within one formatting context; text that goes both ways, which stands in the order of its units;
//! `text-align: justify`; hyphens; and the metrics of faces that take the place of the first. The next diffs build: the lines as a
//! frame that rests at each; UAX #9 over the items; the spaces that a line of its own width shares out; and what shaping says of each.
//! Absence shows as: an Arabic page whose words stand in the wrong order, and a paragraph with a ragged edge.

use crate::breaks::opportunities;
use crate::floats::{Floats, Mark};
use crate::fragment::{Fragment, FragmentId, Line, Piece, Point, Shows};
use crate::lists;
use crate::store::One;
use crate::style::{
    BOTTOM, BoxStyle, Collapse, Family, LEFT, Length, LineHeight, RIGHT, Side, TOP, TextAlign,
    TextStyle, VerticalAlign,
};
use crate::tree::{Inline, Item};
use crate::unit::LayoutUnit;
use fonts::Face;
use std::ops::Range;
use std::sync::Arc;

/// What a line asks of the first face of a font, in whole pixels but for the last.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Metrics {
    pub ascent: LayoutUnit,
    pub descent: LayoutUnit,
    pub gap: LayoutUnit,
    pub x_height: f32,
    /// A character on the average, and from the leftmost point of any to the rightmost, in whole pixels.
    pub average: f32,
    pub span: f32,
}

/// Whether a text can be measured.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum There {
    Yes,
    /// A face of it is asked for.
    Comes,
    /// Nobody has any face.
    Never,
}

/// What texts are measured by.
pub trait Faces {
    /// Asked of each text before it is measured, or with none for the metrics alone. What is not there is asked for.
    fn there(&mut self, style: &TextStyle, units: &[u16]) -> There;
    fn metrics(&mut self, style: &TextStyle) -> Metrics;
    /// How wide each of the units is, a character's whole width with its first one, put behind what is there. Characters that are one glyph
    /// share its width evenly.
    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>);
    /// The glyphs of a range of a text, each where `advances` has it.
    fn glyphs(&mut self, style: &TextStyle, units: &[u16], range: Range<usize>) -> Vec<Drawn>;
    /// The first face that the style names, whose measures count for all of its text. None where there is no face at all.
    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>>;
    /// Takes the bytes of a face of the page's own by its number, unless it has them. Whether they are a font.
    fn own(&mut self, _: u64, _: &mut dyn FnMut() -> Vec<u8>) -> bool {
        false
    }

    /// Which face of the page's own, by its number there, a character waits for: none where one that is there has it, and nothing where
    /// that is not known yet and was asked for.
    fn wants(&mut self, style: &TextStyle, c: char) -> Option<Option<u32>> {
        let mut own = style.font.families.iter().flat_map(|family| match family {
            Family::Page(faces) => &faces[..],
            _ => &[],
        });
        let first = own.find(|face| face.is_for(c));
        Some(
            first
                .filter(|face| face.file.is_none())
                .map(|face| face.number),
        )
    }
}

/// A glyph of a text, whose origin on the baseline is so many pixels right of the text's beginning and below its baseline.
#[derive(Debug)]
pub struct Drawn {
    pub face: Arc<Face>,
    pub glyph: u16,
    pub at: [f32; 2],
}

/// Above and below a baseline.
#[derive(Clone, Copy, Debug)]
struct Height {
    ascent: LayoutUnit,
    descent: LayoutUnit,
}

/// CSS 2 §10.8.1 Leading and half-leading, the half above cut to whole pixels as Chrome 159 has it.
fn with_leading(metrics: Metrics, style: &TextStyle) -> Height {
    let own = metrics.ascent + metrics.descent;
    let height = line_height(metrics, style);
    let above = (height - own).half().floor();
    Height {
        ascent: metrics.ascent + above,
        descent: height - metrics.ascent - above,
    }
}

pub fn line_height(metrics: Metrics, style: &TextStyle) -> LayoutUnit {
    match style.line_height {
        LineHeight::Normal => metrics.ascent + metrics.descent + metrics.gap,
        LineHeight::Of(height) => height,
        LineHeight::Times(times) => LayoutUnit::round_of(style.font.size.get()).times(times.get()),
    }
}

/// The lines of a box, from its content's corner.
#[derive(Default)]
pub struct Broken {
    pub lines: Vec<Line>,
    pub height: LayoutUnit,
}

/// The texts of a formatting context measured.
pub struct Measured {
    advances: Vec<f32>,
    /// Whether a line may end before the unit, and behind the last.
    may_end: Vec<bool>,
}

impl Measured {
    pub fn new(inline: &Inline, faces: &mut dyn Faces) -> Measured {
        let mut advances = Vec::with_capacity(inline.units.len());
        let mut place = 0;
        for item in &inline.items {
            match item {
                Item::Text(start, end, style) => {
                    advances.resize(*start as usize, 0.0);
                    let units = &inline.units[*start as usize..*end as usize];
                    faces.advances(style, units, &mut advances);
                    debug_assert_eq!(advances.len(), *end as usize, "each unit has one");
                    place = *end as usize;
                }
                Item::Mark(mark, style) => {
                    let width = lists::width(*mark, faces.metrics(style), style.font.size.get());
                    advances.resize(place, 0.0);
                    advances.push(width.float());
                    place += 1;
                }
                Item::Atomic(_) | Item::Block(_) | Item::Break(_) => place += 1,
                Item::Open(..) | Item::Close | Item::Aside(_) => {}
            }
        }
        advances.resize(inline.units.len(), 0.0);
        Measured {
            advances,
            may_end: opportunities(inline),
        }
    }

    fn width(&self, units: Range<u32>) -> LayoutUnit {
        let all = &self.advances[units.start as usize..units.end as usize];
        LayoutUnit::ceil_of(all.iter().sum())
    }
}

/// The margins, borders and paddings at one side of a box.
fn edge(style: &BoxStyle, side: usize, whole: LayoutUnit) -> LayoutUnit {
    let margin = style.margin[side].as_ref();
    margin.map_or(LayoutUnit::ZERO, |margin| margin.get(whole))
        + style.border[side]
        + style.padding[side].get(whole)
}

const SPACE: u16 = 0x20;

/// Whether spaces of the text go away at both ends of a line.
fn collapses(style: &TextStyle) -> bool {
    matches!(
        style.collapse,
        Collapse::Collapse | Collapse::PreserveBreaks
    )
}

/// A part of the line before it is known how high anything is.
#[derive(Clone, Copy)]
struct Raw {
    item: u32,
    units: (u32, u32),
    left: LayoutUnit,
    width: LayoutUnit,
}

/// Where a line may end: what it has then, and what comes next.
#[derive(Clone, Copy)]
struct Stop {
    item: usize,
    unit: u32,
    place: u32,
    count: usize,
    x: LayoutUnit,
    /// The text before it that is not among the parts yet.
    text: Option<Raw>,
}

/// A box of a line, which is laid out before the line is.
#[derive(Clone, Debug)]
pub struct Boxed {
    pub style: One<BoxStyle>,
    pub id: FragmentId,
    pub fragment: Arc<Fragment>,
}

/// How far the text of a box is cut into lines.
#[derive(Default)]
pub struct Breaking {
    broken: Broken,
    /// The item and the unit that come next.
    from: (usize, u32),
    /// The inline boxes that are open there.
    open: Vec<u32>,
    /// How high the next line is thought to be: with that it may be beside more floats, and then it is gathered again.
    high: LayoutUnit,
    /// The floats at its beginning, which keep their places when it goes down.
    kept: Vec<(usize, Point)>,
    /// A block that stands next, and its place once that is known.
    block: Option<(usize, Option<Point>)>,
}

impl Breaking {
    /// The block whose place was asked for.
    pub fn block(&self) -> Option<usize> {
        self.block.map(|(item, _)| item)
    }

    /// Where its border box stands, from the corner of the lines.
    pub fn put(&mut self, at: Point) {
        self.block.as_mut().expect("it was asked for").1 = Some(at);
    }

    pub fn height(&self) -> LayoutUnit {
        self.broken.height
    }

    pub fn done(&mut self) -> Broken {
        std::mem::take(&mut self.broken)
    }
}

/// The room of a line between floats, while the line is gathered.
struct Beside<'a> {
    floats: &'a mut Floats,
    /// How far down the line begins, and how high it is thought to be.
    top: LayoutUnit,
    high: LayoutUnit,
    within: [LayoutUnit; 2],
    room: [LayoutUnit; 2],
    /// Which floats there were before each item that is one of them.
    before: Vec<(usize, Mark)>,
    /// Where the margin boxes of floats are, how many of them stand before all else, and those that have no room before the line ends.
    placed: Vec<(usize, Point)>,
    first: usize,
    /// The room that those leave.
    first_room: [LayoutUnit; 2],
    /// Something is in the line that has no room in it and could go to another one.
    is_over: bool,
    later: Vec<usize>,
}

impl Beside<'_> {
    fn width(&self) -> LayoutUnit {
        self.room[1] - self.room[0]
    }

    /// How much is put into a line: in Chrome 159 the least that there is more than it is wide, for sums of widths that are no whole ones.
    fn most(&self) -> LayoutUnit {
        self.width() + LayoutUnit::LEAST
    }

    /// The line ends before an item: the floats from there on are none of it.
    fn undo(&mut self, item: usize) {
        if let Some(first) = self.before.iter().position(|(own, _)| *own >= item) {
            self.floats.back(self.before[first].1);
            self.before.truncate(first);
            self.placed.retain(|(own, _)| *own < item);
            self.room = self
                .floats
                .room(self.top, self.top + self.high, self.within);
        }
        self.later.retain(|own| *own < item);
    }
}

/// Cuts the text into lines of a width.
pub struct Breaker<'a> {
    pub inline: &'a Inline,
    pub measured: &'a Measured,
    /// That of the box, whose text its lines begin with: CSS 2 §10.8.1 "strut".
    pub style: &'a TextStyle,
    pub width: LayoutUnit,
    /// Where the lines begin, from the corner of the box, which floats are placed from.
    pub corner: Point,
    /// Those of the boxes among the items, but for one that is out of the flow.
    pub boxes: &'a [Option<Boxed>],
}

impl Breaker<'_> {
    fn boxed(&self, item: usize) -> &Boxed {
        self.boxes[item].as_ref().expect("it is laid out first")
    }

    /// The width of a box in a line, with its margins.
    fn wide(&self, item: usize) -> LayoutUnit {
        let Boxed {
            style, fragment, ..
        } = self.boxed(item);
        let margin = |side: usize| {
            let margin = style.margin[side].as_ref();
            margin.map_or(LayoutUnit::ZERO, |margin| margin.get(self.width))
        };
        fragment.size[0] + margin(LEFT) + margin(RIGHT)
    }

    fn within(&self) -> [LayoutUnit; 2] {
        [self.corner[0], self.corner[0] + self.width]
    }

    /// Puts a float as high as it may be from a height on.
    fn float(&self, item: usize, from: LayoutUnit, floats: &mut Floats) -> Point {
        let Boxed {
            style, fragment, ..
        } = self.boxed(item);
        let margin = |side: usize| {
            let margin = style.margin[side].as_ref();
            margin.map_or(LayoutUnit::ZERO, |margin| margin.get(self.width))
        };
        let size = [
            self.wide(item),
            fragment.size[1] + margin(TOP) + margin(BOTTOM),
        ];
        let below = floats.below(style.clear);
        let from = below.map_or(from, |end| end.max(from));
        floats.put(style.float == Side::Right, size, from, self.within())
    }

    /// Goes on to the end, or to a block whose place it asks for. `floats`: those beside the lines, to which those in them come.
    pub fn step(
        &self,
        faces: &mut dyn Faces,
        floats: &mut Floats,
        breaking: &mut Breaking,
    ) -> Option<usize> {
        while let Some(item) = self.inline.items.get(breaking.from.0) {
            let place = match (item, breaking.block) {
                (Item::Block(_), Some((item, Some(at)))) if item == breaking.from.0 => Some(at),
                (Item::Block(_), _) => {
                    breaking.block = Some((breaking.from.0, None));
                    return breaking.block();
                }
                _ => None,
            };
            let from = breaking.broken.height;
            let top = self.corner[1] + from;
            let room = floats.room(top, top + breaking.high, self.within());
            let mut beside = Beside {
                within: self.within(),
                room,
                first_room: room,
                is_over: false,
                floats,
                top,
                high: breaking.high,
                before: Vec::new(),
                first: breaking.kept.len(),
                placed: std::mem::take(&mut breaking.kept),
                later: Vec::new(),
            };
            let begun = breaking.open.clone();
            let indent = match breaking.from {
                (0, 0) if !self.inline.is_behind => self.style.indent.get(self.width),
                _ => LayoutUnit::ZERO,
            };
            let mut raw = Vec::new();
            let open = &mut breaking.open;
            let (next, used) = self.line(breaking.from, indent, &mut raw, open, &mut beside);
            debug_assert!(next != breaking.from, "a line takes something");
            let Beside {
                room,
                before,
                mut placed,
                first,
                first_room,
                is_over,
                later,
                ..
            } = beside;
            let width = room[1] - room[0];
            let placing = Placing {
                breaker: self,
                faces,
                top: from,
                left: room[0] - self.corner[0],
                width,
                place,
            };
            let line = placing.line(&raw, &begun, used);
            let last = raw
                .last()
                .map(|last| &self.inline.items[last.item as usize]);
            let clear = match last {
                Some(Item::Break(clear)) => *clear,
                _ => [false; 2],
            };
            let height = line.as_ref().map_or(LayoutUnit::ZERO, |line| line.height);
            let first_width = (first_room[1] - first_room[0]).or_zero();
            let is_narrow = is_over && first_room != self.within();
            // §9.5: "if a shortened line box is too small to contain any content", it goes down, whatever floats came behind that content.
            let goes_down =
                is_narrow && used > first_width + LayoutUnit::LEAST && !height.is_zero();
            let is_higher = place.is_none()
                && height > breaking.high
                && floats.room(top, top + height, self.within()) != room;
            if goes_down || is_higher {
                let kept = &placed[..first];
                let is_new = |item: usize| kept.iter().all(|(own, _)| *own != item);
                let was = before.iter().find(|(item, _)| is_new(*item));
                was.into_iter().for_each(|(_, mark)| floats.back(*mark));
                placed.truncate(first);
                let next = floats.next(top).filter(|_| goes_down);
                if let Some(next) = next {
                    (breaking.broken.height, breaking.high) =
                        (next - self.corner[1], LayoutUnit::ZERO);
                } else {
                    breaking.high = height;
                }
                (breaking.kept, breaking.open) = (placed, begun);
                continue;
            }
            (breaking.from, breaking.high) = (next, LayoutUnit::ZERO);
            (breaking.block, breaking.broken.height) = (None, from + height);
            for item in later {
                placed.push((item, self.float(item, top + height, floats)));
            }
            if let Some(end) = floats.below(clear) {
                breaking.broken.height = breaking.broken.height.max(end - self.corner[1]);
            }
            let Some(mut line) = line else {
                continue;
            };
            for (item, at) in placed {
                let Boxed {
                    style, fragment, ..
                } = self.boxed(item);
                let own = |piece: &&mut Piece| piece.item as usize == item;
                let own = line.pieces.iter_mut().find(own);
                let own = own.expect("each float has a piece");
                own.size = fragment.size;
                own.at = [(0, LEFT), (1, TOP)].map(|(axis, side)| {
                    let margin = style.margin[side].as_ref();
                    let margin = margin.map_or(LayoutUnit::ZERO, |m| m.get(self.width));
                    at[axis] - self.corner[axis] + margin
                });
            }
            breaking.broken.lines.push(line);
        }
        None
    }

    /// Gathers one line from a place on, and says what comes next and how much of the width is used.
    fn line(
        &self,
        from: (usize, u32),
        indent: LayoutUnit,
        raw: &mut Vec<Raw>,
        open: &mut Vec<u32>,
        beside: &mut Beside<'_>,
    ) -> ((usize, u32), LayoutUnit) {
        let items = &self.inline.items;
        let (mut item, mut unit) = from;
        let mut x = indent;
        let mut stop: Option<Stop> = None;
        // Something is in the line that it cannot be without, or an edge of an inline box.
        let mut is_filled = false;
        let mut has_edge = false;
        // The last place in the text that was gone by.
        let mut place = self.place(from);
        while let Some(next) = items.get(item) {
            let may_end = is_filled && self.measured.may_end[place as usize];
            // Of the places between two boxes at one place of the text the first counts, behind all that ends there.
            let may_end = may_end && stop.is_none_or(|stop| stop.place != place);
            let here = Stop {
                item,
                unit,
                place,
                count: raw.len(),
                x,
                text: None,
            };
            match next {
                Item::Open(style, _) => {
                    if may_end {
                        stop = Some(here);
                    }
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place),
                        left: x,
                        width: LayoutUnit::ZERO,
                    });
                    let edge = edge(style, LEFT, self.width);
                    has_edge |= !edge.is_zero();
                    x += edge;
                    open.push(item as u32);
                }
                Item::Close => {
                    let begun = open.pop().expect("what ends has begun");
                    let Item::Open(style, _) = &items[begun as usize] else {
                        unreachable!("only a beginning is open");
                    };
                    let edge = edge(style, RIGHT, self.width);
                    if edge > LayoutUnit::ZERO
                        && x - self.spaces(raw) + edge > beside.most()
                        && let Some(stop) = stop
                    {
                        open.push(begun);
                        beside.undo(stop.item);
                        return self.back(stop, raw, open);
                    }
                    has_edge |= !edge.is_zero();
                    x += edge;
                    raw.push(Raw {
                        item: item as u32,
                        units: (begun, begun),
                        left: x,
                        width: LayoutUnit::ZERO,
                    });
                }
                Item::Aside(_) => {
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place),
                        left: x,
                        width: LayoutUnit::ZERO,
                    });
                    let is_known = beside.placed.iter().any(|(own, _)| *own == item);
                    let own = self.boxes[item].as_ref();
                    let own = own.filter(|own| own.style.is_floating() && !is_known);
                    if let Some(own) = own {
                        // §9.5: beside what the line has already where there is room, and else below the line.
                        let below = beside.floats.below(own.style.clear);
                        let is_first = !is_filled && !has_edge;
                        let is_there = beside.later.is_empty()
                            && below.is_none_or(|end| end <= beside.top)
                            && x - self.spaces(raw) + self.wide(item) <= beside.most();
                        if is_first || is_there {
                            beside.before.push((item, beside.floats.mark()));
                            let at = self.float(item, beside.top, beside.floats);
                            beside.placed.push((item, at));
                            if is_first {
                                beside.first = beside.placed.len();
                            }
                            let bottom = beside.top + beside.high;
                            beside.room = beside.floats.room(beside.top, bottom, self.within());
                            if is_first {
                                beside.first_room = beside.room;
                            }
                        } else {
                            beside.later.push(item);
                        }
                    }
                }
                Item::Break(_) => {
                    let used = self.used(raw, x);
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place + 1),
                        left: used,
                        width: LayoutUnit::ZERO,
                    });
                    return ((item + 1, place + 1), used);
                }
                Item::Block(_) => {
                    if !raw.is_empty() {
                        return ((item, unit), self.used(raw, x));
                    }
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place + 1),
                        left: LayoutUnit::ZERO,
                        width: self.width,
                    });
                    return ((item + 1, place + 1), self.width);
                }
                Item::Atomic(_) | Item::Mark(..) => {
                    let width = match next {
                        Item::Mark(..) => self.measured.width(place..place + 1),
                        _ => self.wide(item),
                    };
                    if may_end {
                        stop = Some(here);
                    }
                    if x + width > beside.most()
                        && let Some(stop) = stop
                    {
                        beside.undo(stop.item);
                        return self.back(stop, raw, open);
                    }
                    beside.is_over |= x + width > beside.most() && self.style.wraps;
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place + 1),
                        left: x,
                        width,
                    });
                    x += width;
                    place += 1;
                    is_filled = true;
                }
                Item::Text(start, end, style) => {
                    let mut at = unit.max(*start);
                    let is_space = |at: u32| self.inline.units[at as usize] == SPACE;
                    if collapses(style) && !is_filled {
                        while at < *end && is_space(at) {
                            at += 1;
                        }
                    }
                    let begins = at;
                    while at < *end {
                        let behind = at + 1..*end;
                        let ends = behind
                            .into_iter()
                            .find(|at| self.measured.may_end[*at as usize])
                            .unwrap_or(*end);
                        // Spaces at the end of a line take no width.
                        let mut shown = ends;
                        while collapses(style) && shown > begins && is_space(shown - 1) {
                            shown -= 1;
                        }
                        if at == begins && may_end {
                            stop = Some(here);
                        }
                        let width = self.measured.width(begins..shown);
                        if x + width > beside.most() && style.wraps {
                            if at > begins {
                                raw.push(self.text(item, begins..at, x));
                                return ((item, at), self.used(raw, x));
                            }
                            if let Some(stop) = stop {
                                beside.undo(stop.item);
                                return self.back(stop, raw, open);
                            }
                            beside.is_over = true;
                            let breaks = style.overflow_wrap != "normal"
                                || matches!(style.word_break, "break-all" | "break-word");
                            if breaks {
                                let cut = self.cut(at..ends, x, beside.most());
                                raw.push(self.text(item, begins..cut, x));
                                if cut < ends {
                                    return ((item, cut), self.used(raw, x));
                                }
                                raw.pop();
                            }
                        }
                        at = ends;
                        is_filled = true;
                        if at < *end && self.measured.may_end[at as usize] {
                            let text = self.text(item, begins..at, x);
                            stop = Some(Stop {
                                item,
                                unit: at,
                                place: at,
                                count: raw.len(),
                                x: x + text.width,
                                text: Some(text),
                            });
                        }
                    }
                    if begins < *end {
                        raw.push(self.text(item, begins..*end, x));
                        x += self.measured.width(begins..*end);
                    }
                    place = *end;
                }
            }
            (item, unit) = (item + 1, place);
        }
        ((item, unit), self.used(raw, x))
    }

    /// The place in the text at which a line begins.
    fn place(&self, (item, unit): (usize, u32)) -> u32 {
        match &self.inline.items[item] {
            Item::Text(start, ..) => unit.max(*start),
            _ => unit,
        }
    }

    /// The line ends where it could end last.
    fn back(
        &self,
        stop: Stop,
        raw: &mut Vec<Raw>,
        open: &mut Vec<u32>,
    ) -> ((usize, u32), LayoutUnit) {
        // What began or ended behind it does so on the next line.
        for part in raw.drain(stop.count..).rev() {
            match &self.inline.items[part.item as usize] {
                Item::Open(..) => {
                    open.pop();
                }
                Item::Close => open.push(part.units.0),
                _ => {}
            }
        }
        raw.extend(stop.text);
        ((stop.item, stop.unit), self.used(raw, stop.x))
    }

    /// The first unit that no longer fits into so much, one at least.
    fn cut(&self, units: Range<u32>, x: LayoutUnit, most: LayoutUnit) -> u32 {
        let mut cut = units.start + 1;
        while cut < units.end {
            let is_whole = self.measured.advances[cut as usize] > 0.0;
            let behind = cut + 1;
            if is_whole && x + self.measured.width(units.start..behind) > most {
                break;
            }
            cut = behind;
        }
        cut
    }

    fn text(&self, item: usize, units: Range<u32>, x: LayoutUnit) -> Raw {
        Raw {
            item: item as u32,
            units: (units.start, units.end),
            left: x,
            width: self.measured.width(units),
        }
    }

    /// How wide the spaces at the end of what a line has are, which take nothing there.
    fn spaces(&self, raw: &[Raw]) -> LayoutUnit {
        for part in raw.iter().rev() {
            match &self.inline.items[part.item as usize] {
                Item::Text(_, _, style) if collapses(style) => {
                    let (start, end) = part.units;
                    let units = &self.inline.units[start as usize..end as usize];
                    let shown = units.iter().rposition(|unit| *unit != SPACE);
                    let shown = shown.map_or(start, |last| start + last as u32 + 1);
                    return part.width - self.measured.width(start..shown);
                }
                Item::Close | Item::Open(..) | Item::Aside(_) => {}
                _ => break,
            }
        }
        LayoutUnit::ZERO
    }

    /// Takes the spaces off the line's end, and says how far it goes then.
    fn used(&self, raw: &mut [Raw], x: LayoutUnit) -> LayoutUnit {
        let mut taken = LayoutUnit::ZERO;
        let mut end = x;
        let mut last = raw.len();
        for part in raw.iter_mut().rev() {
            last -= 1;
            match &self.inline.items[part.item as usize] {
                Item::Text(_, _, style) => {
                    let before = part.width;
                    if collapses(style) {
                        let units = &self.inline.units;
                        while part.units.1 > part.units.0
                            && units[part.units.1 as usize - 1] == SPACE
                        {
                            part.units.1 -= 1;
                        }
                        part.width = self.measured.width(part.units.0..part.units.1);
                    }
                    taken = before - part.width;
                    end = end.max(part.left + before);
                    break;
                }
                Item::Close => {}
                Item::Open(..) | Item::Aside(_) => {}
                _ => break,
            }
        }
        // What stands behind them moves up.
        for part in raw.iter_mut().skip(last + 1) {
            part.left -= taken;
        }
        end - taken
    }
}

/// css-sizing-3 §4: how wide the lines are if each is cut wherever it may be, and if none is but where the author ends it. `boxes`: the
/// widths of the boxes among the items. `clear`: the sides at which one that floats is below others.
pub fn intrinsic(
    inline: &Inline,
    measured: &Measured,
    style: &TextStyle,
    boxes: &[Option<[LayoutUnit; 2]>],
    clear: &dyn Fn(usize) -> [bool; 2],
) -> [LayoutUnit; 2] {
    let zero = LayoutUnit::ZERO;
    let (mut least, mut most) = (zero, zero);
    // Those of the piece and of the line that are open, without the spaces at their ends, and those spaces.
    let indent = match inline.is_behind {
        true => zero,
        false => style.indent.get(zero),
    };
    let (mut piece, mut line, mut spaces) = (zero, indent, zero);
    // How wide the floats that the line is beside are: the widest of those that stand beside each other, and the last ones that do.
    let (mut beside, mut row) = (zero, zero);
    let mut place = 0;
    let mut open: Vec<&BoxStyle> = Vec::new();
    for (at, item) in inline.items.iter().enumerate() {
        if measured.may_end[place] {
            piece = zero;
        }
        let mut put = |width: LayoutUnit| {
            if width.is_zero() {
                return;
            }
            piece += width;
            line += spaces + width;
            spaces = zero;
        };
        match item {
            Item::Open(own, _) => {
                put(edge(own, LEFT, zero));
                open.push(own);
            }
            Item::Close => {
                let own = open.pop().expect("what ends has begun");
                put(edge(own, RIGHT, zero));
            }
            Item::Atomic(_) => {
                let [own, whole] = boxes[at].expect("it is measured first");
                put(own);
                line += whole - own;
                place += 1;
            }
            Item::Mark(..) => {
                put(measured.width(place as u32..place as u32 + 1));
                place += 1;
            }
            Item::Block(_) => {
                let [own, whole] = boxes[at].expect("it is measured first");
                (least, most) = (least.max(own), most.max(whole).max(line + beside));
                (piece, line, spaces) = (zero, zero, zero);
                (beside, row) = (zero, zero);
                place += 1;
            }
            Item::Break(_) => {
                most = most.max(line + beside);
                (piece, line, spaces) = (zero, zero, zero);
                (beside, row) = (zero, zero);
                place += 1;
            }
            Item::Text(start, end, own) => {
                let mut begins = *start;
                while begins < *end {
                    if measured.may_end[begins as usize] {
                        piece = zero;
                    }
                    let ends = (begins + 1..*end).find(|at| measured.may_end[*at as usize]);
                    let ends = ends.unwrap_or(*end);
                    let mut shown = ends;
                    while collapses(own)
                        && shown > begins
                        && inline.units[shown as usize - 1] == SPACE
                    {
                        shown -= 1;
                    }
                    piece += measured.width(begins..shown);
                    least = least.max(piece);
                    begins = ends;
                }
                let mut shown = *end;
                while collapses(own) && shown > *start && inline.units[shown as usize - 1] == SPACE
                {
                    shown -= 1;
                }
                if shown > *start {
                    line += spaces + measured.width(*start..shown);
                    spaces = zero;
                }
                spaces += measured.width(shown..*end);
                place = *end as usize;
            }
            Item::Aside(_) => {
                if let Some([own, whole]) = boxes[at] {
                    if clear(at) != [false; 2] {
                        row = zero;
                    }
                    least = least.max(own);
                    row += whole;
                    beside = beside.max(row);
                }
            }
        }
        least = least.max(piece);
    }
    [least, most.max(line + beside).max(least)]
}

/// css-text-3 §6.1 Text Alignment: how far a line stands from the left that leaves so much of the width. One that is wider goes over the
/// end that its text goes to.
pub(crate) fn aligned(style: &TextStyle, rest: LayoutUnit) -> LayoutUnit {
    match style.align {
        _ if rest < LayoutUnit::ZERO => {
            if style.is_rtl {
                rest
            } else {
                LayoutUnit::ZERO
            }
        }
        TextAlign::Center => rest.half(),
        TextAlign::Right => rest,
        TextAlign::End if !style.is_rtl => rest,
        TextAlign::Start | TextAlign::Justify if style.is_rtl => rest,
        _ => LayoutUnit::ZERO,
    }
}

/// A line whose parts are given their heights.
struct Placing<'a, 'b> {
    breaker: &'a Breaker<'b>,
    faces: &'a mut dyn Faces,
    top: LayoutUnit,
    /// Where the room between the floats begins, and how wide it is.
    left: LayoutUnit,
    width: LayoutUnit,
    /// That of the block which the line is made of.
    place: Option<Point>,
}

/// An inline box while a line goes through it.
struct Level<'a> {
    text: &'a TextStyle,
    metrics: Metrics,
    /// How far its baseline is below that of its group.
    baseline: LayoutUnit,
    group: usize,
    /// Its piece among those of the line.
    piece: Option<usize>,
    /// Its own height is one of the line's.
    is_counted: bool,
}

/// What is aligned among itself: that of the line's own box, and one for each that goes by the line's edges.
struct Group {
    above: LayoutUnit,
    below: LayoutUnit,
    /// It stands at the line's lower edge and not at the upper one.
    is_low: bool,
}

impl Group {
    fn take(&mut self, baseline: LayoutUnit, height: Height) {
        self.above = self.above.max(height.ascent - baseline);
        self.below = self.below.max(height.descent + baseline);
    }
}

impl<'a> Placing<'a, '_> {
    fn line(mut self, raw: &[Raw], begun: &[u32], used: LayoutUnit) -> Option<Line> {
        let items = &self.breaker.inline.items;
        let has_edge = |item: u32, side: usize| match &items[item as usize] {
            Item::Open(style, _) => {
                let margin = style.margin[side].as_ref();
                let margin = margin.map_or(LayoutUnit::ZERO, |m| m.get(self.breaker.width));
                !margin.is_zero()
                    || !style.border[side].is_zero()
                    || !style.padding[side].get(self.breaker.width).is_zero()
            }
            _ => false,
        };
        let is_shown = |raw: &Raw| match &items[raw.item as usize] {
            Item::Text(..) => raw.units.0 < raw.units.1,
            Item::Atomic(_) | Item::Block(_) | Item::Break(_) | Item::Mark(..) => true,
            Item::Open(..) => has_edge(raw.item, LEFT),
            Item::Close => has_edge(raw.units.0, RIGHT),
            Item::Aside(_) => false,
        };
        // CSS 2 §9.4.2: a line without anything is as if it were not there; one that was ended by the author is.
        let is_there = raw.iter().any(is_shown);
        let metrics = self.faces.metrics(self.breaker.style);
        let mut groups = vec![Group {
            above: -LayoutUnit::MAX,
            below: -LayoutUnit::MAX,
            is_low: false,
        }];
        let mut levels = vec![Level {
            text: self.breaker.style,
            metrics,
            baseline: LayoutUnit::ZERO,
            group: 0,
            piece: None,
            is_counted: !self.breaker.inline.counts_texts,
        }];
        if levels[0].is_counted {
            groups[0].take(LayoutUnit::ZERO, with_leading(metrics, self.breaker.style));
        }
        let rest = self.width - used;
        let shift = self.left + aligned(self.breaker.style, rest);
        let mut pieces: Vec<(Piece, usize)> = Vec::new();
        for item in begun {
            self.open(*item, shift, false, &mut levels, &mut groups, &mut pieces);
        }
        for part in raw {
            match &items[part.item as usize] {
                Item::Open(..) => {
                    let left = part.left + shift;
                    self.open(part.item, left, true, &mut levels, &mut groups, &mut pieces);
                }
                Item::Close => {
                    let level = levels.pop().expect("it began");
                    let Item::Open(style, _) = &items[part.units.0 as usize] else {
                        unreachable!("only what began ends");
                    };
                    let piece = &mut pieces[level.piece.expect("it is no root")].0;
                    let margin = style.margin[RIGHT].as_ref();
                    let margin = margin.map_or(LayoutUnit::ZERO, |m| m.get(self.breaker.width));
                    piece.size[0] = part.left + shift - margin - piece.at[0];
                }
                Item::Text(..) | Item::Break(_) | Item::Mark(..) => {
                    let level = levels.last_mut().expect("the line's own is always there");
                    if !level.is_counted && is_shown(part) {
                        level.is_counted = true;
                        let height = with_leading(level.metrics, level.text);
                        groups[level.group].take(level.baseline, height);
                    }
                    let top = level.baseline - level.metrics.ascent;
                    let piece = Piece {
                        item: part.item,
                        at: [part.left + shift, top],
                        size: [part.width, level.metrics.ascent + level.metrics.descent],
                        shows: Shows::Text(part.units.0, part.units.1),
                    };
                    pieces.push((piece, level.group));
                }
                Item::Atomic(_) => {
                    let place = part.left + shift;
                    self.atomic(part.item, place, &levels, &mut groups, &mut pieces);
                }
                Item::Block(_) => {
                    let Boxed { id, fragment, .. } = self.breaker.boxed(part.item as usize);
                    let at = self.place.expect("a block has its place before its line");
                    let size = fragment.size;
                    let height = at[1] - self.top + size[1] + fragment.behind.sum();
                    // It goes through the inline boxes around it, each of which has a part there that is as wide as the line.
                    let top = match at[1] == self.top + fragment.before.sum() {
                        true => at[1],
                        false => self.top,
                    };
                    let around = begun.iter().map(|item| Piece {
                        item: *item,
                        at: [LayoutUnit::ZERO, top],
                        size: [self.breaker.width, at[1] + size[1] - top],
                        shows: Shows::Inline,
                    });
                    let mut pieces: Vec<Piece> = around.collect();
                    pieces.push(Piece {
                        item: part.item,
                        at,
                        size,
                        shows: Shows::Box(*id),
                    });
                    return Some(Line {
                        span: [LayoutUnit::ZERO; 2],
                        top: self.top,
                        height,
                        baseline: self.top + height,
                        pieces,
                    });
                }
                Item::Aside(_) => {
                    let boxed = self.breaker.boxes[part.item as usize].as_ref();
                    let piece = Piece {
                        item: part.item,
                        at: [part.left + shift, LayoutUnit::ZERO],
                        size: boxed.map_or([LayoutUnit::ZERO; 2], |of| of.fragment.size),
                        shows: boxed.map_or(Shows::Away, |of| Shows::Box(of.id)),
                    };
                    pieces.push((piece, usize::MAX));
                }
            }
        }
        // Those that the line does not end go to its end.
        for level in levels.drain(1..) {
            let piece = &mut pieces[level.piece.expect("it is no root")].0;
            piece.size[0] = used + shift - piece.at[0];
        }
        if !is_there {
            // Its pieces have a place and no height.
            for (piece, _) in &mut pieces {
                (piece.at[1], piece.size[1]) = (LayoutUnit::ZERO, LayoutUnit::ZERO);
            }
            groups.truncate(1);
            groups[0] = Group {
                above: LayoutUnit::ZERO,
                below: LayoutUnit::ZERO,
                is_low: false,
            };
        }
        for group in &mut groups {
            if group.above == -LayoutUnit::MAX {
                (group.above, group.below) = (LayoutUnit::ZERO, LayoutUnit::ZERO);
            }
        }
        let height = |group: &Group| group.above + group.below;
        let whole = groups.iter().map(height).max().expect("the line's own");
        // As in Chrome 159 the line's own part stands at the lower end where the first of the highest boxes does.
        let highest = groups.iter().find(|group| height(group) == whole);
        groups[0].is_low = highest.is_some_and(|group| group.is_low);
        let place = |group: &Group| match group.is_low {
            true => self.top + whole - group.below,
            false => self.top + group.above,
        };
        let places: Vec<LayoutUnit> = groups.iter().map(place).collect();
        let baseline = places[0];
        let pieces = pieces.into_iter().map(|(mut piece, group)| {
            piece.at[1] += places.get(group).copied().unwrap_or(self.top);
            piece
        });
        let pieces: Vec<Piece> = pieces.collect();
        (is_there || !pieces.is_empty()).then_some(Line {
            span: [LayoutUnit::ZERO; 2],
            top: self.top,
            height: whole,
            baseline,
            pieces,
        })
    }

    /// An inline box goes on the line, `begins` with its left edge.
    fn open(
        &mut self,
        item: u32,
        left: LayoutUnit,
        begins: bool,
        levels: &mut Vec<Level<'a>>,
        groups: &mut Vec<Group>,
        pieces: &mut Vec<(Piece, usize)>,
    ) {
        let Item::Open(style, text) = &self.breaker.inline.items[item as usize] else {
            unreachable!("only what begins is open");
        };
        let metrics = self.faces.metrics(text);
        let height = with_leading(metrics, text);
        let around = levels.last().expect("the line's own is always there");
        let (baseline, group) = self.align(&style.align, height, around, text, groups);
        let has_edges = (0..4).any(|side| {
            let margin = style.margin[side].as_ref();
            !style.border[side].is_zero()
                || style.padding[side] != Length::ZERO
                || margin.is_some_and(|margin| *margin != Length::ZERO)
        });
        let is_counted = !self.breaker.inline.counts_texts || has_edges;
        if is_counted {
            groups[group].take(baseline, height);
        }
        let width = self.breaker.width;
        let margin = style.margin[LEFT].as_ref();
        let margin = margin.map_or(LayoutUnit::ZERO, |margin| margin.get(width));
        let edge = |side: usize| style.border[side] + style.padding[side].get(width);
        let piece = Piece {
            item,
            at: [
                if begins { left + margin } else { left },
                baseline - metrics.ascent - edge(TOP),
            ],
            size: [
                LayoutUnit::ZERO,
                metrics.ascent + metrics.descent + edge(TOP) + edge(BOTTOM),
            ],
            shows: Shows::Inline,
        };
        levels.push(Level {
            text,
            metrics,
            baseline,
            group,
            piece: Some(pieces.len()),
            is_counted,
        });
        pieces.push((piece, group));
    }

    fn atomic(
        &mut self,
        item: u32,
        left: LayoutUnit,
        levels: &[Level<'a>],
        groups: &mut Vec<Group>,
        pieces: &mut Vec<(Piece, usize)>,
    ) {
        let Boxed {
            style,
            id,
            fragment,
        } = self.breaker.boxed(item as usize);
        let margin = |side: usize| {
            let margin = style.margin[side].as_ref();
            margin.map_or(LayoutUnit::ZERO, |margin| margin.get(self.breaker.width))
        };
        // CSS 2 §10.8.1: without a baseline it stands on the line with its lower margin edge.
        let own = style.source.and_then(|which| fragment.baselines[which]);
        let height = match own {
            Some(own) => Height {
                ascent: margin(TOP) + own,
                descent: fragment.size[1] - own + margin(BOTTOM),
            },
            None => Height {
                ascent: margin(TOP) + fragment.size[1] + margin(BOTTOM),
                descent: LayoutUnit::ZERO,
            },
        };
        let around = levels.last().expect("the line's own is always there");
        let (baseline, group) = self.align(&style.align, height, around, around.text, groups);
        groups[group].take(baseline, height);
        let piece = Piece {
            item,
            at: [left + margin(LEFT), baseline - height.ascent + margin(TOP)],
            size: fragment.size,
            shows: Shows::Box(*id),
        };
        pieces.push((piece, group));
    }

    /// CSS 2 §10.8.1 `vertical-align`: the baseline of what is so high, and the group that it is of.
    fn align(
        &self,
        align: &VerticalAlign,
        height: Height,
        around: &Level<'_>,
        own: &TextStyle,
        groups: &mut Vec<Group>,
    ) -> (LayoutUnit, usize) {
        let size = LayoutUnit::round_of(around.text.font.size.get());
        let part = |of: i32| size.over(of) + LayoutUnit::whole(1);
        let below = match align {
            VerticalAlign::Baseline => LayoutUnit::ZERO,
            VerticalAlign::Sub => part(5),
            VerticalAlign::Super => -part(3),
            VerticalAlign::TextTop => height.ascent - around.metrics.ascent,
            VerticalAlign::TextBottom => around.metrics.descent - height.descent,
            VerticalAlign::Middle => {
                let half = LayoutUnit::round_of(around.metrics.x_height / 2.0);
                (height.ascent - height.descent).half() - half
            }
            VerticalAlign::Raised(length) => {
                let whole = line_height(around.metrics, own);
                -length.get(whole)
            }
            VerticalAlign::Top | VerticalAlign::Bottom => {
                groups.push(Group {
                    above: -LayoutUnit::MAX,
                    below: -LayoutUnit::MAX,
                    is_low: *align == VerticalAlign::Bottom,
                });
                return (LayoutUnit::ZERO, groups.len() - 1);
            }
        };
        (around.baseline + below, around.group)
    }
}

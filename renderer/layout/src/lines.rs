//! css-inline-3 §2 Inline Layout Model and css-text-3 §5 Line Breaking and Word Boundaries: the lines that an inline formatting context
//! is cut into, and where on them each item stands.
//!
//! Residual. Not covered: a rest within one formatting context; text that goes both ways, which stands in the order of its units;
//! `text-align: justify`; hyphens; and the metrics of faces that take the place of the first. The next diffs build: the lines as a
//! frame that rests at each; UAX #9 over the items; the spaces that a line of its own width shares out; and what shaping says of each.
//! Absence shows as: an Arabic page whose words stand in the wrong order, and a paragraph with a ragged edge.

use crate::breaks::opportunities;
use crate::fragment::{Fragment, FragmentId, Line, Piece, Shows};
use crate::store::One;
use crate::style::{
    BOTTOM, BoxStyle, Collapse, LEFT, Length, LineHeight, RIGHT, TOP, TextAlign, TextStyle,
    VerticalAlign,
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
    /// How wide each of the units is, a character's whole width with its first one, put behind what is there.
    fn advances(&mut self, style: &TextStyle, units: &[u16], to: &mut Vec<f32>);
    /// The glyphs of a range of a text, each where `advances` has it.
    fn glyphs(&mut self, style: &TextStyle, units: &[u16], range: Range<usize>) -> Vec<Drawn>;
    /// The first face that the style names, whose measures count for all of its text. None where there is no face at all.
    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>>;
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
        for item in &inline.items {
            if let Item::Text(start, end, style) = item {
                advances.resize(*start as usize, 0.0);
                let units = &inline.units[*start as usize..*end as usize];
                faces.advances(style, units, &mut advances);
                debug_assert_eq!(advances.len(), *end as usize, "each unit has one");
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

/// Cuts the text into lines of a width.
pub struct Breaker<'a> {
    pub inline: &'a Inline,
    pub measured: &'a Measured,
    /// That of the box, whose text its lines begin with: CSS 2 §10.8.1 "strut".
    pub style: &'a TextStyle,
    pub width: LayoutUnit,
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

    /// All lines.
    pub fn lines(&self, faces: &mut dyn Faces) -> Broken {
        let mut broken = Broken {
            lines: Vec::new(),
            height: LayoutUnit::ZERO,
        };
        let (mut item, mut unit) = (0, 0);
        // The inline boxes that are open where the line begins.
        let mut open: Vec<u32> = Vec::new();
        let mut indent = self.style.indent.get(self.width);
        while item < self.inline.items.len() {
            let mut raw = Vec::new();
            let begun = open.clone();
            let (next, used) = self.line((item, unit), indent, &mut raw, &mut open);
            debug_assert!(next != (item, unit), "a line takes something");
            (item, unit) = next;
            indent = LayoutUnit::ZERO;
            let placing = Placing {
                breaker: self,
                faces,
                top: broken.height,
            };
            if let Some(line) = placing.line(&raw, &begun, used) {
                broken.height += line.height;
                broken.lines.push(line);
            }
        }
        broken
    }

    /// Gathers one line from a place on, and says what comes next and how much of the width is used.
    fn line(
        &self,
        from: (usize, u32),
        indent: LayoutUnit,
        raw: &mut Vec<Raw>,
        open: &mut Vec<u32>,
    ) -> ((usize, u32), LayoutUnit) {
        let items = &self.inline.items;
        let (mut item, mut unit) = from;
        let mut x = indent;
        let mut stop: Option<Stop> = None;
        // Something is in the line that it cannot be without.
        let mut is_filled = false;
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
                    x += edge(style, LEFT, self.width);
                    open.push(item as u32);
                }
                Item::Close => {
                    let begun = open.pop().expect("what ends has begun");
                    let Item::Open(style, _) = &items[begun as usize] else {
                        unreachable!("only a beginning is open");
                    };
                    x += edge(style, RIGHT, self.width);
                    raw.push(Raw {
                        item: item as u32,
                        units: (begun, begun),
                        left: x,
                        width: LayoutUnit::ZERO,
                    });
                }
                Item::Aside(_) => raw.push(Raw {
                    item: item as u32,
                    units: (place, place),
                    left: x,
                    width: LayoutUnit::ZERO,
                }),
                Item::Break => {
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
                Item::Atomic(_) => {
                    let width = self.wide(item);
                    if may_end {
                        stop = Some(here);
                    }
                    if x + width > self.room()
                        && let Some(stop) = stop
                    {
                        return self.back(stop, raw, open);
                    }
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
                        if x + width > self.room() && style.wraps {
                            if at > begins {
                                raw.push(self.text(item, begins..at, x));
                                return ((item, at), self.used(raw, x));
                            }
                            if let Some(stop) = stop {
                                return self.back(stop, raw, open);
                            }
                            let breaks = style.overflow_wrap != "normal"
                                || matches!(style.word_break, "break-all" | "break-word");
                            if breaks {
                                let cut = self.cut(at..ends, x);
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

    /// How much is put into a line: in Chrome 159 the least that there is more than it is wide, for sums of widths that are no whole ones.
    fn room(&self) -> LayoutUnit {
        self.width + LayoutUnit::LEAST
    }

    /// The first unit that no longer fits, one at least.
    fn cut(&self, units: Range<u32>, x: LayoutUnit) -> u32 {
        let mut cut = units.start + 1;
        while cut < units.end {
            let is_whole = self.measured.advances[cut as usize] > 0.0;
            let behind = cut + 1;
            if is_whole && x + self.measured.width(units.start..behind) > self.room() {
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

    /// Takes the spaces off the line's end, and says how far it goes then.
    fn used(&self, raw: &mut [Raw], x: LayoutUnit) -> LayoutUnit {
        let mut taken = LayoutUnit::ZERO;
        let mut end = x;
        for part in raw.iter_mut().rev() {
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
        end - taken
    }
}

/// css-sizing-3 §4: how wide the lines are if each is cut wherever it may be, and if none is but where the author ends it. `boxes`: the
/// widths of the boxes among the items.
pub fn intrinsic(
    inline: &Inline,
    measured: &Measured,
    style: &TextStyle,
    boxes: &[Option<[LayoutUnit; 2]>],
) -> [LayoutUnit; 2] {
    let zero = LayoutUnit::ZERO;
    let (mut least, mut most) = (zero, zero);
    // Those of the piece and of the line that are open, without the spaces at their ends, and those spaces.
    let (mut piece, mut line, mut spaces) = (zero, style.indent.get(zero), zero);
    let mut place = 0;
    let mut open: Vec<&BoxStyle> = Vec::new();
    for (at, item) in inline.items.iter().enumerate() {
        if measured.may_end[place] {
            piece = zero;
        }
        let mut put = |width: LayoutUnit| {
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
            Item::Block(_) => {
                let [own, whole] = boxes[at].expect("it is measured first");
                (least, most) = (least.max(own), most.max(whole).max(line));
                (piece, line, spaces) = (zero, zero, zero);
                place += 1;
            }
            Item::Break => {
                most = most.max(line);
                (piece, line, spaces) = (zero, zero, zero);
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
            Item::Aside(_) => {}
        }
        least = least.max(piece);
    }
    [least, most.max(line).max(least)]
}

/// css-text-3 §6.1 Text Alignment: how far a line stands from the left that leaves so much of the width.
pub(crate) fn aligned(style: &TextStyle, rest: LayoutUnit) -> LayoutUnit {
    match style.align {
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
            Item::Atomic(_) | Item::Block(_) | Item::Break => true,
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
        let shift = aligned(self.breaker.style, (self.breaker.width - used).or_zero());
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
                Item::Text(..) | Item::Break => {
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
                    let Boxed {
                        style,
                        id,
                        fragment,
                    } = self.breaker.boxed(part.item as usize);
                    let margin = style.margin[LEFT].as_ref();
                    let margin = margin.map_or(LayoutUnit::ZERO, |m| m.get(self.breaker.width));
                    let before = fragment.before.sum();
                    let height = before + fragment.size[1] + fragment.behind.sum();
                    let (at, size) = ([margin, self.top + before], fragment.size);
                    // It goes through the inline boxes around it, each of which has a part there.
                    let around = begun.iter().map(|item| Piece {
                        item: *item,
                        at,
                        size,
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

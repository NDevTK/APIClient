//! css-inline-3 §2 Inline Layout Model and css-text-3 §5 Line Breaking and Word Boundaries: the lines that an inline formatting context
//! is cut into, and where on them each item stands.
//!

use crate::breaks::opportunities;
use crate::ellipsis::Room;
use crate::floats::{Floats, Mark};
use crate::fragment::{Fragment, FragmentId, Line, Piece, Point, Shows};
use crate::justify::{Justify, Spread, Widths};
use crate::lists;
use crate::stops::Stops;
use crate::store::One;
use crate::style::{
    BOTTOM, BoxStyle, Collapse, Family, LEFT, Length, LineHeight, RIGHT, Side, TOP, TextAlign,
    TextStyle, VerticalAlign,
};
use crate::tree::{Inline, Item};
use crate::unit::LayoutUnit;
use crate::visual::{self, Levels, Order, Part};
use fonts::Face;
use renderer_base::Work;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;
use std::task::Poll;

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

/// Units of a text that all go one way: from the right, or else from the left.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Units {
    pub range: Range<usize>,
    pub is_rtl: bool,
}

impl Units {
    pub fn is_from_left(range: Range<usize>) -> Units {
        Units {
            range,
            is_rtl: false,
        }
    }
}

/// The parts of a text whose letters another face has than the first, and the metrics of that.
pub type Others = Vec<(Range<usize>, Metrics)>;

/// What texts are measured by.
pub trait Faces {
    /// Asked of each text before it is measured, or with none for the metrics alone. What is not there is asked for.
    fn there(&mut self, style: &TextStyle, units: &[u16]) -> There;
    fn metrics(&mut self, style: &TextStyle) -> Metrics;
    /// How wide each of these units of a text is, a character's whole width with its first one, put behind what is there. Characters that
    /// are one glyph share its width evenly. A letter has the form that it has beside what is around the units.
    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others;
    /// The glyphs of such units, from the left on, each where `advances` has it.
    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn>;
    /// The glyphs of a text that is one line, whose paragraph goes as the style says, and how wide it is.
    fn line(&mut self, style: &TextStyle, text: &[u16]) -> (Vec<Drawn>, f32) {
        let mut all = Vec::new();
        let mut pen = 0.0;
        for (glyphs, width) in self.runs(style, text, style.is_rtl) {
            all.extend(glyphs.into_iter().map(|glyph| glyph.moved(pen)));
            pen += width;
        }
        (all, pen)
    }

    /// The parts of such a text that each go one way, from the left on, and how wide each is. `is_rtl`: the paragraph goes that way.
    fn runs(&mut self, style: &TextStyle, text: &[u16], is_rtl: bool) -> Vec<(Vec<Drawn>, f32)> {
        let mut advances = Vec::new();
        let mut runs = Vec::new();
        for units in visual::runs(text, is_rtl) {
            advances.clear();
            self.advances(style, text, units.clone(), &mut advances);
            let glyphs = self.glyphs(style, text, units);
            runs.push((glyphs, advances.iter().sum()));
        }
        runs
    }

    /// The first face that the style names, whose measures count for all of its text. None where there is no face at all.
    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>>;
    /// Takes the bytes of a face of the page's own by its number, unless it has them. Whether they are a font.
    fn own(&mut self, _: u64, _: &mut dyn FnMut() -> Vec<u8>) -> bool {
        false
    }

    /// Adds the faces of the page's own, by their numbers there, that characters wait for, each once: none for one that a face that is there has.
    /// False where that is not known of one yet and was asked for.
    fn wants(&mut self, style: &TextStyle, all: &BTreeSet<char>, to: &mut Vec<u32>) -> bool {
        for c in all {
            let mut own = style.font.families.iter().flat_map(|family| match family {
                Family::Page(faces) => &faces[..],
                _ => &[],
            });
            let first = own.find(|face| face.is_for(*c));
            let first = first.filter(|face| face.file.is_none());
            to.extend(
                first
                    .map(|face| face.number)
                    .filter(|face| !to.contains(face)),
            );
        }
        true
    }
}

/// A glyph of a text, whose origin on the baseline is so many pixels right of the text's beginning and below its baseline.
#[derive(Debug)]
pub struct Drawn {
    pub face: Arc<Face>,
    pub glyph: u16,
    /// The first unit of the letter that it is of, in the text that was given.
    pub unit: u32,
    pub at: [f32; 2],
}

impl Drawn {
    pub fn moved(self, right: f32) -> Drawn {
        Drawn {
            at: [self.at[0] + right, self.at[1]],
            ..self
        }
    }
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
    pub(crate) levels: Levels,
    /// In the order of the text.
    others: Others,
    pub(crate) stops: Stops,
}

/// How far the texts of a formatting context are measured. It rests between two items: a text of many lines has one for each that its author
/// ended.
///
/// Residual. Not covered: a rest in a text that nothing ends. The next diff builds: `Faces::advances` as a machine, which rests where
/// `fonts::shape::Shaping` does. Absence shows as: a turn that lasts long where a paragraph has a megabyte.
pub(crate) struct Measuring {
    levels: Levels,
    /// The item that comes next, and its place in the text.
    at: usize,
    place: usize,
    advances: Vec<f32>,
    others: Others,
}

impl Measuring {
    /// Those of a block container whose own style is this.
    pub fn new(inline: &Inline, style: &TextStyle) -> Measuring {
        Measuring {
            levels: Levels::of(inline, style),
            at: 0,
            place: 0,
            advances: Vec::with_capacity(inline.units.len()),
            others: Vec::new(),
        }
    }

    pub fn step(
        &mut self,
        (inline, style): (&Inline, &TextStyle),
        faces: &mut dyn Faces,
        work: &mut Work,
    ) -> Poll<Measured> {
        let Measuring {
            levels,
            at,
            place,
            advances,
            others,
        } = self;
        // A turn that has no work left comes one item further, or it would have been for nothing.
        let first = *at;
        while let Some(item) = inline.items.get(*at) {
            if *at > first && work.is_done() {
                return Poll::Pending;
            }
            *at += 1;
            match item {
                Item::Text(start, end, style) => {
                    work.charge(1 + u64::from(end - start) / 4);
                    advances.resize(*start as usize, 0.0);
                    let mut at = *start;
                    for end in levels.ends((*start, *end)) {
                        let units = Units {
                            range: at as usize..end as usize,
                            is_rtl: levels.at(at) & 1 == 1,
                        };
                        others.extend(faces.advances(style, &inline.units, units, advances));
                        at = end;
                    }
                    debug_assert_eq!(advances.len(), *end as usize, "each unit has one");
                    *place = *end as usize;
                }
                Item::Mark(mark, style) => {
                    let width = lists::width(*mark, faces.metrics(style), style.font.size.get());
                    advances.resize(*place, 0.0);
                    advances.push(width.float());
                    *place += 1;
                }
                Item::Atomic(_) | Item::Block(_) | Item::Break(_) => *place += 1,
                Item::Open(..) | Item::Close | Item::Aside(_) => {}
            }
        }
        advances.resize(inline.units.len(), 0.0);
        Poll::Ready(Measured {
            advances: std::mem::take(advances),
            may_end: opportunities(inline),
            levels: std::mem::take(levels),
            others: std::mem::take(others),
            stops: Stops::of(inline, style, faces),
        })
    }
}

impl Measured {
    fn others(&self, (start, end): (u32, u32)) -> impl Iterator<Item = Metrics> {
        let (start, end) = (start as usize, end as usize);
        // Those of a part that goes from the right stand in their order too, and each part has its own.
        let first = self.others.partition_point(|(own, _)| own.end <= start);
        let own = self.others[first..].iter();
        own.take_while(move |(own, _)| own.start < end)
            .map(|(_, metrics)| *metrics)
    }

    /// Whether a letter begins there and is not of the one before it, of which it has its width.
    pub(crate) fn has_width(&self, unit: u32) -> bool {
        self.advances[unit as usize] > 0.0
    }

    pub(crate) fn advance(&self, unit: u32) -> f32 {
        self.advances[unit as usize]
    }

    /// Each part that goes one way takes a whole number of the least units.
    pub(crate) fn width(&self, units: Range<u32>) -> LayoutUnit {
        self.width_with(units, None)
    }

    /// The same in a line that is justified.
    pub(crate) fn width_with(&self, units: Range<u32>, spread: Option<&Spread>) -> LayoutUnit {
        let mut start = units.start;
        let ends = self.levels.ends((units.start, units.end));
        ends.fold(LayoutUnit::ZERO, |sum, end| {
            let all = &self.advances[start as usize..end as usize];
            let own: f32 = all.iter().sum();
            let more = spread.map_or(0.0, |spread| spread.sum(start..end));
            start = end;
            sum + LayoutUnit::ceil_of(own + more)
        })
    }
}

/// The margins, borders and paddings at one side of a box.
pub(crate) fn edge(style: &BoxStyle, side: usize, whole: LayoutUnit) -> LayoutUnit {
    let margin = style.margin[side].as_ref();
    margin.map_or(LayoutUnit::ZERO, |margin| margin.get(whole))
        + style.border[side]
        + style.padding[side].get(whole)
}

const SPACE: u16 = 0x20;

/// Whether it takes nothing at the end of a line, or hangs behind it: of what is kept a tab does as well.
pub(crate) fn is_space(unit: u16, style: &TextStyle) -> bool {
    unit == SPACE || unit == 0x9 && hangs(style)
}
const LINE_FEED: u16 = 0x0A;

/// Whether spaces of the text go away at both ends of a line.
pub(crate) fn collapses(style: &TextStyle) -> bool {
    matches!(
        style.collapse,
        Collapse::Collapse | Collapse::PreserveBreaks
    )
}

/// css-text-3 §4.1.3 Phase II, item 4: whether spaces that are kept hang behind the end of a line that has no room for them.
pub(crate) fn hangs(style: &TextStyle) -> bool {
    style.collapse == Collapse::Preserve && style.wraps
}

/// Whether spaces at the end of a line ask for no room there.
fn trims(style: &TextStyle) -> bool {
    collapses(style) || hangs(style)
}

/// What a line that was gathered comes to.
struct Gathered {
    /// The item and the unit that come next.
    next: (usize, u32),
    /// How much of the width it takes, and how much more hangs behind its end.
    used: LayoutUnit,
    hung: LayoutUnit,
    /// It is the last of the block, or ends before a block or where the author ends it: css-text-3 §6.3.
    is_last: bool,
}

/// A part of the line before it is known how high anything is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Raw {
    pub item: u32,
    pub units: (u32, u32),
    pub left: LayoutUnit,
    pub width: LayoutUnit,
    /// How much of that the hyphen at the end of the line has.
    pub hyphen: LayoutUnit,
    /// It is spaces behind the end of the line, which no box around it reaches out for.
    pub hangs: bool,
}

/// Blink's Character::TreatAsZeroWidthSpace: a control that shows nothing, beside which letters are not spaced.
pub fn is_nothing(unit: u16) -> bool {
    matches!(unit, 0..=0x1F | 0x7F..=0x9F | 0xAD | 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)
}

/// The side at which an inline box begins, and the one at which it ends.
fn sides(style: &TextStyle) -> [usize; 2] {
    match style.is_rtl {
        true => [RIGHT, LEFT],
        false => [LEFT, RIGHT],
    }
}

/// Where a line may end: what it has then, and what comes next.
#[derive(Clone, Copy)]
struct Stop {
    /// Whether what it has then is in the room with a hyphen, if it needs one.
    fits: bool,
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
    /// Its own `text-justify`.
    pub justify: Justify,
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
    /// Set before the first line, where they are counted.
    pub clamp: Option<Clamp>,
}

/// css-overflow-4 §5.4, as Chrome 159 has it: what is left of the lines that a box shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clamp {
    /// How many come yet. It is less than nothing where one came behind the last.
    pub left: i32,
    /// How far down the last one ends that is seen, by which the box is as high as it is.
    pub end: Option<LayoutUnit>,
}

impl Clamp {
    pub fn new(left: i32) -> Clamp {
        Clamp { left, end: None }
    }

    /// Something ended there, behind which so many are left.
    pub fn goes(&mut self, left: i32, end: LayoutUnit) {
        self.left = left;
        if left <= 0 && self.end.is_none() {
            self.end = Some(end);
        }
    }
}

impl Breaking {
    /// `left`: how many lines are seen, where they are counted.
    pub fn counting(left: Option<i32>) -> Breaking {
        Breaking {
            clamp: left.map(Clamp::new),
            ..Breaking::default()
        }
    }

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
    /// What the tabs of the line add to their texts.
    tabs: Spread,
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
    /// As in `BoxStyle`.
    pub ellipsis: Option<&'a Arc<[u16]>>,
    pub cuts_middle: bool,
}

impl Breaker<'_> {
    pub(crate) fn boxed(&self, item: usize) -> &Boxed {
        self.boxes[item].as_ref().expect("it is laid out first")
    }

    pub(crate) fn margin_left(&self, item: usize) -> LayoutUnit {
        let margin = self.boxed(item).style.margin[LEFT].as_ref();
        margin.map_or(LayoutUnit::ZERO, |margin| margin.get(self.width))
    }

    /// The width of a box in a line, with its margins.
    pub(crate) fn wide(&self, item: usize) -> LayoutUnit {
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
        work: &mut Work,
    ) -> Poll<Option<usize>> {
        let first = breaking.from;
        while let Some(item) = self.inline.items.get(breaking.from.0) {
            let place = match (item, breaking.block) {
                (Item::Block(_), Some((item, Some(at)))) if item == breaking.from.0 => Some(at),
                (Item::Block(_), _) => {
                    breaking.block = Some((breaking.from.0, None));
                    return Poll::Ready(breaking.block());
                }
                _ => None,
            };
            if breaking.from != first && work.is_done() {
                return Poll::Pending;
            }
            let from = breaking.broken.height;
            let top = self.corner[1] + from;
            let room = floats.room(top, top + breaking.high, self.within());
            let mut beside = Beside {
                tabs: Spread::default(),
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
            let unit = self.place(breaking.from);
            let indent = match breaking.from {
                (0, 0) if !self.inline.is_behind => self.style.indent.get(self.width),
                _ => LayoutUnit::ZERO,
            };
            let mut raw = Vec::new();
            let open = &mut breaking.open;
            let gathered = self.line(breaking.from, indent, &mut raw, open, &mut beside);
            let Gathered {
                next,
                used: full,
                hung,
                is_last,
            } = gathered;
            debug_assert!(next != breaking.from, "a line takes something");
            work.charge(1 + u64::from(next.1.saturating_sub(unit)) / 16);
            let Beside {
                tabs,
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
            let is_rtl = self.measured.levels.is_rtl(unit);
            let (mut align, mut used) = (self.style.aligns[usize::from(is_last)], full);
            let mut spread = tabs;
            if align == TextAlign::Justify {
                align = TextAlign::Start;
                let room = width - used;
                let is_open = room > LayoutUnit::ZERO && place.is_none();
                if is_open && self.justify(&mut raw, room, is_rtl, &mut spread) {
                    used = width;
                }
            }
            let spread = (!spread.is_empty()).then_some(spread);
            let shift = aligned(align, is_rtl, width - used);
            let placing = Placing {
                breaker: self,
                faces,
                top: from,
                left: room[0] - self.corner[0],
                shift,
                spread,
                place,
            };
            let line = placing.line(&raw, &begun, (unit, indent), [used, hung]);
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
                is_narrow && full > first_width + LayoutUnit::LEAST && !height.is_zero();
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
            let block = raw.first().filter(|_| place.is_some());
            let block = block.map(|raw| self.boxed(raw.item as usize));
            let is_last = breaking.clamp.is_some_and(|clamp| clamp.left == 1);
            let is_cut = is_last || self.ellipsis.is_some() && full > width + LayoutUnit::LEAST;
            if is_cut && block.is_none() {
                let shift = room[0] - self.corner[0] + shift;
                let start = match line.is_rtl {
                    true => shift + used - indent,
                    false => shift + indent,
                };
                let width = width - indent;
                let room = Room {
                    start,
                    width,
                    is_last,
                };
                let ellipsis = self.ellipsis(faces, &line, &room);
                line.ellipsis = ellipsis.map(Box::new);
            }
            if let Some(clamp) = &mut breaking.clamp {
                let left = match block {
                    Some(own) => own.fragment.clamp.map_or(clamp.left, |[_, left]| left),
                    None if height.is_zero() => clamp.left,
                    None => clamp.left - 1,
                };
                clamp.goes(left, from + height);
            }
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
        Poll::Ready(None)
    }

    /// Gathers one line from a place on, and says what comes next and how much of the width is used.
    fn line(
        &self,
        from: (usize, u32),
        indent: LayoutUnit,
        raw: &mut Vec<Raw>,
        open: &mut Vec<u32>,
        beside: &mut Beside<'_>,
    ) -> Gathered {
        let items = &self.inline.items;
        let (mut item, mut unit) = from;
        let mut x = indent;
        let mut stop: Option<Stop> = None;
        // Something is in the line that it cannot be without, or an edge of an inline box.
        let mut is_filled = false;
        let mut has_edge = false;
        // The inline box that ended last without anything in it, which stays with what is before it.
        let mut emptied = usize::MAX;
        // The last place in the text that was gone by.
        let mut place = self.place(from);
        // Whether what is in the line last is a text that may be cut anywhere, and the last end of one, where a line ends that can end nowhere
        // else.
        let mut is_cut = false;
        let mut loose: Option<Stop> = None;
        while let Some(next) = items.get(item) {
            let may_end = is_filled && self.measured.may_end[place as usize];
            // Of the places between two boxes at one place of the text the first counts, behind all that ends there.
            let is_first = |stop: Stop| stop.place != place || stop.item >= emptied;
            let may_end = may_end && stop.is_none_or(is_first);
            // Where a hyphen has no room the line ends before.
            let hyphen = self.hyphen_behind(raw);
            let fits = hyphen.is_zero() || x + hyphen <= beside.most();
            let may_end = may_end && (fits || stop.is_none());
            let here = Stop {
                fits,
                item,
                unit,
                place,
                count: raw.len(),
                x,
                text: None,
            };
            if matches!(next, Item::Open(..) | Item::Text(..)) && std::mem::take(&mut is_cut) {
                loose = Some(here);
            }
            match next {
                Item::Open(style, text) => {
                    if may_end {
                        stop = Some(here);
                    }
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place),
                        left: x,
                        width: LayoutUnit::ZERO,
                        hyphen: LayoutUnit::ZERO,
                        hangs: false,
                    });
                    let edge = edge(style, sides(text)[0], self.width);
                    has_edge |= !edge.is_zero();
                    x += edge;
                    open.push(item as u32);
                }
                Item::Close => {
                    let begun = open.pop().expect("what ends has begun");
                    let Item::Open(style, text) = &items[begun as usize] else {
                        unreachable!("only a beginning is open");
                    };
                    let mut parts = raw.iter().rev().take_while(|part| {
                        let item = &items[part.item as usize];
                        matches!(item, Item::Open(..) | Item::Close | Item::Aside(_))
                    });
                    if parts.any(|part| part.item == begun) {
                        emptied = begun as usize;
                    }
                    let edge = edge(style, sides(text)[1], self.width);
                    if edge > LayoutUnit::ZERO
                        && x - self.spaces(raw) + edge > beside.most()
                        && let Some(stop) = stop
                    {
                        open.push(begun);
                        beside.undo(stop.item);
                        return self.back(stop, raw, open, beside);
                    }
                    has_edge |= !edge.is_zero();
                    x += edge;
                    raw.push(Raw {
                        item: item as u32,
                        units: (begun, begun),
                        left: x,
                        width: LayoutUnit::ZERO,
                        hyphen: LayoutUnit::ZERO,
                        hangs: false,
                    });
                }
                Item::Aside(_) => {
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place),
                        left: x,
                        width: LayoutUnit::ZERO,
                        hyphen: LayoutUnit::ZERO,
                        hangs: false,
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
                    let gathered =
                        self.ended(raw, [x, beside.width()], (item + 1, place + 1), true);
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place + 1),
                        left: gathered.used,
                        width: LayoutUnit::ZERO,
                        hyphen: LayoutUnit::ZERO,
                        hangs: false,
                    });
                    return gathered;
                }
                Item::Block(_) => {
                    if !raw.is_empty() {
                        return self.ended(raw, [x, beside.width()], (item, unit), true);
                    }
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place + 1),
                        left: LayoutUnit::ZERO,
                        width: self.width,
                        hyphen: LayoutUnit::ZERO,
                        hangs: false,
                    });
                    return Gathered {
                        next: (item + 1, place + 1),
                        used: self.width,
                        hung: LayoutUnit::ZERO,
                        is_last: true,
                    };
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
                        return self.back(stop, raw, open, beside);
                    }
                    beside.is_over |= x + width > beside.most() && self.style.wraps;
                    raw.push(Raw {
                        item: item as u32,
                        units: (place, place + 1),
                        left: x,
                        width,
                        hyphen: LayoutUnit::ZERO,
                        hangs: false,
                    });
                    x += width;
                    place += 1;
                    is_filled = true;
                }
                Item::Text(start, end, style) => {
                    let mut at = unit.max(*start);
                    let of = (self.inline, self.style);
                    self.measured
                        .stop_at(of, (at, *end, style), x, &mut beside.tabs);
                    let is_space = |at: u32| is_space(self.inline.units[at as usize], style);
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
                        while trims(style) && shown > begins && is_space(shown - 1) {
                            shown -= 1;
                        }
                        if at == begins && may_end {
                            stop = Some(here);
                        }
                        let width = self.width(begins..shown, &beside.tabs);
                        let is_over =
                            x + width > beside.most() && !(hangs(style) && shown == begins);
                        let breaks = is_cut_apart(style);
                        if is_over && style.wraps {
                            if let Some(stop) = stop {
                                beside.undo(stop.item);
                                let cut = self.cut_before(&stop, beside).filter(|_| breaks);
                                return self.back(cut.unwrap_or(stop), raw, open, beside);
                            }
                            let cut = match breaks {
                                true => self.cut(at..ends, x, beside.most(), &beside.tabs),
                                false => ends,
                            };
                            let has_room =
                                |cut| x + self.width(begins..cut, &beside.tabs) <= beside.most();
                            if let Some(loose) = loose.filter(|_| at == begins && !has_room(cut)) {
                                beside.undo(loose.item);
                                return self.back(loose, raw, open, beside);
                            }
                            beside.is_over = true;
                            if breaks {
                                raw.push(self.text(item, begins..cut, x, &beside.tabs));
                                if cut < ends {
                                    return self.ended(
                                        raw,
                                        [x, beside.width()],
                                        (item, cut),
                                        false,
                                    );
                                }
                                raw.pop();
                            }
                        }
                        at = ends;
                        is_filled = true;
                        let text = self.text(item, begins..at, x, &beside.tabs);
                        let hyphen = self.measured.stops.hyphen(self.inline, item, at);
                        let fits = hyphen.is_zero() || x + text.width + hyphen <= beside.most();
                        let may_end = self.measured.may_end[at as usize];
                        let new = Stop {
                            fits,
                            item,
                            unit: at,
                            place: at,
                            count: raw.len(),
                            x: x + text.width,
                            text: Some(text),
                        };
                        if at < *end && may_end && (fits || stop.is_none()) {
                            stop = Some(new);
                        } else if may_end && !fits && style.wraps {
                            // As in Chrome 159 a text that ends with a place for a hyphen has room with that, whatever comes behind it.
                            let before = stop.filter(|stop| stop.fits);
                            let cut = self.cut_before(&new, beside).filter(|_| breaks);
                            if let Some(stop) = before.or(cut) {
                                beside.undo(stop.item);
                                return self.back(stop, raw, open, beside);
                            }
                        }
                    }
                    if begins < *end {
                        let text = self.text(item, begins..*end, x, &beside.tabs);
                        x += text.width;
                        raw.push(text);
                        is_cut = style.wraps && is_cut_apart(style);
                    }
                    place = *end;
                }
            }
            (item, unit) = (item + 1, place);
        }
        self.ended(raw, [x, beside.width()], (item, unit), true)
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
        beside: &Beside<'_>,
    ) -> Gathered {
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
        self.ended(raw, [stop.x, beside.width()], (stop.item, stop.unit), false)
    }

    /// Where a text is cut that ends in a word there and has no room for the hyphen.
    fn cut_before(&self, stop: &Stop, beside: &Beside<'_>) -> Option<Stop> {
        let text = stop.text.filter(|_| !stop.fits)?;
        let (start, end) = text.units;
        let item = text.item as usize;
        let most = beside.most() - self.measured.stops.hyphen(self.inline, item, end);
        let cut = self.cut(start..end, text.left, most, &beside.tabs);
        let own = self.text(item, start..cut, text.left, &beside.tabs);
        (cut < end).then(|| Stop {
            fits: true,
            unit: cut,
            place: cut,
            x: text.left + own.width,
            text: Some(own),
            ..*stop
        })
    }

    /// The first unit that no longer fits into so much, one at least.
    fn cut(&self, units: Range<u32>, x: LayoutUnit, most: LayoutUnit, tabs: &Spread) -> u32 {
        let mut cut = units.start + 1;
        while cut < units.end {
            let is_whole = self.measured.advances[cut as usize] > 0.0;
            let behind = cut + 1;
            if is_whole && x + self.width(units.start..behind, tabs) > most {
                break;
            }
            cut = behind;
        }
        cut
    }

    fn width(&self, units: Range<u32>, tabs: &Spread) -> LayoutUnit {
        self.measured.width_with(units, Some(tabs))
    }

    fn text(&self, item: usize, units: Range<u32>, x: LayoutUnit, tabs: &Spread) -> Raw {
        Raw {
            item: item as u32,
            units: (units.start, units.end),
            left: x,
            width: self.width(units, tabs),
            hyphen: LayoutUnit::ZERO,
            hangs: false,
        }
    }

    /// How wide the spaces at the end of what a line has are, which take nothing there.
    fn spaces(&self, raw: &[Raw]) -> LayoutUnit {
        for part in raw.iter().rev() {
            match &self.inline.items[part.item as usize] {
                Item::Text(_, _, style) if trims(style) => {
                    let (start, end) = part.units;
                    let units = &self.inline.units[start as usize..end as usize];
                    let shown = units.iter().rposition(|unit| !is_space(*unit, style));
                    let shown = shown.map_or(start, |last| start + last as u32 + 1);
                    return part.width - self.measured.width(start..shown);
                }
                Item::Close | Item::Open(..) | Item::Aside(_) => {}
                _ => break,
            }
        }
        LayoutUnit::ZERO
    }

    /// The line ends with what it has, which goes so far of the room, and behind which stands `next`. `is_forced`: whatever room there is. What is taken off its end, or hangs
    /// behind it, are the spaces there.
    fn ended(
        &self,
        raw: &mut Vec<Raw>,
        [x, room]: [LayoutUnit; 2],
        next: (usize, u32),
        is_forced: bool,
    ) -> Gathered {
        let (mut taken, mut hung) = (LayoutUnit::ZERO, LayoutUnit::ZERO);
        let mut whole = x;
        let mut last = raw.len();
        // Of spaces that are one part with a text Chrome 159 has the least unit not hang.
        let mut kept = LayoutUnit::ZERO;
        for (at, part) in raw.iter_mut().enumerate().rev() {
            let style = match &self.inline.items[part.item as usize] {
                Item::Text(_, _, style) => style,
                Item::Close | Item::Open(..) | Item::Aside(_) => continue,
                _ => break,
            };
            let units = &self.inline.units[part.units.0 as usize..part.units.1 as usize];
            let shown = units.iter().rposition(|unit| !is_space(*unit, style));
            let shown = part.units.0 + shown.map_or(0, |last| last as u32 + 1);
            let width = self.measured.width(part.units.0..shown);
            whole = whole.max(part.left + part.width);
            if hangs(style) {
                hung += part.width - width;
                if shown == part.units.0 {
                    continue;
                }
                if width != part.width && part.left + part.width <= room {
                    kept = LayoutUnit::LEAST;
                }
            } else if collapses(style) && hung.is_zero() {
                taken = part.width - width;
                (part.units.1, part.width) = (shown, width);
                last = at + 1;
            }
            break;
        }
        // What stands behind them moves up.
        for part in raw.iter_mut().skip(last) {
            part.left -= taken;
        }
        whole -= taken;
        if !is_forced {
            whole += self.hyphened(raw);
        }
        self.split(raw, room);
        let used = match is_forced || hung.is_zero() {
            true => whole.min(room.max(whole - hung)),
            false => whole - hung + kept,
        };
        Gathered {
            next,
            used,
            hung: whole - used,
            is_last: is_forced,
        }
    }

    /// Kept spaces are parts of their own at the beginning of a paragraph whose lines may be broken, and behind a line that has no room for
    /// them.
    fn split(&self, raw: &mut Vec<Raw>, room: LayoutUnit) {
        let cut = |part: &Raw, units: Range<u32>, by: LayoutUnit| Raw {
            units: (units.start, units.end),
            left: part.left + by,
            width: self.measured.width(units),
            ..*part
        };
        let text = |part: &Raw| match &self.inline.items[part.item as usize] {
            Item::Text(_, _, style) => Some((style, part.units.0..part.units.1)),
            _ => None,
        };
        let is_blank = |at: u32, style: &TextStyle| is_space(self.inline.units[at as usize], style);
        let is_first = |unit: u32| {
            let before = unit.checked_sub(1);
            before.is_none_or(|before| self.inline.units[before as usize] == LINE_FEED)
        };
        let first = raw.iter().position(|part| text(part).is_some());
        if let Some(at) = first
            && let Some((style, Range { start, end })) = text(&raw[at])
            && is_first(start)
            && style.wraps
            && !collapses(style)
            && let Some(shown) = (start..end).find(|at| !is_blank(*at, style))
            && shown > start
        {
            let spaces = cut(&raw[at], start..shown, LayoutUnit::ZERO);
            let rest = cut(&raw[at], shown..end, spaces.width);
            raw.splice(at..=at, [spaces, rest]);
        }
        for at in (0..raw.len()).rev() {
            if raw[at].left + raw[at].width <= room {
                return;
            }
            let (style, Range { start, end }) = match text(&raw[at]) {
                Some(text) => text,
                None if matches!(
                    self.inline.items[raw[at].item as usize],
                    Item::Close | Item::Open(..) | Item::Aside(_)
                ) =>
                {
                    continue;
                }
                None => return,
            };
            if !hangs(style) {
                return;
            }
            let shown = (start..end).rfind(|at| !is_blank(*at, style));
            let shown = shown.map_or(start, |last| last + 1);
            if shown == start {
                raw[at].hangs = true;
                continue;
            }
            if shown < end {
                let rest = cut(&raw[at], start..shown, LayoutUnit::ZERO);
                let mut spaces = cut(&raw[at], shown..end, rest.width);
                spaces.hangs = true;
                raw.splice(at..=at, [rest, spaces]);
            }
            return;
        }
    }
}

/// css-text-3 §5.5: whether a word that no line has room for is cut.
fn is_cut_apart(style: &TextStyle) -> bool {
    style.overflow_wrap != "normal" || matches!(style.word_break, "break-all" | "break-word")
}

/// The same where a line may end between any two characters, and what is as narrow as it can be counts these places.
fn anywhere(style: &TextStyle) -> bool {
    style.wraps && (style.overflow_wrap == "anywhere" || style.word_break == "break-word")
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
    let mut open: Vec<(&BoxStyle, usize)> = Vec::new();
    // Whether what stands last is a text that may be cut anywhere.
    let mut is_cut = false;
    for (at, item) in inline.items.iter().enumerate() {
        let goes_on = matches!(item, Item::Text(..) | Item::Open(..));
        if measured.may_end[place] || goes_on && std::mem::take(&mut is_cut) {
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
            Item::Open(own, text) => {
                put(edge(own, sides(text)[0], zero));
                open.push((own, sides(text)[1]));
            }
            Item::Close => {
                let (own, side) = open.pop().expect("what ends has begun");
                put(edge(own, side, zero));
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
                let mut tabs = Spread::default();
                let x = line + spaces;
                measured.stop_at((inline, style), (*start, *end, own), x, &mut tabs);
                let width = |units: Range<u32>| measured.width_with(units, Some(&tabs));
                let mut begins = *start;
                while begins < *end {
                    if measured.may_end[begins as usize] {
                        piece = zero;
                    }
                    let ends = (begins + 1..*end).find(|at| measured.may_end[*at as usize]);
                    let ends = ends.unwrap_or(*end);
                    let mut shown = ends;
                    while trims(own)
                        && shown > begins
                        && is_space(inline.units[shown as usize - 1], own)
                    {
                        shown -= 1;
                    }
                    is_cut = anywhere(own) && begins < shown;
                    if is_cut {
                        let mut from = begins;
                        for to in begins + 1..=shown {
                            if to < shown && !measured.has_width(to) {
                                continue;
                            }
                            let before = if from == begins { piece } else { zero };
                            piece = before + width(from..to);
                            least = least.max(piece);
                            from = to;
                        }
                    } else {
                        piece += width(begins..shown);
                    }
                    let hyphen = match measured.may_end[ends as usize] && !is_cut {
                        true => measured.stops.hyphen(inline, at, ends),
                        false => zero,
                    };
                    least = least.max(piece + hyphen);
                    begins = ends;
                }
                let mut shown = *end;
                while collapses(own) && shown > *start && inline.units[shown as usize - 1] == SPACE
                {
                    shown -= 1;
                }
                if shown > *start {
                    line += spaces + width(*start..shown);
                    spaces = zero;
                }
                spaces += width(shown..*end);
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
/// end that its text goes to. `is_rtl`: which that is of the line's paragraph.
pub(crate) fn aligned(align: TextAlign, is_rtl: bool, rest: LayoutUnit) -> LayoutUnit {
    match align {
        _ if rest < LayoutUnit::ZERO => {
            if is_rtl {
                rest
            } else {
                LayoutUnit::ZERO
            }
        }
        TextAlign::Center => rest.half(),
        TextAlign::Right => rest,
        TextAlign::End if !is_rtl => rest,
        TextAlign::Start | TextAlign::Justify if is_rtl => rest,
        _ => LayoutUnit::ZERO,
    }
}

/// A line whose parts are given their heights.
struct Placing<'a, 'b> {
    breaker: &'a Breaker<'b>,
    faces: &'a mut dyn Faces,
    top: LayoutUnit,
    /// Where the room between the floats begins, and how far in it the line does.
    left: LayoutUnit,
    shift: LayoutUnit,
    spread: Option<Spread>,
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
    /// `begun`: the inline boxes that did so before the line. Its first unit, how far in it begins, how much of the width it takes and how
    /// much of it hangs behind its end.
    fn line(
        mut self,
        raw: &[Raw],
        begun: &[u32],
        (unit, indent): (u32, LayoutUnit),
        [used, hung]: [LayoutUnit; 2],
    ) -> Option<Line> {
        let inline = self.breaker.inline;
        let items = &inline.items;
        if let [only] = raw
            && let Item::Block(_) = &items[only.item as usize]
        {
            return Some(self.block(only.item, begun, unit));
        }
        let has_edge = |item: u32, side: usize| match &items[item as usize] {
            Item::Open(style, text) => {
                let side = sides(text)[side];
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
            Item::Atomic(_) | Item::Break(_) | Item::Mark(..) => true,
            Item::Block(_) => unreachable!("it is a line of its own"),
            Item::Open(..) => has_edge(raw.item, 0),
            Item::Close => has_edge(raw.units.0, 1),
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
        let measured = self.breaker.measured;
        let is_rtl = measured.levels.is_rtl(unit);
        let shift = self.left + self.shift;
        let spread = self.spread.take();
        let widths = Widths {
            measured,
            spread: spread.as_ref(),
        };
        let mut pieces: Vec<(Piece, usize)> = Vec::new();
        let begins = if is_rtl { -hung } else { indent };
        let place = (unit, begins, self.breaker.width);
        for (left, part) in Order::of((inline, widths), place, begun, raw) {
            let left = left + shift;
            let (part, level) = match part {
                Part::Begin(item, has_edge) => {
                    self.open(item, left, has_edge, &mut levels, &mut groups, &mut pieces);
                    continue;
                }
                Part::End(item, has_edge) => {
                    let level = levels.pop().expect("it began");
                    let Item::Open(style, _) = &items[item as usize] else {
                        unreachable!("only what began ends");
                    };
                    let piece = &mut pieces[level.piece.expect("it is no root")].0;
                    let margin = style.margin[RIGHT].as_ref().filter(|_| has_edge);
                    let margin = margin.map_or(LayoutUnit::ZERO, |m| m.get(self.breaker.width));
                    piece.size[0] = left - margin - piece.at[0];
                    let Shows::Inline(edges) = &mut piece.shows else {
                        unreachable!("it is that of an inline box");
                    };
                    edges[1] = has_edge;
                    continue;
                }
                Part::One(part, level) => (part, level),
            };
            match &items[part.item as usize] {
                Item::Open(..) | Item::Close | Item::Block(_) => {
                    unreachable!("they are none of the parts")
                }
                Item::Text(..) | Item::Break(_) | Item::Mark(..) => {
                    let around = levels.last_mut().expect("the line's own is always there");
                    if !around.is_counted && is_shown(&part) {
                        around.is_counted = true;
                        let height = with_leading(around.metrics, around.text);
                        groups[around.group].take(around.baseline, height);
                    }
                    // CSS 2 §10.8.1: of `normal` each face that has a letter of the text there counts, as in Chrome 159.
                    if around.text.line_height == LineHeight::Normal {
                        for metrics in measured.others(part.units) {
                            let height = with_leading(metrics, around.text);
                            groups[around.group].take(around.baseline, height);
                        }
                    }
                    let top = around.baseline - around.metrics.ascent;
                    let width = part.width - part.hyphen;
                    let [left, beside] = match level & 1 == 1 {
                        true => [left + part.hyphen, left],
                        false => [left, left + width],
                    };
                    let piece = Piece {
                        item: part.item,
                        at: [left, top],
                        size: [width, around.metrics.ascent + around.metrics.descent],
                        shows: Shows::Text(part.units.0, part.units.1),
                        level,
                    };
                    let hyphen = Piece {
                        at: [beside, top],
                        size: [part.hyphen, piece.size[1]],
                        shows: Shows::Hyphen(part.units.1),
                        ..piece
                    };
                    let mut all = [Some(piece), (!part.hyphen.is_zero()).then_some(hyphen)];
                    if level & 1 == 1 {
                        all.reverse();
                    }
                    let group = around.group;
                    pieces.extend(all.into_iter().flatten().map(|piece| (piece, group)));
                }
                Item::Atomic(_) => {
                    let left = left + Spread::before_box(spread.as_ref(), part.units.0);
                    self.atomic(part.item, left, &levels, &mut groups, &mut pieces);
                    let own = &mut pieces.last_mut().expect("it has one").0;
                    own.level = level;
                }
                Item::Aside(_) => {
                    let boxed = self.breaker.boxes[part.item as usize].as_ref();
                    let piece = Piece {
                        item: part.item,
                        at: [left, LayoutUnit::ZERO],
                        size: boxed.map_or([LayoutUnit::ZERO; 2], |of| of.fragment.size),
                        shows: boxed.map_or(Shows::Away, |of| Shows::Box(of.id)),
                        level,
                    };
                    pieces.push((piece, usize::MAX));
                }
            }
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
            ellipsis: None,
            shown: (!hung.is_zero()).then_some([shift, shift + used]),
            is_rtl,
            unit,
            spread: spread.map(Box::new),
            pieces,
        })
    }

    /// The line of a block, which goes through the inline boxes around it: each has a part there that is as wide as the line.
    fn block(self, item: u32, begun: &[u32], unit: u32) -> Line {
        let Boxed { id, fragment, .. } = self.breaker.boxed(item as usize);
        let at = self.place.expect("a block has its place before its line");
        let size = fragment.size;
        let height = at[1] - self.top + size[1] + fragment.behind.sum();
        let top = match at[1] == self.top + fragment.before.sum() {
            true => at[1],
            false => self.top,
        };
        let around = begun.iter().map(|item| Piece {
            item: *item,
            at: [LayoutUnit::ZERO, top],
            size: [self.breaker.width, at[1] + size[1] - top],
            shows: Shows::Inline([false; 2]),
            level: 0,
        });
        let mut pieces: Vec<Piece> = around.collect();
        pieces.push(Piece {
            item,
            at,
            size,
            shows: Shows::Box(*id),
            level: 0,
        });
        Line {
            span: [LayoutUnit::ZERO; 2],
            top: self.top,
            height,
            baseline: self.top + height,
            ellipsis: None,
            shown: None,
            is_rtl: false,
            unit,
            spread: None,
            pieces,
        }
    }

    /// A part of an inline box goes on the line, `begins` with its left edge.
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
        // A box that goes by the line's edges does so with all its parts.
        let by_edges = matches!(style.align, VerticalAlign::Top | VerticalAlign::Bottom);
        let mut known = pieces
            .iter()
            .filter(|(piece, _)| by_edges && piece.item == item);
        let (baseline, group) = match known.next() {
            Some((_, group)) => (LayoutUnit::ZERO, *group),
            None => self.align(&style.align, height, around, text, groups),
        };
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
            shows: Shows::Inline([begins, false]),
            level: 0,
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
            ..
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
            level: 0,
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

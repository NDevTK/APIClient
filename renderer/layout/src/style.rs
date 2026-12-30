//! What layout reads of a style, as numbers and words of its own. Two styles that differ in nothing here lay a box out alike, so a box
//! goes by these and not by its style (docs/renderer-design.md §15).

use crate::columns::style::{Breaks, ColumnStyle};
use crate::counters::{self, Says};
use crate::drawing::Port;
use crate::features;
use crate::fragment::{Extent, Point};
use crate::grid::style::{Grid, GridLine, Lines};
use crate::justify::Justify;
use crate::store::{One, Ones};
use crate::unit::LayoutUnit;
use renderer_base::hash::Seeded;
use renderer_content::store::{Name, Store};
use renderer_css::compute::{FACE, Face};
use renderer_css::containers;
use renderer_css::grammar::Grammar;
use renderer_css::numeric::Unit;
use renderer_css::style::{Computed, Style};
use renderer_css::transform;
use renderer_css::value::Item;
use std::collections::HashMap;
use std::sync::Arc;

/// A single float that is compared by its bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Float(u32);

impl Float {
    pub fn of(value: f64) -> Float {
        Float((value as f32).to_bits())
    }

    pub fn get(self) -> f32 {
        f32::from_bits(self.0)
    }
}

/// A length, or a share of one that is known later.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Length {
    Of(LayoutUnit),
    Percent(Float),
    Calculation(Computed),
}

impl Length {
    pub const ZERO: Length = Length::Of(LayoutUnit::ZERO);

    pub fn get(&self, whole: LayoutUnit) -> LayoutUnit {
        match self {
            Length::Of(length) => *length,
            Length::Percent(percent) => whole.percent(percent.get()),
            Length::Calculation(of) => LayoutUnit::of(of.length_in(whole.pixels()) as f32),
        }
    }

    /// Whether it is another one where the whole is.
    pub fn asks(&self) -> bool {
        !matches!(self, Length::Of(_))
    }
}

/// css-sizing-3 §3.2 Sizing Values.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Size {
    /// `auto`, and `none` of a greatest size.
    Auto,
    MinContent,
    MaxContent,
    FitContent,
    Stretch,
    Of(Length),
}

/// css-tables-3 §2.1.1: the parts of a table.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Part {
    Caption,
    Columns,
    Column,
    /// The rows of the first of these stand above all others, and those of the first `Foot` below.
    Head,
    Body,
    Foot,
    Row,
    Cell,
}

/// What a table and its parts say of its layout.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct TableStyle {
    /// §3.5.1: `table-layout: fixed`.
    pub is_fixed: bool,
    /// §3.5.2 `border-collapse`.
    pub is_collapsed: bool,
    /// §3.5.2.1 `border-spacing`, across and down.
    pub spacing: [LayoutUnit; 2],
    /// §3.5.3 `caption-side`: a caption stands below the rows.
    pub is_below: bool,
    /// §5.4 `visibility: collapse`.
    pub is_gone: bool,
    /// Where borders are collapsed, how much that of each side is before another as wide: §3.7.1.3. 0 is none.
    pub lines: Sides<u8>,
    /// How wide they are then.
    pub widths: Sides<LayoutUnit>,
}

impl TableStyle {
    fn of(style: &Style, widths: Sides<LayoutUnit>) -> TableStyle {
        let spacing = |name: &str| match length(style.named(name)) {
            Some(Length::Of(length)) => length,
            _ => LayoutUnit::ZERO,
        };
        let is_collapsed = word(style, "border-collapse") == "collapse";
        let rank = |side: &str| match word(style, &format!("border-{side}-style")) {
            "inset" => 1,
            "groove" => 2,
            "outset" => 3,
            "ridge" => 4,
            "dotted" => 5,
            "dashed" => 6,
            "solid" => 7,
            "double" => 8,
            "hidden" => 9,
            _ => 0,
        };
        TableStyle {
            is_fixed: word(style, "table-layout") == "fixed",
            is_collapsed,
            spacing: [
                "-webkit-border-horizontal-spacing",
                "-webkit-border-vertical-spacing",
            ]
            .map(spacing),
            is_below: word(style, "caption-side") == "bottom",
            is_gone: word(style, "visibility") == "collapse",
            lines: if is_collapsed { sides(rank) } else { [0; 4] },
            widths: if is_collapsed {
                widths
            } else {
                [LayoutUnit::ZERO; 4]
            },
        }
    }
}

/// css-display-3 §2: what the box is to those around it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Outer {
    Block,
    Inline,
    /// `contents` and `none`: it has no box.
    Contents,
    None,
}

/// And how it lays out what is in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Inner {
    Flow,
    FlowRoot,
    Flex,
    Grid,
    Table,
    /// One of a table.
    Part(Part),
    /// What is laid out as a flow although it is none.
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

/// Which boxes that are out of the flow a box is the containing block of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Holds {
    None,
    Absolute,
    All,
}

/// css-overflow-3 §3.1; `clip` is `Visible` to layout.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Overflow {
    Visible,
    /// What goes over the edge is cut off, and nothing scrolls it.
    Clip,
    Hidden,
    Scroll,
    Auto,
}

/// css-overflow-4 §3.2 `overflow-clip-margin`: the edge that `clip` cuts at, by the box that it is of and how far it is outside of that.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ClipEdge {
    pub of: ClipBox,
    pub more: LayoutUnit,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ClipBox {
    Border,
    #[default]
    Padding,
    Content,
}

impl ClipEdge {
    fn of(style: &Style) -> ClipEdge {
        let own = style.named("overflow-clip-margin");
        let of = |word: &&str| match *word {
            "border-box" => Some(ClipBox::Border),
            "content-box" => Some(ClipBox::Content),
            _ => None,
        };
        let length = own
            .items()
            .iter()
            .find_map(|item| own.values().number(*item));
        ClipEdge {
            of: words(own).iter().find_map(of).unwrap_or_default(),
            more: LayoutUnit::of(length.map_or(0.0, |(length, _)| length as f32)),
        }
    }
}

/// CSS 2 §9.5 Floats: the side that the box goes to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    None,
    Left,
    Right,
}

/// The four sides from the top on, as the clock goes.
pub type Sides<T> = [T; 4];
pub const TOP: usize = 0;
pub const RIGHT: usize = 1;
pub const BOTTOM: usize = 2;
pub const LEFT: usize = 3;

/// css-transforms-2 §3.1 Current Transformation Matrix in the plane, of a box of any size: what it does to a point is a sum of parts that
/// go by the size.
///
/// Residual. Not covered: the `perspective` of the box around, by which Chrome 159 has a box reach less far or further as well. The next diff
/// builds: the reach of such a box from its children and `space::Scene`, as its fragment is made. Absence shows as: a page whose ground is moved
/// away and made larger, which can be scrolled further than it is long.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Moves {
    /// Where the unit vectors go.
    turns: [[Float; 2]; 2],
    /// Where the corner goes, and how much further with each pixel of the width and of the height.
    shifts: [[Float; 2]; 3],
}

impl Moves {
    fn of(style: &Style) -> Option<Moves> {
        let of = |size| transform::of(style, size).map(|map| map.flat().0);
        let [x, y, corner] = of([0.0; 2])?;
        let further = |size| {
            let [.., at] = of(size).expect("it has one in any size");
            [0, 1].map(|axis: usize| Float::of(at[axis] - corner[axis]))
        };
        let of = |column: [f64; 3]| [column[0], column[1]].map(Float::of);
        Some(Moves {
            turns: [x, y].map(of),
            shifts: [of(corner), further([1.0, 0.0]), further([0.0, 1.0])],
        })
    }

    /// The rectangle around what this one becomes in a box of a size.
    pub fn extent(&self, size: Point, of: Extent) -> Extent {
        let ([width, height], from, to) = (
            size.map(LayoutUnit::float),
            of.from.map(LayoutUnit::float),
            of.to.map(LayoutUnit::float),
        );
        let ends = [0, 1].map(|axis: usize| {
            let [corner, by_width, by_height] = self.shifts.map(|shift| shift[axis].get());
            let at = corner + by_width * width + by_height * height;
            let sides = [0, 1].map(|side: usize| {
                let by = self.turns[side][axis].get();
                [by * from[side], by * to[side]]
            });
            let sum = |pick: fn(f32, f32) -> f32| {
                let sides = sides.map(|[a, b]| pick(a, b));
                LayoutUnit::of(at + sides[0] + sides[1])
            };
            [sum(f32::min), sum(f32::max)]
        });
        Extent {
            from: ends.map(|[from, _]| from),
            to: ends.map(|[_, to]| to),
        }
    }
}

/// The values that a box itself is laid out by.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct BoxStyle {
    /// `Style::zoom`, for what has a size that no style says. 1 for an anonymous box.
    pub zoom: Float,
    pub outer: Outer,
    pub inner: Inner,
    pub is_list_item: bool,
    /// It is the marker beside a list item: see `lists`.
    pub is_marker: bool,
    pub position: Position,
    /// But for what `will-change` says, which is in that of a box: see `Holds::of`.
    pub holds: Holds,
    /// It was inline before it was taken out of the flow, so it would stand in a line.
    pub was_inline: bool,
    pub float: Side,
    /// `clear`: left and right.
    pub clear: [bool; 2],
    pub margin: Sides<Option<Length>>,
    pub border: Sides<LayoutUnit>,
    pub padding: Sides<Length>,
    pub inset: Sides<Option<Length>>,
    /// Width and height, and the least and the greatest of each.
    pub size: [Size; 2],
    pub least: [Size; 2],
    pub most: [Size; 2],
    /// `box-sizing: border-box`.
    pub by_border: bool,
    /// Across and down.
    pub overflow: [Overflow; 2],
    /// Where it cuts what both axes have `Overflow::Clip` for.
    pub clip_edge: ClipEdge,
    /// css-scrollbars-1 §3: how wide a scroll bar is.
    pub bar: LayoutUnit,
    pub ratio: Option<(Float, bool)>,
    pub align: VerticalAlign,
    /// css-inline-3 §4.2.1 `baseline-source`: which baseline it has as a box in a line, the first or the last. None: its lower edge.
    pub source: Option<usize>,
    /// It is the root or its body in quirks mode, which are as high as what is around them where nothing says how high.
    pub fills: bool,
    /// CSS 2 §9.2.1.1: percentages in it are of the box around it.
    pub is_anonymous: bool,
    /// css-contain-2 §3.1 Size Containment: how wide and how high its content is taken to be, whatever is in it.
    pub contained: [Option<LayoutUnit>; 2],
    /// css-conditional-5 §5.1 `container-type`: the axes along which what is in it may ask for its size.
    pub container: [bool; 2],
    /// §3.3 Layout Containment.
    pub is_alone: bool,
    /// css-contain-3 §4.1 `content-visibility: hidden`: nothing in it is painted or hit. It is laid out all the same, for who asks for a
    /// place in it.
    pub skips: bool,
    /// css-position-4 §3: it is in the top layer, so the window holds it.
    pub is_top: bool,
    /// SVG 2 §12.4: it stands in a drawing, which says where: see `Laid::drawn`.
    pub is_drawn: bool,
    /// Its transform, by which it reaches further or less far for the boxes around it.
    pub moves: Option<Moves>,
    /// How it lays out its items, of a flex container, and what it says as an item itself.
    pub flex: Option<Flex>,
    /// The same of a grid container.
    pub grid: Option<Arc<Grid>>,
    /// Of a table and its parts.
    pub table: Option<Arc<TableStyle>>,
    /// Of a multi-column container.
    pub columns: Option<Arc<ColumnStyle>>,
    pub breaks: Breaks,
    pub item: ItemStyle,
    /// `justify-items`, for the blocks in it. None for `normal`.
    pub justify_items: Option<Aligned>,
    /// `align-content`, for what is in it as one where it is a block or a cell, and whether that is so where it is higher than the box.
    /// None for `normal`.
    pub standing: Option<(Standing, bool)>,
    /// css-overflow-4 §4: what stands at the end of a line that goes over the edge of the box, or nothing for the sign of the font. None where
    /// it is clipped alone.
    pub ellipsis: Option<Arc<[u16]>>,
    /// `-webkit-line-clamp`, where the lines are counted.
    pub clamp: Option<u32>,
    /// Of a `fieldset`: that of its anonymous content box, which has the values that are not the fieldset's own.
    pub inside: Option<One<BoxStyle>>,
    /// It is of a `legend`: see `fieldset`.
    pub is_legend: bool,
    /// Its text is cut in the middle and not at its end, as Chrome 159 has it for the names of files.
    pub cuts_middle: bool,
    /// It is an item of a list box, whose rows are as high as the highest of them.
    pub is_row: bool,
}

/// css-align-3 §5.1.1 Block Containers (Including Table Cells): where in its height a box has what is in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Standing {
    Top,
    Middle,
    Bottom,
    /// In a cell alone.
    Baseline,
}

/// css-align-3 §4 to §6: where items or lines go in what is left of an axis.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Align {
    /// `normal`.
    Normal,
    Stretch,
    Start,
    End,
    /// Those of the item, whose text may go another way than its container's: see `Align::of_item`.
    SelfStart,
    SelfEnd,
    /// The start and the end of the flex container's own axis.
    FlexStart,
    FlexEnd,
    Center,
    Left,
    Right,
    Baseline,
    LastBaseline,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl Align {
    /// css-align-3 §4.1 `self-start` and `self-end` of an item, along the axis 0 across or 1 down.
    pub(crate) fn of_item(self, axis: usize, is_rtl: bool) -> Align {
        match (self, axis) {
            (Align::SelfStart, 1) => Align::Start,
            (Align::SelfEnd, 1) => Align::End,
            (Align::SelfStart, _) if is_rtl => Align::Right,
            (Align::SelfStart, _) => Align::Left,
            (Align::SelfEnd, _) if is_rtl => Align::Left,
            (Align::SelfEnd, _) => Align::Right,
            _ => self,
        }
    }
}

/// An alignment, and whether it is `safe`: what is larger than its place begins with it.
pub type Aligned = (Align, bool);

/// css-flexbox-1 §5 and §8, and css-align-3 §8 Gaps Between Boxes.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Flex {
    /// It is a `-webkit-box`, in which all that is inline between two blocks is one item.
    pub is_old: bool,
    pub is_column: bool,
    pub is_reversed: bool,
    pub wraps: bool,
    /// `wrap-reverse`.
    pub is_wrap_reversed: bool,
    pub justify: Aligned,
    pub items: Aligned,
    pub lines: Aligned,
    /// Between columns, and between rows.
    pub gaps: [Length; 2],
}

/// css-flexbox-1 §5.4 and §7.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ItemStyle {
    pub order: i32,
    pub grow: Float,
    pub shrink: Float,
    pub basis: Basis,
    /// None for `auto`: `justify-self` and `align-self`.
    pub justify: Option<Aligned>,
    pub align: Option<Aligned>,
    /// Whether each says `unsafe`, and whether the text of the box goes from the right, for a box that is out of the flow.
    pub is_unsafe: [bool; 2],
    pub is_rtl: bool,
    /// css-grid-2 §8.3: between which lines it stands, where it says any.
    pub lines: Option<Arc<Lines>>,
}

impl Default for ItemStyle {
    fn default() -> ItemStyle {
        ItemStyle {
            order: 0,
            grow: Float::of(0.0),
            shrink: Float::of(1.0),
            basis: Basis::Of(Size::Auto),
            justify: None,
            align: None,
            is_unsafe: [false; 2],
            is_rtl: false,
            lines: None,
        }
    }
}

/// `flex-basis`, where `auto` is the item's own size.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Basis {
    Content,
    Of(Size),
}

/// CSS 2 §10.8.1 `vertical-align`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum VerticalAlign {
    Baseline,
    Sub,
    Super,
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
    /// A distance upwards; percentages are of the line's height.
    Raised(Length),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TextAlign {
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
}

/// css-text-4 §3: `white-space-collapse`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Collapse {
    Collapse,
    Preserve,
    PreserveBreaks,
    BreakSpaces,
}

/// CSS 2 §10.8 `line-height`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LineHeight {
    Normal,
    /// So many times the size of the text, or so many pixels.
    Times(Float),
    Of(LayoutUnit),
}

/// What a text is laid out by, nearly all of it inherited.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct TextStyle {
    pub font: Arc<Font>,
    pub line_height: LineHeight,
    pub letter_spacing: Float,
    pub word_spacing: Float,
    pub collapse: Collapse,
    pub wraps: bool,
    /// `text-align`, and what `text-align-last` makes of it for the last line.
    pub aligns: [TextAlign; 2],
    pub justify: Justify,
    /// Whether a word may be parted, with this hyphen, or none for that which the font has.
    pub is_hyphened: bool,
    pub hyphen: Option<Arc<[u16]>>,
    /// It is `-webkit-left` or the like, by which the blocks go too.
    pub divides: bool,
    pub indent: Length,
    pub is_rtl: bool,
    /// `unicode-bidi`, which is that of the box alone and not inherited.
    pub bidi: &'static str,
    pub tab_size: LineHeight,
    pub transform: Vec<&'static str>,
    pub word_break: &'static str,
    /// `overflow-wrap`: `normal`, `break-word` or `anywhere`.
    pub overflow_wrap: &'static str,
    pub line_break: &'static str,
    /// css-break-3 §3.3 `orphans` and `widows`.
    pub kept: [u32; 2],
}

/// What a face is chosen by, and its size in pixels.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Font {
    pub size: Float,
    pub weight: Float,
    /// In percent.
    pub stretch: Float,
    pub is_italic: bool,
    /// §7.3 Synthesized faces: whether one may be made bold where there is none, and slanted.
    pub makes: [bool; 2],
    /// css-fonts-4 §8.2 `font-optical-sizing`: whether a font with the axis `opsz` is taken at the text's size.
    pub is_optical: bool,
    /// §8.3 `font-variation-settings`: axes and their values.
    pub axes: Vec<([u8; 4], Float)>,
    /// §6: features and their values, of which the last of a tag counts.
    pub features: Vec<([u8; 4], u32)>,
    /// Names, and the generic ones with a mark: the last that two are compared by, since most of a page have the same.
    pub families: Vec<Family>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Family {
    Named(String),
    Generic(&'static str),
    /// Those of the page's own by this name that match the text's style the best, the last of a page first. A character has the first of
    /// them that is for it.
    Page(Arc<[PageFace]>),
}

/// css-fonts-4 §4 Font Resources: a face that a page has by itself.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct PageFace {
    /// By which who gave it knows it.
    pub number: u32,
    /// Its bytes, once they are there, as `FaceTable` numbers them.
    pub file: Option<u64>,
    /// The least and the greatest of each that it is for, the width in percent.
    pub weight: [Float; 2],
    pub stretch: [Float; 2],
    pub is_italic: bool,
    /// §4.5 Character range: the characters that it is for, or none for all.
    pub ranges: Option<Arc<[(u32, u32)]>>,
}

impl PageFace {
    pub fn is_for(&self, c: char) -> bool {
        let c = u32::from(c);
        let ranges = self.ranges.as_ref();
        ranges.is_none_or(|all| all.iter().any(|(from, to)| (*from..=*to).contains(&c)))
    }
}

/// The faces of a page by the names of their families in lower case, in the order of the page.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct PageFaces(pub Vec<(String, Vec<PageFace>)>);

impl PageFaces {
    /// §5.2 Matching font styles: by the width, then the slant, then the weight.
    fn matching(&self, name: &str, font: &Font) -> Option<Family> {
        let name = name.to_lowercase();
        let (_, all) = self.0.iter().find(|(own, _)| *own == name)?;
        /// How far a value is from a range: what is on the side that is looked at first is nearer than all on the other.
        fn far([from, to]: [Float; 2], at: f32, is_less_first: bool) -> f32 {
            let (from, to) = (from.get(), to.get());
            let (by, is_first) = match () {
                () if at < from => (from - at, !is_less_first),
                () if at > to => (at - to, is_less_first),
                () => return 0.0,
            };
            if is_first { by } else { by + 1e5 }
        }
        let least = |far: &dyn Fn(&PageFace) -> f32, of: Vec<&PageFace>| -> Vec<PageFace> {
            let least = of
                .iter()
                .map(|face| far(face))
                .fold(f32::INFINITY, f32::min);
            let of = of.into_iter().filter(|face| far(face) == least);
            of.cloned().collect()
        };
        let (stretch, weight) = (font.stretch.get(), font.weight.get());
        let all = least(
            &|face| far(face.stretch, stretch, stretch <= 100.0),
            all.iter().collect(),
        );
        let slant = |face: &PageFace| f32::from(u8::from(face.is_italic != font.is_italic));
        let all = least(&slant, all.iter().collect());
        let mut all = least(
            &|face| {
                // From 400 to 500 those up to 500 come first.
                let [from, _] = face.weight;
                let is_near =
                    (400.0..=500.0).contains(&weight) && from.get() > weight && from.get() <= 500.0;
                match is_near {
                    true => from.get() - weight,
                    false => far(face.weight, weight, weight <= 500.0) * 2.0,
                }
            },
            all.iter().collect(),
        );
        all.reverse();
        Some(Family::Page(all.into()))
    }
}

/// What layout reads of one style.
#[derive(Clone, Debug)]
pub struct Styled {
    pub own: One<BoxStyle>,
    pub text: One<TextStyle>,
    /// What it says of counters, if anything.
    pub counts: Option<Arc<Vec<(Name, Says)>>>,
}

/// Every such value once, so that they are compared by their places.
#[derive(Default)]
pub struct Styles {
    boxes: Ones<BoxStyle>,
    texts: Ones<TextStyle>,
    fonts: Ones<Font>,
    /// The page's faces, and their number among all that it had.
    faces: (Arc<PageFaces>, u32),
    known: HashMap<Arc<PageFaces>, u32, Seeded>,
    /// By the places of the styles, which stand beside them, and by the number of the faces.
    read: HashMap<(usize, u32), (Arc<Style>, Styled), Seeded>,
}

impl Styles {
    pub fn of(&mut self, store: &Store, style: &Arc<Style>) -> Styled {
        let place = (Arc::as_ptr(style) as usize, self.faces.1);
        if let Some((_, styled)) = self.read.get(&place) {
            return styled.clone();
        }
        let mut own = BoxStyle::of(style);
        own.table_part(style);
        // css-multicol-1 §2: a block container, which begins a formatting context then.
        if matches!(own.inner, Inner::Flow | Inner::FlowRoot) && own.outer != Outer::None {
            own.columns = ColumnStyle::of(style).map(Arc::new);
        }
        own.holds = Holds::of(store, style);
        own.grid = (own.inner == Inner::Grid).then(|| Arc::new(Grid::of(store, style)));
        let lines = crate::grid::style::lines(store, style);
        let says = lines.iter().flatten().any(|line| *line != GridLine::Auto);
        own.item.lines = says.then(|| Arc::new(lines));
        let mut text = TextStyle::of(store, style, &self.faces.0);
        // Two that share a font have it in one place, or each look for its faces would compare all that it says.
        text.font = self.fonts.share(text.font);
        let styled = Styled {
            own: self.boxes.put(own),
            text: self.texts.put(text),
            counts: Some(counters::said(style))
                .filter(|all| !all.is_empty())
                .map(Arc::new),
        };
        self.read.insert(place, (style.clone(), styled.clone()));
        styled
    }

    /// Reads styles from now on with these faces of the page.
    pub fn with(&mut self, faces: &Arc<PageFaces>) {
        if !Arc::ptr_eq(&self.faces.0, faces) {
            let next = self.known.len() as u32 + 1;
            let number = match faces.0.is_empty() {
                true => 0,
                false => *self.known.entry(faces.clone()).or_insert(next),
            };
            self.faces = (faces.clone(), number);
        }
    }

    /// How many styles were read.
    pub fn len(&self) -> usize {
        self.read.len()
    }

    pub fn is_empty(&self) -> bool {
        self.read.is_empty()
    }

    /// The window takes the overflow of the root or its body for its own.
    pub fn without_overflow(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        own.overflow = [Overflow::Visible; 2];
        of.own = self.boxes.put(own);
    }

    /// For a box of the top layer.
    pub fn on_top(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        debug_assert!(own.is_out_of_flow(), "`Styles` takes it out of the flow");
        own.is_top = true;
        of.own = self.boxes.put(own);
    }

    /// For a `fieldset`.
    pub fn fieldset(&mut self, of: &mut Styled, style: &Style) {
        // It is no part of a table, whatever `display` says.
        let own = match of.own.table {
            Some(_) => BoxStyle {
                holds: of.own.holds,
                ..BoxStyle::of(style)
            },
            None => BoxStyle::clone(&of.own),
        };
        let [mut own, content] = own.divide();
        own.inside = Some(self.boxes.put(content));
        of.own = self.boxes.put(own);
    }

    /// For a `legend`.
    pub fn legend(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        own.is_legend = true;
        of.own = self.boxes.put(own);
    }

    /// For a control that has a block of its own in it, whatever `display` says.
    pub fn block(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        own.inner = match own.inner {
            Inner::Flow => Inner::Flow,
            _ => Inner::FlowRoot,
        };
        (own.flex, own.grid, own.table, own.columns) = (None, None, None, None);
        of.own = self.boxes.put(own);
    }

    /// For the names of files.
    pub fn cut_middle(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        own.cuts_middle = true;
        of.own = self.boxes.put(own);
    }

    /// For an item of a list box.
    pub fn row(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        own.is_row = true;
        of.own = self.boxes.put(own);
    }

    /// For what is no part of a table though its style says so, as a picture: in Chrome 159 it is a block in a cell of its own.
    pub fn no_part(&mut self, of: &mut Styled) {
        let mut own = BoxStyle::clone(&of.own);
        (own.outer, own.inner) = (Outer::Block, Inner::FlowRoot);
        of.own = self.boxes.put(own);
    }

    /// For a `foreignObject` in a viewport of this size, as LayoutSVGForeignObject has it: a block whose borders are as far from each other
    /// as it says, and that holds all that is in it. Along an axis where that is a share of nothing known it is one still.
    pub fn drawn(&mut self, of: &mut Styled, port: Port) {
        let mut own = BoxStyle::clone(&of.own);
        (own.outer, own.inner, own.position) = (Outer::Block, Inner::FlowRoot, Position::Static);
        (own.holds, own.is_drawn, own.by_border, own.moves) = (Holds::All, true, true, None);
        (own.float, own.clear, own.is_list_item) = (Side::None, [false; 2], false);
        (own.flex, own.grid, own.table, own.columns) = (None, None, None, None);
        own.margin = [const { Some(Length::ZERO) }; 4];
        own.least = [Size::Auto, Size::Auto];
        own.most = [Size::Auto, Size::Auto];
        for (size, whole) in own.size.iter_mut().zip(port) {
            let length = match (&*size, whole) {
                (Size::Of(length), Some(whole)) => Length::Of(length.get(whole)),
                (Size::Of(length), None) => length.clone(),
                _ => Length::ZERO,
            };
            *size = Size::Of(length);
        }
        of.own = self.boxes.put(own);
    }

    /// Quirks Mode §3.6 and §3.7, for the root and its body.
    pub fn filling(&mut self, of: &mut Styled) {
        let own = &of.own;
        if own.size[1] == Size::Auto && !own.is_floating() && !own.is_out_of_flow() {
            let mut own = BoxStyle::clone(own);
            own.fills = true;
            of.own = self.boxes.put(own);
        }
    }

    pub fn text(&mut self, style: TextStyle) -> One<TextStyle> {
        self.texts.put(style)
    }

    pub fn own(&mut self, style: BoxStyle) -> One<BoxStyle> {
        self.boxes.put(style)
    }

    /// That of an anonymous box: css-display-3 §2, a block that inherits and has nothing of its own.
    pub fn anonymous(&mut self) -> One<BoxStyle> {
        self.boxes.put(BoxStyle::anonymous())
    }
}

/// The keywords of a value.
pub fn words(value: &Computed) -> Vec<&'static str> {
    each_word(value).collect()
}

fn each_word(value: &Computed) -> impl Iterator<Item = &'static str> {
    let names = &Grammar::get().keywords;
    value.items().iter().filter_map(|item| match item {
        Item::Keyword(word) | Item::Function(word, _) => Some(names.name(*word)),
        _ => None,
    })
}

/// The first keyword of a property, or nothing.
pub fn word(style: &Style, name: &str) -> &'static str {
    each_word(style.named(name)).next().unwrap_or("")
}

/// A length or a share, or none for a word.
pub fn length(value: &Computed) -> Option<Length> {
    match value.number() {
        Some((number, Unit::Percent)) => Some(Length::Percent(Float::of(number))),
        Some((number, _)) => Some(Length::Of(LayoutUnit::of(number as f32))),
        None => match value.items().first()? {
            Item::Keyword(_) => None,
            _ => Some(Length::Calculation(value.clone())),
        },
    }
}

fn size(value: &Computed) -> Size {
    match each_word(value).next() {
        Some("min-content" | "-webkit-min-content") => Size::MinContent,
        Some("max-content" | "-webkit-max-content") => Size::MaxContent,
        Some("fit-content" | "-webkit-fit-content") if value.items().len() == 1 => Size::FitContent,
        Some("stretch" | "-webkit-fill-available") => Size::Stretch,
        _ => length(value).map_or(Size::Auto, Size::Of),
    }
}

fn sides<T>(of: impl Fn(&str) -> T) -> Sides<T> {
    ["top", "right", "bottom", "left"].map(of)
}

/// Whether an inline box of the style has something of its own to show, or moves what is around it: only then, and where what is in it
/// asks for one, Chrome 159 makes it.
pub fn shows(style: &Style) -> bool {
    let own = BoxStyle::of(style);
    let zero =
        |length: &Length| *length == Length::ZERO || *length == Length::Percent(Float::of(0.0));
    let is_plain = own
        .margin
        .iter()
        .all(|margin| margin.as_ref().is_some_and(zero))
        && own.padding.iter().all(zero)
        && own.border.iter().all(|width| width.is_zero())
        && own.position == Position::Static;
    let is_clear = match style.named("background-color").items() {
        [Item::Color(color)] => color[3] == 0,
        _ => false,
    };
    let opacity = style
        .named("opacity")
        .number()
        .map_or(1.0, |(opacity, _)| opacity);
    let defaults = [
        ("anchor-name", "none"),
        ("backdrop-filter", "none"),
        ("background-image", "none"),
        ("border-image-source", "none"),
        ("box-shadow", "none"),
        ("clip-path", "none"),
        ("filter", "none"),
        ("isolation", "auto"),
        ("mask-image", "none"),
        ("mix-blend-mode", "normal"),
        ("outline-style", "none"),
        ("view-transition-name", "none"),
    ];
    let is_default = |(name, value): (&str, &str)| words(style.named(name)) == [value];
    !is_plain || !is_clear || opacity < 1.0 || !defaults.into_iter().all(is_default)
}

/// Whether an inline box that stands in another asks for one of that: it stands off its baseline, has another size of letters or a
/// margin.
pub fn asks_around(style: &Style, around: &Style) -> bool {
    let of = |name: &str| (style.named(name), around.named(name));
    let is_same = |name: &str| of(name).0 == of(name).1;
    let has_margin = |side: &str| {
        let margin = style.named(&format!("margin-{side}")).number();
        margin.is_none_or(|(margin, _)| margin != 0.0)
    };
    vertical_align(style.named("vertical-align")) != VerticalAlign::Baseline
        || ["top", "right", "bottom", "left"]
            .into_iter()
            .any(has_margin)
        || !is_same("font-size")
        || !is_same("font-family")
}

/// `align-content` of a block and of a cell, and whether it says `unsafe`. Another word than these is the one that css-align-3 §4.3 has
/// it fall back to; as in Chrome 159 it is safe where it says neither, be it of a box that scrolls.
fn standing(style: &Style, inner: Inner) -> Option<(Standing, bool)> {
    let (align, _) = aligned(style, "align-content")?;
    let is_cell = inner == Inner::Part(Part::Cell);
    let standing = match align {
        Align::Normal => return None,
        Align::Center | Align::SpaceAround | Align::SpaceEvenly => Standing::Middle,
        Align::End | Align::FlexEnd => Standing::Bottom,
        Align::LastBaseline if is_cell => Standing::Bottom,
        Align::Baseline if is_cell => Standing::Baseline,
        _ => Standing::Top,
    };
    Some((standing, is_unsafe(style, "align-content")))
}

fn aligns(style: &Style) -> [TextAlign; 2] {
    let of = |name| match word(style, name) {
        "end" => TextAlign::End,
        "left" | "-webkit-left" => TextAlign::Left,
        "right" | "-webkit-right" => TextAlign::Right,
        "center" | "-webkit-center" => TextAlign::Center,
        "justify" => TextAlign::Justify,
        _ => TextAlign::Start,
    };
    let all = of("text-align");
    let last = match word(style, "text-align-last") {
        "auto" if all == TextAlign::Justify => TextAlign::Start,
        "auto" => all,
        _ => of("text-align-last"),
    };
    [all, last]
}

/// `text-overflow`. As in Chrome 159 the ends of lines in a text of its own are one space.
pub fn ellipsis(style: &Style) -> Option<Arc<[u16]>> {
    let value = style.named("text-overflow");
    let text = match value.items() {
        [Item::String(text)] => &value.values().texts[*text as usize],
        _ if each_word(value).any(|word| word == "ellipsis") => return Some(Arc::new([])),
        _ => return None,
    };
    let is_end = |unit: &u16| matches!(unit, 0xA..=0xC | 0x85 | 0x2028 | 0x2029);
    let mut units: Vec<u16> = Vec::new();
    let mut was_end = false;
    for unit in text.units() {
        if !is_end(&unit) {
            units.push(unit);
        } else if !was_end {
            units.push(0x20);
        }
        was_end = is_end(&unit);
    }
    Some(units.into())
}

/// How wide a scroll bar is, and one that is so wide on a screen with so many pixels for each of its own: at any zoom.
pub const BAR: f64 = 15.0;

pub fn bar_width(width: f64, scale: f64) -> LayoutUnit {
    LayoutUnit::whole((width * scale).round() as i32)
}

impl BoxStyle {
    pub fn of(style: &Style) -> BoxStyle {
        let display = words(style.named("display"));
        let (outer, inner) = display_of(&display);
        let own = |name: &str| style.named(name);
        let overflow = ["overflow-x", "overflow-y"].map(|name| word(style, name));
        let border = |side: &str| {
            let width = own(&format!("border-{side}-width")).number();
            LayoutUnit::of(width.map_or(0.0, |(width, _)| width as f32))
        };
        let zero = |value: Option<Length>| value.unwrap_or(Length::ZERO);
        BoxStyle {
            zoom: Float::of(style.zoom),
            outer,
            inner,
            is_list_item: display.contains(&"list-item"),
            is_marker: false,
            position: match word(style, "position") {
                "relative" => Position::Relative,
                "absolute" => Position::Absolute,
                "fixed" => Position::Fixed,
                "sticky" => Position::Sticky,
                _ => Position::Static,
            },
            holds: Holds::of_values(style),
            was_inline: style.was_inline,
            float: match word(style, "float") {
                "left" | "inline-start" => Side::Left,
                "right" | "inline-end" => Side::Right,
                _ => Side::None,
            },
            clear: match word(style, "clear") {
                "left" | "inline-start" => [true, false],
                "right" | "inline-end" => [false, true],
                "both" => [true, true],
                _ => [false, false],
            },
            margin: sides(|side| length(own(&format!("margin-{side}")))),
            border: sides(border),
            padding: sides(|side| zero(length(own(&format!("padding-{side}"))))),
            inset: sides(|side| length(own(side))),
            size: ["width", "height"].map(|name| size(own(name))),
            least: ["min-width", "min-height"].map(|name| size(own(name))),
            most: ["max-width", "max-height"].map(|name| size(own(name))),
            by_border: word(style, "box-sizing") == "border-box",
            overflow: overflow.map(|word| match word {
                "scroll" => Overflow::Scroll,
                "auto" => Overflow::Auto,
                "hidden" => Overflow::Hidden,
                "clip" => Overflow::Clip,
                _ => Overflow::Visible,
            }),
            clip_edge: match overflow == ["clip"; 2] {
                true => ClipEdge::of(style),
                false => ClipEdge::default(),
            },
            // As Chrome 159 has them on Linux.
            bar: bar_width(
                match word(style, "scrollbar-width") {
                    "none" => 0.0,
                    "thin" => 10.0,
                    _ => BAR,
                },
                style.scale,
            ),
            ratio: ratio(own("aspect-ratio")),
            fills: false,
            is_anonymous: false,
            contained: contained(style),
            container: containers::axes(style),
            is_alone: is_alone(style),
            is_top: false,
            is_drawn: false,
            moves: Moves::of(style),
            skips: skips(style),
            flex: (inner == Inner::Flex).then(|| Flex::of(style, &display)),
            grid: None,
            table: None,
            columns: None,
            breaks: Breaks::of(style),
            item: ItemStyle::of(style),
            justify_items: aligned(style, "justify-items").filter(|own| own.0 != Align::Normal),
            inside: None,
            is_legend: false,
            is_row: false,
            cuts_middle: false,
            align: vertical_align(own("vertical-align")),
            standing: standing(style, inner),
            ellipsis: ellipsis(style).filter(|_| overflow != ["visible"; 2]),
            clamp: style.is_clamped.then(|| {
                let lines = style.named("-webkit-line-clamp").number();
                lines.map_or(1, |(lines, _)| lines as u32)
            }),
            source: match word(style, "baseline-source") {
                "first" => Some(0),
                "last" => Some(1),
                _ if matches!(inner, Inner::Flex | Inner::Grid | Inner::Table) => Some(0),
                // CSS 2 §10.8.1: an inline-block has that of its last line, unless it scrolls.
                _ if overflow
                    .iter()
                    .any(|own| !matches!(*own, "visible" | "clip")) =>
                {
                    None
                }
                _ => Some(1),
            },
        }
    }

    /// css-tables-3 §3.6 Style overrides.
    fn table_part(&mut self, style: &Style) {
        if !matches!(self.inner, Inner::Table | Inner::Part(_)) {
            return;
        }
        let table = TableStyle::of(style, self.border);
        let is_collapsed = table.is_collapsed;
        self.table = Some(Arc::new(table));
        if self.inner == Inner::Table {
            for overflow in &mut self.overflow {
                if matches!(overflow, Overflow::Auto | Overflow::Scroll) {
                    *overflow = Overflow::Visible;
                }
            }
            if is_collapsed {
                self.padding = [Length::ZERO; 4];
            }
        }
        let (is_cell, is_caption) = (
            self.inner == Inner::Part(Part::Cell),
            self.inner == Inner::Part(Part::Caption),
        );
        if self.inner == Inner::Table || is_caption {
            if is_collapsed && !is_caption {
                self.border = [LayoutUnit::ZERO; 4];
            }
            return;
        }
        self.margin = [const { Some(Length::ZERO) }; 4];
        if is_collapsed || !is_cell {
            // Those of a cell come with the table: `table::model`.
            self.border = [LayoutUnit::ZERO; 4];
        }
        if !is_cell {
            self.padding = [Length::ZERO; 4];
            self.overflow = [Overflow::Visible; 2];
        }
    }

    /// An anonymous part of a table, or an anonymous table, in a box of this style: css-tables-3 §2.2.2.
    pub fn of_table(inner: Inner, outer: Outer, around: &Style) -> BoxStyle {
        BoxStyle {
            outer,
            inner,
            is_anonymous: false,
            table: Some(Arc::new(TableStyle {
                lines: [0; 4],
                is_fixed: false,
                ..TableStyle::of(around, [LayoutUnit::ZERO; 4])
            })),
            source: Some(if inner == Inner::Table { 0 } else { 1 }),
            ..BoxStyle::anonymous()
        }
    }

    /// The anonymous box around what flows through the columns of a container: css-multicol-1 §2 "column box", all of them in one.
    pub fn strip(&self) -> BoxStyle {
        BoxStyle {
            justify_items: self.justify_items,
            inner: Inner::FlowRoot,
            ..BoxStyle::anonymous()
        }
    }

    pub fn part(&self) -> Option<Part> {
        match self.inner {
            Inner::Part(part) => Some(part),
            _ => None,
        }
    }

    /// CSS 2 §10.3.2 and §10.6.2: the width or the height of what shows something and has none by itself.
    pub fn unsaid(&self, axis: usize) -> LayoutUnit {
        LayoutUnit::of([300.0, 150.0][axis] * self.zoom.get())
    }

    pub fn anonymous() -> BoxStyle {
        BoxStyle {
            zoom: Float::of(1.0),
            outer: Outer::Block,
            inner: Inner::Flow,
            is_list_item: false,
            is_marker: false,
            position: Position::Static,
            holds: Holds::None,
            was_inline: false,
            float: Side::None,
            clear: [false; 2],
            margin: [const { Some(Length::ZERO) }; 4],
            border: [LayoutUnit::ZERO; 4],
            padding: [Length::ZERO; 4],
            inset: [const { None }; 4],
            size: [Size::Auto, Size::Auto],
            least: [Size::Auto, Size::Auto],
            most: [Size::Auto, Size::Auto],
            by_border: false,
            overflow: [Overflow::Visible; 2],
            clip_edge: ClipEdge::default(),
            bar: LayoutUnit::ZERO,
            ratio: None,
            fills: false,
            is_anonymous: true,
            contained: [None; 2],
            container: [false; 2],
            is_alone: false,
            is_top: false,
            is_drawn: false,
            skips: false,
            moves: None,
            flex: None,
            grid: None,
            table: None,
            columns: None,
            breaks: Breaks::default(),
            item: ItemStyle::default(),
            justify_items: None,
            inside: None,
            is_legend: false,
            is_row: false,
            cuts_middle: false,
            align: VerticalAlign::Baseline,
            standing: None,
            ellipsis: None,
            clamp: None,
            source: Some(1),
        }
    }

    pub fn is_floating(&self) -> bool {
        self.float != Side::None && !self.is_out_of_flow()
    }

    /// Whether a height that it says is a share of what is around it.
    pub fn asks_height(&self) -> bool {
        let asks = |size: &Size| match size {
            Size::Of(length) => length.asks(),
            size => *size == Size::Stretch,
        };
        self.fills
            || [&self.size[1], &self.least[1], &self.most[1]]
                .into_iter()
                .any(asks)
    }

    /// Whether it is a scroll container.
    pub fn scrolls(&self) -> bool {
        let is_fixed = |own: &Overflow| matches!(own, Overflow::Visible | Overflow::Clip);
        !self.overflow.iter().all(is_fixed)
    }

    pub fn is_out_of_flow(&self) -> bool {
        matches!(self.position, Position::Absolute | Position::Fixed)
    }
}

/// The properties whose any value but `none` makes a box the containing block of all in it.
const ALONE: [&str; 7] = [
    "transform",
    "translate",
    "rotate",
    "scale",
    "perspective",
    "filter",
    "backdrop-filter",
];

pub(crate) fn has(style: &Style, name: &str, among: &[&str]) -> bool {
    let own = words(style.named(name));
    own.iter().any(|word| among.contains(word))
}

/// Whether nothing in the box is shown.
///
/// Residual. Not covered: `auto`, whose content is shown wherever it is, and its size counts. The next diff builds: which of these boxes
/// are near the window, told by the rendering, and the size that each had when it was last there. Absence shows as: a page of many such
/// parts that is higher than in Chrome before one scrolls through it.
fn skips(style: &Style) -> bool {
    has(style, "content-visibility", &["hidden"])
}

/// css-contain-2 §3.3 Layout Containment, with the values that bring it along.
pub(crate) fn is_alone(style: &Style) -> bool {
    has(style, "contain", &["layout", "strict", "content"])
        || has(style, "content-visibility", &["auto", "hidden"])
}

/// css-contain-2 §3.1 Size Containment and css-sizing-4 §5.2 `contain-intrinsic-size`.
fn contained(style: &Style) -> [Option<LayoutUnit>; 2] {
    if !containers::contains_size(style) {
        return [None; 2];
    }
    let is_all = skips(style)
        || has(style, "contain", &["size", "strict"])
        || has(style, "container-type", &["size"]);
    let is_one = |axis: usize| {
        is_all
            || axis == 0
                && (has(style, "contain", &["inline-size"])
                    || has(style, "container-type", &["inline-size"]))
    };
    let names = ["contain-intrinsic-width", "contain-intrinsic-height"];
    [0, 1].map(|axis: usize| {
        let own = style.named(names[axis]);
        let said = || {
            own.items()
                .iter()
                .find_map(|item| own.values().number(*item))
        };
        is_one(axis).then(|| LayoutUnit::of(said().map_or(0.0, |(size, _)| size as f32)))
    })
}

impl Holds {
    /// css-position-3 §2.1, css-transforms-1 §2 and css-contain-2 §3, with what else has it in Chrome 159.
    pub fn of(store: &Store, style: &Style) -> Holds {
        Holds::of_values(style).max(Holds::of_names(store, style))
    }

    fn of_values(style: &Style) -> Holds {
        let is_plain = |name: &&str| words(style.named(name)) == ["none"];
        let holds =
            || has(style, "contain", &["paint"]) || has(style, "transform-style", &["preserve-3d"]);
        match () {
            () if !ALONE.iter().all(is_plain) || is_alone(style) || holds() => Holds::All,
            () if word(style, "position") != "static" => Holds::Absolute,
            () => Holds::None,
        }
    }

    /// css-will-change-1 §3: a property that is named there does what its values would.
    fn of_names(store: &Store, style: &Style) -> Holds {
        let own = style.named("will-change").items().iter();
        let holds = own.map(|item| match item {
            Item::Ident(name) => match store.text(*name).to_string() {
                name if ALONE.contains(&&*name) || name == "transform-style" => Holds::All,
                name if name == "position" => Holds::Absolute,
                _ => Holds::None,
            },
            _ => Holds::None,
        });
        holds.max().unwrap_or(Holds::None)
    }
}

fn is_unsafe(style: &Style, name: &str) -> bool {
    words(style.named(name)).contains(&"unsafe")
}

pub(crate) fn aligned(style: &Style, name: &str) -> Option<Aligned> {
    let words = words(style.named(name));
    let is_safe = words.contains(&"safe");
    let align = words.iter().find_map(|word| {
        Some(match *word {
            "normal" => Align::Normal,
            "stretch" => Align::Stretch,
            "start" => Align::Start,
            "end" => Align::End,
            "self-start" => Align::SelfStart,
            "self-end" => Align::SelfEnd,
            "flex-start" | "flow-start" => Align::FlexStart,
            "flex-end" | "flow-end" => Align::FlexEnd,
            // The second is the first where nothing is anchored to.
            "center" | "anchor-center" => Align::Center,
            "left" => Align::Left,
            "right" => Align::Right,
            "baseline" if words.contains(&"last") => Align::LastBaseline,
            "baseline" => Align::Baseline,
            "space-between" => Align::SpaceBetween,
            "space-around" => Align::SpaceAround,
            "space-evenly" => Align::SpaceEvenly,
            _ => return None,
        })
    });
    align.map(|align| (align, is_safe))
}

impl Flex {
    fn of(style: &Style, display: &[&str]) -> Flex {
        // compat-1: the older `display: -webkit-box` has a direction of its own.
        let is_old = display.iter().any(|word| word.ends_with("-box"));
        let direction = match is_old {
            true if word(style, "-webkit-box-orient") == "vertical" => "column",
            true => "row",
            false => word(style, "flex-direction"),
        };
        let normal = (Align::Normal, false);
        let align = |name: &str| aligned(style, name).unwrap_or(normal);
        let gap = |name: &str| length(style.named(name)).unwrap_or(Length::ZERO);
        let wrap = word(style, "flex-wrap");
        Flex {
            is_old,
            is_column: direction.starts_with("column"),
            is_reversed: direction.ends_with("reverse"),
            wraps: !is_old && wrap != "nowrap",
            is_wrap_reversed: !is_old && wrap == "wrap-reverse",
            justify: align("justify-content"),
            items: align("align-items"),
            lines: align("align-content"),
            gaps: ["column-gap", "row-gap"].map(gap),
        }
    }
}

impl ItemStyle {
    fn of(style: &Style) -> ItemStyle {
        let number = |name: &str| style.named(name).number().map_or(0.0, |of| of.0);
        ItemStyle {
            order: number("order") as i32,
            grow: Float::of(number("flex-grow")),
            shrink: Float::of(number("flex-shrink")),
            basis: match word(style, "flex-basis") {
                "content" => Basis::Content,
                _ => Basis::Of(size(style.named("flex-basis"))),
            },
            justify: aligned(style, "justify-self"),
            align: aligned(style, "align-self"),
            is_rtl: word(style, "direction") == "rtl",
            is_unsafe: ["justify-self", "align-self"].map(|name| is_unsafe(style, name)),
            lines: None,
        }
    }
}

/// css-display-3 §2.
fn display_of(words: &[&str]) -> (Outer, Inner) {
    let mut outer = Outer::Block;
    let mut inner = Inner::Flow;
    for word in words {
        match *word {
            "none" => return (Outer::None, Inner::Flow),
            "contents" => return (Outer::Contents, Inner::Flow),
            "inline" => outer = Outer::Inline,
            "flow-root" => inner = Inner::FlowRoot,
            "inline-block" => (outer, inner) = (Outer::Inline, Inner::FlowRoot),
            "flex" | "-webkit-box" | "-webkit-flex" => inner = Inner::Flex,
            "inline-flex" | "-webkit-inline-box" | "-webkit-inline-flex" => {
                (outer, inner) = (Outer::Inline, Inner::Flex);
            }
            "grid" | "grid-lanes" => inner = Inner::Grid,
            "inline-grid" | "inline-grid-lanes" => (outer, inner) = (Outer::Inline, Inner::Grid),
            "table" => inner = Inner::Table,
            "inline-table" => (outer, inner) = (Outer::Inline, Inner::Table),
            "table-caption" => inner = Inner::Part(Part::Caption),
            "table-column-group" => inner = Inner::Part(Part::Columns),
            "table-column" => inner = Inner::Part(Part::Column),
            "table-header-group" => inner = Inner::Part(Part::Head),
            "table-row-group" => inner = Inner::Part(Part::Body),
            "table-footer-group" => inner = Inner::Part(Part::Foot),
            "table-row" => inner = Inner::Part(Part::Row),
            "table-cell" => inner = Inner::Part(Part::Cell),
            "ruby" | "ruby-text" => (outer, inner) = (Outer::Inline, Inner::Flow),
            "math" | "block math" => inner = Inner::Other,
            _ => {}
        }
    }
    (outer, inner)
}

fn ratio(value: &Computed) -> Option<(Float, bool)> {
    let numbers = value.items().iter();
    let numbers = numbers.filter_map(|item| value.values().number(*item));
    let numbers: Vec<f64> = numbers.map(|(number, _)| number).collect();
    let [width, height] = numbers[..] else {
        return None;
    };
    let is_one = width > 0.0 && height > 0.0;
    is_one.then(|| (Float::of(width / height), words(value).contains(&"auto")))
}

fn vertical_align(value: &Computed) -> VerticalAlign {
    match each_word(value).next() {
        Some("sub") => VerticalAlign::Sub,
        Some("super") => VerticalAlign::Super,
        Some("text-top") => VerticalAlign::TextTop,
        Some("text-bottom") => VerticalAlign::TextBottom,
        Some("middle" | "-webkit-baseline-middle") => VerticalAlign::Middle,
        Some("top") => VerticalAlign::Top,
        Some("bottom") => VerticalAlign::Bottom,
        _ => length(value).map_or(VerticalAlign::Baseline, VerticalAlign::Raised),
    }
}

impl TextStyle {
    /// The first word of `text-transform`: see `tree::cases`.
    pub fn case(&self) -> Option<&'static str> {
        self.transform.first().copied()
    }

    pub fn of(store: &Store, style: &Style, faces: &PageFaces) -> TextStyle {
        TextStyle::with_face(store, style, &face(style), faces)
    }

    /// The same with the values of another style for those that choose its face.
    pub fn with_face(store: &Store, style: &Style, face: &Face, faces: &PageFaces) -> TextStyle {
        let number = |name: &str| style.named(name).number();
        let spacing = |name: &str| Float::of(number(name).map_or(0.0, |(number, _)| number));
        let height = |name: &str| match number(name) {
            Some((height, Unit::Px)) => LineHeight::Of(LayoutUnit::round_of(height as f32)),
            Some((times, _)) => LineHeight::Times(Float::of(times)),
            None => LineHeight::Normal,
        };
        let letter_spacing = spacing("letter-spacing");
        TextStyle {
            font: Font::of(store, style, face, faces, letter_spacing.get() != 0.0).into(),
            line_height: height("line-height"),
            letter_spacing,
            word_spacing: spacing("word-spacing"),
            collapse: match word(style, "white-space-collapse") {
                "preserve" => Collapse::Preserve,
                "preserve-breaks" => Collapse::PreserveBreaks,
                "break-spaces" => Collapse::BreakSpaces,
                _ => Collapse::Collapse,
            },
            wraps: word(style, "text-wrap-mode") != "nowrap",
            aligns: aligns(style),
            is_hyphened: word(style, "hyphens") != "none",
            hyphen: match style.named("hyphenate-character").items() {
                [Item::String(text)] => {
                    let texts = &style.named("hyphenate-character").values().texts;
                    Some(texts[*text as usize].units().collect())
                }
                _ => None,
            },
            justify: match word(style, "text-justify") {
                "none" => Justify::None,
                "inter-word" => Justify::Words,
                "inter-character" => Justify::Letters,
                _ => Justify::Auto,
            },
            divides: matches!(
                word(style, "text-align"),
                "-webkit-left" | "-webkit-right" | "-webkit-center"
            ),
            indent: length(style.named("text-indent")).unwrap_or(Length::ZERO),
            is_rtl: word(style, "direction") == "rtl",
            tab_size: height("tab-size"),
            transform: words(style.named("text-transform")),
            bidi: word(style, "unicode-bidi").trim_start_matches("-webkit-"),
            word_break: word(style, "word-break"),
            overflow_wrap: word(style, "overflow-wrap"),
            line_break: word(style, "line-break"),
            kept: ["orphans", "widows"]
                .map(|name| number(name).map_or(2, |(lines, _)| lines as u32)),
        }
    }
}

fn axes(all: &Computed) -> Vec<([u8; 4], Float)> {
    let axis = |of: &[Item]| {
        let [Item::String(tag), value] = of else {
            return None;
        };
        let tag: Vec<u8> = all.values().texts[*tag as usize].to_string().into();
        let (value, _) = all.values().number(*value)?;
        Some((tag.try_into().ok()?, Float::of(value)))
    };
    let each = all.items().split(|item| *item == Item::Comma);
    each.filter_map(axis).collect()
}

/// The values by which the first face of a style is chosen.
fn face(style: &Style) -> Face {
    FACE.map(|name| style.named(name).clone())
}

impl Font {
    /// `face`: values for the style's own.
    fn of(
        store: &Store,
        style: &Style,
        [families, weight, slope, stretch, variations]: &Face,
        faces: &PageFaces,
        is_spaced: bool,
    ) -> Font {
        let number = |of: &Computed| of.number().map_or(0.0, |(number, _)| number);
        let names = &Grammar::get().keywords;
        let family = |item: &Item| match *item {
            Item::String(at) | Item::Tokens(at) => Some(Family::Named(
                families.values().texts[at as usize].to_string(),
            )),
            Item::Ident(name) => Some(Family::Named(store.text(name).to_string())),
            Item::Keyword(word) => Some(Family::Generic(names.name(word))),
            _ => None,
        };
        let mut font = Font {
            families: families.items().iter().filter_map(family).collect(),
            size: Float::of(number(style.named("font-size"))),
            weight: Float::of(number(weight)),
            stretch: Float::of(number(stretch)),
            // As in Chrome 159 a slant of less than that is none.
            is_italic: match slope.items() {
                [_, angle] => slope
                    .values()
                    .number(*angle)
                    .is_none_or(|(angle, _)| angle >= 14.0),
                _ => each_word(slope).next() != Some("normal"),
            },
            makes: ["font-synthesis-weight", "font-synthesis-style"]
                .map(|name| word(style, name) != "none"),
            is_optical: word(style, "font-optical-sizing") == "auto",
            axes: axes(variations),
            features: features::of(style, is_spaced),
        };
        let own = font.families.iter().map(|family| match family {
            Family::Named(name) => faces.matching(name, &font),
            _ => None,
        });
        let own: Vec<Option<Family>> = own.collect();
        for (family, own) in font.families.iter_mut().zip(own) {
            if let Some(own) = own {
                *family = own;
            }
        }
        font
    }
}

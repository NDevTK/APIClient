//! The boxes of a document: css-display-3 §2 Box Layout Modes, and the text of each inline formatting context with its white space
//! processed (css-text-3 §4.1.1). A box is a content: it says how it is laid out and what is in it, and names no element. Beside the
//! boxes stands where each element's own is.
//!
//! Behind a change the boxes of the elements that it reached are made again, and of those around them, which name them.
//!
//! Residual. Not covered: `::first-line`, and ruby, which is lines as others are. The next diffs build: each with its layout. Absence shows as:
//! a paragraph whose first line is not in small capitals.

pub mod cases;
mod fixup;
pub mod letter;
mod parts;

use crate::bars::{Bars, Part as BarPart, is_standard};
use crate::counters::{Begun, Counters, Passed};
use crate::drawing::{self, Port};
use crate::fields::{self, Control, Drawn, Field, Held, Part as ControlPart, Rows, Wide};
use crate::flow::Layouter;
use crate::fragment::Way;
use crate::lines::{Faces, There};
use crate::lists;
use crate::stops::TAB;
use crate::store::{BoxId, Contents, One};
use crate::style::{
    BoxStyle, Collapse, Family, Float, Inner, ItemStyle, Length, Outer, Overflow, PageFace,
    PageFaces, Side, Size, Styled, TextStyle, ellipsis, word,
};
use crate::table::model::{Span, Table};
use crate::unit::LayoutUnit;
use cases::transformed;
use letter::Seeks;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use renderer_css::counter_style::{CounterStyles, Mark};
use renderer_css::motion;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::recalc::Told;
use renderer_css::resolver::rows;
use renderer_css::style::Style;
use renderer_css::value::Item as Value;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Space, Tree, flag, shadow};
use renderer_dom::{focus, raised};
use renderer_heap::{Derived, Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;

#[derive(PartialEq, Eq, Hash, Debug)]
pub struct BoxNode {
    pub style: One<BoxStyle>,
    pub text: One<TextStyle>,
    pub content: Content,
    /// For the box of a control that shows a text, which is in the one box in it.
    pub field: Option<Field>,
    /// What the element of a cell or a column says, if that is not one alone.
    pub span: Option<Span>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Content {
    /// Boxes one below the other, none at all where it is empty.
    Blocks(Vec<BoxId>),
    /// The items of a flex container, in the order of the document: css-flexbox-1 §4.
    Flex(Vec<BoxId>),
    Grid(Vec<BoxId>),
    Table(Arc<Table>),
    /// The rows of a section, the cells of a row or the columns of a group.
    Part(Vec<BoxId>),
    /// The strips of a multi-column container and what spans its columns, between them.
    Columns(Vec<BoxId>),
    /// The rendered legend of a fieldset, if it has one, and its anonymous content box.
    Fieldset(Vec<BoxId>),
    /// An inline formatting context: css-inline-3 §2.
    Lines(Arc<Inline>),
    /// The boxes are those of the `foreignObject`s of a drawing, which says where each stands: SVG 2 §12.4.
    Replaced(Natural, Vec<BoxId>),
    /// css-conditional-5 §5 Container Queries: the styles of what is in the element go by the size of this box, so the boxes of these are
    /// made once layout knows it: see `Builder::inside`.
    Later(Later),
}

/// The width and the height of the content box of a container, along the axes that it is one for.
pub type InnerSize = [Option<LayoutUnit>; 2];

/// What is in a container, by what it follows from together with the size.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Later {
    pub of: Ref<Node>,
    by: By,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum By {
    /// The page as it was at a change, which has a number of its own.
    Page(u64),
    /// The container around it, and the size that this has.
    In(BoxId, InnerSize),
}

impl Content {
    /// The boxes in it, or none where it has lines or shows something of its own.
    pub fn kids(&self) -> Option<&[BoxId]> {
        match self {
            Content::Blocks(kids)
            | Content::Flex(kids)
            | Content::Grid(kids)
            | Content::Part(kids)
            | Content::Columns(kids)
            | Content::Fieldset(kids)
            | Content::Replaced(_, kids) => Some(kids),
            Content::Table(table) => Some(&table.kids),
            Content::Lines(_) | Content::Later(_) => None,
        }
    }
}

/// css-images-3 §5.1: the size of a picture, as far as it has one, and its width over its height.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Natural {
    pub size: [Option<LayoutUnit>; 2],
    /// Where it has one that does not follow from its size.
    pub ratio: Option<Float>,
    pub shows: Pictured,
    /// How far above the lower edge of its box its baseline is, where that is not its lower margin edge.
    pub above: Option<LayoutUnit>,
}

/// What a replaced element shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Pictured {
    /// Nothing, as in Chrome: an image that is on its way or was never named, or a canvas on which nothing is drawn.
    #[default]
    Nothing,
    /// Nothing yet, though Chrome draws something: what that is.
    Unbuilt(&'static str),
    /// An image, by the number that who draws it knows it by.
    Image(u32),
    /// The same before a film is played, whose size the element has: with that of the image itself.
    Poster(u32, [u32; 2]),
    /// A film, by the number that the page has for it.
    Film(u32),
    /// Another document.
    Document,
    /// The sign that an image is missing.
    Broken,
}

/// An `img` that shows no image, now or later, and what it has for one.
pub struct Missing {
    /// Its `alt`, or its `title` where it has none, if it has any.
    pub text: Option<Vec<u16>>,
    pub has_alt: bool,
    pub has_source: bool,
}

/// What a legend has for its number among the children until all are there.
const LEGEND: u32 = u32::MAX;

/// The sides of the sign that an image is missing.
const SIGN: i32 = 16;

impl Natural {
    pub fn of(size: [Option<LayoutUnit>; 2]) -> Natural {
        Natural {
            size,
            ..Natural::default()
        }
    }

    /// That of an element with this zoom.
    pub fn times(self, zoom: f64) -> Natural {
        let times = |side: LayoutUnit| match zoom == 1.0 {
            true => side,
            false => LayoutUnit::of(side.float() * zoom as f32),
        };
        Natural {
            size: self.size.map(|side| side.map(times)),
            above: self.above.map(times),
            ..self
        }
    }

    /// The sign that an image is missing.
    pub fn broken() -> Natural {
        Natural {
            shows: Pictured::Broken,
            ..Natural::of([Some(LayoutUnit::whole(SIGN)); 2])
        }
    }

    /// css-images-3 §4.3.1 "default sizing algorithm" of an image that no style says a size of. None for one that is as large as there is room,
    /// whatever form that has.
    pub fn concrete(&self, room: [f32; 2]) -> Option<[f32; 2]> {
        let ratio = self.ratio.map(Float::get);
        Some(
            match (self.size.map(|side| side.map(LayoutUnit::float)), ratio) {
                ([Some(width), Some(height)], _) => [width, height],
                ([Some(width), None], Some(ratio)) => [width, width / ratio],
                ([None, Some(height)], Some(ratio)) => [height * ratio, height],
                ([None, None], Some(ratio)) if room[0] < room[1] * ratio => {
                    [room[0], room[0] / ratio]
                }
                ([None, None], Some(ratio)) => [room[1] * ratio, room[1]],
                ([None, None], None) => return None,
                (size, None) => [0, 1].map(|axis: usize| size[axis].unwrap_or(room[axis])),
            },
        )
    }
}

/// One text and what lies in it, in the order of the document.
#[derive(PartialEq, Eq, Hash, Default, Debug)]
pub struct Inline {
    pub units: Vec<u16>,
    pub items: Vec<Item>,
    /// Quirks Mode §3.3 "The line height calculation quirk": a box without a text of its own does not make its line higher.
    pub counts_texts: bool,
    /// Blocks stand before it, so its first line is not that of the block container: css-text-3 §7.1 First Line Indentation.
    pub is_behind: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    /// Units of the text from the one to before the other.
    Text(u32, u32, One<TextStyle>),
    /// An inline box begins, and the one that began last ends.
    Open(One<BoxStyle>, One<TextStyle>),
    Close,
    /// A box that stands in the line as one `OBJECT` of the text.
    Atomic(BoxId),
    /// A block in an inline box, which has a line of its own.
    Block(BoxId),
    /// One that floats or is positioned, where it would have stood.
    Aside(BoxId),
    /// A line ends here whatever is behind, for which one line feed stands in the text. That is below the floats at these sides: CSS 2
    /// §9.5.2 `clear`, which Chrome 159 has for a `br` as well.
    Break([bool; 2]),
    /// What a counter style draws and does not write, for which one `OBJECT` stands in the text.
    Mark(Mark, One<TextStyle>),
}

/// U+FFFC OBJECT REPLACEMENT CHARACTER, which a box is to the text around it.
pub const OBJECT: u16 = 0xFFFC;
const LINE_FEED: u16 = 0x0A;
const SPACE: u16 = 0x20;

/// The way from a box to one in it, by the numbers among the children of each. One that is not straight goes through anonymous parts of a
/// table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Path {
    Kid(u32),
    Through(Arc<[u32]>),
}

impl Path {
    pub fn steps(&self) -> &[u32] {
        match self {
            Path::Kid(kid) => std::slice::from_ref(kid),
            Path::Through(steps) => steps,
        }
    }
}

/// Where the box of an element is, or a text: in that of the element `of`, or of none for the root's. It holds as long as that box has
/// a place, and so on up to the root's: see `Boxes::way`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub of: Ref<Node>,
    /// The box in it, or the anonymous one there whose lines have the element.
    pub at: Option<Path>,
    /// The items of those lines that are its own: one for an element, and for a text from the first to before the last.
    pub items: Option<(u32, u32)>,
    /// Its box in the one of that item, where a table is around it there.
    pub inner: Option<Path>,
}

/// What the boxes are made of.
pub trait Source {
    fn store(&self) -> &Store;
    fn mem(&self) -> &Mem;
    fn style(&mut self, element: Ref<Node>, work: &mut Work) -> Poll<Arc<Style>>;
    /// The style of `::before` or `::after`, if a rule is about it.
    fn pseudo(&mut self, element: Ref<Node>, pseudo: Pseudo) -> Option<Arc<Style>>;
    /// Whether a rule is about the `::-webkit-scrollbar` of an element that has its style, in whatever state that is.
    fn has_bars(&mut self, element: Ref<Node>) -> bool;
    /// In which of `pseudo::state` a part of its bar along an axis is by the pointer.
    fn bar_states(&self, _: Ref<Node>, _: usize, _: BarPart) -> u16 {
        0
    }
    /// The style of one of a bar's pseudo-elements in these of `pseudo::state`, if a rule is about it then.
    fn bar(&mut self, element: Ref<Node>, pseudo: Pseudo, states: u16) -> Option<Arc<Style>>;
    /// Whether a rule is about the `::first-letter` of an element that has its style.
    fn has_letter(&mut self, element: Ref<Node>) -> bool;
    /// The style of that, whose text is in an element that has the other style.
    fn letter(&mut self, element: Ref<Node>, around: &Arc<Style>) -> Arc<Style>;
    /// The style of a part of a control in a box that has the other style.
    fn part(&mut self, element: Ref<Node>, part: &ControlPart, around: &Arc<Style>) -> Arc<Style>;
    /// What is in the box of a control that is `Control::Parts`, or beside the text of one that is written in.
    fn holds(&mut self, _: Ref<Node>) -> Vec<Held> {
        Vec::new()
    }
    /// The size of what an element that is replaced shows.
    fn natural(&mut self, element: Ref<Node>) -> Natural;
    /// Whether a line stands in an element though it has none: LayoutBlock::HasLineIfEmpty of a host of edits.
    fn has_line(&self, _: Ref<Node>) -> bool {
        false
    }
    /// The texts of what a `use` of a drawing shows, each in the element that has this style there: SVG 2 §5.6 The use element.
    fn copied(&mut self, _: Ref<Node>, _: &Arc<Style>) -> Vec<(Ref<Node>, Arc<Style>)> {
        Vec::new()
    }
    /// None for an element that shows an image or waits for one, or is no `img`.
    fn missing(&mut self, _: Ref<Node>) -> Option<Missing> {
        None
    }
    /// What stands in a control: the value of a field, or the label of the option that a select shows.
    fn value(&mut self, element: Ref<Node>) -> Vec<u16>;
    /// The page's own faces.
    fn faces(&self) -> &Arc<PageFaces>;
    /// The page's own counter styles.
    fn counters(&self) -> &CounterStyles;
}

/// What painting asks of a box, an inline box or a text, beside its fragment: a colour changes this and no box.
#[derive(Clone)]
pub struct Shown {
    /// None for an anonymous box. A text has that of the element it is in.
    pub style: Option<Arc<Style>>,
    /// The element, or that of a pseudo-element.
    pub of: Ref<Node>,
    /// Its children, or the items of its lines but for where one ends.
    pub kids: Vec<Option<ShownId>>,
    /// What the part of a control is drawn as, where that is not what the element is.
    pub drawn: Option<Drawn>,
    /// See `Part::number`.
    pub number: u32,
}

/// The name of a `Shown`: an element, and which of those that are made with its box, its own the first.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ShownId {
    pub of: Ref<Node>,
    pub part: u32,
}

/// What the box of an element shows and has its place in it, as it was made.
pub struct Made(Arc<Vec<Shown>>, Arc<Vec<Ref<Node>>>);

impl Made {
    /// Whether both say the same, be it that they were made apart, where two styles are one that `alike` says are.
    pub fn is(&self, other: &Made, alike: fn(&Style, &Style) -> bool) -> bool {
        let is_one = |(own, other): (&Shown, &Shown)| {
            let is_styled = match (&own.style, &other.style) {
                (Some(own), Some(other)) => Arc::ptr_eq(own, other) || alike(own, other),
                (own, other) => own.is_none() && other.is_none(),
            };
            is_styled
                && (own.of, own.number) == (other.of, other.number)
                && own.kids == other.kids
                && own.drawn == other.drawn
        };
        let is_shown = Arc::ptr_eq(&self.0, &other.0)
            || self.0.len() == other.0.len() && self.0.iter().zip(&*other.0).all(is_one);
        is_shown && (Arc::ptr_eq(&self.1, &other.1) || self.1 == other.1)
    }
}

/// What was made with the box of an element.
#[derive(Clone, Default)]
struct Row {
    shown: Arc<Vec<Shown>>,
    /// The elements and texts whose place is in it.
    placed: Arc<Vec<Ref<Node>>>,
}

/// A box of an element that stands as long as no change reaches what is in it.
#[derive(Clone)]
struct Kept {
    id: BoxId,
    styled: Styled,
    passed: Option<Arc<[Passed]>>,
    /// Where a container is in it, what it was made in.
    holds: Option<Inside>,
}

/// The container that boxes are made in, and its size; none for those that are in none.
type Inside = Option<(BoxId, InnerSize)>;

/// An element that is a container for size queries.
#[derive(Clone)]
struct Container {
    id: BoxId,
    styled: Styled,
    /// The counters ahead of it, and how deep it is.
    counters: Arc<Counters>,
    level: u32,
    /// The size that what is in it was made for last.
    made: Option<InnerSize>,
}

/// All boxes of a document. A copy shares all of them.
#[derive(Clone)]
pub struct Boxes {
    pub root: Option<BoxId>,
    /// That of the root's box.
    pub first_shown: ShownId,
    rows: Derived<Node, Row>,
    places: Derived<Node, Place>,
    kept: Derived<Node, Kept>,
    containers: Derived<Node, Container>,
    /// See `Boxes::stamp`: of what a change reached since all of them were made, and that of the others.
    stamps: Derived<Node, u64>,
    first_stamp: u64,
    /// Those that may be among them.
    named: Arc<HashSet<Ref<Node>, Seeded>>,
    /// Those with lines of text that were made since the last change.
    pub lines: Vec<BoxId>,
    /// The page's own faces that their styles name.
    pub faces: Arc<PageFaces>,
    /// The texts that were made since then and stand in no lines: those in drawings, and an empty one for a list whose rows go by its face.
    pub words: Vec<(One<TextStyle>, Vec<u16>)>,
    /// css-overflow-3 §3.3 Overflow Viewport Propagation: that of the window, which the root or its body said.
    pub window: [Overflow; 2],
    /// The bars of the window. None without a root.
    pub bars: Option<Bars>,
    /// css-writing-modes-4 §8 "principal writing mode", which the body says, or the root without one: whether its text goes from the right.
    pub is_rtl: bool,
    /// What was laid out as something else, since it is not built.
    pub gaps: BTreeSet<&'static str>,
    pub wants: Wants,
}

/// What the boxes show that the page has to ask for, as far as it is not known to be there: all that was made since the first of them.
#[derive(Clone, Default, Debug)]
pub struct Wants {
    /// The characters of the texts in a style whose family is one of the page's own.
    pub texts: Vec<(One<TextStyle>, BTreeSet<char>)>,
    /// Where each style is among them.
    places: HashMap<One<TextStyle>, usize, Seeded>,
    /// The addresses of images that the styles of boxes name, and whether each is asked for by CORS, as css-masking-1 §7.1 has a mask.
    pub images: Vec<(String, bool)>,
    known: HashSet<(String, bool)>,
}

impl Wants {
    fn image(&mut self, style: &Style) {
        /// In the order in which Chrome 159 asks for those of one style.
        const NAMES: [&str; 5] = [
            "background-image",
            "mask-image",
            "cursor",
            "border-image-source",
            "list-style-image",
        ];
        for name in NAMES {
            let value = style.named(name);
            for item in value.items() {
                let Value::Url(at) = item else { continue };
                let address = value.values().texts[*at as usize].to_string();
                let new = (address, name == "mask-image");
                if self.known.insert(new.clone()) {
                    self.images.push(new);
                }
            }
        }
    }

    fn text(&mut self, style: &One<TextStyle>, units: &[u16]) {
        let mut families = style.font.families.iter();
        let is_out = |face: &PageFace| face.file.is_none();
        let has_one = |family: &Family| match family {
            Family::Page(faces) => faces.iter().any(is_out),
            _ => false,
        };
        if families.any(has_one) {
            let next = self.texts.len();
            let place = *self.places.entry(style.clone()).or_insert(next);
            if place == next {
                self.texts.push((style.clone(), BTreeSet::new()));
            }
            let all = char::decode_utf16(units.iter().copied()).flatten();
            self.texts[place]
                .1
                .extend(all.filter(|c| !c.is_whitespace()));
        }
    }
}

/// A name for a change that no other has, in whatever world.
fn stamp() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl Boxes {
    fn new(mem: &Mem) -> Boxes {
        Boxes {
            root: None,
            first_shown: ShownId {
                of: Ref::NONE,
                part: 0,
            },
            rows: Derived::new(mem.heap()),
            places: Derived::new(mem.heap()),
            kept: Derived::new(mem.heap()),
            containers: Derived::new(mem.heap()),
            stamps: Derived::new(mem.heap()),
            first_stamp: stamp(),
            named: Arc::default(),
            lines: Vec::new(),
            faces: Arc::default(),
            words: Vec::new(),
            window: [Overflow::Visible; 2],
            bars: None,
            is_rtl: false,
            gaps: BTreeSet::new(),
            wants: Wants::default(),
        }
    }

    /// The same, or none where the element has no such box in these.
    pub fn find(&self, id: ShownId) -> Option<&Shown> {
        self.rows.get(id.of)?.shown.get(id.part as usize)
    }

    pub fn shown(&self, id: ShownId) -> &Shown {
        let row = self.rows.get(id.of).expect("it was made");
        &row.shown[id.part as usize]
    }

    /// The same, but for an anonymous box that of the element that it was made for.
    pub fn around(&self, id: ShownId) -> &Shown {
        match self.shown(id) {
            own if own.style.is_some() => own,
            _ => self.shown(ShownId { part: 0, ..id }),
        }
    }

    /// What the items of the lines show that a node has its place in, one for each.
    pub(crate) fn shown_in_lines(&self, r: Ref<Node>) -> &[Option<ShownId>] {
        let place = self.places.get(r).expect("it stands in lines");
        let own = |of: ShownId| &self.shown(of).kids;
        let kids = own(ShownId {
            of: place.of,
            part: 0,
        });
        let way = place.at.iter().flat_map(Path::steps);
        way.fold(kids, |kids, at| {
            own(kids[*at as usize].expect("a box shows something"))
        })
    }

    /// What stands at the end of a way from another box.
    pub fn shown_at(&self, from: ShownId, way: &Way) -> ShownId {
        way.steps().fold(from, |shown, step| {
            let next = self.shown(shown).kids[step as usize];
            next.expect("a box says what it shows")
        })
    }

    pub(crate) fn place_of(&self, r: Ref<Node>) -> Option<&Place> {
        self.places.get(r)
    }

    /// The places of an element or a text and of what it is in. Where it has a box the last is that of the root's, which is of none.
    pub fn way(&self, r: Ref<Node>) -> impl Iterator<Item = &Place> {
        std::iter::successors(self.place_of(r), |place| self.place_of(place.of))
    }

    /// What was made with the box of an element.
    pub fn made(&self, r: Ref<Node>) -> Made {
        let row = self.rows.get(r).expect("it was made");
        Made(row.shown.clone(), row.placed.clone())
    }

    /// The elements and the texts whose place is in the box of an element, in no order of theirs.
    pub fn placed(&self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> + '_ {
        let all = self
            .rows
            .get(r)
            .into_iter()
            .flat_map(|row| row.placed.iter());
        let is_in = move |of: &&Ref<Node>| self.places.get(**of).is_some_and(|at| at.of == r);
        all.copied().filter(move |of| is_in(&of))
    }

    /// The items of the lines around a node that are its own.
    pub fn items(&self, r: Ref<Node>) -> Option<Range<u32>> {
        let (first, last) = self.places.get(r)?.items?;
        Some(first..last)
    }

    /// Lets go of what is of an element whose boxes are to be made again.
    fn clear(&mut self, r: Ref<Node>) {
        self.places.remove(r);
        self.kept.remove(r);
        self.empty(r);
    }

    /// Lets go of what is in the box of an element, which stays.
    fn empty(&mut self, r: Ref<Node>) {
        let row = self.rows.get(r).cloned().unwrap_or_default();
        for placed in row.placed.iter() {
            if self.places.get(*placed).is_some_and(|place| place.of == r) {
                self.places.remove(*placed);
            }
        }
        self.rows.remove(r);
        self.containers.remove(r);
    }

    /// The containers, each behind those around it.
    pub fn containers(&self) -> Vec<Ref<Node>> {
        let depth = |r: &Ref<Node>| self.way(*r).count();
        let mut all: Vec<Ref<Node>> = self.named.iter().copied().collect();
        all.sort_by_cached_key(depth);
        all
    }

    /// Whether an element may be among them.
    pub fn has_containers(&self) -> bool {
        !self.named.is_empty()
    }

    /// The box of a container and the size that what is in it was made for last, unless the element is none.
    pub fn container(&self, r: Ref<Node>) -> Option<(BoxId, Option<InnerSize>)> {
        self.containers.get(r).map(|own| (own.id, own.made))
    }

    /// The own box of an element that has one, unless it is not known without a look for its place.
    pub fn own(&self, r: Ref<Node>) -> Option<BoxId> {
        self.kept.get(r).map(|own| own.id)
    }

    /// The element is no container any more.
    pub fn forget(&mut self, r: Ref<Node>) {
        Arc::make_mut(&mut self.named).remove(&r);
    }

    /// The name of the last change that reached an element, a text of it or something in it in the flat tree: its tree, its styles, or what
    /// was loaded for it. While it is the same nothing of that is another, be there boxes of it or none.
    pub fn stamp(&self, r: Ref<Node>) -> u64 {
        self.stamps.get(r).copied().unwrap_or(self.first_stamp)
    }

    fn put_stamp(&mut self, r: Ref<Node>, new: u64) {
        *self.stamps.entry(r, || new) = new;
    }

    /// Lets go of what the same reaches of the boxes in a container, or of all in it where none are told of.
    pub fn changed_in(
        &mut self,
        (store, mem): (&Store, &Mem),
        container: Ref<Node>,
        told: Option<&[Ref<Node>]>,
    ) {
        let Some(told) = told else {
            self.kept = Derived::new(mem.heap());
            self.stamps = Derived::new(mem.heap());
            self.first_stamp = stamp();
            return;
        };
        let new = stamp();
        for r in told {
            debug_assert_ne!(*r, container, "its own style goes by those around it");
            self.clear(*r);
            let above = std::iter::successors(Some(*r), |r| shadow::around(store, mem, *r));
            for r in above.take_while(|r| *r != container) {
                self.kept.remove(r);
                self.put_stamp(r, new);
            }
        }
    }

    /// Lets go of what a change of these elements reaches. Whether each box stands as it did.
    pub fn changed(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        Told { changed, restyled }: &Told,
    ) -> bool {
        let new = stamp();
        let mut seen: [HashSet<Ref<Node>, Seeded>; 2] = Default::default();
        let mut reach = |boxes: &mut Boxes, source: &dyn Source, r: Ref<Node>, stands: bool| {
            let (store, mem) = (source.store(), source.mem());
            // One that is gone was taken out of its parent, which is told of as well.
            let own = Some(r).filter(|r| mem.stands(*r));
            let above = std::iter::successors(own, |r| shadow::around(store, mem, *r));
            for r in above.take_while(|r| seen[usize::from(stands)].insert(*r)) {
                if !stands {
                    boxes.kept.remove(r);
                }
                boxes.put_stamp(r, new);
            }
        };
        for r in changed {
            self.clear(*r);
            self.put_stamp(*r, new);
            reach(self, source, *r, false);
        }
        let mut all_stand = changed.is_empty();
        for r in restyled {
            let stands = self.restyle(source, contents, *r);
            if !stands {
                self.clear(*r);
            }
            reach(self, source, *r, stands);
            all_stand &= stands;
        }
        self.lines.clear();
        all_stand
    }

    /// Gives what an element shows its new style, where it has a box of its own that both are laid out the same by.
    fn restyle(&mut self, source: &mut dyn Source, contents: &mut Contents, r: Ref<Node>) -> bool {
        let kept = self.kept.get(r);
        let has_own =
            kept.is_some_and(|own| own.holds.is_none() && own.styled.own.bars.own.is_none());
        let is_root = self.first_shown.of == r;
        if !source.mem().stands(r) || !has_own || is_root || self.containers.get(r).is_some() {
            return false;
        }
        let Poll::Ready(new) = source.style(r, &mut Work::new(u32::MAX)) else {
            return false;
        };
        let row = self.rows.get(r).expect("it has a box");
        let old = row.shown[0].style.clone().expect("the box is its own");
        let is_its = |shown: &Shown| shown.style.as_ref().is_none_or(|of| Arc::ptr_eq(of, &old));
        if !row.shown.iter().all(is_its) {
            return false;
        }
        let [was, now] = [&old, &new].map(|style| contents.styles.of(source.store(), style));
        if was.own != now.own || was.text != now.text || was.counts != now.counts {
            return false;
        }
        self.wants.image(&new);
        let row = self.rows.entry(r, || unreachable!("it was just there"));
        for shown in Arc::make_mut(&mut row.shown) {
            shown.style = shown.style.take().map(|_| new.clone());
        }
        true
    }

    /// Gives those that are placed in an element's box the ways that they have now, by the numbers that they had. One that has none has no
    /// box.
    fn move_placed(&mut self, r: Ref<Node>, to: impl Fn(u32) -> Option<Path>) {
        let row = self.rows.get(r).cloned().unwrap_or_default();
        let mut seen: HashSet<Ref<Node>, Seeded> = HashSet::default();
        for placed in row.placed.iter().filter(|placed| seen.insert(**placed)) {
            let Some(place) = self.places.get(*placed).filter(|place| place.of == r) else {
                continue;
            };
            let Some(Path::Kid(old)) = place.at else {
                unreachable!("each has the number of a child until then");
            };
            match to(old) {
                Some(at) => {
                    let place = Place {
                        at: Some(at),
                        ..place.clone()
                    };
                    self.put_place(*placed, place);
                }
                None => {
                    self.places.remove(*placed);
                }
            }
        }
    }

    fn put_place(&mut self, of: Ref<Node>, place: Place) {
        let mut place = Some(place);
        let was = self
            .places
            .entry(of, || place.take().expect("it is there once"));
        if let Some(place) = place {
            *was = place;
        }
    }

    fn place(&mut self, of: Ref<Node>, place: Place) {
        let around = place.of;
        self.put_place(of, place);
        if !around.is_none() {
            let row = self.rows.entry(around, Row::default);
            Arc::make_mut(&mut row.placed).push(of);
        }
    }
}

/// Asks for the faces of the texts of a document, before its layout begins.
#[derive(Default)]
pub struct Asking {
    at: usize,
    /// One of those before it waits for a face.
    waits: bool,
}

impl Asking {
    /// Goes on. What there is of the faces of all texts, asked for at once so that they come together: behind `There::Comes` it begins
    /// again. Those of a text that was measured stay.
    pub fn step(
        &mut self,
        boxes: &Boxes,
        (contents, layouter): (&Contents, &Layouter),
        faces: &mut dyn Faces,
        work: &mut Work,
    ) -> Poll<There> {
        for (style, units) in &boxes.words {
            match faces.there(style, units) {
                There::Yes => {}
                There::Comes => self.waits = true,
                There::Never => return Poll::Ready(There::Never),
            }
        }
        while let Some(id) = boxes.lines.get(self.at) {
            if work.is_done() {
                return Poll::Pending;
            }
            if layouter.has_measured(*id) {
                work.charge(1);
                self.at += 1;
                continue;
            }
            let node = contents.get(*id);
            let Content::Lines(inline) = &node.content else {
                unreachable!("they are lines");
            };
            let texts = inline.items.iter().filter_map(|item| match item {
                Item::Text(start, end, style) => {
                    Some((&**style, &inline.units[*start as usize..*end as usize]))
                }
                Item::Open(_, style) | Item::Mark(_, style) => Some((&**style, &[][..])),
                _ => None,
            });
            for (style, units) in std::iter::once((&*node.text, &[][..])).chain(texts) {
                work.charge(1 + units.len() as u64 / 16);
                match faces.there(style, units) {
                    There::Yes => {}
                    There::Comes => self.waits = true,
                    There::Never => return Poll::Ready(There::Never),
                }
            }
            self.at += 1;
        }
        let waits = self.waits;
        *self = Asking::default();
        Poll::Ready(if waits { There::Comes } else { There::Yes })
    }
}

/// An element whose boxes are being made.
struct Open {
    element: Ref<Node>,
    style: Arc<Style>,
    /// The child that is next; none once all are done, when `::after` comes.
    next: Option<Ref<Node>>,
    /// Those behind that, the last one first, where they are no siblings: what a slot shows.
    listed: Option<Vec<Ref<Node>>>,
    how: How,
    shown: ShownId,
    begun: Begun,
    /// As of the builder where it begins.
    met: usize,
    /// Whose first letter is sought behind it, as it floats, and whether an element around seeks its own in it.
    outer: Option<Seeks>,
    is_sought: bool,
}

impl Open {
    fn passes(&mut self, behind: Option<Ref<Node>>) {
        self.next = behind;
        if let Some(listed) = &mut self.listed {
            listed.pop();
        }
    }
}

/// What an element's children go into.
enum How {
    /// The box of the element, by itself or in the lines around.
    Fills(Box<Filled>),
    /// The lines around, between the item of its beginning and one of its end.
    Inline,
    /// What is around, as if it were not there.
    Nothing,
    /// The box of a drawing: its `foreignObject`s.
    Draws(Box<Drawing>),
}

/// A drawing whose boxes are being made.
struct Drawing {
    styled: Styled,
    natural: Natural,
    /// The viewport that each of them stands in.
    ports: Vec<(Ref<Node>, Port)>,
    kids: Vec<BoxId>,
    shown: Vec<Option<ShownId>>,
}

/// A block container that is being filled.
struct Filled {
    styled: Styled,
    /// The style of the box that what is in it stands in: its own, but for a fieldset.
    inside: One<BoxStyle>,
    /// The rendered legend of a fieldset, which is none of `kids`.
    legend: Option<(BoxId, ShownId)>,
    kids: Vec<BoxId>,
    shown: Vec<Option<ShownId>>,
    run: Run,
    /// The box beside it, of a list item.
    marker: Option<(BoxId, ShownId)>,
    /// Its children are items, each of which is a block: css-flexbox-1 §4 and css-grid-2 §6.
    is_of_items: bool,
    /// See `Flex::is_old`.
    is_old: bool,
}

/// The element or the text that items are of, with its `Place::inner`.
struct Owned {
    items: (u32, u32),
    of: Ref<Node>,
    inner: Option<Path>,
}

/// Lines that are being gathered.
#[derive(Default)]
struct Run {
    lines: Inline,
    /// For each item what it shows.
    shown: Vec<Option<ShownId>>,
    of: Vec<Owned>,
    /// How many inline boxes are open.
    depth: u32,
    /// Something is in it that makes a line.
    is_filled: bool,
    /// The last unit is a space that takes in others, or a line begins here.
    ends_with_space: bool,
}

impl Run {
    /// Whether there are lines to make of it, be they without height.
    fn is_lines(&self) -> bool {
        let begins = |item: &Item| matches!(item, Item::Open(..));
        self.is_filled || self.lines.items.iter().any(begins)
    }

    fn put(&mut self, item: Item, shown: Option<ShownId>, of: Ref<Node>) {
        if !of.is_none() {
            let at = self.lines.items.len() as u32;
            self.of.push(Owned {
                items: (at, at + 1),
                of,
                inner: None,
            });
        }
        self.lines.items.push(item);
        self.shown.push(shown);
    }

    fn put_break(&mut self, shown: ShownId, of: Ref<Node>, clear: [bool; 2]) {
        self.lines.units.push(LINE_FEED);
        self.put(Item::Break(clear), Some(shown), of);
        (self.is_filled, self.ends_with_space) = (true, true);
    }

    fn put_text(&mut self, units: &[u16], style: &One<TextStyle>, shown: ShownId) {
        let begins = self.lines.units.len() as u32;
        let mut start = begins;
        let is_first = self.lines.units.is_empty();
        self.ends_with_space |= is_first;
        for unit in units {
            match becomes(*unit, style.collapse, self.ends_with_space) {
                Becomes::Break => {
                    self.end_text(start, style, shown);
                    self.put_break(shown, Ref::NONE, [false; 2]);
                    start = self.lines.units.len() as u32;
                }
                Becomes::Space => {
                    if self.lines.units.last() == Some(&TAB) {
                        self.end_text(start, style, shown);
                        start = self.lines.units.len() as u32;
                    }
                    self.lines.units.push(SPACE);
                    self.ends_with_space = true;
                }
                Becomes::Nothing => {}
                Becomes::Itself => {
                    // Tabs are an item of their own, which is as wide as its place in the line has it.
                    let is_new = self.lines.units.len() as u32 > start;
                    let last = self.lines.units.last().filter(|_| is_new);
                    if last.is_some_and(|last| (*last == TAB) != (*unit == TAB)) {
                        self.end_text(start, style, shown);
                        start = self.lines.units.len() as u32;
                    }
                    self.lines.units.push(*unit);
                    (self.is_filled, self.ends_with_space) = (true, false);
                }
            }
        }
        self.end_text(start, style, shown);
    }

    /// What a marker shows, whose spaces all stand.
    fn put_marker(&mut self, shows: &lists::Shows, style: &One<TextStyle>, shown: ShownId) {
        match shows {
            lists::Shows::Mark(mark) => {
                self.lines.units.push(OBJECT);
                self.put(Item::Mark(*mark, style.clone()), Some(shown), Ref::NONE);
                // As in Chrome 159 the spaces behind it are as those at the beginning of a line.
                (self.is_filled, self.ends_with_space) = (true, true);
            }
            lists::Shows::Text(units) => self.put_text(units, style, shown),
        }
    }

    fn end_text(&mut self, start: u32, style: &One<TextStyle>, shown: ShownId) {
        let end = self.lines.units.len() as u32;
        if start < end {
            let text = Item::Text(start, end, style.clone());
            self.put(text, Some(shown), Ref::NONE);
        }
    }
}

/// What a unit of a text is in the text of its lines.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Becomes {
    Itself,
    Space,
    Break,
    Nothing,
}

/// css-text-3 §4.1.1 Phase I: Collapsing and Transformation, behind a space that takes in others or not.
fn becomes(unit: u16, collapse: Collapse, ends_with_space: bool) -> Becomes {
    match unit {
        LINE_FEED if collapse != Collapse::Collapse => Becomes::Break,
        SPACE | TAB | LINE_FEED | 0x0D | 0x0C
            if matches!(collapse, Collapse::Collapse | Collapse::PreserveBreaks) =>
        {
            match ends_with_space {
                true => Becomes::Nothing,
                false => Becomes::Space,
            }
        }
        _ => Becomes::Itself,
    }
}

/// How many units of the text of its lines stand before each unit of a node's text, and behind the last. `count`: how many it has there,
/// which says whether a space stood before it that takes in others.
pub fn places(units: &[u16], style: &TextStyle, count: u32) -> Vec<u32> {
    let counted = |(mut ends_with_space, before)| {
        let (mut places, mut at) = (Vec::with_capacity(units.len() + 1), 0);
        cases::each(units, style.case(), before, &mut |count, own| {
            let is_pair = count == 2;
            places.push(at);
            for (i, unit) in own.iter().enumerate() {
                let what = becomes(*unit, style.collapse, ends_with_space);
                at += u32::from(what != Becomes::Nothing);
                ends_with_space = match what {
                    Becomes::Itself => false,
                    Becomes::Space | Becomes::Break => true,
                    Becomes::Nothing => ends_with_space,
                };
                if i == 0 && is_pair {
                    places.push(at);
                }
            }
        });
        places.push(at);
        places
    };
    // Nor does a node say whether it begins in a word, by which its first letter may become two.
    const LETTER: u16 = 0x61;
    let ways = [(false, SPACE), (true, SPACE), (false, LETTER)];
    let is_one = |places: &Vec<u32>| places.last() == Some(&count);
    let found = ways.into_iter().map(counted).find(is_one);
    found.unwrap_or_else(|| counted((true, LETTER)))
}

/// What was found of a drawing, and the node in it that is next.
struct Looks {
    next: Option<Ref<Node>>,
    /// Where the walk is in an element that hides what is in it (`motion::hides`): the node behind it, if there is one in the drawing.
    hidden: Option<Option<Ref<Node>>>,
    texts: Vec<(One<TextStyle>, Vec<u16>)>,
    foreign: Vec<(Ref<Node>, Port)>,
}

/// Makes the boxes, a node at each step.
pub struct Builder {
    boxes: Boxes,
    stack: Vec<Open>,
    begun: bool,
    root: Ref<Node>,
    is_quirky: bool,
    /// `Inline::counts_texts`.
    counts_texts: bool,
    counters: Counters,
    /// What the element that ended last had to do with them.
    passed: Vec<Passed>,
    /// How many boxes it made.
    pub made: usize,
    /// That of the box which is made next.
    span: Option<Span>,
    /// The container whose content it makes, and how deep that is.
    inside: Inside,
    level: u32,
    /// How many containers it met, and whether the box which is made next holds one.
    met: usize,
    holds: bool,
    /// The box of the element that was done last.
    delivered: Option<BoxId>,
    /// Whose first letter comes next, and whether an element around sought its own in the box which is made next.
    seeks: Option<Seeks>,
    is_sought: bool,
    /// The drawing that is being looked through, whose element comes again until that is done.
    looks: Option<Box<Looks>>,
}

/// The elements of HTML that show something else than what is in them.
const REPLACED: [&str; 12] = [
    "audio", "canvas", "embed", "iframe", "img", "input", "meter", "object", "progress", "select",
    "textarea", "video",
];

/// See `Builder::editing`: the box with its lines, and the style of the placeholder where that is seen.
struct Editing {
    lines: (BoxId, Vec<Option<ShownId>>),
    placeholder: Option<Arc<Style>>,
}

impl Builder {
    /// Makes those of a document, all but those that stand among `boxes`, whom each change was told of.
    pub fn new(mem: &Mem, root: Ref<Node>, boxes: Option<Boxes>) -> Builder {
        let mut boxes = boxes.unwrap_or_else(|| Boxes::new(mem));
        (boxes.root, boxes.window, boxes.bars) = (None, [Overflow::Visible; 2], None);
        Builder::of(mem, root, boxes)
    }

    fn of(mem: &Mem, root: Ref<Node>, boxes: Boxes) -> Builder {
        let document = mem.get(mem.get(root).owner());
        Builder {
            boxes,
            stack: Vec::new(),
            begun: false,
            counters: Counters::default(),
            passed: Vec::new(),
            made: 0,
            span: None,
            inside: None,
            level: 0,
            met: 0,
            holds: false,
            delivered: None,
            seeks: None,
            is_sought: false,
            looks: None,
            root,
            is_quirky: document.has(flag::QUIRKS),
            counts_texts: document.has(flag::QUIRKS) || document.has(flag::LIMITED_QUIRKS),
        }
    }

    /// Makes what is in a container that has this size. The styles of these know it, and `Boxes::changed_in` was told whose are others.
    pub fn inside(
        mem: &Mem,
        mut boxes: Boxes,
        r: Ref<Node>,
        id: BoxId,
        size: InnerSize,
    ) -> Builder {
        let own = boxes.containers.get(r).cloned();
        let own = own.expect("each container has its box");
        assert!(own.id == id, "the box is that of these boxes");
        boxes.empty(r);
        let made = Some(size);
        let (counters, level) = (own.counters.apart(), own.level);
        boxes.containers.entry(r, || Container { made, ..own });
        boxes.lines.clear();
        boxes.words.clear();
        Builder {
            counters,
            level,
            inside: Some((id, size)),
            ..Builder::of(mem, r, boxes)
        }
    }

    /// The box of the container with what is in it, once it is ready.
    pub fn made_box(&self) -> BoxId {
        self.delivered.expect("it is done")
    }

    /// Goes on. Ready with all boxes.
    pub fn step(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        work: &mut Work,
    ) -> Poll<()> {
        // Other worlds make boxes of the same contents between two steps.
        contents.styles.with(source.faces());
        if !self.begun {
            self.boxes.faces = source.faces().clone();
            if self.element(source, contents, self.root, work).is_pending() {
                return Poll::Pending;
            }
            self.begun = true;
        }
        while let Some(open) = self.stack.last() {
            if work.is_done() {
                return Poll::Pending;
            }
            let Some(next) = open.next else {
                work.charge(1);
                self.close(source, contents);
                continue;
            };
            let node = source.mem().get(next);
            let behind = match &open.listed {
                Some(listed) => listed.last().copied(),
                None => node.next().some(),
            };
            match node.kind() {
                Kind::Element => {
                    // The element may be open above this one behind the call.
                    let at = self.stack.len() - 1;
                    if self.element(source, contents, next, work).is_pending() {
                        return Poll::Pending;
                    }
                    self.stack[at].passes(behind);
                    // Behind the style, which needs what work is left to come any further.
                    work.charge(1);
                }
                Kind::Text | Kind::CDataSection => {
                    let units = text::units(source.store(), source.mem(), node.data());
                    work.charge(1 + units.len() as u64 / 16);
                    let (style, shown) = (open.style.clone(), open.shown);
                    let text = contents.styles.of(source.store(), &style).text;
                    self.stack.last_mut().expect("it is open").passes(behind);
                    let mut run = std::mem::take(self.run());
                    let to = (&style, &text, shown);
                    self.text_into(&mut run, (source, contents), &units, to, next);
                    *self.run() = run;
                }
                _ => self.stack.last_mut().expect("it is open").passes(behind),
            }
        }
        Poll::Ready(())
    }

    fn lines(&self, lines: Inline) -> Content {
        Content::Lines(Arc::new(Inline {
            counts_texts: self.counts_texts,
            ..lines
        }))
    }

    pub fn finish(self) -> Boxes {
        self.boxes
    }

    fn show(&mut self, style: Option<&Arc<Style>>, of: Ref<Node>) -> ShownId {
        if let Some(style) = style {
            self.boxes.wants.image(style);
        }
        let row = self.boxes.rows.entry(of, Row::default);
        let row = Arc::make_mut(&mut row.shown);
        row.push(Shown {
            style: style.cloned(),
            of,
            kids: Vec::new(),
            drawn: None,
            number: 0,
        });
        ShownId {
            of,
            part: row.len() as u32 - 1,
        }
    }

    fn set_kids(&mut self, shown: ShownId, kids: Vec<Option<ShownId>>) {
        let row = self.boxes.rows.entry(shown.of, Row::default);
        Arc::make_mut(&mut row.shown)[shown.part as usize].kids = kids;
    }

    fn is_part(&mut self, shown: ShownId, drawn: Option<Drawn>, number: u32) {
        let row = self.boxes.rows.entry(shown.of, Row::default);
        let own = &mut Arc::make_mut(&mut row.shown)[shown.part as usize];
        (own.drawn, own.number) = (drawn, number);
    }

    /// Whether it is the body that says how the window scrolls: the first of the root.
    fn is_body(&self, source: &dyn Source, r: Ref<Node>) -> bool {
        let mem = source.mem();
        let is = |r: Ref<Node>| mem.get(r).name() == QName::html(Name::BODY);
        let mut all = node::children(mem, self.root).filter(|r| mem.get(*r).is_a(Kind::Element));
        is(r) && all.find(|r| is(*r)) == Some(r)
    }

    fn filled(&mut self) -> &mut Filled {
        let mut open = self.stack.iter_mut().rev();
        let filled = open.find_map(|open| match &mut open.how {
            How::Fills(filled) => Some(&mut **filled),
            _ => None,
        });
        filled.expect("the root is one that is filled")
    }

    /// The number of the element whose box that is, among those that are open.
    fn filling(&self) -> usize {
        let at = self
            .stack
            .iter()
            .rposition(|open| matches!(open.how, How::Fills(_)));
        at.expect("the root is one that is filled")
    }

    fn run(&mut self) -> &mut Run {
        &mut self.filled().run
    }

    /// Begins with an element.
    fn element(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        r: Ref<Node>,
        work: &mut Work,
    ) -> Poll<()> {
        // The container whose content is made is met first of all.
        let is_itself = self.inside.is_some() && self.stack.is_empty();
        let port = self.port_of(r);
        if let Some(own) = self.boxes.kept.get(r).cloned()
            && !is_itself
            && self.seeks.is_none()
            && port.is_none()
            && own.holds.is_none_or(|of| of == self.inside)
            && self
                .counters
                .pass(own.passed.as_deref().unwrap_or_default())
        {
            let Kept { id, styled, .. } = own;
            self.met += usize::from(own.holds.is_some());
            self.put_box(contents, id, &styled, ShownId { of: r, part: 0 }, r);
            return Poll::Ready(());
        }
        let Poll::Ready(style) = source.style(r, work) else {
            return Poll::Pending;
        };
        let mut foreign = Vec::new();
        if source.mem().get(r).name() == QName::svg(Name::SVG) {
            match self.drawing(source, contents, (r, &style), work) {
                Poll::Ready(found) => foreign = found,
                Poll::Pending => return Poll::Pending,
            }
        }
        let is_top = raised::is_on_top(source.mem(), r);
        let mut styled = match self.boxes.containers.get(r).filter(|_| is_itself) {
            Some(own) => own.styled.clone(),
            None => {
                self.boxes.clear(r);
                self.styled(source, contents, (r, &style, is_top))
            }
        };
        if let Some(port) = port.filter(|_| styled.own.outer != Outer::None) {
            contents.styles.drawn(&mut styled, port);
        }
        let is_top = is_top && styled.own.outer != Outer::None;
        let is_inline = styled.own.outer == Outer::Inline && styled.own.inner == Inner::Flow;
        let (first, listed) = flat(source.store(), source.mem(), r);
        let name = source.mem().get(r).name();
        let tag = source.store().text(name.local()).to_string();
        // HTML §15.3.1 Hidden elements. Chrome makes no box whatever `display` says.
        let is_for_none = name == QName::html(Name::NOSCRIPT)
            && node::runs_scripts(source.mem(), source.mem().get(r).owner());
        if styled.own.outer == Outer::None || is_for_none {
            return Poll::Ready(());
        }
        if name.is_html() && tag == "option" {
            let units = fields::label(source.store(), source.mem(), r);
            work.charge(units.len() as u64 / 16);
            contents.styles.row(&mut styled);
            let held = vec![Held::Text(units)];
            self.parts((source, contents), (r, &style, &styled), held);
            return Poll::Ready(());
        }
        let is_list = name == QName::html(source.store().name("select"))
            && rows(source.store(), source.mem(), r).is_some();
        if is_list {
            contents.styles.block(&mut styled);
        }
        let is_replaced =
            is_replaced(name, &tag) && !is_list && styled.own.outer != Outer::Contents;
        if is_replaced && styled.own.part().is_some() {
            contents.styles.no_part(&mut styled);
        }
        let is_break = name.is_html() && tag == "br";
        let (level, begun) = (self.depth(), self.counters.begin());
        // A break has no box, whatever its style says of one.
        let is_later = !is_itself && !is_replaced && !is_break && styled.own.container[0];
        let before = is_later.then(|| Arc::new(self.counters.apart()));
        self.count(source, r, &styled, level);
        if is_later {
            self.counters.read_all();
        }
        let has_foreign = is_replaced && !foreign.is_empty();
        if (is_replaced || is_break || is_later) && !has_foreign {
            self.passed = self.counters.end(begun, level);
        }
        let ends = is_replaced || is_break || is_later || name.is_html() && tag == "wbr";
        if ends && !styled.own.is_floating() && !styled.own.is_out_of_flow() {
            self.seeks = None;
        }
        if let Some(counters) = before {
            self.later(source, contents, (r, &style, &styled), (counters, level));
            return Poll::Ready(());
        }
        let how = match styled.own.outer {
            // The root has no lines around it that it could end.
            _ if is_break && self.stack.is_empty() => return Poll::Ready(()),
            _ if is_break => {
                let shown = self.show(Some(&style), r);
                let clear = styled.own.clear;
                self.run().put_break(shown, r, clear);
                return Poll::Ready(());
            }
            _ if has_foreign => {
                let mut listed: Vec<_> = foreign.iter().rev().map(|(of, _)| *of).collect();
                let drawing = Drawing {
                    natural: source.natural(r).times(style.zoom),
                    styled,
                    ports: foreign,
                    kids: Vec::new(),
                    shown: Vec::new(),
                };
                let open = Open {
                    element: r,
                    shown: self.show(Some(&style), r),
                    style,
                    next: listed.pop(),
                    listed: Some(listed),
                    how: How::Draws(Box::new(drawing)),
                    outer: self.seeks.take(),
                    is_sought: false,
                    begun,
                    met: self.met,
                };
                self.stack.push(open);
                return Poll::Ready(());
            }
            _ if is_replaced && let Some(missing) = source.missing(r) => {
                self.missing(source, contents, (r, &style, &styled), missing);
                return Poll::Ready(());
            }
            _ if is_replaced => {
                let value = match &tag[..] {
                    "input" | "textarea" | "select" => source.value(r),
                    _ => Vec::new(),
                };
                let natural = match fields::control(source.store(), source.mem(), r, || value) {
                    None => source.natural(r),
                    Some(Control::Other(natural)) => {
                        let is_unsized = styled.own.size.contains(&Size::Auto);
                        if is_unsized && natural.size == [Some(LayoutUnit::ZERO); 2] {
                            self.boxes.gaps.insert("the size of a form control");
                        }
                        natural
                    }
                    Some(Control::Text { units, field }) => {
                        let is_written = matches!(field.wide, Wide::Columns(_));
                        let held = match is_written {
                            true => source.holds(r),
                            false => Vec::new(),
                        };
                        if !held.is_empty() {
                            contents.styles.block(&mut styled);
                            let of = (r, &style, &styled);
                            self.beside((source, contents), of, (units, field), held);
                            return Poll::Ready(());
                        }
                        self.field(source, contents, (r, &style, &styled), units, field);
                        return Poll::Ready(());
                    }
                    Some(Control::File { button, names }) => {
                        let of = (r, &style, &styled);
                        self.file((source, contents), of, (button, names));
                        return Poll::Ready(());
                    }
                    Some(Control::Parts) => {
                        let held = source.holds(r);
                        contents.styles.block(&mut styled);
                        self.parts((source, contents), (r, &style, &styled), held);
                        return Poll::Ready(());
                    }
                    Some(Control::Choice(all)) => {
                        self.choice(contents, (r, &style, &styled), all);
                        return Poll::Ready(());
                    }
                };
                let shown = self.show(Some(&style), r);
                let content = Content::Replaced(natural.times(style.zoom), Vec::new());
                self.deliver(contents, content, &styled, shown, r);
                return Poll::Ready(());
            }
            Outer::Contents => How::Nothing,
            _ if is_inline && !self.stack.is_empty() => {
                let shown = self.show(Some(&style), r);
                let item = Item::Open(styled.own.clone(), styled.text.clone());
                let run = self.run();
                run.put(item, Some(shown), r);
                run.depth += 1;
                How::Inline
            }
            _ => How::Fills(Box::new(Filled::new(&styled, &mut self.boxes.gaps))),
        };
        let (outer, is_sought) = match how {
            How::Fills(_) => self.seeks_in(source, &styled.own, r),
            _ => (None, false),
        };
        // An inline box has its own already, and its texts are shown as it is.
        let shown = match how {
            How::Inline => ShownId { of: r, part: 0 },
            _ => self.show(Some(&style), r),
        };
        self.stack.push(Open {
            element: r,
            style,
            next: first,
            listed,
            how,
            shown,
            begun,
            met: self.met,
            outer,
            is_sought,
        });
        if styled.own.is_list_item {
            self.marker(source, contents, r);
        }
        if is_top {
            self.backdrop(source, contents);
        }
        self.generated(source, contents, Pseudo::Before);
        if name.is_html() && tag == "optgroup" {
            let label = fields::attribute(source.store(), source.mem(), r, "label");
            let label = Held::Text(label.unwrap_or_default().encode_utf16().collect());
            let label = ControlPart::new((Pseudo::OptgroupLabel, ""), vec![label]);
            self.hold((source, contents), vec![Held::Part(label)]);
        }
        Poll::Ready(())
    }

    /// The viewport of an element that the drawing on top has as a `foreignObject`.
    fn port_of(&self, r: Ref<Node>) -> Option<Port> {
        match &self.stack.last()?.how {
            How::Draws(own) => own.ports.iter().find(|(of, _)| *of == r).map(|of| of.1),
            _ => None,
        }
    }

    /// Has the elements in an `svg` have their styles, by which their animations begin, and notes the texts, whose faces are asked for with
    /// those of the lines. Who paints them places them: `renderer-svg`. Gives the `foreignObject`s in it that are rendered.
    fn drawing(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        (r, style): (Ref<Node>, &Style),
        work: &mut Work,
    ) -> Poll<Vec<(Ref<Node>, Port)>> {
        let begins = || {
            Box::new(Looks {
                next: node::after(source.mem(), r, r).map(|next| next.0),
                hidden: motion::hides(source.store(), source.mem(), r, style).then_some(None),
                texts: Vec::new(),
                foreign: Vec::new(),
            })
        };
        let mut looks = self.looks.take().unwrap_or_else(begins);
        while let Some(at) = looks.next {
            if work.is_done()
                || self
                    .look(source, contents, (r, at), &mut looks, work)
                    .is_pending()
            {
                self.looks = Some(looks);
                return Poll::Pending;
            }
            // Behind the style, which needs what work is left to come any further.
            work.charge(1);
        }
        for (style, units) in &looks.texts {
            self.boxes.wants.text(style, units);
        }
        self.boxes.words.extend(looks.texts);
        Poll::Ready(looks.foreign)
    }

    /// Looks at one node of a drawing.
    fn look(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        (root, at): (Ref<Node>, Ref<Node>),
        looks: &mut Looks,
        work: &mut Work,
    ) -> Poll<()> {
        let mem = source.mem();
        let of = mem.get(at);
        let foreign = QName::svg(source.store().name("foreignObject"));
        looks.hidden = looks.hidden.filter(|behind| *behind != Some(at));
        if of.is_a(Kind::Element) && of.name() == foreign {
            let next = node::behind(mem, root, at).map(|next| next.0);
            let Poll::Ready(port) = self.stands(source, contents, (root, at), work) else {
                return Poll::Pending;
            };
            looks.foreign.extend(port.map(|port| (at, port)));
            looks.next = next;
            return Poll::Ready(());
        }
        let next = node::after(mem, root, at).map(|next| next.0);
        let is_element = of.is_a(Kind::Element);
        let is_copy = is_element && of.name() == QName::svg(source.store().name("use"));
        let texts = if is_copy || is_element && looks.hidden.is_none() {
            let Poll::Ready(style) = source.style(at, work) else {
                return Poll::Pending;
            };
            if looks.hidden.is_none() {
                let behind = || node::behind(source.mem(), root, at).map(|next| next.0);
                looks.hidden = motion::hides(source.store(), source.mem(), at, &style).then(behind);
            }
            match is_copy {
                true => source.copied(at, &style),
                false => Vec::new(),
            }
        } else if drawing::is_text(source.store(), mem, at) {
            let Poll::Ready(style) = source.style(of.parent(), work) else {
                return Poll::Pending;
            };
            vec![(at, style)]
        } else {
            Vec::new()
        };
        work.charge(texts.len() as u64);
        for (text, style) in texts {
            let style = contents.styles.of(source.store(), &style).text;
            let units = source.mem().get(text).data();
            let units = text::units(source.store(), source.mem(), units);
            let units = transformed(&units, style.case(), SPACE);
            looks.texts.push((style, units));
        }
        looks.next = next;
        Poll::Ready(())
    }

    /// The viewport that an element in an `svg` stands in, or none where it is not rendered.
    fn stands(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        (root, r): (Ref<Node>, Ref<Node>),
        work: &mut Work,
    ) -> Poll<Option<Port>> {
        let mut way = Vec::new();
        let mut at = r;
        loop {
            if at != root && !drawing::is_seen(source.store(), source.mem(), at) {
                return Poll::Ready(None);
            }
            let Poll::Ready(style) = source.style(at, work) else {
                return Poll::Pending;
            };
            if style.hides() {
                return Poll::Ready(None);
            }
            way.push((at, style));
            if at == root {
                break;
            }
            at = source.mem().get(at).parent();
        }
        way.reverse();
        // Its own size is not that of a viewport around it.
        way.pop();
        let port = drawing::port(source.store(), source.mem(), &mut contents.styles, &way);
        Poll::Ready(Some(port))
    }

    /// What layout asks of the style of an element, by where it stands.
    fn styled(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        (r, style, is_top): (Ref<Node>, &Arc<Style>, bool),
    ) -> Styled {
        let mut styled = contents.styles.of(source.store(), style);
        let is_page = self.inside.is_none();
        let is_root = is_page && self.stack.is_empty();
        let is_body = is_page && self.stack.len() == 1 && self.is_body(source, r);
        if is_root || is_body {
            self.boxes.is_rtl = styled.text.is_rtl;
        }
        let scrolls = |of: &Overflow| matches!(of, Overflow::Auto | Overflow::Scroll);
        if is_root || is_body || styled.own.overflow.iter().any(scrolls) {
            let bars = Bars::of_page(source, r, style);
            // ScrollbarStyleSource: those of the window are what the body says, where the root has nothing of css-scrollbars-1.
            let has_box = !matches!(styled.own.outer, Outer::None | Outer::Contents);
            let is_free = self
                .stack
                .first()
                .is_none_or(|root| !is_standard(&root.style));
            if is_root || is_body && is_free && has_box && bars.is_some() {
                let mut own = bars.clone().unwrap_or_else(|| styled.own.bars.clone());
                // The gutter is what the root says.
                if let Some(of_root) = &self.boxes.bars {
                    own.is_stable = of_root.is_stable;
                }
                self.boxes.bars = Some(own);
            }
            if let Some(bars) = bars {
                contents.styles.with_bars(&mut styled, bars);
            }
        }
        if (is_root || is_body) && self.boxes.window[0] == Overflow::Visible {
            self.boxes.window = styled.own.overflow;
            contents.styles.without_overflow(&mut styled);
        }
        if self.is_quirky && (is_root || is_body) {
            contents.styles.filling(&mut styled);
        }
        if is_top && styled.own.outer != Outer::None {
            contents.styles.on_top(&mut styled);
        }
        let name = source.mem().get(r).name();
        if name == QName::html(Name::LEGEND) {
            contents.styles.legend(&mut styled);
        }
        if name == QName::html(Name::FIELDSET)
            && !matches!(styled.own.outer, Outer::None | Outer::Contents)
        {
            contents.styles.fieldset(&mut styled, style);
        }
        styled
    }

    /// How deep what comes next stands.
    fn depth(&self) -> u32 {
        self.level + self.stack.len() as u32
    }

    /// Puts the box of a container where it belongs. What is in it is made by itself: see `Builder::inside`.
    fn later(
        &mut self,
        source: &dyn Source,
        contents: &mut Contents,
        (r, style, styled): (Ref<Node>, &Arc<Style>, &Styled),
        (counters, level): (Arc<Counters>, u32),
    ) {
        let shown = self.show(Some(style), r);
        let by = match self.inside {
            Some((around, size)) => By::In(around, size),
            None => By::Page(contents.stamp()),
        };
        let content = Content::Later(Later { of: r, by });
        let field = field_of(source, r, styled);
        (self.met, self.holds) = (self.met + 1, true);
        self.deliver_field(contents, (content, field), styled, shown, r);
        let id = self.delivered.expect("it was delivered");
        let own = Container {
            id,
            styled: styled.clone(),
            counters,
            level,
            made: None,
        };
        self.boxes.containers.entry(r, || own);
        Arc::make_mut(&mut self.boxes.named).insert(r);
    }

    /// Has the counters of an element that is so deep.
    fn count(&mut self, source: &dyn Source, r: Ref<Node>, styled: &Styled, level: u32) {
        let said = styled.counts.as_deref().map_or(&[][..], Vec::as_slice);
        let is_item = styled.own.is_list_item;
        let all = lists::does(
            source.store(),
            source.mem(),
            r,
            is_item,
            said,
            &self.counters,
        );
        for of in all {
            let level = level + u32::from(of.is_inside);
            self.counters.say(of.name, of.says, level, Some(of.step));
        }
    }

    /// css-lists-3 §3 Markers: that of the element on top, in its lines or beside it.
    fn marker(&mut self, source: &mut dyn Source, contents: &mut Contents, r: Ref<Node>) {
        let Some(style) = source.pseudo(r, Pseudo::Marker) else {
            return;
        };
        let item = self.stack.last().expect("the item is open").style.clone();
        if word(&item, "list-style-image") != "none" {
            self.boxes.gaps.insert("`list-style-image`");
        }
        let text = contents.styles.of(source.store(), &style).text;
        let text = contents.styles.text(fields::in_line(&text));
        let (mark, shows) = match word(&style, "content") {
            "none" => return,
            "normal" => match lists::marker(source, &item, &mut self.counters) {
                None => return,
                Some(shows @ lists::Shows::Mark(mark)) => (Some(mark), shows),
                Some(shows) => (None, shows),
            },
            _ => {
                let (units, gap) = lists::content(source, &style, &mut self.counters);
                self.boxes.gaps.extend(gap);
                (
                    None,
                    lists::Shows::Text(transformed(&units, text.case(), SPACE)),
                )
            }
        };
        if let lists::Shows::Text(units) = &shows {
            self.boxes.wants.text(&text, units);
        }
        let is_inline = matches!(
            self.stack.last(),
            Some(Open {
                how: How::Inline,
                ..
            })
        );
        let shown = self.show(Some(&style), r);
        if is_inline || word(&item, "list-style-position") == "inside" {
            let own = contents.styles.own(lists::inside(mark, &text));
            let run = self.run();
            run.put(Item::Open(own, text.clone()), Some(shown), Ref::NONE);
            run.put_marker(&shows, &text, shown);
            run.put(Item::Close, None, Ref::NONE);
            return;
        }
        let mut run = Run::default();
        run.put_marker(&shows, &text, shown);
        let style = contents.styles.own(BoxStyle {
            is_marker: true,
            ..BoxStyle::anonymous()
        });
        let new = contents.put(BoxNode {
            style,
            text,
            content: self.lines(run.lines),
            field: None,
            span: None,
        });
        self.boxes.lines.push(new);
        let around = self.show(None, r);
        self.set_kids(around, run.shown);
        self.filled().marker = Some((new, around));
    }

    /// HTML §15.4.2 Images: an `img` that shows none is its text, behind a sign that something is missing. As HTMLImageFallbackHelper has it,
    /// one that says how large it is is a frame of that size, unless it has a text.
    fn missing(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        (r, style, styled): (Ref<Node>, &Arc<Style>, &Styled),
        of: Missing,
    ) {
        /// The sides of the least frame that has the sign in it.
        const FRAMED: f32 = 18.0;
        let mut own = BoxStyle::clone(&styled.own);
        let is_said = |size: &Size| *size != Size::Auto;
        if self.is_quirky {
            match own.size.each_ref().map(is_said) {
                [true, false] => own.size[1] = own.size[0].clone(),
                [false, true] => own.size[0] = own.size[1].clone(),
                _ => {}
            }
        }
        let said = own.size.iter().filter(|size| is_said(size)).count();
        let has_size = said == 2 || said == 1 && own.ratio.is_some();
        let is_framed = has_size && (self.is_quirky || !of.has_alt);
        let is_less = |size: &Size| match size {
            Size::Of(Length::Of(size)) => *size < LayoutUnit::of(FRAMED * styled.own.zoom.get()),
            _ => false,
        };
        let is_small = own.size.iter().any(is_less);
        let has_sign = match (&of.text, is_framed) {
            (_, true) => !is_small,
            (Some(text), false) => !text.is_empty(),
            (None, false) => of.has_source,
        };
        if !is_framed && own.outer == Outer::Inline && own.inner == Inner::Flow {
            (own.size, own.ratio) = ([Size::Auto, Size::Auto], None);
        }
        own.inner = Inner::FlowRoot;
        // The box itself is the first that the element shows, by which it is found again.
        let shown = self.show(Some(style), r);
        let mut run = Run::default();
        if has_sign && let Some(style) = source.pseudo(r, Pseudo::BrokenImage) {
            let is_rtl = styled.text.is_rtl;
            let sign = BoxStyle {
                float: if is_rtl { Side::Right } else { Side::Left },
                ..BoxStyle::anonymous()
            };
            let own = contents.styles.own(sign);
            let sign = contents.put(BoxNode {
                style: own,
                text: styled.text.clone(),
                content: Content::Replaced(Natural::broken().times(style.zoom), Vec::new()),
                field: None,
                span: None,
            });
            let sign_shown = self.show(Some(&style), r);
            run.put(Item::Aside(sign), Some(sign_shown), Ref::NONE);
        }
        let units = transformed(&of.text.unwrap_or_default(), styled.text.case(), SPACE);
        self.boxes.wants.text(&styled.text, &units);
        let styled = Styled {
            own: contents.styles.own(own),
            ..styled.clone()
        };
        run.put_text(&units, &styled.text, shown);
        let items = std::mem::take(&mut run.shown);
        let mut content = self.lines(run.lines);
        let mut kids = items;
        if is_framed && let Some(style) = source.pseudo(r, Pseudo::AltText) {
            let own = &styled.own;
            let mut frame = BoxStyle::clone(&contents.styles.of(source.store(), &style).own);
            frame.size = own.size.clone();
            frame.most = own.most.clone();
            if is_small {
                frame.border = [LayoutUnit::ZERO; 4];
                frame.padding = [const { Length::ZERO }; 4];
            }
            let own = contents.styles.own(frame);
            let frame = contents.put(BoxNode {
                style: own,
                text: styled.text.clone(),
                content,
                field: None,
                span: None,
            });
            self.boxes.lines.push(frame);
            let around = self.show((!is_small).then_some(&style), r);
            self.set_kids(around, kids);
            (content, kids) = (Content::Blocks(vec![frame]), vec![Some(around)]);
        }
        self.set_kids(shown, kids);
        self.deliver(contents, content, &styled, shown, r);
    }

    /// A control with a text in it.
    fn field(
        &mut self,
        source: &mut dyn Source,
        contents: &mut Contents,
        of: (Ref<Node>, &Arc<Style>, &Styled),
        units: Vec<u16>,
        field: Field,
    ) {
        let (r, style, styled) = of;
        let shown = self.show(Some(style), r);
        let made = self.editing((source, contents), of, units, &field);
        let held = (styled, made.placeholder);
        self.put_field(contents, (made.lines, field), held, shown, r);
    }

    /// The box with the text of a control, which is that of the page or its placeholder.
    fn editing(
        &mut self,
        (source, contents): (&mut dyn Source, &mut Contents),
        (r, style, styled): (Ref<Node>, &Arc<Style>, &Styled),
        mut units: Vec<u16>,
        field: &Field,
    ) -> Editing {
        let shown = self.show(Some(style), r);
        let (mut own, mut text) = (shown, styled.text.clone());
        // One that is written in shows its text as far as it goes, and so does its placeholder.
        let is_whole = matches!(field.wide, Wide::Columns(_)) && focus::is(source.mem(), r);
        let mut sign = ellipsis(style).filter(|_| !is_whole);
        let placeholder = match units.is_empty() && matches!(field.wide, Wide::Columns(_)) {
            true => fields::placeholder(source.store(), source.mem(), r),
            false => None,
        };
        let mut held = None;
        if let Some(placeholder) = placeholder {
            held = source.pseudo(r, Pseudo::Placeholder);
            if let Some(style) = &held {
                text = contents.styles.of(source.store(), style).text;
                sign = sign.and_then(|_| ellipsis(style));
                (own, units) = (self.show(Some(style), r), placeholder);
            }
        }
        if field.rows == Rows::Own {
            text = contents.styles.text(match field.wide {
                Wide::Columns(_) => fields::written(&text),
                _ => fields::in_line(&text),
            });
        }
        // What is written in goes under its padding, in a line of its own, and the label of a button does not.
        let cuts = match field {
            Field {
                wide: Wide::Columns(_),
                rows: Rows::Own,
                ..
            } => Overflow::Clip,
            _ => Overflow::Visible,
        };
        let inside = contents.styles.own(BoxStyle {
            ellipsis: sign,
            overflow: [cuts; 2],
            // Where it stands in a row it has what the others leave, and is no wider for a long text.
            least: [Size::Of(Length::ZERO), Size::Auto],
            item: ItemStyle {
                grow: Float::of(1.0),
                ..ItemStyle::default()
            },
            ..BoxStyle::anonymous()
        });
        Editing {
            lines: self.lines_of(contents, inside, &text, &[&units], own),
            placeholder: held,
        }
    }

    /// A select, which shows the first of the texts.
    fn choice(
        &mut self,
        contents: &mut Contents,
        (r, style, styled): (Ref<Node>, &Arc<Style>, &Styled),
        all: Vec<Vec<u16>>,
    ) {
        let shown = self.show(Some(style), r);
        let inside = contents.styles.own(BoxStyle {
            ellipsis: ellipsis(style),
            ..fields::of_choice(style)
        });
        let text = contents.styles.text(fields::in_line(&styled.text));
        let (first, rest) = all.split_first().expect("the one that is shown");
        let rest: Vec<&[u16]> = rest.iter().map(Vec::as_slice).collect();
        let widest = self
            .lines_of(contents, inside.clone(), &text, &rest, shown)
            .0;
        let new = self.lines_of(contents, inside, &text, &[first], shown);
        let field = Field {
            wide: Wide::As(widest),
            rows: match word(style, "appearance") {
                "none" => Rows::Own,
                _ => Rows::Letters(2),
            },
            is_middle: true,
        };
        self.put_field(contents, (new, field), (styled, None), shown, r);
    }

    /// The box in a field, with a line for each text at least, and what its items show.
    fn lines_of(
        &mut self,
        contents: &mut Contents,
        style: One<BoxStyle>,
        text: &One<TextStyle>,
        all: &[&[u16]],
        shown: ShownId,
    ) -> (BoxId, Vec<Option<ShownId>>) {
        let mut run = Run::default();
        for units in all {
            let units = transformed(units, text.case(), SPACE);
            self.boxes.wants.text(text, &units);
            run.put_text(&units, text, shown);
            // The line that a text without any has, and that behind its last line feed.
            run.put_break(shown, Ref::NONE, [false; 2]);
        }
        let new = contents.put(BoxNode {
            style,
            text: text.clone(),
            content: self.lines(run.lines),
            field: None,
            span: None,
        });
        self.boxes.lines.push(new);
        (new, run.shown)
    }

    /// `held`: the style of the placeholder, whose box it is where that is seen.
    fn put_field(
        &mut self,
        contents: &mut Contents,
        ((new, items), field): ((BoxId, Vec<Option<ShownId>>), Field),
        (styled, held): (&Styled, Option<Arc<Style>>),
        shown: ShownId,
        r: Ref<Node>,
    ) {
        let inside = self.show(held.as_ref(), r);
        self.set_kids(inside, items);
        self.set_kids(shown, vec![Some(inside)]);
        let content = Content::Blocks(vec![new]);
        self.deliver_field(contents, (content, Some(field)), styled, shown, r);
    }

    /// css-content-3 §1: what `::before` or `::after` of the element on top shows.
    fn generated(&mut self, source: &mut dyn Source, contents: &mut Contents, pseudo: Pseudo) {
        let element = self.stack.last().expect("an element is open").element;
        let Some(style) = source.pseudo(element, pseudo) else {
            return;
        };
        if matches!(word(&style, "content"), "none" | "normal") {
            return;
        }
        let styled = contents.styles.of(source.store(), &style);
        if styled.own.outer == Outer::None {
            return;
        }
        let (level, begun) = (self.depth(), self.counters.begin());
        for (name, says) in styled.counts.iter().flat_map(|all| all.iter()) {
            self.counters.say(*name, *says, level, None);
        }
        let (units, gap) = lists::content(source, &style, &mut self.counters);
        self.boxes.gaps.extend(gap);
        self.counters.end(begun, level);
        let shown = self.show(Some(&style), element);
        let to = (&style, &styled.text, shown);
        let is_inline = styled.own.outer == Outer::Inline && styled.own.inner == Inner::Flow;
        if is_inline || styled.own.outer == Outer::Contents {
            let mut run = std::mem::take(self.run());
            if is_inline {
                let item = Item::Open(styled.own.clone(), styled.text.clone());
                run.put(item, Some(shown), Ref::NONE);
            }
            self.text_into(&mut run, (source, contents), &units, to, Ref::NONE);
            if is_inline {
                run.put(Item::Close, None, Ref::NONE);
            }
            *self.run() = run;
            return;
        }
        let (outer, _) = self.seeks_in(source, &styled.own, Ref::NONE);
        let mut filled = Filled::new(&styled, &mut self.boxes.gaps);
        self.text_into(&mut filled.run, (source, contents), &units, to, Ref::NONE);
        self.seeks = outer;
        self.fill(
            source,
            contents,
            (element, &style, shown),
            (filled, Ref::NONE),
            None,
        );
    }

    /// css-position-4 §3.3 The ::backdrop Pseudo-Element. Its box stands in that of the element, and is painted right below it: see `Order`.
    ///
    /// Residual. Not covered: that of an element which has no boxes in it, as an image. The next diff builds: a box beside its own. Absence
    /// shows as: a picture shown as a popover, whose backdrop stays unseen.
    fn backdrop(&mut self, source: &mut dyn Source, contents: &mut Contents) {
        let element = self.stack.last().expect("an element is open").element;
        let Some(style) = source.pseudo(element, Pseudo::Backdrop) else {
            return;
        };
        let mut styled = contents.styles.of(source.store(), &style);
        if styled.own.outer == Outer::None {
            return;
        }
        contents.styles.on_top(&mut styled);
        let shown = self.show(Some(&style), element);
        let content = Content::Blocks(Vec::new());
        self.deliver(contents, content, &styled, shown, Ref::NONE);
    }

    /// The element on top has no more children.
    fn close(&mut self, source: &mut dyn Source, contents: &mut Contents) {
        let is_drawing = |open: &Open| matches!(open.how, How::Draws(_));
        if !self.stack.last().is_some_and(is_drawing) {
            self.generated(source, contents, Pseudo::After);
        }
        let open = self.stack.pop().expect("an element is open");
        self.passed = self.counters.end(open.begun, self.depth());
        self.holds = self.met > open.met;
        match open.how {
            How::Nothing => {}
            How::Inline => {
                let run = self.run();
                run.put(Item::Close, None, Ref::NONE);
                run.depth -= 1;
            }
            How::Fills(filled) => {
                (self.seeks, self.is_sought) = (open.outer, open.is_sought);
                let of = (open.element, &*open.style, open.shown);
                self.fill(source, contents, of, (*filled, open.element), None);
            }
            How::Draws(own) => {
                let Drawing {
                    styled,
                    natural,
                    kids,
                    shown,
                    ..
                } = *own;
                self.seeks = open.outer;
                self.set_kids(open.shown, shown);
                let content = Content::Replaced(natural, kids);
                self.deliver(contents, content, &styled, open.shown, open.element);
            }
        }
    }

    /// The box of an element or of a pseudo-element of it, whose content is whole. Only that of the element itself is `placed` as its own.
    fn fill(
        &mut self,
        source: &dyn Source,
        contents: &mut Contents,
        (element, style, shown): (Ref<Node>, &Style, ShownId),
        (mut filled, placed): (Filled, Ref<Node>),
        mut field: Option<Field>,
    ) {
        let is_item = filled.marker.is_some() && filled.run.lines.items.is_empty();
        let has_line = || {
            let is_table = filled.styled.own.inner == Inner::Table;
            !is_table && !placed.is_none() && source.has_line(element)
        };
        // An inline box alone has a line, but none with a height.
        let is_empty = filled.kids.is_empty() && !filled.run.is_filled;
        if is_empty && (is_item || has_line()) {
            // As in Chrome 159 an item without anything in it has a line that its marker stands on.
            filled.run.put_break(shown, Ref::NONE, [false; 2]);
        }
        self.flush(&mut filled, element, contents, true);
        self.fix_up(contents, (element, style, placed), &mut filled);
        if let Some((marker, shown)) = filled.marker {
            match filled.run.is_lines() {
                true => filled.run.put(Item::Aside(marker), Some(shown), Ref::NONE),
                false => {
                    filled.kids.push(marker);
                    filled.shown.push(Some(shown));
                }
            }
        }
        let (content, kids) = match filled.run.is_lines() {
            true => (self.lines(filled.run.lines), filled.run.shown),
            false if filled.styled.own.inner == Inner::Table => {
                let own = &filled.styled.own;
                let table = Table::new(contents, own, std::mem::take(&mut filled.kids));
                // Of one whose borders are collapsed the table has the halves of the widest.
                if table.lines.is_some() {
                    filled.styled.own = contents.styles.own(BoxStyle {
                        border: table.border,
                        ..BoxStyle::clone(own)
                    });
                }
                (Content::Table(Arc::new(table)), filled.shown)
            }
            false if filled.styled.own.inside.is_some() => {
                (Content::Fieldset(filled.kids), filled.shown)
            }
            false if filled.styled.own.columns.is_some() => {
                (Content::Columns(filled.kids), filled.shown)
            }
            false if fixup::has_parts_alone(&filled.styled.own) => {
                (Content::Part(filled.kids), filled.shown)
            }
            false if filled.styled.own.flex.is_some() => (Content::Flex(filled.kids), filled.shown),
            false if filled.styled.own.grid.is_some() => (Content::Grid(filled.kids), filled.shown),
            false => (Content::Blocks(filled.kids), filled.shown),
        };
        let count = match &content {
            Content::Lines(inline) => inline.items.len(),
            Content::Blocks(kids)
            | Content::Part(kids)
            | Content::Columns(kids)
            | Content::Fieldset(kids)
            | Content::Flex(kids)
            | Content::Grid(kids) => kids.len(),
            Content::Table(table) => table.kids.len(),
            Content::Replaced(..) | Content::Later(_) => 0,
        };
        debug_assert_eq!(count, kids.len(), "each child says what it shows");
        self.set_kids(shown, kids);
        let styled = &filled.styled;
        if !placed.is_none() {
            field = field.or_else(|| field_of(source, element, styled));
            self.span = fixup::span(
                source.store(),
                source.mem(),
                element,
                &styled.own,
                self.is_quirky,
            );
        }
        self.deliver_field(contents, (content, field), styled, shown, placed);
    }

    /// Puts a box that is done where it belongs in what is around.
    fn deliver(
        &mut self,
        contents: &mut Contents,
        content: Content,
        styled: &Styled,
        shown: ShownId,
        of: Ref<Node>,
    ) {
        self.deliver_field(contents, (content, None), styled, shown, of);
    }

    fn deliver_field(
        &mut self,
        contents: &mut Contents,
        (content, field): (Content, Option<Field>),
        styled: &Styled,
        shown: ShownId,
        of: Ref<Node>,
    ) {
        self.made += 1;
        let mut style = styled.own.clone();
        // As in Chrome 159 a button that scrolls goes by its last line all the same, and a text area only where it does not.
        let source = field.as_ref().map(|field| match field.rows {
            Rows::Own | Rows::Letters(_) => style.source.or(Some(1)),
            Rows::Lines(_) => (!style.scrolls()).then_some(1),
            Rows::Items(_) => style.source,
        });
        if field
            .as_ref()
            .is_some_and(|field| matches!(field.rows, Rows::Items(_)))
        {
            self.boxes.wants.text(&styled.text, &[]);
            self.boxes.words.push((styled.text.clone(), Vec::new()));
        }
        if let Some(source) = source.filter(|source| *source != style.source) {
            style = contents.styles.own(BoxStyle {
                source,
                ..(*style).clone()
            });
        }
        if let Some(sign) = &style.ellipsis {
            self.boxes.wants.text(&styled.text, sign);
        }
        let new = contents.put(BoxNode {
            style,
            text: styled.text.clone(),
            content,
            field,
            span: std::mem::take(&mut self.span),
        });
        if matches!(contents.get(new).content, Content::Lines(_)) {
            self.boxes.lines.push(new);
        }
        self.delivered = Some(new);
        if self.stack.is_empty() && self.inside.is_some() {
            return;
        }
        if self.stack.is_empty() {
            let place = Place {
                of: Ref::NONE,
                at: None,
                items: None,
                inner: None,
            };
            self.boxes.place(of, place);
            (self.boxes.root, self.boxes.first_shown) = (Some(new), shown);
            return;
        }
        // What the root and its body have for the window is not theirs, and they are around any change.
        let holds = std::mem::take(&mut self.holds).then_some(self.inside);
        // What may have the first letter of an element around is made again each time.
        let is_sought = std::mem::take(&mut self.is_sought);
        if (self.stack.len() > 1 || self.inside.is_some()) && !of.is_none() && !is_sought {
            let kept = Kept {
                id: new,
                styled: styled.clone(),
                passed: (!self.passed.is_empty()).then(|| self.passed.as_slice().into()),
                holds,
            };
            self.boxes.kept.entry(of, || kept);
        }
        self.put_box(contents, new, styled, shown, of);
    }

    fn put_box(
        &mut self,
        contents: &mut Contents,
        new: BoxId,
        styled: &Styled,
        shown: ShownId,
        of: Ref<Node>,
    ) {
        if let Some(open) = self.stack.last_mut()
            && let How::Draws(drawing) = &mut open.how
        {
            let place = Place {
                of: open.element,
                at: Some(Path::Kid(drawing.kids.len() as u32)),
                items: None,
                inner: None,
            };
            drawing.kids.push(new);
            drawing.shown.push(Some(shown));
            self.boxes.place(of, place);
            return;
        }
        let own = &styled.own;
        let filled = self.filled();
        let is_out = own.is_out_of_flow() || own.is_floating();
        let is_legend = own.is_legend && filled.styled.own.inside.is_some() && !is_out;
        if is_legend && filled.legend.is_none() && filled.run.depth == 0 {
            filled.legend = Some((new, shown));
            let place = Place {
                of: self.stack[self.filling()].element,
                at: Some(Path::Kid(LEGEND)),
                items: None,
                inner: None,
            };
            self.boxes.place(of, place);
            return;
        }
        let run = &mut filled.run;
        if !filled.is_of_items && is_out {
            run.put(Item::Aside(new), Some(shown), of);
        } else if (!filled.is_of_items || filled.is_old) && own.outer == Outer::Inline {
            run.lines.units.push(OBJECT);
            run.put(Item::Atomic(new), Some(shown), of);
            (run.is_filled, run.ends_with_space) = (true, false);
        } else if run.depth > 0 && own.part().is_some() {
            let (new, shown, inner) = self.table_in_line(contents, new, styled, shown);
            let run = self.run();
            run.lines.units.push(OBJECT);
            run.put(Item::Atomic(new), shown, of);
            if let Some(own) = run.of.last_mut().filter(|own| own.of == of) {
                own.inner = Some(inner);
            }
            (run.is_filled, run.ends_with_space) = (true, false);
        } else if run.depth > 0 {
            run.lines.units.push(OBJECT);
            run.put(Item::Block(new), Some(shown), of);
            (run.is_filled, run.ends_with_space) = (true, true);
        } else {
            self.put_kid(contents, new, shown, of);
        }
    }

    /// A block below what was there: the lines that were gathered are an anonymous one.
    fn put_kid(&mut self, contents: &mut Contents, new: BoxId, shown: ShownId, of: Ref<Node>) {
        let at = self.filling();
        let element = self.stack[at].element;
        let How::Fills(mut filled) = std::mem::replace(&mut self.stack[at].how, How::Nothing)
        else {
            unreachable!("it was looked for");
        };
        self.flush(&mut filled, element, contents, false);
        if !of.is_none() {
            let place = Place {
                of: element,
                at: Some(Path::Kid(filled.kids.len() as u32)),
                items: None,
                inner: None,
            };
            self.boxes.place(of, place);
        }
        filled.kids.push(new);
        filled.shown.push(Some(shown));
        self.stack[at].how = How::Fills(filled);
    }

    /// The lines gathered in a container go among its blocks, or stay to be all it has if `ends` and there are none.
    fn flush(
        &mut self,
        filled: &mut Filled,
        element: Ref<Node>,
        contents: &mut Contents,
        ends: bool,
    ) {
        let is_all = ends
            && filled.kids.is_empty()
            && !filled.is_of_items
            && !fixup::has_parts_alone(&filled.styled.own)
            && filled.styled.own.columns.is_none()
            && filled.styled.own.inside.is_none()
            && filled.run.is_lines();
        let run = match is_all {
            true => std::mem::take(&mut filled.run.of),
            false => {
                let run = std::mem::take(&mut filled.run);
                if !run.is_lines() {
                    self.scatter(run, filled, element);
                    return;
                }
                let own = &filled.styled.own;
                let style = match own.ellipsis.clone().filter(|_| !filled.is_of_items) {
                    // As in Chrome 159 the lines among the blocks of a box are cut as its own are.
                    Some(ellipsis) => contents.styles.own(BoxStyle {
                        ellipsis: Some(ellipsis),
                        ..BoxStyle::anonymous()
                    }),
                    None => contents.styles.anonymous(),
                };
                let lines = Inline {
                    is_behind: !filled.kids.is_empty() && !filled.is_of_items,
                    ..run.lines
                };
                let new = contents.put(BoxNode {
                    style,
                    text: filled.styled.text.clone(),
                    content: self.lines(lines),
                    field: None,
                    span: None,
                });
                self.boxes.lines.push(new);
                filled.kids.push(new);
                let shown = self.show(None, element);
                self.set_kids(shown, run.shown);
                filled.shown.push(Some(shown));
                run.of
            }
        };
        for Owned { items, of, inner } in run {
            let place = Place {
                of: element,
                at: (!is_all).then(|| Path::Kid(filled.kids.len() as u32 - 1)),
                items: Some(items),
                inner,
            };
            self.boxes.place(of, place);
        }
    }

    /// Lines without anything that makes one: what floats or is positioned stands among the blocks.
    fn scatter(&mut self, run: Run, filled: &mut Filled, element: Ref<Node>) {
        let mut of = run.of.into_iter().peekable();
        for ((at, item), shown) in run.lines.items.into_iter().enumerate().zip(run.shown) {
            let own = of.next_if(|own| own.items.0 == at as u32);
            let place = Place {
                of: element,
                at: Some(Path::Kid(filled.kids.len() as u32)),
                items: None,
                inner: None,
            };
            if let Item::Aside(new) = item {
                filled.kids.push(new);
                filled.shown.push(shown);
            }
            if let Some(own) = own {
                self.boxes.place(own.of, place);
            }
        }
    }
}

impl Filled {
    fn new(styled: &Styled, gaps: &mut BTreeSet<&'static str>) -> Filled {
        let inside = styled.own.inside.as_ref().unwrap_or(&styled.own);
        let gap = match inside.inner {
            Inner::Flow | Inner::FlowRoot | Inner::Flex | Inner::Grid => None,
            Inner::Table | Inner::Part(_) => None,
            Inner::Other => Some("MathML layout"),
        };
        gaps.extend(gap);
        Filled {
            styled: styled.clone(),
            kids: Vec::new(),
            shown: Vec::new(),
            run: Run::default(),
            marker: None,
            is_of_items: matches!(inside.inner, Inner::Flex | Inner::Grid),
            is_old: inside.flex.as_ref().is_some_and(|flex| flex.is_old),
            inside: inside.clone(),
            legend: None,
        }
    }
}

/// What an element shows that has no picture of a file: its size by its attributes (HTML §4.12.5 The canvas element, SVG 2 §8.6 The viewBox
/// attribute), and what is not built of it.
pub fn natural(store: &Store, mem: &Mem, element: Ref<Node>) -> Natural {
    let of = |name: &str| drawing::attribute(store, mem, element, name);
    let number = |name: &str| {
        let given = of(name)?;
        let given = given.trim_ascii().trim_end_matches("px");
        let given = given.parse::<f32>().ok()?;
        (given >= 0.0).then(|| LayoutUnit::of(given))
    };
    let unbuilt = |what| Natural {
        shows: Pictured::Unbuilt(what),
        ..Natural::default()
    };
    match store
        .text(mem.get(element).name().local())
        .to_string()
        .as_str()
    {
        "canvas" => {
            // HTML §2.3.4.2 Non-negative integers.
            let side = |name: &str, default: i32| {
                let given = of(name).unwrap_or_default();
                let given = given.trim_ascii_start();
                let given = given.strip_prefix('+').unwrap_or(given);
                let end = given.find(|c: char| !c.is_ascii_digit());
                let given = given[..end.unwrap_or(given.len())].parse();
                Some(LayoutUnit::whole(given.unwrap_or(default)))
            };
            Natural::of([side("width", 300), side("height", 150)])
        }
        "svg" => {
            let ratio = match drawing::view_box(store, mem, element) {
                Some([_, _, width, height]) if width > 0.0 && height > 0.0 => {
                    Some(Float::of(width / height))
                }
                _ => None,
            };
            Natural {
                size: [number("width"), number("height")],
                ratio,
                ..Natural::default()
            }
        }
        "iframe" => Natural {
            shows: Pictured::Document,
            ..Natural::default()
        },
        // Without its controls a video that has no picture is as clear as its background.
        "video" if of("controls").is_none() => Natural::default(),
        "video" => unbuilt("the controls of a `video`"),
        "audio" => unbuilt("the controls of an `audio`"),
        "embed" => unbuilt("what an `embed` shows"),
        "object" => unbuilt("what an `object` shows"),
        _ => unbuilt("what a replaced element of no known name shows"),
    }
}

/// HTML §15.5.3 The button element: what is in one stands in the middle of it, unless it lays that out itself.
fn field_of(source: &dyn Source, r: Ref<Node>, styled: &Styled) -> Option<Field> {
    let name = source.mem().get(r).name();
    if name == QName::html(source.store().name("select")) {
        let rows = rows(source.store(), source.mem(), r)?;
        return Some(Field {
            rows: Rows::Items(rows),
            ..Field::default()
        });
    }
    let is_button = name == QName::html(source.store().name("button"));
    (is_button && styled.own.flex.is_none()).then(|| Field {
        is_middle: true,
        ..Field::default()
    })
}

fn is_replaced(name: QName, tag: &str) -> bool {
    name.is_html() && REPLACED.contains(&tag) || name.space() == Space::Svg && tag == "svg"
}

/// The elements around one, the nearest first.
pub fn around(store: &Store, mem: &Mem, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
    let parent = |r| shadow::around(store, mem, r);
    std::iter::successors(parent(r), move |r| parent(*r))
}

/// The first child of an element in the flat tree, and those behind it as in `Open::listed`.
fn flat(store: &Store, mem: &Mem, r: Ref<Node>) -> (Option<Ref<Node>>, Option<Vec<Ref<Node>>>) {
    let own = mem.get(r).first().some();
    if !node::has_shadows(mem, mem.get(r).owner()) {
        return (own, None);
    }
    if let Some(root) = node::shadow(mem, r).some() {
        return (mem.get(root).first().some(), None);
    }
    if !shadow::is_slot(mem.get(r)) {
        return (own, None);
    }
    let mut listed = shadow::assigned(store, mem, r);
    listed.reverse();
    match listed.pop() {
        Some(first) => (Some(first), Some(listed)),
        None => (own, None),
    }
}

/// The root element of a document.
pub fn root(mem: &Mem, document: Ref<Node>) -> Option<Ref<Node>> {
    node::children(mem, document).find(|r| mem.get(*r).is_a(Kind::Element))
}

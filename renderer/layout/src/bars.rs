//! css-overflow-3 §3 Scrolling and Clipping Overflow, the scroll bars of a box: as wide as css-scrollbars-1 has them, or as `::-webkit-scrollbar` and the
//! pseudo-elements for its parts say, as Blink's CustomScrollbar and LayoutCustomScrollbarPart lay them out in whole pixels.
//!
//! Residual. Not covered: `:disabled` of a bar that nothing can be scrolled by, `:corner-present`, `:window-inactive`, `:not()` behind one of these
//! pseudo-elements, and `::-webkit-resizer`. The next diff builds: a look at whether there is something to scroll behind layout, by which the
//! styles are asked for once more. Absence shows as: a bar whose track the page hides by `:disabled` that is there.

use crate::fragment::Point;
use crate::style::{BAR, Length, Size, bar_width, length, size, word};
use crate::tree::Source;
use crate::unit::LayoutUnit;
use renderer_css::pseudo::{Element as Pseudo, state};
use renderer_css::style::Style;
use renderer_dom::node::Node;
use renderer_heap::Ref;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// What a bar is made of, in the order in which it is painted. Chrome has two buttons at each end where the page asks for them by `display: block`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Bar,
    BackAtStart,
    BackAtEnd,
    ForwardAtStart,
    ForwardAtEnd,
    Track,
    /// The track ahead of the middle of the thumb, and behind it.
    Before,
    Behind,
    Thumb,
}

const PARTS: [Part; 9] = [
    Part::Bar,
    Part::BackAtStart,
    Part::BackAtEnd,
    Part::ForwardAtStart,
    Part::ForwardAtEnd,
    Part::Track,
    Part::Before,
    Part::Behind,
    Part::Thumb,
];

impl Part {
    /// By which who knows what is under the pointer names the part of a bar, and which bar of which that is: see `Pointed`.
    pub fn number(self, axis: usize, is_window: bool) -> u32 {
        FIRST | u32::from(is_window) << 5 | (axis as u32) << 4 | self as u32
    }

    /// The same of such a number, and none of that of another part of an element.
    pub fn numbered(number: u32) -> Option<(Part, usize, bool)> {
        let own = number.checked_sub(FIRST)?;
        let part = PARTS[(own & 15) as usize];
        Some((part, (own >> 4 & 1) as usize, own >> 5 == 1))
    }

    /// Whether a part is hovered, or pressed, as this other one is.
    pub fn is_with(self, other: Part) -> bool {
        match self {
            Part::Bar => true,
            Part::Track => matches!(other, Part::Before | Part::Behind | Part::Thumb),
            _ => self == other,
        }
    }

    /// Its pseudo-element, and in which of `pseudo::state` it always is: SelectorChecker::CheckScrollbarPseudoClass.
    fn named(self) -> (Pseudo, u16) {
        use state::{DECREMENT, END, INCREMENT, SINGLE_BUTTON, START};
        match self {
            Part::Bar => (Pseudo::WebkitScrollbar, 0),
            Part::BackAtStart => (
                Pseudo::WebkitScrollbarButton,
                DECREMENT | START | SINGLE_BUTTON,
            ),
            Part::ForwardAtStart => (Pseudo::WebkitScrollbarButton, INCREMENT | START),
            Part::BackAtEnd => (Pseudo::WebkitScrollbarButton, DECREMENT | END),
            Part::ForwardAtEnd => (
                Pseudo::WebkitScrollbarButton,
                INCREMENT | END | SINGLE_BUTTON,
            ),
            Part::Track => (Pseudo::WebkitScrollbarTrack, 0),
            Part::Before => (
                Pseudo::WebkitScrollbarTrackPiece,
                DECREMENT | START | SINGLE_BUTTON,
            ),
            Part::Behind => (
                Pseudo::WebkitScrollbarTrackPiece,
                INCREMENT | END | SINGLE_BUTTON,
            ),
            Part::Thumb => (Pseudo::WebkitScrollbarThumb, 0),
        }
    }
}

/// The first number of a part of a bar.
const FIRST: u32 = 1 << 31;

/// The bars that a box has where it has any.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Bars {
    /// How wide the one at its side is, and how high the one below.
    pub wide: Point,
    pub own: Option<Own>,
    /// css-overflow-4 §3.3 Reserving space for the scrollbar: `scrollbar-gutter: stable`, which has the room of the one at its side whether that is there
    /// or not.
    ///
    /// Residual. Not covered: `both-edges`. The next diff builds: the same room at the other side, before the content. Absence shows as: text in the
    /// middle of a page that stands half a bar beside where Chrome has it.
    pub is_stable: bool,
}

/// The styles that the page has for the parts of the bars of a box, each as `Rules` found it.
#[derive(Clone, Debug)]
pub struct Own(Arc<Styles>);

#[derive(Debug)]
struct Styles {
    /// Of the bar that goes across and of the one that goes down. None for a part that is not there.
    parts: [[Option<Arc<Style>>; PARTS.len()]; 2],
    corner: Option<Arc<Style>>,
}

impl Styles {
    /// The styles are kept, so their places are theirs alone.
    fn places(&self) -> impl Iterator<Item = usize> + '_ {
        let all = self.parts.iter().flatten().chain([&self.corner]);
        all.map(|of| of.as_ref().map_or(0, |of| Arc::as_ptr(of) as usize))
    }
}

impl PartialEq for Own {
    fn eq(&self, other: &Own) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.places().eq(other.0.places())
    }
}

impl Eq for Own {}

impl Hash for Own {
    fn hash<H: Hasher>(&self, to: &mut H) {
        self.0.places().for_each(|place| place.hash(to));
    }
}

/// What a bar says of its box along an axis, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Goes {
    /// How much of it is seen, how much there is, and how far it is scrolled.
    pub seen: f32,
    pub whole: f32,
    pub at: f32,
}

/// Where the parts of a bar are along it, each from one pixel to before another.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stands {
    parts: [[i32; 2]; PARTS.len()],
    /// The part of the track in which the thumb goes.
    pub room: [i32; 2],
}

impl Stands {
    pub fn of(&self, part: Part) -> [i32; 2] {
        self.parts[part as usize]
    }
}

impl Bars {
    /// css-scrollbars-1 §3 Scrollbar Thickness, as Chrome 159 has it on Linux and Windows.
    pub fn of(style: &Style) -> Bars {
        let wide = match word(style, "scrollbar-width") {
            "none" => 0.0,
            "thin" => 10.0,
            _ => BAR,
        };
        Bars {
            wide: [bar_width(wide, style.scale); 2],
            own: None,
            is_stable: word(style, "scrollbar-gutter") == "stable",
        }
    }

    /// Those that nothing says anything of.
    pub fn plain(scale: f64) -> Bars {
        Bars {
            wide: [bar_width(BAR, scale); 2],
            own: None,
            is_stable: false,
        }
    }

    /// Those of the page's own that an element of this style has. As in Chrome 159 it has none where a property of css-scrollbars-1 says something.
    pub(crate) fn of_page(
        source: &mut dyn Source,
        element: Ref<Node>,
        style: &Style,
    ) -> Option<Bars> {
        if is_standard(style) || !source.has_bars(element) {
            return None;
        }
        let ways = [state::HORIZONTAL, state::VERTICAL];
        let parts = [0, 1].map(|axis: usize| {
            PARTS.map(|part| {
                let (name, states) = part.named();
                let states = states | ways[axis] | state::ENABLED;
                let now = states | source.bar_states(element, axis, part);
                let own = source.bar(element, name, now)?;
                let is_there = match (word(&own, "display"), part) {
                    ("none", _) => false,
                    ("block", _) => true,
                    (_, Part::BackAtEnd | Part::ForwardAtStart) => false,
                    _ => true,
                };
                is_there.then_some(own)
            })
        });
        let corner = source.bar(element, Pseudo::WebkitScrollbarCorner, 0);
        let own = Own(Arc::new(Styles {
            parts,
            corner: corner.filter(|own| word(own, "display") != "none"),
        }));
        // As in Blink a share is one of nothing here, and the pointer on a bar makes none wider.
        let wide = [1, 0].map(|axis: usize| {
            let states = ways[axis] | state::ENABLED;
            let bar = source.bar(element, Pseudo::WebkitScrollbar, states);
            let bar = bar.filter(|own| word(own, "display") != "none");
            let wide = bar
                .as_deref()
                .map_or(0, |of| sized(of, 1 - axis, 0, bar_width(BAR, of.scale)));
            LayoutUnit::whole(wide)
        });
        Some(Bars {
            wide,
            own: Some(own),
            is_stable: word(style, "scrollbar-gutter") == "stable",
        })
    }
}

/// Whether css-scrollbars-1 says how the bars are.
pub fn is_standard(style: &Style) -> bool {
    ["scrollbar-width", "scrollbar-color"]
        .iter()
        .any(|name| word(style, name) != "auto")
}

/// LayoutCustomScrollbarPart::ComputeWidth and ComputeHeight, by which of the two and how large what is around it is.
fn sized(style: &Style, axis: usize, whole: i32, auto: LayoutUnit) -> i32 {
    let of = |name: &str| {
        let length = match size(style.named(name)) {
            Size::Of(length) => length.get(LayoutUnit::whole(whole)),
            _ => auto,
        };
        length.pixels() as i32
    };
    let is = |name: &str, word_of: &str| word(style, name) == word_of;
    let [own, least, most] = [
        ["width", "min-width", "max-width"],
        ["height", "min-height", "max-height"],
    ][axis];
    let own = of(own);
    let least = if is(least, "auto") { 0 } else { of(least) };
    let most = if is(most, "none") { own } else { of(most) };
    own.min(most).max(least)
}

/// ThemeFluent's least length of a thumb.
const LEAST: f64 = 17.0;

impl Own {
    pub fn style(&self, axis: usize, part: Part) -> Option<&Arc<Style>> {
        self.0.parts[axis][part as usize].as_ref()
    }

    /// That of the corner between two bars. It is white without one.
    pub fn corner(&self) -> Option<&Arc<Style>> {
        self.0.corner.as_ref()
    }

    /// The parts that the bar along an axis has.
    pub fn parts(&self, axis: usize) -> impl Iterator<Item = (Part, &Arc<Style>)> {
        let all = PARTS.into_iter().zip(&self.0.parts[axis]);
        all.filter_map(|(part, style)| Some((part, style.as_ref()?)))
    }

    /// How long a part that says so itself is along its bar.
    fn long(&self, axis: usize, part: Part, length: i32) -> i32 {
        let auto = if part == Part::Thumb { LEAST } else { BAR };
        let style = self.style(axis, part);
        style.map_or(0, |of| sized(of, axis, length, bar_width(auto, of.scale)))
    }

    /// The margins of a part along its bar.
    fn margins(&self, axis: usize, part: Part) -> [i32; 2] {
        let sides = [
            ["margin-left", "margin-right"],
            ["margin-top", "margin-bottom"],
        ][axis];
        let style = self.style(axis, part);
        sides.map(|side| {
            let margin = style.and_then(|of| length(of.named(side)));
            let margin = margin.as_ref().unwrap_or(&Length::ZERO);
            margin.get(LayoutUnit::ZERO).round().pixels() as i32
        })
    }

    /// CustomScrollbar::PositionScrollbarParts and ScrollbarTheme::SplitTrack, for a bar that is so long.
    pub fn stands(&self, axis: usize, long: i32, goes: Goes) -> Stands {
        let button = |part| self.long(axis, part, long);
        let [first, second] = [Part::BackAtStart, Part::ForwardAtStart].map(button);
        let [third, last] = [Part::BackAtEnd, Part::ForwardAtEnd].map(button);
        let has_buttons = first + second + third + last <= long;
        let inside = |[from, to]: [i32; 2], part| {
            let [start, end] = self.margins(axis, part);
            [from + start, to - end]
        };
        let track = match has_buttons {
            true => inside([first + second, long - third - last], Part::Track),
            false => [0, long],
        };
        let room = [
            inside(track, Part::Before)[0],
            inside(track, Part::Behind)[1],
        ];
        let length = (room[1] - room[0]).max(0);
        let is_moved = goes.whole > goes.seen;
        let thumb = match is_moved {
            true => {
                let share = (goes.seen / goes.whole * length as f32).round() as i32;
                share.max(button(Part::Thumb)).min(length)
            }
            false => 0,
        };
        let by = match is_moved {
            true => goes.at.max(0.0) * (length - thumb) as f32 / (goes.whole - goes.seen),
            false => 0.0,
        };
        let by = if by > 0.0 && by < 1.0 { 1 } else { by as i32 };
        let middle = room[0] + by + thumb / 2;
        let or_none = |of: [i32; 2]| if has_buttons { of } else { [0; 2] };
        Stands {
            room,
            parts: PARTS.map(|part| match part {
                Part::Bar => [0, long],
                Part::BackAtStart => or_none([0, first]),
                Part::ForwardAtStart => or_none([first, first + second]),
                Part::BackAtEnd => or_none([long - last - third, long - last]),
                Part::ForwardAtEnd => or_none([long - last, long]),
                Part::Track => track,
                Part::Before => [room[0], middle],
                Part::Behind => [middle, room[1]],
                Part::Thumb => [room[0] + by, room[0] + by + thumb],
            }),
        }
    }
}

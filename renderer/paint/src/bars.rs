//! css-overflow-3 §2 and css-scrollbars-1: the scroll bars of a box, over its padding box, and what the page has for them by
//! `::-webkit-scrollbar` and the others, each part a box of its style as Blink's CustomScrollbarTheme paints it.
//!
//! Residual. Not covered: the two pieces of a track as only the box is scrolled, which stay where the last painting has them. The next diff builds:
//! a clip for each that goes with the thumb. Absence shows as: a track in two colours whose edge comes behind the thumb.

use crate::outline;
use crate::paint::{Drawing, In, Page, numbered, pixels};
use crate::scrolls;
use crate::style::{Color, color_of};
use crate::svg::Canvas;
use raster::list::{Item, List, Paint, Shape};
use raster::mode::Mode;
use raster::path::Rect;
use raster::scroll_bar::{self, Colors, Range};
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_css::value_text::behind;
use renderer_dom::node::Node;
use renderer_heap::Ref;
use renderer_layout::bars::{Goes, Own, Part, Stands};
use renderer_layout::fragment::{Fragment, Point};
use renderer_layout::place::{Area, scrolls_to};
use renderer_layout::stacking::is_visible;
use renderer_layout::style::BoxStyle;
use renderer_layout::unit::LayoutUnit;

/// css-scrollbars-1 §2 Scrollbar Colors: the first is that of the thumb.
pub fn colors(style: &Style) -> Colors {
    let own = style.named("scrollbar-color");
    let (items, values) = (own.items(), own.values());
    let current = crate::style::color(style, "color");
    let thumb = color_of(items, values, current);
    let track = color_of(&items[behind(items, 0)..], values, current);
    match (thumb.zip(track), style.is_dark) {
        (Some((thumb, track)), _) => Colors { thumb, track },
        (None, true) => Colors::DARK,
        (None, false) => Colors::LIGHT,
    }
}

/// `at`: the corner of the border box, and `scrolled`: how far what is in it was. None for one that nothing in it can be scrolled of.
pub fn seen(
    own: &BoxStyle,
    fragment: &Fragment,
    at: Point,
    scrolled: Point,
    colors: Colors,
) -> Seen {
    let ([start, room], goes) = (fragment.port(own), fragment.area(own));
    let [first, _] = scrolls_to(goes, start, room);
    let axes = |of: &dyn Fn(usize) -> LayoutUnit| [of(0), of(1)];
    Seen {
        port: [axes(&|axis| at[axis] + start[axis]), room],
        whole: axes(&|axis| goes.to[axis] - goes.from[axis]),
        at: axes(&|axis| scrolled[axis] - first[axis]),
        bars: fragment.shown_bars(),
        is_left: fragment.is_bar_left,
        colors,
        own: own.bars.own.clone(),
    }
}

/// What a box or a window shows of what is in it.
#[derive(Clone, Debug)]
pub struct Seen {
    /// Where, without the bars.
    pub port: Area,
    /// How large all of it is, and how far from its beginning the part is that is seen.
    pub whole: Point,
    pub at: Point,
    /// The width of the bar at the side and the height of that below, and whether the first is at the left.
    pub bars: Point,
    pub is_left: bool,
    pub colors: Colors,
    /// What the page has for them, instead of these colours.
    pub own: Option<Own>,
}

/// The bars of a window that the page has something for.
#[derive(Clone, Debug)]
pub struct OwnBars {
    /// That across and the one down, the corner between them, and all of them but the thumbs.
    pub bars: [Option<Rect>; 2],
    pub corner: Option<Rect>,
    pub below: List,
    /// That of the bar across and that of the one down: where it is at the beginning, and how far it goes until the end.
    pub thumbs: [Option<Thumb>; 2],
}

#[derive(Clone, Debug)]
pub struct Thumb {
    pub area: Rect,
    pub goes: f32,
    pub list: List,
}

impl Thumb {
    /// How far along its bar it is with the page so far of the most that it is scrolled: ScrollbarTheme::ThumbPosition.
    pub fn moved(&self, scrolled: f32, most: f32) -> f32 {
        let by = if most > 0.0 {
            scrolled * self.goes / most
        } else {
            0.0
        };
        if by > 0.0 && by < 1.0 {
            1.0
        } else {
            by.trunc()
        }
    }
}

impl Seen {
    fn range(&self, axis: usize) -> Range {
        let [_, room] = self.port;
        Range {
            seen: room[axis].float(),
            whole: self.whole[axis].float(),
            at: self.at[axis].float(),
        }
    }

    /// The bar that goes along an axis, if there is one.
    fn bar(&self, axis: usize) -> Option<Rect> {
        let [corner, room] = self.port;
        // Where the bar and the corner stand that are at the side.
        let beside = match self.is_left {
            true => corner[0] - self.bars[0],
            false => corner[0] + room[0],
        };
        let below = corner[1] + room[1];
        let bar = self.bars[1 - axis];
        (!bar.is_zero()).then(|| match axis {
            1 => pixels([beside, corner[1]], [bar, room[1]]),
            _ => pixels([corner[0], below], [room[0], bar]),
        })
    }

    /// The bar along an axis where the page has something for it, and where its parts are.
    fn stands(&self, axis: usize) -> Option<(Rect, Stands)> {
        let (own, bar) = (self.own.as_ref()?, self.bar(axis)?);
        let long = [bar.right - bar.left, bar.bottom - bar.top][axis];
        let Range { seen, whole, at } = self.range(axis);
        let goes = Goes { seen, whole, at };
        Some((bar, own.stands(axis, long as i32, goes)))
    }

    /// Where a part of such a bar is.
    fn part(&self, axis: usize, part: Part) -> Option<Rect> {
        let (bar, stands) = self.stands(axis)?;
        let [from, to] = stands.of(part).map(|side| side as f32);
        let part = match axis {
            1 => Rect::new(bar.left, bar.top + from, bar.right, bar.top + to),
            _ => Rect::new(bar.left + from, bar.top, bar.left + to, bar.bottom),
        };
        (from < to).then_some(part)
    }

    /// The corner between the two bars.
    fn corner(&self) -> Option<Rect> {
        let (down, across) = (self.bar(1)?, self.bar(0)?);
        Some(Rect::new(down.left, across.top, down.right, across.bottom))
    }

    /// The same, scrolled to the beginning or so far from there.
    fn moved(&self, at: Point) -> Seen {
        Seen { at, ..self.clone() }
    }

    /// How far along its bar a thumb is from where it is at the beginning.
    pub(crate) fn thumb(&self, axis: usize) -> f32 {
        if self.own.is_some() {
            let from = |of: &Seen| of.stands(axis).map_or(0, |(_, of)| of.of(Part::Thumb)[0]);
            return (from(self) - from(&self.moved(Point::default()))) as f32;
        }
        let size = self.bar(axis).map_or([0.0; 2], |bar| {
            let [wide, high] = [bar.right - bar.left, bar.bottom - bar.top];
            if axis == 1 {
                [high, wide]
            } else {
                [wide, high]
            }
        });
        let start = Range {
            at: 0.0,
            ..self.range(axis)
        };
        let at = |range| scroll_bar::thumb(size, range).map_or(0.0, |[from, _]| from);
        at(self.range(axis)) - at(start)
    }

    /// The thumb along an axis where it is at the beginning, if there is one.
    pub(crate) fn thumb_shape(&self, axis: usize) -> Option<Shape> {
        let range = Range {
            at: 0.0,
            ..self.range(axis)
        };
        scroll_bar::thumb_shape(self.bar(axis)?, axis == 1, range)
    }

    /// What is below the thumbs.
    pub(crate) fn below(&self) -> Vec<(Shape, Color)> {
        let mut all = Vec::new();
        for axis in [1, 0] {
            let bar = self.bar(axis);
            all.extend(bar.map(|bar| scroll_bar::below(bar, axis == 1, self.colors)));
        }
        let mut all: Vec<_> = all.into_iter().flatten().collect();
        let corner = self.corner();
        all.extend(corner.map(|corner| (Shape::Rect(corner), self.colors.track)));
        all
    }

    pub fn shapes(&self) -> Vec<(Shape, Color)> {
        let mut all = self.below();
        for axis in [1, 0] {
            let thumb = self
                .bar(axis)
                .and_then(|bar| scroll_bar::thumb_shape(bar, axis == 1, self.range(axis)));
            all.extend(thumb.map(|thumb| (thumb, self.colors.thumb)));
        }
        all
    }
}

impl Drawing {
    /// The bars of a box, whose thumbs are in transforms of their own.
    pub(crate) fn paint_bars(&mut self, page: Page<'_>, of: Ref<Node>, seen: &Seen, place_in: In) {
        let Some(own) = &seen.own else {
            for (shape, color) in seen.below() {
                self.put(place_in, shape, color);
            }
            for axis in [1, 0] {
                if let Some(shape) = seen.thumb_shape(axis) {
                    let place = self.of_thumb(of, seen, axis, place_in);
                    self.put(place, shape, seen.colors.thumb);
                }
            }
            return;
        };
        self.paint_below(page, own, seen, place_in);
        let first = seen.moved(Point::default());
        for axis in [1, 0] {
            let thumb = own.style(axis, Part::Thumb);
            if let Some((style, area)) = thumb.zip(first.part(axis, Part::Thumb)) {
                let place = self.of_thumb(of, seen, axis, place_in);
                self.paint_part(page, style, area, place);
            }
        }
    }

    /// The space of a thumb, which goes with what is scrolled.
    fn of_thumb(&mut self, of: Ref<Node>, seen: &Seen, axis: usize, (space, clip): In) -> In {
        let by = scrolls::along(seen, axis).map(f64::from);
        let space = self.moved(space, Flat::shift(by));
        let scrolls = &mut self.painted.scrolls;
        scrolls.has_thumb(of, space.transform, axis, seen.clone());
        (space, clip)
    }

    /// All that is below the thumbs.
    fn paint_below(&mut self, page: Page<'_>, own: &Own, seen: &Seen, place_in: In) {
        for axis in [0, 1] {
            for (part, style) in own.parts(axis).filter(|(part, _)| *part != Part::Thumb) {
                if let Some(area) = seen.part(axis, part) {
                    self.paint_part(page, style, area, place_in);
                }
            }
        }
        match (seen.corner(), own.corner()) {
            (Some(corner), Some(style)) => self.paint_part(page, style, corner, place_in),
            (Some(corner), None) => self.put(place_in, Shape::Rect(corner), [255; 4]),
            (None, _) => {}
        }
    }

    /// As in Chrome 159 a part has no opacity, transform, filter or padding of its own.
    fn paint_part(&mut self, page: Page<'_>, style: &Style, area: Rect, place_in: In) {
        if !is_visible(style) {
            return;
        }
        let side = |of: f32| LayoutUnit::of(of);
        let place = [
            [side(area.left), side(area.top)],
            [side(area.right - area.left), side(area.bottom - area.top)],
        ];
        let sizes = (place, [0.0; 4], None);
        self.paint_box(
            (style, page),
            sizes,
            place_in,
            Default::default(),
            Default::default(),
        );
        if let Some(drawn) = outline::around(style, area) {
            self.put_drawn(place_in, drawn);
        }
    }

    /// The items of a picture that has no box of the page in it.
    fn alone(mut self) -> List {
        self.fold();
        let mut list = std::mem::take(&mut self.painted.list);
        // A bar has nothing that stands in space.
        let transforms = self.transforms.into_iter().map(|of| of.of).collect();
        let _ = numbered(&mut list, transforms, self.clips);
        list
    }
}

impl OwnBars {
    /// None where the page has nothing for them. The places are those of the window.
    pub fn of(page: Page<'_>, seen: &Seen) -> Option<OwnBars> {
        let own = seen.own.as_ref()?;
        let place = (Default::default(), None);
        let mut below = Drawing::default();
        below.paint_below(page, own, seen, place);
        let first = seen.moved(Point::default());
        let last = seen.moved([0, 1].map(|axis: usize| {
            let [_, room] = seen.port;
            (seen.whole[axis] - room[axis]).or_zero()
        }));
        let thumbs = [0, 1].map(|axis| {
            let (style, area) = own
                .style(axis, Part::Thumb)
                .zip(first.part(axis, Part::Thumb))?;
            let mut thumb = Drawing::default();
            thumb.paint_part(page, style, area, place);
            Some(Thumb {
                area,
                goes: last.thumb(axis),
                list: thumb.alone(),
            })
        });
        Some(OwnBars {
            bars: [0, 1].map(|axis| seen.bar(axis)),
            corner: seen.corner(),
            below: below.alone(),
            thumbs,
        })
    }
}

/// What the bars of a window in another are: these, or what the page has for them.
pub(crate) fn of_window(seen: &Seen, own: Option<OwnBars>) -> Vec<(List, [f32; 2])> {
    let Some(OwnBars { below, thumbs, .. }) = own else {
        let mut list = List::default();
        for (shape, color) in seen.shapes() {
            let (paint, mode) = (Paint::Color(color), Mode::SrcOver);
            list.put(Default::default(), Item { shape, paint, mode });
        }
        return vec![(list, [0.0; 2])];
    };
    let thumbs = (0..).zip(thumbs).filter_map(|(axis, of)| Some((axis, of?)));
    let thumbs = thumbs.map(|(axis, of)| (of.list, scrolls::along(seen, axis)));
    std::iter::once((below, [0.0; 2])).chain(thumbs).collect()
}

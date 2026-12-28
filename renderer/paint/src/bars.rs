//! css-overflow-3 §2 and css-scrollbars-1: the scroll bars of a box, over its padding box.

use crate::paint::pixels;
use crate::style::{Color, color_of};
use raster::list::Shape;
use raster::path::Rect;
use raster::scroll_bar::{self, Colors, Range};
use renderer_css::style::Style;
use renderer_css::value_text::behind;
use renderer_layout::fragment::{Fragment, Point};
use renderer_layout::place::{Area, scrolls_to};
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
        bars: fragment.bars,
        is_left: fragment.is_bar_left,
        colors,
    }
}

/// What a box or a window shows of what is in it.
#[derive(Clone, Copy, Debug)]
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

    /// How far along its bar a thumb is from where it is at the beginning.
    pub(crate) fn thumb(&self, axis: usize) -> f32 {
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
        if let (Some(down), Some(across)) = (self.bar(1), self.bar(0)) {
            let corner = Rect::new(down.left, across.top, down.right, across.bottom);
            all.push((Shape::Rect(corner), self.colors.track));
        }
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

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

/// `at`: the corner of the border box, and `scrolled`: how far what is in it was.
pub fn shapes(
    own: &BoxStyle,
    fragment: &Fragment,
    at: Point,
    scrolled: Point,
    colors: Colors,
) -> Vec<(Shape, Color)> {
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
    .shapes()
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
    pub fn shapes(&self) -> Vec<(Shape, Color)> {
        let Seen {
            port: [corner, room],
            bars,
            ..
        } = *self;
        let range = |axis: usize| Range {
            seen: room[axis].float(),
            whole: self.whole[axis].float(),
            at: self.at[axis].float(),
        };
        // Where the bar and the corner stand that are at the side.
        let beside = match self.is_left {
            true => corner[0] - bars[0],
            false => corner[0] + room[0],
        };
        let below = corner[1] + room[1];
        let mut all = Vec::new();
        if !bars[0].is_zero() {
            let area = pixels([beside, corner[1]], [bars[0], room[1]]);
            all.extend(scroll_bar::shapes(area, true, range(1), self.colors));
        }
        if !bars[1].is_zero() {
            let area = pixels([corner[0], below], [room[0], bars[1]]);
            all.extend(scroll_bar::shapes(area, false, range(0), self.colors));
        }
        if bars.iter().all(|bar| *bar > LayoutUnit::ZERO) {
            let area: Rect = pixels([beside, below], bars);
            all.push((Shape::Rect(area), self.colors.track));
        }
        all
    }
}

//! css-overflow-3 §2 and css-scrollbars-1: the scroll bars of a box, over its padding box.

use crate::paint::pixels;
use crate::style::Color;
use raster::list::Shape;
use raster::path::Rect;
use raster::scroll_bar::{self, Range};
use renderer_layout::fragment::{Fragment, Point};
use renderer_layout::style::{BOTTOM, BoxStyle, LEFT, RIGHT, TOP};
use renderer_layout::unit::LayoutUnit;

/// `at`: the corner of the border box, and `scrolled`: how far what is in it was.
pub fn shapes(
    own: &BoxStyle,
    fragment: &Fragment,
    at: Point,
    scrolled: Point,
) -> Vec<(Shape, Color)> {
    let bars = fragment.bars;
    if bars.iter().all(|bar| bar.is_zero()) {
        return Vec::new();
    }
    let start = [own.border[LEFT], own.border[TOP]];
    let end = [own.border[RIGHT], own.border[BOTTOM]];
    let room = [0, 1].map(|axis| {
        let within = fragment.size[axis] - start[axis] - end[axis];
        (within - bars[axis]).or_zero()
    });
    let corner = [0, 1].map(|axis| at[axis] + start[axis]);
    let range = |axis: usize| Range {
        seen: room[axis].float(),
        whole: room[axis].max(fragment.inside[axis] - start[axis]).float(),
        at: scrolled[axis].float(),
    };
    let mut all = Vec::new();
    let mut put = |axis: usize| {
        // The bar at the right side goes along the other axis than its width.
        let along = 1 - axis;
        let (mut place, mut size) = (corner, room);
        place[axis] = corner[axis] + room[axis];
        size[axis] = bars[axis];
        size[along] = room[along];
        let area = pixels(place, size);
        if !bars[axis].is_zero() {
            all.extend(scroll_bar::shapes(area, along == 1, range(along)));
        }
    };
    put(0);
    put(1);
    if bars.iter().all(|bar| *bar > LayoutUnit::ZERO) {
        let place = [0, 1].map(|axis| corner[axis] + room[axis]);
        let area: Rect = pixels(place, bars);
        all.push((Shape::Rect(area), scroll_bar::TRACK));
    }
    all
}

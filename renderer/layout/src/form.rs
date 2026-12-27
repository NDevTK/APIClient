//! css-sizing-4 §4 Aspect Ratios, of a box whose content is not that of a picture.

use crate::flow::{Space, said_height};
use crate::style::{BOTTOM, BoxStyle, LEFT, Overflow, RIGHT, Sides, Size, TOP};
use crate::unit::LayoutUnit;

/// What the edges take of the box that the ratio is of, across and down: §4.1, "size calculations involving the aspect ratio work with
/// the content box dimensions" where it has `auto`.
fn around(style: &BoxStyle, edges: &Sides<LayoutUnit>, is_auto: bool) -> [LayoutUnit; 2] {
    match style.by_border && !is_auto {
        true => [LayoutUnit::ZERO; 2],
        false => [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]],
    }
}

/// §4.2: how large the border box is along an axis by its size along the other, if it has a ratio.
pub(crate) fn by_ratio(
    style: &BoxStyle,
    edges: &Sides<LayoutUnit>,
    axis: usize,
    other: LayoutUnit,
) -> Option<LayoutUnit> {
    let (ratio, is_auto) = style.ratio?;
    let around = around(style, edges, is_auto);
    let other = (other - around[1 - axis]).or_zero().float();
    let own = match axis {
        0 => other * ratio.get(),
        _ => other / ratio.get(),
    };
    let edges = [edges[LEFT] + edges[RIGHT], edges[TOP] + edges[BOTTOM]];
    Some((LayoutUnit::of(own) + around[axis]).max(edges[axis]))
}

/// §4.3 Automatic Content-based Minimum Sizes: whether a size that comes of the ratio is no smaller than the content.
pub(crate) fn holds_content(style: &BoxStyle, axis: usize) -> bool {
    let is_open = matches!(style.overflow[axis], Overflow::Visible | Overflow::Clip);
    style.least[axis] == Size::Auto && is_open
}

/// §4.4 Min/Max Size Transfers: the least width and the greatest one that come of those of the height.
pub(crate) fn widths(
    style: &BoxStyle,
    edges: &Sides<LayoutUnit>,
    space: Space,
) -> [Option<LayoutUnit>; 2] {
    [&style.least[1], &style.most[1]].map(|size| {
        let height = said_height(style, size, space, edges)?;
        by_ratio(style, edges, 0, height)
    })
}

/// The width within the least and the greatest of the style, and within those that come of the height as far as the first allow it.
pub(crate) fn within(
    width: LayoutUnit,
    [least, most]: [Option<LayoutUnit>; 2],
    by_height: [Option<LayoutUnit>; 2],
) -> LayoutUnit {
    let last = LayoutUnit::MAX;
    let further = by_height[0].map(|own| own.min(most.unwrap_or(last)));
    let least = least.unwrap_or_default().max(further.unwrap_or_default());
    let nearer = by_height[1].map(|own| own.max(least));
    let most = most.unwrap_or(last).min(nearer.unwrap_or(last));
    width.min(most).max(least)
}

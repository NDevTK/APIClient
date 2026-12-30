//! css-images-3 §5 Sizing: where the picture of a replaced element goes, as ImagePainter::PaintReplaced has it.
//!
//! Residual. Not covered: `object-view-box`, `image-orientation: none`, an image that did not come, with its frame and its text, and an
//! SVG or a video. The next diffs build: the words and the broken picture as boxes of the element's own shadow tree, and the last two as
//! the images they show. Absence shows as: `what a <…> shows` among the gaps, and an empty place where
//! Chrome has a frame.

use crate::paint::pixels;
use crate::style::has;
use raster::image::{Source, Stretched};
use raster::path::Rect;
use renderer_css::style::Style;
use renderer_layout::fragment::Point;
use renderer_layout::pictures::fitted;
use renderer_layout::tree::Natural;
use renderer_layout::unit::LayoutUnit;

/// The picture, and the whole pixels that it is drawn over. None where nothing of it shows.
pub fn placed(
    style: &Style,
    natural: &Natural,
    image: Source,
    content: [Point; 2],
) -> Option<(Rect, Stretched)> {
    let room = content[1].map(LayoutUnit::float);
    let size = natural.concrete(room).unwrap_or(room).map(LayoutUnit::of);
    let [at, own] = fitted(style, size, content);
    let whole = pixels(at, own);
    let shown = whole.meet(pixels(content[0], content[1]));
    if shown.is_empty() {
        return None;
    }
    let size = size.map(LayoutUnit::float);
    Some((shown, part(style, (image, size), whole, shown)))
}

/// The whole pixels that a film is as large as and those of them that its box shows. None where that is nothing.
///
/// PreSnappedRectForPersistentSizing: its size is whole before it has a place, by which it is the same wherever that is.
pub fn of_film(style: &Style, natural: &Natural, content: [Point; 2]) -> Option<[Rect; 2]> {
    let room = content[1].map(LayoutUnit::float);
    let size = natural.concrete(room).unwrap_or(room).map(LayoutUnit::of);
    let [at, own] = fitted(style, size, content);
    let own = own.map(LayoutUnit::round);
    let (whole, room) = (pixels(at, own), pixels(content[0], content[1]));
    let seen = whole.meet(room);
    (!seen.is_empty()).then_some([whole, seen])
}

/// The part of a picture that a part of the rectangle shows which it is drawn over.
pub fn part(
    style: &Style,
    (image, size): (Source, [f32; 2]),
    whole: Rect,
    shown: Rect,
) -> Stretched {
    // A picture is as large as at no zoom, by which one of vectors is drawn with its own pixels.
    let size = size.map(|side| side / style.zoom as f32);
    // gfx::MapRect of what is seen, from where it is drawn to the picture.
    let by = [
        size[0] / (whole.right - whole.left),
        size[1] / (whole.bottom - whole.top),
    ];
    let from = match shown == whole {
        true => Rect::new(0.0, 0.0, size[0], size[1]),
        false => {
            let (left, top) = (
                (shown.left - whole.left) * by[0],
                (shown.top - whole.top) * by[1],
            );
            let width = (shown.right - shown.left) * by[0];
            let height = (shown.bottom - shown.top) * by[1];
            Rect::new(left, top, left + width, top + height)
        }
    };
    Stretched {
        image,
        size,
        from,
        is_smooth: is_smooth(style),
        alpha: 255,
    }
}

/// §5.3 `image-rendering`.
pub fn is_smooth(style: &Style) -> bool {
    let nearest = ["pixelated", "crisp-edges"];
    !nearest
        .iter()
        .any(|word| has(style, "image-rendering", word))
}

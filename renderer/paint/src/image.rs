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
use renderer_css::style::{Computed, Style};
use renderer_layout::fragment::Point;
use renderer_layout::style::Float;
use renderer_layout::tree::Natural;
use renderer_layout::unit::LayoutUnit;

/// §5.5 `object-fit` and §5.6 `object-position`: the place of what has this size in the content box.
fn fitted(style: &Style, natural: Point, [at, size]: [Point; 2]) -> [Point; 2] {
    let is = |word: &str| has(style, "object-fit", word);
    let fit = |grows: bool| {
        let height = size[0].scaled(natural[1], natural[0]);
        let is_less = if grows {
            height < size[1]
        } else {
            height > size[1]
        };
        match is_less {
            true => [size[1].scaled(natural[0], natural[1]), size[1]],
            false => [size[0], height],
        }
    };
    let own = match () {
        _ if natural.iter().any(|side| *side <= LayoutUnit::ZERO) => return [at, size],
        () if is("contain") => fit(false),
        () if is("cover") => fit(true),
        () if is("none") => natural,
        () if is("scale-down") => {
            let less = fit(false);
            if less[0] <= natural[0] { less } else { natural }
        }
        () => size,
    };
    let place = style.named("object-position");
    let place = [0, 1].map(|axis| {
        let free = size[axis] - own[axis];
        let lengths = Computed::lengths_of(place.values(), place.items(), free.pixels());
        at[axis] + LayoutUnit::of(lengths.get(axis).copied().unwrap_or(0.0) as f32)
    });
    [place, own]
}

/// css-images-3 §4.3.1 "default sizing algorithm" of an image that no style says a size of. None for one that is as large as there is room,
/// whatever form that has.
pub fn own_size(natural: &Natural, room: [f32; 2]) -> Option<[f32; 2]> {
    let ratio = natural.ratio.map(Float::get);
    Some(
        match (natural.size.map(|side| side.map(LayoutUnit::float)), ratio) {
            ([Some(width), Some(height)], _) => [width, height],
            ([Some(width), None], Some(ratio)) => [width, width / ratio],
            ([None, Some(height)], Some(ratio)) => [height * ratio, height],
            ([None, None], Some(ratio)) if room[0] < room[1] * ratio => [room[0], room[0] / ratio],
            ([None, None], Some(ratio)) => [room[1] * ratio, room[1]],
            ([None, None], None) => return None,
            (size, None) => [0, 1].map(|axis: usize| size[axis].unwrap_or(room[axis])),
        },
    )
}

/// The picture, and the whole pixels that it is drawn over. None where nothing of it shows.
pub fn placed(
    style: &Style,
    natural: &Natural,
    image: Source,
    content: [Point; 2],
) -> Option<(Rect, Stretched)> {
    let room = content[1].map(LayoutUnit::float);
    let size = own_size(natural, room).unwrap_or(room).map(LayoutUnit::of);
    let [at, own] = fitted(style, size, content);
    let whole = pixels(at, own);
    let seen = pixels(content[0], content[1]);
    let shown = Rect::new(
        whole.left.max(seen.left),
        whole.top.max(seen.top),
        whole.right.min(seen.right),
        whole.bottom.min(seen.bottom),
    );
    if shown.is_empty() {
        return None;
    }
    let size = size.map(LayoutUnit::float);
    Some((shown, part(style, (image, size), whole, shown)))
}

/// The part of a picture that a part of the rectangle shows which it is drawn over.
pub fn part(
    style: &Style,
    (image, size): (Source, [f32; 2]),
    whole: Rect,
    shown: Rect,
) -> Stretched {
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
    let nearest = ["pixelated", "crisp-edges"];
    let is_smooth = !nearest
        .iter()
        .any(|word| has(style, "image-rendering", word));
    Stretched {
        image,
        size,
        from,
        is_smooth,
        alpha: 255,
    }
}

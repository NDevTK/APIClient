//! css-backgrounds-3 §6.1 Drop Shadows: the 'box-shadow' property, as BoxPainterBase has it, and css-text-decor-3 §4 Text Shadows.
//!
//! Residual. Not covered: at round corners Chrome cuts a shadow by a clip, whose coverage has other steps than that of the area here. The
//! next diff builds: clips of a shape beside those of boxes. Absence shows as: a few pixels at such corners that are off by up to 4 of 255.

use crate::corners::Rounded;
use crate::gradient::between_commas;
use crate::style::{Color, color_of};
use raster::list::{Paint, Shape};
use raster::matrix::Matrix;
use raster::path::{Path, Rect, Rule};
use raster::shadow::Shadow;
use renderer_css::color::is_of_colors;
use renderer_css::keywords::kw;
use renderer_css::style::Style;
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;

/// §6.1.1 Layering, Layout, and Other Details: a shadow of the list.
pub(crate) struct Cast {
    pub at: [f32; 2],
    pub blur: f32,
    spread: f32,
    pub color: Color,
    is_inside: bool,
}

pub(crate) fn cast(items: &[Item], values: &Values, current: Color) -> Option<Cast> {
    let is_color = |item: &Item| match item {
        Item::Function(of, _) => is_of_colors(*of),
        item => matches!(item, Item::Color(_)),
    };
    let color = items.iter().position(is_color);
    // What stands around the colour, whose own numbers are no lengths.
    let (before, rest) = items.split_at(color.unwrap_or(items.len()));
    let rest = color.map_or(rest, |_| &rest[behind(rest, 0)..]);
    let around = || before.iter().chain(rest);
    let lengths = around().filter_map(|item| values.number(*item));
    let lengths: Vec<f32> = lengths.map(|(length, _)| length as f32).collect();
    let of = |at: usize| lengths.get(at).copied().unwrap_or(0.0);
    let is_inside =
        around().any(|item| matches!(item, Item::Keyword(own) if *own != kw::CURRENTCOLOR));
    Some(Cast {
        at: [of(0), of(1)],
        blur: of(2),
        spread: of(3),
        color: match color {
            Some(at) => color_of(&items[at..], values, None)?,
            None => current,
        },
        is_inside,
    })
}

fn moved(of: Rounded, [x, y]: [f32; 2]) -> Rounded {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = of.rect;
    of.with(Rect::new(left + x, top + y, right + x, bottom + y))
}

/// ShadowList::RectOutsetsIncludingOriginal: a box with the shadows that it casts outside.
pub(crate) fn around(style: &Style, area: Rect) -> Rect {
    let value = style.named("box-shadow");
    if matches!(value.items(), [Item::Keyword(_)]) {
        return area;
    }
    let all = between_commas(value.items());
    let casts = all
        .iter()
        .filter_map(|items| cast(items, value.values(), [0; 4]));
    let casts = casts.filter(|cast| !cast.is_inside);
    casts.fold(area, |all, cast| {
        let (by, [x, y]) = ((cast.blur * 1.5).ceil() + cast.spread, cast.at);
        all.with(Rect::new(
            area.left + x - by,
            area.top + y - by,
            area.right + x + by,
            area.bottom + y + by,
        ))
    })
}

/// css-text-decor-3 §4: the shadows of glyphs, the lowest first, which is the last. Each glyph has one of its own.
pub fn of_text(style: &Style, glyphs: &[Path], current: Color) -> Vec<(Shape, Paint)> {
    let value = style.named("text-shadow");
    if matches!(value.items(), [Item::Keyword(_)]) {
        return Vec::new();
    }
    let all = between_commas(value.items());
    let casts = all.iter().rev();
    let casts = casts.filter_map(|items| cast(items, value.values(), current));
    let casts = casts.filter(|cast| cast.color[3] > 0);
    let shadows = casts.flat_map(|cast| {
        let by = Matrix::shift(cast.at[0], cast.at[1]);
        glyphs.iter().filter_map(move |glyph| {
            let glyph = glyph.mapped(&by);
            let sigma = cast.blur / 2.0;
            let around = glyph.bounds()?;
            let reach = (sigma * 3.0).ceil() + 1.0;
            let area = Rect::new(
                (around.left - reach).floor(),
                (around.top - reach).floor(),
                (around.right + reach).ceil(),
                (around.bottom + reach).ceil(),
            );
            let shape = Shape::Path(glyph, Rule::NonZero);
            let paint = match sigma > 0.0 {
                false => return Some((shape, Paint::Text(cast.color))),
                true => Paint::Shadow(Box::new(Shadow {
                    of: shape,
                    sigma,
                    color: cast.color,
                })),
            };
            Some((Shape::Rect(area), paint))
        })
    });
    shadows.collect()
}

/// The shadows of the list that are cast inside of the box, or those that are cast outside, the lowest first, which is the last. `edge`: the
/// border box, or for those inside the padding box. `covers`: nothing shows through the background.
pub fn shadows(
    style: &Style,
    edge: Rounded,
    [is_inside, covers]: [bool; 2],
    current: Color,
) -> Vec<(Shape, Paint)> {
    let value = style.named("box-shadow");
    if matches!(value.items(), [Item::Keyword(_)]) {
        return Vec::new();
    }
    let all = between_commas(value.items());
    let casts = all.iter().rev();
    let casts = casts.filter_map(|items| cast(items, value.values(), current));
    let casts = casts.filter(|cast| cast.is_inside == is_inside && cast.color[3] > 0);
    let shadows = casts.filter_map(|cast| {
        let sigma = cast.blur / 2.0;
        let of = match is_inside {
            true => edge.inside([cast.spread; 4]),
            false => edge.outside(cast.spread),
        };
        let of = moved(of, cast.at);
        // AreaCastingShadowInHole ends where the blur is nearly nothing, which shows.
        let (reach, beside) = match is_inside {
            true => (cast.blur + (-cast.spread).max(0.0), moved(edge, cast.at)),
            false => ((sigma * 3.0).ceil() + 1.0, of),
        };
        let around = Rect::new(
            beside.rect.left.min(edge.rect.left) - reach,
            beside.rect.top.min(edge.rect.top) - reach,
            beside.rect.right.max(edge.rect.right) + reach,
            beside.rect.bottom.max(edge.rect.bottom) + reach,
        );
        let hole = |hole: Rounded| {
            let mut path = Path::new();
            path.add_rect(around);
            if !hole.rect.is_empty() {
                hole.add_to(&mut path);
            }
            Shape::Path(path, Rule::EvenOdd)
        };
        // Nothing of a shadow is under its box, or beside the box that it is cast in.
        let (area, of) = match is_inside {
            true => (edge.shape(), hole(of)),
            false if of.rect.is_empty() => return None,
            false => {
                // Under what the background covers whole it goes on for a pixel, so that nothing shows between them.
                let goes_on = covers && !edge.is_square();
                let under = if goes_on { edge.inside([1.0; 4]) } else { edge };
                (hole(under), of.shape())
            }
        };
        let shadow = Shadow {
            of,
            sigma,
            color: cast.color,
        };
        Some((area, Paint::Shadow(Box::new(shadow))))
    });
    shadows.collect()
}

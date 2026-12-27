//! css-backgrounds-3 §2 Backgrounds: the layers of a box, each with its place, its size and its repetition, as BackgroundImageGeometry has
//! them; and the layers of its mask, which css-masking-1 §3.1 has in the same way.
//!
//! Residual. Not covered: `background-attachment: fixed` and `local`, `background-clip: text`, `mask-composite`, a mask by its luminance and
//! one that is an SVG element. The next diffs build: the window's place in a page; the texts of a box as a clip; the modes of a layer; and the
//! element as a list. Absence shows as: a pattern that goes with the page where it should stand, and a name among the gaps.

use crate::corners::Rounded;
use crate::gradient::{self, between_commas};
use crate::image::{own_size, part};
use crate::paint::Images;
use crate::style::Color;
use raster::image::Source;
use raster::list::{Paint, Shape};
use raster::matrix::Matrix;
use raster::path::Rect;
use raster::repeat::{Motif, Repeated};
use renderer_css::grammar::Grammar;
use renderer_css::keywords::kw;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use renderer_layout::stacking::is;
use renderer_layout::tree::Pictured;
use std::collections::BTreeSet;

/// A box whose background is drawn: its border box, and how wide its borders and its paddings are.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub area: Rounded,
    pub border: [f32; 4],
    pub padding: [f32; 4],
}

impl Ground {
    /// §2.6 and §2.7: the box of a keyword.
    fn inside(&self, word: &str) -> Rounded {
        match word {
            "padding-box" => self.area.inside(self.border),
            "content-box" => {
                let sides = [0, 1, 2, 3].map(|side| self.border[side] + self.padding[side]);
                self.area.inside(sides)
            }
            _ => self.area,
        }
    }
}

/// What a longhand has for a layer: its list goes around.
fn of_layer(value: &Computed, layer: usize) -> &[Item] {
    let lists = between_commas(value.items());
    lists[layer % lists.len()]
}

fn word(items: &[Item]) -> &'static str {
    match items.first() {
        Some(Item::Keyword(own)) => Grammar::get().keywords.name(*own),
        _ => "",
    }
}

/// How a layer is repeated along an axis: §2.4.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Repeat {
    Always,
    Never,
    Space,
    Round,
}

fn repeats(items: &[Item]) -> [Repeat; 2] {
    let one = |items: &[Item]| match word(items) {
        "no-repeat" => Repeat::Never,
        "space" => Repeat::Space,
        "round" => Repeat::Round,
        _ => Repeat::Always,
    };
    match word(items) {
        "repeat-x" => [Repeat::Always, Repeat::Never],
        "repeat-y" => [Repeat::Never, Repeat::Always],
        _ => [one(items), one(items.get(1..2).unwrap_or(items))],
    }
}

/// §2.9 background-size, of what has this size of its own or none.
fn size(value: &Computed, layer: usize, area: [f32; 2], natural: Option<[f32; 2]>) -> [f32; 2] {
    let items = of_layer(value, layer);
    let by = natural.map(|own| [0, 1].map(|axis| area[axis] / own[axis]));
    match (word(items), natural, by) {
        ("contain" | "cover", Some(own), Some(by)) => {
            let is_first = (by[0] < by[1]) == (word(items) == "contain");
            // The side that does not go by the area is a whole number of pixels.
            return match is_first {
                true => [area[0], (own[1] * by[0]).round().max(1.0)],
                false => [(own[0] * by[1]).round().max(1.0), area[1]],
            };
        }
        ("contain" | "cover", ..) => return area,
        _ => {}
    }
    let mut sizes = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let end = renderer_css::value_text::behind(items, at);
        sizes.push(&items[at..end]);
        at = end;
    }
    let said = [0, 1].map(|axis| match sizes.get(axis) {
        None | Some([Item::Keyword(_)]) => None,
        Some(items) => {
            let own = Computed::length_of(value.values(), items, f64::from(area[axis])) as f32;
            Some(own.max(0.0))
        }
    });
    let Some(own) = natural else {
        return [0, 1].map(|axis| said[axis].unwrap_or(area[axis]));
    };
    match said {
        [None, None] => own,
        [Some(width), None] => [width, width / own[0] * own[1]],
        [None, Some(height)] => [height / own[1] * own[0], height],
        [Some(width), Some(height)] => [width, height],
    }
}

/// The part of the background that the colour fills: that of the last layer.
pub fn of_color(style: &Style, ground: Ground) -> Option<Rounded> {
    let layers = between_commas(style.named("background-image").items()).len();
    let clip = style.named("background-clip");
    match word(of_layer(clip, layers - 1)) {
        "border-box" => None,
        clip => Some(ground.inside(clip)),
    }
}

/// Whose layers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Background,
    Mask,
}

impl Kind {
    /// The longhand for what is said of each layer.
    fn longhand(self, of: &str) -> String {
        match (self, of) {
            (Kind::Background, _) => format!("background-{of}"),
            (Kind::Mask, "position-x" | "position-y") => format!("-webkit-mask-{of}"),
            (Kind::Mask, _) => format!("mask-{of}"),
        }
    }
}

pub fn has_mask(style: &Style) -> bool {
    !is(style.named("mask-image"), "none")
}

/// Why the mask of a style is not drawn, if it is not.
pub fn unmasked(style: &Style) -> Option<&'static str> {
    let has = |name: &str, own: &[&str]| {
        let lists = between_commas(style.named(name).items());
        lists.iter().any(|items| !own.contains(&word(items)))
    };
    let images = style.named("mask-image");
    let is_element = |item: &Item| matches!(item, Item::Url(at) if images.values().texts[*at as usize].to_string().starts_with('#'));
    match () {
        () if images.items().iter().any(is_element) => Some("a mask that is an element"),
        () if has("mask-mode", &["match-source", "alpha"]) => Some("`mask-mode: luminance`"),
        () if between_commas(images.items()).len() > 1 && has("mask-composite", &["add"]) => {
            Some("`mask-composite`")
        }
        () => None,
    }
}

/// The layers but for the colour, the lowest first. `canvas`: the area that all of them fill where they are the page's own.
pub fn layers(
    (style, image, kind): (&Style, Images<'_>, Kind),
    ground: Ground,
    canvas: Option<Rect>,
    current: Color,
    gaps: &mut BTreeSet<&'static str>,
) -> Vec<(Shape, Paint)> {
    let named = |of: &str| style.named(&kind.longhand(of));
    let images = named("image");
    let all = between_commas(images.items());
    let mut found = Vec::new();
    for (layer, items) in all.iter().enumerate().rev() {
        let file = match items {
            [Item::Keyword(kw::NONE)] => continue,
            [Item::Url(at)] => {
                let address = images.values().texts[*at as usize].to_string();
                let Some(natural) = image(&address, kind == Kind::Mask) else {
                    continue;
                };
                if natural.shows == Pictured::Nothing {
                    // As in Chrome 159 a box is not seen before all images of its mask are there.
                    match kind {
                        Kind::Background => continue,
                        Kind::Mask => return Vec::new(),
                    }
                }
                Some(natural)
            }
            _ => None,
        };
        let of = |name: &str| word(of_layer(named(name), layer));
        if kind == Kind::Background && of("attachment") != "scroll" {
            gaps.insert("`background-attachment`");
        }
        let area = ground.inside(of("origin")).rect;
        let clip = match (canvas, of("clip")) {
            (Some(canvas), _) => Rounded::square(canvas),
            (None, "text") => {
                gaps.insert("`background-clip: text`");
                continue;
            }
            (None, clip) => ground.inside(clip),
        };
        let room = [area.right - area.left, area.bottom - area.top];
        let repeat = repeats(of_layer(named("repeat"), layer));
        let natural = file.as_ref().and_then(|of| own_size(of, room));
        if natural.is_some_and(|size| size.iter().any(|side| *side <= 0.0)) {
            continue;
        }
        let mut own = size(named("size"), layer, room, natural);
        for axis in 0..2 {
            // §2.9: so many as come next to what there is room for, one at least.
            if repeat[axis] == Repeat::Round && own[axis] > 0.0 {
                own[axis] = room[axis] / (room[axis] / own[axis]).round().max(1.0);
            }
        }
        if own.iter().any(|side| *side <= 0.0) || clip.rect.is_empty() {
            continue;
        }
        let place = |axis: usize| {
            let value = named(["position-x", "position-y"][axis]);
            let free = f64::from(room[axis] - own[axis]);
            let place = Computed::length_of(value.values(), of_layer(value, layer), free) as f32;
            // LayoutUnit's parts, and then a whole pixel.
            let place = ((place * 64.0).trunc() / 64.0 + 0.5).floor();
            let count = (room[axis] / own[axis]).floor();
            match repeat[axis] {
                Repeat::Never => (place, f32::INFINITY),
                Repeat::Space if count > 1.0 => (
                    0.0,
                    own[axis] + (room[axis] - count * own[axis]) / (count - 1.0),
                ),
                Repeat::Space => (place, f32::INFINITY),
                _ => (place, own[axis]),
            }
        };
        let [(x, across), (y, down)] = [place(0), place(1)];
        let (left, top) = (area.left + x, area.top + y);
        let tile = Rect::new(left, top, left + own[0], top + own[1]);
        let file = file.and_then(|of| match of.shows {
            Pictured::Image(name) => Some((Source::Named(name), natural.unwrap_or(own))),
            _ => None,
        });
        let motif = match file.clone() {
            Some(file) => Motif::Image(part(style, file, tile, tile)),
            None => {
                let Some(mut gradient) = gradient::of(items, images.values(), current, own) else {
                    gaps.insert("a gradient through another space than sRGB");
                    continue;
                };
                gradient.matrix = Matrix::shift(left, top).after(&gradient.matrix);
                Motif::Gradient(gradient, 1.0)
            }
        };
        let is_covered = tile.left <= clip.rect.left
            && tile.top <= clip.rect.top
            && tile.right >= clip.rect.right
            && tile.bottom >= clip.rect.bottom;
        // A picture that stands alone is drawn as that of an element is.
        let is_alone = is_covered || across.is_infinite() && down.is_infinite();
        if let Some(file) = file.clone().filter(|_| is_alone && clip.is_square()) {
            let seen = tile.meet(clip.rect);
            if !seen.is_empty() {
                let paint = Paint::Image(Box::new(part(style, file, tile, seen)));
                found.push((Shape::Rect(seen), paint));
            }
            continue;
        }
        let is_covered = is_covered && file.is_none();
        let paint = match is_covered {
            true => motif.into(),
            false => Paint::Repeated(Box::new(Repeated {
                tile,
                step: [across, down],
                motif,
            })),
        };
        found.push((clip.shape(), paint));
    }
    found
}

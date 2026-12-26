//! css-backgrounds-3 §2 Backgrounds: the layers of a box, each with its place, its size and its repetition, as BackgroundImageGeometry has
//! them.
//!
//! Residual. Not covered: a layer of a file, `background-attachment: fixed` and `local`, and `background-clip: text`. The next diffs build:
//! the files that styles name, fetched and named as those of `img` are; the window's place in a page; and the texts of a box as a clip.
//! Absence shows as: `background-image` with a file among the gaps, and a pattern that goes with the page where it should stand.

use crate::corners::Rounded;
use crate::gradient::{self, between_commas};
use crate::style::Color;
use raster::list::{Paint, Shape};
use raster::path::Rect;
use raster::repeat::{Motif, Repeated};
use renderer_css::grammar::Grammar;
use renderer_css::keywords::kw;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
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

/// §2.9 background-size, of what has no size and no ratio of its own.
fn size(value: &Computed, layer: usize, area: [f32; 2]) -> [f32; 2] {
    let items = of_layer(value, layer);
    let mut sizes = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let end = renderer_css::value_text::behind(items, at);
        sizes.push(&items[at..end]);
        at = end;
    }
    [0, 1].map(|axis| match sizes.get(axis) {
        None | Some([Item::Keyword(_)]) => area[axis],
        Some(items) => {
            let own = Computed::length_of(value.values(), items, f64::from(area[axis])) as f32;
            own.max(0.0)
        }
    })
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

/// The layers but for the colour, the lowest first. `canvas`: the area that all of them fill where they are the page's own.
pub fn layers(
    style: &Style,
    ground: Ground,
    canvas: Option<Rect>,
    current: Color,
    gaps: &mut BTreeSet<&'static str>,
) -> Vec<(Shape, Paint)> {
    let images = style.named("background-image");
    let all = between_commas(images.items());
    let mut found = Vec::new();
    for (layer, items) in all.iter().enumerate().rev() {
        match items {
            [Item::Keyword(kw::NONE)] => continue,
            [Item::Url(_)] => {
                gaps.insert("`background-image` with a file");
                continue;
            }
            _ => {}
        }
        let of = |name: &str| word(of_layer(style.named(name), layer));
        if of("background-attachment") != "scroll" {
            gaps.insert("`background-attachment`");
        }
        let area = ground.inside(of("background-origin")).rect;
        let clip = match (canvas, of("background-clip")) {
            (Some(canvas), _) => Rounded::square(canvas),
            (None, "text") => {
                gaps.insert("`background-clip: text`");
                continue;
            }
            (None, clip) => ground.inside(clip),
        };
        let room = [area.right - area.left, area.bottom - area.top];
        let repeat = repeats(of_layer(style.named("background-repeat"), layer));
        let mut own = size(style.named("background-size"), layer, room);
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
            let value = style.named(["background-position-x", "background-position-y"][axis]);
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
        let Some(mut gradient) = gradient::of(items, images.values(), current, own) else {
            gaps.insert("a gradient through another space than sRGB");
            continue;
        };
        gradient.matrix = raster::matrix::Matrix::shift(left, top).after(&gradient.matrix);
        let motif = Motif::Gradient(gradient, 1.0);
        let is_covered = tile.left <= clip.rect.left
            && tile.top <= clip.rect.top
            && tile.right >= clip.rect.right
            && tile.bottom >= clip.rect.bottom;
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

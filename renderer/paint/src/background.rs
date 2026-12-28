//! css-backgrounds-3 §2 Backgrounds: the layers of a box, each with its place, its size and its repetition, as BackgroundImageGeometry has
//! them; and the layers of its mask, which css-masking-1 §3.1 has in the same way.
//!
//! Residual. Not covered: `mask-clip: text`, and in a mask an element of another file or below another layer. The next diffs build: the
//! texts of a box as a clip of its mask; and a drawing of the file that is asked for the element. Absence shows as: a name among the gaps.
//!
//! Residual. Not covered: a layer that stands still in the window below a box that goes by, for all but the page's own background. The next
//! diff builds: a clip that goes by for a layer of the window's picture that stands. Absence shows as: a pattern in a box that goes with the
//! page and then jumps back, as a person scrolls whose machine is slow.

use crate::corners::Rounded;
use crate::gradient::{self, between_commas};
use crate::image::part;
use crate::paint::Images;
use crate::style::Color;
use raster::image::Source;
use raster::list::{Paint, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::Rect;
use raster::repeat::{Motif, Repeated};
use renderer_css::grammar::Grammar;
use renderer_css::keywords::kw;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use renderer_layout::stacking::is;
use renderer_layout::tree::{Pictured, ShownId};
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

/// §2.4 background-attachment: what the layers of a box may go by beside the box.
#[derive(Clone, Copy, Default, Debug)]
pub struct Attached {
    /// The area that all of them fill, where they are the page's own.
    pub canvas: Option<Rect>,
    /// The window's, for `fixed`. None in a transform, where Chrome 159 has it as `scroll`.
    pub window: Option<Rect>,
    /// All that the box scrolls, as far as it is scrolled, with its borders around, for `local`.
    pub scrolled: Option<Ground>,
    /// Whose texts those are that a layer is seen through.
    pub texts: Option<ShownId>,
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

/// The colour as a layer, where the last one is seen through the texts of the box.
pub fn color_on_text(style: &Style, ground: Ground, color: Color) -> Option<Layer> {
    let layers = between_commas(style.named("background-image").items()).len();
    let clip = of_layer(style.named("background-clip"), layers - 1);
    (word(clip) == "text").then(|| Layer {
        shape: ground.area.shape(),
        paint: Paint::Color(color),
        mode: Mode::SrcOver,
        is_light: false,
        is_fixed: false,
        on_text: Some(layers - 1),
    })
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
    match () {
        () if between_commas(style.named("mask-image").items())
            .iter()
            .skip(1)
            .any(|items| address_in(style, items).is_some()) =>
        {
            Some("a mask that is an element below another")
        }
        () => None,
    }
}

/// The address of a layer of a mask that is an element of the page.
fn address_in(style: &Style, items: &[Item]) -> Option<String> {
    let [Item::Url(at)] = items else {
        return None;
    };
    let address = style.named("mask-image").values().texts[*at as usize].to_string();
    address.starts_with('#').then_some(address)
}

/// How a layer of a mask is laid on those below it. `count`: of the layers.
fn laid(style: &Style, layer: usize, count: usize) -> Mode {
    if layer + 1 == count {
        return Mode::SrcOver;
    }
    match word(of_layer(style.named("mask-composite"), layer)) {
        "subtract" => Mode::SrcOut,
        "intersect" => Mode::SrcIn,
        "exclude" => Mode::Xor,
        _ => Mode::SrcOver,
    }
}

/// The element that a mask is, its uppermost layer. css-masking-1 §3.1.
pub struct Element {
    pub address: String,
    /// The box by which it goes, for which nothing counts that is said of the layer: BoxBackgroundPaintContext::ComputePositioningArea.
    pub area: Rect,
    pub mode: Mode,
    /// Whether `mask-type` of the element says what counts of it, and not the style.
    pub is_own: bool,
    pub is_light: bool,
}

pub fn element(style: &Style, ground: Ground) -> Option<Element> {
    let all = between_commas(style.named("mask-image").items());
    let mode = word(of_layer(style.named("mask-mode"), 0));
    Some(Element {
        address: address_in(style, all[0])?,
        area: ground.area.rect,
        mode: laid(style, 0, all.len()),
        is_own: mode == "match-source",
        is_light: mode == "luminance",
    })
}

/// Whether the lowest layer of a mask is an element of the page.
pub fn has_element(style: &Style) -> bool {
    let all = between_commas(style.named("mask-image").items());
    address_in(style, all[0]).is_some()
}

/// Whether an image of a mask is on its way: as in Chrome 159 nothing of the box is seen before all are there.
pub fn waits(style: &Style, image: Images<'_>) -> bool {
    let of = style.named("mask-image");
    let comes = |item: &Item| match item {
        Item::Url(at) => {
            let address = of.values().texts[*at as usize].to_string();
            let natural = (!address.starts_with('#')).then(|| image(&address, true));
            natural
                .flatten()
                .is_some_and(|of| of.shows == Pictured::Nothing)
        }
        _ => false,
    };
    of.items().iter().any(comes)
}

/// What is painted of a layer.
pub struct Layer {
    pub shape: Shape,
    pub paint: Paint,
    /// How it is laid on what is below it.
    pub mode: Mode,
    /// Whether only how light it is counts.
    pub is_light: bool,
    /// Whether it stands still in the window.
    pub is_fixed: bool,
    /// Which one it is, where it is seen through the texts of the box alone.
    pub on_text: Option<usize>,
}

/// The layers but for the colour, the lowest first.
pub fn layers(
    (style, image, kind): (&Style, Images<'_>, Kind),
    ground: Ground,
    attached: Attached,
    current: Color,
    gaps: &mut BTreeSet<&'static str>,
) -> Vec<Layer> {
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
                    continue;
                }
                Some(natural.times(style.zoom))
            }
            _ => None,
        };
        let of = |name: &str| word(of_layer(named(name), layer));
        let (mode, is_light) = match kind {
            Kind::Background => (Mode::SrcOver, false),
            Kind::Mask => (laid(style, layer, all.len()), of("mode") == "luminance"),
        };
        let attachment = match kind {
            Kind::Background => of("attachment"),
            Kind::Mask => "scroll",
        };
        let window = attached.window.filter(|_| attachment == "fixed");
        let scrolled = attached.scrolled.filter(|_| attachment == "local");
        let is_on_text = of("clip") == "text" && attached.canvas.is_none();
        let mut found = |shape: Shape, paint: Paint| {
            found.push(Layer {
                shape,
                paint,
                mode,
                is_light,
                is_fixed: window.is_some(),
                on_text: is_on_text.then_some(layer),
            });
        };
        let area = match window {
            Some(window) => window,
            None => scrolled.unwrap_or(ground).inside(of("origin")).rect,
        };
        let clip = match (attached.canvas, of("clip")) {
            (Some(canvas), _) => Rounded::square(window.unwrap_or(canvas)),
            (None, "text") if kind == Kind::Mask => {
                gaps.insert("`mask-clip: text`");
                continue;
            }
            (None, _) if scrolled.is_some() => ground.inside("padding-box"),
            (None, clip) => ground.inside(clip),
        };
        let room = [area.right - area.left, area.bottom - area.top];
        let repeat = repeats(of_layer(named("repeat"), layer));
        let natural = file.as_ref().and_then(|of| of.concrete(room));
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
                found(Shape::Rect(seen), paint);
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
        found(clip.shape(), paint);
    }
    found
}

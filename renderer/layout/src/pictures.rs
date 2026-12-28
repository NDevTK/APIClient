//! How large a picture is in its box, and where: of a replaced element, and of a layer of a background.

use crate::fragment::Point;
use crate::unit::LayoutUnit;
use renderer_css::grammar::Grammar;
use renderer_css::style::{Computed, Style};
use renderer_css::value::Item;
use renderer_css::value_text::{behind, between_commas};

/// css-images-3 §5.5 `object-fit` and §5.6 `object-position`: the place of what has this size in the content box.
pub fn fitted(style: &Style, natural: Point, [at, size]: [Point; 2]) -> [Point; 2] {
    let is = |word: &str| style.has("object-fit", word);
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

/// What a longhand has for a layer: its list goes around.
pub fn of_layer(value: &Computed, layer: usize) -> &[Item] {
    let lists = between_commas(value.items());
    lists[layer % lists.len()]
}

pub fn first_word(items: &[Item]) -> &'static str {
    match items.first() {
        Some(Item::Keyword(own)) => Grammar::get().keywords.name(*own),
        _ => "",
    }
}

/// css-backgrounds-3 §2.9 Background Image Size, for a layer of what has this size of its own or none.
pub fn layer_size(
    value: &Computed,
    layer: usize,
    area: [f32; 2],
    natural: Option<[f32; 2]>,
) -> [f32; 2] {
    let items = of_layer(value, layer);
    let by = natural.map(|own| [0, 1].map(|axis| area[axis] / own[axis]));
    match (first_word(items), natural, by) {
        ("contain" | "cover", Some(own), Some(by)) => {
            let is_first = (by[0] < by[1]) == (first_word(items) == "contain");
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
        let end = behind(items, at);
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

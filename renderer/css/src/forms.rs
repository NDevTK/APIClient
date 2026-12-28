//! The one form that a computed value has where a specified one has many: keywords that stand for a length or a share, what is left out of a
//! shadow, a path in its own coordinates. What Chrome 159 makes of each, as `getComputedStyle` shows it.

use crate::grammar::Grammar;
use crate::keywords::{self, Keyword, kw};
use crate::numeric::Unit;
use crate::value::{Item, Values};
use crate::value_text::behind;

/// The value of a longhand whose lengths are pixels already, on an element whose font has the size and which has the zoom.
pub fn formed(name: &str, mut values: Values, (size, zoom): (f64, f64)) -> Values {
    if let [Item::Keyword(own)] = values.items[..] {
        if let Some(items) = word(name, own, &mut values, (size, zoom)) {
            values.items = items;
        }
        return values;
    }
    let items = std::mem::take(&mut values.items);
    values.items = match name {
        "font-family" => families(items, &mut values),
        "font-variation-settings" | "font-feature-settings" => settings(items, &values),
        "box-shadow" => shadows(items, &mut values, 4),
        "text-shadow" => shadows(items, &mut values, 3),
        "d" | "clip-path" | "offset-path" | "shape-outside" | "border-shape"
        | "object-view-box" => {
            let items = inside(items, &mut values);
            path(items, &mut values)
        }
        "filter" | "backdrop-filter" => filters(items, &mut values),
        "animation-timing-function" | "transition-timing-function" => items
            .into_iter()
            .flat_map(|item| step(item, &mut values))
            .collect(),
        "text-emphasis-style" => marks(items),
        "font-weight" => match items[..] {
            [item] => match values.number(item) {
                Some((weight, _)) => {
                    vec![values.numeric(weight.clamp(1.0, 1000.0), Unit::Number)]
                }
                None => items,
            },
            _ => items,
        },
        "zoom" => match items[..] {
            [item] => match values.number(item) {
                Some((0.0, _)) => vec![values.numeric(1.0, Unit::Number)],
                Some((share, Unit::Percent)) => vec![values.numeric(share / 100.0, Unit::Number)],
                _ => items,
            },
            _ => items,
        },
        "border-top-width"
        | "border-right-width"
        | "border-bottom-width"
        | "border-left-width"
        | "column-rule-width"
        | "row-rule-width"
        | "outline-width" => {
            let width = |item: Item| match item {
                Item::Keyword(own) => {
                    word(name, own, &mut values, (size, zoom)).map_or(item, |items| items[0])
                }
                Item::Numeric(Unit::Px, ..) | Item::Wide(Unit::Px, _) => {
                    snapped(item, &mut values, zoom)
                }
                item => item,
            };
            items.into_iter().map(width).collect()
        }
        // In Chrome 159 a cell's distance is a whole number of the 64 parts of a pixel.
        "-webkit-border-horizontal-spacing" | "-webkit-border-vertical-spacing" => {
            let whole = |item: Item| match values.number(item) {
                Some((length, Unit::Px)) => {
                    let parts = (length as f32 * 64.0).floor();
                    values.numeric(f64::from(parts / 64.0), Unit::Px)
                }
                _ => item,
            };
            items.into_iter().map(whole).collect()
        }
        "outline-offset" => match items[..] {
            [item] => match values.number(item) {
                // As wide as a line is each way.
                Some((offset, unit)) => {
                    let wide = values.numeric(offset.abs(), unit);
                    let wide = snapped(wide, &mut values, zoom);
                    let wide = values.number(wide).map_or(0.0, |(wide, _)| wide);
                    vec![values.numeric(wide * offset.signum(), Unit::Px)]
                }
                None => items,
            },
            _ => items,
        },
        "-webkit-box-reflect" => {
            let mut items = items;
            if parts(&items) == 2 {
                items.push(Item::Keyword(kw::NONE));
            }
            items
        }
        "letter-spacing" if items == [Item::Numeric(Unit::Px, 0, 0)] => {
            vec![Item::Keyword(named("normal"))]
        }
        "rotate" => turn(items, &mut values),
        "transform-origin" => {
            // The third is a length of its own.
            let last = items
                .iter()
                .rposition(|item| matches!(item, Item::Numeric(Unit::Px, ..)));
            let deep = last.filter(|_| parts(&items) == 3);
            let depth = deep.map(|at| items[at]);
            let plain = items[..deep.unwrap_or(items.len())].to_vec();
            let mut items = places(name, plain, &mut values);
            items.extend(depth);
            items
        }
        _ if is_place(name) => places(name, items, &mut values),
        "content"
            if items
                .windows(2)
                .any(|pair| matches!(pair, [Item::String(_), Item::String(_)])) =>
        {
            strings(items, &mut values)
        }
        _ if name.ends_with("-image") || name.ends_with("-source") || name == "content" => {
            gradients(at_places(items, &mut values))
        }
        _ if items.contains(&Item::Keyword(named("at"))) => at_places(items, &mut values),
        _ => items,
    };
    values
}

/// css-values-4 §6.1.2 Snapping: a line is as many whole pixels of the screen as it is wide, and one at least.
fn snapped(item: Item, values: &mut Values, zoom: f64) -> Item {
    let width = values.number(item).map_or(0.0, |(width, _)| width * zoom);
    if width <= 0.0 || (width - width.round()).abs() < 1e-6 {
        return item;
    }
    values.numeric(width.floor().max(1.0) / zoom, Unit::Px)
}

/// How many values the items are.
fn parts(items: &[Item]) -> usize {
    let (mut at, mut count) = (0, 0);
    while at < items.len() {
        at = behind(items, at);
        count += 1;
    }
    count
}

/// Goes through the functions of a value, each with what its arguments became, from the inner ones out. `turn` gives what stands in the place
/// of one.
fn by_function(
    items: Vec<Item>,
    mut turn: impl FnMut(Keyword, Vec<Item>) -> Vec<Item>,
) -> Vec<Item> {
    let mut to: Vec<Item> = Vec::with_capacity(items.len());
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    loop {
        while let Some((_, place)) = open.pop_if(|(end, _)| *end == at) {
            let arguments = to.split_off(place + 1);
            let own = to.pop().expect("it was put before them");
            match own {
                Item::Function(name, _) => to.extend(turn(name, arguments)),
                _ => {
                    to.push(Item::Names(arguments.len() as u32));
                    to.extend(arguments);
                }
            }
        }
        let Some(item) = items.get(at).copied() else {
            return to;
        };
        let end = behind(&items, at);
        match item {
            Item::Calc(_) => {
                to.extend(&items[at..end]);
                at = end;
                continue;
            }
            Item::Function(name, _) if (kw::CALC..=kw::WEBKIT_CALC).contains(&name) => {
                to.extend(&items[at..end]);
                at = end;
                continue;
            }
            Item::Function(..) | Item::Names(_) => open.push((end, to.len())),
            _ => {}
        }
        to.push(item);
        at += 1;
    }
}

fn function(name: Keyword, arguments: Vec<Item>) -> Vec<Item> {
    let mut items = vec![Item::Function(name, arguments.len() as u32)];
    items.extend(arguments);
    items
}

/// The place behind `at` in shapes and gradients.
fn placed(arguments: Vec<Item>, values: &mut Values) -> Vec<Item> {
    let at = Item::Keyword(named("at"));
    let Some(from) = arguments.iter().position(|item| *item == at) else {
        return arguments;
    };
    let mut to = from + 1;
    while to < arguments.len() && arguments[to] != Item::Comma {
        to = behind(&arguments, to);
    }
    let place = places("", arguments[from + 1..to].to_vec(), values);
    let mut items = arguments[..=from].to_vec();
    items.extend(place);
    items.extend(&arguments[to..]);
    items
}

fn at_places(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    by_function(items, |name, arguments| {
        function(name, placed(arguments, values))
    })
}

/// css-images-4 §3.1: the space that a gradient goes through is left out where it is the one that its colours ask for: Oklab, or sRGB where all
/// are of the old forms.
fn gradients(items: Vec<Item>) -> Vec<Item> {
    by_function(items, |name, arguments| {
        if !name_of(name).ends_with("-gradient") {
            return function(name, arguments);
        }
        let is_new = |item: &Item| match item {
            Item::Function(name, _) => {
                crate::color::is_of_colors(*name) && !matches!(*name, kw::RGB | kw::HSL | kw::HWB)
            }
            _ => false,
        };
        let usual = if arguments.iter().any(is_new) {
            kw::OKLAB
        } else {
            kw::SRGB
        };
        let written = [Item::Keyword(named("in")), Item::Keyword(usual)];
        let Some(at) = arguments.windows(2).position(|pair| pair == written) else {
            return function(name, arguments);
        };
        let mut items = arguments[..at].to_vec();
        let mut rest = &arguments[at + 2..];
        // Of hues more would stand behind it, which neither space has.
        if at == 0 && rest.first() == Some(&Item::Comma) {
            rest = &rest[1..];
        }
        items.extend(rest);
        function(name, items)
    })
}

/// css-shapes-1 §3.2: `xywh()` and `rect()` are computed to `inset()`, and what is measured from the middle has its place in shares.
fn inside(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    by_function(items, |name, arguments| {
        let is_rect = match name_of(name) {
            "xywh" => false,
            "rect" => true,
            _ => return function(name, placed(arguments, values)),
        };
        let mut sides: Vec<Vec<Item>> = Vec::new();
        let mut at = 0;
        while sides.len() < 4 && at < arguments.len() {
            let end = behind(&arguments, at);
            sides.push(arguments[at..end].to_vec());
            at = end;
        }
        let auto = [Item::Keyword(named("auto"))];
        let mut to = if is_rect {
            let zero = || vec![Item::Numeric(Unit::Percent, 0, 0)];
            let [top, right, bottom, left] = &mut sides[..] else {
                return function(name, arguments);
            };
            for side in [&mut *top, left] {
                if side[..] == auto {
                    *side = zero();
                }
            }
            for side in [&mut *right, bottom] {
                *side = if side[..] == auto {
                    zero()
                } else {
                    from_behind(side, values)
                };
            }
            sides.concat()
        } else {
            let [x, y, width, height] = &sides[..] else {
                return function(name, arguments);
            };
            let right = from_behind(&plus(x, width, values), values);
            let bottom = from_behind(&plus(y, height, values), values);
            [y.clone(), right, bottom, x.clone()].concat()
        };
        to.extend(&arguments[at..]);
        function(named("inset"), to)
    })
}

/// The sum of two lengths or shares.
fn plus(a: &[Item], b: &[Item], values: &mut Values) -> Vec<Item> {
    let mut sum = [0.0; 2];
    for part in [a, b] {
        let terms = match part {
            [Item::Calc(_), Item::Sum(_), terms @ ..] => terms,
            terms => terms,
        };
        for term in terms {
            match values.number(*term) {
                Some((value, Unit::Percent)) => sum[0] += value,
                Some((value, _)) => sum[1] += value,
                None => return a.to_vec(),
            }
        }
    }
    let [share, length] = sum;
    match (share == 0.0, length == 0.0) {
        (true, _) => vec![values.numeric(length, Unit::Px)],
        (_, true) => vec![values.numeric(share, Unit::Percent)],
        _ => {
            let (share, length) = (
                values.numeric(share, Unit::Percent),
                values.numeric(length, Unit::Px),
            );
            vec![Item::Calc(3), Item::Sum(2), share, length]
        }
    }
}

/// filter-effects-1 §6.2: what a function without an argument has, and a share as a number, which is no more than one where that is all.
fn filters(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    by_function(items, |name, arguments| {
        let one = match name_of(name) {
            "blur" if arguments.is_empty() => values.numeric(0.0, Unit::Px),
            "hue-rotate" if arguments.is_empty() => values.numeric(0.0, Unit::Deg),
            "drop-shadow" => return function(name, shadows(arguments, values, 3)),
            own @ ("brightness" | "contrast" | "grayscale" | "invert" | "opacity" | "saturate"
            | "sepia") => {
                let number = match arguments[..] {
                    [item] => values.number(item),
                    _ => Some((1.0, Unit::Number)),
                };
                let Some((value, unit)) = number else {
                    return function(name, arguments);
                };
                let value = if unit == Unit::Percent {
                    value / 100.0
                } else {
                    value
                };
                let bounded = matches!(own, "grayscale" | "invert" | "opacity" | "sepia");
                let value = if bounded {
                    value.clamp(0.0, 1.0)
                } else {
                    value
                };
                values.numeric(value, Unit::Number)
            }
            _ => return function(name, arguments),
        };
        function(name, vec![one])
    })
}

/// css-easing-2 §2.3.1: the keywords of one step.
fn step(item: Item, values: &mut Values) -> Vec<Item> {
    let word = match item {
        Item::Keyword(word) => name_of(word),
        _ => "",
    };
    let one = values.numeric(1.0, Unit::Integer);
    match word {
        "step-end" => function(named("steps"), vec![one]),
        "step-start" => function(
            named("steps"),
            vec![one, Item::Comma, Item::Keyword(kw::START)],
        ),
        _ => vec![item],
    }
}

/// css-text-decor-4 §3.1: the shape is written, and `open` where the mark is not filled.
fn marks(items: Vec<Item>) -> Vec<Item> {
    let filled = Item::Keyword(named("filled"));
    let open = Item::Keyword(named("open"));
    let mut items: Vec<Item> = items.into_iter().filter(|item| *item != filled).collect();
    if items.is_empty() || items == [open] {
        items.push(Item::Keyword(named("dot")));
    }
    items
}

/// css-transforms-2 §5.1: a turn about the axis that looks at the reader is an angle alone.
fn turn(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    let number = |at: usize| items.get(at).and_then(|item| values.number(*item));
    let axis = [number(0), number(1), number(2)].map(|n| n.map(|(value, _)| value));
    match (axis, items.len()) {
        ([Some(0.0), Some(0.0), Some(z)], 4) if z > 0.0 => vec![items[3]],
        // One around an axis is that one's, the other way round where it points back.
        ([Some(x), Some(y), Some(z)], 4)
            if [x, y, z].iter().filter(|side| **side != 0.0).count() == 1 =>
        {
            let back = if x + y + z < 0.0 { -1.0 } else { 1.0 };
            let Some((angle, unit)) = values.number(items[3]) else {
                return items;
            };
            let angle = values.numeric(angle * back, unit);
            match (x, y) {
                (0.0, 0.0) => vec![angle],
                (0.0, _) => vec![Item::Keyword(kw::Y), angle],
                _ => vec![Item::Keyword(kw::X), angle],
            }
        }
        _ => items,
    }
}

fn named(name: &str) -> Keyword {
    let word = Grammar::get().keywords.find(name);
    word.expect("it is in a syntax")
}

fn name_of(word: Keyword) -> &'static str {
    Grammar::get().keywords.name(word)
}

/// css-content-3 §2: strings beside each other are one, but behind the slash, where they are a text of their own.
fn strings(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    let mut to: Vec<Item> = Vec::new();
    // The string that is the last value so far.
    let mut last: Option<u32> = None;
    let mut at = 0;
    while at < items.len() {
        let end = behind(&items, at);
        match (last, items[at]) {
            (Some(a), Item::String(b)) => {
                let units = values.texts[a as usize]
                    .units()
                    .chain(values.texts[b as usize].units());
                let text = renderer_base::Text::from_units(&units.collect::<Vec<_>>());
                let text = values.text(text);
                *to.last_mut().expect("it was put there") = Item::String(text);
                last = Some(text);
            }
            (_, item) => {
                last = match item {
                    Item::String(text) => Some(text),
                    _ => None,
                };
                to.extend(&items[at..end]);
            }
        }
        at = end;
    }
    to
}

/// css-align-3 §4: `flex-start` has the name of the flow's side.
fn aligned(item: Item) -> Item {
    match item {
        Item::Keyword(word) => match name_of(word) {
            "flex-start" => Item::Keyword(named("flow-start")),
            "flex-end" => Item::Keyword(named("flow-end")),
            _ => item,
        },
        item => item,
    }
}

/// css-fonts-4 §2.1.1: a family whose name is one identifier needs no quotes, but one that a generic family has.
fn families(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    const GENERIC: [&str; 8] = [
        "serif",
        "sans-serif",
        "cursive",
        "fantasy",
        "monospace",
        "system-ui",
        "math",
        "default",
    ];
    let plain = |item: &Item| {
        let Item::String(text) = *item else {
            return None;
        };
        let text = &values.texts[text as usize];
        let units: Vec<u16> = text.units().collect();
        let lower = text.to_string().to_ascii_lowercase();
        let begins = match units[..] {
            [0x2D, second, ..] => second != 0x2D && crate::unit::is_ident_start(second),
            [first, ..] => crate::unit::is_ident_start(first),
            [] => false,
        };
        let is = begins
            && units.iter().all(|unit| crate::unit::is_ident(*unit))
            && !GENERIC.contains(&lower.as_str())
            && keywords::wide(&lower).is_none();
        is.then(|| text.clone())
    };
    let plain: Vec<_> = items.iter().map(plain).collect();
    let put = items
        .into_iter()
        .zip(plain)
        .map(|(item, plain)| match plain {
            Some(text) => Item::Tokens(values.text(text)),
            None => item,
        });
    put.collect()
}

/// css-fonts-4 §6.12 and §7.2: each tag once, the last one's value, in the order of the tags.
fn settings(items: Vec<Item>, values: &Values) -> Vec<Item> {
    let tag = |setting: &[Item]| match setting.first() {
        Some(Item::String(text)) => values.texts[*text as usize].to_string(),
        _ => String::new(),
    };
    let mut all: Vec<&[Item]> = Vec::new();
    for setting in items.split(|item| *item == Item::Comma) {
        all.retain(|other| tag(other) != tag(setting));
        all.push(setting);
    }
    all.sort_by_key(|setting| tag(setting));
    all.join(&Item::Comma)
}

/// css-backgrounds-3 §6.1: each shadow with its colour first, as many lengths as there can be, and `inset` last.
fn shadows(items: Vec<Item>, values: &mut Values, lengths: usize) -> Vec<Item> {
    let mut to = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let mut color = vec![Item::Keyword(kw::CURRENTCOLOR)];
        let (mut sizes, mut inset) = (Vec::new(), None);
        while at < items.len() && items[at] != Item::Comma {
            let end = behind(&items, at);
            match items[at] {
                Item::Numeric(..) | Item::Wide(..) | Item::Calc(_) => {
                    sizes.extend(&items[at..end]);
                }
                Item::Keyword(word) if name_of(word) == "inset" => inset = Some(items[at]),
                _ => color = items[at..end].to_vec(),
            }
            at = end;
        }
        while sizes.len() < lengths {
            sizes.push(values.numeric(0.0, Unit::Px));
        }
        if at < items.len() {
            at += 1;
        }
        if !to.is_empty() {
            to.push(Item::Comma);
        }
        to.extend(color);
        to.extend(sizes);
        to.extend(inset);
    }
    to
}

fn is_place(name: &str) -> bool {
    matches!(
        name,
        "background-position-x"
            | "background-position-y"
            | "-webkit-mask-position-x"
            | "-webkit-mask-position-y"
            | "object-position"
            | "offset-position"
            | "offset-anchor"
            | "perspective-origin"
            | "transform-origin"
            | "-webkit-perspective-origin-x"
            | "-webkit-perspective-origin-y"
            | "-webkit-transform-origin-x"
            | "-webkit-transform-origin-y"
    )
}

/// css-values-4 §8.3: each side as a share of what is left, and a distance from the right or from below as one from the left or above.
fn places(name: &str, items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    let one_axis = name.ends_with("-x") || name.ends_with("-y");
    let mut to = Vec::new();
    for (i, layer) in items.split(|item| *item == Item::Comma).enumerate() {
        if i > 0 {
            to.push(Item::Comma);
        }
        // The horizontal place, the vertical one, and what stands behind them.
        let (mut across, mut down, mut rest) = (None, None, Vec::new());
        let mut at = 0;
        while at < layer.len() {
            let end = behind(layer, at);
            let word = match layer[at] {
                Item::Keyword(word) => name_of(word),
                _ => "",
            };
            let distance = layer
                .get(end)
                .filter(|item| !matches!(item, Item::Keyword(_)));
            let distance = distance.map(|_| behind(layer, end));
            // Two sides with a distance behind each, or behind the only one.
            let is_pair = |end: usize| {
                one_axis || matches!(layer[..], [Item::Keyword(_), ..]) && layer.len() > end
            };
            let mut share = |share: f64| vec![values.numeric(share, Unit::Percent)];
            let (axis, place, next) = match (word, distance) {
                ("left" | "top", Some(next)) if is_pair(next) || at > 0 => {
                    (word == "top", layer[end..next].to_vec(), next)
                }
                ("right" | "bottom", Some(next)) if is_pair(next) || at > 0 => (
                    word == "bottom",
                    from_behind(&layer[end..next], values),
                    next,
                ),
                ("left" | "top", _) => (word == "top", share(0.0), end),
                ("right" | "bottom", _) => (word == "bottom", share(100.0), end),
                ("center", _) => (across.is_some(), share(50.0), end),
                _ => (across.is_some(), layer[at..end].to_vec(), end),
            };
            match (axis, &across, &down) {
                (_, Some(_), Some(_)) => rest.extend(place),
                (false, None, _) => across = Some(place),
                // `center left`: the first was the vertical one.
                (false, Some(_), None) => down = across.replace(place),
                _ => down = Some(place),
            }
            at = next;
        }
        to.extend(across.into_iter().flatten());
        to.extend(down.into_iter().flatten());
        to.extend(rest);
    }
    to
}

/// A distance from the other end.
fn from_behind(distance: &[Item], values: &mut Values) -> Vec<Item> {
    match distance {
        [item] => match values.number(*item) {
            Some((value, Unit::Percent)) => vec![values.numeric(100.0 - value, Unit::Percent)],
            Some((0.0, _)) => vec![values.numeric(100.0, Unit::Percent)],
            Some((value, unit)) => {
                let (whole, less) = (
                    values.numeric(100.0, Unit::Percent),
                    values.numeric(-value, unit),
                );
                vec![Item::Calc(3), Item::Sum(2), whole, less]
            }
            None => vec![*item],
        },
        [Item::Calc(_), Item::Sum(2), share, length] => {
            let (Some((share, _)), Some((length, unit))) =
                (values.number(*share), values.number(*length))
            else {
                return distance.to_vec();
            };
            let (share, less) = (
                values.numeric(100.0 - share, Unit::Percent),
                values.numeric(-length, unit),
            );
            vec![Item::Calc(3), Item::Sum(2), share, less]
        }
        other => other.to_vec(),
    }
}

/// SVG 2 §9.3 The path in coordinates of its own: every command in capitals.
fn path(items: Vec<Item>, values: &mut Values) -> Vec<Item> {
    let put = items.into_iter().map(|item| match item {
        Item::String(text) => {
            let units: Vec<u16> = values.texts[text as usize].units().collect();
            match crate::svg_path::parse(&units) {
                Some(segments) => {
                    let path = crate::svg_path::write(&crate::svg_path::absolute(&segments));
                    Item::String(values.text(renderer_base::Text::from(path.as_str())))
                }
                None => item,
            }
        }
        item => item,
    });
    put.collect()
}

/// What a keyword alone comes to that stands for another value, if the longhand has such.
fn word(
    name: &str,
    own: Keyword,
    values: &mut Values,
    (size, zoom): (f64, f64),
) -> Option<Vec<Item>> {
    let word = name_of(own);
    let corner = |values: &mut Values, curve: Item| {
        let call = Grammar::get().keywords.find("superellipse");
        values.items = vec![Item::Function(call.expect("it is in a syntax"), 1), curve];
        Some(values.items.clone())
    };
    match (name, word) {
        // Chrome 159 has these widths by the size of the font: a 48th of it for each pixel.
        ("-webkit-text-stroke-width", "thin" | "medium" | "thick") => {
            let count = match word {
                "thin" => 1.0,
                "medium" => 3.0,
                _ => 5.0,
            };
            Some(vec![values.numeric(size / 48.0 * count, Unit::Px)])
        }
        ("animation-timing-function" | "transition-timing-function", _) => {
            Some(step(Item::Keyword(own), values))
        }
        ("overflow-x" | "overflow-y", "overlay") => Some(vec![Item::Keyword(named("auto"))]),
        ("display", "-webkit-flex") => Some(vec![Item::Keyword(named("flex"))]),
        ("display", "-webkit-inline-flex") => Some(vec![Item::Keyword(named("inline-flex"))]),
        ("text-size-adjust", "none") => Some(vec![values.numeric(100.0, Unit::Percent)]),
        ("app-region", "none") => Some(vec![Item::Keyword(named("no-drag"))]),
        ("baseline-shift", "baseline") => Some(vec![values.numeric(0.0, Unit::Px)]),
        ("zoom", "normal") => Some(vec![values.numeric(1.0, Unit::Number)]),
        ("text-emphasis-style", "filled" | "open") => Some(marks(vec![Item::Keyword(own)])),
        ("writing-mode", "tb-rl" | "tb") => Some(vec![Item::Keyword(named("vertical-rl"))]),
        ("writing-mode", "lr" | "lr-tb" | "rl" | "rl-tb") => {
            Some(vec![Item::Keyword(named("horizontal-tb"))])
        }
        // css-backgrounds-3 §3.3.
        (_, "thin" | "medium" | "thick") if name != "scrollbar-width" => {
            let width = match word {
                "thin" => 1.0,
                "medium" => 3.0,
                _ => 5.0,
            };
            let width = values.numeric(width, Unit::Px);
            Some(vec![snapped(width, values, zoom)])
        }
        // css-borders-4 §3.7 <corner-shape-value>.
        (_, "square") if name.starts_with("corner-") => corner(values, Item::Keyword(kw::INFINITY)),
        (_, "notch") if name.starts_with("corner-") => {
            corner(values, Item::Keyword(kw::MINUS_INFINITY))
        }
        (_, "round" | "scoop" | "bevel" | "squircle") if name.starts_with("corner-") => {
            let curve = match word {
                "round" => 1.0,
                "scoop" => -1.0,
                "bevel" => 0.0,
                _ => 2.0,
            };
            let curve = values.numeric(curve, Unit::Number);
            corner(values, curve)
        }
        ("word-spacing", "normal") => Some(vec![values.numeric(0.0, Unit::Px)]),
        ("font-stretch", _) => {
            let share = match word {
                "ultra-condensed" => 50.0,
                "extra-condensed" => 62.5,
                "condensed" => 75.0,
                "semi-condensed" => 87.5,
                "normal" => 100.0,
                "semi-expanded" => 112.5,
                "expanded" => 125.0,
                "extra-expanded" => 150.0,
                "ultra-expanded" => 200.0,
                _ => return None,
            };
            Some(vec![values.numeric(share, Unit::Percent)])
        }
        (
            _,
            "-webkit-fill-available"
            | "-webkit-min-content"
            | "-webkit-max-content"
            | "-webkit-fit-content",
        ) => {
            let plain = match word {
                "-webkit-fill-available" => "stretch",
                word => &word["-webkit-".len()..],
            };
            let plain = Grammar::get().keywords.find(plain);
            Some(vec![Item::Keyword(plain.expect("it is in a syntax"))])
        }
        _ if name.starts_with("align-") || name.starts_with("justify-") => {
            Some(vec![aligned(Item::Keyword(own))])
        }
        _ if is_place(name) => {
            let items = places(name, vec![Item::Keyword(own)], values);
            Some(items)
        }
        _ => None,
    }
}

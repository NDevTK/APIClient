//! css-values-4 §3 Combining Values: Interpolation, Addition, and Accumulation: the value between two computed ones of a property.
//!
//! Two values that are built alike, the same words and functions in the same places, are gone through together and each number, length
//! and colour is mixed with its like. What a property says beside that stands at its name.
//!
//! Residual. Not covered: `path()` and `font-palette`, which turn at the middle; `inset()` beside one with corners and `circle()` beside
//! one with a place; the shares in transforms that are matched by their matrices, which are of nothing; and an opacity or a colour that is
//! beyond its range before another is put to it, which ends there. The next diffs build: the segments of paths, each shape with all its
//! parts, a matrix that waits for the box, and a value that is brought within its range last. Absence shows as: a drawing whose shape jumps.

use crate::color::is_of_colors;
use crate::color_space;
use crate::compute::{Computing, Context, Environment};
use crate::grammar::Grammar;
use crate::keywords::{Keyword, kw};
use crate::matrix_mix;
use crate::numeric::{Measure, Unit};
use crate::properties::LONGHANDS;
use crate::style::Computed;
use crate::transform::{Argument, Matrix, arguments};
use crate::value::{Item, Values};
use crate::value_text::behind;

/// Those whose value no animation changes, as Chrome 159 has them.
const FIXED: &[&str] = &[
    "animation-*",
    "transition-*",
    "scroll-timeline-*",
    "timeline-*",
    "view-timeline-*",
    "contain",
    "container-name",
    "container-type",
    "direction",
    "interpolate-size",
    "text-combine-upright",
    "text-orientation",
    "unicode-bidi",
    "will-change",
    "writing-mode",
];

/// css-animations-1 §3 and Web Animations §5.3.2: whether an animation may be of the property.
pub fn is_animatable(name: &str) -> bool {
    let is = |row: &&str| match row.strip_suffix('*') {
        Some(begins) => name.starts_with(begins),
        None => name == *row,
    };
    !FIXED.iter().any(is)
}

/// A value that is put together of two others.
struct Mixing<'a> {
    from: &'a Values,
    to: &'a Values,
    /// How far it is from the one to the other, which a curve may go beyond, or none where the two are put together.
    share: Option<f64>,
    /// What does nothing where numbers are put together: css-values-4 §3.3 "accumulation for one-based values".
    base: f64,
    /// It is of a custom property, whose whole numbers Chrome 159 rounds away from 0 at a half.
    is_custom: bool,
    out: Values,
}

/// How two values are put together: Web Animations §5.4.4 Effect composition.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Way {
    /// So far from the one to the other.
    Share(f64),
    /// The second is put to the first.
    Add,
    Accumulate,
}

/// Between two values of a type that a syntax string names, or none where they have no such way.
pub(crate) fn typed(
    name: &str,
    [from, to]: [&Computed; 2],
    way: Way,
    current: &Computed,
) -> Option<Computed> {
    let is_list = name.starts_with("transform-");
    if matches!(name, "custom-ident" | "image" | "string" | "url") {
        return None;
    }
    if is_list && matches!(way, Way::Add) {
        return Some(joined(from, to, false));
    }
    let known = [from, to].map(|of| known(of, current));
    let [from, to] = known.each_ref().map(|of| of.as_ref());
    let mut mixing = Mixing {
        from: from.values(),
        to: to.values(),
        share: match way {
            Way::Share(share) => Some(share),
            _ => None,
        },
        base: 0.0,
        is_custom: true,
        out: Values::default(),
    };
    let items = match is_list {
        true => mixing.transforms(from, to),
        false => mixing.alike(from.items(), to.items()),
    }?;
    mixing.out.items = items;
    Some(Computed::of(mixing.out))
}

/// What numbers and calculations come to, by the unit: a length and percentages of one may stand beside each other.
#[derive(Clone, Copy, Default)]
struct Sum {
    pixels: f64,
    percent: Option<f64>,
}

type Items<'a> = &'a [Item];

fn function<'a>(items: Items<'a>) -> Option<(Keyword, Items<'a>)> {
    match items.split_first()? {
        (Item::Function(name, _), own) => Some((*name, own)),
        _ => None,
    }
}

/// The operands of a list of functions, or none for `none`.
fn operands(items: Items<'_>) -> Vec<Items<'_>> {
    let (mut all, mut at) = (Vec::new(), 0);
    while at < items.len() {
        let end = behind(items, at);
        all.push(&items[at..end]);
        at = end;
    }
    if all == [&[Item::Keyword(kw::NONE)][..]] {
        all.clear();
    }
    all
}

fn layers(items: Items<'_>) -> Vec<Items<'_>> {
    if items == [Item::Keyword(kw::NONE)] {
        return Vec::new();
    }
    let (mut all, mut from, mut at) = (Vec::new(), 0, 0);
    while at < items.len() {
        if items[at] == Item::Comma {
            all.push(&items[from..at]);
            from = at + 1;
        }
        at = behind(items, at);
    }
    all.push(&items[from..]);
    all
}

fn sum_of(values: &Values, items: Items<'_>) -> Option<Sum> {
    let mut sum = Sum::default();
    let parts = match items {
        [Item::Calc(_), Item::Sum(_), parts @ ..] => parts,
        [_] => items,
        _ => return None,
    };
    for item in parts {
        match values.number(*item)? {
            (of, Unit::Px) => sum.pixels += of,
            (of, Unit::Percent) => *sum.percent.get_or_insert(0.0) += of,
            _ => return None,
        }
    }
    Some(sum)
}

fn is_color(items: Items<'_>) -> bool {
    match items {
        [Item::Color(_)] => true,
        [Item::Function(name, _), ..] => {
            is_of_colors(*name)
                || matches!(
                    *name,
                    kw::COLOR | kw::LAB | kw::LCH | kw::OKLAB | kw::OKLCH | kw::HSL | kw::HWB
                )
        }
        _ => false,
    }
}

fn is_length(items: Items<'_>) -> bool {
    match items.first() {
        Some(Item::Calc(_)) => true,
        Some(Item::Function(name, _)) => (kw::MIN..=kw::ANCHOR_SIZE).contains(name),
        _ => false,
    }
}

impl Mixing<'_> {
    fn number(&self, from: f64, to: f64) -> f64 {
        match self.share {
            Some(_) if from == to => from,
            Some(share) => from * (1.0 - share) + to * share,
            None => from + to - self.base,
        }
    }

    fn sum(&mut self, sum: Sum) -> Vec<Item> {
        let mut parts = Vec::new();
        if let Some(percent) = sum.percent {
            parts.push(self.out.numeric(percent, Unit::Percent));
        }
        if sum.percent.is_none() || sum.pixels != 0.0 {
            parts.push(self.out.numeric(sum.pixels, Unit::Px));
        }
        if parts.len() > 1 {
            parts.splice(0..0, [Item::Calc(3), Item::Sum(2)]);
        }
        parts
    }

    /// Between two numbers, or calculations of lengths.
    fn numbers(&mut self, from: Items<'_>, to: Items<'_>) -> Option<Vec<Item>> {
        if let ([from], [to]) = (from, to) {
            let (from, unit) = self.from.number(*from)?;
            let (to, other) = self.to.number(*to)?;
            let mixed = self.number(from, to);
            if unit == Unit::Integer && other == Unit::Integer {
                let whole = match self.is_custom {
                    true => mixed.round(),
                    false => (mixed + 0.5).floor(),
                };
                return Some(vec![self.out.numeric(whole, unit)]);
            }
            let is_number = |unit: Unit| unit.measure() == Measure::Number;
            if unit == other || is_number(unit) && is_number(other) {
                return Some(vec![self.out.numeric(mixed, unit.max(other))]);
            }
        }
        if let (Some(from), Some(to)) = (sum_of(self.from, from), sum_of(self.to, to)) {
            let percent = match (from.percent, to.percent) {
                (None, None) => None,
                (from, to) => Some(self.number(from.unwrap_or_default(), to.unwrap_or_default())),
            };
            let pixels = self.number(from.pixels, to.pixels);
            return Some(self.sum(Sum { pixels, percent }));
        }
        let is_pure = |values: &Values, items: Items<'_>| match items {
            [item] => values
                .number(*item)
                .is_some_and(|of| of.1.measure() == Measure::Number),
            _ => false,
        };
        // A number and a length are not of one type.
        if is_pure(self.from, from) != is_pure(self.to, to) {
            return None;
        }
        // §10.10: what waits for the box is mixed when it comes.
        let mut values = Values::default();
        let mut items = vec![Item::Calc(0), Item::Sum(2)];
        for (of, own, share) in [
            (self.from, from, self.share.map_or(1.0, |share| 1.0 - share)),
            (self.to, to, self.share.unwrap_or(1.0)),
        ] {
            items.push(Item::Product(2));
            items.push(values.numeric(share, Unit::Number));
            let own = values.copy(of, own);
            items.extend(own);
        }
        items[0] = Item::Calc(items.len() as u32 - 1);
        let environment = Environment::default();
        let context = Context::outside(&environment);
        let mut computing = Computing {
            context: &context,
            from: &values,
            to: std::mem::take(&mut self.out),
            current: None,
            is_invalid: false,
            base: None,
        };
        let items = computing.of_a_type(&items);
        self.out = computing.to;
        Some(items)
    }

    /// css-color-4 §13 Color Interpolation: two of the old forms are mixed in sRGB with whole channels, as Chrome 159 does it.
    fn colors(&mut self, from: Items<'_>, to: Items<'_>) -> Option<Vec<Item>> {
        if let ([Item::Color(from)], [Item::Color(to)]) = (from, to) {
            let alpha = |color: &[u8; 4]| f64::from(color[3]) / 255.0;
            let (own, other) = (alpha(from), alpha(to));
            let whole = self.number(own, other).clamp(0.0, 1.0);
            let channel = |at: usize| {
                if whole == 0.0 {
                    return 0;
                }
                let sides = (f64::from(from[at]) * own, f64::from(to[at]) * other);
                (self.number(sides.0, sides.1) / whole)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            let color = [channel(0), channel(1), channel(2)];
            let alpha = (whole * 255.0).round() as u8;
            return Some(vec![Item::Color([color[0], color[1], color[2], alpha])]);
        }
        let share = self.share?;
        let from = self.out.copy(self.from, from);
        let to = self.out.copy(self.to, to);
        color_space::between(&from, &to, share as f32, &mut self.out)
    }

    /// Between two rows of items that are built alike.
    fn alike(&mut self, from: Items<'_>, to: Items<'_>) -> Option<Vec<Item>> {
        let mut items: Vec<Item> = Vec::new();
        // The functions that are open: where they end in `from`, and their places here.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let (mut at, mut other) = (0, 0);
        loop {
            while let Some((_, place)) = open.pop_if(|(end, _)| *end == at) {
                let count = (items.len() - place - 1) as u32;
                if let Item::Function(_, len) | Item::Names(len) = &mut items[place] {
                    *len = count;
                }
            }
            let (Some(a), Some(b)) = (from.get(at), to.get(other)) else {
                let is_done = at == from.len() && other == to.len();
                return is_done.then_some(items);
            };
            let (end, other_end) = (behind(from, at), behind(to, other));
            let (own, its) = (&from[at..end], &to[other..other_end]);
            let is_number = |values: &Values, own: Items<'_>| {
                is_length(own) || own.len() == 1 && values.number(own[0]).is_some()
            };
            let mixed = if is_color(own) && is_color(its) {
                Some(self.colors(own, its)?)
            } else if is_number(self.from, own) && is_number(self.to, its) {
                Some(self.numbers(own, its)?)
            } else {
                None
            };
            if let Some(mixed) = mixed {
                items.extend(mixed);
                (at, other) = (end, other_end);
                continue;
            }
            match (*a, *b) {
                (Item::Function(a, _), Item::Function(b, _)) if a == b => {
                    open.push((end, items.len()));
                    items.push(Item::Function(a, 0));
                }
                (Item::Names(_), Item::Names(_)) => {
                    open.push((end, items.len()));
                    items.push(Item::Names(0));
                }
                (Item::String(a), Item::String(b)) | (Item::Url(a), Item::Url(b))
                    if self.from.texts[a as usize] == self.to.texts[b as usize] =>
                {
                    let same = self.out.copy(self.from, own);
                    items.extend(same);
                }
                (a, b)
                    if a == b && !matches!(a, Item::String(_) | Item::Url(_) | Item::Tokens(_)) =>
                {
                    items.push(a);
                }
                _ => return None,
            }
            (at, other) = (at + 1, other + 1);
        }
    }

    /// Web Animations §5.2.2 "repeatable list": each is repeated until both have as many.
    fn repeated(&mut self, from: Items<'_>, to: Items<'_>, is_layers: bool) -> Option<Vec<Item>> {
        let parts = |items| {
            if is_layers {
                layers(items)
            } else {
                operands(items)
                    .into_iter()
                    .filter(|part| *part != [Item::Comma])
                    .collect()
            }
        };
        let (from, to) = (parts(from), parts(to));
        if from.is_empty() || to.is_empty() {
            return None;
        }
        let count = from.len() / gcd(from.len(), to.len()) * to.len();
        let mut items = Vec::new();
        for (from, to) in from.iter().cycle().zip(to.iter().cycle()).take(count) {
            if !items.is_empty() {
                items.push(Item::Comma);
            }
            items.extend(self.alike(from, to)?);
        }
        Some(items)
    }

    /// css-backgrounds-3 §4.6 and css-text-decor-3 §4: shadows, the shorter list with some that are not seen behind it.
    fn shadows(&mut self, from: Items<'_>, to: Items<'_>) -> Option<Vec<Item>> {
        let (from, to) = (layers(from), layers(to));
        let mut items = Vec::new();
        for at in 0..from.len().max(to.len()) {
            if at > 0 {
                items.push(Item::Comma);
            }
            let (own, its) = (from.get(at).copied(), to.get(at).copied());
            let like = own.or(its).expect("one of the two goes so far");
            let clear: Vec<Item> = operands(like)
                .into_iter()
                .flat_map(|part| match part {
                    [Item::Keyword(word)] if *word != kw::CURRENTCOLOR => {
                        vec![Item::Keyword(*word)]
                    }
                    part if is_color(part) || part == [Item::Keyword(kw::CURRENTCOLOR)] => {
                        vec![Item::Color([0; 4])]
                    }
                    _ => vec![Item::Numeric(Unit::Px, 0, 0)],
                })
                .collect();
            let mut mixed = self.alike(own.unwrap_or(&clear), its.unwrap_or(&clear))?;
            // The third length is the blur, which is not below nothing.
            let mut lengths = mixed
                .iter_mut()
                .filter(|item| matches!(item, Item::Numeric(..) | Item::Wide(..)));
            if let Some(blur) = lengths.nth(2)
                && self.out.number(*blur).is_some_and(|(blur, _)| blur < 0.0)
            {
                *blur = Item::Numeric(Unit::Px, 0, 0);
            }
            items.extend(mixed);
        }
        Some(items)
    }

    /// filter-effects-1 §12 Interpolation of filters: the shorter list with functions behind it that do nothing.
    fn filters(&mut self, from: Items<'_>, to: Items<'_>) -> Option<Vec<Item>> {
        let (from, to) = (operands(from), operands(to));
        let mut items = Vec::new();
        for at in 0..from.len().max(to.len()) {
            let (own, its) = (from.get(at).copied(), to.get(at).copied());
            let (name, like) = function(own.or(its).expect("one of the two goes so far"))?;
            let nothing = |unit: Unit| match name_of(name) {
                "brightness" | "contrast" | "opacity" | "saturate" => {
                    Item::Numeric(unit, 0, if unit == Unit::Percent { 100 } else { 1 })
                }
                _ => Item::Numeric(unit, 0, 0),
            };
            let none = operands(like).into_iter().map(|part| match part {
                part if is_color(part) => Item::Color([0; 4]),
                [part] => {
                    let of = if own.is_some() { self.from } else { self.to };
                    nothing(of.number(*part).map_or(Unit::Px, |of| of.1))
                }
                _ => Item::Numeric(Unit::Px, 0, 0),
            });
            let mut none: Vec<Item> = none.collect();
            none.insert(0, Item::Function(name, none.len() as u32));
            let is_whole =
                ["brightness", "contrast", "opacity", "saturate"].contains(&name_of(name));
            self.base = if is_whole { 1.0 } else { 0.0 };
            let mixed = self.alike(own.unwrap_or(&none), its.unwrap_or(&none));
            self.base = 0.0;
            items.extend(mixed?);
        }
        Some(items)
    }

    fn put(&mut self, name: Keyword, numbers: impl IntoIterator<Item = Vec<Item>>) -> Vec<Item> {
        let mut items = vec![Item::Function(name, 0)];
        for (at, number) in numbers.into_iter().enumerate() {
            if at > 0 {
                items.push(Item::Comma);
            }
            items.extend(number);
        }
        items[0] = Item::Function(name, items.len() as u32 - 1);
        items
    }
}

fn name_of(keyword: Keyword) -> &'static str {
    Grammar::get().keywords.name(keyword)
}

fn keyword(name: &str) -> Keyword {
    let word = Grammar::get().keywords.find(name);
    word.expect("it is in a syntax")
}

/// A transform function as its primitive: css-transforms-2 §12 Transform function primitives and derivatives.
#[derive(Clone, Debug)]
enum Primitive<'a> {
    /// Along x, y and z; none for nothing.
    Shift([Option<(&'a Values, Items<'a>)>; 3]),
    Scale([f64; 3]),
    Turn([f64; 3], f64),
    /// `skewX()` or `skewY()`, by the axis, and `skew()`.
    Slant(usize, f64),
    Slants([f64; 2]),
    /// One over the distance.
    Perspective(f64),
    Matrix(Matrix),
}

impl<'a> Primitive<'a> {
    fn of(values: &'a Values, operand: Items<'a>) -> Option<Primitive<'a>> {
        let (name, own) = function(operand)?;
        let parts: Vec<Items<'a>> = operands(own);
        let parts: Vec<Items<'a>> = parts
            .into_iter()
            .filter(|of| *of != [Item::Comma])
            .collect();
        let numbers: Vec<f64> = arguments(values, own)
            .iter()
            .map(Argument::number)
            .collect();
        let number = |at: usize, none: f64| numbers.get(at).copied().unwrap_or(none);
        let part = |at: usize| parts.get(at).map(|part| (values, *part));
        Some(match name_of(name) {
            "translate" | "translate3d" => Primitive::Shift([part(0), part(1), part(2)]),
            "translateX" => Primitive::Shift([part(0), None, None]),
            "translateY" => Primitive::Shift([None, part(0), None]),
            "translateZ" => Primitive::Shift([None, None, part(0)]),
            "scale" | "scale3d" => {
                let x = number(0, 1.0);
                Primitive::Scale([x, number(1, x), number(2, 1.0)])
            }
            "scaleX" => Primitive::Scale([number(0, 1.0), 1.0, 1.0]),
            "scaleY" => Primitive::Scale([1.0, number(0, 1.0), 1.0]),
            "scaleZ" => Primitive::Scale([1.0, 1.0, number(0, 1.0)]),
            "rotate" | "rotateZ" => Primitive::Turn([0.0, 0.0, 1.0], number(0, 0.0)),
            "rotateX" => Primitive::Turn([1.0, 0.0, 0.0], number(0, 0.0)),
            "rotateY" => Primitive::Turn([0.0, 1.0, 0.0], number(0, 0.0)),
            "rotate3d" => {
                let axis = [number(0, 0.0), number(1, 0.0), number(2, 0.0)];
                Primitive::Turn(axis, number(3, 0.0))
            }
            "skewX" => Primitive::Slant(0, number(0, 0.0)),
            "skewY" => Primitive::Slant(1, number(0, 0.0)),
            "skew" => Primitive::Slants([number(0, 0.0), number(1, 0.0)]),
            "perspective" => Primitive::Perspective(match numbers.first() {
                Some(far) if *far != 0.0 => 1.0 / far.max(1.0),
                Some(_) if own != [Item::Keyword(kw::NONE)] => 1.0,
                _ => 0.0,
            }),
            name => Primitive::Matrix(Matrix::function(name, &arguments(values, own), [0.0; 2])),
        })
    }

    /// The identity transform function that matches it.
    fn nothing(&self) -> Primitive<'a> {
        match self {
            Primitive::Shift(_) => Primitive::Shift([None; 3]),
            Primitive::Scale(_) => Primitive::Scale([1.0; 3]),
            Primitive::Turn(axis, _) => Primitive::Turn(*axis, 0.0),
            Primitive::Slant(axis, _) => Primitive::Slant(*axis, 0.0),
            Primitive::Slants(_) => Primitive::Slants([0.0; 2]),
            Primitive::Perspective(_) => Primitive::Perspective(0.0),
            Primitive::Matrix(_) => Primitive::Matrix(Matrix::IDENTITY),
        }
    }
}

fn unit(axis: [f64; 3]) -> [f64; 3] {
    let long = axis.iter().map(|side| side * side).sum::<f64>().sqrt();
    axis.map(|side| if long == 0.0 { side } else { side / long })
}

/// The axis as long as one, for two turns around the same one or where one of them does not turn.
fn shared_axis(from: ([f64; 3], f64), to: ([f64; 3], f64)) -> Option<[f64; 3]> {
    let normal = |axis: [f64; 3]| {
        let long = axis.iter().map(|side| side * side).sum::<f64>().sqrt();
        (long != 0.0).then(|| axis.map(|side| side / long))
    };
    let (one, two) = (normal(from.0), normal(to.0));
    match (one.filter(|_| from.1 != 0.0), two.filter(|_| to.1 != 0.0)) {
        (Some(one), Some(two)) => {
            let near = one.iter().zip(two).all(|(a, b)| (a - b).abs() < 1e-6);
            near.then_some(one)
        }
        (Some(one), None) => Some(one),
        (None, Some(two)) => Some(two),
        (None, None) => Some(one.or(two).unwrap_or([0.0, 0.0, 1.0])),
    }
}

fn quaternion((axis, degrees): ([f64; 3], f64)) -> [f64; 4] {
    let long = axis.iter().map(|side| side * side).sum::<f64>().sqrt();
    let half = degrees.to_radians() / 2.0;
    let by = if long == 0.0 {
        0.0
    } else {
        math::sin(half) / long
    };
    [axis[0] * by, axis[1] * by, axis[2] * by, math::cos(half)]
}

impl Mixing<'_> {
    fn turned(&self, from: ([f64; 3], f64), to: ([f64; 3], f64)) -> ([f64; 3], f64) {
        if let Some(axis) = shared_axis(from, to) {
            return (axis, self.number(from.1, to.1));
        }
        match self.share {
            Some(0.0) => return (unit(from.0), from.1),
            Some(1.0) => return (unit(to.0), to.1),
            _ => {}
        }
        let (from, to) = (quaternion(from), quaternion(to));
        let [x, y, z, w] = match self.share {
            Some(share) => matrix_mix::turned(from, to, share),
            None => matrix_mix::both(from, to),
        };
        let long = (x * x + y * y + z * z).sqrt();
        let angle = 2.0 * math::acos(w.clamp(-1.0, 1.0)).to_degrees();
        match long < 1e-9 {
            true => ([0.0, 0.0, 1.0], 0.0),
            false => ([x, y, z].map(|side| side / long), angle),
        }
    }

    /// The function that both parts of a list are, or the primitive of theirs with two dimensions or with three, and its numbers.
    fn call(&mut self, names: [&'static str; 2], mut parts: Vec<Vec<Item>>) -> Vec<Item> {
        let [own, its] = names;
        let is_plane = |name: &str| !name.ends_with("3d") && !name.ends_with('Z');
        let name = match own {
            _ if own == its => own,
            _ if own.starts_with("rotate") => "rotate3d",
            _ => match (
                own.starts_with("translate"),
                names.into_iter().all(is_plane),
            ) {
                (true, true) => "translate",
                (true, false) => "translate3d",
                (false, true) => "scale",
                (false, false) => "scale3d",
            },
        };
        let axis = |at: usize| parts[at].clone();
        parts = match name {
            "translateX" | "scaleX" => vec![axis(0)],
            "translateY" | "scaleY" => vec![axis(1)],
            "translateZ" | "scaleZ" => vec![axis(2)],
            "rotate" | "rotateX" | "rotateY" | "rotateZ" => vec![axis(3)],
            "translate" if matches!(self.numbers_of(&parts[1]), Some(0.0)) => vec![axis(0)],
            "scale" if self.numbers_of(&parts[0]) == self.numbers_of(&parts[1]) => vec![axis(0)],
            "translate" | "scale" => vec![axis(0), axis(1)],
            "matrix" => [0, 1, 4, 5, 12, 13].map(axis).to_vec(),
            _ => parts,
        };
        self.put(keyword(&name.to_ascii_lowercase()), parts)
    }

    fn numbers_of(&self, part: &[Item]) -> Option<f64> {
        match part {
            [part] => self.out.number(*part).map(|of| of.0),
            _ => None,
        }
    }

    fn number_item(&mut self, number: f64, unit: Unit) -> Vec<Item> {
        vec![self.out.numeric(number, unit)]
    }

    fn primitive(
        &mut self,
        names: [&'static str; 2],
        from: &Primitive<'_>,
        to: &Primitive<'_>,
    ) -> Option<Vec<Item>> {
        Some(match (from, to) {
            (Primitive::Shift(from), Primitive::Shift(to)) => {
                let zero = [Item::Numeric(Unit::Px, 0, 0)];
                let mut parts = Vec::new();
                for (from, to) in from.iter().zip(to) {
                    let own = from.map_or(&zero[..], |of| of.1);
                    let its = to.map_or(&zero[..], |of| of.1);
                    parts.push(self.numbers(own, its)?);
                }
                self.call(names, parts)
            }
            (Primitive::Scale(from), Primitive::Scale(to)) => {
                self.base = 1.0;
                let numbers = [0, 1, 2].map(|i: usize| self.number(from[i], to[i]));
                self.base = 0.0;
                let numbers = numbers.map(|of| self.number_item(of, Unit::Number));
                self.call(names, numbers.to_vec())
            }
            (Primitive::Turn(from, by), Primitive::Turn(to, its)) => {
                let ([x, y, z], angle) = self.turned((*from, *by), (*to, *its));
                let axis = [x, y, z].map(|of| self.number_item(of, Unit::Number));
                let angle = self.number_item(angle, Unit::Deg);
                self.call(names, axis.into_iter().chain([angle]).collect())
            }
            (Primitive::Slant(axis, from), Primitive::Slant(other, to)) if axis == other => {
                let angle = self.number_item(self.number(*from, *to), Unit::Deg);
                self.put(keyword(["skewx", "skewy"][*axis]), [angle])
            }
            (Primitive::Slants(from), Primitive::Slants(to)) => {
                let angles = [0, 1].map(|i: usize| self.number(from[i], to[i]));
                let angles = angles.map(|of| self.number_item(of, Unit::Deg));
                self.put(keyword("skew"), angles)
            }
            (Primitive::Perspective(from), Primitive::Perspective(to)) => {
                let near = self.number(*from, *to);
                let far = match near > 0.0 {
                    true => self.number_item(1.0 / near, Unit::Px),
                    false => vec![Item::Keyword(kw::NONE)],
                };
                self.put(keyword("perspective"), [far])
            }
            (Primitive::Matrix(from), Primitive::Matrix(to)) => {
                let own = self.matrices(from, to)?;
                self.matrix(names, &own)
            }
            _ => return None,
        })
    }

    fn matrices(&self, from: &Matrix, to: &Matrix) -> Option<Matrix> {
        match self.share {
            Some(share) => matrix_mix::between(from, to, share),
            None => matrix_mix::accumulated(from, to),
        }
    }

    fn matrix(&mut self, names: [&'static str; 2], own: &Matrix) -> Vec<Item> {
        let numbers = own.0.concat();
        let numbers: Vec<_> = numbers
            .into_iter()
            .map(|of| self.number_item(of, Unit::Number))
            .collect();
        self.call(names, numbers)
    }

    /// css-transforms-1 §9 Interpolation of Transforms.
    fn transforms(&mut self, from: &Computed, to: &Computed) -> Option<Vec<Item>> {
        fn all(of: &Computed) -> Option<Vec<Primitive<'_>>> {
            let parts = operands(of.items()).into_iter();
            parts.map(|part| Primitive::of(of.values(), part)).collect()
        }
        let (own, its) = (all(from)?, all(to)?);
        let called = |of: &Computed| -> Vec<&'static str> {
            let parts = operands(of.items()).into_iter();
            parts
                .filter_map(|part| Some(name_of(function(part)?.0)))
                .collect()
        };
        let (names, others) = (called(from), called(to));
        let mut items = Vec::new();
        for at in 0..own.len().max(its.len()) {
            let nothing = own.get(at).or(its.get(at)).map(Primitive::nothing);
            let nothing = nothing.expect("one of the two goes so far");
            let pair = (
                own.get(at).unwrap_or(&nothing),
                its.get(at).unwrap_or(&nothing),
            );
            let (name, other) = (names.get(at), others.get(at));
            let both = [name, other].map(|name| {
                *name
                    .or(names.get(at))
                    .or(others.get(at))
                    .expect("one goes so far")
            });
            if let Some(mixed) = self.primitive(both, pair.0, pair.1) {
                items.extend(mixed);
                continue;
            }
            // What is left of both goes by its matrix.
            let rest = |of: &Computed| {
                let parts = operands(of.items());
                let rest = parts.get(at..).unwrap_or_default().concat();
                Matrix::of_items(of.values(), &rest, [0.0; 2]).unwrap_or(Matrix::IDENTITY)
            };
            let mixed = match self.share {
                Some(0.0) => rest(from),
                Some(1.0) => rest(to),
                _ => self.matrices(&rest(from), &rest(to))?,
            };
            items.extend(self.matrix(["matrix3d"; 2], &mixed));
            break;
        }
        Some(items)
    }

    /// Whether a part is this number, however it is held.
    fn is_same(&self, part: &[Item], number: Item) -> bool {
        matches!(part, [part] if self.out.number(*part) == self.out.number(number))
    }

    /// css-transforms-2 §5: `translate` and `scale` of one to three numbers, where `none` is one that does nothing.
    fn row(&mut self, from: Items<'_>, to: Items<'_>, is_scale: bool) -> Option<Vec<Item>> {
        let nothing = match is_scale {
            true => Item::Numeric(Unit::Number, 0, 1),
            false => Item::Numeric(Unit::Px, 0, 0),
        };
        let (from, to) = (operands(from), operands(to));
        let mut parts: Vec<Vec<Item>> = Vec::new();
        for at in 0..3 {
            let part = |of: &Vec<Items<'_>>| match (of.get(at), of.first()) {
                (Some(part), _) => part.to_vec(),
                (None, Some(first)) if is_scale && at == 1 => first.to_vec(),
                _ => vec![nothing],
            };
            self.base = if is_scale { 1.0 } else { 0.0 };
            let mixed = self.numbers(&part(&from), &part(&to));
            self.base = 0.0;
            parts.push(mixed?);
        }
        if self.is_same(&parts[2], nothing) {
            parts.pop();
            let is_one = match is_scale {
                true => {
                    matches!((&parts[0][..], &parts[1][..]), ([a], [b]) if self.out.number(*a) == self.out.number(*b))
                }
                false => self.is_same(&parts[1], nothing),
            };
            if is_one {
                parts.pop();
            }
        }
        Some(parts.concat())
    }

    /// `rotate`.
    fn rotation(&mut self, from: &Computed, to: &Computed) -> Option<Vec<Item>> {
        let turn = |of: &Computed| {
            let numbers = arguments(of.values(), of.items());
            let numbers = numbers.iter().filter(|of| !matches!(of, Argument::None));
            let numbers: Vec<f64> = numbers.map(Argument::number).collect();
            let named = of.items().iter().find_map(|item| match item {
                Item::Keyword(word) if *word != kw::NONE => Some(name_of(*word)),
                _ => None,
            });
            let axis = match (named, &numbers[..]) {
                (Some("x"), _) => [1.0, 0.0, 0.0],
                (Some("y"), _) => [0.0, 1.0, 0.0],
                (_, [x, y, z, _]) => [*x, *y, *z],
                _ => [0.0, 0.0, 1.0],
            };
            (axis, numbers.last().copied().unwrap_or_default())
        };
        let (axis, angle) = self.turned(turn(from), turn(to));
        let angle = self.out.numeric(angle, Unit::Deg);
        Some(match axis {
            [0.0, 0.0, 1.0] => vec![angle],
            [1.0, 0.0, 0.0] => vec![Item::Keyword(kw::X), angle],
            [0.0, 1.0, 0.0] => vec![Item::Keyword(kw::Y), angle],
            axis => {
                let axis = axis.map(|of| self.out.numeric(of, Unit::Number));
                vec![axis[0], axis[1], axis[2], angle]
            }
        })
    }

    /// css-sizing-4 §4.1: the ratio of the ratios goes evenly.
    fn ratios(&mut self, from: Items<'_>, to: Items<'_>) -> Option<Vec<Item>> {
        let auto = Item::Keyword(keyword("auto"));
        let begins = |items: Items<'_>| items.len() > 1 && items[0] == auto;
        if begins(from) != begins(to) {
            return None;
        }
        let ratio = |values: &Values, items: Items<'_>| match items {
            [width, Item::Slash, height] => {
                let (width, height) = (values.number(*width)?.0, values.number(*height)?.0);
                (width > 0.0 && height > 0.0).then(|| math::log(width / height))
            }
            _ => None,
        };
        self.share?;
        let first = usize::from(begins(from));
        let own = (
            ratio(self.from, &from[first..])?,
            ratio(self.to, &to[first..])?,
        );
        let mixed = math::exp(self.number(own.0, own.1));
        let one = Item::Numeric(Unit::Number, 0, 1);
        let mixed = [self.out.numeric(mixed, Unit::Number), Item::Slash, one];
        Some([&from[..first], &mixed[..]].concat())
    }
}

/// The value so far on the way from one computed value of a longhand to another, or none where there is no such way: `current` is what
/// `currentcolor` is.
pub fn between(
    property: u16,
    from: &Computed,
    to: &Computed,
    share: f64,
    current: &Computed,
) -> Option<Computed> {
    mixed(property, [from, to], Some(share), current)
}

fn mixed(
    property: u16,
    [from, to]: [&Computed; 2],
    share: Option<f64>,
    current: &Computed,
) -> Option<Computed> {
    let name = LONGHANDS[usize::from(property)].name;
    // Chrome 159 has no way between these, be they numbers.
    let begins = [
        "scroll-margin-",
        "scroll-padding-",
        "grid-row-",
        "grid-column-",
        "grid-auto-",
    ];
    if begins.iter().any(|begins| name.starts_with(begins)) || name == "initial-letter" {
        return None;
    }
    let known = [from, to].map(|of| known(of, current));
    let [from, to] = known.each_ref().map(|of| of.as_ref());
    let mut mixing = Mixing {
        from: from.values(),
        to: to.values(),
        share,
        base: 0.0,
        is_custom: false,
        out: Values::default(),
    };
    let (own, its) = (from.items(), to.items());
    let zero = [Item::Numeric(Unit::Px, 0, 0)];
    let normal = Item::Keyword(keyword("normal"));
    let mut items = match name {
        "transform" => mixing.transforms(from, to),
        "translate" => mixing.row(own, its, false),
        "scale" => mixing.row(own, its, true),
        "rotate" => mixing.rotation(from, to),
        "filter" | "backdrop-filter" => mixing.filters(own, its),
        "box-shadow" | "text-shadow" => mixing.shadows(own, its),
        "aspect-ratio" => mixing.ratios(own, its),
        "clip-path" | "shape-outside" | "offset-path" => {
            let mixed = mixing.alike(&sides(own, false), &sides(its, false));
            mixed.map(|items| sides(&items, true))
        }
        // The second radius is the first where there is one.
        _ if name.ends_with("-radius") => {
            let both = |items: Items<'_>| {
                let all = operands(items);
                let last = all.last().copied().unwrap_or_default();
                [all.first().copied().unwrap_or_default(), last].map(Vec::from)
            };
            let ([from, next], [to, last]) = (both(own), both(its));
            let first = mixing.numbers(&from, &to);
            let second = mixing.numbers(&next, &last);
            first.zip(second).map(|(first, second)| {
                if first == second {
                    first
                } else {
                    [first, second].concat()
                }
            })
        }
        // The third is a length that may be left out.
        "transform-origin" => {
            let whole = |items: Items<'_>| {
                let mut own = items.to_vec();
                if operands(items).len() == 2 {
                    own.extend(zero);
                }
                own
            };
            let is_flat = [own, its].map(|items| operands(items).len() < 3);
            // At an end that has none it is left out again.
            match (is_flat, share) {
                ([true, true], _) => mixing.alike(own, its),
                ([true, _], Some(0.0)) => Some(mixing.out.copy(from.values(), own)),
                ([_, true], Some(1.0)) => Some(mixing.out.copy(to.values(), its)),
                _ => mixing.alike(&whole(own), &whole(its)),
            }
        }
        "stroke-dasharray" => mixing.repeated(own, its, false),
        _ if [
            "background-position",
            "background-size",
            "mask-position",
            "mask-size",
        ]
        .iter()
        .any(|begins| name.starts_with(begins)) =>
        {
            mixing.repeated(own, its, true)
        }
        "letter-spacing" | "word-spacing" => {
            let of = |items| {
                if items == [normal] {
                    zero.to_vec()
                } else {
                    Vec::from(items)
                }
            };
            let mixed = mixing.alike(&of(own), &of(its));
            let is_normal = |items: &Vec<Item>| name == "letter-spacing" && items[..] == zero;
            mixed.map(|items| {
                if is_normal(&items) {
                    vec![normal]
                } else {
                    items
                }
            })
        }
        "font-style" => mixing.slopes(own, its, normal),
        _ => mixing.alike(own, its),
    }?;
    within(name, property, &mut items, &mut mixing.out);
    mixing.out.items = items;
    Some(Computed::of(mixing.out))
}

impl Mixing<'_> {
    /// css-fonts-4 §2.4: `normal` is a slope of nothing.
    fn slopes(&mut self, from: Items<'_>, to: Items<'_>, normal: Item) -> Option<Vec<Item>> {
        let oblique = Item::Keyword(keyword("oblique"));
        let of = |items: Items<'_>| match items {
            [item] if *item == normal => vec![oblique, Item::Numeric(Unit::Deg, 0, 0)],
            [item] if *item == oblique => vec![oblique, Item::Numeric(Unit::Deg, 0, 14)],
            items => items.to_vec(),
        };
        let items = self.alike(&of(from), &of(to))?;
        let is_none =
            matches!(items[..], [_, angle] if self.out.number(angle).is_some_and(|of| of.0 == 0.0));
        Some(if is_none { vec![normal] } else { items })
    }
}

/// With what `currentcolor` is in its place.
fn known<'a>(value: &'a Computed, current: &Computed) -> std::borrow::Cow<'a, Computed> {
    let word = Item::Keyword(kw::CURRENTCOLOR);
    if !value.items().contains(&word) {
        return std::borrow::Cow::Borrowed(value);
    }
    std::borrow::Cow::Owned(value.with_current(current))
}

/// css-shapes-1 §3.1: `inset()` with a distance for each of its sides, or with those that say all, for one without round corners.
fn sides(items: Items<'_>, is_short: bool) -> Vec<Item> {
    let inset = keyword("inset");
    match items {
        [Item::Function(name, len), arguments @ ..]
            if *name == inset && *len as usize == arguments.len() =>
        {
            let own = operands(arguments);
            if own.is_empty() || own.len() > 4 {
                return items.to_vec();
            }
            let side = |at: usize| match at {
                3 => own.get(3).or(own.get(1)).unwrap_or(&own[0]),
                at => own.get(at).unwrap_or(&own[0]),
            };
            let all = [0, 1, 2, 3].map(side);
            let count = match is_short {
                false => 4,
                true if all[3] != all[1] => 4,
                true if all[2] != all[0] => 3,
                true if all[1] != all[0] => 2,
                true => 1,
            };
            let to = all[..count].iter().flat_map(|side| side.iter().copied());
            let to: Vec<Item> = to.collect();
            [vec![Item::Function(inset, to.len() as u32)], to].concat()
        }
        items => items.to_vec(),
    }
}

/// A curve may lead out of the range that a property has.
fn within(name: &str, property: u16, items: &mut [Item], values: &mut Values) {
    let syntax = LONGHANDS[usize::from(property)].syntax;
    let is_share = name.ends_with("opacity") || name == "shape-image-threshold";
    let is_line = name.ends_with("-width")
        && ["border-", "outline-", "column-rule-"]
            .iter()
            .any(|of| name.starts_with(of));
    let (least, most) = match name {
        "font-weight" => (1.0, 1000.0),
        _ if is_share => (0.0, 1.0),
        "orphans" | "widows" | "column-count" => (1.0, f64::MAX),
        _ if syntax.contains("[0,∞]") || is_line => (0.0, f64::MAX),
        _ => return,
    };
    let [item] = items else {
        return;
    };
    let Some((number, unit)) = values.number(*item) else {
        return;
    };
    let mut own = number.clamp(least, most);
    // css-values-4 §6.2 "snap a length as a border width".
    if is_line && unit == Unit::Px {
        own = if own >= 1.0 { own.floor() } else { own.ceil() };
    }
    if own != number {
        *item = values.numeric(own, unit);
    }
}

/// Web Animations §5.4.4 Effect composition: a value put to the one beneath it, or "accumulated". One that cannot be stays as it is.
pub fn combined(
    property: u16,
    beneath: &Computed,
    own: &Computed,
    accumulates: bool,
    current: &Computed,
) -> Computed {
    let none = [Item::Keyword(kw::NONE)];
    let is_list = match LONGHANDS[usize::from(property)].name {
        "visibility" | "display" | "content-visibility" => return own.clone(),
        "transform" | "filter" | "backdrop-filter" => true,
        "box-shadow" | "text-shadow" => true,
        "scale" if !accumulates && beneath.items() != none && own.items() != none => {
            return scaled(beneath, own);
        }
        _ => false,
    };
    if accumulates || !is_list {
        let sum = mixed(property, [beneath, own], None, current);
        return sum.unwrap_or_else(|| own.clone());
    }
    if own.items() == none {
        return beneath.clone();
    }
    if beneath.items() == none {
        return own.clone();
    }
    let is_layers = LONGHANDS[usize::from(property)].name.ends_with("-shadow");
    joined(beneath, own, is_layers)
}

/// The parts of the one behind those of the other.
fn joined(beneath: &Computed, own: &Computed, is_layers: bool) -> Computed {
    let mut values = Values::default();
    let mut items = values.copy(beneath.values(), beneath.items());
    if is_layers {
        items.push(Item::Comma);
    }
    let own = values.copy(own.values(), own.items());
    items.extend(own);
    values.items = items;
    Computed::of(values)
}

/// `scale` put to another one: each of the numbers is multiplied.
fn scaled(beneath: &Computed, own: &Computed) -> Computed {
    let numbers = |of: &Computed| {
        let number = |item: &Item| of.values().number(*item).map_or(1.0, |of| of.0);
        let all: Vec<f64> = of.items().iter().map(number).collect();
        [
            all[0],
            *all.get(1).unwrap_or(&all[0]),
            *all.get(2).unwrap_or(&1.0),
        ]
    };
    let (from, to) = (numbers(beneath), numbers(own));
    let all = [0, 1, 2].map(|at: usize| from[at] * to[at]);
    let count = match all {
        [x, y, 1.0] if x == y => 1,
        [_, _, 1.0] => 2,
        _ => 3,
    };
    let mut values = Values::default();
    let all = all[..count].iter();
    values.items = all.map(|of| values.numeric(*of, Unit::Number)).collect();
    Computed::of(values)
}

/// Whether a transition has a way from the one to the other: css-transitions-1 §3 "not interpolable". `visibility` has one to or from
/// `visible`.
pub fn is_continuous(property: u16, from: &Computed, to: &Computed, current: &Computed) -> bool {
    match LONGHANDS[usize::from(property)].name {
        "visibility" => [from, to].iter().any(|of| of.is(keyword("visible"))),
        "display" | "content-visibility" => false,
        _ => between(property, from, to, 0.5, current).is_some(),
    }
}

/// The value of an animation between two of its keyframes, where what cannot be mixed turns in the middle: css-values-4 §3, "discrete".
pub fn animated(
    property: u16,
    from: &Computed,
    to: &Computed,
    share: f64,
    current: &Computed,
) -> Computed {
    if from == to {
        return from.clone();
    }
    let name = LONGHANDS[usize::from(property)].name;
    let one = |is_first: bool| if is_first { from.clone() } else { to.clone() };
    // css-display-4 §2.9 Animating and Interpolating display, and Web Animations' "Animation of visibility": on the way to or from what is shown it is.
    let shown = match name {
        "visibility" => Some(Item::Keyword(keyword("visible"))),
        "display" | "content-visibility" => None,
        _ => {
            let mixed = between(property, from, to, share, current);
            return mixed.unwrap_or_else(|| one(share < 0.5));
        }
    };
    let hides = |of: &Computed| match name {
        "visibility" => of.items() != [shown.expect("it has one")],
        "display" => of.is(kw::NONE),
        _ => of.items() == [Item::Keyword(keyword("hidden"))],
    };
    match (hides(from), hides(to)) {
        (true, false) => one(share <= 0.0),
        (false, true) => one(share < 1.0),
        _ => one(share < 0.5),
    }
}

fn gcd(a: usize, b: usize) -> usize {
    let (mut a, mut b) = (a, b);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

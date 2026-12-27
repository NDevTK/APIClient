//! filter-effects-1 §8 The filter element: its primitives as the steps that raster draws, as SVGFilterBuilder and the FilterEffects of Blink have
//! them.
//!
//! Residual. Not covered: `feTurbulence`, `feDisplacementMap`, `feConvolveMatrix`, the two lights and `feImage`, and the paint of a shape as an
//! input. The next diff builds: each as an effect of raster. Absence shows as: its name among the gaps, and a picture that has nothing of it.

use crate::filter::Subject;
use crate::server::{area, rounded};
use crate::style::color;
use raster::filter::{Coloring, Effect, Mix, Step};
use raster::mode::Mode;
use raster::path::Rect;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_svg::length::measured;
use renderer_svg::tree::Tree;
use std::sync::Arc;

/// What a primitive has made.
#[derive(Clone, Copy)]
struct Made {
    /// The step whose picture it is, or none for what the filter is given.
    step: Option<u32>,
    /// Whether its colours have a straight curve: §9.3 the color-interpolation-filters property.
    is_linear: bool,
    /// §9.2 Filter primitive subregion.
    within: Rect,
}

struct Builder<'a> {
    tree: &'a Tree<'a>,
    steps: Vec<Step>,
    /// What each step is in the other of the two spaces.
    others: Vec<(Option<u32>, u32)>,
    source: Made,
    alpha: Option<u32>,
    named: Vec<(String, Made)>,
    last: Made,
    region: Rect,
    /// Where the coordinates of all these begin.
    corner: [f32; 2],
    /// §8.1 `primitiveUnits`: whether lengths are shares of the box.
    is_by_size: bool,
    bounds: Rect,
    port: [f32; 2],
}

/// The numbers of an attribute, none where any of them is wrong.
fn numbers(text: &str) -> Vec<f32> {
    let words = text.split(|c: char| c.is_ascii_whitespace() || c == ',');
    let all = words
        .filter(|word| !word.is_empty())
        .map(|word| measured(word, 0.0).filter(|_| !word.ends_with(|c: char| c.is_alphabetic())));
    all.collect::<Option<Vec<f32>>>().unwrap_or_default()
}

/// ComponentTransferFunction's table of 256 steps.
fn table(tree: &Tree<'_>, of: Ref<Node>) -> [u8; 256] {
    let number = |name: &str, other: f32| {
        let text = tree.attribute(of, name);
        let all = numbers(&text.unwrap_or_default());
        f64::from(all.first().copied().unwrap_or(other))
    };
    let values = numbers(&tree.attribute(of, "tableValues").unwrap_or_default());
    let count = values.len();
    let value = |at: usize| f64::from(values[at.min(count - 1)]);
    let (slope, intercept) = (number("slope", 1.0), number("intercept", 0.0));
    let (amplitude, exponent) = (number("amplitude", 1.0), number("exponent", 1.0));
    let offset = number("offset", 0.0);
    let kind = tree.attribute(of, "type").unwrap_or_default();
    std::array::from_fn(|at| {
        let v = at as f64 / 255.0;
        let to = match &kind[..] {
            "table" if count > 0 => {
                let place = v * (count - 1) as f64;
                let first = place as usize;
                value(first) + (place - first as f64) * (value(first + 1) - value(first))
            }
            "discrete" if count > 0 => value((v * count as f64) as usize),
            "linear" => slope * v + intercept,
            "gamma" => amplitude * math::pow(v, exponent) + offset,
            _ => return at as u8,
        };
        (to * 255.0).clamp(0.0, 255.0) as u8
    })
}

impl Builder<'_> {
    fn put(&mut self, effect: Effect, from: Vec<Option<u32>>, within: Option<Rect>) -> u32 {
        self.steps.push(Step {
            effect,
            from,
            within,
        });
        self.steps.len() as u32 - 1
    }

    /// The picture of a step in one of the two spaces.
    fn as_seen(&mut self, of: Made, is_linear: bool) -> Option<u32> {
        if of.is_linear == is_linear {
            return of.step;
        }
        let known = self.others.iter().find(|(step, _)| *step == of.step);
        if let Some((_, known)) = known {
            return Some(*known);
        }
        let to = match is_linear {
            true => Coloring::ToLinear,
            false => Coloring::ToSrgb,
        };
        let new = self.put(Effect::Colors(to), vec![of.step], None);
        self.others.push((of.step, new));
        Some(new)
    }

    /// SVGFilterBuilder::GetEffectById.
    fn named(&mut self, name: &str) -> Made {
        match name {
            "SourceGraphic" => return self.source,
            "SourceAlpha" => {
                let mut rows = [[0.0; 5]; 4];
                rows[3][3] = 1.0;
                let step = match self.alpha {
                    Some(step) => step,
                    None => {
                        let of = Effect::Colors(Coloring::Matrix(rows));
                        self.put(of, vec![self.source.step], None)
                    }
                };
                self.alpha = Some(step);
                // Black is black in both.
                let step = Some(step);
                return Made {
                    step,
                    ..self.source
                };
            }
            _ => {}
        }
        let known = self.named.iter().rev().find(|(own, _)| own == name);
        match known {
            Some((_, known)) if !name.is_empty() => *known,
            _ => self.last,
        }
    }

    fn moved(&self, of: Rect) -> Rect {
        let [x, y] = self.corner;
        Rect::new(of.left + x, of.top + y, of.right + x, of.bottom + y)
    }

    fn is_source(&self, of: &Made) -> bool {
        of.step == self.source.step || of.step.is_some() && of.step == self.alpha
    }

    /// The primitive of an element with what is before it. An error is what of it is not built.
    fn primitive(&mut self, r: Ref<Node>, tag: &str) -> Result<(), &'static str> {
        let tree = self.tree;
        let text = |name: &str| tree.attribute(r, name).unwrap_or_default();
        let number =
            |name: &str, other: f32| numbers(&text(name)).first().copied().unwrap_or(other);
        // One number is both.
        let pair = |name: &str, other: f32| match numbers(&text(name))[..] {
            [x, y] => [x, y],
            [both] => [both; 2],
            _ => [other; 2],
        };
        let size = [
            self.bounds.right - self.bounds.left,
            self.bounds.bottom - self.bounds.top,
        ];
        let is_by_size = self.is_by_size;
        let scaled = |of: [f32; 2]| match is_by_size {
            true => [of[0] * size[0], of[1] * size[1]],
            false => of,
        };
        let style = tree.style(r);
        let mut is_linear = !style.has("color-interpolation-filters", "srgb");
        let flood = || {
            let of = color(&style, "flood-color").ok_or("the colour of `flood-color`")?;
            let share = style.named("flood-opacity").number();
            let share = share.map_or(1.0, |(share, _)| share as f32);
            let [r, g, b, a] = of.map(|v| f32::from(v) / 255.0);
            Ok::<_, &'static str>([r, g, b, a * share])
        };
        let mut from = Vec::new();
        let effect = match tag {
            "feGaussianBlur" => {
                let by = pair("stdDeviation", 0.0).map(|by| by.max(0.0));
                from.push(self.named(&text("in")));
                Effect::Blur(scaled(by))
            }
            "feOffset" => {
                from.push(self.named(&text("in")));
                Effect::Offset(scaled([number("dx", 0.0), number("dy", 0.0)]))
            }
            "feFlood" => {
                is_linear = false;
                Effect::Flood(flood()?)
            }
            "feColorMatrix" => {
                from.push(self.named(&text("in")));
                let values = numbers(&text("values"));
                let rows = match (&text("type")[..], &values[..]) {
                    ("saturate", [by]) => crate::filter::saturated(*by),
                    ("hueRotate", [by]) => crate::filter::hue(*by),
                    ("luminanceToAlpha", _) => {
                        let mut rows = [[0.0; 5]; 4];
                        rows[3] = [0.2125, 0.7154, 0.0721, 0.0, 0.0];
                        rows
                    }
                    ("saturate" | "hueRotate", _) => crate::filter::saturated(1.0),
                    (_, values) if values.len() == 20 => {
                        std::array::from_fn(|row| std::array::from_fn(|at| values[row * 5 + at]))
                    }
                    _ => crate::filter::saturated(1.0),
                };
                Effect::Colors(Coloring::Matrix(rows))
            }
            "feComponentTransfer" => {
                from.push(self.named(&text("in")));
                let mut all: [[u8; 256]; 4] = [std::array::from_fn(|at| at as u8); 4];
                for of in tree.children(r) {
                    let names = ["feFuncR", "feFuncG", "feFuncB", "feFuncA"];
                    let tag = tree.tag(of).unwrap_or_default();
                    if let Some(at) = names.iter().position(|name| *name == tag) {
                        all[at] = table(tree, of);
                    }
                }
                Effect::Colors(Coloring::Tables(Arc::new(all)))
            }
            "feBlend" => {
                from.push(self.named(&text("in")));
                from.push(self.named(&text("in2")));
                Effect::Mix(Mix::Mode(Mode::named(&text("mode")).unwrap_or_default()))
            }
            "feComposite" => {
                from.push(self.named(&text("in")));
                from.push(self.named(&text("in2")));
                Effect::Mix(match &text("operator")[..] {
                    "in" => Mix::Mode(Mode::SrcIn),
                    "out" => Mix::Mode(Mode::SrcOut),
                    "atop" => Mix::Mode(Mode::SrcAtop),
                    "xor" => Mix::Mode(Mode::Xor),
                    "lighter" => Mix::Mode(Mode::Plus),
                    "arithmetic" => Mix::Sum(["k1", "k2", "k3", "k4"].map(|k| number(k, 0.0))),
                    _ => Mix::Mode(Mode::SrcOver),
                })
            }
            "feMerge" => {
                let all = tree.children(r);
                let all = all.filter(|of| tree.tag(*of).as_deref() == Some("feMergeNode"));
                for of in all {
                    let name = tree.attribute(of, "in").unwrap_or_default();
                    from.push(self.named(&name));
                }
                Effect::Merge
            }
            "feDropShadow" => {
                from.push(self.named(&text("in")));
                let by = pair("stdDeviation", 2.0).map(|by| by.max(0.0));
                let to = [number("dx", 2.0), number("dy", 2.0)];
                let [r, g, b, a] = flood()?;
                let color = match is_linear {
                    // Blink's Color has whole parts of 255 there.
                    true => {
                        let [r, g, b, _] = Coloring::ToLinear.of([r, g, b, a]).map(rounded);
                        [r, g, b, a]
                    }
                    false => [r, g, b, a],
                };
                Effect::Shadow(scaled(to), scaled(by), color)
            }
            "feMorphology" => {
                from.push(self.named(&text("in")));
                let by = pair("radius", 0.0).map(|by| by.max(0.0));
                Effect::Spread(text("operator") == "dilate", scaled(by))
            }
            "feTile" => {
                let of = self.named(&text("in"));
                from.push(of);
                Effect::Tile(self.moved(of.within))
            }
            "feTurbulence" => return Err("`feTurbulence`"),
            "feDisplacementMap" => return Err("`feDisplacementMap`"),
            "feConvolveMatrix" => return Err("`feConvolveMatrix`"),
            "feDiffuseLighting" | "feSpecularLighting" => return Err("a light of a `filter`"),
            "feImage" => return Err("`feImage`"),
            // One that nobody knows is as if it was not there.
            _ => return Ok(()),
        };
        // DefaultFilterPrimitiveSubregion: what is around those of its inputs, or all that the filter has.
        let is_whole =
            tag == "feTile" || from.is_empty() || from.iter().any(|of| self.is_source(of));
        let around = from
            .iter()
            .map(|of| of.within)
            .reduce(|one, other| one.with(other));
        let whole = around.filter(|_| !is_whole).unwrap_or(self.region);
        let say = |name: &str| tree.attribute(r, name);
        let own = (is_by_size, self.bounds);
        let [corner, sides] = area(&say, own, self.port, [0.0; 4]);
        let has = |name: &str| say(name).is_some_and(|text| measured(&text, 1.0).is_some());
        let or = |name: &str, own: f32, other: f32| if has(name) { own } else { other };
        let left = or("x", corner[0], whole.left);
        let top = or("y", corner[1], whole.top);
        let right = left + or("width", sides[0], whole.right - whole.left);
        let bottom = top + or("height", sides[1], whole.bottom - whole.top);
        let within = Rect::new(left, top, right, bottom);
        let seen = within.meet(self.region);
        let seen = if seen.is_empty() {
            Rect::default()
        } else {
            seen
        };
        let from: Vec<_> = from
            .into_iter()
            .map(|of| self.as_seen(of, is_linear))
            .collect();
        let seen = Some(self.moved(seen));
        let step = Some(self.put(effect, from, seen));
        self.last = Made {
            step,
            is_linear,
            within,
        };
        let name = text("result");
        if !["SourceGraphic", "SourceAlpha"].contains(&&name[..]) && !name.is_empty() {
            self.named.push((name, self.last));
        }
        Ok(())
    }
}

/// From colours with a straight curve to those of the screen.
pub fn to_srgb() -> Vec<Step> {
    vec![Step {
        effect: Effect::Colors(Coloring::ToSrgb),
        from: vec![None],
        within: None,
    }]
}

/// The steps of the `filter` element that an address names, or none where it is not there. `is_linear`: whether the colours that it is given have
/// a straight curve, and then those that it leaves.
pub fn steps(
    of: &mut Subject<'_>,
    address: &str,
    is_linear: &mut bool,
) -> Result<Option<Vec<Step>>, &'static str> {
    let tree = of.tree;
    if !address.starts_with('#') {
        return Err("a `filter` of another document");
    }
    let named = tree.named(of.element, address);
    let Some(filter) = named.filter(|r| tree.tag(*r).as_deref() == Some("filter")) else {
        return Ok(None);
    };
    let say = |name: &str| tree.attribute(filter, name);
    let is_own = say("filterUnits").as_deref() != Some("userSpaceOnUse");
    // The coordinates of a box begin at its corner.
    let own = (of.bounds)();
    let (left, top) = match of.is_drawn {
        true => (0.0, 0.0),
        false => (own.left, own.top),
    };
    let bounds = Rect::new(
        own.left - left,
        own.top - top,
        own.right - left,
        own.bottom - top,
    );
    let corner = [left, top];
    let whole = (is_own, bounds);
    let [[left, top], [width, height]] = area(&say, whole, of.port, [-0.1, -0.1, 1.2, 1.2]);
    let region = Rect::new(left, top, left + width, top + height);
    let source = Made {
        step: None,
        is_linear: *is_linear,
        within: region,
    };
    let mut builder = Builder {
        tree,
        steps: Vec::new(),
        others: Vec::new(),
        source,
        alpha: None,
        named: Vec::new(),
        last: source,
        region,
        corner,
        is_by_size: say("primitiveUnits").as_deref() == Some("objectBoundingBox"),
        bounds,
        port: of.port,
    };
    if !region.is_empty() {
        for r in tree.children(filter) {
            if let Some(tag) = tree.tag(r) {
                builder.primitive(r, &tag)?;
            }
        }
    }
    let Made { step, .. } = builder.last;
    let Some(last) = step else {
        // As in Chrome 159: what a drawing has is not seen then, and any other box as it is.
        let nothing = Step {
            effect: Effect::Merge,
            from: Vec::new(),
            within: None,
        };
        return Ok(of.is_drawn.then(|| vec![nothing]));
    };
    *is_linear = builder.last.is_linear;
    // The last one that was made is the one that is seen.
    builder.steps.truncate(last as usize + 1);
    Ok(Some(builder.steps))
}

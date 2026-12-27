//! SMIL Animation 3 §3.5 Specifying the Simple Animation Function: what an animation element makes of its target when it is so far, as Blink's
//! SVGAnimationElement and the classes of its elements have it. What a style has goes to the cascade as `Layer`s, and any other attribute is a
//! text of its own.
//!
//! Residual. Not covered: colours as distances for `paced`, lengths of two units between two values, and `to` without `from` for a transform,
//! which begins with nothing here. The next diffs build: each of them here. Absence shows as: a speed that is another between colours, and a
//! shape that jumps in the middle.

use raster::path::Path;
use renderer_base::Text;
use renderer_css::block::Of;
use renderer_css::easing::Curve;
use renderer_css::effects::{Composite, Layer};
use renderer_css::properties::{Property, longhand};
use renderer_css::svg_path;
use renderer_svg::figure::Figure;

/// What is read of an animation element.
pub struct Said<'a> {
    pub tag: &'a str,
    pub attribute: &'a dyn Fn(&str) -> Option<String>,
    /// The `d` of the path that an `mpath` in it names.
    pub path: Option<String>,
    /// Whether the simple duration is one, which a curve is found by.
    pub share: f64,
    pub repeat: u32,
}

/// What comes of it.
#[derive(Clone, PartialEq, Debug)]
pub enum Does {
    Layers(Vec<Layer>),
    /// The attribute of this name, by numbers or as one of the texts.
    Attribute(String, Change),
}

/// The name under which a target has the map that `animateMotion` makes, which no attribute has.
pub const MOTION: &str = "animateMotion";

/// What an attribute goes to, from the one that it is without this.
#[derive(Clone, PartialEq, Debug)]
pub enum Change {
    Is(String),
    /// Transforms, and whether they go behind those that are there.
    Transform(String, bool),
    /// Numbers that go from one text to another, and what is added for each time before.
    Numbers {
        from: Option<String>,
        to: String,
        by: Option<String>,
        share: f64,
        last: String,
        repeat: u32,
        adds: bool,
        is_path: bool,
    },
}

const COLORS: [&str; 6] = [
    "color",
    "fill",
    "flood-color",
    "lighting-color",
    "stop-color",
    "stroke",
];
const NUMBERS: [&str; 6] = [
    "fill-opacity",
    "flood-opacity",
    "opacity",
    "stop-opacity",
    "stroke-miterlimit",
    "stroke-opacity",
];
const LENGTHS: [&str; 6] = [
    "font-size",
    "letter-spacing",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-width",
    "word-spacing",
];
/// Properties that go from one text to another at once.
const WORDS: [&str; 33] = [
    "alignment-baseline",
    "baseline-shift",
    "clip-path",
    "clip-rule",
    "color-interpolation",
    "color-interpolation-filters",
    "cursor",
    "display",
    "dominant-baseline",
    "fill-rule",
    "filter",
    "font-family",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-weight",
    "image-rendering",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask",
    "mask-type",
    "overflow",
    "paint-order",
    "pointer-events",
    "shape-rendering",
    "stroke-linecap",
    "stroke-linejoin",
    "text-anchor",
    "text-decoration",
    "text-rendering",
    "vector-effect",
    "visibility",
];
/// Attributes that are numbers, with units or without.
const COUNTED: [&str; 65] = [
    "amplitude",
    "azimuth",
    "baseFrequency",
    "bias",
    "cx",
    "cy",
    "d",
    "diffuseConstant",
    "divisor",
    "dx",
    "dy",
    "elevation",
    "exponent",
    "fr",
    "fx",
    "fy",
    "height",
    "intercept",
    "k1",
    "k2",
    "k3",
    "k4",
    "kernelMatrix",
    "keyPoints",
    "limitingConeAngle",
    "markerHeight",
    "markerWidth",
    "numOctaves",
    "offset",
    "order",
    "orient",
    "pathLength",
    "points",
    "pointsAtX",
    "pointsAtY",
    "pointsAtZ",
    "r",
    "radius",
    "refX",
    "refY",
    "rotate",
    "rx",
    "ry",
    "scale",
    "seed",
    "slope",
    "specularConstant",
    "specularExponent",
    "startOffset",
    "stdDeviation",
    "surfaceScale",
    "tableValues",
    "targetX",
    "targetY",
    "textLength",
    "values",
    "viewBox",
    "width",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
    "z",
];
/// Those that are words.
const NAMED: [&str; 28] = [
    "class",
    "clipPathUnits",
    "edgeMode",
    "filterUnits",
    "gradientUnits",
    "href",
    "in",
    "in2",
    "lengthAdjust",
    "markerUnits",
    "maskContentUnits",
    "maskUnits",
    "method",
    "mode",
    "operator",
    "patternContentUnits",
    "patternUnits",
    "preserveAlpha",
    "preserveAspectRatio",
    "primitiveUnits",
    "result",
    "spacing",
    "spreadMethod",
    "stitchTiles",
    "target",
    "type",
    "xChannelSelector",
    "yChannelSelector",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Discrete,
    Linear,
    Paced,
    Spline,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum How {
    Values,
    FromTo,
    To,
    FromBy,
    By,
    Path,
}

fn list(text: &str) -> Option<Vec<String>> {
    let mut all: Vec<&str> = text.split(';').map(str::trim).collect();
    if all.last() == Some(&"") {
        all.pop();
    }
    let is_whole = all.iter().all(|item| !item.is_empty());
    is_whole.then(|| all.into_iter().map(String::from).collect())
}

fn shares(text: &str, is_ordered: bool) -> Vec<f64> {
    let all = list(text).unwrap_or_default();
    let all: Option<Vec<f64>> = all.iter().map(|item| item.parse().ok()).collect();
    let all = all.unwrap_or_default();
    let is_in = all.iter().all(|share| (0.0..=1.0).contains(share));
    let is_ordered = !is_ordered || all.first() == Some(&0.0) && all.is_sorted();
    if is_in && is_ordered { all } else { Vec::new() }
}

fn splines(text: &str) -> Vec<[f64; 4]> {
    let one = |item: &String| {
        let numbers = item.split(|c: char| c.is_ascii_whitespace() || c == ',');
        let numbers = numbers.filter(|number| !number.is_empty());
        let numbers: Option<Vec<f64>> = numbers.map(|number| number.parse().ok()).collect();
        let numbers: [f64; 4] = numbers?.try_into().ok()?;
        let is_in = numbers.iter().all(|share| (0.0..=1.0).contains(share));
        is_in.then_some(numbers)
    };
    let all: Option<Vec<_>> = list(text).unwrap_or_default().iter().map(one).collect();
    all.unwrap_or_default()
}

/// The function of an element, as its attributes say it.
struct Function {
    how: How,
    mode: Mode,
    values: Vec<String>,
    times: Vec<f64>,
    points: Vec<f64>,
    splines: Vec<[f64; 4]>,
    adds: bool,
    gathers: bool,
}

impl Function {
    fn of(said: &Said<'_>, has_path: bool) -> Option<Function> {
        let attribute = said.attribute;
        let is_motion = said.tag == "animateMotion";
        let mode = match attribute("calcMode").as_deref() {
            Some("discrete") => Mode::Discrete,
            Some("linear") => Mode::Linear,
            Some("paced") => Mode::Paced,
            Some("spline") => Mode::Spline,
            _ if is_motion => Mode::Paced,
            _ => Mode::Linear,
        };
        let [from, to, by, values] = ["from", "to", "by", "values"].map(attribute);
        let (how, values) = match (values, from, to, by) {
            _ if has_path => (How::Path, Vec::new()),
            (_, _, Some(to), _) if said.tag == "set" => (How::To, vec![to]),
            _ if said.tag == "set" => return None,
            (Some(values), ..) => (How::Values, list(&values)?),
            (_, Some(from), Some(to), _) => (How::FromTo, vec![from, to]),
            (_, None, Some(to), _) => (How::To, vec![to]),
            (_, Some(from), _, Some(by)) => (How::FromBy, vec![from, by]),
            (_, None, _, Some(by)) => (How::By, vec![by]),
            _ => return None,
        };
        let has = |name| attribute(name).is_some();
        let own = Function {
            how,
            mode,
            values,
            times: shares(&attribute("keyTimes").unwrap_or_default(), true),
            points: match is_motion {
                true => shares(&attribute("keyPoints").unwrap_or_default(), false),
                false => Vec::new(),
            },
            splines: splines(&attribute("keySplines").unwrap_or_default()),
            adds: how != How::To
                && (how == How::By || attribute("additive").as_deref() == Some("sum")),
            gathers: how != How::To && attribute("accumulate").as_deref() == Some("sum"),
        };
        own.is_valid(has("keyPoints"), has("keyTimes"))
            .then_some(own)
    }

    /// SVGAnimationElement::CheckAnimationParameters.
    fn is_valid(&self, has_points: bool, has_times: bool) -> bool {
        let (times, splines, count) = (self.times.len(), self.splines.len(), self.values.len());
        let ends = self.times.last().is_none_or(|last| *last == 1.0);
        if has_points && (!has_times || times != self.points.len() || times < 2) {
            return false;
        }
        let is_spline = self.mode == Mode::Spline;
        if is_spline
            && (splines == 0
                || has_points && splines + 1 != self.points.len()
                || has_times && splines + 1 != times
                || !ends)
        {
            return false;
        }
        self.how != How::Values
            || count > 0
                && !(self.mode != Mode::Paced && !has_points && has_times && count != times)
                && (self.mode == Mode::Discrete || ends)
                && !(is_spline && splines + 1 != count)
    }

    fn time_at(&self, times: &[f64], share: f64) -> usize {
        let count = match times.len() {
            0 => 0,
            count if self.mode == Mode::Discrete => count,
            count => count - 1,
        };
        let next = (1..count).find(|at| times[*at] > share);
        next.unwrap_or(count.max(1)) - 1
    }

    fn curved(&self, share: f64, at: usize) -> f64 {
        let spline = self.splines.get(at);
        spline.map_or(share, |spline| Curve::Bezier(*spline).at(share, false))
    }

    fn by_points(&self, share: f64) -> f64 {
        if share == 1.0 {
            return self.points.last().copied().unwrap_or(1.0);
        }
        let at = self.time_at(&self.times, share);
        let from = self.points[at];
        if self.mode == Mode::Discrete {
            return from;
        }
        let part = (share - self.times[at]) / (self.times[at + 1] - self.times[at]);
        let part = match self.mode {
            Mode::Spline => self.curved(part, at),
            _ => part,
        };
        from + (self.points[at + 1] - from) * part
    }

    /// Between which of its values it is, and how far. `is_whole`: they go from one to the other at once. `far`: how far it is between
    /// two that stand beside each other.
    fn between(
        &self,
        share: f64,
        is_whole: bool,
        far: &dyn Fn(usize) -> f64,
    ) -> (usize, usize, f64) {
        let count = self.values.len();
        if share == 1.0 || count == 1 {
            return (count - 1, count - 1, 1.0);
        }
        let mode = if is_whole { Mode::Discrete } else { self.mode };
        if !self.points.is_empty() && mode != Mode::Paced {
            let share = self.by_points(share);
            let at = ((share * (count - 1) as f64) as usize).min(count - 2);
            return (at, at + 1, share);
        }
        let mut paced = Vec::new();
        if mode == Mode::Paced {
            let steps: Vec<f64> = (0..count - 1).map(far).collect();
            let whole: f64 = steps.iter().sum();
            if whole > 0.0 && whole.is_finite() {
                paced.push(0.0);
                for step in &steps {
                    paced.push(paced[paced.len() - 1] + step / whole);
                }
                paced[count - 1] = 1.0;
            }
        }
        let times = if mode == Mode::Paced {
            &paced
        } else {
            &self.times
        };
        if mode == Mode::Discrete {
            let at = match times.is_empty() {
                true => (share * count as f64) as usize,
                false => self.time_at(times, share),
            };
            return (at, at, 0.0);
        }
        let (at, from, to) = match times.is_empty() {
            true => {
                let whole = (count - 1) as f64;
                let at = (share * whole).floor();
                (at as usize, at / whole, (at + 1.0) / whole)
            }
            false => {
                let at = self.time_at(times, share);
                (at, times[at], times[at + 1])
            }
        };
        let part = (share - from) / (to - from);
        let part = match mode {
            Mode::Spline => self.curved(part, at),
            _ => part,
        };
        (at, at + 1, part)
    }

    /// The share of one that has no list of values.
    fn single(&self, share: f64) -> f64 {
        let is_curved = self.mode == Mode::Spline && self.points.is_empty() && self.times.len() > 1;
        match self.how {
            _ if !self.points.is_empty() && self.mode != Mode::Paced => self.by_points(share),
            _ if is_curved => self.curved(share, self.time_at(&self.times, share)),
            How::FromTo | How::To if self.mode == Mode::Discrete && self.times.len() == 2 => {
                f64::from(share > self.times[1])
            }
            _ => share,
        }
    }

    /// From which text to which it goes, and how far it is: none for the one beneath.
    fn at(
        &self,
        share: f64,
        is_whole: bool,
        far: &dyn Fn(usize) -> f64,
    ) -> (Option<&String>, &String, f64) {
        let flat = |share: f64| match self.mode {
            Mode::Discrete => f64::from(share >= 0.5),
            _ => share,
        };
        match self.how {
            How::Values => {
                let (from, to, part) = self.between(share, is_whole, far);
                (Some(&self.values[from]), &self.values[to], flat(part))
            }
            How::FromTo => {
                let share = flat(self.single(share));
                let share = if is_whole {
                    f64::from(share > 0.5)
                } else {
                    share
                };
                (Some(&self.values[0]), &self.values[1], share)
            }
            How::To if is_whole => {
                let share = flat(self.single(share));
                (None, &self.values[0], f64::from(share > 0.5))
            }
            How::FromBy => {
                let share = flat(self.single(share));
                (Some(&self.values[0]), &self.values[1], share)
            }
            How::To | How::By => (None, &self.values[0], flat(self.single(share))),
            How::Path => unreachable!("it has no values"),
        }
    }

    fn last(&self) -> &String {
        self.values.last().expect("it has one")
    }
}

/// A number of an attribute that a property takes for a length.
fn with_unit(name: &str, text: &str) -> String {
    let is_number = |word: &str| word.trim().parse::<f64>().is_ok();
    match LENGTHS.contains(&name) {
        true if name != "stroke-dasharray" && is_number(text) => format!("{}px", text.trim()),
        _ => text.to_string(),
    }
}

/// How far two texts are apart, by their numbers.
fn far(one: &str, other: &str, is_path: bool) -> f64 {
    let (one, other) = (read(one, is_path), read(other, is_path));
    let numbers = |of: &[Part]| -> Vec<f64> {
        of.iter()
            .filter_map(|part| match part {
                Part::Number(v, _) => Some(*v),
                Part::Word(_) => None,
            })
            .collect()
    };
    let (one, other) = (numbers(&one), numbers(&other));
    let all = one.iter().zip(&other).map(|(a, b)| (a - b) * (a - b));
    all.sum::<f64>().sqrt()
}

/// How much further in one time through its values an element is when it makes something else of its target. None where it does not.
pub fn stands(said: &Said<'_>) -> Option<f64> {
    if said.tag == "set" {
        return None;
    }
    let function = Function::of(said, said.path.is_some())?;
    if function.mode != Mode::Discrete {
        return Some(0.0);
    }
    let count = match function.how {
        How::Values => function.values.len(),
        _ => 2,
    } as f64;
    let next = match function.times.is_empty() {
        true => ((said.share * count).floor() + 1.0) / count,
        false => {
            let next = function.times.iter().find(|time| **time > said.share);
            next.copied().unwrap_or(1.0)
        }
    };
    Some(next.min(1.0) - said.share)
}

/// What an element makes of its target. None where its attributes say none.
pub fn does(said: &Said<'_>) -> Option<Does> {
    let whole = Said {
        share: if said.tag == "set" { 1.0 } else { said.share },
        path: said.path.clone(),
        ..*said
    };
    let said = &whole;
    match said.tag {
        "animateMotion" => return motion(said),
        "animateTransform" => return transform(said),
        _ => {}
    }
    let name = (said.attribute)("attributeName")?;
    let name = name.trim();
    let name = if name == "xlink:href" { "href" } else { name };
    let function = Function::of(said, false)?;
    let is_css = COLORS.contains(&name)
        || NUMBERS.contains(&name)
        || LENGTHS.contains(&name)
        || WORDS.contains(&name);
    let is_word = WORDS.contains(&name) || NAMED.contains(&name);
    let adds = matches!(function.how, How::By | How::FromBy);
    if is_word && adds {
        return None;
    }
    let values = &function.values;
    let is_path = name == "d";
    let far = |at: usize| far(&values[at], &values[at + 1], is_path);
    let (from, to, share) = function.at(said.share, is_word, &far);
    if !is_css {
        let is_known = COUNTED.contains(&name) || NAMED.contains(&name);
        let is_said = (said.attribute)("attributeType").as_deref() == Some("CSS");
        if !is_known || is_said {
            return None;
        }
        let change = match is_word {
            true if share > 0.5 || function.how == How::Values && share == 1.0 => {
                Change::Is(to.clone())
            }
            true => Change::Is(from?.clone()),
            false => numbers(&function, (from, to, share), said.repeat, is_path),
        };
        return Some(Does::Attribute(name.to_string(), change));
    }
    let text = |value: &String| {
        let value = with_unit(name, value);
        Text::from(format!("{name}: {value}").as_str())
    };
    let of = Of::Property(Property(longhand(name)));
    let layer = |from: Option<Text>, to: Option<Text>, composite, share| Layer {
        of,
        from,
        to,
        composites: [composite; 2],
        share,
        is_transition: false,
    };
    let composite = if function.adds {
        Composite::Add
    } else {
        Composite::Replace
    };
    let mut layers = Vec::new();
    match function.how {
        _ if is_word => {
            let text = if share > 0.5 {
                Some(text(to))
            } else {
                from.map(text)
            };
            layers.push(layer(text.clone(), text, Composite::Replace, 0.0));
        }
        How::FromBy => {
            let from = from.map(text);
            layers.push(layer(from.clone(), from, composite, 0.0));
            layers.push(layer(None, Some(text(to)), Composite::Add, share));
        }
        _ => layers.push(layer(from.map(text), Some(text(to)), composite, share)),
    }
    if function.gathers && said.repeat > 0 && !is_word {
        let count = f64::from(said.repeat);
        let last = Some(text(function.last()));
        layers.push(layer(None, last, Composite::Add, count));
    }
    Some(Does::Layers(layers))
}

fn numbers(
    function: &Function,
    (from, to, share): (Option<&String>, &String, f64),
    repeat: u32,
    is_path: bool,
) -> Change {
    Change::Numbers {
        from: from.cloned(),
        to: to.clone(),
        by: (function.how == How::FromBy).then(|| to.clone()),
        share,
        last: function.last().clone(),
        repeat: if function.gathers { repeat } else { 0 },
        adds: function.adds,
        is_path,
    }
}

/// A text with numbers in it, each with its unit.
#[derive(Clone, PartialEq, Debug)]
enum Part {
    Number(f64, String),
    Word(String),
}

fn read(text: &str, is_path: bool) -> Vec<Part> {
    match is_path {
        true => of_path(text),
        false => parts(text),
    }
}

/// Path data, whose commands are the words. The flags of an arc are words as well, which nothing is between.
fn of_path(text: &str) -> Vec<Part> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let segments = svg_path::absolute(&svg_path::begun(&units).0);
    let mut all = Vec::new();
    for segment in segments {
        let arguments = segment.command_arguments();
        all.push(Part::Word(char::from(segment.command).to_string()));
        for (at, v) in arguments.iter().enumerate() {
            all.push(match segment.command == b'A' && (at == 3 || at == 4) {
                true => Part::Word(v.to_string()),
                false => Part::Number(f64::from(*v), String::new()),
            });
        }
    }
    all
}

fn parts(text: &str) -> Vec<Part> {
    let bytes = text.as_bytes();
    let mut all = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let c = bytes[at];
        if c.is_ascii_whitespace() || c == b',' {
            at += 1;
            continue;
        }
        let is_number = c.is_ascii_digit() || b"+-.".contains(&c);
        let from = at;
        at += 1;
        if !is_number {
            while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b',' {
                at += 1;
            }
            all.push(Part::Word(text[from..at].to_string()));
            continue;
        }
        let mut has_point = c == b'.';
        while at < bytes.len() {
            match bytes[at] {
                b'0'..=b'9' => {}
                b'.' if !has_point => has_point = true,
                b'e' | b'E' => {
                    let sign = bytes.get(at + 1).is_some_and(|c| b"+-".contains(c));
                    let digit = at + 1 + usize::from(sign);
                    if !bytes.get(digit).is_some_and(u8::is_ascii_digit) {
                        break;
                    }
                    at = digit;
                    has_point = true;
                }
                _ => break,
            }
            at += 1;
        }
        let end = at;
        while at < bytes.len() && (bytes[at].is_ascii_alphabetic() || bytes[at] == b'%') {
            at += 1;
        }
        let unit = &text[end..at];
        // A pixel is what a number without a unit is of.
        let unit = if unit == "px" { "" } else { unit };
        match text[from..end].parse() {
            Ok(v) => all.push(Part::Number(v, unit.to_string())),
            Err(_) => all.push(Part::Word(text[from..at].to_string())),
        }
    }
    all
}

/// The sum of two that have the same numbers, each so many times. None where they have not.
fn sum(one: &[Part], by: f64, other: &[Part], more: f64) -> Option<Vec<Part>> {
    if one.len() != other.len() {
        return None;
    }
    let both = one.iter().zip(other).map(|(a, b)| match (a, b) {
        (Part::Number(a, unit), Part::Number(b, of)) if unit == of => {
            Some(Part::Number(a * by + b * more, unit.clone()))
        }
        (a, b) => (a == b).then(|| a.clone()),
    });
    both.collect()
}

impl Change {
    /// The attribute, where it is this without the change.
    pub fn on(&self, base: Option<&str>) -> Option<String> {
        let (from, to, by, share, last, repeat, adds, read) = match self {
            Change::Is(text) => return Some(text.clone()),
            Change::Transform(text, adds) => {
                let base = base.filter(|_| *adds).unwrap_or_default();
                return Some(format!("{base} {text}").trim().to_string());
            }
            Change::Numbers {
                from,
                to,
                by,
                share,
                last,
                repeat,
                adds,
                is_path,
            } => {
                let read = |text: &str| read(text, *is_path);
                let (to, last) = (read(to), read(last));
                (from, to, by, *share, last, *repeat, *adds, read)
            }
        };
        let base = base.map(read);
        let nothing = || sum(&to, 0.0, &to, 0.0).expect("they are the same");
        let start = match (from, &base) {
            (Some(from), _) => read(from),
            (None, Some(base)) if !adds => base.clone(),
            (None, _) => nothing(),
        };
        let end = match by {
            Some(_) => sum(&start, 1.0, &to, 1.0)?,
            None => to.clone(),
        };
        let mut own = match sum(&start, 1.0 - share, &end, share) {
            Some(own) => own,
            None if share < 0.5 => start,
            None => end,
        };
        if repeat > 0 {
            own = sum(&own, 1.0, &last, repeat.into()).unwrap_or(own);
        }
        if adds && let Some(base) = &base {
            own = sum(base, 1.0, &own, 1.0).unwrap_or(own);
        }
        let words = own.iter().map(|part| match part {
            Part::Number(v, unit) => format!("{}{unit}", *v as f32),
            Part::Word(word) => word.clone(),
        });
        Some(words.collect::<Vec<_>>().join(" "))
    }
}

fn point(text: &str) -> Option<[f64; 2]> {
    match parts(text)[..] {
        [Part::Number(x, _), Part::Number(y, _)] => Some([x, y]),
        _ => None,
    }
}

/// §19.2.14 The animateTransform element of SVG 1.1: three numbers of one function.
fn transform(said: &Said<'_>) -> Option<Does> {
    let attribute = said.attribute;
    let name = attribute("attributeName")?;
    let names = ["transform", "gradientTransform", "patternTransform"];
    if !names.contains(&name.trim()) || attribute("attributeType").as_deref() == Some("CSS") {
        return None;
    }
    let kind = attribute("type").unwrap_or_else(|| "translate".to_string());
    let read = |text: &String| -> Option<[f64; 3]> {
        let mut numbers = Vec::new();
        for part in parts(text) {
            match part {
                Part::Number(v, unit) if unit.is_empty() => numbers.push(v),
                _ => return None,
            }
        }
        Some(match (&kind[..], &numbers[..]) {
            ("translate", [x]) => [*x, 0.0, 0.0],
            ("translate" | "scale", [x, y]) => [*x, *y, 0.0],
            ("scale", [by]) => [*by, *by, 0.0],
            ("rotate", [by]) => [*by, 0.0, 0.0],
            ("rotate", [by, x, y]) => [*by, *x, *y],
            ("skewX" | "skewY", [by]) => [*by, 0.0, 0.0],
            _ => return None,
        })
    };
    let function = Function::of(said, false)?;
    let values: Option<Vec<[f64; 3]>> = function.values.iter().map(read).collect();
    let values = values?;
    let far = |at: usize| {
        let all = [0, 1, 2].map(|i| values[at][i] - values[at + 1][i]);
        match &kind[..] {
            "rotate" => all[0].abs(),
            _ => all.iter().map(|v| v * v).sum::<f64>().sqrt(),
        }
    };
    let (from, to, share) = function.at(said.share, false, &far);
    let nothing = if kind == "scale" {
        [1.0, 1.0, 0.0]
    } else {
        [0.0; 3]
    };
    let is_sum = matches!(function.how, How::By | How::FromBy);
    let from = match from {
        Some(from) => read(from)?,
        // Of a sum it is nothing, and `to` alone begins with what is beneath.
        None => match is_sum {
            true => [0.0; 3],
            false => nothing,
        },
    };
    let mut to = read(to)?;
    if is_sum {
        to = [0, 1, 2].map(|i| to[i] + from[i]);
    }
    let last = match is_sum {
        true => to,
        false => *values.last()?,
    };
    let repeat = if function.gathers { said.repeat } else { 0 };
    let own = [0, 1, 2].map(|i| {
        let own = from[i] + (to[i] - from[i]) * share;
        (own + last[i] * f64::from(repeat)) as f32
    });
    let [a, x, y] = own;
    let text = match &kind[..] {
        "translate" | "scale" => format!("{kind}({a} {x})"),
        "rotate" => format!("rotate({a} {x} {y})"),
        kind => format!("{kind}({a})"),
    };
    let change = Change::Transform(text, function.adds);
    Some(Does::Attribute(name.trim().to_string(), change))
}

/// §19.2.13 The animateMotion element of SVG 1.1, whose map stands before the element's own transform: a place and the sine and the cosine of
/// a turn as six numbers.
fn motion(said: &Said<'_>) -> Option<Does> {
    let attribute = said.attribute;
    let text = said.path.clone().or_else(|| attribute("path"));
    let path = text.and_then(|text| {
        let say = |name: &str| (name == "d").then(|| text.clone());
        Figure::of_attributes("path", &say)
    });
    let path = path.filter(|path: &Path| path.length(1.0) > 0.0 || path.bounds().is_some());
    let function = Function::of(said, path.is_some())?;
    let repeat = f64::from(if function.gathers { said.repeat } else { 0 });
    let slope = |[x, y]: [f64; 2]| math::atan2(y, x).to_degrees();
    let (mut at, mut turn) = match path {
        Some(path) => {
            let whole = path.length(1.0);
            let far = whole * function.single(said.share) as f32;
            let point = |far: f32| {
                let at = path.point_at(far.clamp(0.0, whole), 1.0)?;
                Some([at.x, at.y].map(f64::from))
            };
            let (at, last) = (point(far)?, point(whole)?);
            let step = (whole / 1000.0).min(0.05);
            let (before, behind) = (point(far - step)?, point(far + step)?);
            let turn = slope([behind[0] - before[0], behind[1] - before[1]]);
            ([0, 1].map(|axis| at[axis] + last[axis] * repeat), turn)
        }
        None => {
            let values: Option<Vec<[f64; 2]>> =
                function.values.iter().map(|value| point(value)).collect();
            let values = values?;
            let far = |at: usize| {
                let [x, y] = [0, 1].map(|axis| values[at][axis] - values[at + 1][axis]);
                math::hypot(x, y)
            };
            let (from, to, share) = function.at(said.share, false, &far);
            let from = from.map_or(Some([0.0; 2]), |from| point(from))?;
            let mut to = point(to)?;
            let mut last = *values.last()?;
            if function.how == How::FromBy {
                to = [from[0] + to[0], from[1] + to[1]];
                last = to;
            }
            let way = [to[0] - from[0], to[1] - from[1]];
            let at = [0, 1].map(|axis| from[axis] + way[axis] * share + last[axis] * repeat);
            (at, slope(way))
        }
    };
    turn = match attribute("rotate").as_deref() {
        Some("auto") => turn,
        Some("auto-reverse") => turn + 180.0,
        _ => 0.0,
    };
    let turn = turn.to_radians();
    let (sin, cos) = (math::sin(turn), math::cos(turn));
    at = at.map(|v| v + 0.0);
    let text = [cos, sin, -sin, cos, at[0], at[1]].map(|v| (v as f32).to_string());
    let change = Change::Transform(text.join(" "), function.adds);
    Some(Does::Attribute(MOTION.to_string(), change))
}

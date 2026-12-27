//! css-shapes-1 §3 Basic Shapes, as `clip-path` has them (css-masking-1 §5.1): of a box what lies in one.
//!
//! Residual. Not covered: the round corners of a `polygon()`, and a margin in percent, which a `margin-box` leaves out. The next diffs build:
//! its corners as arcs, and the margins that a fragment had. Absence shows as: such a polygon with sharp corners.

use crate::fragment::{Fragment, Point};
use crate::order::Unit;
use crate::place::Laid;
use crate::style::Sides;
use crate::unit::LayoutUnit;
use renderer_css::grammar::Grammar;
use renderer_css::numeric::Unit as Measure;
use renderer_css::style::{Computed, Style};
use renderer_css::svg_path::{self, Segment};
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;

/// Its left and upper edge, and its right and lower one.
pub type Rect = [f32; 4];

/// For each corner from the left upper one on as the clock goes, along its row and down.
pub type Radii = [[f32; 2]; 4];

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    Rounded(Rect, Radii),
    Oval(Rect),
    /// From this corner.
    Path {
        corner: [f32; 2],
        segments: Vec<Segment>,
        is_even_odd: bool,
    },
}

/// What a style cuts its box to.
#[derive(Clone, PartialEq, Debug)]
pub enum Cut {
    Shape(Shape),
    /// One of the boxes that it has, with its corners.
    Box(Shape),
    /// An element of SVG.
    Named(String),
}

/// A box as a shape may refer to it: css-masking-1 §5.1 `<geometry-box>`.
pub struct Edges {
    pub border: Rect,
    /// Of the border box.
    pub radii: Radii,
    /// How wide its margins, borders and paddings are.
    pub sides: [Sides<f32>; 3],
}

impl Edges {
    /// Those of a box in the space that it stands in.
    pub fn of(laid: Laid<'_>, unit: Unit) -> Edges {
        let (own, fragment): (_, &Fragment) = (unit.style(laid), unit.fragment(laid));
        let pixels = |side: LayoutUnit| side.pixels() as f32;
        let [x, y] = unit.at.map(pixels);
        let [width, height] = fragment.size.map(pixels);
        let style = unit.shown(laid).style.as_deref();
        let margin = |name: &str| {
            let margin = style.map(|style| style.named(name));
            let is_plain = |(number, unit): (f64, Measure)| {
                (unit != Measure::Percent).then_some(number as f32)
            };
            let number = margin.and_then(Computed::number).and_then(is_plain);
            number.unwrap_or(0.0)
        };
        let margins = ["margin-top", "margin-right", "margin-bottom", "margin-left"].map(margin);
        Edges {
            border: [x, y, x + width, y + height],
            radii: style.map_or([[0.0; 2]; 4], |style| rounded(style, [width, height])),
            sides: [
                margins,
                own.border.map(pixels),
                fragment.padding.map(pixels),
            ],
        }
    }

    /// The border box.
    pub fn rounded(&self) -> Shape {
        Shape::Rounded(self.border, self.radii)
    }

    /// The box of a keyword, whose corners are as round as those of the border box leave them.
    fn named(&self, word: &str) -> (Rect, Radii) {
        let [margins, borders, paddings] = self.sides;
        let less = match word {
            "margin-box" => margins.map(|side| -side),
            "padding-box" => borders,
            "content-box" | "fill-box" => {
                [0, 1, 2, 3].map(|side: usize| borders[side] + paddings[side])
            }
            _ => [0.0; 4],
        };
        let [top, right, bottom, left] = less;
        let [x, y, end, below] = self.border;
        let by = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let radii = [0, 1, 2, 3].map(|corner: usize| {
            let own = [0, 1].map(|axis: usize| match self.radii[corner][axis] {
                0.0 => 0.0,
                radius => (radius - by[corner][axis]).max(0.0),
            });
            if own.contains(&0.0) { [0.0; 2] } else { own }
        });
        ([x + left, y + top, end - right, below - bottom], radii)
    }
}

const CORNERS: [&str; 4] = [
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
];

/// Whether a box of the style may have a round corner.
pub fn is_round(style: &Style) -> bool {
    let is_none = |name: &str| {
        let value = style.named(name);
        let zero = |item: &Item| matches!(value.values().number(*item), Some((0.0, _)));
        value.items().iter().all(zero)
    };
    !CORNERS.iter().all(|name| is_none(name))
}

/// css-backgrounds-3 §4.1: the radii of a border box of this size.
fn rounded(style: &Style, size: [f32; 2]) -> Radii {
    let radii = CORNERS.map(|name| {
        let value = style.named(name);
        let of = |axis: usize| {
            let all = Computed::lengths_of(value.values(), value.items(), f64::from(size[axis]));
            all.get(axis).or(all.first()).map_or(0.0, |v| *v as f32)
        };
        [of(0), of(1)]
    });
    fitting(size, radii)
}

/// css-backgrounds-3 §4.5 Overlapping Curves.
fn fitting([width, height]: [f32; 2], radii: Radii) -> Radii {
    let sums = [
        (width, radii[0][0] + radii[1][0]),
        (height, radii[1][1] + radii[2][1]),
        (width, radii[2][0] + radii[3][0]),
        (height, radii[3][1] + radii[0][1]),
    ];
    let over = sums.iter().filter(|(side, sum)| sum > side);
    let factor = over.fold(1.0f32, |least, (side, sum)| least.min(side / sum));
    radii.map(|radius| match radius.iter().all(|r| *r > 0.0) {
        true => radius.map(|r| r * factor),
        false => [0.0; 2],
    })
}

fn name(item: &Item) -> &'static str {
    match item {
        Item::Keyword(own) | Item::Function(own, _) => Grammar::get().keywords.name(*own),
        _ => "",
    }
}

/// The items of a function that are still to be read, within a reference box of this size.
struct Reader<'v> {
    values: &'v Values,
    items: &'v [Item],
    size: [f32; 2],
}

impl<'v> Reader<'v> {
    fn word(&mut self, words: &[&str]) -> Option<&'static str> {
        let own = name(self.items.first()?);
        words.contains(&own).then(|| {
            self.items = &self.items[1..];
            own
        })
    }

    fn mark(&mut self, mark: Item) -> bool {
        let is_there = self.items.first() == Some(&mark);
        self.items = &self.items[usize::from(is_there)..];
        is_there
    }

    /// A length, of which a hundred percent are so many pixels. None where none is next.
    fn length(&mut self, whole: f32) -> Option<f32> {
        match self.items.first()? {
            Item::Keyword(_) | Item::Comma | Item::Slash => return None,
            _ => {}
        }
        let (own, rest) = self.items.split_at(behind(self.items, 0));
        self.items = rest;
        Some(Computed::length_of(self.values, own, f64::from(whole)) as f32)
    }

    fn pair(&mut self) -> [f32; 2] {
        self.size.map(|whole| self.length(whole).unwrap_or(0.0))
    }

    /// `at <position>`, or else the middle.
    fn middle(&mut self) -> [f32; 2] {
        match self.word(&["at"]) {
            Some(_) => self.pair(),
            None => self.size.map(|side| side / 2.0),
        }
    }

    /// Of one to four values that for each side or corner.
    fn four(&mut self, whole: [f32; 4]) -> [f32; 4] {
        let start = self.items;
        let mut count = 0;
        while count < 4 && self.length(0.0).is_some() {
            count += 1;
        }
        let rest = std::mem::replace(&mut self.items, start);
        let of = |at: usize| match (at, count) {
            (_, 0 | 1) => 0,
            (3, 2 | 3) => 1,
            (2, 2) => 0,
            _ => at,
        };
        let four = [0, 1, 2, 3].map(|at: usize| {
            self.items = start;
            (0..of(at)).for_each(|_| {
                self.length(0.0);
            });
            self.length(whole[at]).unwrap_or(0.0)
        });
        self.items = rest;
        four
    }

    /// §3.1.1 `round <'border-radius'>`.
    fn radii(&mut self, inner: [f32; 2]) -> Radii {
        if self.word(&["round"]).is_none() {
            return [[0.0; 2]; 4];
        }
        let [width, height] = self.size;
        let first = self.items;
        let mut across = self.four([width; 4]);
        let down = match self.mark(Item::Slash) {
            true => self.four([height; 4]),
            false => {
                let rest = std::mem::replace(&mut self.items, first);
                let down = self.four([height; 4]);
                self.items = rest;
                down
            }
        };
        across.iter_mut().for_each(|r| *r = r.max(0.0));
        fitting(
            inner,
            [0, 1, 2, 3].map(|at: usize| [across[at], down[at].max(0.0)]),
        )
    }

    /// §3.1 inset(), as which `rect()` and `xywh()` are computed.
    fn inset(&mut self) -> Shape {
        let [width, height] = self.size;
        let mut sides = self.four([height, width, height, width]);
        // Two that have more than all leave nothing between them.
        for (one, other, whole) in [(0, 2, height), (3, 1, width)] {
            let sum = sides[one] + sides[other];
            if sum > whole && sum > 0.0 {
                let by = whole / sum;
                (sides[one], sides[other]) = (sides[one] * by, sides[other] * by);
            }
        }
        let [top, right, bottom, left] = sides;
        let rect = [left, top, width - right, height - bottom];
        let inner = [rect[2] - rect[0], rect[3] - rect[1]];
        Shape::Rounded(rect, self.radii(inner))
    }

    /// §3.2: the radii of a circle or an ellipse, by where its middle is.
    fn oval(&mut self, is_circle: bool) -> Shape {
        const WORDS: [&str; 4] = [
            "closest-side",
            "farthest-side",
            "closest-corner",
            "farthest-corner",
        ];
        let [width, height] = self.size;
        let whole = match is_circle {
            true => [((width * width + height * height) / 2.0).sqrt(); 2],
            false => self.size,
        };
        let mut said = [Err("closest-side"); 2];
        for (own, whole) in said.iter_mut().zip(whole).take(2 - usize::from(is_circle)) {
            if let Some(word) = self.word(&WORDS) {
                *own = Err(word);
            } else if let Some(length) = self.length(whole) {
                *own = Ok(length);
            }
        }
        if is_circle {
            said[1] = said[0];
        }
        let middle = self.middle();
        let to_side = [0, 1].map(|axis: usize| {
            let (one, other) = (middle[axis].abs(), (self.size[axis] - middle[axis]).abs());
            [one.min(other), one.max(other)]
        });
        let radius = |axis: usize| {
            let word = match said[axis] {
                Ok(length) => return length.max(0.0),
                Err(word) => word,
            };
            let is_far = usize::from(word.starts_with("farthest"));
            let [x, y] = to_side.map(|of| of[is_far]);
            match (is_circle, word.ends_with("corner")) {
                (true, true) => (x * x + y * y).sqrt(),
                (true, false) if is_far == 1 => x.max(y),
                (true, false) => x.min(y),
                (false, true) => [x, y][axis] * std::f32::consts::SQRT_2,
                (false, false) => [x, y][axis],
            }
        };
        let [across, down] = [radius(0), radius(1)];
        let [x, y] = middle;
        Shape::Oval([x - across, y - down, x + across, y + down])
    }

    /// §3.3 polygon().
    fn polygon(&mut self) -> Shape {
        let is_even_odd = self.word(&["evenodd", "nonzero"]) == Some("evenodd");
        if self.word(&["round"]).is_some() {
            self.length(0.0);
        }
        self.mark(Item::Comma);
        let mut segments = Vec::new();
        while !self.items.is_empty() {
            let command = if segments.is_empty() { b'M' } else { b'L' };
            segments.push(segment(command, &self.pair()));
            if !self.mark(Item::Comma) {
                break;
            }
        }
        segments.push(segment(b'Z', &[]));
        Shape::Path {
            corner: [0.0; 2],
            segments,
            is_even_odd,
        }
    }

    /// §3.5 path().
    fn path(&mut self) -> Option<Shape> {
        let is_even_odd = self.word(&["evenodd", "nonzero"]) == Some("evenodd");
        self.mark(Item::Comma);
        let Item::String(at) = self.items.first()? else {
            return None;
        };
        let units: Vec<u16> = self.values.texts[*at as usize].units().collect();
        Some(Shape::Path {
            corner: [0.0; 2],
            segments: svg_path::absolute(&svg_path::parse(&units)?),
            is_even_odd,
        })
    }

    /// §3.6: a control point of a command that goes from one place to another.
    fn control(&mut self, is_by: bool, [from, to]: [[f32; 2]; 2]) -> [f32; 2] {
        let by = self.pair();
        let base = match self.word(&["from"]) {
            Some(_) => self.word(&["start", "end", "origin"]),
            None if is_by => Some("start"),
            None => None,
        };
        let base = match base {
            Some("start") => from,
            Some("end") => to,
            _ => [0.0; 2],
        };
        [by[0] + base[0], by[1] + base[1]]
    }

    /// §3.6 shape().
    fn shape(&mut self) -> Shape {
        let is_even_odd = self.word(&["evenodd", "nonzero"]) == Some("evenodd");
        self.word(&["from"]);
        let mut at = self.pair();
        let mut begin = at;
        let mut segments = vec![segment(b'M', &at)];
        while self.mark(Item::Comma) {
            let command = self.items.first().map_or("", name);
            self.items = self.items.get(1..).unwrap_or_default();
            let from = at;
            if command == "close" {
                segments.push(segment(b'Z', &[]));
                at = begin;
                continue;
            }
            let is_by = self.word(&["to", "by"]) == Some("by");
            let axes = match command {
                "hline" => [true, false],
                "vline" => [false, true],
                _ => [true; 2],
            };
            for axis in [0, 1] {
                if axes[axis] {
                    let v = self.length(self.size[axis]).unwrap_or(0.0);
                    at[axis] = if is_by { from[axis] + v } else { v };
                }
            }
            let ends = [from, at];
            segments.push(match command {
                "move" => {
                    begin = at;
                    segment(b'M', &at)
                }
                "curve" | "smooth" => {
                    let mut all = Vec::new();
                    if self.word(&["with"]).is_some() {
                        all.extend(self.control(is_by, ends));
                        if self.mark(Item::Slash) {
                            all.extend(self.control(is_by, ends));
                        }
                    }
                    let command = match (command, all.len()) {
                        ("curve", 4) => b'C',
                        ("curve", _) => b'Q',
                        (_, 2) => b'S',
                        _ => b'T',
                    };
                    all.extend(at);
                    segment(command, &all)
                }
                "arc" => self.arc(at),
                _ => segment(b'L', &at),
            });
        }
        Shape::Path {
            corner: [0.0; 2],
            segments,
            is_even_odd,
        }
    }

    fn arc(&mut self, to: [f32; 2]) -> Segment {
        let [width, height] = self.size;
        let one = ((width * width + height * height) / 2.0).sqrt();
        self.word(&["of"]);
        let start = self.items;
        let mut radii = [self.length(one).unwrap_or(0.0); 2];
        if let Some(down) = self.length(height) {
            let rest = std::mem::replace(&mut self.items, start);
            radii = [self.length(width).unwrap_or(0.0), down];
            self.items = rest;
        }
        let (mut is_large, mut is_clockwise, mut angle) = (0.0, 0.0, 0.0);
        while let Some(word) = self.word(&["cw", "ccw", "large", "small", "rotate"]) {
            match word {
                "cw" => is_clockwise = 1.0,
                "large" => is_large = 1.0,
                "rotate" => {
                    let number = self
                        .items
                        .first()
                        .and_then(|item| self.values.number(*item));
                    angle = number.map_or(0.0, |(angle, _)| angle as f32);
                    self.items = self.items.get(1..).unwrap_or_default();
                }
                _ => {}
            }
        }
        let [across, down] = radii;
        segment(
            b'A',
            &[across, down, angle, is_large, is_clockwise, to[0], to[1]],
        )
    }
}

fn segment(command: u8, own: &[f32]) -> Segment {
    let mut arguments = [0.0; 7];
    arguments[..own.len()].copy_from_slice(own);
    Segment { command, arguments }
}

impl Edges {
    /// Those of what has no box, as an element in an SVG.
    pub fn plain(border: Rect) -> Edges {
        Edges {
            border,
            radii: [[0.0; 2]; 4],
            sides: [[0.0; 4]; 3],
        }
    }
}

/// So many lines stand for a curve where a point is looked for.
const PARTS: usize = 64;

/// The corners of the lines that go along a path, by what is closed.
fn corners(segments: &[Segment]) -> Vec<Vec<[f32; 2]>> {
    let mut all: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut at = [0.0; 2];
    let mut last = (b'M', [0.0; 2]);
    for segment in svg_path::absolute(segments) {
        let a = segment.arguments;
        let spot = |i: usize| [a[i], a[i + 1]];
        let mirrored = |kind: u8| match last.0 == kind {
            true => [2.0 * at[0] - last.1[0], 2.0 * at[1] - last.1[1]],
            false => at,
        };
        let mut curve = |points: &[[f32; 2]]| {
            let own = all.last_mut().expect("a path begins with a move");
            own.extend((1..=PARTS).map(|part| {
                let t = part as f32 / PARTS as f32;
                let mut points = points.to_vec();
                while points.len() > 1 {
                    let pairs = points.windows(2);
                    let between = pairs.map(|pair| {
                        [0, 1]
                            .map(|axis: usize| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * t)
                    });
                    points = between.collect();
                }
                points[0]
            }));
        };
        let (kind, control, to) = match segment.command {
            b'M' => {
                all.push(vec![spot(0)]);
                (b'M', at, spot(0))
            }
            b'Z' => {
                let begin = all.last().map_or([0.0; 2], |own| own[0]);
                all.push(vec![begin]);
                (b'Z', at, begin)
            }
            b'C' => {
                curve(&[at, spot(0), spot(2), spot(4)]);
                (b'C', spot(2), spot(4))
            }
            b'S' => {
                curve(&[at, mirrored(b'C'), spot(0), spot(2)]);
                (b'C', spot(0), spot(2))
            }
            b'Q' => {
                curve(&[at, spot(0), spot(2)]);
                (b'Q', spot(0), spot(2))
            }
            b'T' => {
                let control = mirrored(b'Q');
                curve(&[at, control, spot(0)]);
                (b'Q', control, spot(0))
            }
            b'A' => {
                let own = all.last_mut().expect("a path begins with a move");
                own.extend(along_arc(at, a));
                (b'A', at, spot(5))
            }
            command => {
                let to = match command {
                    b'H' => [a[0], at[1]],
                    b'V' => [at[0], a[0]],
                    _ => spot(0),
                };
                all.last_mut().expect("a path begins with a move").push(to);
                (b'L', at, to)
            }
        };
        (last, at) = ((kind, control), to);
    }
    all
}

/// svg-2 §B.2.4 Conversion from endpoint to center parameterization.
fn along_arc(from: [f32; 2], arguments: [f32; 7]) -> Vec<[f32; 2]> {
    let end = [arguments[5], arguments[6]];
    let [mut rx, mut ry, angle, is_large, is_clockwise, x, y] = arguments.map(f64::from);
    (rx, ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == end {
        return vec![end];
    }
    let turned = |v: f64| [math::sin(v), math::cos(v)];
    let [sin, cos] = turned(angle.to_radians());
    let from = from.map(f64::from);
    let half = [(from[0] - x) / 2.0, (from[1] - y) / 2.0];
    let own = [cos * half[0] + sin * half[1], cos * half[1] - sin * half[0]];
    let square = |v: f64| v * v;
    let over = square(own[0] / rx) + square(own[1] / ry);
    if over > 1.0 {
        (rx, ry) = (rx * over.sqrt(), ry * over.sqrt());
    }
    let (a, b) = (square(rx * own[1]), square(ry * own[0]));
    let by = ((square(rx * ry) - a - b) / (a + b)).max(0.0).sqrt();
    let by = if (is_large != 0.0) == (is_clockwise != 0.0) {
        -by
    } else {
        by
    };
    let middle = [by * rx * own[1] / ry, -by * ry * own[0] / rx];
    let turn = |x: f64, y: f64| math::atan2((y - middle[1]) / ry, (x - middle[0]) / rx);
    let begin = turn(own[0], own[1]);
    let mut far = turn(-own[0], -own[1]) - begin;
    let whole = std::f64::consts::TAU;
    if is_clockwise != 0.0 && far < 0.0 {
        far += whole;
    } else if is_clockwise == 0.0 && far > 0.0 {
        far -= whole;
    }
    let center = [
        cos * middle[0] - sin * middle[1] + (from[0] + x) / 2.0,
        sin * middle[0] + cos * middle[1] + (from[1] + y) / 2.0,
    ];
    let one = |part: usize| {
        let [down, across] = turned(begin + far * part as f64 / PARTS as f64);
        let (across, down) = (rx * across, ry * down);
        let at = [cos * across - sin * down, sin * across + cos * down];
        [(center[0] + at[0]) as f32, (center[1] + at[1]) as f32]
    };
    (1..=PARTS).map(one).collect()
}

impl Shape {
    /// Whether a square of a pixel with its corner at a point has a part of a box: HitTestLocation, as Chrome 159 has it.
    pub fn is_met(&self, [x, y]: [f32; 2]) -> bool {
        let Shape::Rounded([left, top, right, bottom], _) = *self else {
            return self.holds([x, y]);
        };
        // The point of the square that is nearest to the middle.
        let near = |v: f32, from: f32, to: f32| ((from + to) / 2.0).clamp(v, v + 1.0);
        self.holds([near(x, left, right), near(y, top, bottom)])
    }

    /// Whether a point lies in it.
    pub fn holds(&self, [x, y]: [f32; 2]) -> bool {
        let is_in = |[left, top, right, bottom]: Rect| {
            (left..right).contains(&x) && (top..bottom).contains(&y)
        };
        let within = |x: f32, y: f32| x * x + y * y <= 1.0;
        match self {
            Shape::Rounded(of, radii) => {
                let [left, top, right, bottom] = *of;
                let ends = [[left, top], [right, top], [right, bottom], [left, bottom]];
                let signs = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];
                let mut corners = ends.iter().zip(signs).zip(radii);
                is_in(*of)
                    && corners.all(|((end, sign), [across, down])| {
                        // How far the point is from the middle of the corner's curve, out to the corner.
                        let x = (end[0] - x) * sign[0] + across;
                        let y = (end[1] - y) * sign[1] + down;
                        x <= 0.0 || y <= 0.0 || within(x / across, y / down)
                    })
            }
            Shape::Oval(of) => {
                let [left, top, right, bottom] = *of;
                let half = [(right - left) / 2.0, (bottom - top) / 2.0];
                is_in(*of) && within((x - left) / half[0] - 1.0, (y - top) / half[1] - 1.0)
            }
            Shape::Path {
                corner,
                segments,
                is_even_odd,
            } => {
                let (x, y) = (x - corner[0], y - corner[1]);
                let mut turns = 0;
                for own in corners(segments) {
                    let next = own.iter().cycle().skip(1);
                    for (from, to) in own.iter().zip(next) {
                        let is_down = from[1] <= y;
                        if is_down == (to[1] <= y) {
                            continue;
                        }
                        let at = from[0] + (y - from[1]) / (to[1] - from[1]) * (to[0] - from[0]);
                        if at > x {
                            turns += if is_down { 1 } else { -1 };
                        }
                    }
                }
                match is_even_odd {
                    true => turns % 2 != 0,
                    false => turns != 0,
                }
            }
        }
    }

    fn moved(self, by: [f32; 2]) -> Shape {
        let rect = |[left, top, right, bottom]: Rect| {
            [left + by[0], top + by[1], right + by[0], bottom + by[1]]
        };
        match self {
            Shape::Rounded(of, radii) => Shape::Rounded(rect(of), radii),
            Shape::Oval(of) => Shape::Oval(rect(of)),
            Shape::Path {
                corner,
                segments,
                is_even_odd,
            } => Shape::Path {
                corner: [corner[0] + by[0], corner[1] + by[1]],
                segments,
                is_even_odd,
            },
        }
    }
}

/// css-masking-1 §5.1: what `clip-path` leaves of an element with such a box. None where it leaves all of it.
pub fn cut(style: &Style, edges: impl FnOnce() -> Edges) -> Option<Cut> {
    let value = style.named("clip-path");
    let (items, values) = (value.items(), value.values());
    if let Some(Item::Url(at)) = items.first() {
        return Some(Cut::Named(values.texts[*at as usize].to_string()));
    }
    let end = behind(items, 0);
    let (first, rest) = items.split_at(end);
    let word = match (first.first()?, rest.first()) {
        (Item::Keyword(_), _) if name(&first[0]) == "none" => return None,
        (Item::Keyword(_), _) => name(&first[0]),
        (_, Some(word)) => name(word),
        _ => "border-box",
    };
    let (rect, radii) = edges().named(word);
    let Item::Function(..) = first[0] else {
        return Some(Cut::Box(Shape::Rounded(rect, radii)));
    };
    let size = [rect[2] - rect[0], rect[3] - rect[1]].map(|side| side.max(0.0));
    let mut reader = Reader {
        values,
        items: &first[1..],
        size,
    };
    let shape = match name(&first[0]) {
        "inset" => reader.inset(),
        "circle" => reader.oval(true),
        "ellipse" => reader.oval(false),
        "polygon" => reader.polygon(),
        "path" => reader.path()?,
        "shape" => reader.shape(),
        _ => unreachable!("a shape is computed as one of these"),
    };
    Some(Cut::Shape(shape.moved([rect[0], rect[1]])))
}

/// css-masking-1 §6.2 `clip`: what it leaves of a box of this size that is out of the flow, from the left on, from the corner of its border
/// box. None where it leaves all of it. What ends before it begins is nothing.
pub fn clipped(style: &Style, size: Point) -> Option<[LayoutUnit; 4]> {
    let value = style.named("clip");
    let [Item::Function(..), sides @ ..] = value.items() else {
        return None;
    };
    let sides = sides.iter().filter(|item| **item != Item::Comma);
    let side = |item: &Item| Some(LayoutUnit::nearest(value.values().number(*item)?.0));
    let sides: Vec<Option<LayoutUnit>> = sides.map(side).collect();
    let [top, right, bottom, left] = sides[..] else {
        unreachable!("the grammar has four sides");
    };
    let [left, top] = [left, top].map(Option::unwrap_or_default);
    let end = |end: Option<LayoutUnit>, size, start: LayoutUnit| end.unwrap_or(size).max(start);
    Some([
        left,
        top,
        end(right, size[0], left),
        end(bottom, size[1], top),
    ])
}

//! SVG 2 §11 Text: where each character of a `text` element stands, after its §11.5 Text layout, the algorithm, as Blink's
//! SvgTextLayoutAlgorithm has it.
//!
//! Residual. Not covered: `textPath`, `inline-size` and `shape-inside`, lines from above to below, and `::first-letter`. The next diffs build:
//! each of them here. Absence shows as: a label along a curve that lies on a straight line.

use crate::length::{length, measured_in};
use crate::place::Around;
use crate::tree::Tree;
use raster::matrix::Matrix;
use raster::path::{Point, Rect};
use renderer_css::style::Style;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree as _};
use renderer_heap::Ref;
use renderer_js::text;
use renderer_layout::lines::{Faces, Units};
use renderer_layout::style::{Collapse, Float, TextStyle, word};
use renderer_layout::tree::cases::transformed;
use renderer_layout::visual;
use std::ops::Range;
use std::sync::Arc;
use unicode::segment::{Kind as Segments, Segment};

/// Elements in a text that say where parts of it stand.
const PARTS: [&str; 4] = ["text", "tspan", "a", "textPath"];

/// The text of an element, with its white space processed.
pub struct Texts {
    pub units: Vec<u16>,
    pub parts: Vec<Part>,
    /// What each unit is moved by, and the elements that say so with the units in them.
    elements: Vec<Element>,
}

/// Units of a text that are of one node.
pub struct Part {
    pub range: Range<usize>,
    /// The element that they are in.
    pub of: Ref<Node>,
    pub style: Arc<Style>,
    pub text: TextStyle,
    /// How far below the baseline of the text its own is.
    below: f32,
}

struct Element {
    of: Ref<Node>,
    range: Range<usize>,
}

/// An element whose nodes are gone through: its style, how far its baseline is below, the next node, and its number among the elements.
type Open = (Ref<Node>, Arc<Style>, f32, Option<Ref<Node>>, usize);

/// Units that stand beside each other as they would without SVG.
#[derive(Clone, Debug)]
pub struct Run {
    pub part: usize,
    pub units: Units,
    /// Its left end on its baseline, how far it is turned there in degrees, and by how much its letters are wider than they are.
    pub at: [f32; 2],
    pub angle: f32,
    pub wider: f32,
    pub width: f32,
    /// §11.10.2 `dominant-baseline`: how far below that its letters stand, which no script is told of.
    pub drop: f32,
    /// How far its letters go above the baseline and below it.
    pub ascent: f32,
    pub descent: f32,
}

/// Where a unit stands.
#[derive(Clone, Copy, Default, Debug)]
struct Spot {
    at: [f32; 2],
    /// How far that is below the text's baseline by itself.
    below: f32,
    angle: f32,
    width: f32,
    /// By how much its letter is wider than it is.
    wider: f32,
    /// It goes on in the typographic character before it.
    is_inner: bool,
    /// A chunk begins with it: SVG 2 §11.5 "anchored chunk".
    begins: bool,
    /// Something of its own moves it, so that it is no more beside the one before it.
    is_moved: bool,
}

pub struct Laid {
    pub texts: Texts,
    pub runs: Vec<Run>,
    spots: Vec<Spot>,
}

/// A letter as a script asks for it.
#[derive(Clone, Copy, Debug)]
pub struct Letter {
    pub at: [f32; 2],
    pub angle: f32,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub is_rtl: bool,
}

impl Letter {
    /// From the left end of its baseline as if that were the origin.
    fn map(&self) -> Matrix {
        let angle = f64::from(self.angle).to_radians();
        let (sin, cos) = (math::sin(angle) as f32, math::cos(angle) as f32);
        Matrix {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            e: self.at[0],
            f: self.at[1],
        }
    }

    /// The point that is so far along its cell.
    pub fn along(&self, distance: f32) -> Point {
        self.map().map(Point::new(distance, 0.0))
    }

    /// The least rectangle around its cell.
    pub fn bounds(&self) -> Rect {
        let cell = Rect::new(0.0, -self.ascent, self.width, self.descent);
        self.map().map_rect(cell)
    }
}

/// What an element says of its characters by lists of numbers.
struct Lists {
    x: Vec<f32>,
    y: Vec<f32>,
    dx: Vec<f32>,
    dy: Vec<f32>,
    rotate: Vec<f32>,
}

impl Lists {
    fn of(tree: &Tree<'_>, r: Ref<Node>, style: &Style, port: [f32; 2]) -> Lists {
        let size = length(style, "font-size", 0.0).unwrap_or(16.0);
        let all = |name: &str, whole: f32| {
            let text = tree.attribute(r, name).unwrap_or_default();
            let parts = text.split(|c: char| c == ',' || c.is_ascii_whitespace());
            let parts = parts.filter(|part| !part.is_empty());
            let read: Option<Vec<f32>> = parts.map(|part| measured_in(part, whole, size)).collect();
            read.unwrap_or_default()
        };
        Lists {
            x: all("x", port[0]),
            y: all("y", port[1]),
            dx: all("dx", port[0]),
            dy: all("dy", port[1]),
            rotate: all("rotate", 0.0),
        }
    }
}

impl Texts {
    /// Goes through what is in a `text` element.
    fn of(
        tree: &Tree<'_>,
        r: Ref<Node>,
        style: &Arc<Style>,
        around: &Around,
        (scale, measures): (f32, &mut dyn Faces),
    ) -> Texts {
        let mem = tree.laid.mem;
        let faces = &tree.laid.boxes.faces;
        let mut texts = Texts {
            units: Vec::new(),
            parts: Vec::new(),
            elements: Vec::new(),
        };
        let mut open: Vec<Open> = Vec::new();
        let begin = |r: Ref<Node>| node::children(mem, r).next();
        open.push((r, style.clone(), 0.0, begin(r), 0));
        texts.elements.push(Element { of: r, range: 0..0 });
        // Spaces at the beginning of a text take part in no line.
        let mut ends_with_space = true;
        while let Some((of, own, below, next, number)) = open.last_mut() {
            let Some(at) = *next else {
                texts.elements[*number].range.end = texts.units.len();
                open.pop();
                continue;
            };
            *next = mem.get(at).next().some();
            let (of, own, below) = (*of, own.clone(), *below);
            match mem.get(at).kind() {
                Kind::Text | Kind::CDataSection => {
                    let units = text::units(tree.laid.store, mem, mem.get(at).data());
                    let start = texts.units.len();
                    let text = TextStyle::of(tree.laid.store, &own, faces);
                    let before = texts.units.last().copied().unwrap_or(0x20);
                    let units = transformed(&units, text.case(), before);
                    for unit in units {
                        let is_space = matches!(unit, 0x20 | 0x09 | 0x0A | 0x0D | 0x0C);
                        let folds =
                            matches!(text.collapse, Collapse::Collapse | Collapse::PreserveBreaks);
                        if is_space && folds && ends_with_space {
                            continue;
                        }
                        texts.units.push(if is_space { 0x20 } else { unit });
                        ends_with_space = is_space && folds;
                    }
                    let range = start..texts.units.len();
                    if !range.is_empty() {
                        let style = own;
                        texts.parts.push(Part {
                            range,
                            of,
                            style,
                            text,
                            below,
                        });
                    }
                }
                Kind::Element => {
                    let tag = tree.tag(at);
                    if !tag.is_some_and(|tag| PARTS[1..].contains(&tag.as_str())) {
                        continue;
                    }
                    let style = match &around.used {
                        Some(_) => (tree.laid.style_in)(at, &own),
                        None => tree.style(at),
                    };
                    if style.hides() {
                        continue;
                    }
                    let text = TextStyle::of(tree.laid.store, &style, faces);
                    let own = heights(measures, &text, scale);
                    let below = below - raised(&style, own)
                        + above(word(&style, "alignment-baseline"), own);
                    let start = texts.units.len();
                    let number = texts.elements.len();
                    texts.elements.push(Element {
                        of: at,
                        range: start..start,
                    });
                    open.push((at, style, below, begin(at), number));
                }
                _ => {}
            }
        }
        // The one at the end takes part in none either.
        if ends_with_space && texts.units.last() == Some(&0x20) {
            texts.units.pop();
            let count = texts.units.len();
            for range in texts.parts.iter_mut().map(|part| &mut part.range) {
                range.end = range.end.min(count);
            }
            for range in texts.elements.iter_mut().map(|of| &mut of.range) {
                (range.start, range.end) = (range.start.min(count), range.end.min(count));
            }
            texts.parts.retain(|part| part.range.start < part.range.end);
        }
        texts
    }
}

/// §11.10.3 `baseline-shift`: how far an element's baseline is above that of the one around it. The words mean half the height of its font.
fn raised(style: &Style, [ascent, descent, _]: [f32; 3]) -> f32 {
    let size = length(style, "font-size", 0.0).unwrap_or(16.0);
    match word(style, "baseline-shift") {
        "sub" => -(ascent + descent) / 2.0,
        "super" => (ascent + descent) / 2.0,
        _ => length(style, "baseline-shift", size).unwrap_or(0.0),
    }
}

/// How far above the baseline of its letters the one of a font is that has this name.
fn above(name: &str, [ascent, descent, x_height]: [f32; 3]) -> f32 {
    match name {
        "middle" => x_height / 2.0,
        "central" => (ascent - descent) / 2.0,
        "hanging" => ascent * 8.0 / 10.0,
        "text-before-edge" | "before-edge" => ascent,
        "text-after-edge" | "after-edge" | "ideographic" => -descent,
        "mathematical" => ascent / 2.0,
        _ => 0.0,
    }
}

/// The ascent, the descent and the height of an `x` of the first face, which are whole pixels in letters so much larger.
fn heights(faces: &mut dyn Faces, text: &TextStyle, scale: f32) -> [f32; 3] {
    let scale = if scale > 0.0 && scale.is_finite() {
        scale
    } else {
        1.0
    };
    let mut text = text.clone();
    let size = f64::from(text.font.size.get() * scale);
    Arc::make_mut(&mut text.font).size = Float::of(size);
    let of = faces.metrics(&text);
    [of.ascent.float(), of.descent.float(), of.x_height].map(|v| v / scale)
}

/// SVG 2 §11.1.2 "typographic character": whether one begins with each unit of a text.
fn begins(units: &[u16]) -> Vec<bool> {
    let new = || Segment::new(Segments::Grapheme, false);
    let mut all = vec![false; units.len()];
    let (mut segment, mut at) = (new(), 0);
    for c in char::decode_utf16(units.iter().copied()) {
        let c = c.map_or_else(|half| half.unpaired_surrogate().into(), u32::from);
        let mut push = || segment.push(c).expect("a character is found without words");
        let ends = push().is_some();
        if ends {
            segment = new();
            let is_first = segment.push(c);
            debug_assert_eq!(is_first.ok(), Some(None), "nothing ends before the first");
        }
        all[at] = ends || at == 0;
        at += if c > 0xFFFF { 2 } else { 1 };
    }
    all
}

impl Laid {
    pub fn of(
        tree: &Tree<'_>,
        r: Ref<Node>,
        style: &Arc<Style>,
        around: &Around,
        (scale, faces): (f32, &mut dyn Faces),
    ) -> Laid {
        let texts = Texts::of(tree, r, style, around, (scale, &mut *faces));
        let is_rtl = word(style, "direction") == "rtl";
        let starts = begins(&texts.units);
        let mut spots = vec![Spot::default(); texts.units.len()];
        // Where they would stand as one line, from the left on.
        let mut runs: Vec<Run> = Vec::new();
        let mut pen = 0.0;
        for units in visual::runs(&texts.units, is_rtl) {
            let within = |part: &Part| {
                let start = part.range.start.max(units.range.start);
                let end = part.range.end.min(units.range.end);
                (start < end).then_some(start..end)
            };
            let all = texts.parts.iter().enumerate();
            let mut own: Vec<(usize, Range<usize>)> = all
                .filter_map(|(at, part)| Some((at, within(part)?)))
                .collect();
            if units.is_rtl {
                own.reverse();
            }
            for (part, range) in own {
                let of = &texts.parts[part];
                let units = Units {
                    range: range.clone(),
                    is_rtl: units.is_rtl,
                };
                let mut advances = Vec::new();
                faces.advances(&of.text, &texts.units, units.clone(), &mut advances);
                let own = heights(faces, &of.text, scale);
                let [ascent, descent, _] = own;
                let (lower, drop) = (of.below, above(word(&of.style, "dominant-baseline"), own));
                let width: f32 = advances.iter().sum();
                let mut along = if units.is_rtl { pen + width } else { pen };
                for (at, advance) in range.clone().zip(&advances) {
                    if units.is_rtl {
                        along -= advance;
                    }
                    spots[at] = Spot {
                        at: [along, lower],
                        below: lower,
                        width: *advance,
                        wider: 1.0,
                        is_inner: !starts[at] && at > range.start,
                        ..Spot::default()
                    };
                    if !units.is_rtl {
                        along += advance;
                    }
                }
                runs.push(Run {
                    part,
                    units,
                    at: [pen, lower],
                    angle: 0.0,
                    wider: 1.0,
                    width,
                    drop,
                    ascent,
                    descent,
                });
                pen += width;
            }
        }
        let mut laid = Laid { texts, runs, spots };
        laid.moves(tree, around);
        laid.anchors();
        laid.divides();
        laid
    }

    /// §11.5 "Resolve character positioning", "Adjust positions: dx, dy" and "Adjust positions: x, y".
    fn moves(&mut self, tree: &Tree<'_>, around: &Around) {
        let count = self.spots.len();
        let mut absolute: [Vec<Option<f32>>; 2] = [vec![None; count], vec![None; count]];
        let mut by_steps = [vec![0.0; count], vec![0.0; count]];
        let mut angle: Vec<Option<f32>> = vec![None; count];
        // Characters that a list has a number for, by the unit that each begins with.
        let is_half = |at: &usize| (0xDC00..0xE000).contains(&self.texts.units[*at]);
        let begins: Vec<usize> = (0..count).filter(|at| !is_half(at)).collect();
        let first = self.texts.elements.first().map(|of| of.of);
        for element in &self.texts.elements {
            let style = around.style(tree, element.of);
            let lists = Lists::of(tree, element.of, &style, around.port);
            let from = begins.partition_point(|at| *at < element.range.start);
            let to = begins.partition_point(|at| *at < element.range.end);
            for (i, at) in begins[from..to].iter().copied().enumerate() {
                for (axis, list) in [&lists.x, &lists.y].into_iter().enumerate() {
                    // The text itself stands at the origin where it says nothing.
                    let origin = (i == 0 && Some(element.of) == first).then_some(0.0);
                    if let Some(v) = list.get(i).copied().or(origin) {
                        absolute[axis][at] = Some(v);
                    }
                }
                for (axis, list) in [&lists.dx, &lists.dy].into_iter().enumerate() {
                    if let Some(v) = list.get(i) {
                        by_steps[axis][at] = *v;
                    }
                }
                if let Some(v) = lists.rotate.get(i).or(lists.rotate.last()) {
                    angle[at] = Some(*v);
                }
            }
        }
        let mut by = [0.0; 2];
        for at in begins.iter().copied() {
            let spot = &mut self.spots[at];
            if spot.is_inner {
                // Its place counts for nothing, and its steps for what is behind it.
                by = [0, 1].map(|axis: usize| by[axis] + by_steps[axis][at]);
                continue;
            }
            for axis in 0..2 {
                by[axis] += by_steps[axis][at];
                spot.at[axis] += by[axis];
                spot.is_moved |= by_steps[axis][at] != 0.0;
            }
            spot.angle = angle[at].unwrap_or(0.0);
            spot.is_moved |= spot.angle != 0.0;
        }
        let begins: Vec<usize> = begins
            .into_iter()
            .filter(|at| !self.spots[*at].is_inner)
            .collect();
        // Those that are in others come first.
        for number in (0..self.texts.elements.len()).rev() {
            self.stretches(tree, around, number, &begins);
        }
        let mut by = [0.0; 2];
        for at in begins.iter().copied() {
            let spot = &mut self.spots[at];
            for axis in 0..2 {
                if let Some(to) = absolute[axis][at] {
                    // Its own step stands behind its place, as in SVG 1.1 and Chrome 159.
                    let from = if axis == 0 { spot.at[0] } else { 0.0 };
                    let was = if axis == 0 {
                        0.0
                    } else {
                        spot.at[1] - spot.below
                    };
                    by[axis] = to + by_steps[axis][at] - from - was;
                    (spot.is_moved, spot.begins) = (true, true);
                }
                spot.at[axis] += by[axis];
            }
        }
        for at in 1..count {
            if self.spots[at].is_inner {
                (self.spots[at].at, self.spots[at].angle) =
                    (self.spots[at - 1].at, self.spots[at - 1].angle);
            }
        }
    }

    /// §11.5 "Adjust text length": `textLength` of an element, which goes between its characters or into them.
    fn stretches(&mut self, tree: &Tree<'_>, around: &Around, number: usize, begins: &[usize]) {
        let Element { of, range } = &self.texts.elements[number];
        let (of, range) = (*of, range.clone());
        let said = tree.attribute(of, "textLength");
        let size = length(&around.style(tree, of), "font-size", 0.0).unwrap_or(16.0);
        let said = said.and_then(|said| measured_in(&said, around.port[0], size));
        let Some(said) = said.filter(|said| *said >= 0.0 && !range.is_empty()) else {
            return;
        };
        let spots = &mut self.spots[range.clone()];
        let from = spots.iter().map(|spot| spot.at[0]).fold(f32::MAX, f32::min);
        let to = spots.iter().map(|spot| spot.at[0] + spot.width);
        let to = to.fold(f32::MIN, f32::max);
        if tree.attribute(of, "lengthAdjust").as_deref() == Some("spacingAndGlyphs") {
            let by = if to > from { said / (to - from) } else { 1.0 };
            for spot in spots {
                spot.at[0] = from + (spot.at[0] - from) * by;
                (spot.width, spot.wider) = (spot.width * by, spot.wider * by);
            }
        } else {
            let own: Vec<usize> = begins
                .iter()
                .copied()
                .filter(|at| range.contains(at))
                .collect();
            let gaps = own.len().saturating_sub(1).max(1) as f32;
            let each = (said - (to - from)) / gaps;
            // By the order in which they are seen.
            let mut own: Vec<(usize, f32)> = own
                .into_iter()
                .map(|at| (at, self.spots[at].at[0]))
                .collect();
            own.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (i, (at, _)) in own.into_iter().enumerate() {
                self.spots[at].at[0] += each * i as f32;
                self.spots[at].is_moved = true;
            }
        }
        // What stands behind them goes on behind their new end.
        for spot in &mut self.spots[range.end..] {
            spot.at[0] += said - (to - from);
        }
    }

    /// §11.5 "Adjust positions: anchoring": each chunk stands before, around or behind the place that it is given.
    fn anchors(&mut self) {
        let starts: Vec<usize> = (0..self.spots.len())
            .filter(|at| self.spots[*at].begins)
            .collect();
        for (i, start) in starts.iter().copied().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(self.spots.len());
            let spots = &self.spots[start..end];
            let from = spots.iter().map(|spot| spot.at[0]).fold(f32::MAX, f32::min);
            let to = spots
                .iter()
                .map(|spot| spot.at[0] + spot.width)
                .fold(f32::MIN, f32::max);
            let part = self
                .texts
                .parts
                .iter()
                .find(|part| part.range.contains(&start));
            let style = &part.expect("each unit is of a part").style;
            let is_rtl = word(style, "direction") == "rtl";
            let to_be = spots[0].at[0];
            let by = match (word(style, "text-anchor"), is_rtl) {
                ("middle", false) => to_be - (from + to) / 2.0,
                ("middle", true) => to_be - (from + to) / 2.0,
                ("end", false) | ("start" | "", true) => to_be - to,
                _ => to_be - from,
            };
            if by != 0.0 {
                self.spots[start..end]
                    .iter_mut()
                    .for_each(|spot| spot.at[0] += by);
            }
        }
    }

    /// Cuts the runs where something moved a character away from the one before it, and says where each part stands.
    fn divides(&mut self) {
        let mut all = Vec::new();
        for run in std::mem::take(&mut self.runs) {
            let Units { range, is_rtl } = run.units.clone();
            let mut start = range.start;
            let is_cut = |at: usize| self.spots[at].is_moved && !self.spots[at].is_inner;
            let mut ends: Vec<usize> = (range.start + 1..range.end)
                .filter(|at| is_cut(*at))
                .collect();
            ends.push(range.end);
            for end in ends {
                let spots = &self.spots[start..end];
                let left = if is_rtl {
                    spots[spots.len() - 1]
                } else {
                    spots[0]
                };
                all.push(Run {
                    units: Units {
                        range: start..end,
                        is_rtl,
                    },
                    at: left.at,
                    angle: spots[0].angle,
                    wider: spots[0].wider,
                    width: spots.iter().map(|spot| spot.width).sum(),
                    ..run.clone()
                });
                start = end;
            }
        }
        self.runs = all;
    }

    /// The units that are in an element of the text.
    pub fn units_of(&self, r: Ref<Node>) -> Range<usize> {
        let of = self.texts.elements.iter().find(|of| of.of == r);
        of.map_or(0..0, |of| of.range.clone())
    }

    /// How long the letters of these units are, one behind the other.
    pub fn length(&self, units: Range<usize>) -> f32 {
        self.spots[units].iter().map(|spot| spot.width).sum()
    }

    /// Where the letter of a unit is, whose cell goes from its left end on its baseline.
    pub fn letter(&self, unit: usize) -> Letter {
        let run = self.runs.iter().find(|run| run.units.range.contains(&unit));
        let run = run.expect("each unit is in a run");
        let begins = (0..=unit).rev().find(|at| !self.spots[*at].is_inner);
        let begins = begins.unwrap_or(unit);
        let behind = self.spots[begins + 1..].iter();
        let inner = behind.take_while(|spot| spot.is_inner);
        let spot = self.spots[begins];
        Letter {
            at: spot.at,
            angle: spot.angle,
            width: spot.width + inner.map(|spot| spot.width).sum::<f32>(),
            ascent: run.ascent,
            descent: run.descent,
            is_rtl: run.units.is_rtl,
        }
    }

    /// The least rectangle around the cells of its letters.
    pub fn bounds(&self) -> Option<Rect> {
        self.bounds_in(0..self.spots.len())
    }

    /// The same of these units.
    pub fn bounds_in(&self, units: Range<usize>) -> Option<Rect> {
        let is_in = |run: &&Run| units.contains(&run.units.range.start);
        let all = self
            .runs
            .iter()
            .filter(is_in)
            .map(|run| run.map().map_rect(run.cell()));
        all.reduce(|a, b| {
            Rect::new(
                a.left.min(b.left),
                a.top.min(b.top),
                a.right.max(b.right),
                a.bottom.max(b.bottom),
            )
        })
    }
}

impl Run {
    /// The rectangle around its letters, in the coordinates that `map` goes from.
    pub fn cell(&self) -> Rect {
        Rect::new(0.0, -self.ascent, self.width / self.wider, self.descent)
    }

    /// From the left end of the baseline of its letters as if that were the origin.
    pub fn map(&self) -> Matrix {
        let angle = f64::from(self.angle).to_radians();
        let (sin, cos) = (math::sin(angle) as f32, math::cos(angle) as f32);
        Matrix {
            a: cos * self.wider,
            b: sin * self.wider,
            c: -sin,
            d: cos,
            e: self.at[0] - sin * self.drop,
            f: self.at[1] + cos * self.drop,
        }
    }
}

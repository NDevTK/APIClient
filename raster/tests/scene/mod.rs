//! A scene as a line of text, which `chrome.mjs` draws on a canvas and this makes a list of. Its words:
//!
//! - `size w h`, first; the background is `back r g b a`, or nothing;
//! - `map a b c d e f` as `setTransform` takes them, for all behind it; under one without an inverse a canvas neither fills nor clips;
//! - `clip` with a shape, which stays; `open` ends all clips;
//! - `color r g b a` of 255 parts; `linear x0 y0 x1 y1`, `radial x y r`, `conic turn x y`, each with `n` and as many `at r g b a`;
//! - `alpha a` for the gradients;
//! - `rect x y width height`, or `path` with `nonzero` or `evenodd` and its steps as SVG has them, up to `;`.

use raster::gradient::{Gradient, Line, Spread};
use raster::list::{Clip, Item, List, Paint, Shape, Transform};
use raster::matrix::Matrix;
use raster::path::{Area, Path, Point, Rect, Rule, Step};
use std::str::SplitWhitespace;

struct Words<'t>(SplitWhitespace<'t>);

impl Words<'_> {
    fn number(&mut self) -> f32 {
        let word = self.0.next().expect("a number");
        word.parse::<f64>().expect("a number") as f32
    }

    fn numbers<const N: usize>(&mut self) -> [f32; N] {
        std::array::from_fn(|_| self.number())
    }

    fn point(&mut self) -> Point {
        let [x, y] = self.numbers();
        Point::new(x, y)
    }

    fn shape(&mut self, word: &str) -> Shape {
        if word == "rect" {
            let [left, top, width, height] = self.numbers();
            return Shape::Rect(Rect::new(left, top, left + width, top + height));
        }
        assert_eq!(word, "path");
        let rule = match self.0.next() {
            Some("evenodd") => Rule::EvenOdd,
            _ => Rule::NonZero,
        };
        let mut path = Path::new();
        loop {
            match self.0.next().expect("a step") {
                "M" => path.move_to(self.point()),
                "L" => path.line_to(self.point()),
                "Q" => path.go(Step::Quadratic([self.point(), self.point()])),
                "C" => path.go(Step::Cubic([self.point(), self.point(), self.point()])),
                "Z" => path.close(),
                ";" => return Shape::Path(path, rule),
                other => panic!("no step {other}"),
            }
        }
    }

    fn gradient(&mut self, line: Line) -> Gradient {
        let count = self.number() as usize;
        let stops = (0..count).map(|_| {
            let [at, r, g, b, a] = self.numbers();
            (at, [r, g, b, a].map(|v| v / 255.0))
        });
        Gradient {
            line,
            stops: stops.collect(),
            spread: Spread::Clamp,
            premultiplied: false,
            matrix: Matrix::IDENTITY,
        }
    }
}

pub fn read(text: &str) -> (Area, List) {
    let mut words = Words(text.split_whitespace());
    let (mut area, mut list) = (Area::default(), List::default());
    let (mut transform, mut clip) = (None, None);
    let mut is_flat = false;
    let mut alpha = 1.0;
    let mut paint = Paint::Color([0, 0, 0, 255]);
    while let Some(word) = words.0.next() {
        match word {
            "size" => {
                let [right, bottom] = words.numbers().map(|v| v as i32);
                area = Area {
                    right,
                    bottom,
                    ..area
                };
            }
            "back" => {
                let color = words.numbers().map(|v| v as u8);
                list.items.push(Item {
                    group: None,
                    transform: None,
                    clip: None,
                    shape: Shape::Rect(area.into()),
                    paint: Paint::Color(color),
                });
            }
            "map" => {
                let [a, b, c, d, e, f] = words.numbers();
                is_flat = f64::from(a) * f64::from(d) == f64::from(b) * f64::from(c);
                list.transforms.push(Transform {
                    parent: None,
                    matrix: Matrix { a, b, c, d, e, f },
                });
                transform = Some(list.transforms.len() as u32 - 1);
            }
            "open" => clip = None,
            "clip" => {
                let word = words.0.next().expect("a shape");
                let shape = words.shape(word);
                if is_flat {
                    continue;
                }
                list.clips.push(Clip {
                    parent: clip,
                    transform,
                    shape,
                });
                clip = Some(list.clips.len() as u32 - 1);
            }
            "alpha" => {
                alpha = words.number();
                if let Paint::Gradient(_, of) = &mut paint {
                    *of = alpha;
                }
            }
            "color" => paint = Paint::Color(words.numbers().map(|v| v as u8)),
            "linear" => {
                let line = Line::Linear(words.point(), words.point());
                paint = Paint::Gradient(Box::new(words.gradient(line)), alpha);
            }
            "radial" => {
                let line = Line::Radial(words.point(), words.number());
                paint = Paint::Gradient(Box::new(words.gradient(line)), alpha);
            }
            "conic" => {
                let from = words.number();
                let line = Line::Conic(words.point(), [0.0, 1.0]);
                let mut gradient = words.gradient(line);
                assert_eq!(from, 0.0, "canvas turns it by its map");
                gradient.matrix = Matrix::IDENTITY;
                paint = Paint::Gradient(Box::new(gradient), alpha);
            }
            word => {
                let shape = words.shape(word);
                if is_flat {
                    continue;
                }
                list.items.push(Item {
                    group: None,
                    transform,
                    clip,
                    shape,
                    paint: paint.clone(),
                });
            }
        }
    }
    (area, list)
}

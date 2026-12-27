//! A scene as a line of text, which `chrome.mjs` draws on a canvas and this makes a list of. Its words:
//!
//! - `size w h`, first; the background is `back r g b a`, or nothing;
//! - `map a b c d e f` as `setTransform` takes them, for all behind it; under one without an inverse a canvas neither fills nor clips;
//! - `clip` with a shape, which stays; `open` ends all clips;
//! - `color r g b a` of 255 parts; `linear x0 y0 x1 y1`, `radial x y r`, `conic turn x y`, each with `n` and as many `at r g b a`;
//! - `pen width cap join limit` for the lines behind it: `line` with a path, and `frame x y width height`;
//! - `shadow across down blur r g b a` for the filled shapes behind it, where nothing is mapped;
//! - `dash n` and as many lengths and a shift for the lines behind it;
//! - `mode m` as `globalCompositeOperation` takes it;
//! - `alpha a` for the gradients;
//! - `rect x y width height`, or `path` with `nonzero` or `evenodd` and its steps as SVG has them, up to `;`: of its arcs `A` alone.

use raster::arc::Arc;
use raster::gradient::{Gradient, Line, Spread};
use raster::list::{Clip, Group, Item, List, Paint, Place, Shape, Transform, pen_scale};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Path, Point, Rect, Rule, Step};
use raster::shadow::Shadow;
use raster::stroke::{Cap, Join, Pen};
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
                "A" => {
                    let [across, down, angle, large, clockwise, x, y] = self.numbers();
                    let arc = Arc {
                        radii: [across, down],
                        angle,
                        is_large: large == 1.0,
                        is_clockwise: clockwise == 1.0,
                    };
                    path.arc_to(&arc, Point::new(x, y));
                }
                "Z" => path.close(),
                ";" => return Shape::Path(path, rule),
                other => panic!("no step {other}"),
            }
        }
    }

    fn pen(&mut self) -> Pen {
        let width = self.number();
        let cap = match self.0.next() {
            Some("round") => Cap::Round,
            Some("square") => Cap::Square,
            _ => Cap::Butt,
        };
        let join = match self.0.next() {
            Some("round") => Join::Round,
            Some("bevel") => Join::Bevel,
            _ => Join::Miter,
        };
        Pen {
            width,
            cap,
            join,
            limit: self.number(),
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
    let mut pen = None;
    let mut shadow: Option<([f32; 3], [u8; 4])> = None;
    let (mut matrix, mut dash) = (Matrix::IDENTITY, (Vec::new(), 0.0));
    let mut mode = Mode::SrcOver;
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
                list.put(
                    Place::default(),
                    Item {
                        shape: Shape::Rect(area.into()),
                        paint: Paint::Color(color),
                        mode: Mode::SrcOver,
                    },
                );
            }
            "map" => {
                let [a, b, c, d, e, f] = words.numbers();
                is_flat = f64::from(a) * f64::from(d) == f64::from(b) * f64::from(c);
                matrix = Matrix { a, b, c, d, e, f };
                list.transforms.push(Transform {
                    parent: None,
                    matrix,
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
            "pen" => pen = Some(words.pen()),
            "shadow" => {
                let place = words.numbers();
                shadow = Some((place, words.numbers().map(|v| v as u8)));
            }
            "dash" => {
                let count = words.number() as usize;
                let lengths = (0..count).map(|_| words.number()).collect();
                dash = (lengths, words.number());
            }
            "mode" => mode = Mode::named(words.0.next().expect("a mode")).expect("a mode"),
            word => {
                let dashed = |path: Path| match &dash.0[..] {
                    [] => path,
                    lengths => path.dashed(lengths, dash.1, pen_scale(&matrix)),
                };
                let shape = match word {
                    "line" => match words.shape("path") {
                        Shape::Path(path, _) => Shape::Line(dashed(path), pen.expect("a pen")),
                        _ => unreachable!("a path"),
                    },
                    "frame" if !dash.0.is_empty() => match words.shape("rect") {
                        Shape::Rect(rect) => {
                            Shape::Line(dashed(Path::rect(rect)), pen.expect("a pen"))
                        }
                        _ => unreachable!("a rectangle"),
                    },
                    "frame" => match words.shape("rect") {
                        Shape::Rect(rect) => Shape::Frame(rect, pen.expect("a pen")),
                        _ => unreachable!("a rectangle"),
                    },
                    word => words.shape(word),
                };
                if is_flat {
                    continue;
                }
                if let Some(([across, down, blur], color)) = shadow {
                    let of = match &shape {
                        Shape::Rect(of) => Path::rect(*of),
                        Shape::Path(path, _) => path.clone(),
                        _ => panic!("a filled shape"),
                    };
                    let shadow = Shadow {
                        of: Shape::Path(of.mapped(&Matrix::shift(across, down)), Rule::NonZero),
                        sigma: blur / 2.0,
                        color,
                    };
                    list.put(
                        Place {
                            clip,
                            ..Place::default()
                        },
                        Item {
                            shape: Shape::Rect(area.into()),
                            paint: Paint::Shadow(Box::new(shadow)),
                            mode: Mode::SrcOver,
                        },
                    );
                }
                // A copy clears the canvas first, and it draws on a layer where the mode changes what is not covered as well.
                let of_group = mode.reaches_outside() && mode != Mode::Src;
                if mode == Mode::Src {
                    list.put(
                        Place {
                            clip,
                            ..Place::default()
                        },
                        Item {
                            shape: Shape::Rect(area.into()),
                            paint: Paint::Color([0; 4]),
                            mode: Mode::Clear,
                        },
                    );
                }
                if of_group {
                    list.groups.push(Group {
                        parent: None,
                        opacity: 1.0,
                        begins_below: false,
                        is_light: false,
                        filters: None,
                        backdrop: None,
                        mode,
                        clip,
                    });
                }
                list.put(
                    Place {
                        group: of_group.then(|| list.groups.len() as u32 - 1),
                        transform,
                        clip: clip.filter(|_| !of_group),
                    },
                    Item {
                        shape,
                        paint: paint.clone(),
                        mode: if of_group { Mode::SrcOver } else { mode },
                    },
                );
            }
        }
    }
    (area, list)
}

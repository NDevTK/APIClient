//! HTML §4.12.5.1.20 Drawing model, as Blink's `BaseRenderingContext2D` hands it to Skia.
//!
//! Residual. Not covered: the shadow of an image, a gradient or a pattern by what of it can be seen through; the shape as a whole throws
//! it. The next diff builds: a blurred group in `raster`. Absence shows as: the shadow of a cut-out picture that is that of a card.
//!
//! Residual. Not covered: what Skia makes of a blur of 1, which is not the curve that it has from 2 on. The next diff builds: its numbers
//! in `raster::shadow`, measured. Absence shows as: the edge of such a shadow that is off by up to 128 of 255.
//!
//! Residual. Not covered: that a style which was a gradient once has its colours laid by SkRasterPipeline from then on. The next diff
//! builds: that as a part of the state. Absence shows as: a shadow that is off by 1 of 255 where a gradient was drawn before.

use raster::gradient::{Color, Gradient};
use raster::image::{Pixels, Source, Stretched};
use raster::list::{
    Clip, Group, Item, List, Node, Paint, Picture, Place, Shape, Transform, pen_scale,
};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Path, Rect, Rule};
use raster::shadow::Shadow;
use raster::stroke::Pen;
use raster::tiled::Tiled;
use raster::{Pixel, Tile};
use std::sync::Arc;

/// What a shape is filled with, or a line drawn with.
#[derive(Clone, Debug)]
pub enum Ink {
    Color(Color),
    Gradient(Box<Gradient>),
    Pattern(Box<Tiled>),
    /// A gradient or a pattern of which nothing is drawn.
    Nothing,
}

/// A shadow, whose place and blur no transform changes.
#[derive(Clone, Copy, Debug)]
pub struct Cast {
    pub color: Color,
    pub blur: f32,
    pub offset: [f32; 2],
}

/// What of the context's state every drawing goes by.
#[derive(Clone, Debug)]
pub struct Look {
    pub matrix: Matrix,
    pub clip: Node,
    pub alpha: f32,
    pub mode: Mode,
    pub shadow: Option<Cast>,
}

/// The line that a path is drawn with.
#[derive(Clone, Debug)]
pub struct Line {
    pub pen: Pen,
    pub dashes: Vec<f32>,
    pub shift: f32,
}

impl Line {
    /// The same with a line that is wider by so much.
    pub fn wider(&self, by: f32) -> Line {
        let mut own = self.clone();
        own.pen.width += by;
        own
    }

    /// The shape that is drawn along a path under a map.
    pub fn along(&self, path: Path, matrix: &Matrix) -> Shape {
        match self.dashes.is_empty() {
            true => Shape::Line(path, self.pen),
            false => {
                let dashed = path.dashed(&self.dashes, self.shift, pen_scale(matrix));
                Shape::Line(dashed, self.pen)
            }
        }
    }

    /// The area of that shape, in the coordinates of the path.
    pub fn outline(&self, path: Path, matrix: &Matrix) -> Path {
        match self.along(path, matrix) {
            Shape::Line(path, pen) => path.stroked(&pen, pen_scale(matrix)),
            _ => unreachable!("a line is one"),
        }
    }
}

/// The colour in bytes with a part of its alpha.
fn bytes([r, g, b, a]: Color, alpha: f32) -> [u8; 4] {
    [r, g, b, a * alpha].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// What was drawn on a canvas since it was last a row of pixels.
#[derive(Debug, Default)]
pub struct Drawing {
    list: List,
}

impl Drawing {
    fn transform(&mut self, matrix: &Matrix) -> Node {
        let all = &mut self.list.transforms;
        if all.last().is_none_or(|last| last.matrix != *matrix) {
            all.push(Transform {
                parent: None,
                matrix: *matrix,
            });
        }
        u32::try_from(all.len() - 1).ok()
    }

    /// Cuts what a clip leaves to a path as well.
    pub fn clip(&mut self, parent: Node, path: Path, rule: Rule, matrix: &Matrix) -> Node {
        let transform = self.transform(matrix);
        self.list.clips.push(Clip {
            parent,
            transform,
            shape: Shape::Path(path, rule),
        });
        u32::try_from(self.list.clips.len() - 1).ok()
    }

    fn item(&mut self, shape: Shape, paint: Paint, matrix: &Matrix, of: (Node, Node, Mode)) {
        let transform = self.transform(matrix);
        let (clip, group, mode) = of;
        self.list.put(
            Place {
                transform,
                clip,
                group,
            },
            Item { shape, paint, mode },
        );
    }

    /// Everything, as far as a clip lets it be.
    fn everything(size: [i32; 2]) -> Shape {
        Shape::Rect(Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32))
    }

    /// Items in a mode, laid on as one where that changes what they do not cover.
    fn laid(&mut self, look: &Look, draw: impl FnOnce(&mut Drawing, (Node, Node, Mode))) {
        if !look.mode.reaches_outside() {
            return draw(self, (look.clip, None, look.mode));
        }
        self.list.groups.push(Group {
            parent: None,
            opacity: 1.0,
            begins_below: false,
            is_light: false,
            filters: None,
            backdrop: None,
            mode: look.mode,
            clip: look.clip,
        });
        let group = u32::try_from(self.list.groups.len() - 1).ok();
        draw(self, (None, group, Mode::SrcOver));
    }

    /// Draws shapes with one paint, their shadow first.
    fn draw(&mut self, size: [i32; 2], look: &Look, shapes: Vec<Shape>, paint: &Paint, seen: f32) {
        if look.mode == Mode::Src {
            // "copy": Blink clears the canvas, and draws then.
            let of = (look.clip, None, Mode::Clear);
            let all = Self::everything(size);
            self.item(all, Paint::Color([0; 4]), &Matrix::IDENTITY, of);
        }
        if let Some(cast) = look.shadow {
            let [r, g, b, a] = cast.color;
            let color = bytes([r, g, b, a], seen);
            let place = Matrix::shift(cast.offset[0], cast.offset[1]).after(&look.matrix);
            self.laid(look, |all, of| {
                for shape in &shapes {
                    let shape = outline(shape, &place);
                    if cast.blur <= 0.0 {
                        all.item(shape, Paint::Color(color), &Matrix::IDENTITY, of);
                        continue;
                    }
                    let shadow = Paint::Shadow(Box::new(Shadow {
                        of: shape,
                        sigma: cast.blur / 2.0,
                        color,
                    }));
                    all.item(Self::everything(size), shadow, &Matrix::IDENTITY, of);
                }
            });
        }
        self.laid(look, |all, of| {
            for shape in shapes {
                all.item(shape, paint.clone(), &look.matrix, of);
            }
        });
    }

    /// Draws shapes, each by itself: a path or a line, or the glyphs of a text, whose masks are toned by their colour.
    pub fn shapes(
        &mut self,
        size: [i32; 2],
        look: &Look,
        shapes: Vec<Shape>,
        ink: &Ink,
        is_text: bool,
    ) {
        let (paint, seen) = match ink {
            Ink::Color(color) => {
                let of = bytes(*color, look.alpha);
                let paint = match is_text {
                    true => Paint::Text(of),
                    false => Paint::Color(of),
                };
                (paint, color[3] * look.alpha)
            }
            Ink::Gradient(of) => (Paint::Gradient(of.clone(), look.alpha), look.alpha),
            Ink::Pattern(of) => {
                let mut of = of.clone();
                of.alpha = (look.alpha * 255.0 + 0.5) as u8;
                (Paint::Tiled(of), look.alpha)
            }
            Ink::Nothing => return,
        };
        self.draw(size, look, shapes, &paint, seen);
    }

    /// `drawImage()`: a part of a picture over a rectangle.
    pub fn image(
        &mut self,
        size: [i32; 2],
        look: &Look,
        image: Arc<Pixels>,
        [from, to]: [Rect; 2],
        is_smooth: bool,
    ) {
        let paint = Paint::Image(Box::new(Stretched {
            size: image.size.map(|side| side as f32),
            image: Source::Own(image),
            from,
            is_smooth,
            alpha: (look.alpha * 255.0 + 0.5) as u8,
        }));
        // BaseRenderingContext2D::ShouldDrawImageAntialiased: one that stands straight has no smoothed edges, but for one thinner than a
        // pixel.
        let on = look.matrix.keeps_rects().then(|| look.matrix.map_rect(to));
        let is_wide = |on: Rect| on.right - on.left >= 1.0 && on.bottom - on.top >= 1.0;
        let shape = match on.is_some_and(is_wide) {
            true => Shape::Whole(to),
            false => Shape::Rect(to),
        };
        self.draw(size, look, vec![shape], &paint, look.alpha);
    }

    /// `clearRect()`.
    pub fn clear(&mut self, look: &Look, of: Rect) {
        let how = (look.clip, None, Mode::Clear);
        self.item(Shape::Whole(of), Paint::Color([0; 4]), &look.matrix, how);
    }

    /// Puts pixels in the place of those that are there, whatever the state is: `putImageData()`, and what a canvas had before.
    pub fn put(&mut self, pixels: Arc<Pixels>, from: Rect, at: [f32; 2]) {
        let (width, height) = (from.right - from.left, from.bottom - from.top);
        let to = Rect::new(at[0], at[1], at[0] + width, at[1] + height);
        let paint = Paint::Image(Box::new(Stretched {
            size: pixels.size.map(|side| side as f32),
            image: Source::Own(pixels),
            from,
            is_smooth: false,
            alpha: 255,
        }));
        let how = (None, None, Mode::Src);
        self.item(Shape::Rect(to), paint, &Matrix::IDENTITY, how);
    }

    /// What it looks like, to be drawn a part at a time.
    pub fn picture(self, size: [i32; 2]) -> Picture<Box<List>> {
        let area = Area {
            left: 0,
            top: 0,
            right: size[0],
            bottom: size[1],
        };
        Picture::new(Box::new(self.list), area)
    }
}

/// A shape as it is on the canvas.
fn outline(shape: &Shape, matrix: &Matrix) -> Shape {
    let around = |path: &Path, pen: &Pen| {
        let line = path.stroked(pen, pen_scale(matrix));
        Shape::Path(line.mapped(matrix), Rule::NonZero)
    };
    match shape {
        Shape::Rect(of) | Shape::Whole(of) => {
            Shape::Path(Path::rect(*of).mapped(matrix), Rule::NonZero)
        }
        Shape::Path(path, rule) | Shape::Sharp(path, rule) => {
            Shape::Path(path.mapped(matrix), *rule)
        }
        Shape::Line(path, pen) => around(path, pen),
        Shape::Frame(of, pen) => around(&Path::rect(*of), pen),
    }
}

/// The rows of a picture from `top` on, so many of them.
pub fn rows(picture: &Picture<Box<List>>, width: i32, [top, bottom]: [i32; 2]) -> Vec<Pixel> {
    let mut tile = Tile::new(Area {
        left: 0,
        top,
        right: width,
        bottom,
    });
    picture.draw(&mut tile);
    tile.take()
}

/// A pixel with its colours no longer multiplied by its alpha, as SkRasterPipeline's `unpremul` has it.
pub fn straight([r, g, b, a]: Pixel) -> Pixel {
    const PART: f32 = 1.0 / 255.0;
    if a == 0 {
        return [0; 4];
    }
    let by = 1.0 / (f32::from(a) * PART);
    let of = |v: u8| (f32::from(v) * PART * by).clamp(0.0, 1.0) * 255.0;
    let [r, g, b] = [r, g, b].map(|v| of(v).round_ties_even() as u8);
    [r, g, b, a]
}

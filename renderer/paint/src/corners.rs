//! css-backgrounds-3 §4 Corners: a box whose corners are rounded, as RoundedBorderGeometry has it: whole pixels at its edges, and radii of
//! any size.

use raster::list::Shape;
use raster::path::{Path, Radii, Rect, Rule};
use renderer_css::numeric::Unit;
use renderer_css::style::Style;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rounded {
    pub rect: Rect,
    radii: Radii,
}

const NAMES: [&str; 4] = [
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
];

impl Rounded {
    /// The border box of a style, of this size before its edges were rounded.
    pub fn of(style: &Style, rect: Rect, size: [f32; 2]) -> Rounded {
        let radii = NAMES.map(|name| {
            let value = style.named(name);
            let (values, items) = (value.values(), value.items());
            let of = |at: usize| {
                let item = *items.get(at).or(items.first())?;
                let (number, unit) = values.number(item)?;
                Some(match unit {
                    Unit::Percent => number as f32 / 100.0 * size[at],
                    _ => number as f32,
                })
            };
            // A corner is round where both are more than nothing.
            let radius = [0, 1].map(|at| of(at).unwrap_or(0.0));
            match radius.iter().all(|r| *r > 0.0) {
                true => radius,
                false => [0.0; 2],
            }
        });
        Rounded { rect, radii }.within()
    }

    pub fn square(rect: Rect) -> Rounded {
        let radii = [[0.0; 2]; 4];
        Rounded { rect, radii }
    }

    /// With this radius at every corner.
    pub fn alike(rect: Rect, radius: f32) -> Rounded {
        let radii = [[radius; 2]; 4];
        Rounded { rect, radii }.within()
    }

    /// css-break-3 §5.4 `box-decoration-break: slice`: no corner is round where the box goes on in another line.
    pub fn cut(&mut self, [begins, ends]: [bool; 2]) {
        for (corner, is_there) in [begins, ends, ends, begins].into_iter().enumerate() {
            if !is_there {
                self.radii[corner] = [0.0; 2];
            }
        }
    }

    /// css-backgrounds-3 §4.5 Overlapping Curves: all are made smaller by one factor until none meet.
    fn within(self) -> Rounded {
        let Rounded { rect, radii } = self;
        let size = [rect.right - rect.left, rect.bottom - rect.top];
        let sums = [
            (size[0], radii[0][0] + radii[1][0]),
            (size[1], radii[1][1] + radii[2][1]),
            (size[0], radii[2][0] + radii[3][0]),
            (size[1], radii[3][1] + radii[0][1]),
        ];
        let factors = sums.iter().filter(|(size, sum)| sum > size);
        let factor = factors.fold(1.0f32, |least, (size, sum)| least.min(size / sum));
        let radii = radii.map(|radius| radius.map(|r| r * factor));
        Rounded { rect, radii }
    }

    /// css-backgrounds-3 §4.2 Corner Shaping: the edge so far inside of this one, from the top on as the clock goes.
    pub fn inside(self, [top, right, bottom, left]: [f32; 4]) -> Rounded {
        let Rounded { rect, radii } = self;
        let less = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let rect = Rect::new(
            rect.left + left,
            rect.top + top,
            rect.right - right,
            rect.bottom - bottom,
        );
        let radii = std::array::from_fn(|corner| {
            let own: [f32; 2] = std::array::from_fn(|at| radii[corner][at] - less[corner][at]);
            match own.iter().all(|r| *r > 0.0) {
                true => own,
                false => [0.0; 2],
            }
        });
        Rounded { rect, radii }
    }

    /// FloatRoundedRect::Outset: the edge so far around this one, or inside of it, from the top on as the clock goes. A corner that is sharp
    /// stays one, and a round one gets a radius that is larger by as much.
    pub fn outset(self, [top, right, bottom, left]: [f32; 4]) -> Rounded {
        let Rounded { rect, radii } = self;
        let more = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let radii = std::array::from_fn(|corner: usize| {
            let of = |at: usize| match radii[corner][at] {
                0.0 => 0.0,
                radius => (radius + more[corner][at]).max(0.0),
            };
            [of(0), of(1)]
        });
        let rect = Rect::new(
            rect.left - left,
            rect.top - top,
            rect.right + right,
            rect.bottom + bottom,
        );
        Rounded { rect, radii }
    }

    pub fn radii(&self) -> Radii {
        self.radii
    }

    /// With these radii, as far as they fit beside each other.
    pub fn with_radii(rect: Rect, radii: Radii) -> Rounded {
        Rounded { rect, radii }.within()
    }

    /// The same corners for a rectangle that is somewhere else.
    pub fn with(self, rect: Rect) -> Rounded {
        Rounded { rect, ..self }
    }

    /// css-backgrounds-3 §6.1.1: the edge so far around this one. A small radius becomes larger by less, so that a sharp corner stays
    /// one, as FloatRoundedRect::OutsetForMarginOrShadow has it.
    pub fn outside(self, by: f32) -> Rounded {
        if by <= 0.0 {
            return self.inside([-by; 4]);
        }
        let Rounded { rect, radii } = self;
        let radii = radii.map(|radius| {
            radius.map(|r| match r < by {
                true => {
                    let less = r / by - 1.0;
                    r + by * (1.0 + less * less * less)
                }
                false => r + by,
            })
        });
        let rect = Rect::new(
            rect.left - by,
            rect.top - by,
            rect.right + by,
            rect.bottom + by,
        );
        Rounded { rect, radii }.within()
    }

    /// The radius of a corner, from the upper left one on as the clock goes.
    pub fn radius(&self, corner: usize) -> [f32; 2] {
        self.radii[corner]
    }

    /// FloatRoundedRect::IsRenderable: whether the corners fit beside each other.
    pub fn is_renderable(&self) -> bool {
        const OFF: f32 = 0.0001;
        let Rounded { rect, radii } = self;
        let size = [rect.right - rect.left + OFF, rect.bottom - rect.top + OFF];
        radii[0][0] + radii[1][0] <= size[0]
            && radii[3][0] + radii[2][0] <= size[0]
            && radii[0][1] + radii[3][1] <= size[1]
            && radii[1][1] + radii[2][1] <= size[1]
    }

    /// CalculateAdjustedInnerBorder: the corners of one side alone, in a rectangle that is made large enough for them.
    pub fn of_side(self, side: usize) -> Rounded {
        let Rounded {
            mut rect,
            mut radii,
        } = self;
        let (before, behind) = (side, (side + 1) % 4);
        for corner in [(side + 2) % 4, (side + 3) % 4] {
            radii[corner] = [0.0; 2];
        }
        // Along the side, and into the box.
        let (along, into) = (side % 2, 1 - side % 2);
        let size = [rect.right - rect.left, rect.bottom - rect.top];
        let over = radii[before][along] + radii[behind][along] - size[along];
        if over > 0.1 {
            // Towards the corner that is not round.
            let first = if side < 2 { before } else { behind };
            let is_back = radii[first][along] == 0.0;
            let edge = match (along, is_back) {
                (0, true) => &mut rect.left,
                (0, false) => &mut rect.right,
                (_, true) => &mut rect.top,
                _ => &mut rect.bottom,
            };
            *edge += if is_back { -over } else { over };
        }
        let deep = radii[before][into].max(radii[behind][into]);
        if deep > size[into] {
            match side {
                0 => rect.bottom = rect.top + deep,
                1 => rect.left = rect.right - deep,
                2 => rect.top = rect.bottom - deep,
                _ => rect.right = rect.left + deep,
            }
        }
        Rounded { rect, radii }
    }

    pub fn line(&self) -> Path {
        Path::rounded(self.rect, self.radii)
    }

    /// How far each corner is round, clockwise from the upper left one, where each is a part of a circle.
    pub fn circles(&self) -> Option<[f32; 4]> {
        let is_circle = |[across, down]: &[f32; 2]| (across - down).abs() < 0.01;
        let is_one = self.radii.iter().all(is_circle);
        is_one.then(|| self.radii.map(|[across, _]| across))
    }

    pub fn is_square(&self) -> bool {
        self.radii == [[0.0; 2]; 4]
    }

    pub fn add_to(&self, path: &mut Path) {
        match self.is_square() {
            true => path.add_rect(self.rect),
            false => path.add_rounded(self.rect, self.radii),
        }
    }

    pub fn shape(&self) -> Shape {
        if self.is_square() {
            return Shape::Rect(self.rect);
        }
        let mut path = Path::new();
        self.add_to(&mut path);
        Shape::Path(path, Rule::NonZero)
    }
}

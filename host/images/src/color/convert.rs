//! Samples from one colour space to another: skcms_Transform for RGBA8 that is not premultiplied, a lane of pixels at a time.

use std::sync::{Arc, OnceLock};

use super::curve::{Curve, Kind, Transfer, around, exp2f, log2f};
use super::icc::{Grid, Lut, Profile, Space};
use super::matrix::Matrix;

const LANE: usize = 16;
type Lane = [f32; LANE];

enum Step {
    Invert,
    Curve(usize, Curve),
    Clamp,
    Grid(Grid),
    Matrix(Matrix, [f32; 3]),
    LabToXyz,
    /// ITU-R BT.2100's opto-optical transform of HLG, to multiples of the paper white, and back.
    HlgToDisplay,
    HlgToScene,
}

pub struct Conversion {
    /// Each channel's value for each byte, with the steps that take a channel alone done.
    first: [Vec<f32>; 4],
    steps: Vec<Step>,
    curves: [Transfer; 3],
    /// `curves` as many pixels take them, made where they do.
    last: OnceLock<[Arc<Encoder>; 3]>,
}

/// The pixels from which on an encoder is made: fewer take the curve itself, which is some fifty times cheaper than one.
const MANY: usize = 2048;

/// A curve from a light to a byte, which is one of 256: found by where each of them begins.
struct Encoder {
    curve: Transfer,
    /// The least light of each byte from 1 on; the last is none's.
    from: [f32; 256],
    /// The byte of the least light of each part of 0 to 1.
    near: Vec<u8>,
}

/// So many parts of 0 to 1 that few hold where more than one byte begins.
const PARTS: usize = 4096;

/// How near to where a byte begins a light is, for a curve that does not rise at every step there: the logarithm is of 24 bits of a
/// number of 31.
const UNSURE: f32 = 1.0 / 16384.0;

impl Encoder {
    /// Those of three curves. sRGB's, which nearly every image takes, is made once.
    fn of(curves: &[Transfer; 3]) -> [Arc<Encoder>; 3] {
        static SRGB: OnceLock<(Transfer, Arc<Encoder>)> = OnceLock::new();
        let srgb = SRGB.get_or_init(|| {
            let curve = Transfer::SRGB.inverse().expect("sRGB's curve rises");
            (curve, Arc::new(Encoder::new(&curve)))
        });
        let mut made = vec![srgb.clone()];
        curves.map(|curve| {
            if let Some((_, e)) = made.iter().find(|(c, _)| *c == curve) {
                return e.clone();
            }
            let e = Arc::new(Encoder::new(&curve));
            made.push((curve, e.clone()));
            e
        })
    }

    fn new(curve: &Transfer) -> Encoder {
        let byte = |light: f32| usize::from(encoded(curve, light));
        let from = std::array::from_fn(|b| {
            // Lights over 0 are in the order of their bits.
            let (mut low, mut high) = (0, f32::INFINITY.to_bits());
            while low < high && b < 255 {
                let mid = low + (high - low) / 2;
                if byte(f32::from_bits(mid)) > b {
                    high = mid;
                } else {
                    low = mid + 1;
                }
            }
            if b < 255 {
                f32::from_bits(low)
            } else {
                f32::INFINITY
            }
        });
        let at = |i: usize| from.partition_point(|f| *f <= i as f32 / PARTS as f32);
        Encoder {
            curve: *curve,
            from,
            near: (0..=PARTS).map(|i| at(i).min(255) as u8).collect(),
        }
    }

    fn encode(&self, light: f32) -> u8 {
        // A NaN is no light.
        let light = light.max(0.0);
        let mut b = self.near[(light.min(1.0) * PARTS as f32) as usize];
        while light >= self.from[usize::from(b)] && b < 255 {
            b += 1;
        }
        let begins = if b == 0 {
            0.0
        } else {
            self.from[usize::from(b) - 1]
        };
        if light < begins * (1.0 + UNSURE) || light >= self.from[usize::from(b)] * (1.0 - UNSURE) {
            return encoded(&self.curve, light);
        }
        b
    }
}

fn encoded(curve: &Transfer, light: f32) -> u8 {
    all_encoded(curve, [light; LANE])[0]
}

fn all_encoded(curve: &Transfer, mut v: Lane) -> [u8; LANE] {
    stated(curve, &mut v);
    v.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// What a profile's samples are converted to: its linear colours from XYZ, and its curves from linear.
struct Destination {
    from_xyz: Matrix,
    curves: [Transfer; 3],
    hlg: bool,
}

const PQ: u8 = 16;
const HLG: u8 = 18;

/// The transfer function H.273 names, where it is one of the two that skcms takes from the `cicp` tag before the curves.
fn high_range(p: &Profile) -> Option<u8> {
    p.to_xyz?;
    p.cicp.map(|c| c[1]).filter(|t| matches!(*t, PQ | HLG))
}

fn destination(p: &Profile) -> Option<Destination> {
    let from_xyz = p.to_xyz?.inverse()?;
    let named = |t: Transfer| t.inverse().map(|t| [t; 3]);
    let curves = match (high_range(p), &p.curves) {
        (Some(PQ), _) => named(Transfer::pq_reference())?,
        (Some(_), _) => named(Transfer::hlg_scene())?,
        (None, Some([Curve::Stated(r), Curve::Stated(g), Curve::Stated(b)])) => {
            [r.inverse()?, g.inverse()?, b.inverse()?]
        }
        _ => return None,
    };
    Some(Destination {
        from_xyz,
        curves,
        hlg: high_range(p) == Some(HLG),
    })
}

/// A step for each channel's curve that changes it.
fn push_curves(steps: &mut Vec<Step>, curves: &[Curve]) {
    for (channel, curve) in curves.iter().enumerate() {
        let same = match curve {
            Curve::Stated(t) => {
                *t == Transfer::gamma(1.0)
                    || matches!(t.kind(), Kind::Invalid | Kind::Pq | Kind::Hlg)
            }
            Curve::Table(_) => false,
        };
        if !same {
            steps.push(Step::Curve(channel, curve.clone()));
        }
    }
}

impl Conversion {
    /// From `from`'s samples to `to`'s, which has a matrix and stated curves; None where `to`'s do not invert.
    pub fn new(from: &Profile, to: &Profile) -> Option<Conversion> {
        let to_space = to.to_xyz?;
        let to = destination(to)?;
        let mut steps = Vec::new();
        if from.space == Space::Cmyk {
            steps.push(Step::Invert);
        }
        let mut to_xyz = from.to_xyz;
        let named = high_range(from);
        if let Some(t) = named {
            let t = if t == PQ {
                Transfer::pq_reference()
            } else {
                Transfer::hlg_scene()
            };
            push_curves(
                &mut steps,
                &[Curve::Stated(t), Curve::Stated(t), Curve::Stated(t)],
            );
        } else if let Some(lut) = &from.lut {
            let Lut { grid, matrix, last } = lut;
            if let Some((first, grid)) = grid {
                push_curves(&mut steps, first);
                steps.push(Step::Clamp);
                steps.push(Step::Grid(grid.clone()));
            }
            if let Some((before, matrix, add)) = matrix {
                push_curves(&mut steps, before);
                steps.push(Step::Matrix(*matrix, *add));
            }
            push_curves(&mut steps, last);
            if from.lab {
                steps.push(Step::LabToXyz);
            }
            to_xyz = None;
        } else {
            push_curves(&mut steps, from.curves.as_ref()?);
            to_xyz?;
        }
        let hlg = named == Some(HLG);
        if hlg != to.hlg {
            if let Some(m) = to_xyz {
                steps.push(Step::Matrix(m, [0.0; 3]));
            }
            steps.push(if hlg {
                Step::HlgToDisplay
            } else {
                Step::HlgToScene
            });
            steps.push(Step::Matrix(to.from_xyz, [0.0; 3]));
        } else if let Some(m) = to_xyz {
            if m != to_space {
                steps.push(Step::Matrix(to.from_xyz.of(&m), [0.0; 3]));
            }
        } else {
            steps.push(Step::Matrix(to.from_xyz, [0.0; 3]));
        }
        // The first steps are of a channel alone, up to the first that mixes them, and so of its 256 bytes alone.
        let mixes = |s: &Step| !matches!(s, Step::Invert | Step::Curve(..) | Step::Clamp);
        let mixed = steps.split_off(steps.iter().position(mixes).unwrap_or(steps.len()));
        let mut first = [const { Vec::new() }; 4];
        for part in 0..256 / LANE {
            let mut v = [std::array::from_fn(|i| (part * LANE + i) as f32 * (1.0 / 255.0)); 4];
            for step in &steps {
                step.run(&mut v);
            }
            for (first, v) in first.iter_mut().zip(v) {
                first.extend(v);
            }
        }
        Some(Conversion {
            first,
            steps: mixed,
            curves: to.curves,
            last: OnceLock::new(),
        })
    }

    pub fn convert(&self, rgba: &mut [u8]) {
        // Only a table of four channels changes the alpha, which it makes opaque.
        let opaque = self
            .steps
            .iter()
            .any(|s| matches!(s, Step::Grid(g) if g.points.len() == 4));
        let last = if rgba.len() / 4 < MANY {
            self.last.get()
        } else {
            Some(self.last.get_or_init(|| Encoder::of(&self.curves)))
        };
        for lane in rgba.as_chunks_mut::<4>().0.chunks_mut(LANE) {
            let mut v = [[0.0; LANE]; 4];
            for (c, (v, first)) in v.iter_mut().zip(&self.first).enumerate() {
                for (v, p) in v.iter_mut().zip(lane.iter()) {
                    *v = first[usize::from(p[c])];
                }
            }
            for step in &self.steps {
                step.run(&mut v);
            }
            for (c, v) in v.iter().take(3).enumerate() {
                if let Some(last) = last {
                    for (v, p) in v.iter().zip(lane.iter_mut()) {
                        p[c] = last[c].encode(*v);
                    }
                } else {
                    let bytes = all_encoded(&self.curves[c], *v);
                    for (b, p) in bytes.iter().zip(lane.iter_mut()) {
                        p[c] = *b;
                    }
                }
            }
            if opaque {
                lane.iter_mut().for_each(|p| p[3] = 255);
            }
        }
    }
}

fn each_color(v: &mut [Lane; 4], of: impl Fn([f32; 4]) -> [f32; 3]) {
    let [r, g, b, a] = v;
    for (((r, g), b), a) in r.iter_mut().zip(g).zip(b).zip(a) {
        [*r, *g, *b] = of([*r, *g, *b, *a]);
    }
}

impl Step {
    fn run(&self, v: &mut [Lane; 4]) {
        match self {
            Step::Invert => {
                for c in v {
                    *c = c.map(|x| 1.0 - x);
                }
            }
            Step::Curve(channel, Curve::Stated(t)) => stated(t, &mut v[*channel]),
            Step::Curve(channel, Curve::Table(t)) => {
                let c = &mut v[*channel];
                *c = c.map(|x| t.between(x));
            }
            Step::Clamp => {
                for c in v {
                    *c = c.map(|x| x.clamp(0.0, 1.0));
                }
            }
            Step::Grid(grid) => {
                each_color(v, |c| grid.at(c));
            }
            Step::Matrix(Matrix(m), add) => {
                let [r, g, b, _] = *v;
                for (c, (m, add)) in v.iter_mut().zip(m.iter().zip(add)) {
                    for i in 0..LANE {
                        c[i] = m[0] * r[i] + m[1] * g[i] + m[2] * b[i] + add;
                    }
                }
            }
            Step::LabToXyz => {
                let cube = |t: f32| {
                    let c = t * t * t;
                    if c > 0.008856 {
                        c
                    } else {
                        (t - 16.0 / 116.0) * (1.0 / 7.787)
                    }
                };
                each_color(v, |[l, a, b, _]| {
                    let (l, a, b) = (l * 100.0, a * 255.0 - 128.0, b * 255.0 - 128.0);
                    let y = (l + 16.0) * (1.0 / 116.0);
                    [
                        cube(y + a * (1.0 / 500.0)) * 0.9642,
                        cube(y),
                        cube(y - b * (1.0 / 200.0)) * 0.8249,
                    ]
                });
            }
            Step::HlgToDisplay => hlg_scale(v, 1.0, 0.2, 1000.0 / 203.0),
            Step::HlgToScene => hlg_scale(v, 203.0 / 1000.0, 1.0 / 1.2 - 1.0, 1.0),
        }
    }
}

/// XYZ times `before`, then by the power `gamma` of its light, BT.2020's, then by `after`.
fn hlg_scale(v: &mut [Lane; 4], before: f32, gamma: f32, after: f32) {
    each_color(v, |[x, y, z, _]| {
        let c = [x, y, z].map(|c| c * before);
        let light = -0.028_316_55 * c[0] + 1.009_954_6 * c[1] + 0.021_023_82 * c[2];
        let scale = signed(power(light.abs(), gamma), light);
        c.map(|c| c * scale * after)
    });
}

/// `v`, or its negative where `of` is one. A `v` under 0 stays it.
fn signed(v: f32, of: f32) -> f32 {
    f32::from_bits(v.to_bits() | of.to_bits() & 1 << 31)
}

/// approx_pow, which does not take a number under 0 for 0 as powf does.
fn power(x: f32, y: f32) -> f32 {
    let p = exp2f(log2f(x) * y);
    if x == 0.0 || x == 1.0 { x } else { p }
}

fn stated(t: &Transfer, v: &mut Lane) {
    let Transfer {
        g,
        a,
        b,
        c,
        d,
        e,
        f,
    } = *t;
    let mut each = |of: &dyn Fn(f32) -> f32| *v = v.map(|x| signed(of(x.abs()), x));
    match t.kind() {
        Kind::Srgbish if t.is_gamma() => each(&|x| power(x, g)),
        Kind::Srgbish => {
            // One loop with no call, which the compiler makes a vector's.
            for x in v {
                let s = x.abs();
                let below = c * s + f;
                let above = power(a * s + b, g) + e;
                *x = signed(if s < d { below } else { above }, *x);
            }
        }
        Kind::Pqish => each(&|x| {
            let p = power(x, c);
            power((a + b * p).max(0.0) / (d + e * p), f)
        }),
        Kind::Hlgish => each(&|x| {
            let light = if x * a <= 1.0 {
                power(x * a, b)
            } else {
                exp2f(std::f32::consts::LOG2_E * ((x - e) * c)) + d
            };
            (f + 1.0) * light
        }),
        Kind::HlgInvish => each(&|x| {
            let x = x / (f + 1.0);
            if x <= 1.0 {
                a * power(x, b)
            } else {
                c * (std::f32::consts::LN_2 * log2f(x - d)) + e
            }
        }),
        Kind::Pq | Kind::Hlg | Kind::Invalid => unreachable!("a curve no step is made of"),
    }
}

impl Grid {
    /// The colour at `v`, between the up to sixteen of the table around it.
    fn at(&self, v: [f32; 4]) -> [f32; 3] {
        // In each dimension the two table steps around the colour, each with its weight.
        let mut sides = [[(0, 0.0); 2]; 4];
        let mut stride = 1;
        for (side, (points, v)) in sides.iter_mut().zip(self.points.iter().zip(v)).rev() {
            let points = usize::from(*points);
            let at = v.clamp(0.0, 1.0) * (points - 1) as f32;
            let (low, high) = around(at);
            let part = at - low as f32;
            *side = [(low * stride, 1.0 - part), (high * stride, part)];
            stride *= points;
        }
        let of = self.points.len();
        let mut out = [0.0; 3];
        for corner in 0..1_usize << of {
            let (mut index, mut weight) = sides[0][corner & 1];
            // From the last to the second: the products and the sums are rounded in skcms's order.
            for dimension in (1..of).rev() {
                let (more, by) = sides[dimension][corner >> dimension & 1];
                index += more;
                weight *= by;
            }
            for (i, out) in out.iter_mut().enumerate() {
                *out += weight * self.colors.at(3 * index + i);
            }
        }
        out
    }
}

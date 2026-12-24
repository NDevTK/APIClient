//! An ICC profile (ICC.1:2022) read as Skia's rust/icc/icc_parse.rs reads one, which Chrome takes: the curves and the matrix of a
//! three-component profile, a grey one's curve, the table transform to the connection space, and the `cicp` tag. A profile with a tag
//! of these that is broken is none at all, the transform back from the connection space included, though nothing here uses that.

use super::curve::{Curve, Kind, Table, Transfer};
use super::matrix::Matrix;

const HEADER: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Rgb,
    Grey,
    Cmyk,
    Other,
}

/// The transform to the connection space (`lutAToBType`, `lut8Type` and `lut16Type`), in the order it is applied in.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    /// The first curves, a channel each, and the table after them; none where the profile's channels are the matrix's.
    pub grid: Option<(Vec<Curve>, Grid)>,
    /// The curves before the matrix, and the matrix with what it adds.
    pub matrix: Option<([Curve; 3], Matrix, [f32; 3])>,
    pub last: [Curve; 3],
}

/// A table of colours over one to four channels, the last channel's the closest together.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub points: Vec<u8>,
    /// Three numbers a colour.
    pub colors: Table,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub space: Space,
    /// The connection space is CIELAB, and else CIEXYZ.
    pub lab: bool,
    pub curves: Option<[Curve; 3]>,
    pub to_xyz: Option<Matrix>,
    pub lut: Option<Lut>,
    /// ITU-T H.273's primaries, transfer function, matrix and full-range flag.
    pub cicp: Option<[u8; 4]>,
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        d.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        d.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// An s15Fixed16Number.
fn fixed_at(d: &[u8], at: usize) -> Option<f32> {
    Some(u32_at(d, at)? as i32 as f32 * (1.0 / 65536.0))
}

fn offset_at(d: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32_at(d, at)?).ok()
}

/// `n` table entries of one or two bytes from the front of `d`, and what follows them.
fn entries(d: &[u8], n: usize, wide: bool) -> Option<(Table, &[u8])> {
    let (table, rest) = d.split_at_checked(n.checked_mul(if wide { 2 } else { 1 })?)?;
    let bytes = table.to_vec();
    Some((Table { bytes, wide }, rest))
}

/// A `curveType` or a `parametricCurveType`, and how long it is.
fn curve(d: &[u8]) -> Option<(Curve, usize)> {
    match d.get(..4)? {
        b"para" => {
            let kind = u16_at(d, 8)?;
            d.get(10..12)?;
            let count = *[1, 3, 4, 5, 7].get(usize::from(kind))?;
            let mut p = [0.0; 7];
            for (i, p) in p.iter_mut().enumerate().take(count) {
                *p = fixed_at(d, 12 + 4 * i)?;
            }
            let [g, a, b, c, d_, e, f] = p;
            let mut t = Transfer::gamma(g);
            if kind > 0 {
                (t.a, t.b) = (a, b);
            }
            match kind {
                1 | 2 => {
                    if a == 0.0 {
                        return None;
                    }
                    t.d = -b / a;
                    if kind == 2 {
                        (t.e, t.f) = (c, c);
                    }
                }
                3 | 4 => (t.c, t.d, t.e, t.f) = (c, d_, e, f),
                _ => (),
            }
            (t.kind() == Kind::Srgbish).then_some((Curve::Stated(t), 12 + 4 * count))
        }
        b"curv" => {
            d.get(4..8)?;
            let n = offset_at(d, 8)?;
            Some(match n {
                0 => (Curve::Stated(Transfer::gamma(1.0)), 12),
                1 => {
                    let gamma = f32::from(u16_at(d, 12)?) * (1.0 / 256.0);
                    (Curve::Stated(Transfer::gamma(gamma)), 14)
                }
                // A file states no more than its bytes hold.
                _ => (Curve::Table(entries(&d[12..], n, true)?.0), 12 + 2 * n),
            })
        }
        _ => None,
    }
}

/// `n` curves one after the other, each from a multiple of four bytes on.
fn curves(tag: &[u8], at: usize, n: usize) -> Option<Vec<Curve>> {
    let d = tag.get(at..)?;
    let mut at = 0usize;
    let mut read = Vec::new();
    for _ in 0..n {
        let (c, len) = curve(d.get(at..)?)?;
        read.push(c);
        at = (at + len).next_multiple_of(4);
        // The padding is part of the last one too.
        d.get(..at)?;
    }
    Some(read)
}

fn three(curves: Vec<Curve>) -> Option<[Curve; 3]> {
    curves.try_into().ok()
}

/// Whether the tag is a device's to the connection space or the one back, whose table comes last and may give four channels.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    To,
    Back,
}

impl Way {
    fn takes(self, inputs: usize, outputs: usize) -> bool {
        match self {
            Way::To => outputs == 3 && (1..=4).contains(&inputs),
            Way::Back => inputs == 3 && (3..=4).contains(&outputs),
        }
    }
}

/// The colours of a table over `points`, `outputs` channels each, which are three where the grid is one that is used.
fn grid(points: Vec<u8>, outputs: usize, d: &[u8], wide: bool) -> Option<(Grid, &[u8])> {
    let mut samples = outputs;
    for p in &points {
        samples = samples.checked_mul(usize::from(*p))?;
    }
    let (colors, rest) = entries(d, samples, wide)?;
    Some((Grid { points, colors }, rest))
}

/// A `lut8Type` or, with `wide`, a `lut16Type`.
fn lut_of_tables(tag: &[u8], way: Way, wide: bool) -> Option<Lut> {
    let (inputs, outputs, points) = (
        usize::from(*tag.get(8)?),
        usize::from(*tag.get(9)?),
        *tag.get(10)?,
    );
    if !way.takes(inputs, outputs) || points < 2 {
        return None;
    }
    let (n_in, n_out, tables) = if wide {
        (
            usize::from(u16_at(tag, 48)?),
            usize::from(u16_at(tag, 50)?),
            tag.get(52..)?,
        )
    } else {
        (256, 256, tag.get(48..)?)
    };
    if !(2..=4096).contains(&n_in) || !(2..=4096).contains(&n_out) {
        return None;
    }
    let read = |d, n: usize, len| {
        let mut rest = d;
        let mut read = Vec::new();
        for _ in 0..n {
            let (table, after) = entries(rest, len, wide)?;
            read.push(Curve::Table(table));
            rest = after;
        }
        Some((read, rest))
    };
    let (first, rest) = read(tables, inputs, n_in)?;
    let (grid, rest) = grid(vec![points; inputs], outputs, rest, wide)?;
    let (mut last, _) = read(rest, outputs, n_out)?;
    last.truncate(3);
    Some(Lut {
        grid: Some((first, grid)),
        matrix: None,
        last: three(last)?,
    })
}

/// A `lutAToBType` or a `lutBToAType`.
fn lut_of_elements(tag: &[u8], way: Way, lab: bool) -> Option<Lut> {
    let (inputs, outputs) = (usize::from(*tag.get(8)?), usize::from(*tag.get(9)?));
    if !way.takes(inputs, outputs) {
        return None;
    }
    let element = |i: usize| offset_at(tag, 12 + 4 * i);
    let (b, matrix, m, table, a) = (
        element(0)?,
        element(1)?,
        element(2)?,
        element(3)?,
        element(4)?,
    );
    if b == 0 || (m != 0) != (matrix != 0) || (a != 0) != (table != 0) {
        return None;
    }
    let last = three(curves(tag, b, 3)?)?;
    let matrix = if m != 0 {
        let before = three(curves(tag, m, 3)?)?;
        let d = tag.get(matrix..)?;
        // An XYZ of 1 + 32767/32768 is stored as 1.
        let scale = match way {
            _ if lab => 1.0,
            Way::To => 65535.0 / 32768.0,
            Way::Back => 32768.0 / 65535.0,
        };
        let mut v = [0.0; 12];
        for (i, v) in v.iter_mut().enumerate() {
            *v = scale * fixed_at(d, 4 * i)?;
        }
        let row = |r: usize| [v[3 * r], v[3 * r + 1], v[3 * r + 2]];
        Some((before, Matrix([row(0), row(1), row(2)]), row(3)))
    } else {
        None
    };
    let grid = if a != 0 {
        let first = curves(tag, a, if way == Way::To { inputs } else { outputs })?;
        let d = tag.get(table..)?;
        let points = d.get(..16)?[..inputs].to_vec();
        if points.iter().any(|p| *p < 2) {
            return None;
        }
        let wide = match d.get(16)? {
            1 => false,
            2 => true,
            _ => return None,
        };
        Some((first, grid(points, outputs, d.get(20..)?, wide)?.0))
    } else {
        if inputs != outputs {
            return None;
        }
        None
    };
    Some(Lut { grid, matrix, last })
}

fn lut(tag: &[u8], way: Way, lab: bool) -> Option<Lut> {
    match (tag.get(..4)?, way) {
        (b"mft1", _) => lut_of_tables(tag, way, false),
        (b"mft2", _) => lut_of_tables(tag, way, true),
        (b"mAB ", Way::To) | (b"mBA ", Way::Back) => lut_of_elements(tag, way, lab),
        _ => None,
    }
}

/// An `XYZType`'s first number.
fn xyz(tag: &[u8]) -> Option<[f32; 3]> {
    if tag.get(..4)? != b"XYZ " {
        return None;
    }
    Some([fixed_at(tag, 8)?, fixed_at(tag, 12)?, fixed_at(tag, 16)?])
}

/// The profile `icc` is, or None for one Chrome takes for none.
pub fn parse(icc: &[u8]) -> Option<Profile> {
    let size = offset_at(icc, 0)?;
    let count = offset_at(icc, HEADER)?;
    let table = HEADER + 4..count.checked_mul(12)?.checked_add(HEADER + 4)?;
    if icc.get(36..40)? != b"acsp" || size < table.end || icc[8] > 4 {
        return None;
    }
    let icc = icc.get(..size)?;
    let light = [fixed_at(icc, 68)?, fixed_at(icc, 72)?, fixed_at(icc, 76)?];
    if light
        .iter()
        .zip([0.9642, 1.0, 0.8249])
        .any(|(v, d50)| (v - d50).abs() > 0.01)
    {
        return None;
    }
    let rows = icc[table].as_chunks::<12>().0;
    let place = |row: &[u8; 12]| Some((offset_at(row, 4)?, offset_at(row, 8)?));
    for row in rows {
        let (at, len) = place(row)?;
        if len < 4 || at.checked_add(len)? > size {
            return None;
        }
    }
    let tag = |name: &[u8; 4]| {
        let (at, len) = place(rows.iter().find(|row| row[..4] == *name)?)?;
        icc.get(at..at + len)
    };
    let lab = match &icc[20..24] {
        b"XYZ " => false,
        b"Lab " => true,
        _ => return None,
    };
    let space = match &icc[16..20] {
        b"RGB " => Space::Rgb,
        b"GRAY" => Space::Grey,
        b"CMYK" => Space::Cmyk,
        _ => Space::Other,
    };
    let mut profile = Profile {
        space,
        lab,
        curves: None,
        to_xyz: None,
        lut: None,
        cicp: None,
    };
    if space == Space::Grey {
        if let Some(k) = tag(b"kTRC") {
            let (k, _) = curve(k)?;
            profile.curves = Some([k.clone(), k.clone(), k]);
            if !lab {
                profile.to_xyz = Some(Matrix([
                    [light[0], 0.0, 0.0],
                    [0.0, light[1], 0.0],
                    [0.0, 0.0, light[2]],
                ]));
            }
        }
    } else {
        if let (Some(r), Some(g), Some(b)) = (tag(b"rTRC"), tag(b"gTRC"), tag(b"bTRC")) {
            profile.curves = Some([curve(r)?.0, curve(g)?.0, curve(b)?.0]);
        }
        if let (Some(r), Some(g), Some(b)) = (tag(b"rXYZ"), tag(b"gXYZ"), tag(b"bXYZ")) {
            let (r, g, b) = (xyz(r)?, xyz(g)?, xyz(b)?);
            profile.to_xyz = Some(Matrix(std::array::from_fn(|i| [r[i], g[i], b[i]])));
        }
    }
    if let Some(t) = tag(b"A2B0").or_else(|| tag(b"A2B1")) {
        profile.lut = Some(lut(t, Way::To, lab)?);
    }
    if let Some(t) = tag(b"B2A0").or_else(|| tag(b"B2A1")) {
        lut(t, Way::Back, lab)?;
    }
    if let Some(t) = tag(b"cicp") {
        if t[..4] != *b"cicp" {
            return None;
        }
        profile.cicp = Some(t.get(8..12)?.try_into().ok()?);
    }
    if let Some(t) = tag(b"HAGC") {
        if t[..4] != *b"hagc" {
            return None;
        }
        t.get(12..)?.get(..offset_at(t, 8)?)?;
    }
    let usable = profile.lut.is_some() || (profile.curves.is_some() && profile.to_xyz.is_some());
    usable.then_some(profile)
}

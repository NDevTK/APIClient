//! "Frame blending" and that of patches: what becomes of samples that others are put over or under.

use super::header::{Extra, Kind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// What was there stays.
    Keep,
    Replace,
    Add,
    Multiply,
    /// Over what is there, or under it, by the alpha of what is over the other.
    Over,
    Under,
    /// Added, times its own alpha or the other's.
    AddByOwn,
    AddByOther,
}

impl Mode {
    /// `PatchBlendMode`.
    pub fn of(number: u32) -> Option<Mode> {
        use Mode::*;
        let all = [
            Keep, Replace, Add, Multiply, Over, Under, AddByOwn, AddByOther,
        ];
        all.get(number as usize).copied()
    }

    pub fn has_alpha(self) -> bool {
        use Mode::*;
        matches!(self, Over | Under | AddByOwn | AddByOther)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub mode: Mode,
    /// Which of the further channels is the alpha.
    pub alpha: usize,
    pub clamps: bool,
}

fn above(is_clamped: bool, alpha: f32) -> f32 {
    if is_clamped {
        alpha.clamp(0.0, 1.0)
    } else {
        alpha
    }
}

/// One of the channels: `of` is put over or under `to`. `alphas`: those of what is there and of what is put to it.
fn channel(to: &mut [f32], of: &[f32], way: Way, is_multiplied: bool, alphas: Option<[&[f32]; 2]>) {
    let clamps = way.clamps;
    let mode = match (way.mode, alphas) {
        // Without an alpha all is opaque.
        (Mode::Over, None) => Mode::Replace,
        (Mode::Under, None) => Mode::Keep,
        (Mode::AddByOwn | Mode::AddByOther, None) => Mode::Add,
        (mode, _) => mode,
    };
    let each = |to: &mut [f32], make: &dyn Fn(usize, f32, f32) -> f32| {
        for (x, (to, of)) in to.iter_mut().zip(of).enumerate() {
            *to = make(x, *to, *of);
        }
    };
    let [there, own] = alphas.unwrap_or([&[], &[]]);
    // A colour over another, by the alpha of each of them.
    let over = |top: f32, below: f32, over: f32, under: f32| {
        let rest = 1.0 - over;
        if is_multiplied {
            return top + below * rest;
        }
        let both = 1.0 - rest * (1.0 - under);
        let part = if both > 0.0 { 1.0 / both } else { 0.0 };
        (top * over + below * under * rest) * part
    };
    match mode {
        Mode::Keep => {}
        Mode::Replace => to.copy_from_slice(of),
        Mode::Add => each(to, &|_, to, of| to + of),
        Mode::Multiply => each(to, &|_, to, of| to * above(clamps, of)),
        Mode::Over => each(to, &|x, to, of| {
            over(of, to, above(clamps, own[x]), there[x])
        }),
        Mode::Under => each(to, &|x, to, of| {
            over(to, of, above(clamps, there[x]), own[x])
        }),
        Mode::AddByOwn => each(to, &|x, to, of| to + of * above(clamps, own[x])),
        Mode::AddByOther => each(to, &|x, to, of| of + to * above(clamps, there[x])),
    }
}

/// An alpha that is its own.
fn alpha(to: &mut [f32], of: &[f32], way: Way) {
    for (to, of) in to.iter_mut().zip(of) {
        *to = match way.mode {
            Mode::Over => 1.0 - (1.0 - above(way.clamps, *of)) * (1.0 - *to),
            Mode::Under => 1.0 - (1.0 - above(way.clamps, *to)) * (1.0 - *of),
            Mode::AddByOwn => *to,
            _ => *of,
        };
    }
}

/// Puts a row of samples of all channels to those that are there. `ways`: one for the colours, and one for each further channel.
pub fn row(to: &mut [&mut [f32]], of: &[&[f32]], ways: &[Way], extra: &[Extra]) {
    if ways.iter().all(|way| way.mode == Mode::Keep) {
        return;
    }
    // The further channels are made first, of what the alphas were.
    let old: Vec<Vec<f32>> = to[3..].iter().map(|row| row.to_vec()).collect();
    let is_multiplied = |i: usize| {
        matches!(
            extra.get(i).map(|of| of.kind),
            Some(Kind::Alpha {
                is_multiplied: true
            })
        )
    };
    let alphas = |i: usize| Some([&old[i][..], of[3 + i]]);
    for (i, way) in ways[1..].iter().enumerate() {
        match way.alpha == i && way.mode.has_alpha() {
            true => alpha(to[3 + i], of[3 + i], *way),
            false => {
                let alphas = if way.mode.has_alpha() {
                    alphas(way.alpha)
                } else {
                    None
                };
                channel(to[3 + i], of[3 + i], *way, is_multiplied(way.alpha), alphas);
            }
        }
    }
    let has_alpha = extra.iter().any(|of| matches!(of.kind, Kind::Alpha { .. }));
    let way = ways[0];
    let by = (has_alpha && way.mode.has_alpha())
        .then(|| alphas(way.alpha))
        .flatten();
    for c in 0..3 {
        channel(to[c], of[c], way, is_multiplied(way.alpha), by);
    }
    if let (Mode::Over | Mode::Under, Some([there, own])) = (way.mode, by) {
        // The alpha of the colours is made with them.
        let made = &mut to[3 + way.alpha];
        for (x, made) in made.iter_mut().enumerate() {
            let (top, below) = match way.mode {
                Mode::Over => (own[x], there[x]),
                _ => (there[x], own[x]),
            };
            *made = 1.0 - (1.0 - above(way.clamps, top)) * (1.0 - below);
        }
    }
}

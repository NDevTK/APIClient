//! ISO/IEC 14496-3 §4.4.2.7 individual_channel_stream(): the lines of one channel, as they are written.

use super::LINES;
use super::tables::{CODES, LONG, SHAPED, SHORT};
use crate::Wrong;
use crate::bits::Bits;

/// "window_sequence".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Windows {
    #[default]
    Long,
    Starts,
    Eight,
    Stops,
}

/// How many lines each of eight windows has.
pub const LITTLE: usize = LINES / 8;

/// What the lines of a band are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Band {
    #[default]
    Zero,
    /// By this code, from 1 to 11.
    Coded(u8),
    /// Of no more than a loudness.
    Noise,
    /// Those of the left channel, whether the other way around.
    Shared(bool),
}

/// §4.4.2.1 ics_info().
#[derive(Clone, Copy, Debug, Default)]
pub struct Info {
    pub windows: Windows,
    /// "window_shape": whether it is that of Kaiser and Bessel.
    pub is_kaiser: bool,
    /// "max_sfb".
    pub bands: usize,
    /// How many windows each group has, of `count`.
    pub groups: [u8; 8],
    pub count: usize,
    row: usize,
}

impl Info {
    pub fn read(bits: &mut Bits<'_>, row: usize) -> Result<Info, Wrong> {
        bits.skip(1);
        let windows = match bits.take(2) {
            0 => Windows::Long,
            1 => Windows::Starts,
            2 => Windows::Eight,
            _ => Windows::Stops,
        };
        let mut own = Info {
            windows,
            is_kaiser: bits.flag(),
            bands: 0,
            groups: [1, 0, 0, 0, 0, 0, 0, 0],
            count: 1,
            row,
        };
        if windows == Windows::Eight {
            own.bands = bits.take(4) as usize;
            for _ in 1..8 {
                own.count += usize::from(!bits.flag());
                own.groups[own.count - 1] += 1;
            }
        } else {
            own.bands = bits.take(6) as usize;
            if bits.flag() {
                return Err(Wrong::Unknown("prediction between the frames of AAC"));
            }
        }
        match own.bands < own.edges().len() {
            true => Ok(own),
            false => Err(Wrong::Broken),
        }
    }

    /// Where the bands of a window begin, and the last one ends.
    pub fn edges(&self) -> &'static [u16] {
        match self.windows {
            Windows::Eight => SHORT[self.row],
            _ => LONG[self.row],
        }
    }

    /// Of each group which windows it has.
    pub fn grouped(&self) -> impl Iterator<Item = (usize, std::ops::Range<usize>)> {
        let mut from = 0;
        let groups = self.groups[..self.count].iter().enumerate();
        groups
            .collect::<Vec<_>>()
            .into_iter()
            .map(move |(at, size)| {
                let own = from..from + usize::from(*size);
                from = own.end;
                (at, own)
            })
    }

    fn is_short(&self) -> bool {
        self.windows == Windows::Eight
    }
}

/// §4.6.9 Temporal noise shaping, of one filter.
#[derive(Clone, Debug)]
pub struct Shape {
    window: usize,
    /// Which bands it is over.
    bands: std::ops::Range<usize>,
    is_down: bool,
    /// The coefficients of the prediction, without the first.
    by: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct Stream {
    pub info: Info,
    /// Of each group and each of 51 bands, with its scale factor, or its place between the channels, or its loudness.
    pub bands: Vec<[(Band, i16); 51]>,
    pub shapes: Vec<Shape>,
    /// A window's behind the other's.
    pub lines: Box<[f32; LINES]>,
}

/// x to the power of 4/3 with its sign, and 2 to that of a number of quarters.
fn raised(value: i32) -> f32 {
    let size = f64::from(value.unsigned_abs());
    ((size * math::cbrt(size)) as f32).copysign(value as f32)
}

pub fn quarters(count: i32) -> f32 {
    const PARTS: [f32; 4] = [1.0, 1.189_207_1, std::f32::consts::SQRT_2, 1.681_792_9];
    let whole = (count.div_euclid(4) + 127).clamp(0, 254) as u32;
    f32::from_bits(whole << 23) * PARTS[count.rem_euclid(4) as usize]
}

impl Stream {
    /// `info`: that which it shares with the other channel of its pair.
    pub fn read(bits: &mut Bits<'_>, row: usize, info: Option<Info>) -> Result<Stream, Wrong> {
        let gain = bits.take(8) as i32;
        let info = match info {
            Some(info) => info,
            None => Info::read(bits, row)?,
        };
        let mut own = Stream {
            info,
            bands: vec![[(Band::Zero, 0); 51]; info.count],
            shapes: Vec::new(),
            lines: Box::new([0.0; LINES]),
        };
        own.sections(bits)?;
        own.factors(bits, gain)?;
        let pulses = if bits.flag() {
            own.pulses(bits)?
        } else {
            Vec::new()
        };
        if bits.flag() {
            own.shapings(bits)?;
        }
        if bits.flag() {
            return Err(Wrong::Unknown("gain control of AAC"));
        }
        own.spectrum(bits, &pulses);
        match bits.is_over() {
            true => Err(Wrong::Broken),
            false => Ok(own),
        }
    }

    /// §4.4.2.7 section_data().
    fn sections(&mut self, bits: &mut Bits<'_>) -> Result<(), Wrong> {
        let width = if self.info.is_short() { 3 } else { 5 };
        let more = (1 << width) - 1;
        for group in &mut self.bands {
            let mut at = 0;
            while at < self.info.bands {
                let is = match bits.take(4) {
                    0 => Band::Zero,
                    book @ 1..=11 => Band::Coded(book as u8),
                    12 => return Err(Wrong::Broken),
                    13 => Band::Noise,
                    is => Band::Shared(is == 14),
                };
                let mut size = 0;
                loop {
                    let next = bits.take(width);
                    size += next as usize;
                    if next != more || bits.is_over() {
                        break;
                    }
                }
                if size == 0 || at + size > self.info.bands {
                    return Err(Wrong::Broken);
                }
                group[at..at + size].fill((is, 0));
                at += size;
            }
        }
        Ok(())
    }

    /// §4.4.2.7 scale_factor_data() and §4.6.2.3: each is told by how far it is from the one before of its kind.
    fn factors(&mut self, bits: &mut Bits<'_>, gain: i32) -> Result<(), Wrong> {
        let (mut scale, mut place, mut noise) = (gain, 0, None);
        for group in &mut self.bands {
            for (is, factor) in &mut group[..self.info.bands] {
                let mut next = |last: i32| last + i32::from(CODES[0].read(bits)) - 60;
                let of = match is {
                    Band::Zero => continue,
                    Band::Coded(_) => {
                        scale = next(scale);
                        if !(0..256).contains(&scale) {
                            return Err(Wrong::Broken);
                        }
                        scale
                    }
                    Band::Shared(_) => {
                        place = next(place);
                        place
                    }
                    Band::Noise => {
                        let own = match noise {
                            Some(last) => next(last),
                            // Of the first one the bits are the number.
                            None => gain - 90 - 256 + bits.take(9) as i32,
                        };
                        noise = Some(own);
                        own
                    }
                };
                *factor = of.clamp(-1000, 1000) as i16;
            }
        }
        Ok(())
    }

    /// §4.4.2.7 pulse_data(): at which lines something is added to what the code says, and how much.
    fn pulses(&self, bits: &mut Bits<'_>) -> Result<Vec<(usize, i32)>, Wrong> {
        if self.info.is_short() {
            return Err(Wrong::Broken);
        }
        let count = bits.take(2) + 1;
        let band = bits.take(6) as usize;
        let mut at = usize::from(*self.info.edges().get(band).ok_or(Wrong::Broken)?);
        let mut all = Vec::new();
        for _ in 0..count {
            at += bits.take(5) as usize;
            if at >= LINES {
                return Err(Wrong::Broken);
            }
            all.push((at, bits.take(4) as i32));
        }
        Ok(all)
    }

    /// §4.4.2.7 tns_data().
    fn shapings(&mut self, bits: &mut Bits<'_>) -> Result<(), Wrong> {
        let is_short = self.info.is_short();
        let widths = if is_short { [1, 4, 3] } else { [2, 6, 5] };
        for window in 0..if is_short { 8 } else { 1 } {
            let count = bits.take(widths[0]);
            let precise = if count > 0 { bits.take(1) } else { 0 };
            let mut top = self.info.edges().len() - 1;
            for _ in 0..count {
                let from = top.saturating_sub(bits.take(widths[1]) as usize);
                let order = bits.take(widths[2]) as usize;
                let bands = from..top;
                top = from;
                if order == 0 {
                    continue;
                }
                if order > 20 {
                    return Err(Wrong::Broken);
                }
                let is_down = bits.flag();
                let width = 3 + precise - bits.take(1);
                let by = (0..order).map(|_| bits.take(width));
                let by = by
                    .map(|of| reflection(of, width, precise))
                    .collect::<Vec<_>>();
                self.shapes.push(Shape {
                    window,
                    bands,
                    is_down,
                    by: predictor(&by),
                });
            }
        }
        Ok(())
    }

    /// §4.4.2.7 spectral_data(), and §4.6.1 and §4.6.2 what each value is.
    fn spectrum(&mut self, bits: &mut Bits<'_>, pulses: &[(usize, i32)]) {
        let edges = self.info.edges();
        for (group, windows) in self.info.grouped() {
            for (band, edge) in edges.windows(2).take(self.info.bands).enumerate() {
                let (Band::Coded(book), factor) = self.bands[group][band] else {
                    continue;
                };
                let scale = quarters(i32::from(factor) - 100);
                for window in windows.clone() {
                    let range = usize::from(edge[0])..usize::from(edge[1]);
                    let mut whole = [0; 160];
                    let whole = &mut whole[..range.len()];
                    values(bits, book, whole);
                    for (at, more) in pulses {
                        if range.contains(at) {
                            let of = &mut whole[at - range.start];
                            *of += if *of > 0 { *more } else { -more };
                        }
                    }
                    let lines = &mut self.lines[window * LITTLE..][range];
                    for (line, whole) in lines.iter_mut().zip(whole) {
                        if *whole != 0 {
                            *line = raised(*whole) * scale;
                        }
                    }
                }
            }
        }
    }

    /// §4.6.9.3: filters the lines, by which the noise is as loud at each moment as the sound is.
    pub fn shapes(&mut self) {
        let edges = self.info.edges();
        let most = SHAPED[self.info.row][usize::from(self.info.is_short())];
        let most = usize::from(most).min(self.info.bands);
        for shape in &self.shapes {
            let from = usize::from(edges[shape.bands.start.min(most)]);
            let to = usize::from(edges[shape.bands.end.min(most)]);
            let lines = &mut self.lines[shape.window * LITTLE..][from..to];
            if shape.is_down {
                lines.reverse();
            }
            for at in 0..lines.len() {
                let before = lines[..at].iter().rev().zip(&shape.by);
                lines[at] -= before.map(|(line, by)| line * by).sum::<f32>();
            }
            if shape.is_down {
                lines.reverse();
            }
        }
    }
}

/// §4.6.3 The values of a band by its book: fours or pairs, with their signs in the number or behind it.
fn values(bits: &mut Bits<'_>, book: u8, to: &mut [i32]) {
    let code = &CODES[usize::from(book)];
    let (count, by, least) = match book {
        1 | 2 => (4, 3, 1),
        3 | 4 => (4, 3, 0),
        5 | 6 => (2, 9, 4),
        7 | 8 => (2, 8, 0),
        9 | 10 => (2, 13, 0),
        _ => (2, 17, 0),
    };
    for some in to.chunks_exact_mut(count) {
        let mut number = i32::from(code.read(bits));
        for of in some.iter_mut().rev() {
            *of = number % by - least;
            number /= by;
        }
        if least > 0 {
            continue;
        }
        let mut is_below = [false; 4];
        for (of, is_below) in some.iter().zip(&mut is_below) {
            *is_below = *of != 0 && bits.flag();
        }
        for (of, is_below) in some.iter_mut().zip(is_below) {
            if book == 11 && *of == 16 {
                *of = escaped(bits);
            }
            *of = if is_below { -*of } else { *of };
        }
    }
}

/// §4.6.3.3 "escape_word": 2^(n + 4) and so many bits more, behind n ones and a zero.
fn escaped(bits: &mut Bits<'_>) -> i32 {
    let mut width = 4;
    while width < 13 && bits.flag() {
        width += 1;
    }
    (1 << width) + bits.take(width) as i32
}

/// §4.6.9.3: a coefficient of so many bits, of which one of a filter with less has the highest.
fn reflection(of: u32, width: u32, precise: u32) -> f32 {
    let sign = 1 << (width - 1);
    let of = f64::from((of as i32 ^ sign) - sign);
    let half = f64::from(1 << (2 + precise));
    let by = if of >= 0.0 { half - 0.5 } else { half + 0.5 };
    math::sin(of / by * std::f64::consts::FRAC_PI_2) as f32
}

/// From coefficients of reflection to those of prediction.
fn predictor(from: &[f32]) -> Vec<f32> {
    let mut all: Vec<f32> = Vec::with_capacity(from.len());
    for own in from {
        let old = all.clone();
        for (of, other) in all.iter_mut().zip(old.iter().rev()) {
            *of += own * other;
        }
        all.push(*own);
    }
    all
}

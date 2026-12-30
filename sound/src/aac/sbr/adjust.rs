//! §4.6.18.7 "HF adjustment": makes the bands above as loud as the envelopes say, with the noise and the tones that these had.

use std::collections::VecDeque;

use super::High;
use super::bands::Tables;
use super::side::{Header, Side};
use super::tables::NOISE;

/// How many bands there may be.
const MOST: usize = 48;
type Row = [f32; MOST];

/// §4.6.18.7.6: how much of the last five columns' loudness each has.
const SMOOTH: [f32; 5] = [
    0.333_333_33,
    0.301_502_83,
    0.218_169_5,
    0.115_163_834,
    0.031_830_501,
];
/// "limiterGains".
const LOUDEST: [f32; 4] = [0.707_95, 1.0, 1.412_54, 1e10];

/// What stays of a channel for the next frame.
pub struct Adjuster {
    /// Of the last columns, the newest first, how loud each band was made and how loud its noise.
    last: VecDeque<[Row; 2]>,
    /// Which bands had a tone at the end, by their number among all.
    tones: [bool; 64],
    /// The last frame ended where something loud begins.
    is_loud: bool,
    noise: usize,
    turn: usize,
}

impl Default for Adjuster {
    fn default() -> Adjuster {
        Adjuster {
            last: VecDeque::new(),
            tones: [false; 64],
            is_loud: false,
            noise: 0,
            turn: 0,
        }
    }
}

/// What an envelope is made of, band by band.
struct Gains {
    gain: Row,
    noise: Row,
    tone: Row,
}

impl Adjuster {
    /// The tables are others from now on.
    pub fn resets(&mut self) {
        self.last.clear();
        self.noise = 0;
    }

    pub fn makes(&mut self, header: &Header, tables: &Tables, side: &Side, high: &mut High) {
        let (grid, count) = (&side.grid, tables.count());
        let fine = &tables.borders[1];
        let mut tones = [false; MOST];
        let was = std::mem::replace(&mut self.tones, [false; 64]);
        let was_loud = std::mem::replace(&mut self.is_loud, grid.loud == Some(grid.count()));
        for envelope in 0..grid.count() {
            for (edge, is_there) in fine.windows(2).zip(&side.tones) {
                let band = (edge[0] + edge[1]) / 2;
                let is_begun = grid.loud.is_none_or(|loud| envelope >= loud);
                tones[band - tables.from] = *is_there && (is_begun || was[band]);
            }
            let is_sudden = grid.loud == Some(envelope) || (was_loud && envelope == 0);
            let gains = gains(header, tables, side, (envelope, is_sudden, &tones), high);
            let columns = 2 * grid.borders[envelope]..2 * grid.borders[envelope + 1];
            for column in &mut high[columns] {
                self.column(header, tables, (&gains, is_sudden), column, count);
            }
        }
        for (at, is_there) in tones[..count].iter().enumerate() {
            self.tones[tables.from + at] = *is_there;
        }
    }

    /// §4.6.18.7.6 "Assembling HF signals".
    fn column(
        &mut self,
        header: &Header,
        tables: &Tables,
        (gains, is_sudden): (&Gains, bool),
        column: &mut [[f32; 2]; 64],
        count: usize,
    ) {
        let own = [gains.gain, gains.noise];
        self.last.resize(4, own);
        self.last.push_front(own);
        let is_smooth = !header.is_sharp && !is_sudden;
        let smooth = |of: usize, band: usize| match is_smooth {
            true => {
                let all = self.last.iter().zip(SMOOTH);
                all.map(|(row, by)| row[of][band] * by).sum()
            }
            false => own[of][band],
        };
        let bands = &mut column[tables.from..tables.from + count];
        for (at, band) in bands.iter_mut().enumerate() {
            let gain = smooth(0, at);
            *band = band.map(|of| of * gain);
            let tone = gains.tone[at];
            if tone != 0.0 {
                let odd = if (at + tables.from) % 2 == 1 {
                    -tone
                } else {
                    tone
                };
                match self.turn {
                    0 => band[0] += tone,
                    1 => band[1] += odd,
                    2 => band[0] -= tone,
                    _ => band[1] -= odd,
                }
            } else if !is_sudden {
                let loud = smooth(1, at);
                let noise = NOISE[(self.noise + at + 1) % NOISE.len()];
                (band[0], band[1]) = (band[0] + loud * noise[0], band[1] + loud * noise[1]);
            }
        }
        self.noise = (self.noise + count) % NOISE.len();
        self.turn = (self.turn + 1) % 4;
    }
}

/// §4.6.18.7.2 to §4.6.18.7.5: by how much each band is made louder in an envelope, and how loud its noise and its tone are.
fn gains(
    header: &Header,
    tables: &Tables,
    side: &Side,
    (envelope, is_sudden, tones): (usize, bool, &[bool; MOST]),
    high: &High,
) -> Gains {
    let (grid, from) = (&side.grid, tables.from);
    let time = grid.borders[envelope];
    let columns = &high[2 * time..2 * grid.borders[envelope + 1]];
    let mut now: Row = [0.0; MOST];
    for (band, now) in now[..tables.count()].iter_mut().enumerate() {
        let sizes = columns.iter().map(|column| column[from + band]);
        let sum: f32 = sizes.map(|[re, im]| re * re + im * im).sum();
        *now = sum / columns.len() as f32;
    }
    let part = grid.noises[1..].partition_point(|of| *of <= time);
    let noises = &side.noises[part.min(side.noises.len() - 1)];
    let borders = &tables.borders[usize::from(grid.is_fine[envelope])];
    let mut own = Gains {
        gain: [0.0; MOST],
        noise: [0.0; MOST],
        tone: [0.0; MOST],
    };
    let mut wanted: Row = [0.0; MOST];
    for (edge, level) in borders.windows(2).zip(&side.levels[envelope]) {
        let bands = edge[0] - from..edge[1] - from;
        if !header.is_each {
            let mean = now[bands.clone()].iter().sum::<f32>() / bands.len() as f32;
            now[bands.clone()].fill(mean);
        }
        let has_tone = tones[bands.clone()].contains(&true);
        for band in bands {
            let row = tables.noises[1..].partition_point(|of| *of <= from + band);
            let noise = noises[row.min(noises.len() - 1)];
            let rest = noise / (1.0 + noise);
            wanted[band] = *level;
            own.noise[band] = (level * rest).sqrt();
            if tones[band] {
                own.tone[band] = (level / (1.0 + noise)).sqrt();
            }
            let by = match (has_tone, is_sudden) {
                (true, _) => rest,
                (false, true) => 1.0,
                (false, false) => 1.0 / (1.0 + noise),
            };
            own.gain[band] = (level / (1.0 + now[band]) * by).sqrt();
        }
    }
    for edge in tables.limits.windows(2) {
        let bands = edge[0] - from..edge[1] - from;
        let sum = |of: &Row| of[bands.clone()].iter().sum::<f32>() + 1e-12;
        let all = sum(&wanted);
        let most = LOUDEST[usize::from(header.loudest)] * (all / sum(&now)).sqrt();
        let most = most.min(1e5);
        let mut made = 1e-12;
        for band in bands.clone() {
            if own.gain[band] > most {
                own.noise[band] *= most / own.gain[band];
                own.gain[band] = most;
            }
            made += now[band] * own.gain[band] * own.gain[band];
            made += own.tone[band] * own.tone[band];
            if own.tone[band] == 0.0 && !is_sudden {
                made += own.noise[band] * own.noise[band];
            }
        }
        let more = (all / made).sqrt().min(1.584_893_2);
        for band in bands {
            own.gain[band] *= more;
            own.noise[band] *= more;
            own.tone[band] *= more;
        }
    }
    own
}

//! ISO/IEC 14496-3 §4.6.18 "SBR tool": a sound of half its rate is made whole. Its samples are split into bands, those above are made of the lower ones by what a
//! few bits say of them, and all of them come out as twice as many samples. The loudness of the standard is that of samples of 16 bits.

mod adjust;
mod bands;
pub mod bank;
mod high;
mod side;
mod tables;

use crate::Wrong;
use crate::bits::Bits;
use crate::mdct::Pair;
use adjust::Adjuster;
use bands::Tables;
use bank::{Analysis, BANDS, Bank, LOW, Synthesis};
use side::{Before, Header, Side};

/// How many columns of all bands a frame has.
pub const COLUMNS: usize = 32;
/// "t_HFAdj" and what a filter of `ps` wants behind the last column.
const AHEAD: usize = 2;
pub const BEHIND: usize = 6;

type Low = [[Pair; LOW]; COLUMNS + 8];
type High = [[Pair; BANDS]; COLUMNS + BEHIND];
/// What goes to the synthesis: the columns of a frame, and of the next one those that are there.
pub type Columns = [[Pair; BANDS]; COLUMNS + BEHIND];

/// One channel of an element.
struct Channel {
    analysis: Analysis,
    before: Before,
    /// The last eight columns of the frame before, and then its own.
    low: Box<Low>,
    /// Those above, of which the last six columns may be of the next frame.
    high: Box<High>,
    /// How many of these there are from the frame before, and which bands they have.
    late: usize,
    bands: [usize; 2],
    chirps: Vec<f32>,
    modes: Vec<u8>,
    adjuster: Adjuster,
}

impl Default for Channel {
    fn default() -> Channel {
        Channel {
            analysis: Analysis::default(),
            before: Before::default(),
            low: Box::new([[[0.0; 2]; LOW]; COLUMNS + 8]),
            high: Box::new([[[0.0; 2]; BANDS]; COLUMNS + BEHIND]),
            late: 0,
            bands: [LOW; 2],
            chirps: Vec::new(),
            modes: Vec::new(),
            adjuster: Adjuster::default(),
        }
    }
}

/// An element with one channel or two.
#[derive(Default)]
pub struct Sbr {
    header: Option<(Header, Tables)>,
    channels: [Channel; 2],
    pub synthesis: [Synthesis; 2],
}

impl Sbr {
    /// §4.4.2.8 sbr_extension_data(), behind its type. `rate`: of what comes out. The extended data is handed to `extends`.
    pub fn reads(
        &mut self,
        bits: &mut Bits<'_>,
        (rate, is_pair, has_check): (u32, bool, bool),
        extends: impl FnMut(&mut Bits<'_>, usize),
    ) -> Result<Vec<Side>, Wrong> {
        let sides = self.sides(bits, (rate, is_pair, has_check), extends);
        if sides.is_err() {
            // What comes next stands on what this one said.
            self.header = None;
        }
        sides
    }

    fn sides(
        &mut self,
        bits: &mut Bits<'_>,
        (rate, is_pair, has_check): (u32, bool, bool),
        mut extends: impl FnMut(&mut Bits<'_>, usize),
    ) -> Result<Vec<Side>, Wrong> {
        bits.skip(if has_check { 10 } else { 0 });
        if bits.flag() {
            let header = Header::read(bits);
            match &mut self.header {
                Some((own, _)) if own.is_same(&header) => *own = header,
                own => {
                    *own = Some((header, Tables::new(&header, rate)?));
                    for channel in &mut self.channels {
                        channel.adjuster.resets();
                    }
                }
            }
        }
        // Until the first header there is nothing by which to read the rest.
        let Some((header, tables)) = &self.header else {
            return Ok(Vec::new());
        };
        let [left, right] = &mut self.channels;
        let sides = match is_pair {
            true => {
                let mut before = [&mut left.before, &mut right.before].map(std::mem::take);
                let sides = side::pair(bits, header, tables, &mut before);
                [left.before, right.before] = before;
                sides?.into()
            }
            false => vec![side::single(bits, header, tables, &mut left.before)?],
        };
        if bits.flag() {
            let mut size = bits.take(4);
            size += if size == 15 { bits.take(8) } else { 0 };
            let ends = bits.at() + 8 * size as usize;
            /// "EXTENSION_ID_PS", of which nothing else is there.
            const WIDE: u32 = 2;
            if size > 0 && bits.take(2) == WIDE {
                extends(bits, ends);
            }
            bits.goes_to(ends);
        }
        match bits.is_over() {
            true => Err(Wrong::Broken),
            false => Ok(sides),
        }
    }

    /// The columns of a channel. `side`: what was said of it, if anything was.
    pub fn columns(
        &mut self,
        bank: &Bank,
        channel: usize,
        samples: &[f32],
        side: Option<&Side>,
    ) -> Box<Columns> {
        let own = &mut self.channels[channel];
        own.low.copy_within(COLUMNS.., 0);
        let steps = samples.as_chunks::<LOW>().0;
        for (step, column) in steps.iter().zip(&mut own.low[8..]) {
            *column = own.analysis.splits(bank, step);
        }
        let old = own.bands;
        for column in &mut own.low[..8] {
            column[old[0].min(LOW)..].fill([0.0; 2]);
        }
        let late = own.late;
        own.high.copy_within(COLUMNS.., 0);
        own.late = 0;
        let mut all: Box<Columns> = Box::new([[[0.0; 2]; BANDS]; COLUMNS + BEHIND]);
        let fills = |all: &mut Columns, at: std::ops::Range<usize>, own: &Channel| {
            let [from, to] = own.bands;
            for column in at {
                let low = &own.low[column + AHEAD];
                all[column][..from.min(LOW)].copy_from_slice(&low[..from.min(LOW)]);
                if column < COLUMNS {
                    all[column][from..to].copy_from_slice(&own.high[column][from..to]);
                }
            }
        };
        fills(&mut all, 0..late, own);
        let said = side.zip(self.header.as_ref());
        if let Some((side, (header, tables))) = said {
            let borders = &side.grid.borders;
            let columns = 2 * borders[0]..2 * borders[borders.len() - 1];
            for column in &mut own.high[late.min(columns.start)..] {
                *column = [[0.0; 2]; BANDS];
            }
            own.bands = [tables.from, tables.to];
            own.late = columns.end - COLUMNS.min(columns.end);
            high::chirps(&mut own.chirps, &mut own.modes, &side.inverse);
            high::makes(&own.low, tables, &own.chirps, columns, &mut own.high);
            own.adjuster.makes(header, tables, side, &mut own.high);
        } else {
            own.bands = [LOW; 2];
        }
        fills(&mut all, late..COLUMNS + BEHIND, own);
        all
    }
}

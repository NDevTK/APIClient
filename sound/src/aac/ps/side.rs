//! §8.4.2 ps_data(): by what the two channels are told from their sum.

use super::tables::*;
use crate::bits::Bits;

/// How many bands there are in the end, and how many of these have phases.
pub const BANDS: usize = 20;
const PHASED: usize = 11;

/// The numbers of an envelope, each for some of the 34 finest bands.
type Row = Vec<i32>;

/// What a frame says, and stays for the next one: where each envelope ends, and its numbers.
#[derive(Clone, Default)]
pub struct Side {
    /// "enable_iid" and "iid_mode", and the same of "icc": how many bands there are and which way.
    level: Option<usize>,
    likeness: Option<usize>,
    has_more: bool,
    has_phases: bool,
    pub ends: Vec<usize>,
    levels: Vec<Row>,
    likenesses: Vec<Row>,
    phases: [Vec<Row>; 2],
}

fn code(bits: &mut Bits<'_>, tree: &Tree) -> i32 {
    let mut at = 0;
    loop {
        match tree[at][usize::from(bits.flag())] {
            next @ 0.. => at = next as usize,
            leaf => return i32::from(leaf) + 64,
        }
    }
}

/// The same numbers for another count of bands.
fn spread(row: &Row, count: usize) -> Row {
    let of = |at: usize| row.get(at).copied().unwrap_or(0);
    match (row.len(), count) {
        (own, count) if own == count => row.clone(),
        (10, 20) => (0..20).map(|at| of(at / 2)).collect(),
        (20, 10) => (0..10).map(|at| of(2 * at)).collect(),
        (34, 10) => spread(&spread(row, 20), 10),
        // Table 8.45 "Mapping of 34 to 20 bands".
        (34, 20) => vec![
            (2 * of(0) + of(1)) / 3,
            (of(1) + 2 * of(2)) / 3,
            (2 * of(3) + of(4)) / 3,
            (of(4) + 2 * of(5)) / 3,
            (of(6) + of(7)) / 2,
            (of(8) + of(9)) / 2,
            of(10),
            of(11),
            (of(12) + of(13)) / 2,
            (of(14) + of(15)) / 2,
            of(16),
            of(17),
            of(18),
            of(19),
            (of(20) + of(21)) / 2,
            (of(22) + of(23)) / 2,
            (of(24) + of(25)) / 2,
            (of(26) + of(27)) / 2,
            (of(28) + of(29) + of(30) + of(31)) / 4,
            (of(32) + of(33)) / 2,
        ],
        // The bands of 20 that lie in each of 34.
        (own @ (10 | 20), 34) => {
            const OF: [usize; 34] = [
                0, 0, 1, 2, 2, 3, 4, 4, 5, 5, 6, 7, 8, 8, 9, 9, 10, 11, 12, 13, 14, 14, 15, 15, 16,
                16, 17, 17, 18, 18, 18, 18, 19, 19,
            ];
            OF.iter().map(|at| of(at * own / 20)).collect()
        }
        (_, count) => (0..count).map(of).collect(),
    }
}

/// The rows of all envelopes, each told from the band before or from the envelope before.
fn rows(
    bits: &mut Bits<'_>,
    (envelopes, count): (usize, usize),
    [across, along]: [&Tree; 2],
    last: Option<&Row>,
    fits: impl Fn(i32) -> i32,
) -> Vec<Row> {
    let mut last = last.map(|row| spread(row, count)).unwrap_or(vec![0; count]);
    let one = |_| {
        let is_along = bits.flag();
        let mut before = 0;
        for of in &mut last {
            let step = code(bits, if is_along { along } else { across });
            before = fits(if is_along { *of } else { before } + step);
            *of = before;
        }
        last.clone()
    };
    (0..envelopes).map(one).collect()
}

const COUNTS: [usize; 3] = [10, 20, 34];

impl Side {
    /// Reads the next frame's. Whether it is one that this decoder knows.
    pub fn reads(&mut self, bits: &mut Bits<'_>) -> bool {
        if bits.flag() {
            self.level = bits.flag().then(|| bits.take(3) as usize);
            self.likeness = bits.flag().then(|| bits.take(3) as usize);
            self.has_more = bits.flag();
        }
        if self.level.is_some_and(|of| of > 5) || self.likeness.is_some_and(|of| of > 5) {
            return false;
        }
        let is_free = bits.flag();
        let count = match (is_free, bits.take(2) as usize) {
            (true, count) => count + 1,
            (false, count) => [0, 1, 2, 4][count],
        };
        self.ends = match is_free {
            true => (0..count).map(|_| bits.take(5) as usize + 1).collect(),
            false => (1..=count).map(|at| 32 * at / count).collect(),
        };
        let is_fine = self.is_fine();
        self.levels = match self.level {
            Some(mode) => {
                let most = if is_fine { 15 } else { 7 };
                let trees = match is_fine {
                    true => [FINE_ACROSS, FINE_ALONG],
                    false => [LEVELS_ACROSS, LEVELS_ALONG],
                };
                let how = (count, COUNTS[mode % 3]);
                rows_or_last(bits, how, trees, &self.levels, |of| of.clamp(-most, most))
            }
            None => Vec::new(),
        };
        self.likenesses = match self.likeness {
            Some(mode) => {
                let trees = [LIKENESS_ACROSS, LIKENESS_ALONG];
                let how = (count, COUNTS[mode % 3]);
                rows_or_last(bits, how, trees, &self.likenesses, |of| of.clamp(0, 7))
            }
            None => Vec::new(),
        };
        if self.has_more {
            let mut size = bits.take(4) as usize;
            size += if size == 15 { bits.take(8) as usize } else { 0 };
            let ends = bits.at() + 8 * size;
            // Those of the phases alone have a number.
            if size > 0 && bits.take(2) == 0 {
                self.has_phases = bits.flag();
                let bands = [5, 11, 17][self.level.unwrap_or(1) % 3];
                self.phases = match self.has_phases {
                    true => self.reads_phases(bits, (count, bands)),
                    false => [Vec::new(), Vec::new()],
                };
            }
            bits.goes_to(ends);
        }
        !bits.is_over()
    }

    /// Of each envelope both in turn.
    fn reads_phases(&self, bits: &mut Bits<'_>, (count, bands): (usize, usize)) -> [Vec<Row>; 2] {
        let mut last = [0, 1].map(|of: usize| self.phases[of].last().cloned());
        let mut all = [Vec::new(), Vec::new()];
        for _ in 0..count {
            for of in 0..2 {
                let trees = [[PHASES_ACROSS, PHASES_ALONG], [TURNS_ACROSS, TURNS_ALONG]][of];
                let row = rows(bits, (1, bands), trees, last[of].as_ref(), |of| of & 7);
                last[of] = row.last().cloned();
                all[of].extend(row);
            }
        }
        all
    }

    pub fn is_fine(&self) -> bool {
        self.level.is_some_and(|of| of > 2)
    }

    /// "icc_mode" of 3 and more: how the two are mixed.
    pub fn is_other(&self) -> bool {
        self.likeness.is_some_and(|of| of > 2)
    }

    /// Of an envelope, for each band: how much louder the left one is, how alike the two are, and their phases.
    pub fn row(&self, envelope: usize) -> [[i32; 4]; BANDS] {
        let of = |rows: &[Row]| {
            let row = rows.get(envelope).or(rows.last());
            row.map(|row| spread(row, BANDS)).unwrap_or(vec![0; BANDS])
        };
        let (levels, likenesses) = (of(&self.levels), of(&self.likenesses));
        let phase = |of: usize, band: usize| {
            let rows = &self.phases[of];
            let row = rows.get(envelope).or(rows.last());
            let row = row.filter(|_| self.has_phases && band < PHASED);
            row.and_then(|row| row.get(band)).copied().unwrap_or(0)
        };
        std::array::from_fn(|band| {
            [
                levels[band],
                likenesses[band],
                phase(0, band),
                phase(1, band),
            ]
        })
    }

    pub fn has_phases(&self) -> bool {
        self.has_phases
    }
}

/// Those of the last envelope of the frame before where this one has none.
fn rows_or_last(
    bits: &mut Bits<'_>,
    how: (usize, usize),
    trees: [&Tree; 2],
    old: &[Row],
    fits: impl Fn(i32) -> i32,
) -> Vec<Row> {
    let all = rows(bits, how, trees, old.last(), fits);
    match all.is_empty() {
        true => old.last().cloned().into_iter().collect(),
        false => all,
    }
}

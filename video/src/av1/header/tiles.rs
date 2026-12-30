//! How a frame is divided into tiles (AV1 §5.9.15 "Tile info syntax").

use super::super::bits::Bits;

#[derive(Clone, Debug)]
pub struct Tiles {
    /// Where each column and row of tiles begins, in units of four samples, and behind the last the frame's side.
    pub columns: Vec<usize>,
    pub rows: Vec<usize>,
    /// TileColsLog2 + TileRowsLog2.
    pub number_bits: u32,
    /// TileSizeBytes.
    pub size_bytes: usize,
    /// context_update_tile_id.
    pub last: usize,
}

const MOST: usize = 64;
const WIDEST: usize = 4096;
const LARGEST: usize = 4096 * 2304;

/// tile_log2.
fn log2(size: usize, target: usize) -> u32 {
    target.div_ceil(size).next_power_of_two().ilog2()
}

impl Tiles {
    /// `units` are MiCols and MiRows.
    pub fn read(bits: &mut Bits, units: [usize; 2], is_large: bool) -> Option<Tiles> {
        let shift = if is_large { 5 } else { 4 };
        let [across, down] = units.map(|side| side.div_ceil(1 << shift));
        let widest = WIDEST >> (shift + 2);
        let largest = LARGEST >> (2 * (shift + 2));
        let least = log2(widest, across);
        let least_all = least.max(log2(largest, across * down));
        let starts = |sizes: &[usize], side: usize| {
            let mut at = 0;
            let mut starts: Vec<usize> = Vec::with_capacity(sizes.len() + 1);
            for size in sizes {
                starts.push(at << shift);
                at += size;
            }
            starts.push(side);
            starts
        };
        let (columns, rows, column_bits, row_bits);
        if bits.flag()? {
            let mut uniform = |least: u32, count: usize| {
                let most = log2(1, count.min(MOST));
                let mut log = least;
                while log < most && bits.flag()? {
                    log += 1;
                }
                let size = count.div_ceil(1 << log);
                Some((vec![size; count.div_ceil(size)], log))
            };
            (columns, column_bits) = uniform(least, across)?;
            (rows, row_bits) = uniform(least_all.saturating_sub(column_bits), down)?;
        } else {
            let mut stated = |count: usize, most: usize| {
                let (mut sizes, mut at) = (Vec::new(), 0);
                while at < count {
                    let size = bits.ns((count - at).min(most) as u32)? as usize + 1;
                    sizes.push(size);
                    at += size;
                }
                Some(sizes)
            };
            columns = stated(across, widest)?;
            let all = across * down;
            let largest = if least_all > 0 {
                all >> (least_all + 1)
            } else {
                all
            };
            let widest = *columns.iter().max()?;
            rows = stated(down, (largest / widest).max(1))?;
            column_bits = log2(1, columns.len());
            row_bits = log2(1, rows.len());
        }
        if columns.len() > MOST || rows.len() > MOST {
            return None;
        }
        let number_bits = column_bits + row_bits;
        let (mut size_bytes, mut last) = (0, 0);
        if number_bits > 0 {
            last = bits.f(number_bits)? as usize;
            size_bytes = bits.f(2)? as usize + 1;
        }
        Some(Tiles {
            columns: starts(&columns, units[0]),
            rows: starts(&rows, units[1]),
            number_bits,
            size_bytes,
            last,
        })
        .filter(|of| of.last < of.count())
    }

    pub fn count(&self) -> usize {
        (self.columns.len() - 1) * (self.rows.len() - 1)
    }
}

//! ISO/IEC 14496-12 §8.6 and §8.7: the samples of a track of a file that has them all in its movie box.
//!
//! A table may say that there are four thousand million samples in a few bytes. So none is made a list of: they are gone through one by one, for as far
//! as somebody asks.

use super::find;
use crate::number;
use crate::track::Sample;

/// A full box of rows of `wide` bytes, of which `count` says how many there are: those that stand there.
#[derive(Clone, Copy)]
struct Rows<'a> {
    bytes: &'a [u8],
    wide: usize,
}

impl<'a> Rows<'a> {
    /// `head`: how many bytes stand before the count, which is a version and flags at least.
    fn of(content: Option<&'a [u8]>, head: usize, wide: usize) -> Rows<'a> {
        let rows = || {
            let content = content?;
            let count = usize::try_from(number(content, head, 4)?).ok()?;
            let rows = &content[head + 4..];
            let there = (rows.len() / wide).min(count);
            Some(&rows[..there * wide])
        };
        let bytes = rows().unwrap_or(&[]);
        Rows { bytes, wide }
    }

    fn len(&self) -> usize {
        self.bytes.len() / self.wide
    }

    /// The number in so many bytes of a row.
    fn cell(&self, row: usize, at: usize, count: usize) -> Option<u64> {
        let row = row.checked_mul(self.wide)?;
        number(self.bytes, row.checked_add(at)?, count)
    }
}

/// Rows that say for how many samples in turn each is.
struct Runs<'a> {
    rows: Rows<'a>,
    row: usize,
    /// How many more are of this row.
    left: u64,
}

impl<'a> Runs<'a> {
    fn of(rows: Rows<'a>) -> Runs<'a> {
        Runs {
            rows,
            row: 0,
            left: rows.cell(0, 0, 4).unwrap_or(0),
        }
    }

    /// What the row of the next sample says, or none behind the last.
    fn next(&mut self) -> Option<u32> {
        while self.left == 0 {
            self.row += 1;
            self.left = self.rows.cell(self.row, 0, 4)?;
        }
        self.left -= 1;
        self.rows.cell(self.row, 4, 4).map(|of| of as u32)
    }
}

/// How long each sample is: §8.7.3 Sample Size Boxes.
enum Sizes<'a> {
    All {
        size: u32,
        count: u64,
    },
    Each {
        rows: Rows<'a>,
    },
    /// So many bits each, at the most 16.
    Compact {
        bytes: &'a [u8],
        bits: u32,
        count: u64,
    },
}

impl Sizes<'_> {
    fn of(table: &[u8]) -> Option<Sizes<'_>> {
        if let Some(sizes) = find(table, &[b"stsz"]) {
            let (size, count) = (number(sizes, 4, 4)? as u32, number(sizes, 8, 4)?);
            return Some(match size {
                0 => Sizes::Each {
                    rows: Rows::of(Some(sizes), 8, 4),
                },
                size => Sizes::All { size, count },
            });
        }
        let sizes = find(table, &[b"stz2"])?;
        let (bits, count) = (*sizes.get(7)?, number(sizes, 8, 4)?);
        matches!(bits, 4 | 8 | 16).then_some(Sizes::Compact {
            bytes: &sizes[12..],
            bits: u32::from(bits),
            count,
        })
    }

    fn of_sample(&self, i: u64) -> Option<u32> {
        match self {
            Sizes::All { size, count } => (i < *count).then_some(*size),
            Sizes::Each { rows } => rows
                .cell(usize::try_from(i).ok()?, 0, 4)
                .map(|of| of as u32),
            Sizes::Compact { bytes, bits, count } if i < *count => {
                let bit = i.checked_mul(u64::from(*bits))?;
                let at = usize::try_from(bit / 8).ok()?;
                match bits {
                    4 if bit % 8 == 0 => bytes.get(at).map(|of| u32::from(of >> 4)),
                    4 => bytes.get(at).map(|of| u32::from(of & 15)),
                    bits => number(bytes, at, *bits as usize / 8).map(|of| of as u32),
                }
            }
            Sizes::Compact { .. } => None,
        }
    }
}

/// The samples of a track, one after the other as they are decoded.
pub struct Samples<'a> {
    /// The next, from 0 on.
    i: u64,
    decoded: i64,
    /// §8.6.6: how much of the track comes before what is shown first.
    skips: i64,
    durations: Runs<'a>,
    /// §8.6.1.3 Composition Time to Sample Box, if there is one.
    offsets: Option<Runs<'a>>,
    sizes: Sizes<'a>,
    /// §8.6.2 Sync Sample Box, if there is one, and the next row of it. Without it each is one.
    syncs: Option<(Rows<'a>, usize)>,
    /// §8.7.4 Sample To Chunk Box, and its row for this chunk.
    chunks: Rows<'a>,
    row: usize,
    /// §8.7.5 Chunk Offset Box, whose numbers have so many bytes, and which chunk this is, from 0 on.
    places: Rows<'a>,
    chunk: usize,
    /// How many samples are left of the chunk, and where the next begins.
    left: u64,
    at: u64,
}

impl<'a> Samples<'a> {
    /// `table`: a sample table box. None where it has no sizes or no places.
    pub fn of(table: &'a [u8], skips: i64) -> Option<Samples<'a>> {
        let offsets = find(table, &[b"ctts"]);
        let syncs = find(table, &[b"stss"]);
        let places = match find(table, &[b"stco"]) {
            Some(places) => Rows::of(Some(places), 4, 4),
            None => Rows::of(Some(find(table, &[b"co64"])?), 4, 8),
        };
        let mut samples = Samples {
            i: 0,
            decoded: 0,
            skips,
            durations: Runs::of(Rows::of(find(table, &[b"stts"]), 4, 8)),
            offsets: offsets.map(|of| Runs::of(Rows::of(Some(of), 4, 8))),
            sizes: Sizes::of(table)?,
            syncs: syncs.map(|of| (Rows::of(Some(of), 4, 4), 0)),
            chunks: Rows::of(find(table, &[b"stsc"]), 4, 12),
            row: 0,
            places,
            chunk: 0,
            left: 0,
            at: 0,
        };
        samples.begins_chunk();
        Some(samples)
    }

    /// The chunk of the number `chunk` begins, if there is one.
    fn begins_chunk(&mut self) -> Option<()> {
        let number = self.chunk as u64 + 1;
        while self
            .chunks
            .cell(self.row + 1, 0, 4)
            .is_some_and(|first| first <= number)
        {
            self.row += 1;
        }
        self.at = self.places.cell(self.chunk, 0, self.places.wide)?;
        self.left = self.chunks.cell(self.row, 4, 4)?;
        Some(())
    }
}

impl Iterator for Samples<'_> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        while self.left == 0 {
            self.chunk += 1;
            if self.chunk >= self.places.len() {
                return None;
            }
            self.begins_chunk()?;
        }
        let length = self.sizes.of_sample(self.i)?;
        // A track whose times end before its samples do goes on without any.
        let duration = self.durations.next().unwrap_or(0);
        // Of version 0 too the numbers have a sign: ffmpeg and QuickTime write such.
        let offset = self.offsets.as_mut().and_then(Runs::next).unwrap_or(0) as i32;
        let is_sync = match &mut self.syncs {
            None => true,
            Some((rows, row)) => {
                while rows.cell(*row, 0, 4).is_some_and(|of| of < self.i + 1) {
                    *row += 1;
                }
                rows.cell(*row, 0, 4) == Some(self.i + 1)
            }
        };
        let sample = Sample {
            at: self.at,
            length,
            decoded: self.decoded.saturating_sub(self.skips),
            shown: (self.decoded.saturating_add(offset.into())).saturating_sub(self.skips),
            duration,
            is_sync,
        };
        self.i += 1;
        self.left -= 1;
        self.at = self.at.checked_add(length.into())?;
        self.decoded = self.decoded.saturating_add(duration.into());
        Some(sample)
    }
}

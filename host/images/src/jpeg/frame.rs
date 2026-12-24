//! libjpeg-turbo's decompressor between the markers and the samples: the scans' decoding into coefficients or blocks (jdinput.c,
//! jdcoefct.c, jddiffct.c) and the image's rows of MCUs out of them, whichever scan is shown.

use super::entropy::{Band, Bits, Block, Table};
use super::markers::{Coded, Markers, Reached, Read, Scan, Stop};
use super::{idct, lossless, smooth, typical};

/// A component as the scans know it.
pub struct Plane {
    /// Its blocks in an MCU of the frame, across and down. In a lossless frame a sample stands for a block.
    pub h: usize,
    pub v: usize,
    /// Its blocks across and down.
    pub across: usize,
    pub down: usize,
    /// Its samples across and down.
    pub width: usize,
    pub height: usize,
    /// The table it named, as the first scan of it found it.
    quant: Option<[u16; 64]>,
    /// The one the output pass goes by, all 0 where no scan of it came yet.
    shown_quant: [u16; 64],
    /// The coefficients of each row of MCUs, as many blocks across as whole MCUs have. Empty while they are all 0.
    blocks: Vec<Vec<Block>>,
    /// The samples of an even and of an odd row of MCUs, `stride` apart.
    samples: [Vec<u8>; 2],
    pub stride: usize,
    /// For each coefficient how far it is known: -1 for not at all, or the bits still to come. And as it was before the scan.
    pub known: [i32; 64],
    pub known_before: [i32; 64],
}

impl Plane {
    /// A block's coefficients, None for zeroes.
    pub fn block(&self, row: usize, column: usize) -> Option<&Block> {
        let across = self.across.next_multiple_of(self.h);
        let blocks = self.blocks.get(row / self.v)?;
        blocks.get(row % self.v * across + column)
    }

    pub fn quant(&self) -> Option<&[u16; 64]> {
        self.quant.as_ref()
    }

    /// A row of its samples, of the last two rows of MCUs that were made.
    pub fn row(&self, at: usize, unit: usize) -> &[u8] {
        let (mcu, row) = (at / (self.v * unit), at % (self.v * unit));
        &self.samples[mcu & 1][row * self.stride..][..self.stride]
    }

    /// Its blocks down in the row of MCUs `mcu` of `mcus`.
    fn down_in(&self, mcu: usize, mcus: usize) -> usize {
        match self.down % self.v {
            0 => self.v,
            rest if mcu + 1 == mcus => rest,
            _ => self.v,
        }
    }
}

/// What a block read into the coefficients that are kept costs, in the bytes of work a decode counts by.
const BLOCK: usize = 32;

/// The scan being read.
struct Reading {
    scan: Scan,
    /// For each of its components the tables' places in `tables`: DC and AC.
    tables: Vec<Table>,
    of: Vec<(usize, usize)>,
    bits: Bits,
    dc: [i32; 4],
    run: u32,
    /// MCUs until the next restart.
    to_go: u32,
    lossless: lossless::Rows,
}

/// What a call of `consume` came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consumed {
    /// A row of MCUs, or the last of a scan.
    Row,
    /// A marker that begins no scan.
    Marker,
    Scan,
    End,
}

pub struct Frame {
    pub markers: Markers,
    pub planes: Vec<Plane>,
    pub width: usize,
    pub height: usize,
    pub progressive: bool,
    pub lossless: bool,
    precision: u8,
    /// The most any component has of `h` and `v`.
    pub max_h: usize,
    pub max_v: usize,
    /// A block's side in samples.
    pub unit: usize,
    /// The rows of MCUs.
    pub mcus: usize,
    /// The image comes in several scans, whose coefficients are kept.
    pub several: bool,
    reading: Option<Reading>,
    /// A scan whose header was read and which is not begun.
    waiting: Option<Scan>,
    pub scans: u32,
    pub in_row: usize,
    /// The rows of MCUs of the scan shown that are made.
    pub out_row: usize,
    pub shown: u32,
    pub ended: bool,
    /// Where the bytes ended; nothing is read after.
    dry: bool,
    /// The last row of MCUs whose data was there.
    pub good_row: usize,
    smoothing: Option<Vec<smooth::Known>>,
    /// Blocks and samples made since they were last counted.
    pub made: usize,
}

impl Frame {
    /// jpeg_read_header's initial_setup, at the image's first scan.
    pub fn new(markers: Markers, scan: Scan) -> Read<Frame> {
        let of = markers.frame.clone().expect("a scan follows a frame");
        let factors = of.components.iter().flat_map(|c| [c.h, c.v]);
        if of.width.max(of.height) > 65500 {
            return Err(Stop::Failed("a side of more than 65500"));
        }
        let precise = if of.lossless {
            (2..=16).contains(&of.precision)
        } else {
            matches!(of.precision, 8 | 12)
        };
        if !precise {
            return Err(Stop::Failed("samples of so many bits"));
        }
        if of.components.len() > 10 || factors.clone().any(|f| !(1..=4).contains(&f)) {
            return Err(Stop::Failed("sampling factors"));
        }
        let max_h = of
            .components
            .iter()
            .map(|c| c.h)
            .max()
            .expect("a component");
        let max_v = of
            .components
            .iter()
            .map(|c| c.v)
            .max()
            .expect("a component");
        let unit = if of.lossless { 1 } else { 8 };
        let (width, height) = (usize::from(of.width), usize::from(of.height));
        let planes = of.components.iter().map(|c| {
            let across = (width * c.h).div_ceil(max_h * unit);
            Plane {
                h: c.h,
                v: c.v,
                across,
                down: (height * c.v).div_ceil(max_v * unit),
                width: (width * c.h).div_ceil(max_h),
                height: (height * c.v).div_ceil(max_v),
                quant: None,
                shown_quant: [0; 64],
                blocks: Vec::new(),
                samples: [const { Vec::new() }; 2],
                stride: across.next_multiple_of(c.h) * unit,
                known: [-1; 64],
                known_before: [0; 64],
            }
        });
        Ok(Frame {
            planes: planes.collect(),
            width,
            height,
            progressive: of.progressive,
            lossless: of.lossless,
            precision: of.precision,
            max_h,
            max_v,
            unit,
            mcus: height.div_ceil(max_v * unit),
            several: scan.coded.len() < of.components.len() || of.progressive,
            reading: None,
            waiting: Some(scan),
            scans: 1,
            in_row: 0,
            out_row: 0,
            shown: 0,
            ended: false,
            dry: false,
            good_row: 0,
            smoothing: None,
            made: 0,
            markers,
        })
    }

    /// jpeg_start_decompress's part of it: what the decoder has no means for, and the first scan.
    pub fn start(&mut self) -> Read<()> {
        let of = self.markers.frame.as_ref().expect("a frame");
        if of.arithmetic {
            return Err(Stop::Failed("arithmetic coding"));
        }
        if self.precision > 8 {
            return Err(Stop::Failed("samples of more than 8 bits"));
        }
        if !self.lossless && !self.progressive {
            for i in 0..2 {
                self.markers.dc[i].get_or_insert_with(|| typical::DC[i].clone());
                self.markers.ac[i].get_or_insert_with(|| typical::AC[i].clone());
            }
        }
        for p in &mut self.planes {
            if self.several {
                p.blocks = Vec::new();
                p.blocks.resize_with(self.mcus, Vec::new);
            }
            let rows = p.v * self.unit;
            p.samples = std::array::from_fn(|_| vec![0; p.stride * rows]);
        }
        let first = self.waiting.take().expect("the first scan");
        self.begin(first)
    }

    /// start_input_pass.
    fn begin(&mut self, scan: Scan) -> Read<()> {
        const PROGRESSION: Stop = Stop::Failed("a scan of no band");
        let m = &mut self.markers;
        if scan.coded.len() > 1 {
            let blocks = scan
                .coded
                .iter()
                .map(|c| self.planes[c.component].h * self.planes[c.component].v);
            if blocks.sum::<usize>() > 10 {
                return Err(Stop::Failed("an MCU of more than 10 blocks"));
            }
        }
        if !self.lossless {
            let of = &m.frame.as_ref().expect("a frame").components;
            for c in &scan.coded {
                let quant = &mut self.planes[c.component].quant;
                if quant.is_none() {
                    let named = m.quants.get(usize::from(of[c.component].quant));
                    let table = named.copied().flatten();
                    *quant =
                        Some(table.ok_or(Stop::Failed("a quantization table that is not there"))?);
                }
            }
        }
        let (first, last) = (usize::from(scan.first), usize::from(scan.last));
        let (mut needs_dc, mut needs_ac) = (true, !self.lossless);
        if self.progressive {
            let whole = if first == 0 {
                last == 0
            } else {
                first <= last && last < 64 && scan.coded.len() == 1
            };
            if !whole || scan.high != 0 && scan.low + 1 != scan.high || scan.low > 13 {
                return Err(PROGRESSION);
            }
            for c in &scan.coded {
                let p = &mut self.planes[c.component];
                for k in first.min(1)..=last.max(9) {
                    p.known_before[k] = if self.scans > 1 { p.known[k] } else { 0 };
                }
                p.known[first..=last].fill(scan.low.into());
            }
            needs_dc = first == 0 && scan.high == 0;
            needs_ac = first != 0;
        }
        let mut tables = Vec::new();
        let mut of = Vec::new();
        for Coded { dc, ac, .. } in &scan.coded {
            let at = tables.len();
            if needs_dc {
                let codes = m.dc.get(usize::from(*dc)).and_then(Option::as_ref);
                tables.push(Table::new(
                    codes,
                    Some(if self.lossless { 16 } else { 15 }),
                )?);
            }
            if needs_ac {
                let codes = m.ac.get(usize::from(*ac)).and_then(Option::as_ref);
                tables.push(Table::new(codes, None)?);
            }
            of.push((at, tables.len().saturating_sub(1)));
        }
        let interval = usize::from(m.interval);
        let mut rows = lossless::Rows::default();
        if self.lossless {
            let good = (1..=7).contains(&first)
                && last == 0
                && scan.high == 0
                && scan.low < self.precision;
            if !good {
                return Err(PROGRESSION);
            }
            let across = match &scan.coded[..] {
                [c] => self.planes[c.component].across,
                _ => self.width.div_ceil(self.max_h),
            };
            if interval % across != 0 {
                return Err(Stop::Failed("restarts within a row"));
            }
            rows = lossless::Rows::new(&scan, &self.planes, self.precision);
        }
        self.reading = Some(Reading {
            scan,
            tables,
            of,
            bits: Bits::default(),
            dc: [0; 4],
            run: 0,
            to_go: interval as u32,
            lossless: rows,
        });
        self.in_row = 0;
        Ok(())
    }

    /// Whether each component has its DC, which only a progressive image tells before its end.
    pub fn all_seen(&self) -> bool {
        if self.progressive {
            self.planes.iter().all(|p| p.known[0] != -1)
        } else {
            self.ended
        }
    }

    /// consume_input: a row of MCUs of the scan being read, or a marker behind it.
    pub fn consume(&mut self) -> Read<Consumed> {
        if self.ended {
            return Ok(Consumed::End);
        }
        if self.dry {
            return Err(Stop::Ended);
        }
        let before = self.markers.at;
        let done = if self.reading.is_some() {
            self.read_row()
        } else {
            self.read_markers()
        };
        self.made += self.markers.at - before;
        self.dry = done == Err(Stop::Ended);
        done
    }

    fn read_markers(&mut self) -> Read<Consumed> {
        match self.markers.read()? {
            Reached::End => {
                self.ended = true;
                self.shown = self.shown.min(self.scans);
                Ok(Consumed::End)
            }
            Reached::Marker => Ok(Consumed::Marker),
            Reached::Scan(_) if !self.several => Err(Stop::Failed("a scan after the last")),
            Reached::Scan(scan) => {
                self.scans += 1;
                self.begin(scan)?;
                Ok(Consumed::Scan)
            }
        }
    }

    /// consume_data and decompress_onepass: the next row of MCUs, into the coefficients kept, or as samples.
    fn read_row(&mut self) -> Read<Consumed> {
        let mut reading = self.reading.take().expect("a scan is being read");
        let mcu_row = self.in_row;
        let done = if self.lossless {
            self.read_lossless(&mut reading, mcu_row)
        } else {
            self.read_blocks(&mut reading, mcu_row)
        };
        self.reading = Some(reading);
        done?;
        self.in_row += 1;
        if self.in_row == self.mcus {
            self.reading = None;
        }
        Ok(Consumed::Row)
    }

    fn read_blocks(&mut self, r: &mut Reading, mcu_row: usize) -> Read<()> {
        let alone = r.scan.coded.len() == 1;
        let of = &self.planes[r.scan.coded[0].component];
        let (rows, across) = if alone {
            (of.down_in(mcu_row, self.mcus), of.across)
        } else {
            (1, self.width.div_ceil(self.max_h * 8))
        };
        if self.several {
            for c in &r.scan.coded {
                let p = &mut self.planes[c.component];
                let blocks = p.across.next_multiple_of(p.h) * p.v;
                let row = &mut p.blocks[mcu_row];
                if row.is_empty() {
                    row.try_reserve_exact(blocks)
                        .map_err(|_| Stop::Failed("no room for its coefficients"))?;
                    row.resize(blocks, [0; 64]);
                }
            }
        }
        let band = Band {
            first: r.scan.first.into(),
            last: r.scan.last.into(),
            low: r.scan.low.into(),
        };
        let refines = r.scan.high != 0;
        /* An MCU of a sequential scan without restarts has its blocks decoded quietly with so many bytes ahead of it. */
        let quietly = !self.progressive && self.markers.interval == 0;
        let blocks = |c: &Coded| {
            if alone {
                1
            } else {
                self.planes[c.component].h * self.planes[c.component].v
            }
        };
        let quiet = 512 * r.scan.coded.iter().map(blocks).sum::<usize>();
        let m = &mut self.markers;
        for row in 0..rows {
            for column in 0..across {
                if !r.bits.insufficient {
                    self.good_row = mcu_row;
                }
                if m.interval != 0 {
                    if r.to_go == 0 {
                        r.bits.restart(m)?;
                        r.dc = [0; 4];
                        r.run = 0;
                        r.to_go = m.interval.into();
                    }
                    r.to_go -= 1;
                }
                /* A refinement of DC reads its zeroes where the data is gone; it changes nothing. */
                let quiet = quietly && m.unread == 0 && m.rest().len() >= quiet;
                let skipped =
                    r.bits.insufficient && !(self.progressive && band.first == 0 && refines);
                let before = (r.bits, r.dc, m.at);
                let mut quiet = quiet && !skipped;
                'again: loop {
                    for (i, c) in r.scan.coded.iter().enumerate() {
                        let p = &mut self.planes[c.component];
                        let (h, v) = if alone { (1, 1) } else { (p.h, p.v) };
                        let (dc_table, ac_table) = r.of[i];
                        for y in 0..v {
                            for x in 0..h {
                                let (y, x) = (row + y, column * h + x);
                                if !self.several {
                                    let mut block = [0; 64];
                                    if !skipped {
                                        let tables = (&r.tables[dc_table], &r.tables[ac_table]);
                                        let dc = &mut r.dc[i];
                                        if quiet {
                                            r.bits.block::<true>(m, tables, dc, &mut block)?;
                                        } else {
                                            r.bits.block::<false>(m, tables, dc, &mut block)?;
                                        }
                                    }
                                    let quant = p.quant.as_ref().expect("a scan has its tables");
                                    let at = 8 * (y * p.stride + x);
                                    if x < p.across {
                                        idct::block(
                                            &block,
                                            quant,
                                            &mut p.samples[mcu_row & 1][at..],
                                            p.stride,
                                        );
                                    }
                                    continue;
                                }
                                if skipped {
                                    continue;
                                }
                                let wide = p.across.next_multiple_of(p.h);
                                let block = &mut p.blocks[mcu_row][y * wide + x];
                                let table = r.tables.get(dc_table);
                                match (self.progressive, band.first, refines) {
                                    (false, ..) => {
                                        let tables = (&r.tables[dc_table], &r.tables[ac_table]);
                                        let dc = &mut r.dc[i];
                                        if quiet {
                                            r.bits.block::<true>(m, tables, dc, block)?;
                                        } else {
                                            r.bits.block::<false>(m, tables, dc, block)?;
                                        }
                                    }
                                    (_, 0, true) => r.bits.refine_dc(m, band.low, &mut block[0])?,
                                    (_, 0, false) => {
                                        let t = table.expect("a first scan's table");
                                        r.bits.first_dc(
                                            m,
                                            t,
                                            band.low,
                                            &mut r.dc[i],
                                            &mut block[0],
                                        )?;
                                    }
                                    (_, _, false) => {
                                        let t = table.expect("a band's table");
                                        r.bits.first_ac(m, t, band, &mut r.run, block)?;
                                    }
                                    (_, _, true) => {
                                        let t = table.expect("a band's table");
                                        r.bits.refine_ac(m, t, band, &mut r.run, block)?;
                                    }
                                }
                            }
                        }
                    }
                    if !r.bits.met {
                        break 'again;
                    }
                    quiet = false;
                    (r.bits, r.dc, m.at) = before;
                }
            }
        }
        if self.several {
            self.made += rows * across * r.scan.coded.len() * BLOCK;
        }
        Ok(())
    }

    fn read_lossless(&mut self, r: &mut Reading, mcu_row: usize) -> Read<()> {
        let alone = r.scan.coded.len() == 1;
        let of = &self.planes[r.scan.coded[0].component];
        let (rows, across) = if alone {
            (of.down_in(mcu_row, self.mcus), of.across)
        } else {
            (1, self.width.div_ceil(self.max_h))
        };
        let m = &mut self.markers;
        for row in 0..rows {
            if m.interval != 0 {
                if r.to_go == 0 {
                    r.bits.restart(m)?;
                    r.lossless.restart();
                    r.to_go = m.interval.into();
                }
                r.to_go -= across as u32;
            }
            if r.bits.insufficient {
                r.lossless.clear(row, alone);
                r.lossless.restart();
                continue;
            }
            for column in 0..across {
                for (i, c) in r.scan.coded.iter().enumerate() {
                    let p = &self.planes[c.component];
                    let (h, v) = if alone { (1, 1) } else { (p.h, p.v) };
                    for y in 0..v {
                        for x in 0..h {
                            let d = r.bits.difference(m, &r.tables[r.of[i].0])?;
                            r.lossless.set(i, row + y, column * h + x, d);
                        }
                    }
                }
            }
        }
        for (i, c) in r.scan.coded.iter().enumerate() {
            let p = &mut self.planes[c.component];
            let rows = p.down_in(mcu_row, self.mcus);
            let across = p.across;
            for row in 0..rows {
                let made = r.lossless.row(i, row);
                if self.several {
                    let kept = &mut p.blocks[mcu_row];
                    let blocks = (p.stride * p.v).div_ceil(64);
                    if kept.is_empty() {
                        kept.resize(blocks, [0; 64]);
                    }
                    let flat = kept.as_flattened_mut();
                    for (x, s) in made[..across].iter().enumerate() {
                        flat[row * p.stride + x] = i16::from(*s);
                    }
                } else {
                    p.samples[mcu_row & 1][row * p.stride..][..across]
                        .copy_from_slice(&made[..across]);
                }
            }
        }
        Ok(())
    }

    /// jpeg_start_output: `scan` is to be shown, or the last where the image has fewer.
    pub fn show(&mut self, scan: u32) {
        let scan = scan.max(1);
        self.shown = if self.ended {
            scan.min(self.scans)
        } else {
            scan
        };
        self.out_row = 0;
        for p in &mut self.planes {
            /* A pass goes by the first tables there are for good. */
            if let Some(quant) = p.quant
                && p.shown_quant == [0; 64]
            {
                p.shown_quant = quant;
            }
        }
        self.smoothing = if self.progressive {
            smooth::known(&self.planes, self.scans)
        } else {
            None
        };
    }

    /// decompress_data and decompress_smooth_data: the samples of the next row of MCUs of the scan shown.
    pub fn output_row(&mut self) -> Read<()> {
        let row = self.out_row;
        if !self.several {
            self.consume()?;
        } else {
            let smoothed = self.smoothing.is_some();
            while !self.ended && self.waits(row, smoothed) {
                self.consume()?;
            }
            for i in 0..self.planes.len() {
                self.transform(i, row)?;
            }
        }
        self.out_row += 1;
        Ok(())
    }

    /// Whether more of the image has to be read before `row` of the scan shown can be.
    fn waits(&self, row: usize, smoothed: bool) -> bool {
        if self.scans != self.shown {
            return self.scans < self.shown;
        }
        /* A scan of DC goes two rows ahead, between two scans too. */
        let ahead = if smoothed && self.markers.first == 0 {
            2
        } else {
            0
        };
        self.in_row <= row + ahead
    }

    fn transform(&mut self, i: usize, mcu_row: usize) -> Read<()> {
        let p = &mut self.planes[i];
        if self.lossless && p.blocks[mcu_row].is_empty() {
            return Err(Stop::Failed("a component no scan brought"));
        }
        let mut samples = std::mem::take(&mut p.samples[mcu_row & 1]);
        let rows = p.down_in(mcu_row, self.mcus);
        if self.lossless {
            let kept = p.blocks[mcu_row].as_flattened();
            samples
                .iter_mut()
                .zip(kept)
                .for_each(|(to, s)| *to = *s as u8);
        } else if let Some(known) = &self.smoothing {
            let latest = mcu_row <= self.good_row;
            let last = self.mcus;
            smooth::row(
                p,
                &known[i],
                latest,
                (mcu_row, last, rows),
                &p.shown_quant,
                &mut samples,
            );
        } else {
            for y in 0..rows {
                for x in 0..p.across {
                    let block = p.block(mcu_row * p.v + y, x).unwrap_or(&[0; 64]);
                    let at = 8 * (y * p.stride + x);
                    idct::block(block, &p.shown_quant, &mut samples[at..], p.stride);
                }
            }
        }
        self.planes[i].samples[mcu_row & 1] = samples;
        Ok(())
    }
}

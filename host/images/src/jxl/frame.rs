//! A frame of an image (ISO/IEC 18181-1, Annex G): its sections, and what they make of samples until those are the image's.

use super::Fault;
use super::Fault::Broken;
use super::bits::Bits;
use super::blend::{self, Mode, Way};
use super::blocks::{
    Blocks, Coefficients, Correlation, Global, Group, LOWEST, Part, read_kinds, read_lowest,
};
use super::dct::Scratch;
use super::header::{self, BLOCK, Blend, Depth, Frame, FrameKind, Image, Kind};
use super::light::{self, Opsin};
use super::modular::{self, Channel, Predictor, Tree};
use super::noise::Noise;
use super::patches::Patches;
use super::plane::{Plane, Round, Strength, smoothed};
use super::splines::Splines;
use super::transforms::Step;
use crate::avif::within;
use std::ops::Range;
use std::sync::Arc;
use std::task::Poll;

/// A frame that later ones refer to.
pub struct Kept {
    /// X, Y and B or red, green and blue, and the further channels.
    pub planes: Vec<Plane>,
    /// It is in the colours of its samples, and else in the image's.
    pub is_early: bool,
}

/// What the frames before one left.
#[derive(Default)]
pub struct Before {
    pub kept: [Option<Kept>; 4],
    /// Lowest frequencies, by how many times they were made smaller.
    low: [Option<[Plane; 3]>; 4],
    /// Whether the last frame is lowest frequencies that Chrome shows where nothing is behind them.
    is_faint: bool,
    /// Where the last frame lies in the image.
    pub place: [i64; 2],
    /// How many frames were shown, and how many not since the last of them.
    counts: [u32; 2],
}

/// What the first section says.
struct First {
    patches: Option<Patches>,
    splines: Option<Splines>,
    noise: Option<Noise>,
    lowest: [f32; 3],
    tree: Option<Tree>,
    blocks: Option<Global>,
}

#[derive(Clone, Copy, Debug)]
enum At {
    First,
    Low(usize),
    Coefficients,
    Group(usize),
    Undo,
    Finish,
}

/// Where a section is in the bytes, and whether all of it is there.
#[derive(Clone)]
pub struct Section {
    pub at: Range<usize>,
    pub is_whole: bool,
}

pub struct Decoder {
    image: Arc<Image>,
    frame: Arc<Frame>,
    bytes: Arc<[u8]>,
    sections: Vec<Section>,
    at: At,
    first: Option<First>,
    channels: Vec<Channel>,
    steps: Vec<Step>,
    /// How many of the channels stand in the first section.
    count: usize,
    /// Whether anything of the picture's own channels was read.
    has_part: bool,
    blocks: Option<Blocks>,
    coefficients: Option<Coefficients>,
    planes: [Plane; 3],
    /// What the lowest frequencies alone make of the planes, for a group that has no more.
    faint: Option<[Plane; 3]>,
    scratch: Scratch,
}

/// A stream's number, by what it is of. The first is the first section's.
struct Streams {
    low: usize,
    groups: usize,
}

impl Streams {
    fn low(&self, group: usize) -> usize {
        1 + self.low + group
    }

    fn kinds(&self) -> usize {
        1 + 2 * self.low
    }

    fn tables(&self) -> usize {
        1 + 3 * self.low
    }

    fn group(&self, pass: usize, group: usize) -> usize {
        self.tables() + super::weights::TABLES + pass * self.groups + group
    }
}

fn area([width, height]: [usize; 2]) -> usize {
    width * height
}

impl Decoder {
    pub fn new(
        image: Arc<Image>,
        frame: Arc<Frame>,
        bytes: Arc<[u8]>,
        sections: Vec<Section>,
    ) -> Decoder {
        Decoder {
            image,
            frame,
            bytes,
            sections,
            at: At::First,
            first: None,
            channels: Vec::new(),
            steps: Vec::new(),
            count: 0,
            has_part: false,
            blocks: None,
            coefficients: None,
            planes: Default::default(),
            faint: None,
            scratch: Scratch::new(),
        }
    }

    fn streams(&self) -> Streams {
        Streams {
            low: area(self.frame.low_groups()),
            groups: area(self.frame.groups()),
        }
    }

    /// Goes on by about `work`, and answers the image's channels once they are there, or that the frame is not shown.
    pub fn step(
        &mut self,
        work: &mut usize,
        before: &mut Before,
    ) -> Poll<Result<Option<Vec<Plane>>, Fault>> {
        loop {
            if *work == 0 {
                return Poll::Pending;
            }
            let side = 1usize << self.frame.group;
            let all = area(self.frame.samples());
            let done = match self.at {
                At::First => 1024,
                At::Low(_) => side * side,
                At::Coefficients => 1024,
                At::Group(_) => 4 * side * side,
                At::Undo => 4 * all,
                At::Finish => 16 * area(self.frame.full()),
            };
            *work = work.saturating_sub(done.min(16 * all) + 1);
            match self.go(before) {
                Ok(None) => {}
                Ok(Some(planes)) => return Poll::Ready(Ok(planes)),
                Err(fault) => return Poll::Ready(Err(fault)),
            }
        }
    }

    /// Does what is next, and answers the planes once there is nothing left to do.
    fn go(&mut self, before: &mut Before) -> Result<Option<Option<Vec<Plane>>>, Fault> {
        let bytes = self.bytes.clone();
        let streams = self.streams();
        let section = |i: usize| Bits::new(&bytes[self.sections[i].at.clone()]);
        let is_whole = |i: usize| self.sections[i].is_whole;
        self.at = match self.at {
            At::First if !is_whole(0) => return Err(Fault::Cut),
            At::First if self.sections.len() == 1 => {
                let bits = &mut section(0);
                self.read_first(bits, before)?;
                self.read_low(bits, 0)?;
                self.end_low(before)?;
                self.read_coefficients(bits)?;
                self.read_group(&mut [bits.clone()], 0)?;
                At::Undo
            }
            At::First => {
                let mut bits = section(0);
                self.read_first(&mut bits, before)?;
                if self.sections.iter().any(|of| !of.is_whole) {
                    self.check_part()?;
                }
                At::Low(0)
            }
            At::Low(group) if group == streams.low => {
                self.end_low(before)?;
                At::Coefficients
            }
            At::Low(group) if !is_whole(1 + group) => {
                self.end_low(before)?;
                self.without_rest()?
            }
            At::Low(group) => {
                let mut bits = section(1 + group);
                self.read_low(&mut bits, group)?;
                At::Low(group + 1)
            }
            At::Coefficients if !is_whole(1 + streams.low) => self.without_rest()?,
            At::Coefficients => {
                let mut bits = section(1 + streams.low);
                self.read_coefficients(&mut bits)?;
                At::Group(0)
            }
            At::Group(group) if group == streams.groups => At::Undo,
            At::Group(group) => {
                let of = |pass: usize| 2 + streams.low + pass * streams.groups + group;
                let passes = (0..self.frame.passes())
                    .map(of)
                    .take_while(|i| is_whole(*i));
                let mut all: Vec<Bits> = passes.map(section).collect();
                self.read_group(&mut all, group)?;
                At::Group(group + 1)
            }
            At::Undo
                if self.frame.is_modular
                    && !self.has_part
                    && self.sections.iter().any(|of| !of.is_whole) =>
            {
                return Err(Fault::Cut);
            }
            At::Undo => {
                for step in std::mem::take(&mut self.steps).iter().rev() {
                    step.undo(&mut self.channels);
                }
                At::Finish
            }
            At::Finish => return self.finish(before).map(Some),
        };
        Ok(None)
    }

    /// Where a frame has its lowest frequencies already, they are shown without the rest.
    fn without_rest(&self) -> Result<At, Fault> {
        let is_squeezed = self.steps.iter().any(|of| matches!(of, Step::Squeeze(_)));
        match self.frame.has_low || self.frame.is_modular && is_squeezed {
            true => Ok(At::Group(0)),
            false => Err(Fault::Cut),
        }
    }

    /// Whether a frame that is cut is shown at all.
    fn check_part(&self) -> Result<(), Fault> {
        let is_faint = |of: &Step| match of {
            Step::Colors(..) => true,
            Step::Palette {
                channels,
                predictor,
                ..
            } => *channels == 1 && *predictor == Predictor::Zero,
            Step::Squeeze(_) => true,
        };
        let is_low =
            self.frame.kind == FrameKind::Low && self.frame.low == 1 && self.image.extra.is_empty();
        match (self.frame.is_shown() || is_low) && self.steps.iter().all(is_faint) {
            true => Ok(()),
            false => Err(Fault::Cut),
        }
    }

    /// "LfGlobal".
    fn read_first(&mut self, bits: &mut Bits, before: &Before) -> Result<(), Fault> {
        let (frame, image) = (&*self.frame, &*self.image);
        let extra = image.extra.len();
        let patches = match frame.has_patches {
            true => Some(Patches::next(bits, frame.padded(), extra, &before.kept)?),
            false => None,
        };
        let splines = match frame.has_splines {
            true => Some(Splines::next(bits, area(frame.size))?),
            false => None,
        };
        let noise = match frame.has_noise {
            true => Some(Noise::next(bits)?),
            false => None,
        };
        let mut lowest = LOWEST;
        if !bits.flag()? {
            lowest = bits.floats()?.map(|of: f32| of / 128.0);
            if lowest.iter().any(|of| *of < 1e-8) {
                return Err(Broken("steps of the lowest frequencies"));
            }
        }
        let blocks = match frame.is_modular {
            true => None,
            false => Some(Global::next(bits, lowest)?),
        };
        let is_grey = !frame.is_ycbcr && !image.is_xyb && image.encoding.is_grey;
        let colors = if is_grey { 1 } else { 3 };
        let tree = match bits.flag()? {
            false => None,
            true => {
                let most = 1024 + area(frame.size) * (colors + extra) / 16;
                Some(Tree::next(bits, most.min(1 << 22))?)
            }
        };
        let mut channels = Vec::new();
        if frame.is_modular {
            let size = frame.samples();
            channels.extend(frame.shifts[..colors].iter().map(|[x, y]| {
                Channel::new(
                    size[0].div_ceil(1 << x),
                    size[1].div_ceil(1 << y),
                    Some([*x, *y]),
                )
            }));
        }
        for times in &frame.extra_times {
            let [width, height] = frame.full().map(|side| side.div_ceil(*times as usize));
            let shift = (times / frame.times).ilog2();
            channels.push(Channel::new(width, height, Some([shift; 2])));
        }
        let colored = channels.len();
        if !channels.is_empty() {
            let header = modular::Header::next(bits)?;
            self.steps = header.apply(&mut channels, image.depth.bits)?;
            let side = 1 << frame.group;
            let is_small =
                |of: &&Channel| of.shift.is_none() || (of.width <= side && of.height <= side);
            self.count = channels.iter().take_while(is_small).count();
            let own = &mut channels[..self.count];
            if !own.iter().all(Channel::is_empty) {
                modular::read(bits, &header, tree.as_ref(), 0, own)?;
            }
            let others = channels.iter().filter(|of| of.shift.is_none()).count();
            self.has_part = self.count >= colored + others;
            channels.iter_mut().for_each(Channel::make);
        }
        self.channels = channels;
        if !frame.is_modular {
            self.blocks = Some(Blocks::new(frame));
            let [width, height] = frame.padded();
            self.planes = frame
                .shifts
                .map(|[x, y]| Plane::new(width >> x, height >> y));
        }
        self.first = Some(First {
            patches,
            splines,
            noise,
            lowest,
            tree,
            blocks,
        });
        Ok(())
    }

    /// "Modular group data": the parts that a group has of the channels whose shifts are between two.
    fn read_part(
        &mut self,
        bits: &mut Bits,
        stream: usize,
        side: usize,
        group: usize,
        shifts: (u32, u32),
    ) -> Result<(), Fault> {
        let across = self.frame.samples()[0].div_ceil(side);
        let at = [group % across * side, group / across * side];
        let mut parts = Vec::new();
        let mut own = Vec::new();
        for (i, of) in self.channels.iter().enumerate().skip(self.count) {
            let Some(shift) = of.shift else {
                continue;
            };
            let least = shift[0].min(shift[1]);
            if least < shifts.0 || least > shifts.1 {
                continue;
            }
            let [x, y] = [at[0] >> shift[0], at[1] >> shift[1]];
            let width = of.width.saturating_sub(x).min(side >> shift[0]);
            let height = of.height.saturating_sub(y).min(side >> shift[1]);
            if width > 0 && height > 0 {
                parts.push(Channel::new(width, height, of.shift));
                own.push((i, x, y));
            }
        }
        self.has_part |= !parts.is_empty();
        let tree = self.first.as_ref().and_then(|first| first.tree.as_ref());
        modular::whole(bits, tree, stream, &mut parts, self.image.depth.bits)?;
        for ((i, x, y), part) in own.into_iter().zip(parts) {
            let to = &mut self.channels[i];
            for row in 0..part.height {
                to.data[(y + row) * to.width + x..][..part.width].copy_from_slice(part.row(row));
            }
        }
        Ok(())
    }

    /// "LfGroup".
    fn read_low(&mut self, bits: &mut Bits, group: usize) -> Result<(), Fault> {
        let streams = self.streams();
        let frame = self.frame.clone();
        let mut blocks = self.blocks.take();
        let first = self.first.as_ref().expect("the first section is the first");
        if let (Some(global), Some(blocks), false) = (&first.blocks, &mut blocks, frame.has_low) {
            read_lowest(bits, &frame, global, first.tree.as_ref(), group, blocks)?;
        }
        self.read_part(
            bits,
            streams.low(group),
            8 << frame.group,
            group,
            (3, u32::MAX),
        )?;
        let first = self.first.as_ref().expect("the first section is the first");
        if let Some(blocks) = &mut blocks {
            read_kinds(
                bits,
                &frame,
                first.tree.as_ref(),
                group,
                streams.kinds(),
                blocks,
            )?;
        }
        self.blocks = blocks;
        Ok(())
    }

    /// Once all the lowest frequencies are there.
    fn end_low(&mut self, before: &Before) -> Result<(), Fault> {
        let first = self.first.as_ref().expect("the first section is the first");
        let (Some(global), Some(blocks)) = (&first.blocks, &mut self.blocks) else {
            return Ok(());
        };
        if self.frame.has_low {
            let low = before.low[self.frame.low as usize].as_ref();
            let low = low.ok_or(Broken("lowest frequencies that are not there"))?;
            let [width, height] = self.frame.blocks();
            if low[0].width < width || low[0].height < height {
                return Err(Broken("lowest frequencies of a smaller frame"));
            }
            blocks.lowest = low.clone();
        } else if self.frame.smooths_low {
            blocks.smooth(global, self.frame.is_subsampled());
        }
        Ok(())
    }

    /// "HfGlobal".
    fn read_coefficients(&mut self, bits: &mut Bits) -> Result<(), Fault> {
        let first = self.first.as_ref().expect("the first section is the first");
        if let Some(global) = &first.blocks {
            let stream = self.streams().tables();
            self.coefficients = Some(Coefficients::next(
                bits,
                &self.frame,
                global,
                first.tree.as_ref(),
                stream,
            )?);
        }
        Ok(())
    }

    /// "PassGroup", for each pass.
    fn read_group(&mut self, passes: &mut [Bits], group: usize) -> Result<(), Fault> {
        let streams = self.streams();
        let frame = self.frame.clone();
        let first = self.first.as_ref().expect("the first section is the first");
        if let (Some(blocks), []) = (&self.blocks, &*passes) {
            let image = &self.image;
            let larger = |of: &Plane| {
                of.larger(
                    BLOCK,
                    &image.kernels[2],
                    [of.width * BLOCK, of.height * BLOCK],
                )
            };
            let faint = self
                .faint
                .get_or_insert_with(|| blocks.lowest.each_ref().map(larger));
            let part = Part::of(group, 1 << frame.group, frame.padded());
            for ((to, of), [x, y]) in self.planes.iter_mut().zip(faint).zip(frame.shifts) {
                let columns = part.x >> x..(part.x + part.width) >> x;
                for row in part.y >> y..(part.y + part.height) >> y {
                    to.row_mut(row)[columns.clone()].copy_from_slice(&of.row(row)[columns.clone()]);
                }
            }
        } else if let (Some(global), Some(of), Some(blocks)) =
            (&first.blocks, &self.coefficients, &self.blocks)
        {
            let mut own = Group::new(&frame, group);
            for (pass, bits) in passes.iter_mut().enumerate() {
                own.read(bits, &frame, (global, of), blocks, (group, pass))?;
            }
            let to = (&mut self.scratch, &mut self.planes);
            own.samples(
                &frame,
                (global, of),
                &self.image.opsin.steps,
                blocks,
                group,
                to,
            )?;
        }
        for (pass, bits) in passes.iter_mut().enumerate() {
            self.read_part(
                bits,
                streams.group(pass, group),
                1 << frame.group,
                group,
                frame.shifts_of(pass),
            )?;
        }
        Ok(())
    }

    /// What all sections make: the frame's channels in the image's colours and size, where it is shown.
    fn finish(&mut self, before: &mut Before) -> Result<Option<Vec<Plane>>, Fault> {
        let (frame, image) = (self.frame.clone(), self.image.clone());
        let first = self.first.take().expect("the first section is the first");
        let mut channels = std::mem::take(&mut self.channels).into_iter();
        let mut colors = std::mem::take(&mut self.planes);
        if frame.is_modular {
            let count = channels.len() - image.extra.len();
            let colored: Vec<Channel> = channels.by_ref().take(count).collect();
            colors = colored_planes(colored, &image, first.lowest);
        }
        let size = frame.samples();
        for (plane, [x, y]) in colors.iter_mut().zip(frame.shifts) {
            plane.crop([size[0].div_ceil(1 << x), size[1].div_ceil(1 << y)]);
            if x > 0 {
                *plane = plane.wider(size[0]);
            }
            if y > 0 {
                *plane = plane.higher(size[1]);
            }
        }
        if let Some(by) = frame.filter.blur {
            colors = [0, 1, 2].map(|c| colors[c].blurred(by[c]));
        }
        if frame.filter.rounds > 0 {
            let filter = &frame.filter;
            let strength = match (&self.blocks, &first.blocks) {
                (Some(blocks), Some(global)) if self.coefficients.is_some() => {
                    blocks.strength(global, filter)
                }
                // Of what is cut before it says how strong.
                (Some(_), _) => Strength::All(super::blocks::SMOOTHEST / 2.0),
                _ => Strength::All(super::blocks::SMOOTHEST / filter.modular),
            };
            let rounds = [
                (3, Round::First, filter.first),
                (1, Round::Second, 1.0),
                (2, Round::Third, filter.last),
            ];
            for (_, round, by) in rounds
                .into_iter()
                .filter(|(least, ..)| filter.rounds >= *least)
            {
                colors = smoothed(
                    &colors,
                    round,
                    [by, filter.at_edges],
                    filter.scales,
                    &strength,
                );
            }
        }
        self.blocks = None;
        let mut planes: Vec<Plane> = colors.into();
        planes.extend(
            channels
                .zip(&image.extra)
                .map(|(of, extra)| plane(of, extra.depth)),
        );
        let larger = |plane: &Plane, times: u32| {
            plane.larger(
                times as usize,
                &image.kernels[times.ilog2() as usize - 1],
                frame.full(),
            )
        };
        // Patches lie in all channels, so they are made larger together where they can be.
        let is_late =
            frame.times > 1 && frame.extra_times.iter().all(|times| *times == frame.times);
        if !is_late {
            for (plane, times) in planes[3..]
                .iter_mut()
                .zip(&frame.extra_times)
                .filter(|(_, times)| **times > 1)
            {
                *plane = larger(plane, *times);
            }
        }
        let correlation = first
            .blocks
            .as_ref()
            .map_or(Correlation::default(), |of| of.correlation);
        if let Some(patches) = &first.patches {
            patches.draw(&mut planes, &before.kept, &image.extra);
        }
        if let Some(splines) = &first.splines {
            splines.draw(&mut planes, correlation.usual())?;
        }
        if frame.times > 1 {
            let count = if is_late { planes.len() } else { 3 };
            for plane in &mut planes[..count] {
                *plane = larger(plane, frame.times);
            }
        }
        before.place = frame.place;
        before.counts = match frame.is_shown() {
            true => [before.counts[0] + 1, 0],
            false => [before.counts[0], before.counts[1] + 1],
        };
        if let Some(noise) = &first.noise {
            noise.draw(
                &mut planes,
                before.counts,
                1 << frame.group,
                correlation.lowest(),
            );
        }
        if frame.kind == FrameKind::Low {
            planes.truncate(3);
            let low = planes
                .try_into()
                .map_err(|_| Broken("a frame without colours"))?;
            before.low[frame.low as usize - 1] = Some(low);
            let is_cut = self.sections.iter().any(|of| !of.is_whole);
            before.is_faint = frame.low == 1 && (frame.has_low || is_cut);
            return Ok(None);
        }
        let keeps = |planes: Vec<Plane>, before: &mut Before| {
            let is_early = frame.is_kept_early;
            before.kept[frame.kept_as] = Some(Kept { planes, is_early });
        };
        if frame.is_kept() && frame.is_kept_early {
            if !frame.is_shown() {
                keeps(planes, before);
                return Ok(None);
            }
            keeps(planes.clone(), before);
        }
        if frame.is_ycbcr {
            light::from_luma(&mut planes);
        } else if image.is_xyb {
            Opsin::new(&image)?.convert(&mut planes);
        }
        let planes = placed(planes, &frame, &image, before)?;
        if frame.is_kept() && !frame.is_kept_early {
            if !frame.is_shown() {
                keeps(planes, before);
                return Ok(None);
            }
            keeps(planes.clone(), before);
        }
        Ok(frame.is_shown().then_some(planes))
    }
}

/// The colours of a frame of whole numbers. `steps`: what those of X, Y and B are of.
fn colored_planes(channels: Vec<Channel>, image: &Image, steps: [f32; 3]) -> [Plane; 3] {
    let all: Vec<Plane> = match image.is_xyb {
        true => {
            let made = |of: &Channel, make: &dyn Fn(usize) -> f32| {
                let mut plane = Plane::new(of.width, of.height);
                for (y, row) in plane.rows_mut().enumerate() {
                    row.iter_mut()
                        .enumerate()
                        .for_each(|(x, to)| *to = make(y * of.width + x));
                }
                plane
            };
            let [y, x, b] = &channels[..] else {
                unreachable!("colours of XYB are three")
            };
            vec![
                made(x, &|i| x.data[i] as f32 * steps[0]),
                made(y, &|i| y.data[i] as f32 * steps[1]),
                made(b, &|i| (b.data[i] as f32 + y.data[i] as f32) * steps[2]),
            ]
        }
        false => channels
            .into_iter()
            .map(|of| plane(of, image.depth))
            .collect(),
    };
    match <[Plane; 3]>::try_from(all) {
        Ok(all) => all,
        Err(all) => {
            let [grey] = &all[..] else {
                unreachable!("a grey picture has one channel")
            };
            [grey.clone(), grey.clone(), grey.clone()]
        }
    }
}

/// Whole numbers as what they stand for, from 0 to 1.
fn plane(of: Channel, depth: Depth) -> Plane {
    let mut plane = Plane::new(of.width, of.height);
    let scale = (1.0 / ((1u64 << depth.bits) - 1) as f64) as f32;
    for (y, to) in plane.rows_mut().enumerate() {
        for (to, of) in to.iter_mut().zip(of.row(y)) {
            *to = match depth.exponent {
                0 => *of as f32 * scale,
                _ => number(*of as u32, depth),
            };
        }
    }
    plane
}

/// Bits that are a number with a point of fewer than 32.
fn number(of: u32, depth: Depth) -> f32 {
    let parts = depth.bits - depth.exponent - 1;
    let sign = of >> (depth.bits - 1) & 1;
    let part = (of & ((1 << parts) - 1)) << (23 - parts);
    let most = (1 << depth.exponent) - 1;
    let exponent = of >> parts & most;
    let bias = 127 - (1 << (depth.exponent - 1)) + 1;
    let bits = match exponent {
        _ if exponent == most => 0xff << 23 | part,
        0 if part == 0 || depth.exponent == 8 => part,
        0 => {
            // It has no first bit of its own.
            let shift = part.leading_zeros() - 8;
            ((1 + bias - shift as i32) as u32) << 23 | (part << shift & 0x7f_ffff)
        }
        _ => ((exponent as i32 + bias) as u32) << 23 | part,
    };
    f32::from_bits(sign << 31 | bits)
}

/// "Frame blending": a frame at its place in the image, over what the frame that it names has there.
fn placed(
    planes: Vec<Plane>,
    frame: &Frame,
    image: &Image,
    before: &Before,
) -> Result<Vec<Plane>, Fault> {
    let of = |blend: &Blend| Way {
        mode: match blend.mode {
            header::Mode::Replace => Mode::Keep,
            header::Mode::Add => Mode::Add,
            header::Mode::Multiply => Mode::Multiply,
            header::Mode::Blend => Mode::Under,
            header::Mode::AddByAlpha => Mode::AddByOther,
        },
        alpha: blend.alpha,
        clamps: blend.clamps,
    };
    let blends: Vec<&Blend> = [&frame.blend]
        .into_iter()
        .chain(&frame.extra_blend)
        .collect();
    let is_plain = blends.iter().all(|of| of.mode == header::Mode::Replace);
    let size = [image.width, image.height];
    let is_size = |of: &Plane| [of.width, of.height] == size;
    if is_plain && frame.place == [0; 2] && planes.iter().all(is_size) {
        return Ok(planes);
    }
    let source = |c: usize| {
        let blend = blends[c.saturating_sub(2)];
        match &before.kept[blend.source] {
            Some(kept) if kept.is_early => Err(Broken("a frame over one of other colours")),
            kept => Ok(kept.as_ref().map(|kept| &kept.planes[c])),
        }
    };
    let mut under: Vec<Plane> = Vec::new();
    for c in 0..planes.len() {
        under.push(
            source(c)?
                .cloned()
                .unwrap_or_else(|| Plane::new(size[0], size[1])),
        );
    }
    // What of the frame is in the image.
    let first = frame.place.map(|at| at.max(0));
    let own = [planes[0].width, planes[0].height];
    let last = [0, 1].map(|i| (frame.place[i] + own[i] as i64).min(size[i] as i64));
    if first[0] >= last[0] || first[1] >= last[1] {
        return Ok(under);
    }
    let ways: Vec<Way> = blends.into_iter().map(of).collect();
    let range = first[0] as usize..last[0] as usize;
    let skipped = (first[0] - frame.place[0]) as usize;
    let mut planes = planes;
    for y in first[1]..last[1] {
        let row = (y - frame.place[1]) as usize;
        let mut to: Vec<&mut [f32]> = planes
            .iter_mut()
            .map(|of| &mut of.row_mut(row)[skipped..][..range.len()])
            .collect();
        let there: Vec<&[f32]> = under
            .iter()
            .map(|of| &of.row(y as usize)[range.clone()])
            .collect();
        blend::row(&mut to, &there, &ways, &image.extra);
        for (under, of) in under.iter_mut().zip(&planes) {
            under.row_mut(y as usize)[range.clone()]
                .copy_from_slice(&of.row(row)[skipped..][..range.len()]);
        }
    }
    Ok(under)
}

/// The channels as the picture's bytes, turned as the image says, their colours multiplied by their alpha or not. `place`: that of the frame
/// they are of.
pub fn draw(
    planes: &mut [Plane],
    (image, place): (&Image, [i64; 2]),
    is_multiplied: bool,
    rgba: &mut [u8],
    stride: usize,
) {
    for (extra, i) in image.extra.iter().zip(3..) {
        if let Kind::Spot([red, green, blue, strength]) = extra.kind {
            let (colors, ink) = planes.split_at_mut(i);
            for (plane, color) in colors.iter_mut().zip([red, green, blue]) {
                for y in 0..plane.height {
                    for (to, ink) in plane.row_mut(y).iter_mut().zip(ink[0].row(y)) {
                        let mix = strength * ink;
                        *to = mix * color + (1.0 - mix) * *to;
                    }
                }
            }
        }
    }
    // The fourth channel is the alpha, or the black ink, which makes a picture opaque.
    let black = image.extra.iter().position(|of| of.kind == Kind::Black);
    let alpha = image
        .extra
        .iter()
        .position(|of| matches!(of.kind, Kind::Alpha { .. }));
    let alpha = black.or(alpha);
    let was = alpha.is_none_or(|i| {
        image.extra[i].kind
            == Kind::Alpha {
                is_multiplied: true,
            }
    });
    let own = alpha.map_or(3, |i| 3 + i);
    if is_multiplied && !was {
        let (colors, alpha) = planes.split_at_mut(own);
        for plane in &mut colors[..3] {
            for y in 0..plane.height {
                let row = plane.row_mut(y).iter_mut().zip(alpha[0].row(y));
                row.for_each(|(of, alpha)| *of *= alpha);
            }
        }
    }
    let turned = Turned::new(image);
    let [left, above] = place.map(|at| (-at).rem_euclid(32) as usize);
    let mut bytes: Vec<[u8; 4]> = Vec::new();
    for y in 0..image.height {
        bytes.clear();
        bytes.resize(image.width, [255; 4]);
        let count = if alpha.is_some() { 4 } else { 3 };
        for i in 0..count {
            let c = if i < 3 { i } else { own };
            let grain = &GRAIN[(above + y + c * 13) % 32 * 32..][..32];
            for (x, (to, of)) in bytes.iter_mut().zip(planes[c].row(y)).enumerate() {
                // What is lost of a sample is spread over those around it.
                let more = (2.0 * f32::from(grain[(left + x + c * 23) % 32]) - 255.0) / 512.0;
                to[i] = (of * 255.0 + more).clamp(0.0, 255.0).round_ties_even() as u8;
            }
        }
        for (x, of) in bytes.iter_mut().enumerate() {
            if is_multiplied {
                // What was spread brings a colour one over its alpha, which none is that is multiplied by it.
                within(of);
            }
            let (x, y) = turned.of(x, y);
            rgba[y * stride + x * 4..][..4].copy_from_slice(of);
        }
    }
}

/// "Perfect best blue noise", 32 by 32, by DZgas.
const GRAIN: &[u8; 1024] = include_bytes!("grain.bin");

/// Where a sample is once the picture is turned as the image says.
struct Turned {
    by: u32,
    last: [usize; 2],
}

impl Turned {
    fn new(image: &Image) -> Turned {
        Turned {
            by: image.turned,
            last: [image.width - 1, image.height - 1],
        }
    }

    fn of(&self, x: usize, y: usize) -> (usize, usize) {
        let [right, bottom] = self.last;
        match self.by {
            1 => (x, y),
            2 => (right - x, y),
            3 => (right - x, bottom - y),
            4 => (x, bottom - y),
            5 => (y, x),
            6 => (bottom - y, x),
            7 => (bottom - y, right - x),
            _ => (y, right - x),
        }
    }
}

impl Before {
    /// There is a frame behind the lowest frequencies, of which nothing is shown.
    pub fn forget_low(&mut self) {
        self.is_faint = false;
    }

    /// The lowest frequencies of an image as its picture, where they are all that there is of it.
    pub fn faint(&self, image: &Image) -> Result<Option<Vec<Plane>>, Fault> {
        let Some(low) = self.low[0]
            .as_ref()
            .filter(|_| self.is_faint && image.is_xyb && image.extra.is_empty())
        else {
            return Ok(None);
        };
        let larger = |of: &Plane| of.larger(BLOCK, &image.kernels[2], [image.width, image.height]);
        let mut planes: Vec<Plane> = low.iter().map(larger).collect();
        Opsin::new(image)?.convert(&mut planes);
        Ok(Some(planes))
    }
}

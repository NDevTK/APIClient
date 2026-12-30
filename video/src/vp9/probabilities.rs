//! §6.3 the compressed header, which says how likely the values of the syntax elements are, and §8.4 how that follows from the values that there were.

use super::bits::Reader;
use super::header::{Header, SWITCHABLE};
use super::tables::{DEFAULTS, INVERSE_MAP};
use crate::Wrong;

/// §9.3.1 the trees: at each node where its two branches go on, or less than 1 for the value there.
pub const PARTITION: [i8; 6] = [0, 2, -1, 4, -2, -3];
pub const INTRA_MODE: [i8; 18] = [
    0, 2, -9, 4, -1, 6, 8, 12, -2, 10, -4, -5, -3, 14, -8, 16, -6, -7,
];
pub const SEGMENT: [i8; 14] = [2, 4, 6, 8, 10, 12, 0, -1, -2, -3, -4, -5, -6, -7];
pub const TX_SIZE: [&[i8]; 4] = [&[], &[0, -1], &[0, 2, -1, -2], &[0, 2, -1, 4, -2, -3]];
pub const INTER_MODE: [i8; 6] = [-2, 2, 0, 4, -1, -3];
pub const INTERP_FILTER: [i8; 4] = [0, 2, -1, -2];
pub const MV_JOINT: [i8; 6] = [0, 2, -1, 4, -2, -3];
pub const MV_CLASS: [i8; 20] = [
    0, 2, -1, 4, 6, 8, -2, -3, 10, 12, -4, -5, -6, 14, 16, 18, -7, -8, -9, -10,
];
pub const MV_FR: [i8; 6] = [0, 2, -1, 4, -2, -3];

/// By the size of the transform, whether the plane is one of chroma and the block inter predicted, the band and the context.
type PerCoefficient<T> = [[[[[T; 6]; 6]; 2]; 2]; 4];

/// Of a component of a vector: `mv_sign_prob` and those behind it.
#[derive(Clone, Debug)]
pub struct MvProbabilities {
    pub sign: u8,
    pub class: [u8; 10],
    pub class0_bit: u8,
    pub bits: [u8; 10],
    pub class0_fr: [[u8; 3]; 2],
    pub fr: [u8; 3],
    pub class0_hp: u8,
    pub hp: u8,
}

/// Of each node of a tree that its first branch is taken, in 256ths, by the names of §10.5.
#[derive(Clone, Debug)]
pub struct Probabilities {
    pub partition: [[u8; 3]; 16],
    pub y_mode: [[u8; 9]; 4],
    pub uv_mode: [[u8; 9]; 10],
    pub skip: [u8; 3],
    pub is_inter: [u8; 4],
    pub comp_mode: [u8; 5],
    pub comp_ref: [u8; 5],
    pub single_ref: [[u8; 2]; 5],
    pub tx: [[[u8; 3]; 2]; 4],
    pub inter_mode: [[u8; 3]; 7],
    pub interp_filter: [[u8; 2]; 4],
    pub mv_joint: [u8; 3],
    pub coef: PerCoefficient<[u8; 3]>,
    pub mv: [MvProbabilities; 2],
}

#[derive(Clone, Default)]
pub struct MvCounts {
    pub sign: [u32; 2],
    pub class: [u32; 11],
    pub class0_bit: [u32; 2],
    pub bits: [[u32; 2]; 10],
    pub class0_fr: [[u32; 4]; 2],
    pub fr: [u32; 4],
    pub class0_hp: [u32; 2],
    pub hp: [u32; 2],
}

/// §8.3 how often each value was read.
#[derive(Clone, Default)]
pub struct Counts {
    pub partition: [[u32; 4]; 16],
    pub y_mode: [[u32; 10]; 4],
    pub uv_mode: [[u32; 10]; 10],
    pub skip: [[u32; 2]; 3],
    pub is_inter: [[u32; 2]; 4],
    pub comp_mode: [[u32; 2]; 5],
    pub comp_ref: [[u32; 2]; 5],
    pub single_ref: [[[u32; 2]; 2]; 5],
    pub tx: [[[u32; 4]; 2]; 4],
    pub inter_mode: [[u32; 4]; 7],
    pub interp_filter: [[u32; 3]; 4],
    pub mv_joint: [u32; 4],
    /// `counts_token`, and behind it `counts_more_coefs`.
    pub coef: PerCoefficient<[u32; 5]>,
    pub mv: [MvCounts; 2],
}

/// `reference_mode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum References {
    Single,
    Compound,
    Select,
}

/// What the compressed header says beside the probabilities.
pub struct Modes {
    /// The largest transform, and whether each block says its own.
    pub transform: usize,
    pub is_selected: bool,
    pub references: References,
}

/// §6.3.3 Diff update prob syntax.
fn updates(reader: &mut Reader<'_>, of: &mut u8) -> Result<(), Wrong> {
    if !reader.is(252) {
        return Ok(());
    }
    // §6.3.4 Decode term subexp syntax.
    let delta = if !reader.is(128) {
        reader.literal(4)
    } else if !reader.is(128) {
        reader.literal(4) + 16
    } else if !reader.is(128) {
        reader.literal(5) + 32
    } else {
        match reader.literal(7) {
            short @ ..65 => short + 64,
            long => (long << 1) - 1 + reader.literal(1),
        }
    };
    // §6.3.5 Inv remap prob syntax, and §6.3.6.
    let v = i32::from(*INVERSE_MAP.get(delta).ok_or(Wrong::Broken)?);
    let recenter = |m: i32| match v {
        _ if v > 2 * m => v,
        _ if v & 1 != 0 => m - ((v + 1) >> 1),
        _ => m + (v >> 1),
    };
    let m = i32::from(*of) - 1;
    let new = match m << 1 <= 255 {
        true => 1 + recenter(m),
        false => 255 - recenter(254 - m),
    };
    *of = u8::try_from(new.max(1)).map_err(|_| Wrong::Broken)?;
    Ok(())
}

/// §6.3.17 Update mv prob syntax.
fn updates_mv(reader: &mut Reader<'_>, of: &mut u8) {
    if reader.is(252) {
        *of = (reader.literal(7) << 1 | 1) as u8;
    }
}

impl Probabilities {
    /// §6.3 Compressed header syntax.
    pub fn reads(&mut self, reader: &mut Reader<'_>, header: &Header) -> Result<Modes, Wrong> {
        let mut modes = Modes {
            transform: 0,
            is_selected: false,
            references: References::Single,
        };
        // §6.3.1 Tx mode syntax.
        if !header.is_lossless {
            modes.transform = reader.literal(2);
            modes.is_selected = modes.transform == 3 && reader.is(128);
        }
        if modes.is_selected {
            for (size, all) in self.tx.iter_mut().enumerate() {
                for of in all.iter_mut().flat_map(|of| &mut of[..size]) {
                    updates(reader, of)?;
                }
            }
        }
        // §6.3.7 Coef probs syntax.
        for all in &mut self.coef[..=modes.transform] {
            if !reader.is(128) {
                continue;
            }
            for bands in all.as_flattened_mut() {
                for (band, contexts) in bands.iter_mut().enumerate() {
                    let count = if band == 0 { 3 } else { 6 };
                    for of in contexts[..count].as_flattened_mut() {
                        updates(reader, of)?;
                    }
                }
            }
        }
        self.skip
            .iter_mut()
            .try_for_each(|of| updates(reader, of))?;
        if header.is_intra {
            return Ok(modes);
        }
        let mut all = |of: &mut [u8]| of.iter_mut().try_for_each(|of| updates(reader, of));
        all(self.inter_mode.as_flattened_mut())?;
        if header.filter == SWITCHABLE {
            all(self.interp_filter.as_flattened_mut())?;
        }
        all(&mut self.is_inter)?;
        // §6.3.12 Frame reference mode syntax, and §6.3.13.
        if header.compound().is_some() && reader.is(128) {
            modes.references = match reader.is(128) {
                true => References::Select,
                false => References::Compound,
            };
        }
        let mut all = |of: &mut [u8]| of.iter_mut().try_for_each(|of| updates(reader, of));
        if modes.references == References::Select {
            all(&mut self.comp_mode)?;
        }
        if modes.references != References::Compound {
            all(self.single_ref.as_flattened_mut())?;
        }
        if modes.references != References::Single {
            all(&mut self.comp_ref)?;
        }
        all(self.y_mode.as_flattened_mut())?;
        all(self.partition.as_flattened_mut())?;
        // §6.3.16 MV probs syntax.
        let mut all = |of: &mut [u8]| of.iter_mut().for_each(|of| updates_mv(reader, of));
        all(&mut self.mv_joint);
        for of in &mut self.mv {
            all(std::slice::from_mut(&mut of.sign));
            all(&mut of.class);
            all(std::slice::from_mut(&mut of.class0_bit));
            all(&mut of.bits);
        }
        for of in &mut self.mv {
            all(of.class0_fr.as_flattened_mut());
            all(&mut of.fr);
        }
        if header.is_precise {
            for of in &mut self.mv {
                all(std::slice::from_mut(&mut of.class0_hp));
                all(std::slice::from_mut(&mut of.hp));
            }
        }
        Ok(modes)
    }
}

/// How much the values of one frame change the probabilities: the count from which it is most, and that.
#[derive(Clone, Copy)]
struct Rate(u32, u32);

/// COUNT_SAT and MAX_UPDATE_FACTOR.
const RATE: Rate = Rate(20, 128);

impl Rate {
    /// §8.4.1 Merge prob process.
    fn merges(self, of: &mut u8, counts: [u32; 2]) {
        let Rate(most, largest) = self;
        let all = counts[0] + counts[1];
        if all == 0 {
            return;
        }
        let new = (u64::from(counts[0]) * 256 + u64::from(all >> 1)) / u64::from(all);
        let new = new.clamp(1, 255) as u32;
        let factor = largest * all.min(most) / most;
        *of = ((u32::from(*of) * (256 - factor) + new * factor + 128) >> 8) as u8;
    }

    /// §8.4.2 Merge probs process, from this node of the tree on. How many values there were.
    fn tree(self, tree: &[i8], at: usize, of: &mut [u8], counts: &[u32]) -> u32 {
        let both = [0, 1].map(|i| match tree[at + i] {
            next @ 1.. => self.tree(tree, next as usize, of, counts),
            leaf => counts[usize::from(leaf.unsigned_abs())],
        });
        self.merges(&mut of[at / 2], both);
        both[0] + both[1]
    }
}

/// The first of what a frame began with is what it leaves behind, after `counts` of its values.
pub struct Adapts<'a> {
    pub counts: &'a Counts,
    pub header: &'a Header,
    /// The frame before was a key frame.
    pub is_behind_key: bool,
    /// Each block said its transform.
    pub is_selected: bool,
}

impl Adapts<'_> {
    /// §6.1.2 Refresh probs syntax: `before` is what the frame began with, `now` what its header made of that.
    pub fn from(&self, before: &Probabilities, now: Probabilities) -> Probabilities {
        let mut new = before.clone();
        self.coefficients(&mut new);
        if self.header.is_intra {
            (new.tx, new.skip) = (now.tx, now.skip);
        } else {
            self.others(&mut new);
        }
        new
    }

    /// §8.4.3 Coefficient probability adaption process.
    fn coefficients(&self, new: &mut Probabilities) {
        let is_fast = !self.header.is_intra && self.is_behind_key;
        let rate = Rate(24, if is_fast { 128 } else { 112 });
        let all = (new.coef.as_flattened_mut().as_flattened_mut()).as_flattened_mut();
        let counts = self.counts.coef.as_flattened().as_flattened();
        let all = all.as_flattened_mut().iter_mut();
        for (of, counts) in all.zip(counts.as_flattened().as_flattened()) {
            let [zero, one, more, none, some] = *counts;
            rate.merges(&mut of[0], [none, some]);
            rate.merges(&mut of[1], [zero, one + more]);
            rate.merges(&mut of[2], [one, more]);
        }
    }

    /// §8.4.4 Non coefficient probability adaption process.
    fn others(&self, new: &mut Probabilities) {
        fn trees<const N: usize, const M: usize>(
            tree: &[i8],
            all: &mut [[u8; N]],
            counts: &[[u32; M]],
        ) {
            for (of, counts) in all.iter_mut().zip(counts) {
                RATE.tree(tree, 0, of, counts);
            }
        }
        let bits = |all: &mut [u8], counts: &[[u32; 2]]| {
            for (of, counts) in all.iter_mut().zip(counts) {
                RATE.merges(of, *counts);
            }
        };
        let counts = self.counts;
        bits(&mut new.is_inter, &counts.is_inter);
        bits(&mut new.comp_mode, &counts.comp_mode);
        bits(&mut new.comp_ref, &counts.comp_ref);
        let single = counts.single_ref.as_flattened();
        bits(new.single_ref.as_flattened_mut(), single);
        trees(&INTER_MODE, &mut new.inter_mode, &counts.inter_mode);
        trees(&INTRA_MODE, &mut new.y_mode, &counts.y_mode);
        trees(&INTRA_MODE, &mut new.uv_mode, &counts.uv_mode);
        trees(&PARTITION, &mut new.partition, &counts.partition);
        bits(&mut new.skip, &counts.skip);
        if self.header.filter == SWITCHABLE {
            let (all, counts) = (&mut new.interp_filter, &counts.interp_filter);
            trees(&INTERP_FILTER, all, counts);
        }
        if self.is_selected {
            for size in 1..4 {
                trees(TX_SIZE[size], &mut new.tx[size], &counts.tx[size]);
            }
        }
        RATE.tree(&MV_JOINT, 0, &mut new.mv_joint, &counts.mv_joint);
        for (new, counts) in new.mv.iter_mut().zip(&counts.mv) {
            RATE.merges(&mut new.sign, counts.sign);
            RATE.tree(&MV_CLASS, 0, &mut new.class, &counts.class);
            RATE.merges(&mut new.class0_bit, counts.class0_bit);
            bits(&mut new.bits, &counts.bits);
            trees(&MV_FR, &mut new.class0_fr, &counts.class0_fr);
            RATE.tree(&MV_FR, 0, &mut new.fr, &counts.fr);
            if self.header.is_precise {
                RATE.merges(&mut new.class0_hp, counts.class0_hp);
                RATE.merges(&mut new.hp, counts.hp);
            }
        }
    }
}

impl Default for Probabilities {
    fn default() -> Probabilities {
        DEFAULTS.clone()
    }
}

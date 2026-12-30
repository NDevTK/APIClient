//! §7.3.3 Slice header syntax.

use super::bits::Bits;
use super::inter::Weight;
use super::sets::{Order, Sequence, Set};
use crate::Wrong;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    P,
    B,
    I,
}

/// §7.4.3.1 What `modification_of_pic_nums_idc` has moved in a list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moves {
    Less(u32),
    More(u32),
    Long(u32),
}

/// §7.4.3.3 "memory_management_control_operation", from 1 on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Marks {
    DropsShort(u32),
    DropsLong(u32),
    Keeps(u32, u32),
    Holds(u32),
    DropsAll,
    KeepsThis(u32),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Marking {
    /// §8.2.5.3 "Sliding window decoded reference picture marking process".
    Window,
    Said(Vec<Marks>),
}

/// §7.4.3.2: the shifts for luma and chroma, and for each reference of each list the weights of the three planes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Weights {
    pub shift: [u32; 2],
    pub of: [Vec<[Weight; 3]>; 2],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Header {
    pub first: u32,
    pub kind: Kind,
    pub set: u32,
    pub is_reference: bool,
    pub is_refresh: bool,
    pub number: u32,
    /// `idr_pic_id`.
    pub refresh: u32,
    /// `pic_order_cnt_lsb` and `delta_pic_order_cnt_bottom`, or `delta_pic_order_cnt`.
    pub order: [i32; 2],
    pub is_direct_spatial: bool,
    pub active: [u32; 2],
    pub moves: [Vec<Moves>; 2],
    pub weights: Option<Weights>,
    pub is_long: bool,
    pub marking: Marking,
    /// `cabac_init_idc` and one more, or 0 for a slice of I.
    pub contexts: usize,
    pub quantizer: i32,
    /// `disable_deblocking_filter_idc`, and what is added to the quantizer for alpha and beta.
    pub deblocking: u32,
    pub offsets: [i32; 2],
}

impl Header {
    /// Reads it, and the bits are those of the slice data then. `unit`: `nal_ref_idc` and `nal_unit_type`.
    pub fn read(
        bits: &mut Bits<'_>,
        (reference, unit): (u8, u8),
        sequence: &Sequence,
        set: &Set,
        [first, kind, number_of_set]: [u32; 3],
    ) -> Result<Header, Wrong> {
        let kind = match kind % 5 {
            0 => Kind::P,
            1 => Kind::B,
            2 => Kind::I,
            _ => return Err(Wrong::Unknown("slices that switch between streams")),
        };
        let is_refresh = unit == 5;
        let number = bits.read(sequence.frame_bits);
        let refresh = if is_refresh { bits.unsigned() } else { 0 };
        let mut order = [0; 2];
        match &sequence.order {
            Order::Said { bits: count } => {
                order[0] = bits.read(*count) as i32;
                if set.has_order {
                    order[1] = bits.signed();
                }
            }
            Order::Counted { is_same: false, .. } => {
                order[0] = bits.signed();
                if set.has_order {
                    order[1] = bits.signed();
                }
            }
            _ => {}
        }
        if set.has_redundant && bits.unsigned() > 0 {
            return Err(Wrong::Unknown("redundant pictures"));
        }
        let is_direct_spatial = kind == Kind::B && bits.flag();
        let mut active = set.active;
        if kind != Kind::I && bits.flag() {
            active[0] = bits.unsigned().saturating_add(1);
            if kind == Kind::B {
                active[1] = bits.unsigned().saturating_add(1);
            }
        }
        match kind {
            Kind::I => active = [0; 2],
            Kind::P => active[1] = 0,
            Kind::B => {}
        }
        if active.iter().any(|of| *of > 16) {
            return Err(Wrong::Broken);
        }
        let mut moves = [Vec::new(), Vec::new()];
        let lists = active.iter().filter(|of| **of > 0).count();
        for moves in moves.iter_mut().take(lists) {
            if !bits.flag() {
                continue;
            }
            loop {
                let next = match bits.unsigned() {
                    0 => Moves::Less(bits.unsigned().saturating_add(1)),
                    1 => Moves::More(bits.unsigned().saturating_add(1)),
                    2 => Moves::Long(bits.unsigned()),
                    3 => break,
                    _ => return Err(Wrong::Broken),
                };
                if moves.len() > 32 {
                    return Err(Wrong::Broken);
                }
                moves.push(next);
            }
        }
        let is_weighted = match kind {
            Kind::P => set.is_weighted,
            Kind::B => set.weighs_two == 1,
            Kind::I => false,
        };
        let weights = match is_weighted {
            true => Some(weights(bits, active, sequence.has_color)?),
            false => None,
        };
        let (mut is_long, mut marking) = (false, Marking::Window);
        if reference != 0 && is_refresh {
            bits.flag();
            is_long = bits.flag();
        } else if reference != 0 && bits.flag() {
            marking = Marking::Said(marks(bits)?);
        }
        let mut contexts = 0;
        if set.is_arithmetic && kind != Kind::I {
            contexts = bits.unsigned().saturating_add(1) as usize;
        }
        let quantizer = set.quantizer.saturating_add(bits.signed());
        let (mut deblocking, mut offsets) = (0, [0; 2]);
        if set.has_deblocking {
            deblocking = bits.unsigned();
            if deblocking != 1 {
                offsets = [bits.signed(), bits.signed()].map(|of| of.saturating_mul(2));
            }
        }
        let is_sound = contexts <= 3
            && (0..=51).contains(&quantizer)
            && deblocking <= 2
            && offsets.iter().all(|of| (-12..=12).contains(of));
        if !is_sound || bits.is_over() {
            return Err(Wrong::Broken);
        }
        Ok(Header {
            first,
            kind,
            set: number_of_set,
            is_reference: reference != 0,
            is_refresh,
            number,
            refresh,
            order,
            is_direct_spatial,
            active,
            moves,
            weights,
            is_long,
            marking,
            contexts,
            quantizer,
            deblocking,
            offsets,
        })
    }
}

/// §7.3.3.2 Prediction weight table syntax.
fn weights(bits: &mut Bits<'_>, active: [u32; 2], has_color: bool) -> Result<Weights, Wrong> {
    let luma = bits.unsigned();
    let chroma = if has_color { bits.unsigned() } else { 0 };
    if luma > 7 || chroma > 7 {
        return Err(Wrong::Broken);
    }
    let usual = |shift: u32| Weight {
        by: 1 << shift,
        more: 0,
    };
    let read = |bits: &mut Bits<'_>| Weight {
        by: bits.signed(),
        more: bits.signed(),
    };
    let mut all = [Vec::new(), Vec::new()];
    for (all, count) in all.iter_mut().zip(active) {
        for _ in 0..count {
            let mut of = [usual(luma), usual(chroma), usual(chroma)];
            if bits.flag() {
                of[0] = read(bits);
            }
            if has_color && bits.flag() {
                of[1] = read(bits);
                of[2] = read(bits);
            }
            let is_byte = |of: i32| (-128..=128).contains(&of);
            if !of.iter().all(|of| is_byte(of.by) && is_byte(of.more)) {
                return Err(Wrong::Broken);
            }
            all.push(of);
        }
    }
    Ok(Weights {
        shift: [luma, chroma],
        of: all,
    })
}

/// §7.3.3.3 Decoded reference picture marking syntax, of a picture that is no refresh.
fn marks(bits: &mut Bits<'_>) -> Result<Vec<Marks>, Wrong> {
    let mut all = Vec::new();
    loop {
        let next = match bits.unsigned() {
            0 => return Ok(all),
            1 => Marks::DropsShort(bits.unsigned().saturating_add(1)),
            2 => Marks::DropsLong(bits.unsigned()),
            3 => Marks::Keeps(bits.unsigned().saturating_add(1), bits.unsigned()),
            4 => Marks::Holds(bits.unsigned()),
            5 => Marks::DropsAll,
            6 => Marks::KeepsThis(bits.unsigned()),
            _ => return Err(Wrong::Broken),
        };
        if all.len() > 64 || bits.is_over() {
            return Err(Wrong::Broken);
        }
        all.push(next);
    }
}

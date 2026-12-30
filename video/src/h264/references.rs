//! §8.2.1 the order of pictures, §8.2.4 the lists of those that a slice takes samples from, and §8.2.5 which are kept for that.

use super::macroblock::Reference;
use super::picture::Picture;
use super::sets::{Order, Sequence};
use super::slice::{Header, Kind, Marking, Marks, Moves};
use crate::Wrong;
use std::cmp::Reverse;
use std::sync::Arc;

/// How a picture is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kept {
    /// "Used for short-term reference", with its `frame_num`.
    Short(u32),
    /// "Used for long-term reference", with its LongTermFrameIdx.
    Long(u32),
}

pub struct Held {
    pub frame: Arc<Picture>,
    pub kept: Kept,
}

/// What the order of a picture goes by from those before it.
#[derive(Default)]
pub struct Orders {
    /// "prevPicOrderCntMsb" and "prevPicOrderCntLsb".
    before: [i32; 2],
    /// "prevRefFrameNum", "prevFrameNum" and "prevFrameNumOffset".
    reference: u32,
    number: u32,
    offset: i32,
    /// "MaxLongTermFrameIdx" and one more.
    longest: u32,
    /// `memory_management_control_operation` 5 was in the last.
    is_reset: bool,
}

/// §8.2.4.1 FrameNumWrap: before the current one, as numbers begin again.
fn wrapped(number: u32, header: &Header, sequence: &Sequence) -> i32 {
    let most = 1 << sequence.frame_bits;
    let number = number as i32;
    if number > header.number as i32 {
        number - most
    } else {
        number
    }
}

impl Orders {
    /// §8.2.5.2 Decoding process for gaps in frame_num: frames that are not there have the place of theirs.
    pub fn fills(&mut self, held: &mut Vec<Held>, header: &Header, sequence: &Sequence) {
        if header.is_refresh {
            held.clear();
            self.reference = 0;
            return;
        }
        let most = 1u32 << sequence.frame_bits;
        if held.is_empty() || header.number == self.reference {
            return;
        }
        let next = (self.reference + 1) % most;
        let gap = header.number.wrapping_sub(next) % most;
        // What one of more than are held would push out is out already.
        let few = gap.min(sequence.references.max(1));
        for i in (1..=few).rev() {
            let number = header.number.wrapping_sub(i) % most;
            let last = held.iter().max_by_key(|of| match of.kept {
                Kept::Short(number) => wrapped(number, header, sequence),
                Kept::Long(_) => i32::MIN,
            });
            let Some(frame) = last.map(|of| of.frame.clone()) else {
                return;
            };
            slides(held, sequence.references);
            held.push(Held {
                frame,
                kept: Kept::Short(number),
            });
            self.reference = number;
        }
        // Of a type that counts by numbers, those that are left out count too.
        if gap > 0 {
            let before = header.number.wrapping_sub(1) % most;
            if before < self.number {
                self.offset += most as i32;
            }
            self.number = before;
        }
    }

    /// §8.2.1 Decoding process for picture order count, of the picture whose first slice this is.
    pub fn order(&mut self, header: &Header, sequence: &Sequence) -> i32 {
        let most = 1i32 << sequence.frame_bits;
        let is_reference = i32::from(header.is_reference);
        if let Order::Said { bits } = sequence.order {
            // §8.2.1.1.
            if header.is_refresh {
                self.before = [0; 2];
            }
            let most = 1i32 << bits;
            let [high, low] = self.before;
            let own = header.order[0];
            let high = if own < low && low - own >= most / 2 {
                high.wrapping_add(most)
            } else if own > low && own - low > most / 2 {
                high.wrapping_sub(most)
            } else {
                high
            };
            if header.is_reference {
                self.before = [high, own];
            }
            let top = high.wrapping_add(own);
            return top.min(top.wrapping_add(header.order[1]));
        }
        if header.is_refresh {
            self.offset = 0;
        } else {
            if self.is_reset {
                (self.offset, self.number) = (0, 0);
            }
            if self.number > header.number {
                self.offset = self.offset.wrapping_add(most);
            }
        }
        self.number = header.number;
        let whole = self.offset.wrapping_add(header.number as i32);
        match &sequence.order {
            // §8.2.1.2.
            Order::Counted {
                other,
                between,
                cycle,
                ..
            } => {
                let count = cycle.len() as i32;
                let mut whole = if count == 0 { 0 } else { whole };
                if is_reference == 0 && whole > 0 {
                    whole -= 1;
                }
                let mut order = 0i32;
                if whole > 0 {
                    let (turns, place) = ((whole - 1) / count, (whole - 1) % count);
                    let sum = |all: &[i32]| all.iter().fold(0i32, |a, b| a.wrapping_add(*b));
                    order = turns.wrapping_mul(sum(cycle));
                    order = order.wrapping_add(sum(&cycle[..=place as usize]));
                }
                if is_reference == 0 {
                    order = order.wrapping_add(*other);
                }
                let top = order.wrapping_add(header.order[0]);
                let bottom = top.wrapping_add(*between).wrapping_add(header.order[1]);
                top.min(bottom)
            }
            // §8.2.1.3.
            _ if header.is_refresh => 0,
            _ => whole.wrapping_mul(2) - 1 + is_reference,
        }
    }

    /// §8.2.5.1, behind a picture: what is kept no more, and its order where that is counted anew behind it.
    pub fn marks(
        &mut self,
        held: &mut Vec<Held>,
        header: &Header,
        sequence: &Sequence,
    ) -> Option<i32> {
        self.is_reset = false;
        if !header.is_reference || header.is_refresh {
            if header.is_refresh {
                held.clear();
                self.longest = u32::from(header.is_long);
            }
            return None;
        }
        let Marking::Said(all) = &header.marking else {
            slides(held, sequence.references);
            return None;
        };
        let mut is_reset = false;
        // §8.2.5.4.1, by "picNumX".
        let short = |held: &[Held], less: u32| {
            let wanted = i64::from(header.number) - i64::from(less);
            held.iter().position(|of| match of.kept {
                Kept::Short(number) => i64::from(wrapped(number, header, sequence)) == wanted,
                Kept::Long(_) => false,
            })
        };
        let long =
            |held: &[Held], index: u32| held.iter().position(|of| of.kept == Kept::Long(index));
        for of in all {
            match *of {
                Marks::DropsShort(less) => {
                    if let Some(place) = short(held, less) {
                        held.remove(place);
                    }
                }
                Marks::DropsLong(index) => {
                    if let Some(place) = long(held, index) {
                        held.remove(place);
                    }
                }
                Marks::Keeps(less, index) => {
                    let Some(place) = short(held, less) else {
                        continue;
                    };
                    let old = long(held, index);
                    held[place].kept = Kept::Long(index);
                    if let Some(old) = old {
                        held.remove(old);
                    }
                }
                Marks::Holds(count) => {
                    self.longest = count;
                    held.retain(|of| !matches!(of.kept, Kept::Long(index) if index >= count));
                }
                Marks::DropsAll => {
                    held.clear();
                    is_reset = true;
                }
                Marks::KeepsThis(index) => {
                    if let Some(old) = long(held, index) {
                        held.remove(old);
                    }
                }
            }
        }
        while held.len() >= sequence.references.max(1) as usize {
            // More than a stream may keep.
            held.remove(0);
        }
        self.is_reset = is_reset;
        // "tempPicOrderCnt" is taken from it, so that it is the first again.
        is_reset.then(|| {
            self.before = [0; 2];
            0
        })
    }

    /// The picture is one that others may take samples from.
    pub fn holds(&mut self, held: &mut Vec<Held>, header: &Header, frame: Arc<Picture>) {
        let own = match &header.marking {
            _ if header.is_refresh && header.is_long => Kept::Long(0),
            Marking::Said(all) => {
                let index = all.iter().rev().find_map(|of| match of {
                    Marks::KeepsThis(index) => Some(*index),
                    _ => None,
                });
                let number = if self.is_reset { 0 } else { header.number };
                index.map_or(Kept::Short(number), Kept::Long)
            }
            Marking::Window => Kept::Short(header.number),
        };
        self.reference = if self.is_reset { 0 } else { header.number };
        held.push(Held { frame, kept: own });
    }
}

/// §8.2.5.3 Sliding window decoded reference picture marking process: the first that came of the short ones goes.
fn slides(held: &mut Vec<Held>, references: u32) {
    while held.len() >= references.max(1) as usize {
        let short = held.iter().position(|of| matches!(of.kept, Kept::Short(_)));
        held.remove(short.unwrap_or(0));
    }
}

/// §8.2.4 Decoding process for reference picture lists construction, for a slice of a picture of this order.
pub fn lists(
    held: &[Held],
    header: &Header,
    order: i32,
    sequence: &Sequence,
) -> Result<[Vec<Reference>; 2], Wrong> {
    let mut all = [Vec::new(), Vec::new()];
    if header.kind == Kind::I {
        return Ok(all);
    }
    let number = |of: &Held| match of.kept {
        Kept::Short(number) => Some(wrapped(number, header, sequence)),
        Kept::Long(_) => None,
    };
    let index = |of: &Held| match of.kept {
        Kept::Short(_) => None,
        Kept::Long(index) => Some(index),
    };
    let mut short: Vec<&Held> = held.iter().filter(|of| number(of).is_some()).collect();
    let mut long: Vec<&Held> = held.iter().filter(|of| index(of).is_some()).collect();
    long.sort_by_key(|of| index(of));
    let mut begins: [Vec<&Held>; 2] = [Vec::new(), Vec::new()];
    match header.kind {
        // §8.2.4.2.1.
        Kind::P => {
            short.sort_by_key(|of| Reverse(number(of)));
            begins[0] = [short, long].concat();
        }
        // §8.2.4.2.3.
        _ => {
            let (mut before, mut behind): (Vec<_>, Vec<_>) =
                short.into_iter().partition(|of| of.frame.order < order);
            before.sort_by_key(|of| Reverse(of.frame.order));
            behind.sort_by_key(|of| of.frame.order);
            begins[0] = [&before[..], &behind, &long].concat();
            begins[1] = [&behind[..], &before, &long].concat();
            let is_same = |one: &[&Held], other: &[&Held]| {
                let mut pairs = one.iter().zip(other);
                pairs.all(|(a, b)| std::ptr::eq(*a, *b))
            };
            if begins[1].len() > 1 && is_same(&begins[0], &begins[1]) {
                begins[1].swap(0, 1);
            }
        }
    }
    let most = 1i32 << sequence.frame_bits;
    let counts = header.active.map(|of| of as usize);
    for ((all, mut list), (count, moves)) in all
        .iter_mut()
        .zip(begins)
        .zip(counts.into_iter().zip(&header.moves))
    {
        list.truncate(count);
        // §8.2.4.3 Modification process for reference picture lists.
        let mut last = header.number as i32;
        for (place, of) in moves.iter().enumerate().take(count) {
            let found = match *of {
                Moves::Less(less) | Moves::More(less) => {
                    let less = (less as i32).min(most);
                    last += if matches!(of, Moves::Less(_)) {
                        -less
                    } else {
                        less
                    };
                    last = last.rem_euclid(most);
                    let wanted = match last > header.number as i32 {
                        true => last - most,
                        false => last,
                    };
                    held.iter().find(|of| number(of) == Some(wanted))
                }
                Moves::Long(wanted) => held.iter().find(|of| index(of) == Some(wanted)),
            };
            let Some(found) = found else { continue };
            let place = place.min(list.len());
            list.insert(place, found);
            let mut at = 0;
            list.retain(|of| {
                at += 1;
                at <= place + 1 || !std::ptr::eq(*of, found)
            });
            list.truncate(count);
        }
        // A picture that is lost has the last one in its place.
        let last = list.last().copied().or(held.last());
        while list.len() < count {
            list.push(last.ok_or(Wrong::Broken)?);
        }
        all.extend(list.into_iter().map(|of| Reference {
            frame: of.frame.clone(),
            is_long: index(of).is_some(),
        }));
    }
    Ok(all)
}

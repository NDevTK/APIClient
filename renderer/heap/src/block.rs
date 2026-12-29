//! The words of a block: its records one behind the other, each with a head, and which of its places are in use.

use crate::arena::{Arena, CONTENT, RECORDS, WORDS};
use crate::record::Head;
use std::sync::atomic::Ordering::Relaxed;

/// The word at the place `offset` of the block `unit`.
#[inline]
pub fn word(arena: &Arena, unit: u32, offset: usize) -> u64 {
    arena.words(unit)[offset].load(Relaxed)
}

/// The words of the block `unit` as they are now.
pub fn copy(arena: &Arena, unit: u32) -> [u64; WORDS] {
    let words = arena.words(unit);
    std::array::from_fn(|i| words[i].load(Relaxed))
}

/// The whole block whose places in use are those of the map, each given by `next`, with dead heads between the records.
pub fn spread(map: u32, records: bool, mut next: impl FnMut() -> u64) -> [u64; WORDS] {
    let mut whole = [0; WORDS];
    let mut gap = 0;
    for offset in 0..WORDS {
        if map >> offset & 1 == 0 {
            gap += 1;
            continue;
        }
        if gap != 0 && records {
            whole[offset - gap] = Head::dead(gap).word();
        }
        gap = 0;
        whole[offset] = next();
    }
    whole
}

/// The places in use of a whole block.
pub fn map_of(whole: &[u64; WORDS], state: u32) -> u32 {
    if state & CONTENT == RECORDS {
        let live = heads(whole).filter(|head| head.1 != 0);
        live.fold(0, |map, (offset, _, places)| {
            map | (((1u64 << places) - 1) as u32) << offset
        })
    } else {
        (0..WORDS).fold(0, |map, i| map | u32::from(whole[i] != 0) << i)
    }
}

/// The heads in the words of a whole block of records: each record's first place, kind and size.
pub fn heads(whole: &[u64; WORDS]) -> impl Iterator<Item = (usize, u8, usize)> {
    std::iter::successors(head(whole, 0), |(at, _, places)| head(whole, at + places))
}

/// The one at a place where a record ends or the block begins, or none behind the last.
#[inline]
pub fn head(whole: &[u64; WORDS], at: usize) -> Option<(usize, u8, usize)> {
    let head = Head::of(*whole.get(at)?);
    let places = head.places as usize;
    assert!(
        at + places <= WORDS,
        "a record's size reaches past its block"
    );
    (places != 0).then_some((at, head.kind, places))
}

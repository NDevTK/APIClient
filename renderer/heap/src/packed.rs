//! A block with few places in use, stored as those places in a row behind a map of which they are. No handle comes back,
//! so blocks thin out as their records die, and a world's part of the stack is seldom a whole block. A packed block is
//! read where it is and written only once it is a whole one again.

use crate::arena::{Arena, CONTENT, GRAIN, RECORDS, Units, WHOLE, WORDS};
use crate::record::Head;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The words of `unit` from the place `offset` of its block on, which are at least a whole record if one begins there;
/// none if the place is not in use.
#[inline]
pub fn at(arena: &Arena, unit: u32, offset: usize) -> &[AtomicU64] {
    let words = arena.words(unit);
    if words.len() == WORDS {
        &words[offset..]
    } else {
        in_packed(words, offset)
    }
}

/// `at` in a packed block of these words: its map, then the places in use.
#[inline]
pub fn in_packed(words: &[AtomicU64], offset: usize) -> &[AtomicU64] {
    let map = words[0].load(Relaxed) as u32;
    if map >> offset & 1 == 0 {
        return &[];
    }
    let before = (map & ((1 << offset) - 1)).count_ones() as usize;
    &words[1 + before..]
}

/// The word at the place `offset` of `unit`'s block, zero if the place is not in use.
#[inline]
pub fn word(arena: &Arena, unit: u32, offset: usize) -> u64 {
    at(arena, unit, offset)
        .first()
        .map_or(0, |word| word.load(Relaxed))
}

/// The whole block that `unit` holds, with dead heads where records are gone.
pub fn unpack(arena: &Arena, unit: u32) -> [u64; WORDS] {
    let words = arena.words(unit);
    let mut whole = [0; WORDS];
    if words.len() == WORDS {
        for (into, word) in whole.iter_mut().zip(words) {
            *into = word.load(Relaxed);
        }
        return whole;
    }
    let map = words[0].load(Relaxed) as u32;
    let records = arena.state(unit) & CONTENT == RECORDS;
    let mut from = words[1..].iter();
    spread(map, records, || {
        let next = from.next();
        next.expect("as many places as the map has bits")
            .load(Relaxed)
    })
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

/// A new unit with the whole block `whole` in packed form, or none if it is no smaller.
pub fn pack(arena: &Arena, units: &mut Units, whole: &[u64; WORDS], state: u32) -> Option<u32> {
    let map = map_of(whole, state);
    let class = (8 + map.count_ones() as usize * 8).div_ceil(GRAIN);
    if class >= WHOLE {
        return None;
    }
    let unit = units.take(arena, class, state);
    let places = (0..WORDS)
        .filter(|offset| map >> offset & 1 != 0)
        .map(|offset| whole[offset]);
    let words = std::iter::once(u64::from(map))
        .chain(places)
        .chain(std::iter::repeat(0));
    for (into, word) in arena.words(unit).iter().zip(words) {
        into.store(word, Relaxed);
    }
    Some(unit)
}

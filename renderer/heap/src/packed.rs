//! A block with few places in use, stored as those places in a row behind a map of which they are. No handle comes back,
//! so blocks thin out as their records die, and a world's part of the stack is seldom a whole block. A packed block is
//! read where it is and written only once it is a whole one again.

use crate::arena::{Arena, BLOCK, CONTENT, GRAIN, RECORDS, Units, VALUES, WHOLE};
use crate::mem::{Heads, PLACES};
use crate::record::{Head, PLACE};
use std::ptr;

/// The classes a block is packed into: one that would need more stays whole.
const MOST: usize = WHOLE - 1;

/// The bytes at the place `offset` of a block, which are a whole record's if one begins there.
#[inline]
pub fn at(arena: &Arena, unit: u32, offset: usize) -> *const u8 {
    let class = arena.class(unit);
    let bytes = arena.unit(unit, class).cast_const();
    if class == WHOLE {
        // SAFETY: an offset is less than a block's places.
        return unsafe { bytes.add(offset * PLACE) };
    }
    in_packed(bytes, offset)
}

/// `at` in the packed block at `bytes`. A place not in use reads as the head of its map, which no record has.
#[inline]
pub fn in_packed(bytes: *const u8, offset: usize) -> *const u8 {
    // SAFETY: a packed block begins with its map, and has as many places behind it as the map has bits.
    unsafe {
        let map = *bytes.cast::<u32>();
        if map >> offset & 1 == 0 {
            return NOTHING.0.as_ptr().cast();
        }
        let before = (map & ((1 << offset) - 1)).count_ones() as usize;
        bytes.add(PLACE + before * PLACE)
    }
}

/// A place of zeros. What is read there is one place long: a record's head of kind 0, or a hole.
#[repr(align(8))]
struct Nothing([u64; 1]);
const NOTHING: &Nothing = &Nothing([0]);

/// Writes the whole block `unit` holds to `into`, with dead heads where records are gone.
pub fn unpack(arena: &Arena, unit: u32, into: *mut u8) {
    let class = arena.class(unit);
    let bytes = arena.unit(unit, class).cast_const();
    // SAFETY: `into` is a whole block the caller holds alone, and `unit` is a block somebody holds.
    unsafe {
        if class == WHOLE {
            return ptr::copy_nonoverlapping(bytes, into, BLOCK);
        }
        ptr::write_bytes(into, 0, BLOCK);
        let map = *bytes.cast::<u32>();
        let mut from = bytes.add(PLACE);
        let mut offset = 0;
        while offset < PLACES as u32 && map >> offset != 0 {
            let gap = (map >> offset).trailing_zeros();
            if gap != 0 && arena.state(unit) & CONTENT == RECORDS {
                *into.add(offset as usize * PLACE).cast::<Head>() = Head {
                    kind: 0,
                    places: gap as u8,
                };
            }
            offset += gap;
            let row = (!(map >> offset))
                .trailing_zeros()
                .min(PLACES as u32 - offset);
            ptr::copy_nonoverlapping(
                from,
                into.add(offset as usize * PLACE),
                row as usize * PLACE,
            );
            from = from.add(row as usize * PLACE);
            offset += row;
        }
    }
}

/// The places in use of a whole block at `bytes`.
fn map(bytes: *const u8, content: u32) -> u32 {
    if content == VALUES {
        // SAFETY: a block is 32 numbers.
        let cells = unsafe { &*bytes.cast::<[u64; PLACES as usize]>() };
        return cells
            .iter()
            .enumerate()
            .fold(0, |map, (i, cell)| map | u32::from(*cell != 0) << i);
    }
    // SAFETY: a whole block of records.
    let heads = unsafe { Heads::new(bytes) };
    heads
        .filter(|head| head.1 != 0)
        .fold(0, |map, (offset, _, places)| {
            map | (((1u64 << places) - 1) as u32) << offset
        })
}

/// A new unit with the block at `bytes` in packed form, or none if it is no smaller.
pub fn pack(arena: &Arena, units: &mut Units, bytes: *const u8, state: u32) -> Option<u32> {
    let content = state & CONTENT;
    if content != RECORDS && content != VALUES {
        return None;
    }
    let map = map(bytes, content);
    let class = (PLACE + map.count_ones() as usize * PLACE).div_ceil(GRAIN);
    if class > MOST {
        return None;
    }
    let unit = units.take(arena, class, state);
    // SAFETY: a new unit with room for the map and every place in use.
    unsafe {
        let into = arena.unit(unit, class);
        ptr::write_bytes(into, 0, class * GRAIN);
        *into.cast::<u32>() = map;
        let mut into = into.add(PLACE);
        for offset in (0..PLACES as usize).filter(|offset| map >> offset & 1 != 0) {
            ptr::copy_nonoverlapping(bytes.add(offset * PLACE), into, PLACE);
            into = into.add(PLACE);
        }
    }
    Some(unit)
}

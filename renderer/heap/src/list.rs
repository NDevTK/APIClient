//! A list of values that grows at its end: a field of the record that owns it. The values lie in a run of places, so a
//! value is found by its index alone, and worlds share and copy a list by block as they do records. A short list lies in a
//! `Row` among other records, laid out like a run. A full list moves to a run twice as long: what a path is charged for
//! that is its length, whoever shares the old run.

use crate::collect::Tracer;
use crate::mem::{Mem, PLACES, RUN_VALUES};
use crate::record::Field;
use crate::value::Value;

/// Room of the longest list that lies in a `Row`: the longer ones take whole blocks.
const ROW: u32 = 15;

crate::record! {
    /// The values of a short list.
    pub(crate) struct Row = 253 {
        gap: u16,
        more: u32,
        cells: [Value],
    }
}

/// The place of a run and how much of it is used. A copy of a list read out of its record is good until the list next
/// grows in the record.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct List {
    /// The place of value 0, or 0 while the list has no room.
    place: u64,
    len: u32,
    room: u32,
}

// SAFETY: three numbers without padding. A list used after its record grew it, or in another world, may name places that
// are no list's: any bytes read there are a value, and values written there are read back by checks that trust no byte.
unsafe impl Field for List {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        if self.place != 0 {
            tracer.reach(self.place - 1);
        }
    }
}

impl List {
    #[inline(always)]
    pub fn len(self) -> u32 {
        self.len
    }

    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The value at `index`, or `None` past the end.
    #[inline(always)]
    pub fn get(self, mem: &Mem, index: u32) -> Option<Value> {
        (index < self.len).then(|| mem.cell(self.place + u64::from(index)))
    }

    /// Writes the value at `index`, which is inside the list.
    #[inline(always)]
    pub fn set(self, mem: &mut Mem, index: u32, value: Value) {
        assert!(index < self.len, "a write past a list's end");
        *mem.cell_mut(self.place, index) = value;
    }

    /// The list with `value` at its end, which the caller stores where it read the list.
    #[must_use]
    #[inline]
    pub fn push(self, mem: &mut Mem, value: Value) -> List {
        let mut list = self;
        if list.len == list.room {
            list = list.moved(mem);
        }
        *mem.cell_mut(list.place, list.len) = value;
        list.len += 1;
        list
    }

    /// An empty list with room for at least `room` values.
    pub fn with_room(mem: &mut Mem, room: u32) -> List {
        if room <= ROW {
            let room = (room + 1).next_power_of_two().max(4) - 1;
            let (row, _) = mem.make::<Row>(room as usize);
            return List {
                place: row.place() + 1,
                len: 0,
                room,
            };
        }
        let places = (u64::from(room) + 1).next_multiple_of(PLACES) - 1;
        List {
            place: mem.make_run(RUN_VALUES, places),
            len: 0,
            room: u32::try_from(places).unwrap_or(u32::MAX),
        }
    }

    /// The list where there is room for more than it has.
    #[cold]
    fn moved(self, mem: &mut Mem) -> List {
        assert!(self.room < u32::MAX, "a list of 2^32 values");
        let mut list = List::with_room(mem, self.room.saturating_mul(2).max(1));
        list.len = self.len;
        for i in 0..self.len {
            let value = mem.cell(self.place + u64::from(i));
            if value != Value::HOLE {
                *mem.cell_mut(list.place, i) = value;
            }
        }
        list
    }
}

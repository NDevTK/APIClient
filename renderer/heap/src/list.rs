//! A list that grows at its end: a field of the record that owns it. Its items are values, or plain numbers of 8, 16 or
//! 32 bits, several to a word. They lie in a run of places, so an item is found by its index alone, and worlds share and
//! copy a list by block as they do records. A short list lies in a row among other records, laid out like a run. A full
//! list moves to a run twice as long: what a path is charged for that is its length, whoever shares the old run.

use crate::collect::Tracer;
use crate::mem::{Mem, PLACES, RUN_PLAIN, RUN_VALUES};
use crate::record::Field;
use crate::value::Value;
use std::marker::PhantomData;
use std::ops::{Deref, Range};

/// Words of the longest list that lies in a row: the longer ones take whole blocks.
const ROW: u32 = 15;

crate::record! {
    /// The values of a short list.
    pub(crate) struct Row = 253 {
        gap: u16,
        more: u32,
        cells: [Value],
    }
}

crate::record! {
    /// The numbers of a short list.
    pub(crate) struct Plain = 252 {
        gap: u16,
        more: u32,
        words: [u64],
    }
}

/// What a list can hold.
pub trait Item: Copy + Default + 'static {
    /// Bits of an item.
    const BITS: u32;
    /// Whether an item can name a record, so that a trace reads it.
    const NAMES: bool = false;

    /// The item in the lowest bits of a word.
    fn low(word: u64) -> Self;
    /// The item as bits, zero for the default.
    fn bits(self) -> u64;
}

macro_rules! numbers {
    ($($t:ty)*) => { $(
        impl Item for $t {
            const BITS: u32 = <$t>::BITS;
            #[inline(always)]
            fn low(word: u64) -> $t { word as $t }
            #[inline(always)]
            fn bits(self) -> u64 { u64::from(self) }
        }
    )* };
}
numbers!(u8 u16 u32 u64);

impl Item for Value {
    const BITS: u32 = u64::BITS;
    const NAMES: bool = true;
    #[inline(always)]
    fn low(word: u64) -> Value {
        Value::of(word)
    }
    #[inline(always)]
    fn bits(self) -> u64 {
        self.word()
    }
}

/// The place of a run and how much of it is used, in items: what the items of a list are read and written by. It is good until the list next
/// grows or loses items in its record, and no record holds one.
#[repr(C)]
pub struct Cells<T: Item = Value> {
    /// The place of the first word, or 0 while the list has no room.
    place: u64,
    len: u32,
    room: u32,
    of: PhantomData<fn() -> T>,
}

impl<T: Item> Clone for Cells<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Item> Copy for Cells<T> {}

/// Who has a run. There is one at a time, so a list is no copy: one that goes from a record to another is taken out of the first by
/// `std::mem::take`, and so is one that is to grow, which is put back behind that. `*list` is its `Cells`.
#[repr(transparent)]
pub struct List<T: Item = Value>(Cells<T>);

impl<T: Item> Default for List<T> {
    fn default() -> Self {
        List(Cells::NONE)
    }
}

impl<T: Item> Default for Cells<T> {
    /// Those of a list with no room.
    fn default() -> Self {
        Cells::NONE
    }
}

impl<T: Item> Deref for List<T> {
    type Target = Cells<T>;
    #[inline(always)]
    fn deref(&self) -> &Cells<T> {
        &self.0
    }
}

// SAFETY: three numbers without padding. A list used in another world may name places that are no list's: any bytes read there are an item,
// and what is written there is read back by checks that trust no byte.
unsafe impl<T: Item> Field for List<T> {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        if self.place != 0 {
            tracer.reach_list(self.place - 1);
        }
    }
}

impl<T: Item> List<T> {
    /// The list with `item` at its end.
    #[must_use]
    #[inline]
    pub fn push(self, mem: &mut Mem, item: T) -> List<T> {
        List(self.0.push(mem, item))
    }

    /// The list with `items` at its end, a word of them at a time.
    #[must_use]
    pub fn extend(self, mem: &mut Mem, items: impl IntoIterator<Item = T>) -> List<T> {
        List(self.0.extend(mem, items))
    }

    /// The first `len` items, with the room of all of them. Values that are cut off let go of what they name.
    #[must_use]
    pub fn cut(self, mem: &mut Mem, len: u32) -> List<T> {
        List(self.0.cut(mem, len))
    }

    /// A list of `len` default items. Only blocks that are written take memory.
    pub fn of_defaults(mem: &mut Mem, len: u32) -> List<T> {
        List(Cells::of_defaults(mem, len))
    }

    /// An empty list with room for at least `room` items.
    pub fn with_room(mem: &mut Mem, room: u32) -> List<T> {
        List(Cells::with_room(mem, room))
    }
}

impl List<Value> {
    /// The list without its first `count` values: its place moves behind them, so that costs what is let go and not what stays. A
    /// short list moves its values.
    #[must_use]
    pub fn without_first(self, mem: &mut Mem, count: u32) -> List<Value> {
        List(self.0.without_first(mem, count))
    }

    /// The list without the `count` values from `at` on, which lie inside: the fewer that stay on one side of them move.
    #[must_use]
    pub fn closed(self, mem: &mut Mem, at: u32, count: u32) -> List<Value> {
        List(self.0.closed(mem, at, count))
    }

    /// The list with `count` holes before what stood at `at`: the fewer that stay on one side of them move.
    #[must_use]
    pub fn opened(self, mem: &mut Mem, at: u32, count: u32) -> List<Value> {
        List(self.0.opened(mem, at, count))
    }
}

impl List<u64> {
    /// The list with so many words, those behind its end zeros, where it has room for them. Nothing was ever cut off it.
    #[must_use]
    pub fn lengthened(self, len: u32) -> List<u64> {
        List(self.0.lengthened(len))
    }
}

impl<T: Item> Cells<T> {
    const NONE: Cells<T> = Cells {
        place: 0,
        len: 0,
        room: 0,
        of: PhantomData,
    };
    /// Items in a word.
    const EACH: u32 = u64::BITS / T::BITS;
    const MASK: u64 = u64::MAX >> (u64::BITS - T::BITS);

    #[inline(always)]
    pub fn len(self) -> u32 {
        self.len
    }

    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    fn read(self, mem: &Mem, index: u32) -> T {
        let word = mem.word(self.place + u64::from(index / Self::EACH));
        T::low(word >> (index % Self::EACH * T::BITS))
    }

    #[inline(always)]
    fn write(self, mem: &mut Mem, index: u32, item: T) {
        let at = index / Self::EACH;
        let mut word = item.bits();
        if Self::EACH > 1 {
            let shift = index % Self::EACH * T::BITS;
            let old = mem.word(self.place + u64::from(at));
            word = old & !(Self::MASK << shift) | word << shift;
        }
        mem.set_run_word(self.place, at, word);
    }

    /// The item at `index`, or `None` past the end.
    #[inline(always)]
    pub fn get(self, mem: &Mem, index: u32) -> Option<T> {
        (index < self.len).then(|| self.read(mem, index))
    }

    /// A list of its own with the same items.
    pub fn copied(self, mem: &mut Mem) -> List<T> {
        let items: Vec<T> = self.iter(mem).collect();
        List::default().extend(mem, items)
    }

    /// The items as they stand now.
    pub fn iter(self, mem: &Mem) -> impl DoubleEndedIterator<Item = T> + ExactSizeIterator {
        (0..self.len()).map(move |i| self.get(mem, i).expect("inside the list"))
    }

    /// Hands on the items from the one to before the other, which are inside the list, a word of them at a time.
    #[inline]
    pub fn each(self, mem: &Mem, range: Range<u32>, mut does: impl FnMut(T)) {
        assert!(range.end <= self.len, "a read past a list's end");
        let mut next = range.start;
        while next < range.end {
            let end = next + (range.end - next).min(Self::EACH - next % Self::EACH);
            let word = mem.word(self.place + u64::from(next / Self::EACH));
            for i in next..end {
                does(T::low(word >> (i % Self::EACH * T::BITS)));
            }
            next = end;
        }
    }

    /// Writes the item at `index`, which is inside the list.
    #[inline(always)]
    pub fn set(self, mem: &mut Mem, index: u32, item: T) {
        assert!(index < self.len, "a write past a list's end");
        self.write(mem, index, item);
    }

    #[inline]
    fn push(self, mem: &mut Mem, item: T) -> Cells<T> {
        let mut list = self;
        if list.len == list.room {
            list = list.moved(mem);
        }
        list.write(mem, list.len, item);
        list.len += 1;
        list
    }

    fn extend(self, mem: &mut Mem, items: impl IntoIterator<Item = T>) -> Cells<T> {
        let mut list = self;
        let mut items = items.into_iter();
        loop {
            if list.len == list.room {
                let Some(item) = items.next() else {
                    return list;
                };
                list = list.push(mem, item);
            }
            let first = list.len % Self::EACH;
            let at = list.place + u64::from(list.len / Self::EACH);
            let mut word = if first == 0 { 0 } else { mem.word(at) };
            let mut taken = first;
            while taken < Self::EACH {
                let Some(item) = items.next() else { break };
                let shift = taken * T::BITS;
                word = word & !(Self::MASK << shift) | item.bits() << shift;
                taken += 1;
            }
            if taken > first {
                mem.set_run_word(list.place, list.len / Self::EACH, word);
                list.len += taken - first;
            }
            if taken < Self::EACH {
                return list;
            }
        }
    }

    fn cut(self, mem: &mut Mem, len: u32) -> Cells<T> {
        let mut list = self;
        list.len = list.len.min(len);
        if T::NAMES {
            for index in list.len..self.len {
                list.write(mem, index, T::default());
            }
        }
        list
    }

    fn of_defaults(mem: &mut Mem, len: u32) -> Cells<T> {
        Cells {
            len,
            ..Cells::with_room(mem, len)
        }
    }

    fn with_room(mem: &mut Mem, room: u32) -> Cells<T> {
        let words = room.div_ceil(Self::EACH);
        let (place, words) = if words <= ROW {
            let words = (words + 1).next_power_of_two().max(4) - 1;
            let place = if T::NAMES {
                mem.make::<Row>(words as usize).0.place()
            } else {
                mem.make::<Plain>(words as usize).0.place()
            };
            (place + 1, u64::from(words))
        } else {
            let words = (u64::from(words) + 1).next_multiple_of(PLACES) - 1;
            let kind = if T::NAMES { RUN_VALUES } else { RUN_PLAIN };
            (mem.make_run(kind, words), words)
        };
        Cells {
            place,
            room: u32::try_from(words * u64::from(Self::EACH)).unwrap_or(u32::MAX),
            ..Cells::NONE
        }
    }

    /// The list where there is room for more than it has.
    #[cold]
    fn moved(self, mem: &mut Mem) -> Cells<T> {
        assert!(self.room < u32::MAX, "a list of 2^32 items");
        let mut list = Cells::with_room(mem, self.room.saturating_mul(2).max(1));
        list.len = self.len;
        for at in 0..self.len.div_ceil(Self::EACH) {
            let word = mem.word(self.place + u64::from(at));
            if word != 0 {
                mem.set_run_word(list.place, at, word);
            }
        }
        list
    }
}

impl Cells<Value> {
    fn without_first(self, mem: &mut Mem, count: u32) -> Cells<Value> {
        if count == 0 || count >= self.len {
            return self.cut(mem, if count == 0 { self.len } else { 0 });
        }
        let left = self.len - count;
        if self.room <= ROW {
            for index in 0..left {
                let v = self.read(mem, index + count);
                self.write(mem, index, v);
            }
            return self.cut(mem, left);
        }
        mem.trim_run(self.place, count);
        Cells {
            place: self.place + u64::from(count),
            len: left,
            room: self.room - count,
            ..self
        }
    }
}

impl Cells<Value> {
    fn closed(self, mem: &mut Mem, at: u32, count: u32) -> Cells<Value> {
        let behind = self.len - at - count;
        if at < behind {
            for index in (0..at).rev() {
                let v = self.read(mem, index);
                self.write(mem, index + count, v);
            }
            return self.without_first(mem, count);
        }
        for index in at..at + behind {
            let v = self.read(mem, index + count);
            self.write(mem, index, v);
        }
        self.cut(mem, at + behind)
    }

    fn opened(self, mem: &mut Mem, at: u32, count: u32) -> Cells<Value> {
        if at < self.len - at && self.len >= ROW {
            let list = self.with_more_before(mem, count);
            for index in 0..at {
                let v = list.read(mem, index + count);
                list.write(mem, index, v);
            }
            for index in at..at + count {
                list.write(mem, index, Value::HOLE);
            }
            return list;
        }
        let list = self.extend(mem, (0..count).map(|_| Value::HOLE));
        for index in (at..self.len).rev() {
            let v = list.read(mem, index);
            list.write(mem, index + count, v);
        }
        for index in at..(at + count).min(self.len) {
            list.write(mem, index, Value::HOLE);
        }
        list
    }

    /// The list with so many places before its first, whatever stands in them: those that it let go of, or else in a run with room before
    /// it for as many as it has, so that one that grows at its front moves as seldom as one that grows at its end.
    fn with_more_before(self, mem: &mut Mem, count: u32) -> Cells<Value> {
        /// Places before a run, of which its head knows no more.
        const MOST: u32 = 1 << 16;
        if count == 0 {
            return self;
        }
        if self.room > ROW && mem.widen_run(self.place, count) {
            return Cells {
                place: self.place - u64::from(count),
                len: self.len + count,
                room: self.room + count,
                ..self
            };
        }
        let before = self.len.min(MOST);
        let room = before
            .checked_add(count)
            .and_then(|sum| sum.checked_add(self.room));
        let new = Cells::with_room(mem, room.expect("a list of 2^32 items"));
        for index in 0..self.len {
            let v = self.read(mem, index);
            if v != Value::HOLE {
                new.write(mem, before + count + index, v);
            }
        }
        let len = before + count + self.len;
        Cells { len, ..new }.without_first(mem, before)
    }
}

/// Bytes, eight to a word, the lowest first.
impl Cells<u8> {
    /// The eight from `at` on, which are inside the list, the first of them the lowest.
    #[inline]
    pub fn eight(self, mem: &Mem, at: u32) -> u64 {
        assert!(
            at.checked_add(8).is_some_and(|end| end <= self.len),
            "a read past a list's end"
        );
        let (place, shift) = (self.place + u64::from(at / 8), at % 8 * 8);
        let word = mem.word(place) >> shift;
        match shift {
            0 => word,
            _ => word | mem.word(place + 1) << (64 - shift),
        }
    }
}

impl Cells<u64> {
    fn lengthened(self, len: u32) -> Cells<u64> {
        assert!(
            self.len <= len && len <= self.room,
            "a list is lengthened to {len} words with room for {}",
            self.room
        );
        Cells { len, ..self }
    }

    /// `N` bytes, at most eight, from the byte `at` on, as a number. They are inside the list.
    #[inline(always)]
    pub fn load<const N: usize>(self, mem: &Mem, at: u64) -> u64 {
        let (index, shift) = (self.word_of::<N>(at), (at % 8 * 8) as u32);
        let mut bits = mem.far_word(self.place, index) >> shift;
        if shift as usize + N * 8 > 64 {
            bits |= mem.far_word(self.place, index + 1) << (64 - shift);
        }
        bits & Self::bits_of::<N>()
    }

    /// Writes the lowest `N` bytes of the number there.
    #[inline(always)]
    pub fn store<const N: usize>(self, mem: &mut Mem, at: u64, bits: u64) {
        let (index, shift) = (self.word_of::<N>(at), (at % 8 * 8) as u32);
        let mask = Self::bits_of::<N>();
        mem.set_far_bits(self.place, index, mask << shift, bits << shift);
        if shift as usize + N * 8 > 64 {
            mem.set_far_bits(
                self.place,
                index + 1,
                mask >> (64 - shift),
                bits >> (64 - shift),
            );
        }
    }

    #[inline(always)]
    fn word_of<const N: usize>(self, at: u64) -> u32 {
        assert!(
            (at + N as u64).div_ceil(8) <= u64::from(self.len),
            "bytes behind a list's end"
        );
        (at / 8) as u32
    }

    const fn bits_of<const N: usize>() -> u64 {
        u64::MAX >> (64 - N * 8)
    }
}

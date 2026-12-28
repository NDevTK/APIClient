//! What the bytes of a buffer say of the texts that they are the units of. Bytes are numbers, and a number says nothing of where it came from,
//! so a buffer has beside them the places where units of a text stand of which something is unknown. Who reads the bytes as a text, or as the
//! body of a request, finds by them what of it is whose.

use crate::bytes::Bytes;
use crate::codes;
use crate::object::tag;
use crate::store::Store;
use crate::text;
use crate::unknown;
use renderer_heap::{Cells, Mem, Ref, Value, record};

record! {
    /// Units of a text, each a byte, one behind the other in a buffer. None of them, where the text has none by now: another text may. It is not
    /// written to once it stands in a buffer's list.
    pub struct Said = 171 {
        gap: u16,
        at: u32,
        count: u32,
        /// How many units of the text lie before the first of these.
        skip: u32,
        text: Value,
    }
}

/// The same for whoever reads it.
#[derive(Clone, Copy)]
struct Place {
    at: u32,
    count: u32,
    skip: u32,
    text: Value,
}

impl Place {
    fn at(mem: &Mem, list: Cells<Value>, i: u32) -> Place {
        let said = list
            .get(mem, i)
            .and_then(|v| v.as_handle::<{ tag::STATE }, Said>());
        let said = mem.get(said.expect("a place"));
        let (at, count, skip, text) = (said.at, said.count, said.skip, said.text);
        Place {
            at,
            count,
            skip,
            text,
        }
    }

    fn end(self) -> u32 {
        self.at + self.count
    }

    /// What of it lies between two places, which has none of it only where it had none.
    fn within(self, from: u32, to: u32) -> Option<Place> {
        if self.count == 0 {
            return (from <= self.at && self.at <= to).then_some(self);
        }
        let (at, end) = (self.at.max(from), self.end().min(to));
        (at < end).then(|| Place {
            at,
            count: end - at,
            skip: self.skip + (at - self.at),
            text: self.text,
        })
    }

    fn value(self, mem: &mut Mem) -> Value {
        let (r, new) = mem.make::<Said>(0);
        (new.at, new.count, new.skip, new.text) = (self.at, self.count, self.skip, self.text);
        Value::handle::<{ tag::STATE }, _>(r)
    }
}

/// The first place that ends behind this one, or the end of the list.
fn first_behind(mem: &Mem, list: Cells<Value>, at: u32) -> u32 {
    let (mut low, mut high) = (0, list.len());
    while low < high {
        let middle = low.midpoint(high);
        if Place::at(mem, list, middle).end() > at {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

/// Bytes were written there: what stood there says nothing any more.
#[cold]
pub fn forget(mem: &mut Mem, r: Ref<Bytes>, at: u32, count: u32) {
    let list = std::mem::take(&mut mem.edit(r).texts);
    let (first, end) = (first_behind(mem, *list, at), at + count);
    let mut stays = Vec::new();
    let mut last = first;
    while last < list.len() {
        let place = Place::at(mem, *list, last);
        if place.at >= end {
            break;
        }
        stays.extend(place.within(0, at));
        stays.extend(place.within(end, u32::MAX).filter(|_| place.count > 0));
        last += 1;
    }
    let list = list.closed(mem, first, last - first);
    mem.edit(r).texts = list;
    for (i, place) in (first..).zip(stays) {
        puts(mem, r, i, place);
    }
}

fn puts(mem: &mut Mem, r: Ref<Bytes>, i: u32, place: Place) {
    let v = place.value(mem);
    let list = std::mem::take(&mut mem.edit(r).texts).opened(mem, i, 1);
    list.set(mem, i, v);
    mem.edit(r).texts = list;
}

fn insert(mem: &mut Mem, r: Ref<Bytes>, place: Place) {
    if mem.get(r).is_memory() {
        // Instructions of WebAssembly write to a memory and tell nobody.
        return;
    }
    forget(mem, r, place.at, place.count);
    let list = *mem.get(r).texts;
    let i = first_behind(mem, list, place.at);
    // Units that are none do not part a text that stands there.
    if i == list.len() || Place::at(mem, list, i).at >= place.at {
        puts(mem, r, i, place);
    }
}

/// From this place on so many bytes are the units of the text, of which something is unknown.
pub fn say(mem: &mut Mem, r: Ref<Bytes>, at: u32, count: u32, text: Value) {
    let skip = 0;
    insert(
        mem,
        r,
        Place {
            at,
            count,
            skip,
            text,
        },
    );
}

fn places(mem: &Mem, r: Ref<Bytes>, from: u32, count: u32) -> Vec<Place> {
    let (list, to) = (*mem.get(r).texts, from + count);
    if list.is_empty() {
        return Vec::new();
    }
    // What has no units belongs to the bytes behind it, or to the last.
    let is_last = |place: &Place| place.at < to || count == 0 || to == mem.get(r).length();
    let first = first_behind(mem, list, from.saturating_sub(1));
    let all = (first..list.len()).map(|i| Place::at(mem, list, i));
    let all = all.take_while(|place| place.at <= to);
    let all = all.filter_map(|place| place.within(from, to));
    all.filter(is_last).collect()
}

/// What `count` bytes say from the place `at` on, for those that were just copied from there to the place `to` of another buffer or the same.
pub fn copied(
    mem: &Mem,
    from: Ref<Bytes>,
    at: u32,
    count: u32,
) -> impl FnOnce(&mut Mem, Ref<Bytes>, u32) + use<> {
    let places = places(mem, from, at, count);
    move |mem, into, to| {
        for place in places {
            let at = place.at - at + to;
            insert(mem, into, Place { at, ..place });
        }
    }
}

/// The bytes as the units of a text, where they say of one that something of it is unknown.
pub fn read(store: &Store, mem: &mut Mem, r: Ref<Bytes>, from: u32, count: u32) -> Option<Value> {
    let places = places(mem, r, from, count);
    let mut all: Option<Value> = None;
    let mut at = from;
    let mut joins = |mem: &mut Mem, v: Value| {
        all = Some(match all {
            None => v,
            Some(all) => text::join(store, mem, all, v).ok()?,
        });
        Some(())
    };
    let is_said = !places.is_empty();
    for place in places {
        if place.at > at {
            let row = Bytes::row(mem, r, at, place.at - at);
            let own = text::of_latin1(mem, &row);
            joins(mem, own)?;
        }
        let units = text::cut(store, mem, place.text, place.skip, place.count);
        joins(mem, units)?;
        at = place.end();
    }
    if is_said && at < from + count {
        let row = Bytes::row(mem, r, at, from + count - at);
        let own = text::of_latin1(mem, &row);
        joins(mem, own)?;
    }
    all
}

/// The number of the byte as the code of the unit that it is, where it says so.
pub fn code(store: &Store, mem: &mut Mem, r: Ref<Bytes>, at: u32) -> Option<Value> {
    let place = places(mem, r, at, 1).into_iter().find(|of| of.count > 0)?;
    let unit = text::unit_text(store, mem, place.text, place.skip);
    let unit = unknown::whole(store, mem, unit);
    Some(codes::of_unit(store, mem, unit))
}

/// The byte there was made of this number, of which something is unknown: it says that of the unit whose code it is.
pub fn say_code(store: &Store, mem: &mut Mem, r: Ref<Bytes>, at: u32, number: Value) {
    let byte = Bytes::read(mem, r, at, 1) as u8;
    let is_it = |mem: &Mem, unit: &Value| {
        let is_text = text::is_text(*unit) && text::has_parts(store, mem, *unit);
        is_text && text::units(store, mem, *unit) == [byte.into()]
    };
    let unit = codes::unit_of(mem, number).and_then(|unit| unknown::example(mem, unit));
    let unit = unit.filter(|unit| is_it(mem, unit)).unwrap_or_else(|| {
        let units = text::of_latin1(mem, &[byte]);
        let made = unknown::derived_text(mem, &[number], units);
        match unknown::as_unknown(made) {
            Some(made) => text::part(store, mem, made, units),
            None => units,
        }
    });
    say(mem, r, at, 1, unit);
}

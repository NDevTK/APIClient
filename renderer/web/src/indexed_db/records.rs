//! Indexed Database API 3.0 §2.2 "list of records" of an object store and §2.6 of an index: in the order of their keys, and those of an
//! index with the same key in the order of what they stand for.
//!
//! The records lie in pieces, of which a list has the order, so that one is found, put in and taken out where it belongs without the
//! others being moved.

use super::key;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::object::Row;
use renderer_js::store::Store;
use std::cmp::Ordering;

record! {
    pub struct Records = 110 {
        gap: u16,
        gap2: u32,
        /// `Row`s of records, none of them empty.
        pieces: List<Value>,
    }
}

/// One record. Of a store: its key, a `Row` of what the indexes have of it (by turns the index and the key there), and the value. Of
/// an index: its key, the key in the store, and nothing.
#[derive(Clone, Copy)]
pub struct Entry {
    pub key: Value,
    pub beside: Value,
    pub value: Value,
}

const EACH: u32 = 3;
/// Records of a piece, behind which it is cut in two.
const MOST: u32 = 64;

/// Where a record is: the piece, and its place there. Good until the records change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place(pub u32, pub u32);

impl Records {
    pub fn new(mem: &mut Mem) -> Ref<Records> {
        mem.make::<Records>(0).0
    }

    fn piece(mem: &Mem, r: Ref<Records>, i: u32) -> Option<Ref<Row>> {
        mem.get(r).pieces.get(mem, i).map(Row::at)
    }

    fn length(mem: &Mem, piece: Ref<Row>) -> u32 {
        mem.get(piece).cells.len() / EACH
    }

    /// The record at a place, or none behind the last.
    pub fn get(mem: &Mem, r: Ref<Records>, at: Place) -> Option<Entry> {
        let cells = *mem.get(Records::piece(mem, r, at.0)?).cells;
        let cell = |i| cells.get(mem, at.1 * EACH + i);
        Some(Entry {
            key: cell(0)?,
            beside: cell(1).expect("each cell of a record"),
            value: cell(2).expect("each cell of a record"),
        })
    }

    pub fn next(mem: &Mem, r: Ref<Records>, at: Place) -> Place {
        let piece = Records::piece(mem, r, at.0).expect("the piece of a record");
        if at.1 + 1 < Records::length(mem, piece) {
            Place(at.0, at.1 + 1)
        } else {
            Place(at.0 + 1, 0)
        }
    }

    /// The place before this one, which may be the one behind the last record.
    pub fn before(mem: &Mem, r: Ref<Records>, at: Place) -> Option<Place> {
        if at.1 > 0 {
            return Some(Place(at.0, at.1 - 1));
        }
        let above = at.0.checked_sub(1)?;
        let piece = Records::piece(mem, r, above).expect("the piece above");
        Some(Place(above, Records::length(mem, piece) - 1))
    }

    /// The first record of which `is_ahead` does not say that it lies ahead of what is looked for. It says so of all up to there.
    pub fn first(mem: &Mem, r: Ref<Records>, is_ahead: impl Fn(Entry) -> bool) -> Place {
        let count = mem.get(r).pieces.len();
        // The first piece whose last record does not lie ahead.
        let ahead = |i| {
            let piece = Records::piece(mem, r, i).expect("inside the list");
            let last = Place(i, Records::length(mem, piece) - 1);
            is_ahead(Records::get(mem, r, last).expect("no piece is empty"))
        };
        let piece = cut(count, ahead);
        if piece == count {
            return Place(count, 0);
        }
        let length = Records::length(mem, Records::piece(mem, r, piece).expect("inside the list"));
        let ahead = |i| is_ahead(Records::get(mem, r, Place(piece, i)).expect("inside the piece"));
        Place(piece, cut(length, ahead))
    }

    /// How many records there are from one place to another.
    pub fn between(mem: &Mem, r: Ref<Records>, from: Place, to: Place) -> u32 {
        let length = |i| Records::length(mem, Records::piece(mem, r, i).expect("inside the list"));
        let whole: u32 = (from.0..to.0).map(length).sum();
        (whole + to.1).saturating_sub(from.1)
    }

    /// All of them, in their order.
    pub fn all(mem: &Mem, r: Ref<Records>) -> Vec<Entry> {
        let pieces = 0..mem.get(r).pieces.len();
        let places = pieces.flat_map(|i| {
            let piece = Records::piece(mem, r, i).expect("inside the list");
            (0..Records::length(mem, piece)).map(move |at| Place(i, at))
        });
        let get = |at| Records::get(mem, r, at).expect("inside the records");
        places.map(get).collect()
    }

    /// The place of the record with this key, and in an index of this one beside it, or where it would be.
    pub fn find(
        store: &Store,
        mem: &Mem,
        r: Ref<Records>,
        key: Value,
        beside: Value,
    ) -> Result<Place, Place> {
        let order = |of: Entry| {
            let order = key::compare(store, mem, of.key, key);
            match beside {
                Value::HOLE => order,
                beside => order.then_with(|| key::compare(store, mem, of.beside, beside)),
            }
        };
        let at = Records::first(mem, r, |of| order(of) == Ordering::Less);
        match Records::get(mem, r, at) {
            Some(of) if order(of) == Ordering::Equal => Ok(at),
            _ => Err(at),
        }
    }

    /// Puts a record in at the place where `find` did not find it.
    pub fn insert(mem: &mut Mem, r: Ref<Records>, at: Place, entry: Entry) {
        let cells = [entry.key, entry.beside, entry.value];
        let (piece, at) = match Records::piece(mem, r, at.0) {
            Some(_) => (at.0, at.1),
            // Behind the last record.
            None if at.0 > 0 => {
                let last = Records::piece(mem, r, at.0 - 1).expect("the last piece");
                (at.0 - 1, Records::length(mem, last))
            }
            None => {
                let first = List::default().extend(mem, cells);
                let first = Row::value(Row::of(mem, first));
                let pieces = List::default().push(mem, first);
                mem.edit(r).pieces = pieces;
                return;
            }
        };
        let row = Records::piece(mem, r, piece).expect("the piece it belongs to");
        let list = std::mem::take(&mut mem.edit(row).cells);
        let mut list = shifted(mem, list, at * EACH, &cells);
        let length = list.len() / EACH;
        if length > MOST {
            let half = length / 2 * EACH;
            let behind: Vec<Value> = list.iter(mem).skip(half as usize).collect();
            list = list.cut(mem, half);
            let behind = List::default().extend(mem, behind);
            let behind = Row::value(Row::of(mem, behind));
            let pieces = std::mem::take(&mut mem.edit(r).pieces);
            mem.edit(r).pieces = shifted(mem, pieces, piece + 1, &[behind]);
        }
        mem.edit(row).cells = list;
    }

    /// Gives a record another value and other keys in the indexes.
    pub fn replace(mem: &mut Mem, r: Ref<Records>, at: Place, entry: Entry) {
        let piece = Records::piece(mem, r, at.0).expect("the piece of a record");
        let cells = *mem.get(piece).cells;
        cells.set(mem, at.1 * EACH + 1, entry.beside);
        cells.set(mem, at.1 * EACH + 2, entry.value);
    }

    pub fn remove(mem: &mut Mem, r: Ref<Records>, at: Place) {
        let row = Records::piece(mem, r, at.0).expect("the piece of a record");
        let list = std::mem::take(&mut mem.edit(row).cells);
        let list = without(mem, list, at.1 * EACH, EACH);
        let is_empty = list.is_empty();
        mem.edit(row).cells = list;
        if is_empty {
            let pieces = std::mem::take(&mut mem.edit(r).pieces);
            mem.edit(r).pieces = without(mem, pieces, at.0, 1);
        }
    }
}

/// The first of `count` numbers of which `is_ahead` is false, which it is of all behind that.
fn cut(count: u32, is_ahead: impl Fn(u32) -> bool) -> u32 {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if is_ahead(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// The list with these values at `at`, and what stood from there on behind them.
fn shifted(mem: &mut Mem, list: List<Value>, at: u32, values: &[Value]) -> List<Value> {
    let behind: Vec<Value> = list.iter(mem).skip(at as usize).collect();
    let list = list.extend(mem, values.iter().copied());
    for (i, value) in (at..).zip(values.iter().chain(&behind)) {
        list.set(mem, i, *value);
    }
    list
}

/// The list without `count` values from `at` on.
fn without(mem: &mut Mem, list: List<Value>, at: u32, count: u32) -> List<Value> {
    let behind: Vec<Value> = list.iter(mem).skip((at + count) as usize).collect();
    for (i, value) in (at..).zip(behind) {
        list.set(mem, i, value);
    }
    let left = list.len() - count;
    list.cut(mem, left)
}

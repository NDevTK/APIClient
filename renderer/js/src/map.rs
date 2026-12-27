//! A map in the world's records, which keeps the order its keys came in: ECMAScript §24.1 Map Objects and §24.2 Set Objects,
//! and the properties of an object that has too many for a shape. Its entries stand in a list, three values each: the key,
//! the value, and what the owner keeps beside them. An index of places finds one by the hash of its key.

use crate::store::{Name, Store};
use crate::unknown::as_unknown;
use renderer_base::NumberHasher;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use std::hash::{Hash, Hasher};

record! {
    pub struct Map = 28 {
        /// Whether an unknown was ever among the keys, which another key may be.
        unknown: u16,
        /// Entries that stand; the list has those of deleted ones too, as holes.
        count: u32,
        entries: List,
        /// The entry of each hash's place, its number from 1 on, with 0 where none ever was and `GONE` where one was.
        index: List<u32>,
        /// The number that the entries of a `Map` or a `Set` count on in, so that an iterator finds its place again when
        /// deleted ones are taken out.
        next: u64,
    }
}

const GONE: u32 = u32::MAX;
/// Values of an entry.
const EACH: u32 = 3;
/// Entries up to which a map is looked through without an index.
const SHORT: u32 = 8;

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub key: Value,
    pub value: Value,
    pub beside: Value,
}

/// The one form that a key has in a map: ECMAScript §24.5.1 CanonicalizeKeyedCollectionKey ( key ), and one form for each
/// number. A text made at run time is looked up as the store's name of it, which the caller asks for.
pub fn key(v: Value) -> Value {
    match v.as_number() {
        Some(v) => Value::number(v + 0.0),
        None => v,
    }
}

/// The store that says what the names among the keys are, or none for a map that has no name.
type Names<'a> = Option<&'a Store>;

/// From what the key is, and for a name from what it says: never from a number of the store.
fn hash(store: Names<'_>, key: Value) -> u32 {
    if let Some(name) = key.as_name().or(key.as_symbol()) {
        let store = store.expect("the store, for a map with a name among its keys");
        return store.hash(Name(name));
    }
    let mut hasher = NumberHasher::default();
    key.hash(&mut hasher);
    hasher.finish() as u32
}

impl Map {
    pub fn new(mem: &mut Mem) -> Ref<Map> {
        mem.make::<Map>(0).0
    }

    /// Entries that stand.
    pub fn count(&self) -> u32 {
        self.count
    }

    pub fn has_unknown_key(&self) -> bool {
        self.unknown != 0
    }

    /// Entries and the holes of deleted ones: positions are below it.
    pub fn end(&self) -> u32 {
        self.entries.len() / EACH
    }

    /// The entry at a position, none where one was deleted.
    pub fn entry(mem: &Mem, r: Ref<Map>, position: u32) -> Option<Entry> {
        let entries = *mem.get(r).entries;
        let at = |i| entries.get(mem, position * EACH + i).unwrap_or_default();
        (at(0) != Value::HOLE).then(|| Entry {
            key: at(0),
            value: at(1),
            beside: at(2),
        })
    }

    /// The position of a key.
    pub fn find<'a>(
        store: impl Into<Names<'a>>,
        mem: &Mem,
        r: Ref<Map>,
        key: Value,
    ) -> Option<u32> {
        let (entries, index) = (*mem.get(r).entries, *mem.get(r).index);
        if index.is_empty() {
            return (0..entries.len() / EACH).find(|i| entries.get(mem, i * EACH) == Some(key));
        }
        let mask = index.len() - 1;
        let mut at = hash(store.into(), key) & mask;
        loop {
            match index.get(mem, at).unwrap_or_default() {
                0 => return None,
                GONE => {}
                number => {
                    if entries.get(mem, (number - 1) * EACH) == Some(key) {
                        return Some(number - 1);
                    }
                }
            }
            at = (at + 1) & mask;
        }
    }

    pub fn get<'a>(
        store: impl Into<Names<'a>>,
        mem: &Mem,
        r: Ref<Map>,
        key: Value,
    ) -> Option<Entry> {
        Map::entry(mem, r, Map::find(store, mem, r, key)?)
    }

    pub fn set(mem: &mut Mem, r: Ref<Map>, position: u32, value: Value, beside: Value) {
        let entries = *mem.get(r).entries;
        entries.set(mem, position * EACH + 1, value);
        entries.set(mem, position * EACH + 2, beside);
    }

    /// Adds a key that the map does not have, and answers its position.
    pub fn add<'a>(
        store: impl Into<Names<'a>>,
        mem: &mut Mem,
        r: Ref<Map>,
        key: Value,
        value: Value,
        beside: Value,
    ) -> u32 {
        let store = store.into();
        let mut entries = std::mem::take(&mut mem.edit(r).entries);
        let position = entries.len() / EACH;
        for v in [key, value, beside] {
            entries = entries.push(mem, v);
        }
        let is_unknown = as_unknown(key).is_some();
        let map = mem.edit(r);
        map.entries = entries;
        map.count += 1;
        map.unknown |= u16::from(is_unknown);
        let index = *map.index;
        if index.is_empty() && position < SHORT {
            return position;
        }
        // At most three quarters of the places are used, those of deleted entries among them.
        if (position + 1) * 4 > index.len() * 3 {
            Map::rebuild(store, mem, r);
            return mem.get(r).end() - 1;
        }
        Map::note(store, mem, index, key, position);
        position
    }

    fn note(store: Names<'_>, mem: &mut Mem, index: Cells<u32>, key: Value, position: u32) {
        let mask = index.len() - 1;
        let mut at = hash(store, key) & mask;
        while !matches!(index.get(mem, at), Some(0 | GONE)) {
            at = (at + 1) & mask;
        }
        index.set(mem, at, position + 1);
    }

    /// Takes the holes out and makes an index of the entries that stand. It costs their number, which as many additions
    /// have paid for.
    fn rebuild(store: Names<'_>, mem: &mut Mem, r: Ref<Map>) {
        let map = mem.get(r);
        let (count, end, old) = (map.count, map.end(), *map.entries);
        let places = ((count + 1) * 2).next_power_of_two().max(16);
        let index = List::of_defaults(mem, places);
        let mut new = None;
        if count < end {
            let mut entries = List::with_room(mem, count * EACH);
            for at in (0..end * EACH).step_by(EACH as usize) {
                if old.get(mem, at) != Some(Value::HOLE) {
                    for i in 0..EACH {
                        let v = old.get(mem, at + i).unwrap_or_default();
                        entries = entries.push(mem, v);
                    }
                }
            }
            new = Some(entries);
        }
        let entries = new.as_ref().map_or(old, |new| **new);
        for position in 0..count {
            let key = entries.get(mem, position * EACH).unwrap_or_default();
            Map::note(store, mem, *index, key, position);
        }
        let map = mem.edit(r);
        map.index = index;
        if let Some(entries) = new {
            map.entries = entries;
        }
    }

    /// Takes the entry at a position out. The positions of the others stay until the next addition.
    pub fn remove<'a>(store: impl Into<Names<'a>>, mem: &mut Mem, r: Ref<Map>, position: u32) {
        let (entries, index) = (*mem.get(r).entries, *mem.get(r).index);
        let key = entries.get(mem, position * EACH).unwrap_or_default();
        debug_assert!(key != Value::HOLE, "an entry is taken out once");
        if !index.is_empty() {
            let mask = index.len() - 1;
            let mut at = hash(store.into(), key) & mask;
            while index.get(mem, at) != Some(position + 1) {
                at = (at + 1) & mask;
            }
            index.set(mem, at, GONE);
        }
        for i in 0..EACH {
            entries.set(mem, position * EACH + i, Value::HOLE);
        }
        mem.edit(r).count -= 1;
    }

    /// Has every entry stand at its number among those that do, which costs their number if one was taken out.
    /// The keys as they are now, in their order.
    pub fn keys(mem: &Mem, r: Ref<Map>) -> Vec<Value> {
        let all = 0..mem.get(r).end();
        all.filter_map(|at| Map::entry(mem, r, at).map(|entry| entry.key))
            .collect()
    }

    pub fn compact(store: &Store, mem: &mut Mem, r: Ref<Map>) {
        if mem.get(r).count < mem.get(r).end() {
            Map::rebuild(Some(store), mem, r);
        }
    }

    /// Takes every entry out.
    pub fn clear(mem: &mut Mem, r: Ref<Map>) {
        let map = mem.edit(r);
        map.unknown = 0;
        (map.count, map.entries, map.index) = (0, List::default(), List::default());
    }

    /// The next number that the entries of a collection count in, each once.
    pub fn number(mem: &mut Mem, r: Ref<Map>) -> Value {
        let map = mem.edit(r);
        map.next += 1;
        Value::number(map.next as f64)
    }

    /// The position of the first entry whose number is greater than `after`: entries stand in the order of their numbers.
    pub fn behind(mem: &Mem, r: Ref<Map>, after: f64) -> u32 {
        let entries = *mem.get(r).entries;
        let number = |position: u32| {
            let v = entries.get(mem, position * EACH + 2).unwrap_or_default();
            v.as_number()
        };
        let (mut low, mut high) = (0, mem.get(r).end());
        while low < high {
            let middle = low + (high - low) / 2;
            // A hole says nothing: the next entry that stands decides.
            let stands = (middle..high).find_map(|i| number(i).map(|n| (i, n)));
            match stands {
                Some((i, number)) if number <= after => low = i + 1,
                _ => high = middle,
            }
        }
        low
    }
}

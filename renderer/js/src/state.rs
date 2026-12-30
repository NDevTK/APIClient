//! What the page's own objects say: a name that they have one value of wherever it stands is a fact of the site, as the account of a service, a key, or
//! the owner and the name of what the page shows.

use crate::object::{Class, Object, tag};
use crate::operate::{self, Kind};
use crate::store::{ACCESSOR, DICTIONARY, Name, Store};
use crate::text;
use renderer_base::hash::Numbered;
use renderer_heap::{Mem, Ref, Value};
use std::collections::hash_map::Entry;

/// The longest text that is looked at: what is longer is no value that a person writes, but a document.
///
/// A placeholder.
const LONGEST: u32 = 200;

fn is_same(store: &Store, mem: &Mem, a: Value, b: Value) -> bool {
    a == b
        || text::is_text(a)
            && text::is_text(b)
            && text::len(store, mem, a) == text::len(store, mem, b)
            && text::units(store, mem, a) == text::units(store, mem, b)
}

/// Finds the names under which every object of a world that has one has the same text, number, or true or false.
pub struct OneValue<'w> {
    store: &'w Store,
    mem: &'w Mem,
    /// Each with its value and with how many have it, or none for one that has two values.
    all: Numbered<Name, Option<(Value, u32)>>,
}

impl<'w> OneValue<'w> {
    pub fn new(store: &'w Store, mem: &'w Mem) -> OneValue<'w> {
        let all = Numbered::default();
        OneValue { store, mem, all }
    }

    /// Goes through the next object of the world. Each has to come here once.
    pub fn sees(&mut self, r: Ref<Object>, object: &Object) {
        let OneValue { store, mem, all } = self;
        let is_plain = object.is(Class::Ordinary) || object.is(Class::Json);
        if !is_plain || object.shape() == DICTIONARY {
            return;
        }
        for (name, cell, attributes) in store.keys(object.shape()) {
            // What a function answers is asked of it alone, and a symbol is no name that a request has.
            if attributes & ACCESSOR != 0 || name.is_symbol() {
                continue;
            }
            let entry = all.entry(name);
            if matches!(&entry, Entry::Occupied(entry) if entry.get().is_none()) {
                continue;
            }
            let v = Object::cell(mem, r, cell);
            // A private element, or one that nobody asked for yet.
            if v == Value::HOLE || v.as_handle::<{ tag::STATE }, Object>().is_some() {
                continue;
            }
            let is_one = match operate::kind(v) {
                Kind::Text(v) if text::len(store, mem, v) == 0 => continue,
                Kind::Text(v) => text::len(store, mem, v) <= LONGEST,
                Kind::Number(of) => of.is_finite(),
                Kind::Boolean(_) => true,
                // Nothing said here is no other value, and neither is what has members.
                Kind::Undefined | Kind::Null | Kind::Unknown(_) | Kind::Object(_) => continue,
                Kind::BigInt(_) | Kind::Symbol(_) => false,
            };
            match entry {
                Entry::Vacant(entry) => _ = entry.insert(is_one.then_some((v, 1))),
                Entry::Occupied(mut entry) => {
                    let of = entry.get_mut();
                    let is_it = of.is_some_and(|(was, _)| is_one && is_same(store, mem, was, v));
                    *of = of.filter(|_| is_it).map(|(was, count)| (was, count + 1));
                }
            }
        }
    }

    /// Those names, in no order, each with its value and with how many have it.
    pub fn ends(self) -> impl Iterator<Item = (Name, Value, u32)> {
        let all = self.all.into_iter();
        all.filter_map(|(name, of)| of.map(|(v, count)| (name, v, count)))
    }
}

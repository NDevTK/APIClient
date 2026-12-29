//! What a path knows of the sources it has read.

use crate::fact::{Fact, Held};
use crate::plan::Asked;
use crate::table::Table;
use crate::trail::Trail;
use crate::way::Past;
use renderer_base::Text;
use renderer_heap::Root;
use renderer_js::store::Name;
use renderer_page::source::Class;
use std::cell::RefCell;
use std::rc::Rc;

/// The world as it stood at a path's first read of a source, before the read took anything.
pub(crate) struct Read {
    /// Taken only while a fork of it is made.
    pub root: RefCell<Option<Root>>,
    /// What the path was then.
    pub way: Past,
}

/// A source that a path has read.
#[derive(Clone)]
pub(crate) struct Source {
    pub name: Name,
    /// What it holds on this path.
    pub held: Text,
    /// What it held on the visit, or what a reply that was made up began with.
    pub visit: Text,
    /// It is the text of a reply that nobody sent.
    pub is_made: bool,
    /// Whether an attacker sets it.
    pub class: Class,
    /// What the path was asked of that. A fact about two sources is in the list of each.
    pub facts: Trail<Rc<Fact>>,
    /// Whether one of them is [`Fact::is_sought`].
    pub is_sought: bool,
    /// See `Source::asked`.
    pub asked: RefCell<Asked>,
    /// A digest of what it was asked and answered, in order.
    pub digest: u64,
    pub read: Rc<Read>,
    /// The value in JSON that it is, for one that no page reads: what it holds is a part of what others do.
    pub within: Option<Rc<Held>>,
}

/// Those of a path, in the order they were read. A path shares each with those that it came from until it learns something of it.
#[derive(Clone, Default)]
pub(crate) struct Sources {
    all: Table<Rc<Source>>,
    /// Where each is, by its name.
    at: Table<u32>,
    /// What each holds that the page reads, by its name.
    texts: Table<Text>,
    /// How many of these hold another text than on the visit.
    changed: u32,
}

impl Sources {
    pub fn get(&self, name: Name) -> Option<&Source> {
        let at = self.at.get(name.0)?;
        Some(self.all.get(*at).expect("a source is at its place"))
    }

    pub fn push(&mut self, source: Source) {
        debug_assert!(self.get(source.name).is_none(), "a source is read once");
        let is_read = source.within.is_none();
        if is_read {
            self.texts.set(source.name.0, source.held.clone());
        }
        self.changed += u32::from(is_read && source.held != source.visit);
        let at = self.all.len();
        self.at.set(source.name.0, at);
        self.all.set(at, Rc::new(source));
    }

    /// The path was asked something of it, and what it knows of it is this now.
    pub fn learn(&mut self, source: Source) {
        let name = source.name;
        let at = *self.at.get(name.0).expect("it was read");
        self.all.set(at, Rc::new(source));
    }

    pub fn iter(&self) -> impl Iterator<Item = &Source> {
        let all = (0..self.all.len()).map(|at| self.all.get(at));
        all.map(|of| &**of.expect("they stand without gaps"))
    }

    pub fn last_first(&self) -> impl Iterator<Item = &Source> {
        let all = (0..self.all.len()).rev().map(|at| self.all.get(at));
        all.map(|of| &**of.expect("they stand without gaps"))
    }

    /// What each holds that the page reads, by its name.
    pub fn texts(&self) -> &Table<Text> {
        &self.texts
    }

    /// How many the page read that hold another text than on the visit.
    pub fn count_changed(&self) -> u32 {
        self.changed
    }
}

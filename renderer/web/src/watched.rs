//! What an IntersectionObserver or a ResizeObserver watches: its targets by their elements, and the observers of a window that have any.
//! Pages observe again what they observe already, some for all their pictures many times a second, so that finds its answer at once.

use crate::rendering;
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::map::Map;
use renderer_js::object::tag;

/// Targets, each with the row that its observer keeps for it, in the order they were observed.
#[derive(Clone, Copy)]
pub struct Watched(Ref<Map>);

impl Watched {
    pub fn new(mem: &mut Mem) -> Watched {
        Watched(Map::new(mem))
    }

    pub fn at(kept: Value) -> Watched {
        Watched(
            kept.as_handle::<{ tag::STATE }, _>()
                .expect("the targets of an observer"),
        )
    }

    pub fn value(self) -> Value {
        Value::handle::<{ tag::STATE }, _>(self.0)
    }

    pub fn is_empty(self, mem: &Mem) -> bool {
        mem.get(self.0).count() == 0
    }

    pub fn has(self, mem: &Mem, target: Value) -> bool {
        Map::find(None, mem, self.0, target).is_some()
    }

    pub fn get(self, mem: &Mem, target: Value) -> Option<Value> {
        Map::get(None, mem, self.0, target).map(|of| of.value)
    }

    /// The rows.
    pub fn all(self, mem: &Mem) -> Vec<Value> {
        let all = 0..mem.get(self.0).end();
        all.filter_map(|at| Map::entry(mem, self.0, at).map(|of| of.value))
            .collect()
    }

    /// Adds a target that is not among them.
    pub fn add(self, mem: &mut Mem, target: Value, row: Value) {
        Map::add(None, mem, self.0, target, row, Value::HOLE);
    }

    /// Whether it was there.
    pub fn remove(self, mem: &mut Mem, target: Value) -> bool {
        let at = Map::find(None, mem, self.0, target);
        at.map(|at| Map::remove(None, mem, self.0, at)).is_some()
    }

    pub fn clear(self, mem: &mut Mem) {
        Map::clear(mem, self.0);
    }
}

/// The number of a new observer, by which those of a window have their turns: the order they were made in.
pub fn number(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Value {
    let r = rendering::of(interpreter, mem);
    let made = &mut mem.edit(r).observers;
    *made += 1.0;
    Value::number(*made)
}

/// The observers of a window that watch something.
pub fn observers(mem: &Mem, all: Ref<Map>) -> Vec<Value> {
    let Some(all) = all.some() else {
        return Vec::new();
    };
    let entries = (0..mem.get(all).end()).filter_map(|at| Map::entry(mem, all, at));
    let mut entries: Vec<(Option<u64>, Value)> = entries
        .map(|of| (of.value.as_number().map(|number| number as u64), of.key))
        .collect();
    entries.sort_by_key(|(number, _)| *number);
    entries.into_iter().map(|(_, observer)| observer).collect()
}

pub fn has_any(mem: &Mem, all: Ref<Map>) -> bool {
    all.some().is_some_and(|all| mem.get(all).count() > 0)
}

/// Has an observer of this number among these or not, as it watches something, and answers them.
pub fn note(
    mem: &mut Mem,
    all: Ref<Map>,
    (observer, number): (Value, Value),
    watches: bool,
) -> Ref<Map> {
    let all = all.some().unwrap_or_else(|| Map::new(mem));
    match (Map::find(None, mem, all, observer), watches) {
        (None, true) => _ = Map::add(None, mem, all, observer, number, Value::HOLE),
        (Some(at), false) => Map::remove(None, mem, all, at),
        _ => {}
    }
    all
}

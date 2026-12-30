//! What the looks for places in a document found on their ways from the root while nothing in it moves. An element's place is that of the one
//! around it and a step more, so a look goes no further out than to the nearest one that is known.

use crate::fragment::{FragmentId, Point};
use crate::place::{Area, Stage, Within};
use crate::store::BoxId;
use renderer_base::hash::Seeded;
use renderer_dom::node::Node;
use renderer_heap::Ref;
use std::cell::RefCell;
use std::collections::HashMap;

/// A box on the way from the root.
#[derive(Clone, Copy)]
pub(crate) struct Stand {
    pub id: BoxId,
    pub fragment: FragmentId,
    pub at: Point,
    /// As in `place::Own`.
    pub around: Area,
    pub by: Point,
    pub stuck: Point,
    /// What it is in.
    pub within: Within,
    /// The transforms around it, of which this is the innermost.
    pub stages: Option<u32>,
}

/// A box that a way goes through, with its element and the number of the next one in it.
#[derive(Clone, Copy)]
pub(crate) struct Passed {
    pub stand: Stand,
    pub of: Ref<Node>,
    pub kid: u32,
    /// The transforms around that next one.
    pub inner: Option<u32>,
    /// What was passed before.
    pub before: Option<u32>,
}

/// The box of an element, and the last one that the way to it went through.
#[derive(Clone, Copy)]
pub(crate) struct Stood {
    pub stand: Stand,
    pub path: Option<u32>,
}

/// It is of one picture: the same boxes, scrolled as far, with the same transforms and from the same corner.
#[derive(Default)]
pub struct Known(RefCell<All>);

#[derive(Default)]
struct All {
    /// The corner that the places are from, and whether they are at rest.
    of: Option<(Point, bool)>,
    stood: HashMap<Ref<Node>, Stood, Seeded>,
    passed: Vec<Passed>,
    stages: Vec<(Stage, Option<u32>)>,
}

impl Known {
    /// Asked at the beginning of each look.
    pub(crate) fn is_of(&self, base: Point, is_resting: bool) {
        let known = *self.0.borrow_mut().of.get_or_insert((base, is_resting));
        debug_assert!(
            known == (base, is_resting),
            "places are remembered of another picture"
        );
    }

    /// The box of an element, if a look came by it that no columns are around.
    pub(crate) fn stood(&self, of: Ref<Node>) -> Option<Stood> {
        self.0.borrow().stood.get(&of).copied()
    }

    pub(crate) fn stands(&self, of: Ref<Node>, stood: Stood) {
        self.0.borrow_mut().stood.insert(of, stood);
    }

    pub(crate) fn passed(&self, at: u32) -> Passed {
        self.0.borrow().passed[at as usize]
    }

    pub(crate) fn passes(&self, new: Passed) -> u32 {
        let passed = &mut self.0.borrow_mut().passed;
        passed.push(new);
        passed.len() as u32 - 1
    }

    /// A transform in those that end with the one of this number.
    pub(crate) fn stage(&self, new: Stage, around: Option<u32>) -> u32 {
        let stages = &mut self.0.borrow_mut().stages;
        stages.push((new, around));
        stages.len() as u32 - 1
    }

    /// The transform of this number, without those around it.
    pub(crate) fn last_of(&self, at: u32) -> Stage {
        self.0.borrow().stages[at as usize].0
    }

    /// From the outermost on.
    pub(crate) fn stages(&self, last: Option<u32>) -> Vec<Stage> {
        let all = &self.0.borrow().stages;
        let mut next = last;
        let around = std::iter::from_fn(|| {
            let (stage, before) = all[next? as usize];
            next = before;
            Some(stage)
        });
        let mut stages: Vec<Stage> = around.collect();
        stages.reverse();
        stages
    }
}

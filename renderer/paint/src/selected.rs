//! css-pseudo-4 §3 Highlight Pseudo-elements: what of a page is selected, and in which colours that is drawn.
//!
//! Residual. Not covered: the line below and above an image that is selected, whose own place alone is tinted; and what is selected in a page
//! that has not the focus of the person, which Chrome has in grey. The next diffs build: the boxes of a line where its texts are painted; and
//! whether the window has the focus. Absence shows as: a gap in the ground of a selected line beside an image.

use crate::style::Color;
use renderer_base::hash::Seeded;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::tree::Inline;
use std::collections::HashMap;
use std::sync::Arc;

/// The colours of what is selected: behind it, and of its text where that has another than by itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Highlight {
    pub ground: Option<Color>,
    pub ink: Option<Color>,
}

impl Highlight {
    /// Where the page says nothing of it: the system colours `Highlight` and `HighlightText`.
    pub const DEFAULT: Highlight = Highlight {
        ground: Some([0, 65, 198, 204]),
        ink: Some([255; 4]),
    };
}

/// A part of the text of some lines.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Chosen {
    /// From this unit of the lines to before the other.
    pub units: [u32; 2],
    /// It is the last of its block, and what is behind that is selected as well.
    pub goes_on: bool,
    pub highlight: Highlight,
}

/// Those of some lines, in their order.
pub type InLines = Arc<Vec<Chosen>>;

/// What of a page is selected.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Selected {
    texts: HashMap<usize, InLines, Seeded>,
    /// The elements that show something of their own.
    boxes: HashMap<Ref<Node>, Highlight, Seeded>,
}

/// Some lines or elements, each a bit of these that others may have too.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Marks([u64; 4]);

impl Marks {
    fn of(number: u64) -> Marks {
        let hash = number.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
        let mut all = [0; 4];
        all[hash as usize / 64] = 1 << (hash % 64);
        Marks(all)
    }

    pub fn lines(inline: &Inline) -> Marks {
        Marks::of(number(inline) as u64)
    }

    pub fn element(r: Ref<Node>) -> Marks {
        Marks::of(r.number())
    }

    pub fn add(&mut self, more: Marks) {
        for (own, more) in self.0.iter_mut().zip(more.0) {
            *own |= more;
        }
    }

    pub fn meets(self, other: Marks) -> bool {
        self.0
            .iter()
            .zip(other.0)
            .any(|(own, other)| own & other != 0)
    }
}

fn number(inline: &Inline) -> usize {
    std::ptr::from_ref(inline).addr()
}

impl Selected {
    pub fn text(&mut self, inline: &Inline, chosen: Chosen) {
        let all = self.texts.entry(number(inline)).or_default();
        Arc::make_mut(all).push(chosen);
    }

    pub fn element(&mut self, r: Ref<Node>, highlight: Highlight) {
        self.boxes.insert(r, highlight);
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.boxes.is_empty()
    }

    pub fn of_lines(&self, inline: &Inline) -> Option<InLines> {
        self.texts.get(&number(inline)).cloned()
    }

    pub fn of_element(&self, r: Ref<Node>) -> Option<Highlight> {
        self.boxes.get(&r).copied()
    }

    /// Which lines and elements are not selected as they are in the other.
    fn differs(&self, other: &Selected) -> Marks {
        let mut marks = Marks::default();
        for (one, two) in [(self, other), (other, self)] {
            let texts = one.texts.iter();
            for (number, _) in texts.filter(|(of, own)| two.texts.get(of) != Some(own)) {
                marks.add(Marks::of(*number as u64));
            }
            let boxes = one.boxes.iter();
            for (r, _) in boxes.filter(|(r, own)| two.boxes.get(r) != Some(own)) {
                marks.add(Marks::element(*r));
            }
        }
        marks
    }
}

/// The selection that a picture is painted with, or none, and how others differ from it.
#[derive(Default)]
pub(crate) struct Compared {
    now: Option<Arc<Selected>>,
    others: Vec<(Option<Arc<Selected>>, Marks)>,
}

impl Compared {
    pub fn new(now: Option<Arc<Selected>>) -> Compared {
        Compared {
            now,
            others: Vec::new(),
        }
    }

    pub fn now(&self) -> &Option<Arc<Selected>> {
        &self.now
    }

    /// What is selected otherwise than it was.
    pub fn since(&mut self, was: &Option<Arc<Selected>>) -> Marks {
        let is_same = |a: &Option<Arc<Selected>>, b: &Option<Arc<Selected>>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if is_same(was, &self.now) {
            return Marks::default();
        }
        if let Some((_, marks)) = self.others.iter().find(|(of, _)| is_same(of, was)) {
            return *marks;
        }
        let nothing = Selected::default();
        let of = |of: &Option<Arc<Selected>>| of.as_deref().unwrap_or(&nothing).clone();
        let marks = of(was).differs(&of(&self.now));
        self.others.push((was.clone(), marks));
        marks
    }
}

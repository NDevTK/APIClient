//! css-pseudo-4 §3 Highlight Pseudo-elements: what of a page is selected, and in which colours that is drawn; and its caret.
//!
//! Residual. Not covered: what is selected in a page that has not the focus of the person, which Chrome has in grey. The next diff builds:
//! whether the window has the focus. Absence shows as: a selection that stays blue as the person goes to the address bar.

use crate::style::Color;
use renderer_base::hash::Seeded;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::fragment::Line;
use renderer_layout::place::Area;
use renderer_layout::tree::Inline;
use std::collections::HashMap;
use std::sync::Arc;

/// The colours of what is selected: behind it, and of its text where that has another than by itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Highlight {
    pub ground: Option<Color>,
    pub ink: Option<Color>,
    /// The ground is as high as the letters, and not as their line.
    pub is_low: bool,
    /// So many CSS pixels of a line below the letters, in their ink.
    pub line: u8,
}

impl Highlight {
    /// Where the page says nothing of it: the system colours `Highlight` and `HighlightText`.
    pub const DEFAULT: Highlight = Highlight {
        ground: Some([0, 65, 198, 204]),
        ink: Some([255; 4]),
        is_low: false,
        line: 0,
    };

    /// Of the words that a person looks for: each of their places, and the one that they are at. Chrome 159's, whatever is below.
    pub const FOUND: Highlight = Highlight {
        ground: Some([255, 255, 0, 255]),
        ink: Some([0, 0, 0, 255]),
        is_low: true,
        line: 0,
    };
    pub const FOUND_NOW: Highlight = Highlight {
        ground: Some([255, 150, 50, 255]),
        ink: Some([0, 0, 0, 255]),
        is_low: true,
        line: 0,
    };

    /// Of a text that an input method has under way, and the part of that which it is at.
    pub const COMPOSED: Highlight = Highlight {
        ground: None,
        ink: None,
        is_low: true,
        line: 1,
    };
    pub const COMPOSED_NOW: Highlight = Highlight {
        line: 2,
        ..Highlight::COMPOSED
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

/// In which box a caret is drawn: one with lines, by those and the first of their units that it has, or that of an element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Lines(usize, u32),
    Box(Ref<Node>),
}

impl Place {
    /// None for a box without lines.
    pub fn lines(inline: &Inline, lines: &[Line]) -> Option<Place> {
        Some(Place::Lines(number(inline), lines.first()?.unit))
    }

    fn marks(self) -> Marks {
        match self {
            Place::Lines(number, _) => Marks::of(number as u64),
            Place::Box(r) => Marks::element(r),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Caret {
    pub place: Place,
    /// From the corner of that box.
    pub area: Area,
    pub color: Color,
    /// `caret-animation` leaves it that.
    pub blinks: bool,
}

/// What of a page is selected, or found: what is drawn over with the colours of a highlight.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Selected {
    texts: HashMap<usize, InLines, Seeded>,
    /// What is found, below that.
    found: HashMap<usize, InLines, Seeded>,
    /// The elements that show something of their own.
    boxes: HashMap<Ref<Node>, Highlight, Seeded>,
    pub caret: Option<Caret>,
    /// Where the next text goes that the person writes, for the window of an input method: nothing is drawn there.
    pub writes: Option<Caret>,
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

    /// Behind all that was found in these lines before.
    pub fn found(&mut self, inline: &Inline, chosen: Chosen) {
        let all = self.found.entry(number(inline)).or_default();
        Arc::make_mut(all).push(chosen);
    }

    pub fn element(&mut self, r: Ref<Node>, highlight: Highlight) {
        self.boxes.insert(r, highlight);
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
            && self.boxes.is_empty()
            && self.found.is_empty()
            && self.caret.is_none()
            && self.writes.is_none()
    }

    /// What is found in some lines, and then what is selected there.
    pub fn of_lines(&self, inline: &Inline) -> [Option<InLines>; 2] {
        [&self.found, &self.texts].map(|of| of.get(&number(inline)).cloned())
    }

    pub fn of_element(&self, r: Ref<Node>) -> Option<Highlight> {
        self.boxes.get(&r).copied()
    }

    /// Which lines and elements are not selected as they are in the other.
    fn differs(&self, other: &Selected) -> Marks {
        let mut marks = Marks::default();
        for [own, other] in [[self.caret, other.caret], [self.writes, other.writes]] {
            let carets = own.iter().chain(&other).filter(|_| own != other);
            carets.for_each(|caret| marks.add(caret.place.marks()));
        }
        for (one, two) in [(self, other), (other, self)] {
            for (own, other) in [(&one.texts, &two.texts), (&one.found, &two.found)] {
                for (number, _) in own.iter().filter(|(of, own)| other.get(of) != Some(own)) {
                    marks.add(Marks::of(*number as u64));
                }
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

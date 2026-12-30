//! The items of a list, in parts that lists share: a part of a page that is as before is the same part of the next list, and to have it again,
//! to compare it and to see that it is beside a tile costs once for all of it. PaintChunk is Blink's name of one.

use super::{Elsewhere, Item, List, Node, Paint};
use crate::image::Source;
use crate::matrix::Matrix;
use crate::path::Rect;
use crate::repeat::Motif;
use std::ops::Deref;
use std::sync::Arc;

/// A transform, a clip and a group of a list.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Place {
    pub transform: Node,
    pub clip: Node,
    pub group: Node,
}

/// Items one behind the other in one place.
#[derive(Clone, Debug)]
pub struct Run {
    pub place: Place,
    pub part: Arc<Part>,
}

impl PartialEq for Run {
    fn eq(&self, other: &Run) -> bool {
        self.place == other.place && self.is_drawn_as(other)
    }
}

impl Run {
    /// Whether the items are the same, wherever they are.
    pub fn is_drawn_as(&self, other: &Run) -> bool {
        Arc::ptr_eq(&self.part, &other.part) || self.part == other.part
    }
}

/// Items, without the place that they are in.
#[derive(Clone, Default, Debug)]
pub struct Part {
    items: Vec<Item>,
    /// The rectangle around each, or none where it is not known.
    bounds: Vec<Option<Rect>>,
    around: Option<Rect>,
    names: Names,
}

/// Whether something in it is drawn from what is not in it.
#[derive(Clone, Copy, Default, Debug)]
struct Names {
    images: bool,
    swatches: bool,
}

impl PartialEq for Part {
    fn eq(&self, other: &Part) -> bool {
        self.items == other.items
    }
}

impl Deref for Part {
    type Target = [Item];

    fn deref(&self) -> &[Item] {
        &self.items
    }
}

impl Part {
    fn push(&mut self, item: Item) {
        let own = item.shape.bounds();
        self.around = match self.items.is_empty() {
            true => own,
            false => self.around.zip(own).map(|(all, own)| all.with(own)),
        };
        let named = |of: &Source| matches!(of, Source::Named(_));
        self.names.images |= match &item.paint {
            Paint::Image(of) => named(&of.image),
            Paint::Repeated(of) => matches!(&of.motif, Motif::Image(of) if named(&of.image)),
            _ => false,
        };
        self.names.swatches |= matches!(item.paint, Paint::Pattern(_));
        self.bounds.push(own);
        self.items.push(item);
    }

    /// The rectangle around one of its items on the screen, or none where it is not known.
    pub(super) fn bounds(&self, item: usize, matrix: &Matrix) -> Option<Rect> {
        self.bounds[item].map(|own| matrix.bounds(own))
    }

    /// That around all.
    pub(super) fn around(&self, matrix: &Matrix) -> Option<Rect> {
        self.around.map(|own| matrix.bounds(own))
    }

    /// Whether an image is among what it draws whose pixels it has not.
    pub fn names_images(&self) -> bool {
        self.names.images
    }

    /// The picture that it is the place of, which no other item is in one part with.
    pub fn shows(&self) -> Option<Elsewhere> {
        match self.items.first()?.paint {
            Paint::Place(of) => Some(of),
            _ => None,
        }
    }

    pub fn names_swatches(&self) -> bool {
        self.names.swatches
    }

    /// The same with each item as `to` leaves it.
    pub fn changed(&self, to: impl FnMut(&mut Item)) -> Part {
        let mut items = self.items.clone();
        items.iter_mut().for_each(to);
        items.into_iter().collect()
    }
}

impl FromIterator<Item> for Part {
    fn from_iter<I: IntoIterator<Item = Item>>(all: I) -> Part {
        let mut part = Part::default();
        all.into_iter().for_each(|item| part.push(item));
        part
    }
}

impl List {
    /// Puts an item behind all others, into the last run where that is of the same place and of this list alone. The place of another picture is
    /// a run by itself.
    pub fn put(&mut self, place: Place, item: Item) {
        let last = self.runs.last_mut().filter(|run| run.place == place);
        let is_alone = matches!(item.paint, Paint::Place(_));
        let last = last.filter(|run| !is_alone && run.part.shows().is_none());
        match last.and_then(|run| Arc::get_mut(&mut run.part)) {
            Some(part) => part.push(item),
            None => self.runs.push(Run {
                place,
                part: Arc::new(Part::from_iter([item])),
            }),
        }
    }

    /// All its items, each with its place.
    pub fn items(&self) -> impl Iterator<Item = (Place, &Item)> {
        let of = |run: &'_ Run| run.place;
        self.runs
            .iter()
            .flat_map(move |run| run.part.iter().map(move |item| (of(run), item)))
    }

    /// Has each item as `to` leaves it, with its place.
    pub fn change(&mut self, mut to: impl FnMut(&mut Place, &mut Item)) {
        for run in std::mem::take(&mut self.runs) {
            for item in run.part.iter() {
                let (mut place, mut item) = (run.place, item.clone());
                to(&mut place, &mut item);
                self.put(place, item);
            }
        }
    }
}

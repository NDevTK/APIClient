//! cssom-view-1 §5 "hit test": what a point of the window lies in, through the boxes of a page, the drawings among them, and the boxes that stand
//! in those.

use crate::boxes::{View, takes};
use crate::state::States;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::fragment::Point;
use renderer_layout::hit::{At, On, Places};
use renderer_layout::lines::Faces;
use renderer_layout::order::{self, Space, Unit};
use renderer_layout::place::Laid;
use renderer_layout::style::{BOTTOM, LEFT, RIGHT, TOP};
use renderer_svg::hit::{self, Drawing};
use renderer_svg::tree::Tree;
use renderer_svg::uses::Uses;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// What a document has for a pointer.
pub struct Hits {
    pub places: Places,
    drawings: Drawings,
    /// The boxes in each `foreignObject`.
    foreign: Mutex<HashMap<Ref<Node>, Arc<Places>, Seeded>>,
}

/// The drawings that a point was in, of any document of a thread, each looked through once as long as nothing in it changes.
#[derive(Clone, Default)]
pub struct Drawings(Kept<Looked>);

struct Looked {
    stamp: u64,
    size: [f32; 2],
    uses: Uses,
    drawing: Arc<Drawing>,
}

impl Drawings {
    /// Lets go of those that are another by now, or are of another document.
    fn sweep(&self, laid: Laid<'_>) {
        held(&self.0).retain(|r, looked| laid.boxes.stamp(*r) == looked.stamp);
    }

    fn get(
        &self,
        laid: Laid<'_>,
        of: Ref<Node>,
        size: [f32; 2],
        make: impl FnOnce(Laid<'_>) -> Drawing,
    ) -> Arc<Drawing> {
        let stamp = laid.boxes.stamp(of);
        let mut kept = held(&self.0);
        if let Some(known) = kept.get(&of)
            && (known.stamp, known.size) == (stamp, size)
            && known.uses.stand(laid)
        {
            return known.drawing.clone();
        }
        let mut uses = Uses::default();
        let drawing = Arc::new(uses.of(laid, make));
        let looked = Looked {
            stamp,
            size,
            uses,
            drawing: drawing.clone(),
        };
        kept.insert(of, looked);
        drawing
    }
}

type Kept<T> = Arc<Mutex<HashMap<Ref<Node>, T, Seeded>>>;

fn held<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is to be looked at, the one on top last.
enum Look {
    At(At),
    /// The box of a `foreignObject` in that of an `svg`, with its corner, and the point in the space of that.
    Foreign(Unit, Ref<Node>, Point, [f64; 2]),
}

impl Hits {
    pub fn new(laid: Laid<'_>, drawings: Drawings) -> Hits {
        drawings.sweep(laid);
        Hits {
            places: Places::new(laid),
            drawings,
            foreign: Mutex::default(),
        }
    }

    /// The same boxes with other styles: what is in a drawing may have moved by these.
    pub fn of_others(&mut self, laid: Laid<'_>) {
        self.places.learn(laid);
        self.foreign = Mutex::default();
    }

    /// See `Places::follow`.
    pub fn follow(&mut self, laid: Laid<'_>) -> bool {
        let foreign = self
            .foreign
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        foreign.retain(|_, places| Arc::get_mut(places).is_some_and(|places| places.follow(laid)));
        self.places.follow(laid)
    }

    /// The elements in the box of an `svg`, and the point in its content box.
    fn drawing(
        &self,
        laid: Laid<'_>,
        (unit, point): (Unit, [f64; 2]),
        faces: &mut dyn Faces,
        work: &mut Work,
    ) -> (Arc<Drawing>, [f64; 2]) {
        let (border, fragment) = (unit.style(laid).border, unit.fragment(laid));
        let edge = |side: usize| border[side] + fragment.padding[side];
        let corner = [edge(LEFT), edge(TOP)];
        let less = [edge(LEFT) + edge(RIGHT), edge(TOP) + edge(BOTTOM)];
        let inner = [0, 1].map(|axis: usize| (fragment.size[axis] - less[axis]).or_zero().float());
        let of = unit.shown(laid).of;
        let drawing = self.drawings.get(laid, of, inner, |laid| {
            Drawing::new(&Tree { laid }, of, inner, faces)
        });
        // Each path pays for it that asks, whether or not this thread had it already.
        work.charge(drawing.work);
        let own = [0, 1].map(|axis: usize| point[axis] - (unit.at[axis] + corner[axis]).pixels());
        (drawing, own)
    }

    /// The boxes of a `foreignObject`.
    fn foreign(
        &self,
        laid: Laid<'_>,
        (around, of, corner): (Unit, Ref<Node>, Point),
        work: &mut Work,
    ) -> Option<Arc<Places>> {
        let mut kept = held(&self.foreign);
        if let Some(known) = kept.get(&of) {
            work.charge(known.work());
            return Some(known.clone());
        }
        let unit = order::drawn(laid, around, of, (corner, Space::default(), None))?;
        let places = Arc::new(Places::within(laid, unit));
        work.charge(places.work());
        kept.insert(of, places.clone());
        Some(places)
    }
}

impl View<'_> {
    /// What a point of the window lies in, the one on top first, of what takes a pointer. An element may come more than once.
    pub fn at_point<'b>(
        &'b self,
        hits: &'b Hits,
        point: [f64; 2],
        faces: &'b mut dyn Faces,
        work: &'b mut Work,
    ) -> impl Iterator<Item = At> + 'b {
        let laid = self.laid();
        let states = States {
            store: laid.store,
            mem: laid.mem,
        };
        let is_taken = move |r: Ref<Node>, style: &Style| takes(style) && !states.is_inert(r);
        let looks = move |places: &Places, point: [f64; 2], work: &mut Work| -> Vec<Look> {
            let all = places.at(laid, point, is_taken, work).map(Look::At);
            let mut all: Vec<Look> = all.collect();
            all.reverse();
            all
        };
        let mut open = looks(&hits.places, self.on_page(point), work);
        std::iter::from_fn(move || {
            loop {
                match open.pop()? {
                    Look::At(At {
                        on: On::Drawing(unit, point),
                        ..
                    }) => {
                        let (drawing, own) = hits.drawing(laid, (unit, point), faces, work);
                        let found = drawing.at(own).filter(|hit| !states.is_inert(hit.of));
                        let start = open.len();
                        open.extend(found.map(|hit| match hit.on {
                            hit::On::Foreign(at, point) => Look::Foreign(unit, hit.of, at, point),
                            on => Look::At(At {
                                element: hit.of,
                                part: 0,
                                on: match on {
                                    hit::On::Letters => On::Text,
                                    _ => On::Inline,
                                },
                            }),
                        }));
                        open[start..].reverse();
                    }
                    Look::At(at) => return Some(at),
                    Look::Foreign(around, of, corner, point) => {
                        if let Some(places) = hits.foreign(laid, (around, of, corner), work) {
                            open.extend(looks(&places, point, work));
                        }
                    }
                }
            }
        })
    }
}

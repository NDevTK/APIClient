//! What was painted of the parts of a page, each found again by all that it was painted from: its own box, the lines of a box between two
//! boxes in them, and a drawing. `Key` and `Kept::stands` say what makes a part stale, and nothing else does. A build with asserts paints
//! each part anew all the same and compares the two, so a cause that is forgotten there ends a test.
//!
//! Residual. Not covered: a drawing with a pattern or with a `foreignObject`, a box with a scroll bar or with a background that is fixed, and
//! a part that is as before in another place of the page, each of which is painted anew; and the walk over the boxes, which goes over all of
//! them. The next diff builds: the parts of a stacking context as one, by the stamp of its element. Absence shows as: a page of very many
//! boxes whose frames cost more the more it has, though little of it changes.

use crate::paint::{Drawing, Has, Held, In, OWN, Page};
use raster::filter::{Backdrop, Filters};
use raster::list::{Clip, Group, Node, Place, Run, Transform};
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_dom::Node as Dom;
use renderer_heap::Ref;
use renderer_layout::fields::Look;
use renderer_layout::fragment::{Fragment, Point};
use renderer_layout::order::{Found, Lines, Unit};
use renderer_layout::place::Laid;
use renderer_layout::store::BoxId;
use renderer_layout::tree::ShownId;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Is the same as another where it is the very same value, which stays as long as this does.
struct Same<T>(Arc<T>);

impl<T> PartialEq for Same<T> {
    fn eq(&self, other: &Same<T>) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Eq for Same<T> {}

impl<T> Hash for Same<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

/// What a part is painted from.
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct Key {
    /// By the fragment the number of the box is one of the same store.
    fragment: Same<Fragment>,
    of: BoxId,
    at: Point,
    by: By,
    /// Which of the transform, the clip and the group that it is in are none.
    is_none: [bool; 3],
}

#[derive(PartialEq, Eq, Hash)]
enum By {
    /// A box itself, with the style of the element that an anonymous one is made for.
    Block {
        style: Same<Style>,
        is_anonymous: bool,
        /// Its background is the page's, or is painted with what was drawn on it.
        is_canvas: bool,
        is_drawn_on: bool,
    },
    /// Pieces of its lines, from this one on.
    Text {
        shown: ShownId,
        stamp: u64,
        part: Option<u32>,
        from: [usize; 2],
        /// The boxes around it whose decorations go on in it.
        decorated: Vec<Same<Style>>,
        caret: Option<u32>,
    },
    Drawing {
        shown: ShownId,
        stamp: u64,
    },
}

impl Key {
    fn new(laid: Laid<'_>, unit: Unit, by: By) -> Key {
        let Unit { space, clip, .. } = unit;
        Key {
            fragment: Same(laid.layouter.get(unit.fragment).clone()),
            of: unit.of,
            at: unit.at,
            by,
            is_none: [space.transform, clip, space.group].map(|of| of.is_none()),
        }
    }

    pub fn block(page: Page<'_>, unit: Unit, is_canvas: bool) -> Option<Key> {
        let laid = page.laid;
        let style = laid.boxes.around(unit.shown).style.as_ref()?;
        let shown = unit.shown(laid);
        let by = By::Block {
            style: Same(style.clone()),
            is_anonymous: shown.style.is_none(),
            is_canvas,
            is_drawn_on: matches!(page.canvases.get(&shown.of), Some(Some(_))),
        };
        Some(Key::new(laid, unit, by))
    }

    pub fn text(page: Page<'_>, found: &Found, own: &Lines, from: [usize; 2]) -> Key {
        let (laid, unit) = (page.laid, own.unit);
        let of = |at: u32| found.decorations[at as usize];
        let around = std::iter::successors(unit.decoration, |at| of(*at).parent);
        let decorated = around.map(|at| {
            let style = laid.boxes.shown(of(at).shown).style.as_ref();
            Same(style.expect("a box with a decoration has a style").clone())
        });
        let element = unit.shown(laid).of;
        let by = By::Text {
            shown: unit.shown,
            stamp: laid.boxes.stamp(element),
            part: unit.part.map(|part| part.number()),
            from,
            decorated: decorated.collect(),
            caret: page
                .caret
                .filter(|caret| caret.of == element)
                .map(|caret| caret.at),
        };
        Key::new(laid, unit, by)
    }

    pub fn drawing(laid: Laid<'_>, (unit, clip): (Unit, Option<u32>)) -> Key {
        let by = By::Drawing {
            shown: unit.shown,
            stamp: laid.boxes.stamp(unit.shown(laid).of),
        };
        Key::new(laid, Unit { clip, ..unit }, by)
    }
}

/// An element that a drawing named: from where, by what id, and what that was with its stamp.
pub(crate) type Use = (Ref<Dom>, String, Option<(Ref<Dom>, u64)>);

/// What a part has beside its key that it was painted from.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Beside {
    /// What the element is drawn as, where that was asked.
    pub look: Option<Option<Look>>,
    /// Where its styles name images: see `Page::pictured`.
    pub pictured: Option<u32>,
    /// What a drawing uses that may be outside of it.
    pub uses: Vec<Use>,
}

impl Beside {
    /// Whether all of it is so still.
    fn stands(&self, page: Page<'_>, unit: Unit) -> bool {
        let laid = page.laid;
        // Each is named from the drawing or from what is before it here.
        let is_same = |(from, id, was): &Use| {
            let now = (laid.named)(*from, id).map(|r| (r, laid.boxes.stamp(r)));
            now == *was
        };
        self.pictured.is_none_or(|was| was == page.pictured)
            && (self
                .look
                .is_none_or(|was| was == (page.look)(unit.shown(laid).of)))
            && self.uses.iter().all(is_same)
    }
}

/// What was painted. A node of the list stands for that of its place, or is one of its own, by the number among these.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    runs: Vec<Run>,
    transforms: Vec<Transform>,
    clips: Vec<Clip>,
    groups: Vec<(Group, Held)>,
    /// What the group around it has of it.
    has: Has,
    has_text: bool,
    gaps: Vec<&'static str>,
}

/// The node of the place.
const PLACE: u32 = u32::MAX;

struct Kept {
    beside: Beside,
    made: Made,
}

/// Those of a page and its frames, from one picture to the next.
#[derive(Default)]
pub struct Parts {
    now: HashMap<Key, Arc<Kept>, Seeded>,
    /// Those of the last picture that this one has not had yet.
    before: HashMap<Key, Arc<Kept>, Seeded>,
}

impl Parts {
    /// The picture is whole: what it has not is let go.
    pub fn turn(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    fn get(&mut self, key: &Key, is_same: impl Fn(&Beside) -> bool) -> Option<Arc<Kept>> {
        if !self.now.contains_key(key) {
            let (key, own) = self.before.remove_entry(key)?;
            self.now.insert(key, own);
        }
        let own = self.now.get(key).filter(|own| is_same(&own.beside));
        own.cloned()
    }
}

/// A part that is being painted.
pub(crate) struct Recording {
    key: Key,
    /// How it was painted before, where that should be the same.
    expected: Option<Arc<Kept>>,
    place: In,
    starts: [usize; 4],
    beside: Beside,
    /// How many parts in it are being painted.
    within: usize,
    /// None of what was read is unknown to `Key` and `Beside`.
    is_whole: bool,
    /// What of the picture so far was put aside.
    has: Option<Has>,
    has_text: bool,
    gaps: std::collections::BTreeSet<&'static str>,
}

impl Has {
    /// With what comes behind it.
    fn and(self, more: Has) -> Has {
        match (self, more) {
            (own, Has::Nothing) => own,
            (Has::Nothing, more) => more,
            _ => Has::More,
        }
    }

    fn moved(self, by: impl Fn(usize) -> usize) -> Has {
        match self {
            Has::Item(run, item) => Has::Item(by(run), item),
            other => other,
        }
    }
}

/// Has the nodes of a group be others.
fn group_with(mut of: Group, to: &impl Fn(Node, usize) -> Node) -> Group {
    (of.parent, of.clip) = (to(of.parent, 2), to(of.clip, 1));
    let filters = of.filters.as_deref_mut();
    let backdrop = of.backdrop.as_deref_mut();
    let backdrop = backdrop.map(|Backdrop { filters, .. }| filters);
    for Filters { transform, .. } in filters.into_iter().chain(backdrop) {
        *transform = to(*transform, 0);
    }
    of
}

fn place_with(of: Place, to: &impl Fn(Node, usize) -> Node) -> Place {
    Place {
        transform: to(of.transform, 0),
        clip: to(of.clip, 1),
        group: to(of.group, 2),
    }
}

fn nodes((space, clip): In) -> [Node; 3] {
    [space.transform, clip, space.group]
}

impl Made {
    /// `to`: each node, and whether it is a transform, a clip or a group.
    fn with(self, to: &impl Fn(Node, usize) -> Node) -> Made {
        let transforms = self.transforms.into_iter().map(|of| Transform {
            parent: to(of.parent, 0),
            ..of
        });
        let clips = self.clips.into_iter().map(|of| Clip {
            parent: to(of.parent, 1),
            transform: to(of.transform, 0),
            ..of
        });
        let groups = self.groups.into_iter().map(|(of, held)| {
            let (space, clip) = &mut { held.place };
            let [transform, own, group] = nodes((*space, *clip));
            (space.transform, *clip) = (to(transform, 0), to(own, 1));
            space.group = to(group, 2);
            let place = (*space, *clip);
            (group_with(of, to), Held { place, ..held })
        });
        let runs = self.runs.into_iter().map(|of| Run {
            place: place_with(of.place, to),
            ..of
        });
        Made {
            transforms: transforms.collect(),
            clips: clips.collect(),
            groups: groups.collect(),
            runs: runs.collect(),
            ..self
        }
    }
}

impl Drawing {
    fn counts(&self) -> [usize; 4] {
        let list = &self.painted.list;
        [
            self.transforms.len(),
            self.clips.len(),
            list.groups.len(),
            list.runs.len(),
        ]
    }

    /// Puts a part there as it was painted before, if it was, and else begins to note what is painted from now on in this place. Whether it
    /// is there. A part in another one is of that.
    pub(crate) fn has_part(&mut self, page: Page<'_>, unit: Unit, place: In, key: Key) -> bool {
        if let Some(around) = &mut self.recording {
            around.within += 1;
            return false;
        }
        // The pieces of a text say one by one how far a filter around them reaches.
        if matches!(key.by, By::Text { .. }) && self.is_reached() {
            return false;
        }
        let known = self.parts.get(&key, |beside| beside.stands(page, unit));
        let is_checked = cfg!(debug_assertions);
        if let Some(kept) = known.as_ref().filter(|_| !is_checked) {
            self.put_part(&kept.made, place);
            return true;
        }
        self.seal();
        let group = self.drawn(place.0.group);
        let has = group.map(|at| std::mem::replace(&mut self.held[at as usize].has, Has::Nothing));
        self.recording = Some(Recording {
            key,
            expected: known,
            place,
            starts: self.counts(),
            beside: Beside::default(),
            within: 0,
            is_whole: true,
            has,
            has_text: std::mem::take(&mut self.has_text),
            gaps: std::mem::take(&mut self.painted.gaps),
        });
        false
    }

    /// What is painted now goes by this as well, which may be another in the next picture.
    pub(crate) fn part_goes_by(&mut self, more: impl FnOnce(&mut Beside)) {
        if let Some(own) = &mut self.recording {
            more(&mut own.beside);
        }
    }

    /// It goes by something that no part says.
    pub(crate) fn part_is_not_kept(&mut self) {
        if let Some(own) = &mut self.recording {
            own.is_whole = false;
        }
    }

    /// All of the part was painted.
    pub(crate) fn ends_part(&mut self) {
        if let Some(around) = self.recording.as_mut().filter(|own| own.within > 0) {
            around.within -= 1;
            return;
        }
        let Some(own) = self.recording.take() else {
            return;
        };
        let Recording {
            key,
            expected,
            place,
            starts,
            beside,
            is_whole,
            has,
            has_text,
            gaps,
            ..
        } = own;
        self.seal();
        let [transforms, clips, groups, runs] = starts;
        let around = self.drawn(place.0.group).map(|at| at as usize);
        let made = is_whole.then(|| {
            let base = nodes(place);
            let to = |of: Node, kind: usize| {
                let own = match (of, kind) {
                    (None, _) => return None,
                    _ if of == base[kind] => return Some(PLACE),
                    (Some(at), 2) => at,
                    (Some(at), _) => {
                        debug_assert!(at & OWN != 0, "it is of the part or of its place");
                        at & !OWN
                    }
                };
                let own = (own as usize).checked_sub(starts[kind]);
                Some(own.expect("a node of the part begins with it") as u32)
            };
            let list = &self.painted.list;
            let less = |held: &Held| Held {
                has: held.has.moved(|run| run - runs),
                ..held.clone()
            };
            let all = list.groups[groups..].iter().zip(&self.held[groups..]);
            let has = around.map_or(Has::Nothing, |at| self.held[at].has);
            Made {
                runs: list.runs[runs..].to_vec(),
                transforms: self.transforms[transforms..].to_vec(),
                clips: self.clips[clips..].to_vec(),
                groups: all.map(|(of, held)| (of.clone(), less(held))).collect(),
                has: has.moved(|run| run - runs),
                has_text: self.has_text,
                gaps: self.painted.gaps.iter().copied().collect(),
            }
            .with(&to)
        });
        let own = around.map(|at| self.held[at].has);
        if let Some((at, has)) = around.zip(has) {
            self.held[at].has = has;
        }
        let has_own_text = std::mem::replace(&mut self.has_text, has_text);
        let own_gaps = std::mem::replace(&mut self.painted.gaps, gaps);
        if let Some(was) = expected {
            debug_assert!(
                is_whole && was.beside == beside,
                "it goes by the same as before"
            );
            debug_assert!(
                made.as_ref() == Some(&was.made),
                "a kept part differs from one painted now: `Key` or `Beside` lacks something that it is painted from"
            );
            // Such a build has it from there, too.
            self.transforms.truncate(transforms);
            self.clips.truncate(clips);
            self.held.truncate(groups);
            self.painted.list.groups.truncate(groups);
            self.painted.list.runs.truncate(runs);
            self.put_part(&was.made, place);
            return;
        }
        if let Some((at, own)) = around.zip(own) {
            let held = &mut self.held[at];
            held.has = held.has.and(own);
        }
        self.has_text |= has_own_text;
        self.painted.gaps.extend(own_gaps);
        if let Some(made) = made {
            self.parts.now.insert(key, Arc::new(Kept { beside, made }));
        }
    }

    fn put_part(&mut self, made: &Made, place: In) {
        let starts = self.counts();
        let base = nodes(place);
        let to = |of: Node, kind: usize| {
            let at = match of? {
                PLACE => return base[kind],
                own => own + starts[kind] as u32,
            };
            Some(if kind == 2 { at } else { at | OWN })
        };
        let Made {
            runs,
            transforms,
            clips,
            groups,
            has,
            has_text,
            gaps,
        } = made.clone().with(&to);
        self.transforms.extend(transforms);
        self.clips.extend(clips);
        let more = |run: usize| run + starts[3];
        let has = has.moved(more);
        if let Some(around) = self.drawn(place.0.group) {
            let held = &mut self.held[around as usize];
            held.has = held.has.and(has);
        }
        let list = &mut self.painted.list;
        for (group, held) in groups {
            list.groups.push(group);
            self.held.push(Held {
                has: held.has.moved(more),
                ..held
            });
        }
        list.runs.extend(runs);
        self.has_text |= has_text;
        self.painted.gaps.extend(gaps);
    }
}

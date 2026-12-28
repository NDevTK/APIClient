//! What was painted of the parts of a page, each found again by all that it was painted from: a box itself, its lines between two boxes in
//! them, a drawing, and all boxes or all lines of a span of blocks. `Key` and `Beside` say what makes a part stale, and nothing else does.
//! A build with asserts paints each part anew all the same and compares the two, so a cause that is forgotten there ends a test.
//!
//! Residual. Not covered: a drawing with a pattern or with a `foreignObject`, a box with a scroll bar or with a background that is fixed, and
//! a part that is as before in another place of the page, each of which is painted anew; and a span with something in it that floats, is
//! positioned, is cut or stands in a line, whose boxes are gone over one by one. The next diff builds: spans with groups of their own.
//! Absence shows as: a page of very many such boxes whose frames cost more the more it has, though little of it changes.

use crate::paint::{Drawing, Has, Held, In, OWN, Page};
use crate::selected::{Compared, InLines, Marks, Selected};
use raster::filter::{Backdrop, Filters};
use raster::list::{Clip, Group, Node as At, Place, Run, Transform};
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::fields::{Drawn, Look};
use renderer_layout::fragment::{Fragment, Point};
use renderer_layout::order::{Found, Lines, Span, Spans, Unit};
use renderer_layout::place::Laid;
use renderer_layout::store::BoxId;
use renderer_layout::tree::ShownId;
use renderer_svg::uses::Uses;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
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
    by: By,
    /// Which of the transform, the clip and the group that it is in are none.
    is_none: [bool; 3],
}

/// A box by its fragment, by which the number of its content is one of the same store.
#[derive(PartialEq, Eq, Hash)]
struct Boxed {
    fragment: Same<Fragment>,
    of: BoxId,
    at: Point,
}

#[derive(PartialEq, Eq, Hash)]
enum By {
    /// A box itself, with the style of the element that an anonymous one is made for.
    Block {
        own: Boxed,
        /// Another element may have the very same box and style, and be drawn as something else.
        element: Ref<Node>,
        style: Same<Style>,
        is_anonymous: bool,
        /// Its background is the page's.
        is_canvas: bool,
    },
    /// Pieces of its lines, from this one on.
    Text {
        own: Boxed,
        shown: ShownId,
        stamp: u64,
        part: Option<u32>,
        from: [usize; 2],
        /// The boxes around it whose decorations go on in it.
        decorated: Vec<Same<Style>>,
        selected: [Option<InLines>; 2],
    },
    Drawing {
        own: Boxed,
        shown: ShownId,
        stamp: u64,
    },
    /// The boxes of a span, or their contents.
    Span {
        span: ThisSpan,
        is_contents: bool,
        decorated: Vec<Same<Style>>,
        /// The element whose background is the page's.
        canvas: Option<Ref<Node>>,
    },
}

/// Is the same as another where it is the very same span.
struct ThisSpan(Rc<Span>);

impl PartialEq for ThisSpan {
    fn eq(&self, other: &ThisSpan) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ThisSpan {}

impl Hash for ThisSpan {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.0).hash(state);
    }
}

/// The styles of the boxes whose decorations go on in what is in this one.
fn decorated(laid: Laid<'_>, found: &Found, from: Option<u32>) -> Vec<Same<Style>> {
    let of = |at: u32| found.decorations[at];
    let around = std::iter::successors(from, |at| of(*at).parent);
    let styles = around.map(|at| {
        let style = laid.boxes.shown(of(at).shown).style.as_ref();
        Same(style.expect("a box with a decoration has a style").clone())
    });
    styles.collect()
}

impl Key {
    fn new(by: By, place: In) -> Key {
        let is_none = nodes(place).map(|of| of.is_none());
        Key { by, is_none }
    }

    fn boxed(laid: Laid<'_>, unit: Unit) -> Boxed {
        Boxed {
            fragment: Same(laid.layouter.get(unit.fragment).clone()),
            of: unit.of,
            at: unit.at,
        }
    }

    pub fn block(page: Page<'_>, unit: Unit, is_canvas: bool) -> Option<Key> {
        let laid = page.laid;
        let style = laid.boxes.around(unit.shown).style.as_ref()?;
        let by = By::Block {
            own: Key::boxed(laid, unit),
            element: unit.shown(laid).of,
            style: Same(style.clone()),
            is_anonymous: unit.shown(laid).style.is_none(),
            is_canvas,
        };
        Some(Key::new(by, (unit.space, unit.clip)))
    }

    pub fn text(page: Page<'_>, found: &Found, own: &Lines, from: [usize; 2]) -> Key {
        let (laid, unit) = (page.laid, own.unit);
        let element = unit.shown(laid).of;
        let by = By::Text {
            own: Key::boxed(laid, unit),
            shown: unit.shown,
            stamp: laid.boxes.stamp(element),
            part: unit.part.map(|part| part.number()),
            from,
            decorated: decorated(laid, found, unit.decoration),
            selected: page.selected.map_or([None, None], |selected| {
                selected.of_lines(unit.inline(laid))
            }),
        };
        Key::new(by, (unit.space, unit.clip))
    }

    pub fn drawing(laid: Laid<'_>, (unit, clip): (Unit, Option<u32>)) -> Key {
        let by = By::Drawing {
            own: Key::boxed(laid, unit),
            shown: unit.shown,
            stamp: laid.boxes.stamp(unit.shown(laid).of),
        };
        Key::new(by, (unit.space, clip))
    }

    pub fn span(
        laid: Laid<'_>,
        found: &Found,
        (span, is_contents): (&Rc<Span>, bool),
        canvas: Option<Ref<Node>>,
    ) -> Key {
        let unit = span.unit;
        let by = By::Span {
            span: ThisSpan(span.clone()),
            is_contents,
            decorated: decorated(laid, found, unit.decoration),
            canvas,
        };
        Key::new(by, (unit.space, unit.clip))
    }
}

/// What a part has beside its key that it was painted from.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Beside {
    /// What the elements, or parts of them, are drawn as where that was asked.
    pub looks: Vec<(Ref<Node>, Option<Drawn>, Option<Look>)>,
    /// Where styles name images: see `Page::pictured`.
    pub pictured: Option<u32>,
    /// What drawings use that may be outside of them.
    pub uses: Uses,
    /// Which lines and elements it has, any of which may be selected otherwise than they were with this.
    pub marks: Marks,
    pub under: Under,
}

/// The selection that a part was painted with. Of what it has nothing differs by it from one that it is taken over with, so it tells no
/// two apart.
#[derive(Clone, Default)]
pub(crate) struct Under(Option<Arc<Selected>>);

impl PartialEq for Under {
    fn eq(&self, _: &Under) -> bool {
        true
    }
}

impl Beside {
    /// Whether all of it is so still.
    fn stands(&self, page: Page<'_>, compared: &mut Compared) -> bool {
        self.pictured.is_none_or(|was| was == page.pictured)
            && self
                .looks
                .iter()
                .all(|(of, part, was)| (page.look)(*of, *part) == *was)
            && self.uses.stand(page.laid)
            && !compared.since(&self.under.0).meets(self.marks)
    }

    /// Which of it is the same, for who finds that not all is.
    fn is_same(&self, other: &Beside) -> [bool; 4] {
        [
            self.looks == other.looks,
            self.pictured == other.pictured,
            self.uses == other.uses,
            self.marks == other.marks,
        ]
    }

    /// That of a part in it.
    fn has(&mut self, more: &Beside) {
        self.looks.extend(more.looks.iter().copied());
        self.pictured = self.pictured.or(more.pictured);
        self.uses.add(&more.uses);
        self.marks.add(more.marks);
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
    /// Those of the walks over the boxes.
    pub(crate) spans: Option<Spans>,
    /// Each with the last picture that had it.
    all: HashMap<Key, (Arc<Kept>, u32), Seeded>,
    picture: u32,
}

impl Parts {
    /// The picture is whole: what it has not is let go.
    pub fn turn(&mut self) {
        let own = self.picture;
        self.all.retain(|_, (_, last)| *last == own);
        self.picture = own.wrapping_add(1);
        self.spans.iter_mut().for_each(Spans::turn);
    }

    fn get(&mut self, key: &Key, mut is_same: impl FnMut(&Beside) -> bool) -> Option<Arc<Kept>> {
        let (own, last) = self.all.get_mut(key)?;
        is_same(&own.beside).then(|| {
            *last = self.picture;
            own.clone()
        })
    }

    fn put(&mut self, key: Key, own: Kept) {
        self.all.insert(key, (Arc::new(own), self.picture));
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
fn group_with(mut of: Group, to: &impl Fn(At, usize) -> At) -> Group {
    (of.parent, of.clip) = (to(of.parent, 2), to(of.clip, 1));
    let filters = of.filters.as_deref_mut();
    let backdrop = of.backdrop.as_deref_mut();
    let backdrop = backdrop.map(|Backdrop { filters, .. }| filters);
    for Filters { transform, .. } in filters.into_iter().chain(backdrop) {
        *transform = to(*transform, 0);
    }
    of
}

fn place_with(of: Place, to: &impl Fn(At, usize) -> At) -> Place {
    Place {
        transform: to(of.transform, 0),
        clip: to(of.clip, 1),
        group: to(of.group, 2),
    }
}

fn nodes((space, clip): In) -> [At; 3] {
    [space.transform, clip, space.group]
}

impl Made {
    /// `to`: each node, and whether it is a transform, a clip or a group.
    fn with(self, to: &impl Fn(At, usize) -> At) -> Made {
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

    /// Puts a part there as it was painted before, if it was, and else begins to note what is painted from now on in this place, up to
    /// `ends_part`. Whether it is there.
    pub(crate) fn has_part(&mut self, page: Page<'_>, place: In, key: Key) -> bool {
        // The pieces of a text say one by one how far a filter around them reaches, and so do blocks.
        if matches!(key.by, By::Text { .. } | By::Span { .. }) && self.is_reached() {
            self.recordings.push(None);
            return false;
        }
        let Drawing {
            parts, compared, ..
        } = self;
        let known = parts.get(&key, |beside| beside.stands(page, compared));
        let is_checked = cfg!(debug_assertions);
        if let Some(kept) = known.as_ref().filter(|_| !is_checked) {
            self.put_part(&kept.made, place);
            self.part_goes_by(|around| around.has(&kept.beside));
            return true;
        }
        self.seal();
        let group = self.drawn(place.0.group);
        let has = group.map(|at| std::mem::replace(&mut self.held[at as usize].has, Has::Nothing));
        self.recordings.push(Some(Recording {
            key,
            expected: known,
            place,
            starts: self.counts(),
            beside: Beside {
                under: Under(self.compared.now().clone()),
                ..Beside::default()
            },
            is_whole: true,
            has,
            has_text: std::mem::take(&mut self.has_text),
            gaps: std::mem::take(&mut self.painted.gaps),
        }));
        false
    }

    /// What is painted now goes by this as well, which may be another in the next picture.
    pub(crate) fn part_goes_by(&mut self, mut more: impl FnMut(&mut Beside)) {
        let all = self.recordings.iter_mut().flatten();
        all.for_each(|own| more(&mut own.beside));
    }

    /// It goes by something that no part says.
    pub(crate) fn part_is_not_kept(&mut self) {
        let all = self.recordings.iter_mut().flatten();
        all.for_each(|own| own.is_whole = false);
    }

    /// All of the part was painted.
    pub(crate) fn ends_part(&mut self) {
        let own = self.recordings.pop().expect("a part began");
        let Some(own) = own else {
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
        } = own;
        self.seal();
        let [transforms, clips, groups, runs] = starts;
        let around = self.drawn(place.0.group).map(|at| at as usize);
        let made = is_whole.then(|| {
            let base = nodes(place);
            let to = |of: At, kind: usize| {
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
                "it goes by the same as before: {is_whole}, {:?}",
                was.beside.is_same(&beside)
            );
            if made.as_ref() != Some(&was.made) {
                let (n, w) = (made.as_ref().unwrap(), &was.made);
                let first = |a: String, b: String| {
                    let at = a
                        .bytes()
                        .zip(b.bytes())
                        .position(|(x, y)| x != y)
                        .unwrap_or(a.len().min(b.len()));
                    let cut = |t: &str| {
                        t.chars()
                            .skip(at.saturating_sub(300))
                            .take(700)
                            .collect::<String>()
                    };
                    format!("NEW {} WAS {}", cut(&a), cut(&b))
                };
                renderer_base::zz::say(&format!(
                    "P differs runs {} transforms {} clips {} groups {} has {} text {} gaps {} | {}",
                    n.runs != w.runs,
                    n.transforms != w.transforms,
                    n.clips != w.clips,
                    n.groups != w.groups,
                    n.has != w.has,
                    n.has_text != w.has_text,
                    n.gaps != w.gaps,
                    first(format!("{:?}", n), format!("{:?}", w))
                ));
            }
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
            self.parts.put(key, Kept { beside, made });
        }
    }

    fn put_part(&mut self, made: &Made, place: In) {
        let starts = self.counts();
        let base = nodes(place);
        let to = |of: At, kind: usize| {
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

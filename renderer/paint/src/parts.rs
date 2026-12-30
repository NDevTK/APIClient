//! What was painted of the parts of a page, each found again by all that it was painted from: a box itself, its lines between two boxes in
//! them, a drawing, all boxes or all lines of a span of blocks, and a stacking context with all that is in it, as Blink keeps a subsequence of
//! paint chunks: a picture goes from the root to what changed. `Key` and `Beside` say what makes a part stale, and nothing else does.
//! A build with asserts paints each part anew all the same and compares the two, so a cause that is forgotten there ends a test.
//!
//! Residual. Not covered: a context with something in it that scrolls or sticks, is moved by an animation, shows another document, has the caret,
//! or is out of the flow and held by a box further out; a drawing with a pattern or with a `foreignObject`, a box with a scroll bar or with a
//! background that is fixed, and a part that is as before in another place of the page, each of which is painted anew; and a span with something
//! in it that floats, is positioned, is cut or stands in a line, whose boxes are gone over one by one. The next diff builds: spans with groups
//! of their own. Absence shows as: a page of very many such boxes whose frames cost more the more it has, though little of it changes.

use crate::paint::{Drawing, Has, Held, In, OWN, Page, clip_of};
use crate::planes::Turned;
use crate::selected::{Compared, InLines, Marks, Selected};
use raster::filter::{Backdrop, Filters};
use raster::list::{Clip, Group, Node as At, Place, Run};
use renderer_base::hash::{Numbered, Seeded};
use renderer_css::style::Style;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::fields::{Drawn, Look};
use renderer_layout::fragment::{Fragment, Point};
use renderer_layout::order::{Began, Found, Lines, Space, Span, Spans, Unit};
use renderer_layout::place::{Area, Laid};
use renderer_layout::store::BoxId;
use renderer_layout::tree::ShownId;
use renderer_svg::uses::Uses;
use std::cell::Cell;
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
    /// Some group around it is drawn as one picture, and hears what the part has: see `Made::has`. Whether the place of the part is that of the group, by
    /// which one item in it may be all that the group has.
    drawn: Option<bool>,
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
    /// The stacking context of a box, or of the inline box of this number in its lines.
    Context {
        own: Boxed,
        shown: ShownId,
        stamp: u64,
        part: Option<u32>,
        decorated: Vec<Same<Style>>,
        canvas: Option<Ref<Node>>,
        /// It stands in the space of the element that it is a child of.
        joins: bool,
    },
}

impl By {
    fn name(&self) -> &'static str {
        match self {
            By::Block { .. } => "a box",
            By::Text { .. } => "lines",
            By::Drawing { .. } => "a drawing",
            By::Span { .. } => "a span",
            By::Context { .. } => "a context",
        }
    }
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
        Key {
            by,
            is_none,
            drawn: None,
        }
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

impl Key {
    /// `Boxes::stamp` tells of all that is in it.
    pub fn context(laid: Laid<'_>, found: &Found, unit: Unit, canvas: Option<Ref<Node>>) -> Key {
        let by = By::Context {
            own: Key::boxed(laid, unit),
            shown: unit.shown,
            stamp: laid.boxes.stamp(unit.shown(laid).of),
            part: unit.part.map(|part| part.number()),
            decorated: decorated(laid, found, unit.decoration),
            canvas,
            joins: found.joins(laid, unit),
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
    /// The window, where something is not in it for being far from that: see `NEAR`.
    pub window: Option<Area>,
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
            && self.window.is_none_or(|was| was == window(page.laid))
            && !compared.since(&self.under.0).meets(self.marks)
    }

    /// Which of it is the same, for who finds that not all is.
    fn is_same(&self, other: &Beside) -> [bool; 5] {
        [
            self.looks == other.looks,
            self.pictured == other.pictured,
            self.uses == other.uses,
            self.marks == other.marks,
            self.window == other.window,
        ]
    }

    /// That of a part in it.
    fn has(&mut self, more: &Beside) {
        self.looks.extend(more.looks.iter().copied());
        self.pictured = self.pictured.or(more.pictured);
        self.uses.add(&more.uses);
        self.marks.add(more.marks);
        self.window = self.window.or(more.window);
    }
}

/// The window of the page, from the corner of the page.
pub(crate) fn window(laid: Laid<'_>) -> Area {
    laid.outside(laid.document()).port
}

/// What was painted. A node of the list stands for that of its place, or is one of its own, by the number among these.
#[derive(Clone, Debug, PartialEq)]
struct Made {
    runs: Vec<Run>,
    transforms: Vec<Turned>,
    clips: Vec<Clip>,
    groups: Vec<(Group, Held)>,
    /// What the group around it has of it.
    has: Has,
    has_text: bool,
    gaps: Vec<&'static str>,
    /// What it has of the groups around it drawn as one picture, each once, in the order in which it was first so.
    closes: Vec<Closes>,
}

/// Which groups around a part are drawn as one picture for something in it: see `Held::is_open`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Closes {
    /// That of its place, with which it is blended.
    Own,
    /// From that of its place on outwards the open ones that are backdrop roots, up to one that is drawn so already.
    Roots,
}

impl Made {
    /// Which of it is the same, for who finds that not all is.
    fn is_same(&self, other: &Made) -> [bool; 7] {
        [
            self.runs == other.runs,
            self.transforms == other.transforms,
            self.clips == other.clips,
            self.groups == other.groups,
            self.has == other.has,
            self.has_text == other.has_text,
            self.gaps == other.gaps,
        ]
    }
}

/// The node of the place.
const PLACE: u32 = u32::MAX;

struct Kept {
    beside: Beside,
    made: Made,
    /// The number of a context, by which what is in it goes on to be kept as long as it is.
    number: u32,
}

/// When a part or a context was taken over or painted last, and the number of the context that it was in then, or 0.
#[derive(Clone, Copy)]
struct Had {
    picture: u32,
    within: u32,
}

/// Those of a page and its frames, from one picture to the next.
#[derive(Default)]
pub struct Parts {
    /// Those of the walks over the boxes.
    pub(crate) spans: Option<Spans>,
    all: HashMap<Key, (Arc<Kept>, Had), Seeded>,
    contexts: Numbered<u32, Had>,
    /// How many contexts had a number.
    numbered: u32,
    picture: u32,
}

impl Parts {
    /// The picture is whole: what neither it has nor a context that it has is let go.
    pub fn turn(&mut self) {
        let Parts {
            spans,
            all,
            contexts,
            picture,
            ..
        } = self;
        let own = *picture;
        let is_had = |number: u32| {
            let had = |number: &u32| contexts.get(number).copied();
            let mut around = std::iter::successors(had(&number), |of| had(&of.within));
            around.any(|of| of.picture == own)
        };
        all.retain(|_, (_, had)| had.picture == own || is_had(had.within));
        spans.iter_mut().for_each(|spans| spans.turn(is_had));
        let gone: Vec<u32> = contexts.keys().copied().filter(|of| !is_had(*of)).collect();
        gone.iter().for_each(|of| _ = contexts.remove(of));
        *picture = own.wrapping_add(1);
    }

    fn get(
        &mut self,
        (key, within): (&Key, u32),
        mut is_same: impl FnMut(&Beside) -> bool,
    ) -> Option<Arc<Kept>> {
        let (own, had) = self.all.get_mut(key)?;
        is_same(&own.beside).then(|| {
            let picture = self.picture;
            *had = Had { picture, within };
            if own.number != 0 {
                self.contexts.insert(own.number, *had);
            }
            own.clone()
        })
    }

    fn put(&mut self, (key, within): (Key, u32), own: Kept) -> Arc<Kept> {
        let picture = self.picture;
        let had = Had { picture, within };
        if own.number != 0 {
            self.contexts.insert(own.number, had);
        }
        let own = Arc::new(own);
        self.all.insert(key, (own.clone(), had));
        own
    }
}

/// A part that is being painted.
pub(crate) struct Recording {
    key: Key,
    /// Of a context.
    began: Option<Began>,
    /// Its number, or that of the context that it is in.
    within: u32,
    /// How it was painted before, where that should be the same.
    expected: Option<Arc<Kept>>,
    place: In,
    starts: [usize; 4],
    beside: Beside,
    /// None of what was read is unknown to `Key` and `Beside`.
    is_whole: bool,
    /// The group around it that was drawn as one picture as it began, and what that had so far, which was put aside.
    around: Option<(u32, Has)>,
    closes: Vec<Closes>,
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
        let transforms = self.transforms.into_iter().map(|mut of| {
            of.of.parent = to(of.of.parent, 0);
            of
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
        self.has_part_or_begins(page, place, key, None).is_none()
    }

    /// The same of a stacking context, with how much its walk had found: the number that what is in it is kept by, or none where it is there.
    pub(crate) fn has_context(
        &mut self,
        (page, found): (Page<'_>, &mut Found),
        unit: Unit,
    ) -> Option<u32> {
        // The root has the ground of all the page below it, and what stands in a drawing has a space that this has not.
        if self.canvas.is_none() || !self.waits.is_empty() {
            self.recordings.push(None);
            return Some(0);
        }
        let key = Key::context(page.laid, found, unit, self.canvas.flatten());
        let place = (unit.space, unit.clip);
        let began = found.begins();
        let number = self.has_part_or_begins(page, place, key, Some(began));
        if number.is_none() || number == Some(0) {
            _ = found.ends(&began);
        }
        number
    }

    fn has_part_or_begins(
        &mut self,
        page: Page<'_>,
        place: In,
        key: Key,
        began: Option<Began>,
    ) -> Option<u32> {
        let group = self.drawn(place.0.group);
        let own = Space { group, ..place.0 };
        let drawn = group.map(|at| self.held[at as usize].place == (own, place.1));
        let key = Key { drawn, ..key };
        // The pieces of a text say one by one how far a filter around them reaches, and so do blocks.
        if matches!(
            key.by,
            By::Text { .. } | By::Span { .. } | By::Context { .. }
        ) && self.is_reached()
        {
            self.recordings.push(None);
            return Some(0);
        }
        let around = self.recordings.iter().rev().flatten().next();
        let within = around.map_or(0, |own| own.within);
        let Drawing {
            parts, compared, ..
        } = self;
        let known = parts.get((&key, within), |beside| beside.stands(page, compared));
        let is_checked = cfg!(debug_assertions);
        if let Some(kept) = known.as_ref().filter(|_| !is_checked) {
            self.put_part(kept, place);
            return None;
        }
        let within = match began {
            Some(_) => {
                self.parts.numbered += 1;
                self.parts.numbered
            }
            None => within,
        };
        self.seal();
        let around = self.drawn(place.0.group).map(|at| {
            let has = &mut self.held[at as usize].has;
            (at, std::mem::replace(has, Has::Nothing))
        });
        self.recordings.push(Some(Recording {
            key,
            began,
            within,
            expected: known,
            place,
            starts: self.counts(),
            beside: Beside {
                under: Under(self.compared.now().clone()),
                ..Beside::default()
            },
            is_whole: true,
            around,
            closes: Vec::new(),
            has_text: std::mem::take(&mut self.has_text),
            gaps: std::mem::take(&mut self.painted.gaps),
        }));
        Some(within)
    }

    /// What is painted now goes by this as well, which may be another in the next picture. The parts around have it as this one ends.
    pub(crate) fn part_goes_by(&mut self, more: impl FnOnce(&mut Beside)) {
        if let Some(own) = self.recordings.iter_mut().rev().flatten().next() {
            more(&mut own.beside);
        }
    }

    /// Has one of the groups around a place be drawn as one picture. Each part whose own place this comes to has it so again where it is kept.
    pub(crate) fn closes(&mut self, group: At, what: Closes) {
        let mut at = group;
        loop {
            for own in self.recordings.iter_mut().flatten() {
                if own.place.0.group == at && !own.closes.contains(&what) {
                    own.closes.push(what);
                }
            }
            let Some(number) = at.map(|at| at as usize) else {
                break;
            };
            let Held {
                is_open, is_root, ..
            } = self.held[number];
            if is_open && (is_root || what == Closes::Own) {
                self.isolate(at);
                self.held[number].has = Has::More;
                break;
            }
            if !is_open {
                break;
            }
            at = self.painted.list.groups[number].parent;
        }
    }

    /// Whether nothing but stacking contexts is being painted.
    pub(crate) fn is_in_contexts(&self) -> bool {
        let mut all = self.recordings.iter().flatten();
        all.all(|own| own.began.is_some())
    }

    /// Whether what is painted is compared with a part that has all of it, which nothing is left out of for being far from the window.
    pub(crate) fn is_known_whole(&self) -> bool {
        let known = self.recordings.iter().flatten();
        let mut known = known.filter_map(|own| own.expected.as_ref());
        known.any(|kept| kept.beside.window.is_none())
    }

    /// It goes by something that no part says.
    pub(crate) fn part_is_not_kept(&mut self) {
        let all = self.recordings.iter_mut().flatten();
        all.for_each(|own| own.is_whole = false);
    }

    /// All of the part was painted.
    pub(crate) fn ends_part(&mut self) {
        self.ends(None);
    }

    /// The same of a context, of which nothing of what the walk found is left there but as the part has it.
    pub(crate) fn ends_context(&mut self, laid: Laid<'_>, found: &mut Found) {
        self.ends(Some((laid, found)));
    }

    fn ends(&mut self, mut walked: Option<(Laid<'_>, &mut Found)>) {
        let own = self.recordings.pop().expect("a part began");
        let Some(own) = own else {
            return;
        };
        let Recording {
            key,
            began,
            within,
            expected,
            place,
            starts,
            beside,
            mut is_whole,
            around: outer,
            closes,
            has_text,
            gaps,
        } = own;
        self.seal();
        let [transforms, clips, groups, runs] = starts;
        let is_closing = !closes.is_empty();
        // What the walk found in a context stands before what no box has.
        let (mut inner, mut cuts) = (Vec::new(), Vec::new());
        let mut first = [u32::MAX; 2];
        if let Some((began, (laid, found))) = began.zip(walked.as_mut()) {
            is_whole &= found.ends(&began);
            first = [began.transforms, began.clips].map(|of| of as u32);
            if is_whole {
                let own = found.transforms[began.transforms..].iter();
                inner.extend(own.map(Turned::of));
                cuts.extend(
                    found.clips[began.clips..]
                        .iter()
                        .map(|of| clip_of(*laid, of)),
                );
            }
        }
        let is_lost = Cell::new(false);
        let around = outer.map(|(at, _)| at as usize);
        let made = is_whole.then(|| {
            let base = nodes(place);
            let counts = [inner.len() as u32, cuts.len() as u32];
            let to = |of: At, kind: usize| {
                let own = match (of?, kind) {
                    _ if of == base[kind] => return Some(PLACE),
                    (at, 2) => at.checked_sub(groups as u32),
                    (at, _) if at & OWN != 0 => {
                        let own = (at & !OWN).checked_sub(starts[kind] as u32);
                        own.map(|own| own + counts[kind])
                    }
                    (at, _) => at.checked_sub(first[kind]),
                };
                debug_assert!(
                    own.is_some() || began.is_some(),
                    "a node of a part is of its own or of its place"
                );
                // What is in a context may be cut or moved by a box further out, which its key does not say.
                is_lost.set(is_lost.get() || own.is_none());
                own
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
                transforms: [&inner[..], &self.transforms[transforms..]].concat(),
                clips: [&cuts[..], &self.clips[clips..]].concat(),
                groups: all.map(|(of, held)| (of.clone(), less(held))).collect(),
                has: has.moved(|run| run - runs),
                has_text: self.has_text,
                gaps: self.painted.gaps.iter().copied().collect(),
                closes,
            }
            .with(&to)
        });
        let made = made.filter(|_| !is_lost.get());
        let own = around.map(|at| self.held[at].has);
        if let Some(((at, has), own)) = outer.zip(own) {
            // One further in that it had drawn as one picture is in this one from then on, and is not put there again.
            self.held[at as usize].has = if is_closing { has.and(own) } else { has };
        }
        let has_own_text = std::mem::replace(&mut self.has_text, has_text);
        let own_gaps = std::mem::replace(&mut self.painted.gaps, gaps);
        if let Some(was) = &expected {
            debug_assert!(
                made.is_some() && was.beside == beside,
                "it goes by the same as before: {}, {is_whole}, {:?}",
                key.by.name(),
                was.beside.is_same(&beside)
            );
            debug_assert!(
                made.as_ref() == Some(&was.made),
                "a kept part differs from one painted now: `Key` or `Beside` lacks something that it is painted from: {}, {:?}",
                key.by.name(),
                made.as_ref().map(|made| made.is_same(&was.made))
            );
        }
        let outer = self.recordings.iter().rev().flatten().next();
        let outer = outer.map_or(0, |own| own.within);
        let kept = expected.or_else(|| {
            let own = Kept {
                beside: beside.clone(),
                made: made?,
                number: began.map_or(0, |_| within),
            };
            Some(self.parts.put((key, outer), own))
        });
        // From now on it is there as in the next picture, whose list is the same one then.
        if let Some(kept) = kept {
            self.transforms.truncate(transforms);
            self.clips.truncate(clips);
            self.held.truncate(groups);
            self.painted.list.groups.truncate(groups);
            self.painted.list.runs.truncate(runs);
            if let Some((began, (_, found))) = began.zip(walked) {
                found.transforms.truncate(began.transforms);
                found.clips.truncate(began.clips);
            }
            self.put_part(&kept, place);
            return;
        }
        self.part_goes_by(|around| around.has(&beside));
        if let Some((at, own)) = around.zip(own) {
            let held = &mut self.held[at];
            held.has = held.has.and(own);
        }
        self.has_text |= has_own_text;
        self.painted.gaps.extend(own_gaps);
    }

    fn put_part(&mut self, Kept { beside, made, .. }: &Kept, place: In) {
        self.painted.is_part |= beside.window.is_some();
        self.part_goes_by(|around| around.has(beside));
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
            closes,
        } = made.clone().with(&to);
        for what in closes {
            self.closes(place.0.group, what);
        }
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

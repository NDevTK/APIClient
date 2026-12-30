//! The boxes of the page's document and where they are, over `sheets::Styled`: made when a size or a place is asked for, and kept with
//! the styles that they are of (docs/renderer-design.md §15).
//!
//! Residual. Not covered: an unknown in a text or a style, whose example is laid out and then measured as a number; and a smooth change
//! of either. The next diff builds: a fragment that says that an unknown went into it. Absence shows as: a page that takes one arm for
//! a width that goes by a text it was sent.

use crate::animation::{self, css};
use crate::editing::styled_markup::Looks;
use crate::focus;
use crate::fonts;
use crate::frames;
use crate::gauges;
use crate::hits::{Drawings, Hits};
use crate::image::{self, Images};
use crate::member::thread;
use crate::picker::suggestions;
use crate::player;
use crate::select::Answers;
use crate::sheets::{self, Styled};
use crate::shown;
use crate::state::States;
use crate::tree::is_connected;
use crate::{intersection, platform, rendering, scroll_anchor, scroll_bar, svg_files, window};
use renderer_base::Work;
use renderer_css::containers;
use renderer_css::counter_style::CounterStyles;
use renderer_css::matching::Elements;
use renderer_css::numeric::Unit;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::pseudo::State;
use renderer_css::recalc::Told;
use renderer_css::resolved::{self, Resolved, Used};
use renderer_css::resolver::Said;
use renderer_css::style::Style;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind as Node_, QName, Tree, flag, pointed, raised};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::object::ObjectValue;
use renderer_js::object::Row;
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::Question;
use renderer_layout::bars::{Bars, Part as BarPart};
use renderer_layout::caret::{self, Caret};
use renderer_layout::drawing;
use renderer_layout::fields::{self, Drawn, Held, Look, Part, Touch};
use renderer_layout::flow::{Asked, Layouter, Run, Window, left_of};
use renderer_layout::fragment::{Extent, Point};
use renderer_layout::hit::On;
use renderer_layout::lines::{Faces, There};
use renderer_layout::order;
pub use renderer_layout::place::Rect;
use renderer_layout::place::{self, Advances, Laid, Own};
use renderer_layout::stood::Known;
use renderer_layout::store::{BoxId, Contents};
use renderer_layout::style::{
    BOTTOM, BoxStyle, Float, Holds, LEFT, Length, Outer, Overflow, PageFaces, Position, RIGHT, TOP,
    word,
};
use renderer_layout::tree::{
    self, Asking, Boxes, Builder, InnerSize, Natural, Pictured, Source, Wants,
};
use renderer_layout::unit::LayoutUnit;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::task::Poll;

/// What documents of a thread were laid out with, which one alike finds again.
#[derive(Default)]
pub struct Layouts {
    /// How many boxes the last document had when all of them were made.
    whole: usize,
    contents: Contents,
    layouter: Layouter,
    places: Recent,
}

/// A store that boxes were put into is left to who still has it where it is so many times as large as the document that comes.
const GROWTH: usize = 8;
const LEAST: usize = 1 << 14;

/// How far the boxes of a document are. What is in a container for size queries is styled and made while the lines are, as soon as these
/// come to it, since only then its size is known.
enum Stage {
    /// What the changes since the last ones reach is not known yet.
    Begins,
    Boxes(Box<Builder>, Option<Rests>),
    /// Until the faces of all texts are there.
    Faces(Asking, Boxes, Option<(Rests, BoxId)>),
    Lines(Run, Boxes),
    /// Until it is known whom the size of a container reaches.
    Sized(Boxes, Rests),
    /// Each container is looked at, the last one first: what is in it was made last for a size that it was only tried in, or for that
    /// which it has.
    Fits(Run, Boxes, Vec<Ref<Node>>),
    Done(Run, Boxes),
    /// There is no root, or it has no box.
    Nothing,
}

/// The lines that wait for a container.
struct Rests {
    run: Run,
    asked: Asked,
    /// Those that `Stage::Fits` has yet to look at, where it was that which asked.
    fits: Option<Vec<Ref<Node>>>,
}

/// How far the boxes are to be made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Until {
    Styles,
    Lines,
}

/// The boxes of one `Styled`.
pub struct Making {
    layouts: Arc<Mutex<Layouts>>,
    stage: Mutex<Option<Stage>>,
    /// Those of before the changes, without what these reach once it is known: they serve until there are others.
    before: Mutex<Option<Boxes>>,
    /// It went by examples that the path has not settled: it serves for the faces that it asks for and for nothing else.
    by_examples: AtomicBool,
    /// The last step was a piece of the work, and the next one goes on from it.
    is_between: AtomicBool,
    /// All was asked for that they want.
    asked: AtomicBool,
    /// See `Making::placed`.
    placed: Mutex<Arc<()>>,
    /// Where they stand, as they were scrolled when a point of the window was asked for last, among those of others, by this.
    places: Recent,
    this: Arc<()>,
}

/// Where the boxes of the documents stand that were asked for a point last: a list of all of them for each, which paths do not share, and which
/// is made again in one walk. So those that wait for long have none.
#[derive(Clone, Default)]
struct Recent(Arc<Mutex<Vec<Listed>>>, Drawings);

type Listed = (Weak<()>, Arc<Hits>);

/// How many of them stand: for the path that runs, and those that part from it.
const RECENT: usize = 4;

/// The work of one step, which the question paid for: see `Work::rest`. It takes as long as a turn of the visit's does, by what
/// docs/scheduler-policy.md says of a unit.
const PIECE: u32 = 1 << 10;
const NO_FONT: &str = "a font, without which nothing has a size";
/// What a change costs behind which a place is asked for: the boxes that it reaches, their fragments and their lines.
const CHANGE: u64 = 64;
/// What a node of the document costs there: docs/scheduler-policy.md, "What a unit of work costs". The boxes themselves are made for all paths
/// that have the same, so by whether they are there none is charged.
const NODE: u64 = 2;

/// How large the inside of a container is in its own pixels.
fn inside(source: &Sized<'_>, of: Ref<Node>, size: InnerSize) -> containers::Size {
    let zoom = source.styled.whole_style(source.answers, of, None).zoom;
    size.map(|side| side.map(|side| side.pixels() / zoom))
}

fn held<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Making {
    /// For the document as it is now, where the styles go on from those that `before` has the boxes of.
    pub fn new(kept: &mut Option<Arc<Mutex<Layouts>>>, before: Option<&Making>) -> Making {
        let old = kept.take_if(|kept| {
            let Layouts {
                contents, whole, ..
            } = &*held(kept);
            contents.len().max(contents.styles.len()) > LEAST.max(whole * GROWTH)
        });
        drop(old);
        let layouts = kept.get_or_insert_default().clone();
        let places = held(&layouts).places.clone();
        let before = before.filter(|before| Arc::ptr_eq(&before.layouts, &layouts));
        let is_done = before.is_some_and(Making::is_done);
        let boxes = before.and_then(|before| match &*held(&before.stage) {
            Some(Stage::Done(_, boxes)) => Some(boxes.clone()),
            _ => held(&before.before).clone(),
        });
        let placed = before.filter(|_| is_done);
        let placed = placed.map_or_else(Arc::default, |before| held(&before.placed).clone());
        Making {
            layouts,
            stage: Mutex::default(),
            before: Mutex::new(boxes),
            by_examples: AtomicBool::new(false),
            is_between: AtomicBool::new(false),
            asked: AtomicBool::new(false),
            placed: Mutex::new(placed),
            places,
            this: Arc::default(),
        }
    }

    /// Goes on with the boxes of a document. They are made once it is ready with `There::Yes`, and behind `There::Comes` it goes on
    /// where the faces are there. `Until::Styles`: it is ready once each element that is shown has its style.
    fn step(
        &self,
        source: &mut Sized<'_>,
        mut faces: Option<&mut (dyn Faces + Send)>,
        until: Until,
        work: &mut Work,
    ) -> Poll<There> {
        let mut stage = held(&self.stage);
        let States { store, mem } = source.answers.states;
        let document = source.document;
        let mut now = stage.take().unwrap_or(Stage::Begins);
        let layouts = &mut *held(&self.layouts);
        let done = loop {
            now = match now {
                Stage::Begins => {
                    let Poll::Ready(told) = source.styled.told(source.answers, work) else {
                        now = Stage::Begins;
                        break Poll::Pending;
                    };
                    let mut before = held(&self.before);
                    let mut stand = false;
                    *before = before.take().zip(told).map(|(mut boxes, told)| {
                        stand = boxes.changed(source, &mut layouts.contents, &told);
                        boxes
                    });
                    if !stand {
                        *held(&self.placed) = Arc::default();
                    }
                    match tree::root(mem, document).filter(|_| !source.is_unseen) {
                        Some(root) => {
                            let builder = Builder::new(mem, root, before.clone());
                            Stage::Boxes(Box::new(builder), None)
                        }
                        None => Stage::Nothing,
                    }
                }
                // The styles of what is in a container are there once all is laid out.
                Stage::Faces(asking, boxes, None)
                    if until == Until::Styles && !boxes.has_containers() =>
                {
                    now = Stage::Faces(asking, boxes, None);
                    break Poll::Ready(There::Yes);
                }
                Stage::Faces(mut asking, boxes, rests) => {
                    let Some(faces) = faces.as_deref_mut() else {
                        now = Stage::Faces(asking, boxes, rests);
                        break Poll::Ready(There::Never);
                    };
                    let step =
                        asking.step(&boxes, (&layouts.contents, &layouts.layouter), faces, work);
                    let Poll::Ready(There::Yes) = step else {
                        now = Stage::Faces(asking, boxes, rests);
                        break step;
                    };
                    if let Some((Rests { run, asked, fits }, made)) = rests {
                        layouts.layouter.grow(asked, made);
                        now = match fits {
                            Some(left) => Stage::Fits(run, boxes, left),
                            None => Stage::Lines(run, boxes),
                        };
                        continue;
                    }
                    let window = Window {
                        size: source.view.map(|side| LayoutUnit::whole(side as i32)),
                        bars: boxes.bars.clone().unwrap_or(Bars::plain(source.scale)),
                        overflow: match source.has_bars {
                            true => boxes.window,
                            false => [Overflow::Hidden; 2],
                        },
                        is_quirky: mem.get(document).has(flag::QUIRKS),
                        is_rtl: boxes.is_rtl,
                        is_bar_left: boxes.is_rtl && !source.is_top,
                    };
                    match boxes.root {
                        Some(root) => Stage::Lines(Run::new(root, window), boxes),
                        None => Stage::Nothing,
                    }
                }
                Stage::Boxes(mut builder, rests) => {
                    let step = builder.step(source, &mut layouts.contents, work);
                    if step.is_pending() {
                        now = Stage::Boxes(builder, rests);
                        break Poll::Pending;
                    }
                    if held(&self.before).is_none() {
                        let others = rests.as_ref().map_or(0, |_| layouts.whole);
                        layouts.whole = others + builder.made;
                    }
                    let rests = rests.map(|rests| (rests, builder.made_box()));
                    Stage::Faces(Asking::default(), builder.finish(), rests)
                }
                Stage::Sized(mut boxes, rests) => {
                    let Poll::Ready(told) = source.styled.told(source.answers, work) else {
                        now = Stage::Sized(boxes, rests);
                        break Poll::Pending;
                    };
                    let Asked { of, id, size } = rests.asked;
                    boxes.changed_in((store, mem), of, told.map(Told::all).as_deref());
                    let inside = Builder::inside(mem, boxes, of, id, size);
                    Stage::Boxes(Box::new(inside), Some(rests))
                }
                Stage::Fits(run, mut boxes, mut left) => {
                    if work.is_done() {
                        now = Stage::Fits(run, boxes, left);
                        break Poll::Pending;
                    }
                    let Some(r) = left.pop() else {
                        // Whom the sizes reach that are none by now has no box.
                        now = match source.styled.told(source.answers, work) {
                            Poll::Ready(_) => Stage::Done(run, boxes),
                            Poll::Pending => {
                                now = Stage::Fits(run, boxes, left);
                                break Poll::Pending;
                            }
                        };
                        continue;
                    };
                    work.charge(8);
                    let laid = Laid {
                        store,
                        mem,
                        contents: &layouts.contents,
                        boxes: &boxes,
                        layouter: &layouts.layouter,
                        run: &run,
                        style: &|_| unreachable!("no transform is asked for at rest"),
                        style_in: &|_, _| unreachable!("nothing is drawn"),
                        drawn: |_, _, _| unreachable!("no transform is asked for at rest"),
                        file: &|_| unreachable!("nothing is drawn"),
                        named: &|_, _| unreachable!("nothing is drawn"),
                        natural: &|_| unreachable!("nothing is drawn"),
                        scrolled: &|_| Point::default(),
                        base: Point::default(),
                        is_resting: true,
                        known: &Known::default(),
                    };
                    let own = place::container(laid, r);
                    let Some((id, size)) = own else {
                        boxes.forget(r);
                        source.styled.resize(r, None);
                        now = Stage::Fits(run, boxes, left);
                        continue;
                    };
                    if boxes.container(r) == Some((id, Some(size))) {
                        now = Stage::Fits(run, boxes, left);
                        continue;
                    }
                    source.styled.resize(r, Some(inside(source, r, size)));
                    let asked = Asked { of: r, id, size };
                    Stage::Sized(
                        boxes,
                        Rests {
                            run,
                            asked,
                            fits: Some(left),
                        },
                    )
                }
                Stage::Lines(mut run, boxes) => {
                    let Some(faces) = faces.as_deref_mut() else {
                        now = Stage::Lines(run, boxes);
                        break Poll::Ready(There::Never);
                    };
                    let Layouts {
                        contents, layouter, ..
                    } = &mut *layouts;
                    if layouter.step(&mut run, contents, faces, work).is_pending() {
                        let Some(asked) = run.asked() else {
                            now = Stage::Lines(run, boxes);
                            break Poll::Pending;
                        };
                        let size = inside(source, asked.of, asked.size);
                        source.styled.resize(asked.of, Some(size));
                        let fits = None;
                        now = Stage::Sized(boxes, Rests { run, asked, fits });
                        continue;
                    }
                    let mut all = boxes.containers();
                    all.reverse();
                    Stage::Fits(run, boxes, all)
                }
                done => {
                    now = done;
                    break Poll::Ready(There::Yes);
                }
            };
        };
        *stage = Some(now);
        self.is_between.store(done.is_pending(), Ordering::Relaxed);
        done
    }

    /// What the boxes ask for, once they are made and unless all of it was asked for.
    pub fn wants(&self) -> Option<Wants> {
        if self.asked.load(Ordering::Relaxed) {
            return None;
        }
        match &*held(&self.stage) {
            Some(Stage::Faces(_, boxes, None) | Stage::Lines(_, boxes) | Stage::Done(_, boxes)) => {
                Some(boxes.wants.clone())
            }
            _ => None,
        }
    }

    pub fn has_asked(&self) {
        self.asked.store(true, Ordering::Relaxed);
    }

    pub fn take_examples(&self) {
        self.by_examples.store(true, Ordering::Relaxed);
    }

    /// What stands for these boxes and for no others, however long it is kept.
    pub fn this(&self) -> Weak<()> {
        Arc::downgrade(&self.this)
    }

    /// The same for these and for others that stand where they do, each as large, whose styles alone are others.
    pub fn placed(&self) -> Weak<()> {
        Arc::downgrade(&held(&self.placed))
    }

    /// Whether they are made, and by nothing that the path has not settled.
    pub fn is_whole(&self) -> bool {
        self.is_done() && !self.took_examples()
    }

    pub fn took_examples(&self) -> bool {
        self.by_examples.load(Ordering::Relaxed)
    }

    pub fn is_between(&self) -> bool {
        self.is_between.load(Ordering::Relaxed)
    }

    pub fn is_done(&self) -> bool {
        let stage = held(&self.stage);
        matches!(&*stage, Some(Stage::Done(..) | Stage::Nothing))
    }

    /// Whether what is left to do may give an element that is shown the first style that it has.
    fn makes_styles(&self) -> bool {
        match &*held(&self.stage) {
            None | Some(Stage::Begins | Stage::Boxes(..)) => true,
            Some(Stage::Done(..) | Stage::Nothing) => false,
            Some(
                Stage::Faces(_, boxes, _)
                | Stage::Lines(_, boxes)
                | Stage::Sized(boxes, _)
                | Stage::Fits(_, boxes, _),
            ) => boxes.has_containers(),
        }
    }
}

/// What boxes are made of: the document's styles, and the sizes of what came for its elements.
struct Sized<'a> {
    styled: &'a Styled,
    answers: &'a Answers<'a>,
    document: Ref<Node>,
    /// `Thread::image`, `Thread::drawing` and `Thread::player`.
    image: Name,
    drawing: Name,
    player: Name,
    /// The size of the document's window, and whether that is the page's own.
    view: [u32; 2],
    scale: f64,
    is_top: bool,
    /// See `Extent::is_unseen`.
    is_unseen: bool,
    /// See `frames::has_bars`.
    has_bars: bool,
}

impl Sized<'_> {
    /// What a video shows whose size is known.
    fn film(&self, element: Ref<Node>) -> Pictured {
        let (store, mem) = (self.store(), self.mem());
        let film = player::film(store, mem, element, self.player);
        let is_veiled = film.is_none_or(|(_, is_veiled)| is_veiled);
        let poster = is_veiled.then(|| image::poster(store, mem, element, self.image));
        match (poster.flatten(), film) {
            (Some(of), _) => Pictured::Poster(of.name, of.size.map(|side| side as u32)),
            (None, Some((film, _))) => Pictured::Film(film),
            (None, None) => Pictured::Unbuilt("a picture of a `video`"),
        }
    }
}

impl Source for Sized<'_> {
    fn store(&self) -> &Store {
        self.answers.states.store
    }

    fn mem(&self) -> &Mem {
        self.answers.states.mem
    }

    fn style(&mut self, element: Ref<Node>, work: &mut Work) -> Poll<Arc<Style>> {
        let style = self.styled.style(self.answers, element, None, work);
        style.map(|style| style.laid())
    }

    fn pseudo(&mut self, element: Ref<Node>, pseudo: Pseudo) -> Option<Arc<Style>> {
        let is_generated = matches!(pseudo, Pseudo::Before | Pseudo::After);
        if is_generated && !self.styled.has_content(element, pseudo) {
            return None;
        }
        let work = &mut Work::new(u32::MAX);
        match self.styled.style(self.answers, element, Some(pseudo), work) {
            Poll::Ready(style) => Some(style.laid()),
            Poll::Pending => unreachable!("the element has its style"),
        }
    }

    fn has_bars(&mut self, element: Ref<Node>) -> bool {
        self.styled.has_pseudo(element, Pseudo::WebkitScrollbar)
    }

    fn bar_states(&self, element: Ref<Node>, axis: usize, part: BarPart) -> u16 {
        scroll_bar::states(self.answers.states.mem, element, (axis, part))
    }

    fn bar(&mut self, element: Ref<Node>, pseudo: Pseudo, states: u16) -> Option<Arc<Style>> {
        let style = self
            .styled
            .pseudo_in(self.answers, element, (pseudo, states));
        style.map(|style| style.laid())
    }

    fn has_letter(&mut self, element: Ref<Node>) -> bool {
        self.styled.has_pseudo(element, Pseudo::FirstLetter)
    }

    fn has_line(&self, element: Ref<Node>) -> bool {
        self.answers.states.is_host_of_edits(element)
    }

    fn letter(&mut self, element: Ref<Node>, around: &Arc<Style>) -> Arc<Style> {
        let around = around.computed();
        self.styled.letter(self.answers, element, around).laid()
    }

    fn part(&mut self, element: Ref<Node>, part: &Part, around: &Arc<Style>) -> Arc<Style> {
        let states = self.answers.states.of_part(element, part.number);
        let around = around.computed();
        let part = self
            .styled
            .part(self.answers, element, (part, states), around);
        part.laid()
    }

    fn holds(&mut self, element: Ref<Node>) -> Vec<Held> {
        let states = self.answers.states;
        match states.temporal(element) {
            Some(kind) => states.holds_of_temporal(element, kind),
            None if states.is_input(element, &["color"]) => {
                fields::swatch(&states.input_value(element))
            }
            None if suggestions::may_take(states, element) => {
                let is_one = suggestions::takes(states, element);
                self.styled.has_arrow(element, is_one);
                if is_one { fields::arrow() } else { Vec::new() }
            }
            None => Vec::new(),
        }
    }

    fn natural(&mut self, element: Ref<Node>) -> Natural {
        let (store, mem) = (self.store(), self.mem());
        let size = match image::may_show(mem, element) {
            true => image::shown_size(store, mem, element, self.image),
            false => None,
        };
        let name = mem.get(element).name();
        if size.is_none() && name == QName::html(Name::INPUT) {
            return Natural {
                shows: image::why_none(store, mem, element, self.image)
                    .map_or(Pictured::Nothing, Pictured::Unbuilt),
                ..Natural::default()
            };
        }
        if size.is_none() && name != QName::html(Name::IMG) {
            return tree::natural(store, mem, element);
        }
        let size = size.unwrap_or_default().map(|side| side as f32);
        let own = image::shown(store, mem, element, self.image);
        let Some((file, density)) = own else {
            return Natural::of(size.map(|side| Some(LayoutUnit::of(side))));
        };
        // That of a video has none: `ImageFile::of_answer`.
        let shows = match file.name {
            0 => self.film(element),
            name => Pictured::Image(name),
        };
        match file.sides {
            Some(sides) if size.contains(&0.0) || sides.size.contains(&None) => {
                let of = |side: f32| LayoutUnit::of(side / density as f32);
                Natural {
                    shows,
                    ratio: sides.ratio.map(|ratio| Float::of(ratio.into())),
                    ..Natural::of(sides.size.map(|side| side.map(of)))
                }
            }
            _ => Natural {
                shows,
                ..Natural::of(size.map(|side| Some(LayoutUnit::of(side))))
            },
        }
    }

    fn copied(&mut self, r: Ref<Node>, style: &Arc<Style>) -> Vec<(Ref<Node>, Arc<Style>)> {
        let (store, mem, styled) = (self.store(), self.mem(), self.styled);
        let named = |near, id: &str| styled.named(self.answers, near, id);
        let target = |r| svg_files::target(store, mem, (r, self.drawing), named);
        let mut all = Vec::new();
        // Each with the style around it and what the elements around it that copy show: one that has itself in it has none.
        let mut open = Vec::from_iter(target(r).map(|of| (of, style.clone(), vec![r, of])));
        while let Some((r, around, copies)) = open.pop() {
            if !mem.get(r).is_a(Node_::Element) {
                if drawing::is_text(store, mem, r) {
                    all.push((r, around));
                }
                continue;
            }
            let own = styled.style_in(self.answers, r, around.computed()).laid();
            if svg_files::is_one(store, mem, r) {
                let of = target(r).filter(|of| !copies.contains(of));
                open.extend(of.map(|of| (of, own, [&copies[..], &[of]].concat())));
                continue;
            }
            let inside = node::children(mem, r).map(|of| (of, own.clone(), copies.clone()));
            open.extend(inside);
        }
        all
    }

    fn missing(&mut self, element: Ref<Node>) -> Option<tree::Missing> {
        let (store, mem) = (self.store(), self.mem());
        let states = self.answers.states;
        let of = |name| Some(text::units(store, mem, states.value(element, name)?).to_vec());
        let is_said = |name| of(name).is_some_and(|said| !said.is_empty());
        let text = of("alt").or_else(|| of("title"));
        let has_text = text.as_ref().is_some_and(|text| !text.is_empty());
        let is_missing = image::is_missing(store, mem, element, self.image, has_text);
        is_missing.then(|| tree::Missing {
            text,
            has_alt: is_said("alt"),
            has_source: is_said("src"),
        })
    }

    fn faces(&self) -> &Arc<PageFaces> {
        self.styled.faces()
    }

    fn counters(&self) -> &CounterStyles {
        self.styled.counters()
    }

    fn value(&mut self, element: Ref<Node>) -> Vec<u16> {
        let states = self.answers.states;
        if states.is_input(element, &["file"]) {
            return files(states, element);
        }
        if !states.is_one(element, &["select"]) {
            return states.written_in(element);
        }
        let options = states.options(element);
        let selected = states.selected(element, &options);
        let count = selected.iter().filter(|is| **is).count();
        if count != 1 && states.has(element, "multiple") {
            return format!("{count} selected").encode_utf16().collect();
        }
        let looked_at = states.looked_at(element).filter(|at| *at < options.len());
        let place = looked_at.or_else(|| selected.iter().position(|is| *is));
        let label = |place: usize| fields::label(states.store, states.mem, options[place]);
        place.map_or(Vec::new(), label)
    }
}

/// Has the document's boxes made, or what the machine is to do before it asks again: to wait where a face is asked for. Without any
/// face the path goes on no further, since any number would be made up, and a page that caught an error would go a way that no browser
/// takes.
pub fn ready(s: &mut Step<'_, '_>) -> Result<Arc<Styled>, Next> {
    frames::measures(s)?;
    let styled = ready_as_is(s)?;
    if scroll_anchor::is_due(s.interpreter, s.mem) {
        scroll_anchor::adjusts(s, &styled)?;
    }
    Ok(styled)
}

/// The same for the window in the size that it was found in last.
pub fn ready_as_is(s: &mut Step<'_, '_>) -> Result<Arc<Styled>, Next> {
    styles_ready(s)?;
    let styled = made_ready(s, Until::Lines)?;
    shown::ask(s, &styled)?;
    Ok(styled)
}

/// Has each element that is shown have its style as it is now, with the animations and transitions that begin by it.
pub fn styles_ready(s: &mut Step<'_, '_>) -> Result<(), Next> {
    let document = window::document(s.interpreter, s.mem);
    loop {
        animation::tick(s.interpreter, s.mem);
        made_ready(s, Until::Styles)?;
        let count = Changes::count(s.mem, document);
        let styled = css::settled(s.interpreter, s.mem);
        if Changes::count(s.mem, document) == count {
            styled.forget_past();
            return Ok(());
        }
        // Something began to move, and has another style by that.
        s.work.charge(CHANGE);
    }
}

/// How many nodes the document has, with those of its shadow trees.
fn nodes(mem: &Mem, document: Ref<Node>) -> u32 {
    let (mut open, mut count) = (vec![document], 0);
    while let Some(root) = open.pop() {
        let next = |at: &Ref<Node>| node::after(mem, root, *at).map(|(next, _)| next);
        for r in std::iter::successors(Some(root), next) {
            count += 1;
            open.extend(node::shadow(mem, r).some());
        }
    }
    count
}

/// The styles that the boxes are made by, which a path has for itself where that makes styles: see `sheets::alone`.
pub fn of_path(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    styled: Arc<Styled>,
) -> Arc<Styled> {
    match styled.boxes.makes_styles() {
        true => sheets::alone(interpreter, mem, styled),
        false => styled,
    }
}

fn made_ready(s: &mut Step<'_, '_>, until: Until) -> Result<Arc<Styled>, Next> {
    let document = window::document(s.interpreter, s.mem);
    let mut styled = sheets::styled(s.interpreter, s.mem);
    if !styled.boxes.is_done() && fonts::follow(s.interpreter, s.mem, styled.rules()) {
        styled = sheets::styled(s.interpreter, s.mem);
    }
    if let Some(changes) = Changes::come(s.mem, document, true) {
        pointed::is_laid(s.mem, document);
        let nodes = Changes::nodes(s.mem, document, nodes);
        s.work
            .charge(u64::from(changes) * CHANGE + u64::from(nodes) * NODE);
    }
    if styled.boxes.took_examples() {
        sheets::forget(s.mem);
        return Err(Next::More);
    }
    // Those that it has of a font that was not measured are half an em for the time being.
    if sheets::measures(s.interpreter, &styled) == There::Comes {
        return Err(Next::Outside);
    }
    if styled.is_old() {
        return Err(Next::More);
    }
    if styled.boxes.is_done() {
        return Ok(styled);
    }
    styled = of_path(s.interpreter, s.mem, styled);
    match go_on(s.interpreter, s.mem, &styled, until, &mut Work::new(PIECE)) {
        Err(question) => {
            sheets::forget(s.mem);
            Err(Next::Ask(question))
        }
        Ok(Poll::Pending) => {
            s.work.rest();
            Err(Next::More)
        }
        Ok(Poll::Ready(There::Comes)) => Err(Next::Outside),
        Ok(Poll::Ready(There::Never)) => Err(Next::Gap(NO_FONT)),
        Ok(Poll::Ready(There::Yes)) if styled.asks_fonts() => Err(Next::More),
        Ok(Poll::Ready(There::Yes)) => Ok(styled),
    }
}

/// Has the boxes of a document made for its picture, in a world that nothing else goes on in: where the path has no answer the example's
/// holds. Without a face there is no picture.
pub fn for_picture(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    work: &mut Work,
) -> Poll<There> {
    animation::tick(interpreter, mem);
    loop {
        let styled = sheets::styled(interpreter, mem);
        if sheets::measures(interpreter, &styled) == There::Comes {
            return Poll::Ready(There::Comes);
        }
        if styled.is_old() {
            continue;
        }
        if styled.boxes.is_done() {
            return Poll::Ready(There::Yes);
        }
        match go_on(interpreter, mem, &styled, Until::Lines, work) {
            Err(_) | Ok(Poll::Ready(There::Yes)) => {}
            Ok(step) => return step,
        }
    }
}

/// One step of the boxes of a document, or the question that the path has no answer to and that they went by.
fn go_on(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    styled: &Styled,
    until: Until,
    work: &mut Work,
) -> Result<Poll<There>, Question> {
    let document = window::document(interpreter, mem);
    let sizes = window::sizes(interpreter, mem);
    let is_top = frames::is_top(interpreter, mem);
    let is_unseen = window::is_unseen(interpreter, mem);
    let has_bars = frames::has_bars(interpreter, mem);
    let of = thread(interpreter);
    let (image, drawing, player) = (of.image, of.drawing, of.player);
    let mut faces = of.faces.take();
    let answers = Answers::new(interpreter.store, mem);
    let mut source = Sized {
        styled,
        answers: &answers,
        document,
        image,
        drawing,
        player,
        view: sizes.view,
        scale: sizes.scale,
        is_top,
        is_unseen,
        has_bars,
    };
    let step = styled.boxes.step(
        &mut source,
        faces
            .as_mut()
            .map(|of| &mut **of as &mut (dyn Faces + Send)),
        until,
        work,
    );
    let settled = answers.settled();
    thread(interpreter).faces = faces;
    settled?;
    if let Some(Stage::Done(_, boxes)) = &*held(&styled.boxes.stage) {
        for gap in &boxes.gaps {
            missed(interpreter, gap);
        }
    }
    Ok(step)
}

/// Has the boxes made in one go. Whether they are: without a face there are none.
pub fn whole(interpreter: &mut Interpreter<'_>, mem: &Mem, styled: &Styled) -> bool {
    while !styled.boxes.is_done() {
        // Where the path has no answer the example's holds, since nothing can be asked here.
        let work = &mut Work::new(u32::MAX);
        match go_on(interpreter, mem, styled, Until::Lines, work) {
            Ok(Poll::Ready(There::Comes | There::Never)) => return false,
            Ok(_) => {}
            Err(_) => styled.boxes.take_examples(),
        }
    }
    true
}

/// What the box of an element has for a computed style, if any, made in one go: none where nothing can be measured.
pub fn used(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    is_backdrop: bool,
) -> Option<Option<Used>> {
    let document = window::document(interpreter, mem);
    if mem.get(r).owner() != document || !is_connected(mem, r) {
        return None;
    }
    let styled = css::settled_for(interpreter, mem, r);
    let styled = of_path(interpreter, mem, styled);
    if !whole(interpreter, mem, &styled) {
        return None;
    }
    let used = |view: Option<View<'_>>| {
        let own = view.and_then(|view| match is_backdrop {
            true => view.laid.backdrop(r),
            false => view.own(r),
        });
        own.map(|own| used_of(&own))
    };
    Some(view(interpreter, mem, &styled, used))
}

fn used_of(own: &Own<'_>) -> Used {
    let (style, whole, room, port) = (own.style, own.area[1], own.around[1], own.port);
    let padding = own.fragment.padding;
    let size = match style.by_border {
        true => whole,
        false => content_size(own),
    };
    let mut margin = [TOP, RIGHT, BOTTOM, LEFT].map(|side| {
        let own = style.margin[side].as_ref();
        own.map_or(LayoutUnit::ZERO, |own| own.get(room[0]))
    });
    let out = style.is_out_of_flow().then(|| out_of(own));
    if let Some((_, all)) = out {
        margin = all;
    }
    // CSS 2 §10.3.3: the margins of a block that are `auto` have what is left over.
    if style.outer == Outer::Block && !style.is_floating() && !style.is_out_of_flow() {
        margin[LEFT] = left_of(style, whole[0], room[0], (None, false));
        if style.margin[RIGHT].is_none() {
            margin[RIGHT] = (room[0] - whole[0] - margin[LEFT]).or_zero();
        }
    }
    let inset = |side: usize| {
        let whole = room[if side == LEFT || side == RIGHT { 0 } else { 1 }];
        style.inset[side].as_ref().map(|inset| inset.get(whole))
    };
    let inset = match style.position {
        Position::Static => None,
        Position::Relative => Some([TOP, RIGHT, BOTTOM, LEFT].map(|side| {
            let other = [BOTTOM, LEFT, TOP, RIGHT][side];
            let opposite = inset(other).map_or(LayoutUnit::ZERO, |inset| -inset);
            Some(inset(side).unwrap_or(opposite))
        })),
        Position::Sticky => Some([TOP, RIGHT, BOTTOM, LEFT].map(|side| {
            let axis = usize::from(side == TOP || side == BOTTOM);
            let own = style.inset[side].as_ref();
            own.map(|own| own.get(port[axis]))
        })),
        Position::Absolute | Position::Fixed => out.map(|(insets, _)| insets.map(Some)),
    };
    let zoom = f64::from(style.zoom.get());
    let pixels = |side: LayoutUnit| side.pixels() / zoom;
    let inset = inset.map(|sides| sides.map(|side| side.map(pixels)));
    Used {
        size: size.map(pixels),
        whole: whole.map(pixels),
        margin: margin.map(pixels),
        padding: padding.map(pixels),
        inset,
        tracks: style
            .grid
            .as_ref()
            .zip(own.fragment.drawn.as_ref())
            .map(|(grid, drawn)| {
                [0, 1].map(|axis| {
                    let listed = drawn.listed(grid, axis).into_iter();
                    let listed = listed.map(|(names, size)| (names, size.map(pixels)));
                    listed.collect()
                })
            }),
    }
}

/// The insets and the margins of a box that is out of the flow, as they came to be: css-position-3 §3.5.1 and §4.2. An inset that is
/// `auto` is what is left at its side, and so is such a margin between two insets that are not.
fn out_of(own: &Own<'_>) -> ([LayoutUnit; 4], [LayoutUnit; 4]) {
    let ([corner, room], size) = (own.around, own.area[1]);
    let (mut insets, mut margins) = ([LayoutUnit::ZERO; 4], [LayoutUnit::ZERO; 4]);
    for (axis, sides) in [(0, [LEFT, RIGHT]), (1, [TOP, BOTTOM])] {
        let near = own.by[axis] - corner[axis];
        let rest = [near, room[axis] - near - size[axis]];
        let style = |of: &[Option<Length>; 4], whole: LayoutUnit| {
            sides.map(|side| of[side].as_ref().map(|length| length.get(whole)))
        };
        let inset = style(&own.style.inset, room[axis]);
        let margin = style(&own.style.margin, room[0]);
        let is_between = inset.iter().all(Option::is_some);
        for (at, side) in sides.into_iter().enumerate() {
            margins[side] = margin[at].unwrap_or(match inset[at] {
                Some(inset) if is_between => rest[at] - inset,
                _ => LayoutUnit::ZERO,
            });
            insets[side] = inset[at].unwrap_or(rest[at] - margins[side]);
        }
    }
    (insets, margins)
}

/// Tells who runs the page of something that is not built, once until it is taken.
pub fn missed(interpreter: &mut Interpreter<'_>, gap: &'static str) {
    let missed = &mut thread(interpreter).missed;
    if !missed.contains(&gap) {
        missed.push(gap);
    }
}

/// A side of the window that is whole in pixels of the screen, as Chrome 159 has it whole in those of CSS too: the next one by half a
/// pixel of the screen where the page is larger, and the one below where it is smaller.
pub fn whole_side(side: f32, zoom: f64) -> f64 {
    let more = if zoom > 1.0 { 0.5 } else { 0.0 };
    ((side + more) / zoom as f32).floor().into()
}

/// The boxes of a document that are made, and how far each is scrolled on this path. They are laid out in pixels of the screen, which each
/// `LayoutUnit` is of. What is told as a number is in CSS pixels: a place in the window in those of the document, whatever `zoom` says of
/// the element, and what an element says of itself in its own, by `own_pixels`.
pub struct View<'a> {
    /// `visit::Window::zoom` and `scale`.
    zoom: f64,
    scale: f64,
    laid: Laid<'a>,
    /// `Laid::known` of the places at rest.
    at_rest: &'a Known,
    store: &'a Store,
    document: Ref<Node>,
    scrolled: Name,
    making: &'a Making,
    styled: &'a Styled,
    length: &'a dyn Fn(Ref<Node>, Unit) -> Option<f64>,
}

/// Asks the boxes of a document, once `ready` has them: `ask` gets none where it has none.
pub fn view<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    styled: &Styled,
    ask: impl FnOnce(Option<View<'_>>) -> R,
) -> R {
    let document = window::document(interpreter, mem);
    let sizes = window::sizes(interpreter, mem);
    let (zoom, scale) = (sizes.zoom, sizes.scale);
    let scrolled = thread(interpreter).scrolled;
    let store = interpreter.store;
    let stage = held(&styled.boxes.stage);
    let (run, boxes) = match &*stage {
        Some(Stage::Done(run, boxes)) => (run, boxes),
        Some(Stage::Nothing) => return ask(None),
        _ => unreachable!("the boxes are made before they are asked"),
    };
    let Layouts {
        contents, layouter, ..
    } = &*held(&styled.boxes.layouts);
    let answers = Answers::new(store, mem);
    let style = |r| styled.whole_style(&answers, r, None).laid();
    let style_in = |r, around: &Arc<Style>| styled.style_in(&answers, r, around.computed()).laid();
    let kept = |r| kept(store, mem, (scrolled, zoom), r);
    let (image, drawing) = (thread(interpreter).image, thread(interpreter).drawing);
    let file = |r| svg_files::document(store, mem, r, drawing);
    let named = |near, id: &str| styled.named(&answers, near, id);
    let natural = |r| image::in_drawing(store, mem, r, image);
    let [known, at_rest] = [(); 2].map(|()| Known::default());
    let view = View {
        zoom,
        scale,
        laid: Laid {
            store,
            mem,
            contents,
            boxes,
            layouter,
            run,
            style: &style,
            style_in: &style_in,
            drawn: renderer_svg::place::foreign,
            file: &file,
            named: &named,
            natural: &natural,
            scrolled: &kept,
            base: Point::default(),
            is_resting: false,
            known: &known,
        },
        at_rest: &at_rest,
        store,
        document,
        scrolled,
        making: &styled.boxes,
        styled,
        length: &|r, unit| styled.length(&answers, r, unit),
    };
    ask(Some(view))
}

/// What getComputedStyle() says of an element of this style, in one of the other.
fn resolved_text(
    store: &Store,
    styled: &Styled,
    (style, around): (&Style, Option<Arc<Style>>),
    own: Option<Own<'_>>,
    name: &str,
) -> String {
    let resolved = Resolved {
        store,
        style,
        registered: &styled.rules().registered,
        is_item: around.is_some_and(|around| around.blockifies),
        has_box: own.is_some(),
        used: own.as_ref().map(used_of),
        in_lines: false,
    };
    String::from_utf16_lossy(&resolved.text(name))
}

/// The looks in a document that no window shows, and that has no boxes: see `sheets::staged`.
pub fn looks_of<R>(
    store: &Store,
    mem: &Mem,
    styled: &Styled,
    ask: impl FnOnce(&Looks<'_>) -> R,
) -> R {
    let answers = Answers::new(store, mem);
    let style = |r| styled.whole_style(&answers, r, None);
    ask(&Looks {
        style: &style,
        said: &|r| {
            style(r);
            styled.said(r)
        },
        text: &|r, name| {
            let around = tree::around(store, mem, r).next().map(style);
            resolved_text(store, styled, (&style(r), around), None, name)
        },
        height: &|_| 0.0,
        is_quirky: mem.get(styled.document()).has(flag::QUIRKS),
    })
}

/// How far the box of an element is scrolled, or the window for the document, as a script or a person left it, in the pixels of the zoom that it
/// has now.
fn kept(store: &Store, mem: &Mem, (key, zoom): (Name, f64), r: Ref<Node>) -> Point {
    let Some(kept) = property::kept(store, mem, r, key) else {
        return Point::default();
    };
    let cells = *mem.get(Row::at(kept)).cells;
    let number = |at| cells.get(mem, at).and_then(Value::as_number);
    let number = |at| number(at).expect("a number");
    let was = number(2);
    [0, 1].map(|axis| match was == zoom {
        true => LayoutUnit::of(number(axis) as f32),
        false => LayoutUnit::of((number(axis) * zoom / was) as f32).round(),
    })
}

/// Says how far what is in the box of an element was scrolled last, or the window by its document.
pub fn scrolled_at<'a, 'm>(
    interpreter: &mut Interpreter<'a>,
    mem: &'m Mem,
) -> impl Fn(Ref<Node>) -> Point + use<'a, 'm> {
    let zoom = window::sizes(interpreter, mem).zoom;
    let (store, key) = (interpreter.store, thread(interpreter).scrolled);
    move |r| kept(store, mem, (key, zoom), r)
}

/// How far the window was scrolled last, which may be more than there is to scroll by now.
pub fn window_at(interpreter: &mut Interpreter<'_>, mem: &Mem) -> Point {
    let at = scrolled_at(interpreter, mem);
    at(window::document(interpreter, mem))
}

/// Whether the box of an element was ever scrolled, or the window for the document.
pub fn is_scrolled(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    let key = thread(interpreter).scrolled;
    property::kept(interpreter.store, mem, r, key).is_some()
}

/// The field that has the focus, and the unit of its text that the caret stands in front of: that of a placeholder where it is empty.
pub fn caret(store: &Store, mem: &Mem, document: Ref<Node>) -> Option<(Ref<Node>, u32)> {
    let states = States { store, mem };
    let field = renderer_dom::focus::focused(mem, document)?;
    let is_one = states.is_one(field, &["input", "textarea"]) && focus::takes_text(states, field);
    let is_one = is_one && states.temporal(field).is_none();
    let length = states.written_in(field).len() as u32;
    let (from, to) = states.chosen(field, length);
    (is_one && from == to).then_some((field, to))
}

/// What an upload control says of the files that are chosen: FileInputType::FileStatusText.
fn files(states: States<'_>, r: Ref<Node>) -> Vec<u16> {
    let (store, mem) = (states.store, states.mem);
    match &states.files(r)[..] {
        [] => "No file chosen".encode_utf16().collect(),
        [one] => {
            let one = one.as_object().expect("a file");
            text::units(store, mem, crate::blob::name(mem, one)).to_vec()
        }
        all => format!("{} files", all.len()).encode_utf16().collect(),
    }
}

/// What a control is drawn as by itself.
fn own_kind(states: States<'_>, r: Ref<Node>) -> Option<Drawn> {
    // The round corners that the browser's sheet gives a list box leave it to its style: ThemePainterDefault::PaintTextField.
    const OTHERS: [&str; 3] = ["file", "hidden", "image"];
    Some(match () {
        () if states.is_one(r, &["button"]) => Drawn::Button,
        () if states.is_one(r, &["select"]) && states.is_menu(r) => Drawn::Select,
        () if states.is_one(r, &["select"]) => return None,
        () if states.is_one(r, &["textarea"]) => Drawn::Field,
        () if states.is_one(r, &["progress"]) => Drawn::Progress,
        () if !states.is_one(r, &["input"]) || states.is_input(r, &OTHERS) => return None,
        () if states.is_input(r, &["checkbox"]) => Drawn::Checkbox,
        () if states.is_input(r, &["radio"]) => Drawn::Radio,
        () if states.is_input(r, &["range"]) => Drawn::Range,
        () if states.is_input(r, &["button", "color", "reset", "submit"]) => Drawn::Button,
        () => Drawn::Field,
    })
}

/// What the element is drawn as, or the part of it, if the browser has a look for that.
pub fn look(store: &Store, mem: &Mem, r: Ref<Node>, part: Option<Drawn>) -> Option<Look> {
    let states = States { store, mem };
    let kind = match part {
        Some(drawn) => drawn,
        None => own_kind(states, r)?,
    };
    let is_marked = matches!(kind, Drawn::Checkbox | Drawn::Radio);
    Some(Look {
        kind,
        is_on: is_marked && states.is_checked(r),
        is_mixed: kind == Drawn::Checkbox && states.is_indeterminate(r),
        touch: match () {
            () if states.is_disabled(r) => Touch::Disabled,
            () if states.is(r, State::Active) => Touch::Pressed,
            () if states.is(r, State::Hover) => Touch::Hovered,
            () => Touch::None,
        },
        is_open: kind == Drawn::Select && states.has_open_picker(r),
        share: match kind {
            Drawn::Range => Some(states.share(r) as f32),
            Drawn::Progress => gauges::position(states, r).map(|share| share as f32),
            _ => None,
        },
    })
}

/// An image that a style names, and whether it was asked for by CORS. One that is on its way shows nothing yet.
pub fn image(store: &Store, mem: &Mem, images: Images, address: (&str, bool)) -> Option<Natural> {
    if image::comes(store, mem, images, address) {
        return Some(Natural::default());
    }
    let file = image::named(store, mem, images, address)?;
    Some(file.natural())
}

/// Has the box of an element be scrolled so far, or the window for the document.
pub fn keep(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, to: Point) {
    let zoom = window::sizes(interpreter, mem).zoom;
    let [left, top] = to.map(LayoutUnit::pixels);
    let to = [left, top, zoom].map(Value::number);
    intersection::is_scrolled(interpreter, mem);
    let frames = rendering::of(interpreter, mem);
    let frames = mem.edit(frames);
    frames.scrolled = frames.scrolled.wrapping_add(1);
    let key = thread(interpreter).scrolled;
    if let Some(kept) = property::kept(interpreter.store, mem, r, key) {
        let cells = *mem.get(Row::at(kept)).cells;
        for (axis, side) in to.into_iter().enumerate() {
            cells.set(mem, axis as u32, side);
        }
        return;
    }
    let row = List::default().extend(mem, to);
    let row = Row::value(Row::of(mem, row));
    platform::keep(interpreter, mem, r, key, row);
}

/// The box of an element that a scroll moves, or the window's.
#[derive(Clone, Copy)]
pub struct Port {
    /// From where to where what is in it goes, and the part of that that is seen as it is not scrolled: its corner and its size.
    pub area: Extent,
    pub start: Point,
    pub size: Point,
    /// How far it is scrolled, and how far it was before what is in it became smaller. To the left and upwards it is less than nothing.
    pub at: Point,
    pub was: Point,
    /// How many pixels of the screen one of the document is wide, and one of what scrolls.
    pub zoom: f64,
    pub own: f64,
}

impl Port {
    /// How far it goes at the least and at the most.
    pub fn ends(&self) -> [Point; 2] {
        place::scrolls_to(self.area, self.start, self.size)
    }

    /// Whether a point of the window is in what it shows, for the window's own.
    pub fn sees(&self, point: [f64; 2]) -> bool {
        (0..2).all(|axis| {
            let (from, size) = (self.start[axis].pixels(), self.size[axis].pixels());
            (from..from + size).contains(&(point[axis] * self.zoom))
        })
    }

    /// Along which axes it goes anywhere.
    pub fn goes(&self) -> [bool; 2] {
        let [first, last] = self.ends();
        [0, 1].map(|axis: usize| first[axis] != last[axis])
    }

    pub fn whole(&self) -> Point {
        [0, 1].map(|axis: usize| self.area.to[axis] - self.area.from[axis])
    }

    /// Whole pixels of the screen, which the place is in, between the first and the last place that it goes to.
    pub fn within(&self, to: [f64; 2]) -> Point {
        let [first, last] = self.ends();
        [0, 1].map(|axis: usize| {
            let to = LayoutUnit::of(to[axis].clamp(-1e8, 1e8) as f32).round();
            to.min(last[axis]).max(first[axis])
        })
    }
}

impl<'a> View<'a> {
    pub fn laid(&self) -> Laid<'a> {
        self.laid
    }

    /// Where an element is along an axis from the corner of what is seen of a box that scrolls it, or of the window for the document, and how long,
    /// as if nothing were scrolled.
    pub fn resting_in(&self, r: Ref<Node>, scroller: Ref<Node>, axis: usize) -> Option<[f64; 2]> {
        let own = self.resting_rects(r);
        let own = (!own.is_empty()).then(|| around(&own))?;
        let from = match self.mem().get(scroller).is_a(renderer_dom::Kind::Document) {
            true => 0.0,
            false => {
                let (box_of, by) = self.laid.inside_of(scroller)?;
                let corner = around(&self.resting_rects(scroller))[axis];
                corner + (by[axis] + client_corner(&box_of)[axis]).pixels()
            }
        };
        Some([own[axis] - from, own[axis + 2]])
    }

    /// See `Laid::is_resting`.
    pub fn resting(&self) -> Laid<'a> {
        Laid {
            is_resting: true,
            known: self.at_rest,
            ..self.laid
        }
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// A length in the window.
    pub fn pixels(&self, of: LayoutUnit) -> f64 {
        of.pixels() / self.zoom
    }

    /// One that an element says of itself: css-viewport-1 §6 has it in the pixels that its own styles are in.
    pub fn own_pixels(&self, r: Ref<Node>, of: LayoutUnit) -> f64 {
        of.pixels() / self.style(r).zoom
    }

    /// `rects` in pixels of the screen, as if nothing were scrolled.
    pub fn resting_rects(&self, r: Ref<Node>) -> Vec<Rect> {
        self.resting().rects(r, Point::default())
    }

    /// The elements around one in the flat tree, the nearest first.
    pub fn around(&self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> + 'a {
        tree::around(self.laid.store, self.laid.mem, r)
    }

    pub fn mem(&self) -> &'a Mem {
        self.laid.mem
    }

    pub fn style(&self, r: Ref<Node>) -> Arc<Style> {
        (self.laid.style)(r)
    }

    /// See `Resolver::said`.
    pub fn said(&self, r: Ref<Node>) -> Said {
        self.styled.said(r)
    }

    /// What getComputedStyle() says of an element.
    pub fn text(&self, r: Ref<Node>, name: &str) -> String {
        let own = self.own(r).filter(|_| resolved::asks_for_box(name));
        let around = self.around(r).next().map(|r| self.style(r));
        resolved_text(self.store, self.styled, (&self.style(r), around), own, name)
    }

    /// The pixels that one of a unit is on an element.
    pub fn length(&self, r: Ref<Node>, unit: Unit) -> Option<f64> {
        (self.length)(r, unit)
    }

    /// css-position-3 §2.1: whether the containing block of boxes that are positioned in it is this element's.
    pub fn contains_positioned(&self, r: Ref<Node>) -> bool {
        self.holds(r) != Holds::None
    }

    fn holds(&self, r: Ref<Node>) -> Holds {
        Holds::of(self.store, &self.style(r))
    }

    /// The element whose box is the containing block of another's, or none for the window.
    pub fn container(&self, r: Ref<Node>) -> Option<Ref<Node>> {
        if raised::is_on_top(self.laid.mem, r) {
            return None;
        }
        let mut around = self.around(r);
        match word(&self.style(r), "position") {
            "fixed" => around.find(|r| self.holds(*r) == Holds::All),
            "absolute" => around.find(|r| self.contains_positioned(*r)),
            _ => around.next(),
        }
    }

    pub fn is_quirky(&self) -> bool {
        self.laid.mem.get(self.document).has(flag::QUIRKS)
    }

    pub fn is_shown(&self, r: Ref<Node>) -> bool {
        self.laid.is_shown(r)
    }

    pub fn own(&self, r: Ref<Node>) -> Option<Own<'a>> {
        self.laid.own(r)
    }

    /// The corner and the size of what an element leaves of what is in it, from the corner of what the window shows: the padding box without
    /// its scroll bars. None where it cuts nothing off.
    pub fn port_of(&self, r: Ref<Node>) -> Option<(Own<'a>, Rect)> {
        let known = self.laid.style_inside(r);
        if known.is_some_and(|style| style.overflow == [Overflow::Visible; 2]) {
            return None;
        }
        let (own, by) = self.laid.inside_of(r)?;
        (own.style.overflow != [Overflow::Visible; 2]).then(|| {
            let (at, border, size) = (self.rect(r), client_corner(&own), client_size(&own));
            let at = [0, 1].map(|axis: usize| at[axis] + self.pixels(by[axis] + border[axis]));
            let port = [at[0], at[1], self.pixels(size[0]), self.pixels(size[1])];
            (own, port)
        })
    }

    /// cssom-view-1 §6 getClientRects(): from the corner of what the window shows.
    pub fn rects(&self, r: Ref<Node>) -> Vec<Rect> {
        let all = self.laid.rects(r, self.window().at).into_iter();
        if self.zoom == 1.0 {
            return all.collect();
        }
        // In single floats, as Chrome 159 has them.
        let less = |side: f64| f64::from((side / self.zoom) as f32);
        all.map(|rect| rect.map(less)).collect()
    }

    /// "Getting the bounding box".
    pub fn rect(&self, r: Ref<Node>) -> Rect {
        around(&self.rects(r))
    }

    /// Where its boxes stand for a pointer, for cssom-view-1 §5 "hit test".
    ///
    /// Residual: they are found in one go. The diff that gives a pass over the boxes a machine rests in it; until then one step looks at all
    /// the boxes of a page.
    pub fn hits(&self, work: &mut Work) -> Arc<Hits> {
        let this = &self.making.this;
        let mut kept = held(&self.making.places.0);
        let is_this = |of: &Weak<()>| std::ptr::eq(of.as_ptr(), Arc::as_ptr(this));
        let is_alike = |hits: &Hits| hits.places.is_of(self.laid);
        let last = kept.iter().position(|(of, _)| is_this(of));
        let is_other = last.is_none();
        let last = last.or_else(|| kept.iter().position(|(_, hits)| is_alike(hits)));
        let last = last.map(|at| kept.remove(at).1);
        let mut last = last.and_then(|last| Arc::try_unwrap(last).ok());
        if let Some(last) = last.as_mut().filter(|_| is_other) {
            last.of_others(self.laid);
        }
        let last = last.and_then(|mut last| last.follow(self.laid).then_some(last));
        let hits =
            Arc::new(last.unwrap_or_else(|| Hits::new(self.laid, self.making.places.1.clone())));
        kept.truncate(RECENT - 1);
        kept.insert(0, (Arc::downgrade(this), hits.clone()));
        work.charge(hits.places.work());
        hits
    }

    /// Where a point of the window is on the page, in pixels of the screen.
    pub fn on_page(&self, point: [f64; 2]) -> [f64; 2] {
        let at = self.window().at;
        [0, 1].map(|axis: usize| point[axis] * self.zoom + at[axis].pixels())
    }

    /// Where a point of the window is from the corner of an element's box, in that box's space.
    pub fn in_box(&self, r: Ref<Node>, point: [f64; 2], work: &mut Work) -> Option<[f64; 2]> {
        let hits = self.hits(work);
        let at = hits.places.in_box(r, self.on_page(point), work)?;
        Some(at.map(|side| side / self.zoom))
    }

    /// The place in the document that is next to a point of the window: `renderer_layout::caret`.
    pub fn caret(&self, point: [f64; 2], advances: Advances<'_>, work: &mut Work) -> Option<Caret> {
        let (hits, point) = (self.hits(work), self.on_page(point));
        let takes = |_: Ref<Node>, style: &Style| takes(style);
        let mut all = hits.places.at(self.laid, point, takes, work);
        let on = all.find_map(|at| match at.on {
            On::Box(unit, own) => Some((unit, own)),
            _ => None,
        });
        let (unit, own) = match on {
            Some(on) => on,
            None => (order::root(self.laid)?, point),
        };
        caret::at(self.laid, unit, own, advances)
    }

    /// The window over the document.
    pub fn window(&self) -> Port {
        let (run, laid) = (self.laid.run, &self.laid);
        let root = laid.layouter.get(run.fragment());
        self.port(self.document, run.area(laid.contents, root), run.port())
    }

    /// The box of an element that scrolls.
    pub fn scroller(&self, r: Ref<Node>) -> Option<Port> {
        let (own, _) = self.laid.inside_of(r)?;
        let (mut area, seen) = (own.fragment.area(own.style), own.fragment.port(own.style));
        let [start, size] = seen;
        for axis in 0..2 {
            // There is nothing to scroll along an axis that cuts off.
            if own.style.overflow[axis] == Overflow::Clip {
                (area.from[axis], area.to[axis]) = (start[axis], start[axis] + size[axis]);
            }
        }
        own.style.scrolls().then(|| self.port(r, area, seen))
    }

    fn port(&self, r: Ref<Node>, area: Extent, [start, size]: [Point; 2]) -> Port {
        let at = kept(self.store, self.laid.mem, (self.scrolled, self.zoom), r);
        let mut port = Port {
            area,
            start,
            size,
            at,
            was: at,
            zoom: self.zoom,
            own: match r == self.document {
                true => self.zoom,
                false => self.style(r).zoom,
            },
        };
        let [first, last] = port.ends();
        port.at = [0, 1].map(|axis: usize| at[axis].min(last[axis]).max(first[axis]));
        port
    }
}

/// Whether a style leaves its element to a pointer.
pub fn takes(style: &Style) -> bool {
    word(style, "visibility") == "visible" && word(style, "pointer-events") != "none"
}

/// The smallest rectangle around those that have a size, or the first where none has.
pub fn around(all: &[Rect]) -> Rect {
    let mut sized = all.iter().filter(|rect| rect[2] != 0.0 && rect[3] != 0.0);
    let Some(first) = sized.next() else {
        return all.first().copied().unwrap_or_default();
    };
    let of = |[left, top, width, height]: Rect| [left, top, left + width, top + height];
    let [left, top, right, bottom] = sized.fold(of(*first), |a, rect| {
        let b = of(*rect);
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    });
    [left, top, right - left, bottom - top]
}

/// The size of its content box.
pub fn content_size(own: &Own<'_>) -> Point {
    let (inner, padding) = (client_size(own), own.fragment.padding);
    [
        (inner[0] - padding[LEFT] - padding[RIGHT]).or_zero(),
        (inner[1] - padding[TOP] - padding[BOTTOM]).or_zero(),
    ]
}

/// The padding box without its scroll bars.
pub fn client_size(own: &Own<'_>) -> Point {
    own.fragment.port(own.style)[1]
}

/// The size of cssom-view-1 §2 "scrolling area" of an element.
pub fn scroll_size(own: &Own<'_>) -> Point {
    let area = own.fragment.area(own.style);
    [0, 1].map(|axis: usize| area.to[axis] - area.from[axis])
}

/// The corner of what `client_size` is of, from that of the border box.
pub fn client_corner(own: &Own<'_>) -> Point {
    own.fragment.port(own.style)[0]
}

/// The corner of the padding box from that of the border box.
pub fn corner(style: &BoxStyle) -> Point {
    let [top, _, _, left] = style.border;
    [left, top]
}

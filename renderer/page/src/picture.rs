//! The picture of a page that rests, as a list for who draws it (docs/renderer-design.md §15 "The display list"). A frame's document is
//! painted behind that of its container and laid into its box.

use crate::{Pages, own_lines, selected, tasks};
use raster::list::{Moves, Node as Space};
use raster::path::Rect;
use raster::scroll_bar::Colors;
use renderer_base::Work;
use renderer_dom::{Changes, Kind, Node, Tree, shadow};
use renderer_faces::Shared;
use renderer_heap::{Mem, Ref, World};
use renderer_js::interpret::Interpreter;
use renderer_layout::fragment::Point;
use renderer_layout::lines::There;
use renderer_layout::place::Laid;
use renderer_layout::style::word;
use renderer_layout::unit::LayoutUnit;
pub use renderer_paint::Area as ScrollArea;
use renderer_paint::Caret;
use renderer_paint::{
    Changing, Filled, Highlight, Hole, Moving, NEAR, Page, Painted, Painter, Scrolls, Seen,
    Selected, bar_colors,
};
use renderer_web::animation::moving;
use renderer_web::boxes::{self, View};
use renderer_web::editing::{composition, frame_selection, text_finder};
use renderer_web::select::Answers;
use renderer_web::sheets::Styled;
use renderer_web::{
    canvas, document, frames, member, node, own_page, pace, picker, rendering, scheme, sheets,
    visibility, window,
};
use std::sync::Arc;
use std::task::Poll;

/// What a page shows.
pub struct Picture {
    pub painted: Painted,
    /// The page's size, which is the window's where it is smaller, that of the window, and how far the page is scrolled in it, in whole
    /// pixels.
    pub size: [u32; 2],
    pub window: [u32; 2],
    pub scrolled: [u32; 2],
    /// How wide the window's scroll bar at its right is, and how high the one below.
    pub bars: [u32; 2],
    pub bar_colors: Colors,
    /// The same for a window that is a frame in another.
    seen: Seen,
    /// How many turns of the person's wheel the page had when it was so, and where another one may be for something else than the
    /// window beside what `areas` says: rectangles in the spaces of transforms.
    pub wheels: u32,
    pub holds: Vec<(Rect, Space)>,
    /// For who gives the place of `Painted::writes` to an input method: see `composition::leaves`, and whether it is a password.
    pub composed: (u32, bool),
    /// See `own_lines`.
    pub lines: Vec<own_lines::Line>,
    /// Those of the painted boxes that a wheel scrolls.
    pub areas: Vec<ScrollArea>,
    /// What changes without another painting: of each animation its transform and its group, and the transforms of what sticks.
    pub moving: Vec<[Space; 2]>,
    pub stuck: Vec<u32>,
    /// Of each hole the scheme that what it shows has around it, and its zoom.
    schemes: Vec<(u16, f64)>,
    /// Whether it is of a document in a frame of another renderer, through which what is below that frame is seen.
    pub is_within: bool,
}

impl Picture {
    /// Of a document that has no box, as where its element has `display: none`: its window shows what is below all of a page.
    fn blank(window: [u32; 2], is_within: bool, wheels: u32) -> Picture {
        let side = |side: u32| LayoutUnit::of(side as f32);
        let whole = window.map(side);
        let nothing = Point::default();
        Picture {
            painted: Painted::default(),
            size: window,
            window,
            scrolled: [0; 2],
            bars: [0; 2],
            bar_colors: Colors::LIGHT,
            seen: Seen {
                port: [nothing, whole],
                whole,
                at: nothing,
                bars: nothing,
                is_left: false,
                colors: Colors::LIGHT,
            },
            wheels,
            holds: Vec::new(),
            composed: (0, false),
            lines: Vec::new(),
            areas: Vec::new(),
            moving: Vec::new(),
            stuck: Vec::new(),
            schemes: Vec::new(),
            is_within,
        }
    }
}

/// What is another in a picture that is as the one before but for some of its transforms and opacities.
#[derive(Default, Debug)]
pub struct Further {
    pub moves: Moves,
    /// As in a `Picture`.
    pub scrolled: [u32; 2],
    pub wheels: u32,
}

impl Further {
    /// That of a later moment on top of this.
    pub fn follow(&mut self, later: Further) {
        self.moves.follow(later.moves);
        (self.scrolled, self.wheels) = (later.scrolled, later.wheels);
    }
}

/// What of the pictures before the next one takes over.
#[derive(Default)]
pub struct Parts {
    painted: renderer_paint::Parts,
    blink: Blink,
}

/// The caret is seen and not seen by turns, from when it came to its place: FrameCaret.
///
/// Residual. Not covered: one that is set again to where it is, which Chrome shows from then on. The next diff builds: when the selection was
/// set last, in its own record. Absence shows as: a caret that is out of sight for a moment behind a press beside it.
#[derive(Clone, Copy, Default)]
struct Blink {
    caret: Option<Caret>,
    since: f64,
}

impl Blink {
    /// LayoutTheme::CaretBlinkInterval, in milliseconds.
    const INTERVAL: f64 = 500.0;

    fn comes(&mut self, caret: Option<Caret>, now: f64) {
        if self.caret != caret {
            *self = Blink { caret, since: now };
        }
    }

    /// Whether it is seen at a time, and in how many milliseconds that is otherwise.
    fn at(&self, now: f64) -> (bool, Option<f64>) {
        if !self.caret.is_some_and(|caret| caret.blinks) {
            return (true, None);
        }
        let turns = (now - self.since) / Blink::INTERVAL;
        let (turn, rest) = (turns.floor(), turns.fract());
        (turn % 2.0 == 0.0, Some((1.0 - rest) * Blink::INTERVAL))
    }
}

/// What the next pictures of a page are made of while nothing but animations and scrolls change it.
pub struct Motion {
    styled: Arc<Styled>,
    /// What moves of the page's own document and is seen, and the boxes that they change without another painting.
    seen: Vec<moving::Moves>,
    moving: Vec<Moving>,
    scrolls: Scrolls,
    /// The group of the caret, and whether it is seen.
    caret: Option<(u32, Blink, bool)>,
    /// From where to where the window goes, and as `Further` has them.
    ends: [Point; 2],
    last: ([u32; 2], u32),
    /// Where the window was, if what is far from there was left out.
    painted_at: Option<Point>,
    /// See `Pages::beside`, and how many changes the page's own document had.
    beside: Shows,
    count: u32,
    /// How often something in it was scrolled.
    scrolled: u32,
}

/// What a picture is of: another one is needed where one of these is another. How often the documents of the page and its frames changed,
/// something in them was scrolled, something was drawn on a canvas in them and an image of their styles came, and how many turns of the wheel
/// the page had.
pub type Shows = [u32; 5];

/// A page that is being painted, in its own world, in which nothing else goes on until it is.
#[derive(Default)]
pub struct Painting {
    /// Its document, and those of its frames, each behind the one that it stands in.
    all: Vec<One>,
    /// How many of them are painted.
    done: usize,
    /// Whether the page's own document has its boxes, and by then what the picture is of: see `Motion`.
    is_laid: bool,
    count: u32,
    scrolled: u32,
    /// See `One`: of the first of all.
    next: Option<f64>,
    motion: Option<Motion>,
    /// What was painted of the pictures before, which it takes over what is as before from.
    pub parts: Parts,
    /// The holes of those whose documents other renderers have, by the places of the documents that these are in.
    far: Vec<(usize, Hole, u32)>,
}

struct One {
    document: Ref<Node>,
    /// See `Picture`.
    is_within: bool,
    /// The place of the document around it, and the box there.
    within: Option<(usize, Hole)>,
    painter: Option<Painter>,
    canvases: canvas::Shown,
    /// What of it is selected, once that was asked.
    selected: Option<Option<Arc<Selected>>>,
    /// See `own_lines`, asked for with that.
    lines: Vec<own_lines::Line>,
    /// What it shows.
    shows: Option<Picture>,
    /// How many milliseconds later something in it that is seen is another by an animation alone.
    next: Option<f64>,
    motion: Option<Motion>,
}

impl One {
    fn new(document: Ref<Node>, within: Option<(usize, Hole)>, is_within: bool) -> One {
        One {
            document,
            is_within,
            within,
            painter: None,
            selected: None,
            lines: Vec::new(),
            canvases: canvas::Shown::default(),
            shows: None,
            next: None,
            motion: None,
        }
    }

    /// Goes on with it, in its realm. Ready with whether all that it needs is there.
    fn step(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        (faces, parts, work): (&Shared, &mut Parts, &mut Work),
    ) -> Poll<There> {
        let _zs = renderer_base::zz::scope(4);
        let zc = renderer_base::zz::cpu();
        let zstep = boxes::for_picture(interpreter, mem, work);
        renderer_base::zz::add(10, renderer_base::zz::cpu() - zc);
        let zc = renderer_base::zz::cpu();
        match zstep {
            Poll::Ready(There::Yes) => {}
            step => return step,
        }
        match canvas::for_picture(interpreter, mem, &mut self.canvases, work) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(true) => {}
            Poll::Ready(false) => return Poll::Ready(There::Comes),
        }
        let styled = sheets::styled(interpreter, mem);
        // Its painting asks it for the pictures of glyphs.
        let reads = member::thread(interpreter).images.take();
        let mem = &*mem;
        let store = interpreter.store;
        let frames = mem.get(mem.get(tasks::of(interpreter, mem)).frames);
        let images = boxes::images(interpreter, mem);
        // Not the empty one that a frame begins with.
        let is_around =
            || !frames::is_initial(interpreter, mem) && scheme::is_around(interpreter, mem);
        let around = (self.within.is_some() || self.is_within).then(is_around);
        let (mut ends, mut at) = ([Point::default(); 2], Point::default());
        let chosen = selected::ends(interpreter, mem, self.document);
        let found = text_finder::parts(interpreter, mem);
        let composed = composition::parts(interpreter, mem);
        let caret = frame_selection::caret(interpreter, mem);
        let writes = composition::place(interpreter, mem);
        let composed_before = (
            mem.get(window::site(interpreter, mem)).composed,
            writes.is_some_and(|(_, is_secret)| is_secret),
        );
        let writes = writes.map(|(place, _)| place);
        let is_own = own_page::is_one(interpreter, mem);
        let now = tasks::now(interpreter, mem);
        let mut waits = None;
        let answers = Answers::new(store, mem);
        let window = window::sizes(interpreter, mem).view;
        let step = boxes::view(interpreter, mem, &styled, |view| {
            let Some(view) = view else {
                if self.within.is_none() {
                    self.shows = Some(Picture::blank(window, self.is_within, frames.wheels));
                }
                return Poll::Ready(There::Yes);
            };
            let window = view.window();
            // Its left end is that of what the window can go to.
            let [first, _] = window.ends();
            let base = first.map(|side| LayoutUnit::ZERO - side);
            let size = window.whole().map(whole);
            let root = node::document_element(mem, self.document).some();
            let seen = Seen {
                port: [window.start, window.size],
                whole: window.whole(),
                at: [0, 1].map(|axis: usize| window.at[axis] - first[axis]),
                bars: view.laid().run.bars(),
                is_left: window.start[0] != LayoutUnit::ZERO,
                colors: root.map_or(Colors::LIGHT, |root| bar_colors(&view.style(root))),
            };
            let corner = window.start.map(|side| whole(side) as f32);
            let body = document::body(mem, self.document).some();
            if self.selected.is_none() {
                let page = (&*styled, &answers);
                let chosen_of = |ends| selected::selected(view.laid(), self.document, page, ends);
                let mut all = chosen.map(chosen_of).unwrap_or_default();
                let looks = [Highlight::FOUND, Highlight::FOUND_NOW];
                selected::adds(view.laid(), &found, looks, &mut all);
                let looks = [Highlight::COMPOSED, Highlight::COMPOSED_NOW];
                selected::adds(view.laid(), &composed, looks, &mut all);
                for (place, to) in [(caret, &mut all.caret), (writes, &mut all.writes)] {
                    match place.map_or(Ok(None), |place| {
                        selected::caret(&view, place, &mut faces.clone())
                    }) {
                        Ok(caret) => *to = caret,
                        Err(there) => return Poll::Ready(there),
                    }
                }
                if let Some(body) = body.filter(|_| is_own) {
                    match own_lines::all(&view, body, &mut faces.clone()) {
                        Ok(lines) => self.lines = lines,
                        Err(there) => return Poll::Ready(there),
                    }
                }
                if all.caret.is_some() {
                    parts.blink.comes(all.caret, now);
                }
                self.selected = Some((!all.is_empty()).then(|| Arc::new(all)));
            }
            let selected = self.selected.as_ref().expect("it was made");
            let has_caret = selected.as_ref().is_some_and(|all| all.caret.is_some());
            let (is_lit, wait) = match has_caret {
                true => parts.blink.at(now),
                false => (true, None),
            };
            waits = wait;
            let page = Page {
                around,
                is_lit,
                selected: selected.as_ref(),
                image: &|address: &str, by_cors| {
                    boxes::image(store, mem, images, (address, by_cors))
                },
                pictured: frames.pictured,
                pictures: &|of| reads.as_ref()?.glyph(of),
                look: &|r, part| boxes::look(store, mem, r, part),
                laid: Laid {
                    base,
                    ..view.laid()
                },
                body,
                canvas: Rect::new(
                    corner[0],
                    corner[1],
                    corner[0] + size[0] as f32,
                    corner[1] + size[1] as f32,
                ),
                canvases: &self.canvases,
                moves: &|r| {
                    let [is_mapped, is_faded] = moving::changing(store, mem, r)?;
                    // One in it that has its map or its opacity from it is another with each of its frames.
                    let mut inner = shadow::flat_children(store, mem, r);
                    if inner.any(|r| mem.get(r).is_a(Kind::Element) && view.style(r).takes) {
                        return None;
                    }
                    Some(Changing {
                        is_mapped,
                        is_faded,
                    })
                },
            };
            let painter = self.painter.get_or_insert_with(|| Painter::new(page));
            painter
                .step(page, &mut parts.painted, &mut faces.table(), work)
                .map(|painted| {
                    let holds = match frames.heeds_wheels {
                        0 => Vec::new(),
                        _ => vec![(Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32), None)],
                    };
                    let around = |hole: &Hole| {
                        let style = view.style(hole.of);
                        (scheme::within(&style, styled.schemes), style.zoom)
                    };
                    let schemes = painted.holes.iter().map(around).collect();
                    (ends, at) = (window.ends(), window.at);
                    let areas = painted.areas.iter().filter(|area| is_open(&view, area.of));
                    self.shows = Some(Picture {
                        areas: areas.cloned().collect(),
                        moving: Vec::new(),
                        stuck: painted.scrolls.stuck(),
                        schemes,
                        is_within: self.is_within,
                        wheels: frames.wheels,
                        holds,
                        composed: composed_before,
                        lines: std::mem::take(&mut self.lines),
                        painted,
                        size,
                        window: window.size.map(whole),
                        scrolled: seen.at.map(whole),
                        bars: seen.bars.map(whole),
                        bar_colors: seen.colors,
                        seen,
                    });
                    There::Yes
                })
        });
        member::thread(interpreter).images = reads;
        renderer_base::zz::add(11, renderer_base::zz::cpu() - zc);
        let zc = renderer_base::zz::cpu();
        if let Some(shows) = self.shows.as_mut().filter(|_| step.is_ready()) {
            let next = moving::next(interpreter, mem, &styled, &mut faces.clone());
            let (next, seen) = next.unzip();
            let all = next.into_iter().chain(waits);
            self.next = all.min_by(f64::total_cmp);
            let caret = shows.painted.caret;
            let blink = parts.blink;
            let all = seen.as_deref().unwrap_or_default();
            let own = shows.painted.moving.iter();
            let own = own.filter(|of| moving::has(mem, all, of.of));
            shows.moving = own.map(Moving::nodes).collect();
            self.motion = Some(Motion {
                styled,
                seen: seen.unwrap_or_default(),
                moving: std::mem::take(&mut shows.painted.moving),
                scrolls: std::mem::take(&mut shows.painted.scrolls),
                caret: caret.map(|group| (group, blink, blink.at(now).0)),
                ends,
                painted_at: shows.painted.is_part.then_some(at),
                last: (shows.scrolled, shows.wheels),
                beside: Shows::default(),
                count: 0,
                scrolled: 0,
            });
        }
        renderer_base::zz::add(12, renderer_base::zz::cpu() - zc);
        if step.is_ready() {
            use renderer_base::zz;
            zz::totals();
            zz::ops();
            let all = zz::dearest(false);
            let sum = |is: &dyn Fn(usize) -> bool| -> f64 {
                all.iter().filter(|of| is(of.0)).map(|of| of.2).sum()
            };
            let name = |at: usize| match at >= 1 << 15 {
                true => format!("machine{}", at - (1 << 15)),
                false => {
                    let native = store.tables.native(at as u32);
                    format!("{:?}.{}", native.home, native.name)
                }
            };
            zz::say(&format!(
                "M at {:.0} script {:.1} natives {:.1} machines {:.1} | {}",
                zz::now(),
                zz::script() as f64 / 1e6,
                sum(&|at| at < 1 << 15),
                sum(&|at| at >= 1 << 15),
                all.iter()
                    .take(45)
                    .map(|(at, count, ms)| format!("{}:{count}:{ms:.1}", name(*at)))
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
            zz::say(&format!(
                "P at {:.0} doc {:?} boxes {:.2} paint {:.2} moving {:.2}",
                zz::now(),
                self.document,
                zz::take(10),
                zz::take(11),
                zz::take(12)
            ));
        }
        step
    }
}

fn whole(of: LayoutUnit) -> u32 {
    of.round().pixels().max(0.0) as u32
}

/// Whether a wheel scrolls a box.
fn is_open(view: &View<'_>, r: Ref<Node>) -> bool {
    let style = view.style(r);
    let is_open = ["overflow-x", "overflow-y"].map(|axis| {
        let axis = word(&style, axis);
        matches!(axis, "auto" | "scroll")
    });
    let goes = view.scroller(r).map(|port| port.goes());
    goes.is_some_and(|goes| (0..2).any(|axis| is_open[axis] && goes[axis]))
}

/// One that another takes the place of has another count, so that a sum alone would not tell.
fn mix(all: u32, own: u32) -> u32 {
    all.wrapping_mul(0x0100_0193) ^ own.wrapping_add(1)
}

/// The same as `Pages::shows` but for how often the page's own document changed or something in it was scrolled, and for the wheel.
fn beside(interpreter: &Interpreter<'_>, mem: &Mem) -> Shows {
    let frames = mem.get(mem.get(tasks::of(interpreter, mem)).frames);
    let drawn = mem.get(window::site(interpreter, mem)).drawn;
    let own = [0, 0, drawn, frames.pictured];
    let inner = frames::documents(interpreter, mem).into_iter();
    let all = inner.fold(own, |all, (document, [scrolled, drawn, pictured])| {
        [
            mix(all[0], Changes::count(mem, document)),
            mix(all[1], scrolled),
            mix(all[2], drawn),
            mix(all[3], pictured),
        ]
    });
    let [changes, scrolls, draws, images] = all;
    [changes, scrolls, draws, images, 0]
}

impl Pages<'_> {
    /// Brings the animations of the page and its frames to its time without a frame that they hear of, for who looks at it.
    pub fn moves(&mut self, world: &mut World, number: u32) {
        self.at_root(world, number, |interpreter, mem| {
            for (document, _) in frames::documents(interpreter, mem) {
                frames::within_that_of(interpreter, mem, document, rendering::moves);
            }
            rendering::moves(interpreter, mem);
        });
    }

    /// Whether the document of this number is there: see `Pages::feed`.
    pub fn has_document(&mut self, world: &mut World, number: u32) -> bool {
        self.at_root(world, number, |_, _| ()).is_some()
    }

    /// Does this in the window of the document of this number: see `Pages::feed`. None where that is gone.
    fn at_root<R>(
        &mut self,
        world: &mut World,
        number: u32,
        run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
    ) -> Option<R> {
        self.interpreter.stand(&world.mem, Self::own_path(world));
        let mut roots = frames::roots(&self.interpreter, &world.mem).into_iter();
        let frame = roots.find(|frame| world.mem.get(*frame).shown == number)?;
        let (interpreter, mem) = (&mut self.interpreter, &mut world.mem);
        Some(frames::inside(interpreter, mem, frame, run))
    }

    /// What of the last picture of a document is another by now, where the next one is no more than that, and how many milliseconds later
    /// something is again.
    pub fn follows(
        &mut self,
        world: &mut World,
        number: u32,
        motion: &mut Motion,
        faces: &Shared,
    ) -> Option<(Option<Further>, Option<f64>)> {
        let follows = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            motion.goes_on(interpreter, mem, faces)
        };
        self.at_root(world, number, follows)?
    }

    /// What a picture of a document would be of, or none while it is render-blocked or hidden, or where it is gone.
    pub fn shows(&mut self, world: &mut World, number: u32) -> Option<Shows> {
        let shows = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            let document = window::document(interpreter, mem);
            let mut shows = beside(interpreter, mem);
            let frames = mem.get(mem.get(tasks::of(interpreter, mem)).frames);
            shows[0] = mix(shows[0], Changes::count(mem, document));
            shows[1] = mix(shows[1], frames.scrolled);
            shows[4] = frames.wheels;
            let waits = tasks::is_render_blocked(interpreter, mem)
                || visibility::is_hidden(interpreter, mem)
                || picker::waits(interpreter, mem);
            (!waits).then_some(shows)
        };
        self.at_root(world, number, shows)?
    }

    /// Has a document have a frame at the next beat. Whether it had none to come.
    pub fn asks_frame(&mut self, world: &mut World, number: u32) -> bool {
        let asks = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            let is_new = !pace::is_framed(interpreter, mem);
            rendering::ask(interpreter, mem);
            is_new && pace::is_framed(interpreter, mem)
        };
        self.at_root(world, number, asks).unwrap_or_default()
    }

    /// A picture of a document is made, which took a part of the time of its frame.
    pub fn is_painted(&mut self, world: &mut World, number: u32) {
        self.interpreter.real = self.now.unwrap_or(f64::NEG_INFINITY);
        self.at_root(world, number, |interpreter, mem| {
            pace::is_over(interpreter, mem)
        });
    }

    /// Goes on with the picture of a document. Ready with none where a font comes first, or where there is none at all.
    pub fn paint(
        &mut self,
        world: &mut World,
        number: u32,
        painting: &mut Painting,
        faces: &Shared,
        work: &mut Work,
    ) -> Poll<Option<Picture>> {
        let paint = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            painting.goes_on(interpreter, mem, faces, work)
        };
        let painted = self.at_root(world, number, paint);
        painted.unwrap_or(Poll::Ready(None))
    }
}

impl Motion {
    /// See `Pages::follows`.
    fn goes_on(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        faces: &Shared,
    ) -> Option<(Option<Further>, Option<f64>)> {
        let motion = self;
        let document = window::document(interpreter, mem);
        if beside(interpreter, mem) != motion.beside {
            return None;
        }
        let changed = rendering::moved_since(interpreter, mem, motion.count)?;
        motion.count = Changes::count(mem, document);
        let mut moves = Moves::default();
        let answers = Answers::new(interpreter.store, mem);
        for r in changed {
            let Some(own) = motion.moving.iter().find(|own| own.of == r) else {
                if moving::has(mem, &motion.seen, r) {
                    return None;
                }
                continue;
            };
            let style = motion.styled.moved(&answers, r)?;
            if !own.follows(&style.laid(), &mut moves) {
                return None;
            }
        }
        answers.settled().ok()?;
        let frames = mem.get(mem.get(tasks::of(interpreter, mem)).frames);
        let was = std::mem::replace(&mut motion.scrolled, frames.scrolled);
        let mut last = (motion.last.0, frames.wheels);
        let is_scrolled = was != frames.scrolled;
        if is_scrolled {
            let at = boxes::scrolled_at(interpreter, mem);
            let window = at(document);
            let far = |was: Point| {
                let gone = [0, 1].map(|axis: usize| (window[axis] - was[axis]).pixels().abs());
                gone.iter().any(|by| *by > NEAR / 2.0)
            };
            if motion.painted_at.is_some_and(far) {
                return None;
            }
            let [first, end] = motion.ends;
            last.0 = [0, 1].map(|axis: usize| {
                whole(window[axis].max(first[axis]).min(end[axis]) - first[axis])
            });
            if !motion.scrolls.follows(at, window, &mut moves) {
                return None;
            }
        }
        let next = match is_scrolled {
            false => moving::goes_on(interpreter, mem, &motion.seen),
            // Others are seen now.
            true => {
                let next = moving::next(interpreter, mem, &motion.styled, &mut faces.clone());
                let (next, seen) = next.unzip();
                motion.seen = seen.unwrap_or_default();
                next
            }
        };
        let mut waits = None;
        if let Some((group, blink, was)) = &mut motion.caret {
            let (is_lit, wait) = blink.at(tasks::now(interpreter, mem));
            if std::mem::replace(was, is_lit) != is_lit {
                let opacity = if is_lit { 1.0 } else { 0.0 };
                moves.opacities.push((*group, opacity));
            }
            waits = wait;
        }
        let next = next.into_iter().chain(waits).min_by(f64::total_cmp);
        let is_same = moves == Moves::default() && last == motion.last;
        motion.last = last;
        let further = (!is_same).then_some(Further {
            moves,
            scrolled: last.0,
            wheels: last.1,
        });
        Some((further, next))
    }
}

impl Painting {
    /// See `Pages::paint`.
    fn goes_on(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        faces: &Shared,
        work: &mut Work,
    ) -> Poll<Option<Picture>> {
        let painting = self;
        if painting.all.is_empty() {
            let document = window::document(interpreter, mem);
            let is_within = !frames::is_outermost(interpreter, mem);
            painting.all.push(One::new(document, None, is_within));
        }
        if !painting.is_laid {
            // Its animations are brought to its time first, which is a change of the document.
            match boxes::for_picture(interpreter, mem, work) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(There::Yes) => {}
                Poll::Ready(_) => return Poll::Ready(None),
            }
            painting.is_laid = true;
            painting.count = Changes::count(mem, window::document(interpreter, mem));
            let frames = mem.get(tasks::of(interpreter, mem)).frames;
            painting.scrolled = mem.get(frames).scrolled;
        }
        while painting.done < painting.all.len() {
            let own = painting.done;
            let (one, parts) = (&mut painting.all[own], &mut painting.parts);
            let step = frames::within_that_of(
                interpreter,
                mem,
                one.document,
                |interpreter, mem| match own != 0 && tasks::is_render_blocked(interpreter, mem) {
                    true => Poll::Ready(There::Yes),
                    false => one.step(interpreter, mem, (faces, &mut *parts, work)),
                },
            );
            match step {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(There::Yes) => {}
                Poll::Ready(There::Comes | There::Never) => return Poll::Ready(None),
            }
            if faces.table().takes_late() {
                // Nothing of it stays for the next one.
                parts.painted = Default::default();
                return Poll::Ready(None);
            }
            let shows = one.shows.as_mut();
            let holes = shows.map(|of| {
                let holes = std::mem::take(&mut of.painted.holes);
                holes.into_iter().zip(std::mem::take(&mut of.schemes))
            });
            for (hole, (scheme, zoom)) in holes.into_iter().flatten() {
                if let Some(number) = frames::far_at(interpreter, mem, hole.of) {
                    let of = painting.all[own].shows.as_mut();
                    if !frames::is_free(interpreter, mem, hole.of) {
                        of.expect("it has a hole")
                            .holds
                            .push((hole.area, hole.space()));
                    }
                    painting.far.push((own, hole, number));
                    continue;
                }
                let shown =
                    frames::pictured(interpreter, mem, hole.of, (hole.size(), zoom), scheme);
                let inner = shown.map(|document| One::new(document, Some((own, hole)), false));
                painting.all.extend(inner);
            }
            let one = &mut painting.all[own];
            let all = painting.next.into_iter().chain(one.next);
            painting.next = all.min_by(f64::total_cmp);
            let motion = one.motion.take().map(|motion| Motion {
                count: painting.count,
                scrolled: painting.scrolled,
                ..motion
            });
            if own == 0 {
                let document = window::document(interpreter, mem);
                debug_assert_eq!(
                    Changes::count(mem, document),
                    painting.count,
                    "a page is not changed while it is painted"
                );
                painting.motion = motion;
            } else if one.next.is_some() {
                // What moves in a frame has the page painted.
                painting.motion = None;
            }
            painting.done += 1;
        }
        if let Some(motion) = &mut painting.motion {
            motion.beside = beside(interpreter, mem);
        }
        painting.parts.painted.turn();
        Poll::Ready(painting.whole())
    }

    /// How many milliseconds after what it shows something of that is another by an animation alone, and what the pictures up to another
    /// change are made of.
    pub fn moves(&mut self) -> (Option<f64>, Option<Motion>) {
        (self.next, self.motion.take())
    }

    /// The picture of the page with those of its frames in it.
    fn whole(&mut self) -> Option<Picture> {
        // Each stands behind the one that it is laid into, so the last goes first.
        let mut into: Vec<Vec<(Hole, Picture)>> = Vec::new();
        into.resize_with(self.all.len(), Vec::new);
        while let Some(One { within, shows, .. }) = self.all.pop() {
            let filled = into.pop().expect("as many as there are");
            let own = self.all.len();
            let far = self.far.extract_if(.., |(at, ..)| *at == own);
            let far: Vec<(Hole, u32)> = far.map(|(_, hole, number)| (hole, number)).collect();
            let shows = shows.map(|mut of| {
                let near = filled.into_iter().map(|(hole, inner)| {
                    let is_larger = (0..2).any(|axis| inner.size[axis] > hole.size()[axis]);
                    if is_larger || !inner.holds.is_empty() || !inner.areas.is_empty() {
                        of.holds.push((hole.area, hole.space()));
                    }
                    (hole, Filled::Here(inner.painted.into(), inner.seen))
                });
                let mut all: Vec<_> = near.collect();
                let far = far.into_iter();
                all.extend(far.map(|(hole, number)| (hole, Filled::Elsewhere(number))));
                of.painted.fill(all);
                of
            });
            match (within, shows) {
                (Some((around, hole)), Some(of)) => into[around].push((hole, of)),
                (Some(_), None) => {}
                (None, shows) => return shows,
            }
        }
        None
    }
}

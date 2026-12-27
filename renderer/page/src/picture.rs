//! The picture of a page that rests, as a list for who draws it (docs/renderer-design.md §15 "The display list"). A frame's document is
//! painted behind that of its container and laid into its box.
//!
//! Residual. Not covered: a list by parts that stay over a change, so each picture is made of the whole page; the document of a frame that
//! another renderer has; and the scroll bars of a frame. The next diffs build: the list of a fragment, found by the fragment; the box of
//! such a frame in the list, in which who draws it lays the other renderer's picture; and the bars of a hole. Absence shows as: a page of
//! much text that answers late, an empty box where an advertisement stands, and a frame that scrolls without a bar.

use crate::{Pages, tasks};
use raster::list::{Moves, Node as Space};
use raster::path::Rect;
use raster::scroll_bar::Colors;
use renderer_base::Work;
use renderer_dom::{Changes, Node};
use renderer_faces::Shared;
use renderer_heap::{Mem, Ref, World};
use renderer_js::interpret::Interpreter;
use renderer_layout::fragment::Point;
use renderer_layout::lines::There;
use renderer_layout::place::Laid;
use renderer_layout::style::word;
use renderer_layout::unit::LayoutUnit;
pub use renderer_paint::{Area as ScrollArea, Parts};
use renderer_paint::{
    Caret, Changing, Hole, Moving, Page, Painted, Painter, Scrolls, Seen, bar_colors,
};
use renderer_web::animation::moving;
use renderer_web::boxes::{self, View};
use renderer_web::select::Answers;
use renderer_web::sheets::Styled;
use renderer_web::{canvas, document, frames, member, node, rendering, scheme, sheets, window};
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
    /// Those of the painted boxes that a wheel scrolls.
    pub areas: Vec<ScrollArea>,
    /// What changes without another painting: of each animation its transform and its group, and the transforms of what sticks.
    pub moving: Vec<[Space; 2]>,
    pub stuck: Vec<u32>,
    /// Of each hole the scheme that what it shows has around it.
    schemes: Vec<u16>,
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

/// What the next pictures of a page are made of while nothing but animations and scrolls change it.
pub struct Motion {
    styled: Arc<Styled>,
    /// What moves of the page's own document and is seen, and the boxes that they change without another painting.
    seen: Vec<moving::Moves>,
    moving: Vec<Moving>,
    scrolls: Scrolls,
    /// From where to where the window goes, and as `Further` has them.
    ends: [Point; 2],
    last: ([u32; 2], u32),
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

/// A page that is being painted, in a world forked from the page's for that alone.
#[derive(Default)]
pub struct Painting {
    /// Its document, and those of its frames, each behind the one that it stands in.
    all: Vec<One>,
    /// How many of them are painted.
    done: usize,
    /// See `Motion`: what it is of.
    beside: Shows,
    count: u32,
    scrolled: u32,
    /// See `One`: of the first of all.
    next: Option<f64>,
    motion: Option<Motion>,
    /// What was painted of the pictures before, which it takes over what is as before from.
    pub parts: Parts,
}

struct One {
    document: Ref<Node>,
    /// The place of the document around it, and the box there.
    within: Option<(usize, Hole)>,
    painter: Option<Painter>,
    canvases: canvas::Shown,
    is_begun: bool,
    /// What it shows.
    shows: Option<Picture>,
    /// How many milliseconds later something in it that is seen is another by an animation alone.
    next: Option<f64>,
    motion: Option<Motion>,
}

impl One {
    fn new(document: Ref<Node>, within: Option<(usize, Hole)>) -> One {
        One {
            document,
            within,
            painter: None,
            canvases: canvas::Shown::default(),
            is_begun: false,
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
        if !std::mem::replace(&mut self.is_begun, true) {
            boxes::part_for_picture(interpreter, mem);
        }
        match boxes::for_picture(interpreter, mem, work) {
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
        let around = self.within.is_some().then(is_around);
        let mut ends = [Point::default(); 2];
        let step = boxes::view(interpreter, mem, &styled, |view| {
            let Some(view) = view else {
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
            let caret = boxes::caret(store, mem, self.document);
            let page = Page {
                around,
                caret: caret.map(|(of, at)| Caret { of, at }),
                image: &|address: &str, by_cors| {
                    boxes::image(store, mem, images, (address, by_cors))
                },
                pictured: frames.pictured,
                pictures: &|of| reads.as_ref()?.glyph(of),
                look: &|r| boxes::look(store, mem, r),
                laid: Laid {
                    base,
                    ..view.laid()
                },
                body: document::body(mem, self.document).some(),
                canvas: Rect::new(
                    corner[0],
                    corner[1],
                    corner[0] + size[0] as f32,
                    corner[1] + size[1] as f32,
                ),
                canvases: &self.canvases,
                moves: &|r| {
                    let [is_mapped, is_faded] = moving::changing(store, mem, r)?;
                    Some(Changing {
                        is_mapped,
                        is_faded,
                    })
                },
            };
            let painter = self.painter.get_or_insert_with(|| Painter::new(page));
            painter
                .step(page, parts, &mut faces.table(), work)
                .map(|painted| {
                    let holds = match frames.heeds_wheels {
                        0 => Vec::new(),
                        _ => vec![(Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32), None)],
                    };
                    let around = |hole: &Hole| scheme::within(&view.style(hole.of), styled.schemes);
                    let schemes = painted.holes.iter().map(around).collect();
                    ends = window.ends();
                    let areas = painted.areas.iter().filter(|area| is_open(&view, area.of));
                    self.shows = Some(Picture {
                        areas: areas.cloned().collect(),
                        moving: Vec::new(),
                        stuck: painted.scrolls.stuck(),
                        schemes,
                        wheels: frames.wheels,
                        holds,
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
        if let Some(shows) = self.shows.as_mut().filter(|_| step.is_ready()) {
            let next = moving::next(interpreter, mem, &styled, &mut faces.clone());
            let (next, seen) = next.unzip();
            self.next = next;
            let all = seen.as_deref().unwrap_or_default();
            let own = shows.painted.moving.iter();
            let own = own.filter(|of| moving::has(mem, all, of.of));
            shows.moving = own.map(Moving::nodes).collect();
            self.motion = Some(Motion {
                styled,
                seen: seen.unwrap_or_default(),
                moving: std::mem::take(&mut shows.painted.moving),
                scrolls: std::mem::take(&mut shows.painted.scrolls),
                ends,
                last: (shows.scrolled, shows.wheels),
                beside: Shows::default(),
                count: 0,
                scrolled: 0,
            });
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
    pub fn moves(&mut self, world: &mut World) {
        let interpreter = &mut self.interpreter;
        interpreter.stand(&world.mem, Self::path(world));
        let document = world.mem.get(world.anchor::<crate::Page>()).document;
        let mem = &mut world.mem;
        for (document, _) in frames::documents(interpreter, mem) {
            frames::within_that_of(interpreter, mem, document, rendering::moves);
        }
        frames::within_that_of(interpreter, mem, document, rendering::moves);
    }

    /// What of the last picture is another by now, where the next one is no more than that, and how many milliseconds later something is
    /// again.
    pub fn follows(
        &mut self,
        world: &mut World,
        motion: &mut Motion,
        faces: &Shared,
    ) -> Option<(Option<Further>, Option<f64>)> {
        let interpreter = &mut self.interpreter;
        interpreter.stand(&world.mem, Self::path(world));
        let document = world.mem.get(world.anchor::<crate::Page>()).document;
        let mem = &mut world.mem;
        if beside(interpreter, mem) != motion.beside {
            return None;
        }
        let since = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            rendering::moved_since(interpreter, mem, motion.count)
        };
        let changed = frames::within_that_of(interpreter, mem, document, since)?;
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
            if !own.follows(&style, &mut moves) {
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
            let [first, end] = motion.ends;
            last.0 = [0, 1].map(|axis: usize| {
                whole(window[axis].max(first[axis]).min(end[axis]) - first[axis])
            });
            if !motion.scrolls.follows(at, window, &mut moves) {
                return None;
            }
        }
        let next = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
            if !is_scrolled {
                return moving::goes_on(interpreter, mem, &motion.seen);
            }
            // Others are seen now.
            let next = moving::next(interpreter, mem, &motion.styled, &mut faces.clone());
            let (next, seen) = next.unzip();
            motion.seen = seen.unwrap_or_default();
            next
        };
        let next = frames::within_that_of(interpreter, mem, document, next);
        let is_same = moves == Moves::default() && last == motion.last;
        motion.last = last;
        let further = (!is_same).then_some(Further {
            moves,
            scrolled: last.0,
            wheels: last.1,
        });
        Some((further, next))
    }

    /// What a picture of the page would be of, or none while it is render-blocked.
    pub fn shows(&self, world: &World) -> Option<Shows> {
        let mem = &world.mem;
        let interpreter = &self.interpreter;
        let document = mem.get(world.anchor::<crate::Page>()).document;
        let mut shows = beside(interpreter, mem);
        let frames = mem.get(mem.get(tasks::of(interpreter, mem)).frames);
        shows[0] = mix(shows[0], Changes::count(mem, document));
        shows[1] = mix(shows[1], frames.scrolled);
        shows[4] = frames.wheels;
        (!tasks::is_render_blocked(interpreter, mem)).then_some(shows)
    }

    /// Goes on with the picture. Ready with none where a font comes first, or where there is none at all.
    pub fn paint(
        &mut self,
        world: &mut World,
        painting: &mut Painting,
        faces: &Shared,
        work: &mut Work,
    ) -> Poll<Option<Picture>> {
        let interpreter = &mut self.interpreter;
        interpreter.stand(&world.mem, Self::path(world));
        if painting.all.is_empty() {
            let document = world.mem.get(world.anchor::<crate::Page>()).document;
            painting.all.push(One::new(document, None));
            painting.beside = beside(interpreter, &world.mem);
            painting.count = Changes::count(&world.mem, document);
            let frames = world.mem.get(tasks::of(interpreter, &world.mem)).frames;
            painting.scrolled = world.mem.get(frames).scrolled;
        }
        let mem = &mut world.mem;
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
            let shows = one.shows.as_mut();
            let holes = shows.map(|of| {
                let holes = std::mem::take(&mut of.painted.holes);
                holes.into_iter().zip(std::mem::take(&mut of.schemes))
            });
            for (hole, scheme) in holes.into_iter().flatten() {
                let shown = frames::pictured(interpreter, mem, hole.of, hole.size(), scheme);
                let inner = shown.map(|document| One::new(document, Some((own, hole))));
                painting.all.extend(inner);
            }
            let one = &mut painting.all[own];
            let all = painting.next.into_iter().chain(one.next);
            painting.next = all.min_by(f64::total_cmp);
            let motion = one.motion.take().map(|motion| Motion {
                beside: painting.beside,
                count: painting.count,
                scrolled: painting.scrolled,
                ..motion
            });
            if own == 0 {
                painting.motion = motion;
            } else if one.next.is_some() {
                // What moves in a frame has the page painted.
                painting.motion = None;
            }
            painting.done += 1;
        }
        painting.parts.turn();
        Poll::Ready(painting.whole())
    }
}

impl Painting {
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
            let mut filled = into.pop().expect("as many as there are");
            // They came from the last to the first.
            filled.reverse();
            let shows = shows.map(|mut of| {
                let filled = filled.into_iter().map(|(hole, inner)| {
                    let is_larger = (0..2).any(|axis| inner.size[axis] > hole.size()[axis]);
                    if is_larger || !inner.holds.is_empty() || !inner.areas.is_empty() {
                        of.holds.push((hole.area, hole.space()));
                    }
                    (hole, inner.painted, inner.seen)
                });
                of.painted.fill(filled.collect());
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

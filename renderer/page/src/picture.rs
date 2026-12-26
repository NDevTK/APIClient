//! The picture of a page that rests, as a list for who draws it (docs/renderer-design.md §15 "The display list").
//!
//! Residual. Not covered: a list by parts that stay over a change, and layers, so each picture is made of the whole page and a box that
//! is `fixed` moves with the page where the window scrolls. The next diffs build: the list of a fragment, found by the fragment; and
//! the tree of scroll areas. Absence shows as: a page of much text that answers late, and a header that leaves the window.

use crate::{Pages, tasks};
use raster::path::Rect;
use renderer_base::Work;
use renderer_dom::Changes;
use renderer_faces::Shared;
use renderer_heap::World;
use renderer_layout::lines::There;
use renderer_layout::style::word;
use renderer_layout::unit::LayoutUnit;
use renderer_paint::{Caret, Page, Painted, Painter};
use renderer_web::boxes::{self, View};
use renderer_web::{document, sheets};
use std::task::Poll;

/// What a page shows.
pub struct Picture {
    pub painted: Painted,
    /// The page's size, which is the window's where it is smaller, and how far its scripts scrolled it, in whole pixels.
    pub size: [u32; 2],
    pub scrolled: [u32; 2],
    /// How many turns of the person's wheel the page had when it was so, and where another one may be for something else than the
    /// window: left, top, right and bottom of each part.
    pub wheels: u32,
    pub holds: Vec<[u32; 4]>,
}

/// What a picture is of: another one is needed where one of these is another. How often the document changed and something in it was
/// scrolled, and how many turns of the wheel it had.
pub type Shows = [u32; 3];

/// A page that is being painted, in a world forked from the page's for that alone.
#[derive(Default)]
pub struct Painting {
    began: bool,
    painter: Option<Painter>,
}

fn whole(of: LayoutUnit) -> u32 {
    of.round().pixels().max(0.0) as u32
}

/// The parts of the page whose boxes a wheel scrolls.
fn holding(view: &View<'_>, painted: &Painted, size: [u32; 2]) -> Vec<[u32; 4]> {
    let scrolls = |r| {
        let style = view.style(r);
        let is_open = ["overflow-x", "overflow-y"].map(|axis| {
            let axis = word(&style, axis);
            matches!(axis, "auto" | "scroll")
        });
        let most = view.scroller(r).map(|port| port.most());
        most.is_some_and(|most| (0..2).any(|axis| is_open[axis] && most[axis] > LayoutUnit::ZERO))
    };
    let cuts = painted.cuts.iter().filter(|(r, _)| scrolls(*r));
    let side = |of: f32, most: u32| (of.max(0.0) as u32).min(most);
    cuts.map(|(_, at)| {
        [
            side(at.left, size[0]),
            side(at.top, size[1]),
            side(at.right, size[0]),
            side(at.bottom, size[1]),
        ]
    })
    .collect()
}

impl Pages<'_> {
    /// The number of the last change of what the page shows, or none while a style sheet that it waits for holds its picture up:
    /// HTML §4.2.4 "render-blocking".
    pub fn shows(&self, world: &World) -> Option<Shows> {
        let mem = &world.mem;
        let tasks = mem.get(tasks::of(&self.interpreter, mem));
        let frames = mem.get(tasks.frames);
        let document = mem.get(world.anchor::<crate::Page>()).document;
        let shows = [
            Changes::count(mem, document),
            frames.scrolled,
            frames.wheels,
        ];
        (!tasks::is_render_blocked(&self.interpreter, mem)).then_some(shows)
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
        if !std::mem::replace(&mut painting.began, true) {
            boxes::part_for_picture(interpreter, &mut world.mem);
        }
        match boxes::for_picture(interpreter, &mut world.mem, work) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(There::Yes) => {}
            Poll::Ready(There::Comes | There::Never) => return Poll::Ready(None),
        }
        let styled = sheets::styled(interpreter, &mut world.mem);
        let mem = &world.mem;
        let of = mem.get(world.anchor::<crate::Page>()).document;
        let store = interpreter.store;
        let frames = mem.get(mem.get(tasks::of(interpreter, mem)).frames);
        boxes::view(interpreter, mem, &styled, |view| {
            let Some(view) = view else {
                return Poll::Ready(None);
            };
            let window = view.window();
            let size = [0, 1].map(|axis: usize| whole(window.area[axis].max(window.size[axis])));
            let page = Page {
                caret: boxes::caret(store, mem, of).map(|(of, at)| Caret { of, at }),
                look: &|r| boxes::look(store, mem, r),
                laid: view.laid(),
                body: document::body(mem, of).some(),
                canvas: Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32),
            };
            let painter = painting.painter.get_or_insert_with(|| Painter::new(page));
            let step = painter.step(page, &mut faces.table(), work);
            step.map(|painted| {
                let holds = match frames.heeds_wheels {
                    0 => holding(&view, &painted, size),
                    _ => vec![[0, 0, size[0], size[1]]],
                };
                Some(Picture {
                    wheels: frames.wheels,
                    holds,
                    painted,
                    size,
                    scrolled: window.at.map(whole),
                })
            })
        })
    }
}

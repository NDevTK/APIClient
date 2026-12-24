//! A page's boxes to a picture's items, in the order that order.rs gives.
//!
//! Residual. Not covered: what `Painted::gaps` names, each of which is left out of the picture; pictures; and scrolling, so a page stands
//! at its beginning. The next diffs build: pictures with their pixels; corners, shadows and pictures behind a box; transforms and opacity
//! as nodes of the list. Absence shows as: a gap beside the picture, and an area that is empty.

use crate::border;
use crate::corners::Rounded;
use crate::decoration;
use crate::glyphs;
use crate::order::{Atomic, Clip, Contents, Context, Found, Lines, Positioned, Space, Unit, Walk};
use crate::style::{color, is, is_visible, opacity, unpainted};
use raster::list::{self, Item, List, Paint, Shape};
use raster::matrix::Matrix;
use raster::path::{Rect, Rule};
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_css::transform;
use renderer_dom::{Node, Tree};
use renderer_faces::FaceTable;
use renderer_heap::Ref;
use renderer_layout::fragment::{Away, Line, Parts, Piece, Point, Shows};
use renderer_layout::lines::Faces;
use renderer_layout::place::{Laid, Within};
use renderer_layout::tree::{Content, Item as OfText};
use renderer_layout::unit::LayoutUnit;
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;
use std::task::Poll;

/// The space and the clip that an item is painted in.
type In = (Space, Option<u32>);

/// A page that is laid out.
#[derive(Clone, Copy)]
pub struct Page<'a> {
    pub laid: Laid<'a>,
    /// The `body`, whose background is the page's where the root has none.
    pub body: Option<Ref<Node>>,
    /// The area that the page's background fills.
    pub canvas: Rect,
}

#[derive(Default, Debug)]
pub struct Painted {
    pub list: List,
    /// What was left out or drawn as something else, since it is not built.
    pub gaps: BTreeSet<&'static str>,
}

/// What is to be painted next, one box or one piece of a line at a time.
enum Task {
    Walk(Box<Walk>),
    /// The blocks of a group from the one to before the other.
    Blocks(Rc<Context>, u32, Range<usize>),
    Floats(Rc<Context>, u32, usize),
    /// Of a group the box with lines, the line and the piece.
    Lines(Rc<Context>, u32, [usize; 3]),
    Positioned(Rc<Context>, Range<usize>),
}

pub struct Painter {
    painted: Painted,
    found: Found,
    /// The next one last.
    tasks: Vec<Task>,
    /// Whether the page's own background was painted, and whose it was.
    canvas: Option<Option<Ref<Node>>>,
    /// What each group of the list has.
    held: Vec<Held>,
    has_text: bool,
}

/// What a group has, and where it began.
struct Held {
    place: In,
    has: Has,
}

#[derive(Clone, Copy)]
enum Has {
    Nothing,
    Item(usize),
    More,
}

/// LayoutUnit::Round: the whole pixel nearest to a place.
fn snapped(v: LayoutUnit) -> f32 {
    (v + LayoutUnit::whole(1).half()).floor().float()
}

/// ToPixelSnappedRect: the whole pixels of a box, whose edges are rounded each.
pub fn pixels(at: Point, size: Point) -> Rect {
    let end = [at[0] + size[0], at[1] + size[1]].map(snapped);
    let at = at.map(snapped);
    Rect::new(at[0], at[1], end[0], end[1])
}

fn background(style: &Style) -> Option<[u8; 4]> {
    color(style, "background-color").filter(|color| color[3] > 0)
}

impl Painter {
    pub fn new(page: Page<'_>) -> Painter {
        let boxes = page.laid.boxes;
        let mut root = boxes.root.map(|of| Unit {
            of,
            fragment: page.laid.run.fragment(),
            shown: boxes.first_shown,
            at: page.laid.run.corner(
                page.laid.contents,
                page.laid.layouter.get(page.laid.run.fragment()),
            ),
            clip: None,
            decoration: None,
            space: Space::default(),
            within: Within::default(),
        });
        let mut found = Found::default();
        if let Some(root) = &mut root {
            let laid = page.laid;
            let document = laid.mem.get(root.shown(laid).of).owner();
            let origin = |away: &Away| laid.window(away, document);
            root.within = laid.outside(document);
            let place = (None, root.within);
            found.hold(laid, root.shown, &laid.run.away, origin, place);
        }
        Painter {
            painted: Painted::default(),
            found,
            tasks: root
                .map(|root| Task::Walk(Box::new(Walk::new(root))))
                .into_iter()
                .collect(),
            canvas: None,
            held: Vec::new(),
            has_text: false,
        }
    }

    /// Goes on. Ready with the picture's list once all is painted.
    pub fn step(
        &mut self,
        page: Page<'_>,
        faces: &mut FaceTable,
        work: &mut Work,
    ) -> Poll<Painted> {
        if self.canvas.is_none() {
            self.canvas = Some(self.paint_canvas(page));
        }
        while let Some(task) = self.tasks.pop() {
            if work.is_done() {
                self.tasks.push(task);
                return Poll::Pending;
            }
            work.charge(1);
            self.go(page.laid, task, faces, work);
        }
        let clip = |clip: &Clip| {
            let (own, size) = (clip.of.style(page.laid), clip.of.fragment(page.laid).size);
            // css-overflow-3 §3.2: the edge of the padding box, round where the border is.
            let area = pixels(clip.of.at, size);
            let outer = match &clip.of.shown(page.laid).style {
                Some(style) => Rounded::of(style, area, size.map(LayoutUnit::float)),
                None => Rounded::square(area),
            };
            list::Clip {
                parent: clip.parent,
                transform: clip.of.space.transform,
                shape: outer.inside(own.border.map(LayoutUnit::float)).shape(),
            }
        };
        self.fold();
        self.painted.list.clips = self.found.clips.iter().map(clip).collect();
        Poll::Ready(std::mem::take(&mut self.painted))
    }

    fn go(&mut self, laid: Laid<'_>, task: Task, faces: &mut FaceTable, work: &mut Work) {
        match task {
            Task::Walk(mut walk) => match walk.step(laid, &mut self.found) {
                None => self.tasks.push(Task::Walk(walk)),
                Some(context) => self.begin(context.into()),
            },
            Task::Blocks(context, group, mut range) => {
                let Some(block) = range.next() else {
                    return;
                };
                let unit = context.groups[group as usize].blocks[block];
                self.tasks.push(Task::Blocks(context, group, range));
                self.paint_block(laid, unit);
            }
            Task::Floats(context, group, float) => {
                let floats = &context.groups[group as usize].floats;
                if let Some(of) = floats.get(float).copied() {
                    self.tasks
                        .push(Task::Floats(context.clone(), group, float + 1));
                    self.group(context, of);
                }
            }
            Task::Positioned(context, mut range) => {
                let Some(next) = range.next() else {
                    return;
                };
                let (_, of) = context.positioned[next];
                self.tasks.push(Task::Positioned(context.clone(), range));
                match of {
                    Positioned::Group(group) => self.group(context, group),
                    Positioned::Context(unit) => {
                        let Some(unit) = self.enter(laid, unit) else {
                            return;
                        };
                        self.tasks.push(Task::Walk(Box::new(Walk::new(unit))));
                    }
                }
            }
            Task::Lines(context, group, [lines, line, piece]) => {
                let own = match context.groups[group as usize].contents.get(lines) {
                    None => return,
                    Some(Contents::Lines(own)) => own,
                    Some(Contents::Item(item)) => {
                        let item = *item;
                        let next = Task::Lines(context.clone(), group, [lines + 1, 0, 0]);
                        self.tasks.push(next);
                        return self.group(context, item);
                    }
                };
                let Parts::Lines(all) = &own.unit.fragment(laid).parts else {
                    unreachable!("a box with a text has lines");
                };
                let next = match all.get(line) {
                    None => [lines + 1, 0, 0],
                    Some(of) if piece >= of.pieces.len() => [lines, line + 1, 0],
                    Some(_) => [lines, line, piece + 1],
                };
                self.tasks.push(Task::Lines(context.clone(), group, next));
                let Some(of) = all.get(line).and_then(|line| line.pieces.get(piece)) else {
                    return;
                };
                if let Shows::Box(_) | Shows::Away = of.shows {
                    let atomic = own.atomics.iter().find(|(item, _)| *item == of.item);
                    match atomic.expect("a box in a line was walked over").1 {
                        Atomic::Group(group) => self.group(context, group),
                        Atomic::Elsewhere => {}
                    }
                    return;
                }
                self.paint_piece(laid, own, all, line, of, faces, work);
            }
        }
    }

    /// Appendix E.2: the context's own box, what is below it, its blocks, floats and lines, and what is above.
    fn begin(&mut self, context: Rc<Context>) {
        let below = context.positioned.partition_point(|(level, _)| *level < 0);
        let (blocks, all) = (context.groups[0].blocks.len(), context.positioned.len());
        self.tasks.extend([
            Task::Positioned(context.clone(), below..all),
            Task::Lines(context.clone(), 0, [0; 3]),
            Task::Floats(context.clone(), 0, 0),
            Task::Blocks(context.clone(), 0, 1..blocks),
            Task::Positioned(context.clone(), 0..below),
            Task::Blocks(context, 0, 0..1),
        ]);
    }

    /// The space that a stacking context is painted in: css-transforms-2 §3, and css-color-4 §12 Transparency. None for one that shows
    /// nothing.
    fn enter(&mut self, laid: Laid<'_>, unit: Unit) -> Option<Unit> {
        let shown = unit.shown(laid).style.as_deref();
        let style = shown.expect("a box that makes a context has a style");
        // Without its mask a box would be seen where Chrome shows a part of it or nothing.
        if !is(style.named("mask-image"), "none") {
            self.painted.gaps.insert("`mask-image`");
            return None;
        }
        let mut space = unit.space;
        let size = unit.fragment(laid).size.map(LayoutUnit::pixels);
        let list = &mut self.painted.list;
        if let Some(own) = transform::of(style, size) {
            let own = own.flat().at(unit.at.map(LayoutUnit::pixels));
            let [x, y, shift] = own.0.map(|column| column.map(|side| side as f32));
            if [x[2], y[2], shift[2]] != [0.0, 0.0, 1.0] {
                self.painted.gaps.insert("a transform with a perspective");
            }
            let matrix = Matrix {
                a: x[0],
                b: x[1],
                c: y[0],
                d: y[1],
                e: shift[0],
                f: shift[1],
            };
            let parent = space.transform;
            list.transforms.push(list::Transform { parent, matrix });
            space.transform = Some(list.transforms.len() as u32 - 1);
        }
        let opacity = opacity(style) as f32;
        if opacity <= 0.0 {
            return None;
        }
        if opacity < 1.0 {
            let parent = space.group;
            list.groups.push(list::Group {
                parent,
                opacity,
                begins_below: false,
            });
            space.group = Some(list.groups.len() as u32 - 1);
            let (place, has) = ((space, unit.clip), Has::Nothing);
            self.held.push(Held { place, has });
            self.holds(parent, Has::More);
        }
        Some(Unit { space, ..unit })
    }

    fn group(&mut self, context: Rc<Context>, group: u32) {
        let blocks = context.groups[group as usize].blocks.len();
        self.tasks.extend([
            Task::Lines(context.clone(), group, [0; 3]),
            Task::Floats(context.clone(), group, 0),
            Task::Blocks(context, group, 0..blocks),
        ]);
    }

    fn put(&mut self, place: In, shape: Shape, color: [u8; 4]) {
        self.put_with(place, shape, Paint::Color(color));
    }

    fn put_with(&mut self, (space, clip): In, shape: Shape, paint: Paint) {
        let item = Has::Item(self.painted.list.items.len());
        let has = |held: &Held| match (space, clip) == held.place {
            true => item,
            false => Has::More,
        };
        if let Some(group) = space.group {
            let has = has(&self.held[group as usize]);
            self.holds(Some(group), has);
        }
        self.painted.list.items.push(Item {
            transform: space.transform,
            group: space.group,
            clip,
            shape,
            paint,
        });
    }

    /// Something is put into a group.
    fn holds(&mut self, group: list::Node, what: Has) {
        let Some(group) = group else {
            return;
        };
        let has = &mut self.held[group as usize].has;
        *has = match has {
            Has::Nothing => what,
            _ => Has::More,
        };
    }

    /// PlaybackFoldingIterator: a group of one item that is no text becomes that item with its colour's alpha. And as
    /// PaintOpBuffer::Playback has it, the others begin with what is below them where the page has any text.
    fn fold(&mut self) {
        let list = &mut self.painted.list;
        for group in &mut list.groups {
            group.begins_below = self.has_text;
        }
        for (held, group) in self.held.iter().zip(&list.groups) {
            let Has::Item(item) = held.has else {
                continue;
            };
            let item = &mut list.items[item];
            if let Paint::Color([.., alpha]) = &mut item.paint {
                *alpha = (f32::from(*alpha) * group.opacity).round() as u8;
                item.group = group.parent;
            }
        }
    }

    /// css-backgrounds-3 §2.11 The Canvas Background and the Root Element: the root's own, or the body's. Whose it was is answered, since
    /// that one has none any more.
    fn paint_canvas(&mut self, page: Page<'_>) -> Option<Ref<Node>> {
        let boxes = page.laid.boxes;
        boxes.root?;
        let root = boxes.shown(boxes.first_shown);
        let body = root.kids.iter().flatten().map(|kid| boxes.shown(*kid));
        let body = body
            .into_iter()
            .find(|kid| Some(kid.of) == page.body && kid.style.is_some());
        let (of, color) = [Some(root), body].into_iter().flatten().find_map(|shown| {
            let color = background(shown.style.as_deref()?)?;
            Some((shown.of, color))
        })?;
        self.put((Space::default(), None), Shape::Rect(page.canvas), color);
        Some(of)
    }

    fn paint_block(&mut self, laid: Laid<'_>, unit: Unit) {
        let shown = unit.shown(laid);
        let Some(style) = shown.style.as_deref() else {
            return;
        };
        let fragment = unit.fragment(laid);
        if !is_visible(style) {
            return;
        }
        if let Content::Replaced(_) = laid.contents.get(unit.of).content {
            self.painted
                .gaps
                .insert("a picture or what else is replaced");
        }
        let is_canvas = self.canvas == Some(Some(shown.of));
        let area = [unit.at, fragment.size];
        self.paint_box(style, area, (unit.space, unit.clip), [true; 2], is_canvas);
    }

    /// A box with its background and borders, but for the left or right ones where it goes on in another line.
    fn paint_box(
        &mut self,
        style: &Style,
        [at, size]: [Point; 2],
        clip: In,
        ends: [bool; 2],
        is_canvas: bool,
    ) {
        unpainted(style, &mut self.painted.gaps);
        let area = pixels(at, size);
        let mut area = Rounded::of(style, area, size.map(LayoutUnit::float));
        area.cut(ends);
        let borders = border::Borders::of(style, ends, &mut self.painted.gaps);
        let ground = background(style).filter(|_| !is_canvas && !area.rect.is_empty());
        if let Some(color) = ground {
            self.put(clip, borders.around(area).shape(), color);
        }
        for (shape, color) in borders.shapes(area, &mut self.painted.gaps) {
            self.put(clip, shape, color);
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "a piece is of a line, of a box, of a page"
    )]
    fn paint_piece(
        &mut self,
        laid: Laid<'_>,
        own: &Lines,
        lines: &[Line],
        line: usize,
        piece: &Piece,
        faces: &mut FaceTable,
        work: &mut Work,
    ) {
        let unit = own.unit;
        let place_in = (unit.space, unit.clip);
        let kids = &unit.shown(laid).kids;
        let shown = kids[piece.item as usize].expect("what is seen says how");
        let Some(style) = laid.boxes.shown(shown).style.as_deref() else {
            return;
        };
        if !is_visible(style) {
            return;
        }
        let at = [unit.at[0] + piece.at[0], unit.at[1] + piece.at[1]];
        let inline = unit.inline(laid);
        match (piece.shows, &inline.items[piece.item as usize]) {
            (Shows::Text(from, to), OfText::Text(.., text)) => {
                work.charge(u64::from(to - from));
                let ascent = faces.metrics(text).ascent;
                let range = from as usize..to as usize;
                let place = [at[0].float(), (at[1] + ascent).float()];
                let (outlines, is_masked) =
                    glyphs::outlines(faces, text, &inline.units, range, place);
                let item = piece.item as usize;
                let decoration = own.decorations.get(item).copied();
                let mut decoration = decoration.unwrap_or(unit.decoration);
                let (mut under, mut over) = (Vec::new(), Vec::new());
                while let Some(of) = decoration {
                    let of = self.found.decorations[of as usize];
                    let own = laid.boxes.shown(of.shown).style.as_deref();
                    let own = own.expect("a box with a decoration has a style");
                    let along = decoration::Along {
                        at: [at[0].float(), at[1].float()],
                        width: piece.size[0].float(),
                        ascent: ascent.float(),
                        glyphs: &outlines,
                    };
                    let [below, above] = along.lines(own, &mut self.painted.gaps);
                    // Those of the boxes around come first.
                    under.splice(0..0, below);
                    over.splice(0..0, above);
                    decoration = of.parent;
                }
                if !is(style.named("text-shadow"), "none") {
                    self.painted.gaps.insert("`text-shadow`");
                }
                under
                    .into_iter()
                    .for_each(|(line, color)| self.put(place_in, line, color));
                if let Some(color) = color(style, "color").filter(|color| color[3] > 0) {
                    // A text with an alpha for itself would have it where glyphs overlap as well.
                    self.holds(unit.space.group, Has::More);
                    self.has_text |= !outlines.is_empty();
                    for glyph in outlines {
                        let paint = match is_masked {
                            true => Paint::Text(color),
                            false => Paint::Color(color),
                        };
                        let shape = Shape::Path(glyph, Rule::NonZero);
                        self.put_with(place_in, shape, paint);
                    }
                }
                over.into_iter()
                    .for_each(|(line, color)| self.put(place_in, line, color));
            }
            // The part of a line that ends there.
            (Shows::Text(..), OfText::Break) => {}
            (Shows::Inline, _) => {
                // CSS 2 §9.2.1.1: a block breaks the inline boxes around it, which have no part beside it.
                let mut beside = lines[line]
                    .pieces
                    .iter()
                    .map(|of| &inline.items[of.item as usize]);
                if beside.any(|item| matches!(item, OfText::Block(_))) {
                    return;
                }
                let has = |line: Option<&Line>| {
                    let mut pieces = line.into_iter().flat_map(|line| &line.pieces);
                    pieces.any(|of| of.item == piece.item)
                };
                let before = line.checked_sub(1).and_then(|line| lines.get(line));
                let ends = [!has(before), !has(lines.get(line + 1))];
                self.paint_box(style, [at, piece.size], place_in, ends, false);
            }
            _ => unreachable!("a text is of an item that is one"),
        }
    }
}

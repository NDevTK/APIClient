//! A page's boxes to a picture's items, in the order that order.rs gives.
//!
//! Residual. Not covered: what `Painted::gaps` names, each of which is left out of the picture; and scrolling, so a page stands at its
//! beginning. The next diffs build: shadows and pictures behind a box. Absence shows as: a gap beside the picture, and an area that is
//! empty.

use crate::border;
use crate::corners::Rounded;
use crate::decoration;
use crate::glyphs;
use crate::image;
use crate::style::{color, unpainted};
use raster::list::{self, Item, List, Paint, Shape};
use raster::matrix::Matrix;
use raster::path::{Rect, Rule};
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_dom::Node;
use renderer_faces::FaceTable;
use renderer_heap::Ref;
use renderer_layout::fragment::{Line, Point, Shows};
use renderer_layout::lines::Faces;
use renderer_layout::order::{Clip, Eye, Found, Order, PieceOf, Space, Unit};
use renderer_layout::place::Laid;
use renderer_layout::stacking::{is, is_visible, opacity};
use renderer_layout::style::{BOTTOM, LEFT, RIGHT, TOP};
use renderer_layout::tree::{Content, Item as OfText, Natural};
use renderer_layout::unit::LayoutUnit;
use std::collections::BTreeSet;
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
    /// The boxes that cut off what is in them, which scrolls in some, and where each is.
    pub cuts: Vec<(Ref<Node>, Rect)>,
}

pub struct Painter {
    order: Order,
    drawing: Drawing,
}

#[derive(Default)]
struct Drawing {
    painted: Painted,
    /// Whether the page's own background was painted, and whose it was.
    canvas: Option<Option<Ref<Node>>>,
    /// What each group of the list has.
    held: Vec<Held>,
    has_text: bool,
}

/// What draws with the page's faces.
struct Hand<'a> {
    drawing: &'a mut Drawing,
    faces: &'a mut FaceTable,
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

/// The clip that keeps a picture inside of the round corners of its box, or that of the box where it has none.
fn image_clip(style: &Style, laid: Laid<'_>, found: &mut Found, of: Unit) -> Option<u32> {
    let size = of.fragment(laid).size;
    let shape = Rounded::of(style, pixels(of.at, size), size.map(LayoutUnit::float));
    if shape.is_square() {
        return of.clip;
    }
    found.clips.push(Clip {
        parent: of.clip,
        of,
        is_of_content: true,
    });
    Some(found.clips.len() as u32 - 1)
}

impl Painter {
    pub fn new(page: Page<'_>) -> Painter {
        Painter {
            order: Order::new(page.laid),
            drawing: Drawing::default(),
        }
    }

    /// Goes on. Ready with the page's list once all is painted.
    pub fn step(
        &mut self,
        page: Page<'_>,
        faces: &mut FaceTable,
        work: &mut Work,
    ) -> Poll<Painted> {
        let Painter { order, drawing } = self;
        if drawing.canvas.is_none() {
            drawing.canvas = Some(drawing.paint_canvas(page));
        }
        loop {
            if work.is_done() {
                return Poll::Pending;
            }
            let hand = &mut Hand {
                drawing: &mut *drawing,
                faces: &mut *faces,
            };
            if !order.step(page.laid, hand, work) {
                break;
            }
        }
        let clip = |clip: &Clip| {
            let (own, fragment) = (clip.of.style(page.laid), clip.of.fragment(page.laid));
            let size = fragment.size;
            // css-overflow-3 §3.2: the edge of the padding box, round where the border is, or of the content box.
            let area = pixels(clip.of.at, size);
            let outer = match &clip.of.shown(page.laid).style {
                Some(style) => Rounded::of(style, area, size.map(LayoutUnit::float)),
                None => Rounded::square(area),
            };
            let edges = [0, 1, 2, 3].map(|side| match clip.is_of_content {
                true => own.border[side] + fragment.padding[side],
                false => own.border[side],
            });
            list::Clip {
                parent: clip.parent,
                transform: clip.of.space.transform,
                shape: outer.inside(edges.map(LayoutUnit::float)).shape(),
            }
        };
        drawing.fold();
        let painted = &mut drawing.painted;
        let cuts = order.found.clips.iter().filter(|clip| !clip.is_of_content);
        painted.cuts = cuts
            .map(|clip| {
                let (of, size) = (
                    clip.of.shown(page.laid).of,
                    clip.of.fragment(page.laid).size,
                );
                (of, pixels(clip.of.at, size))
            })
            .collect();
        painted.list.clips = order.found.clips.iter().map(clip).collect();
        let transforms = order.found.transforms.iter().map(|of| {
            let [x, y, shift] = of.map.0.map(|column| column.map(|side| side as f32));
            if [x[2], y[2], shift[2]] != [0.0, 0.0, 1.0] {
                painted.gaps.insert("a transform with a perspective");
            }
            let matrix = Matrix {
                a: x[0],
                b: x[1],
                c: y[0],
                d: y[1],
                e: shift[0],
                f: shift[1],
            };
            let parent = of.parent;
            list::Transform { parent, matrix }
        });
        painted.list.transforms = transforms.collect();
        Poll::Ready(std::mem::take(&mut drawing.painted))
    }
}

impl Eye for Hand<'_> {
    fn enter(&mut self, laid: Laid<'_>, _: &Found, unit: Unit) -> Option<Unit> {
        self.drawing.enter(laid, unit)
    }

    fn block(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit) {
        self.drawing.paint_block(laid, found, unit);
    }

    fn piece(&mut self, laid: Laid<'_>, found: &Found, of: PieceOf<'_>, work: &mut Work) {
        self.drawing.paint_piece(laid, found, of, self.faces, work);
    }
}

impl Drawing {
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
        let opacity = opacity(style) as f32;
        if opacity <= 0.0 {
            return None;
        }
        if opacity < 1.0 {
            let parent = space.group;
            let list = &mut self.painted.list;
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
            let alpha = match &mut item.paint {
                Paint::Color([.., alpha]) => alpha,
                Paint::Image(picture) => &mut picture.alpha,
                _ => continue,
            };
            *alpha = (f32::from(*alpha) * group.opacity).round() as u8;
            item.group = group.parent;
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

    fn paint_block(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit) {
        let shown = unit.shown(laid);
        let Some(style) = shown.style.as_deref() else {
            return;
        };
        let fragment = unit.fragment(laid);
        if !is_visible(style) {
            return;
        }
        let is_canvas = self.canvas == Some(Some(shown.of));
        let area = [unit.at, fragment.size];
        self.paint_box(style, area, (unit.space, unit.clip), [true; 2], is_canvas);
        if let Content::Replaced(natural) = &laid.contents.get(unit.of).content {
            let clip = image_clip(style, laid, found, unit);
            self.paint_image(laid, (unit, clip), style, natural);
        }
    }

    /// What a replaced element shows, in its content box.
    fn paint_image(
        &mut self,
        laid: Laid<'_>,
        (unit, clip): (Unit, Option<u32>),
        style: &Style,
        natural: &Natural,
    ) {
        if natural.image.is_none() {
            self.painted.gaps.insert("what a replaced element shows");
        }
        let (border, fragment) = (unit.style(laid).border, unit.fragment(laid));
        let edge = |side: usize| border[side] + fragment.padding[side];
        let at = [unit.at[0] + edge(LEFT), unit.at[1] + edge(TOP)];
        let less = [edge(LEFT) + edge(RIGHT), edge(TOP) + edge(BOTTOM)];
        let size = [0, 1].map(|axis| fragment.size[axis] - less[axis]);
        let Some((to, picture)) = image::placed(style, natural, [at, size]) else {
            return;
        };
        let picture = Paint::Image(Box::new(picture));
        self.put_with((unit.space, clip), Shape::Rect(to), picture);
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

    fn paint_piece(
        &mut self,
        laid: Laid<'_>,
        found: &Found,
        of: PieceOf<'_>,
        faces: &mut FaceTable,
        work: &mut Work,
    ) {
        let PieceOf {
            own,
            lines,
            line,
            piece,
        } = of;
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
                    let of = found.decorations[of as usize];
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

//! The pictures of the documents whose containers are in other renderers, and of films, each in the box that the picture around it has for it
//! (docs/renderer-design.md §12). The window puts all of them together, so that no renderer has another one's pixels.
//!
//! Whose frame it is is the zone's word. Where it stands is that of the container's renderer, which has it no larger than its own place, and
//! what all of them cost is counted here as the cost of a page is: see `COVERED`.

use std::collections::{BTreeMap, VecDeque};

use apiclient_messages::picture::{Embed, Tile, Whose};
use apiclient_messages::visit::Size;
use raster::path::Area;

use crate::compose::{self, Damage, Drawing, Placed, kept, mixed, rows};
use crate::page_view::{PageView, Picture, Place, Sees};
use crate::picker::{Offer, Open};
use crate::solving::{PageId, Root};

/// A container's window or a film, by the number that the page has for it.
type Key = (PageId, Whose);

#[derive(Default)]
struct One {
    view: PageView,
    /// Whether the picture of its container has a place for it.
    is_placed: bool,
    is_drawn: bool,
}

#[derive(Default)]
pub struct Embeds {
    all: BTreeMap<Key, One>,
    /// Where those were that are gone since the window was drawn.
    lost: Damage,
}

/// The pixels of a window, so many to a row, and how many may be covered for the page and for all that is in its frames.
pub struct Onto<'a> {
    pub target: &'a mut [u32],
    pub width: u32,
    pub left: [u64; 2],
}

/// The layer of a container's picture that shows another.
pub struct Cover<'a> {
    pub drawing: &'a Drawing<'a>,
    pub embed: &'a Embed,
    pub tiles: &'a [&'a Tile],
}

impl Embeds {
    fn show(&mut self, key: Key, new: Picture) {
        self.all.entry(key).or_default().view.show(Some(new));
    }

    /// Nobody has this document any more.
    fn gone(&mut self, root: Root) {
        let lost = &mut self.lost;
        self.all.retain(|_, of| {
            let is_it = of.view.root() == Some(root);
            if is_it && of.is_placed {
                lost.add(of.view.seen());
            }
            !is_it
        });
    }

    /// Places each where the picture of its container has it now, one time.
    pub fn settle(&mut self, page: &PageView) {
        self.all.values_mut().for_each(|of| of.is_placed = false);
        let window = page.seen();
        let more = window.height();
        let near = Area {
            left: window.left.saturating_sub(more),
            top: window.top.saturating_sub(more),
            right: window.right.saturating_add(more),
            bottom: window.bottom.saturating_add(more),
        };
        let mut places = Self::places(page);
        while let Some((key, placed)) = places.pop_front() {
            let own = self.all.get_mut(&key).filter(|of| !of.is_placed);
            if let Some(own) = own {
                own.is_placed = true;
                own.view.place_in(placed, near);
                places.extend(Self::places(&own.view));
            }
        }
    }

    /// Whether each window that a picture has a place for has a picture of its own.
    fn has_all(&self, of: &PageView) -> bool {
        let places = Self::places(of).into_iter();
        places
            .map(|(key, _)| key)
            .all(|key| self.all.contains_key(&key))
    }

    fn places(of: &PageView) -> VecDeque<(Key, Placed)> {
        let Some(page) = of.page() else {
            return VecDeque::new();
        };
        let all = of.embeds().into_iter();
        all.map(|(window, placed)| ((page, window), placed))
            .collect()
    }

    fn sees(&mut self) -> impl Iterator<Item = Sees> + '_ {
        let all = self.all.values_mut();
        all.filter_map(|of| match of.is_placed && of.view.is_near() {
            true => of.view.sees(),
            false => of.view.lets_go(),
        })
    }

    /// What of the window is another by their pictures: see `PageView::damage`.
    pub fn add_damage(&mut self, width: u32, damage: &mut Damage) {
        let lost = std::mem::take(&mut self.lost);
        lost.areas().iter().for_each(|area| damage.add(*area));
        for of in self.all.values_mut() {
            of.is_drawn = false;
            if !of.is_placed || of.view.seen().is_empty() {
                of.view.is_unseen();
                continue;
            }
            let own = of.view.damage(width).unwrap_or_default();
            own.areas().iter().for_each(|area| damage.add(*area));
        }
    }

    /// Draws the picture of a window where its container's has it, once. `others`: what of the window is not as it was. How much may be covered
    /// for others yet.
    pub fn draw(&mut self, key: Key, cover: &Cover<'_>, others: &[Area], onto: Onto<'_>) -> u64 {
        let left = onto.left[1];
        let own = self.all.remove(&key);
        let Some(mut own) = own else {
            return left;
        };
        let is_seen = own.is_placed && !std::mem::replace(&mut own.is_drawn, true);
        let left = match is_seen {
            true => self.draw_one(&mut own.view, cover, others, onto),
            false => left,
        };
        self.all.insert(key, own);
        left
    }

    /// Residual. Not covered: where a round corner has the pictures of two documents above each other, Chrome 159 has each fade by itself, so that
    /// some of the lower one is seen at the edge, and here they fade as one. The next diff builds: the mask with each tile as it is laid, which
    /// needs no pixels kept. Absence shows as: an edge of a player in a player in a round box, up to 17 of 255 off.
    fn draw_one(
        &mut self,
        view: &mut PageView,
        cover: &Cover<'_>,
        others: &[Area],
        mut onto: Onto<'_>,
    ) -> u64 {
        let seen = view.seen();
        let parts = cover.drawing.parts.iter().map(|part| part.meet(seen));
        let parts: Vec<Area> = parts.filter(|part| !part.is_empty()).collect();
        let Some(masks) = cover.masks(&parts) else {
            return view.draw((&parts, others), self, onto);
        };
        let size: u64 = masks.iter().map(|mask| mask.len() as u64).sum();
        let Some(left) = onto.left[1].checked_sub(size) else {
            return onto.left[1];
        };
        onto.left[1] = left;
        let before = kept((&*onto.target, onto.width), &parts);
        let target = &mut *onto.target;
        let all = Onto {
            target,
            width: onto.width,
            left: onto.left,
        };
        let left = view.draw((&parts, others), self, all);
        for ((part, before), mask) in parts.iter().zip(before).zip(masks) {
            let mut below = before.into_iter().zip(mask);
            for row in rows(*part, onto.width) {
                for (to, (below, part)) in onto.target[row].iter_mut().zip(&mut below) {
                    *to = mixed(*to, below, part);
                }
            }
        }
        left
    }
}

impl Cover<'_> {
    /// How much of the picture is seen in each pixel of these parts, of 255. None where it is all of it.
    fn masks(&self, parts: &[Area]) -> Option<Vec<Vec<u8>>> {
        let (opacity, stand) = self.drawing.of_layer(self.embed.layer);
        if !self.embed.is_masked && opacity == 255 && !stand.has_rounds() {
            return None;
        }
        let first = if self.embed.is_masked { 0 } else { 255 };
        let mask = |part: &Area| {
            let (wide, high) = (part.width() as usize, part.height() as usize);
            let mut mask = vec![first; wide * high];
            for tile in self.tiles.iter().filter(|_| self.embed.is_masked) {
                self.drawing.alpha_of(tile, *part, &mut mask);
            }
            for (y, row) in (part.top..).zip(mask.chunks_exact_mut(wide)) {
                for (x, of) in (part.left..).zip(row) {
                    let left = stand.left(x, y) * opacity;
                    *of = ((u32::from(*of) * left + 32_512) / 65_025) as u8;
                }
            }
            mask
        };
        Some(parts.iter().map(mask).collect())
    }
}

/// The page of a tab with what is in its frames.
#[derive(Default)]
pub struct TabView {
    pub page: PageView,
    embeds: Embeds,
    pub picker: Option<Open>,
}

impl TabView {
    /// Another picture, of the page, of a document in a frame or of the picker.
    pub fn show(&mut self, new: Picture) {
        match new.within {
            _ if new.is_picker => {
                if let Some(picker) = &mut self.picker {
                    picker.show(new);
                }
                return;
            }
            Some(key) => self.embeds.show(key, new),
            None => self.page.show(Some(new)),
        }
        self.embeds.settle(&self.page);
    }

    /// Whether there is a picture of the page and of each document in its frames.
    pub fn is_whole(&self) -> bool {
        let inner = self.embeds.all.values().filter(|of| of.is_placed);
        let mut all = inner.map(|of| &of.view).chain([&self.page]);
        !self.page.is_empty() && all.all(|of| self.embeds.has_all(of))
    }

    /// The page and the documents in its frames that are seen or nearly, each with the number of the frame that is shown of it.
    pub fn frames(&self) -> BTreeMap<Root, u32> {
        let is_document =
            |((_, whose), of): &(&Key, &One)| of.is_placed && matches!(whose, Whose::Window { .. });
        let inner = self.embeds.all.iter().filter(is_document);
        let inner = inner.map(|(_, of)| &of.view).filter(|of| of.is_near());
        let all = inner.chain([&self.page]);
        let own = all.filter_map(PageView::picture);
        own.map(|of| (of.of, of.frame.number)).collect()
    }

    /// The pictures that it has, but for that of a picker.
    pub fn pictures(&self) -> impl Iterator<Item = Picture> + '_ {
        let inner = self.embeds.all.values().map(|of| &of.view);
        let all = inner.chain([&self.page]);
        all.filter_map(|of| of.picture().cloned())
    }

    pub fn gone(&mut self, root: Root) {
        self.embeds.gone(root);
        self.picker = self.picker.take().filter(|of| of.offer.of != root);
    }

    pub fn place(&mut self, place: Place) {
        self.page.place(place);
        self.embeds.settle(&self.page);
    }

    /// Where a part of a document's window is in this one, whether it is seen there or not. None where the document has no place now.
    pub fn area_of(&self, root: Root, of: Area) -> Option<Area> {
        let frames = self.embeds.all.values().filter(|of| of.is_placed);
        let mut all = std::iter::once(&self.page).chain(frames.map(|of| &of.view));
        let view = all.find(|view| view.root() == Some(root))?;
        let (x, y) = view.corner();
        let of = view.map().map_or(of, |map| compose::bounds(map, of));
        Some(of.shifted(x as i32, y as i32))
    }

    /// Where the next text goes that the person writes in the page or in a frame, and what is another number once that is another place or was
    /// left there, and whether it is a password.
    pub fn writes_at(&self) -> Option<(Area, (Root, u32), bool)> {
        let frames = self.embeds.all.values().filter(|of| of.is_placed);
        let mut all = std::iter::once(&self.page).chain(frames.map(|of| &of.view));
        all.find_map(|view| {
            let (root, (at, (left, is_secret))) = (view.root()?, view.writes_at()?);
            // A document has it nowhere but at itself, whatever it says.
            let seen = view.seen();
            let at = self.area_of(root, at)?;
            let [x, right] = [at.left, at.right].map(|x| x.clamp(seen.left, seen.right));
            let [y, bottom] = [at.top, at.bottom].map(|y| y.clamp(seen.top, seen.bottom));
            let at = Area {
                left: x,
                top: y,
                right,
                bottom,
            };
            (!seen.is_empty()).then_some((at, (root, left), is_secret))
        })
    }

    /// Shows the picker that a page asks for in place of the one before, or none. How large it is, where it has a place.
    pub fn pick(&mut self, offer: Option<Offer>) -> Option<Size> {
        self.picker = offer.and_then(|offer| Open::new(offer, self));
        self.picker.as_ref().map(Open::size)
    }

    /// See `PageView::turn`.
    pub fn turn(&mut self, over: (f64, f64), delta: (f64, f64)) -> bool {
        let is_moved = self.page.turn(over, delta);
        self.embeds.settle(&self.page);
        is_moved
    }

    /// What the renderers are to be told: see `PageView::sees`.
    pub fn sees(&mut self) -> Vec<Sees> {
        let page = self.page.sees();
        let picker = self.picker.as_mut().and_then(Open::sees);
        let page = page.into_iter().chain(self.embeds.sees());
        page.chain(picker).collect()
    }

    /// See `PageView::paint`. A picker is above all of it, and is drawn again where something below it was.
    pub fn paint(&mut self, target: &mut [u32], width: u32, has_last: bool) -> Vec<Area> {
        let mut parts = self
            .page
            .paint_with(&mut self.embeds, target, width, has_last);
        if let Some(mut picker) = self.picker.take() {
            picker.follows(self);
            let is_whole = !parts.iter().any(|of| !of.meet(picker.place()).is_empty());
            parts.extend(picker.view().paint(target, width, has_last && is_whole));
            self.picker = Some(picker);
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page_view::tests::picture;
    use apiclient_messages::picture::{
        Area as Part, Frame, Ground, Group, Layer, Number, TILE, TILE_BYTES,
    };
    use apiclient_messages::windows::Navigable;
    use apiclient_messages::{Document, List};
    use std::sync::Arc;

    const SIZE: [u32; 2] = [300, 100];
    const OWN: Whose = Whose::Window {
        window: Navigable(4),
    };

    fn part([left, top, right, bottom]: [u32; 4]) -> Part {
        Part {
            left,
            top,
            right,
            bottom,
        }
    }

    fn embed(at: [f32; 2], cut: [u32; 4]) -> Embed {
        Embed {
            layer: 1,
            of: OWN,
            map: [1.0, 0.0, 0.0, 1.0, at[0], at[1]].map(Number),
            width: 50,
            height: 40,
            cut: part(cut),
            is_masked: false,
        }
    }

    /// The picture of `page_view` with one layer above it that shows another.
    fn around(number: u32, embed: Embed, opacity: f32) -> Picture {
        let own = picture(number, 1000, (0, 0), Vec::new());
        let layer = |opacity| Layer {
            on: Ground::Page,
            opacity: Number(opacity),
        };
        let mask = Tile {
            place: 8,
            column: 0,
            row: 0,
            layer: 1,
        };
        let mut tiles = own.frame.tiles.to_vec();
        tiles.extend(embed.is_masked.then_some(mask));
        let frame = Frame {
            layers: List::new(vec![layer(1.0), layer(opacity)]).expect("two"),
            embeds: List::new(vec![embed]).expect("one"),
            tiles: List::new(tiles).expect("two"),
            ..Frame::clone(&own.frame)
        };
        Picture {
            frame: Arc::new(frame),
            ..own
        }
    }

    /// One of a frame: blue where the page behind it has nothing, with `names` for what it shows itself.
    fn within(number: u32, names: Vec<Embed>) -> Picture {
        let own = picture(number, 40, (0, 0), Vec::new());
        let half = vec![[0, 0, 255, 255]; (TILE * 20) as usize];
        own.memory.write(3 * TILE_BYTES, &half);
        own.memory
            .write(3 * TILE_BYTES + half.len() * 4, &vec![[0; 4]; half.len()]);
        let mut tile = own.frame.tiles[0].clone();
        tile.row = 0;
        let frame = Frame {
            width: 50,
            layers: List::new(vec![own.frame.layers[0].clone(); 2]).expect("two"),
            tiles: List::new(vec![tile]).expect("one"),
            embeds: List::new(names).expect("one"),
            ..Frame::clone(&own.frame)
        };
        Picture {
            of: (PageId::for_test(8), Document(1)),
            top: (PageId::for_test(7), Document(1)),
            within: Some((PageId::for_test(7), OWN)),
            frame: Arc::new(frame),
            ..own
        }
    }

    fn tab() -> TabView {
        let mut tab = TabView::default();
        tab.place(Place {
            left: 0,
            top: 0,
            width: SIZE[0],
            height: SIZE[1],
        });
        tab
    }

    const GROUND: u32 = 0xAB_CDEF;
    const BLUE: u32 = 0xFF;

    fn at(target: &[u32], [x, y]: [usize; 2]) -> u32 {
        target[y * SIZE[0] as usize + x]
    }

    #[test]
    fn a_frame_shows_the_picture_of_its_document() {
        let mut tab = tab();
        let mut target = vec![0; 300 * 100];
        tab.show(around(1, embed([10.0, 20.0], [15, 0, 300, 100]), 1.0));
        assert_eq!(tab.sees().len(), 1);
        tab.paint(&mut target, 300, false);
        assert_eq!(at(&target, [20, 30]), GROUND);
        tab.show(within(1, Vec::new()));
        assert_eq!(tab.sees().len(), 1);
        // Nothing but its place is drawn for it, less what cuts it off.
        let place = Area {
            left: 15,
            top: 20,
            right: 60,
            bottom: 60,
        };
        assert_eq!(tab.paint(&mut target, 300, true), [place]);
        let seen = [[14, 30], [15, 30], [59, 20], [60, 30], [20, 39], [20, 40]];
        let wanted = [GROUND, BLUE, BLUE, GROUND, BLUE, GROUND];
        assert_eq!(seen.map(|of| at(&target, of)), wanted);
        // It goes with what is around it, to where only its last row is seen, and is gone with its document.
        tab.turn((200.0, 50.0), (0.0, 39.0));
        tab.paint(&mut target, 300, true);
        assert_eq!([[20, 0], [20, 1]].map(|of| at(&target, of)), [BLUE, GROUND]);
        tab.gone((PageId::for_test(8), Document(1)));
        tab.paint(&mut target, 300, true);
        assert_eq!(at(&target, [20, 0]), GROUND);
    }

    /// One that is far from what is seen has no tiles, and its next frame has them again.
    #[test]
    fn a_frame_far_away_gives_its_tiles_back() {
        let mut tab = tab();
        let mut target = vec![0; 300 * 100];
        tab.show(around(1, embed([10.0, 20.0], [0, 0, 300, 100]), 1.0));
        tab.show(within(1, Vec::new()));
        assert_eq!(tab.sees().len(), 2);
        tab.turn((200.0, 50.0), (0.0, 500.0));
        let of = |all: Vec<Sees>| {
            let mut own = all.into_iter().filter(|of| of.of.0 == PageId::for_test(8));
            own.next().map(|of| (of.frame, of.wants().all.right))
        };
        assert_eq!(of(tab.sees()), Some((1, 0)));
        assert_eq!(of(tab.sees()), None);
        tab.turn((200.0, 50.0), (0.0, -500.0));
        assert_eq!(of(tab.sees()), Some((1, TILE)));
        tab.paint(&mut target, 300, false);
        assert_eq!(at(&target, [20, 30]), GROUND);
        tab.show(within(2, Vec::new()));
        assert_eq!(of(tab.sees()), Some((2, TILE)));
        tab.paint(&mut target, 300, true);
        assert_eq!(at(&target, [20, 30]), BLUE);
    }

    /// As much as its container's layer is seen, by its opacity and by the alpha of its tiles.
    #[test]
    fn a_frame_is_seen_as_far_as_its_container_is() {
        for is_masked in [false, true] {
            let mut tab = tab();
            let mut target = vec![0; 300 * 100];
            let own = Embed {
                is_masked,
                ..embed([10.0, 20.0], [0, 0, 300, 100])
            };
            let page = around(1, own, 0.4);
            let half: Vec<_> = (0..TILE * TILE)
                .map(|at| [0, 0, 0, if at % TILE < 30 { 255 } else { 0 }])
                .collect();
            page.memory.write(8 * TILE_BYTES, &half);
            tab.show(page);
            tab.show(within(1, Vec::new()));
            tab.paint(&mut target, 300, false);
            let faint = mixed(BLUE, GROUND, 102);
            let right = if is_masked { GROUND } else { faint };
            let seen = [[9, 30], [29, 30], [30, 30], [20, 45]].map(|of| at(&target, of));
            assert_eq!(seen, [GROUND, faint, right, GROUND]);
        }
    }

    /// Its place is what of the window it is in, and its renderer hears how it lies there.
    #[test]
    fn a_frame_that_is_turned_is_drawn_as_it_is_seen() {
        let asked = |map: [f32; 6]| {
            let mut tab = tab();
            let own = Embed {
                map: map.map(Number),
                ..embed([0.0; 2], [0, 0, 300, 100])
            };
            tab.show(around(1, own, 1.0));
            tab.show(within(1, Vec::new()));
            let mut all = tab.sees().into_iter();
            let wants = all.find(|of| of.of.0 == PageId::for_test(8))?.wants();
            let of = &tab.embeds.all.values().next()?.view;
            let sides = of.seen();
            let map = wants.map.map(|map| map.map(|of| of.0));
            Some(([sides.left, sides.top, sides.right, sides.bottom], map))
        };
        // Twice as large, from the middle of a pixel on.
        let twice = asked([2.0, 0.0, 0.0, 2.0, 10.5, 20.0]);
        let wanted = ([10, 20, 111, 100], Some([2.0, 0.0, 0.0, 2.0, 0.5, 0.0]));
        assert_eq!(twice, Some(wanted));
        // A quarter turn, by which its first row is the last column.
        let quarter = asked([0.0, 1.0, -1.0, 0.0, 60.0, 5.0]);
        let wanted = ([20, 5, 60, 55], Some([0.0, 1.0, -1.0, 0.0, 40.0, 0.0]));
        assert_eq!(quarter, Some(wanted));
        // Nothing of one that has no size, or that is nowhere.
        assert_eq!(asked([0.0; 6]), None);
        assert_eq!(asked([1e30, 0.0, 0.0, 1e30, 0.0, 0.0]), None);
        // It is there by its own tiles once they are of that map, whatever its page is scrolled.
        let mut tab = tab();
        let mut target = vec![0; 300 * 100];
        let map = [0.0, 1.0, -1.0, 0.0, 60.0, 5.0].map(Number);
        let own = Embed {
            map,
            ..embed([0.0; 2], [0, 0, 300, 100])
        };
        tab.show(around(1, own, 1.0));
        let picture = within(1, Vec::new());
        let frame = Frame {
            map: Some([0.0, 1.0, -1.0, 0.0, 40.0, 0.0].map(Number)),
            height: 900,
            top: 300,
            ..Frame::clone(&picture.frame)
        };
        tab.show(Picture {
            frame: Arc::new(frame),
            ..picture
        });
        tab.paint(&mut target, 300, false);
        let seen = [[19, 10], [20, 5], [59, 24], [59, 25], [60, 10]].map(|of| at(&target, of));
        assert_eq!(seen, [GROUND, BLUE, BLUE, GROUND, GROUND]);
    }

    /// Two layers that fade as one: the upper one hides the lower as if it was opaque.
    #[test]
    fn a_group_of_layers_is_seen_as_one() {
        let mut tab = tab();
        let mut target = vec![0; 300 * 100];
        let own = around(1, embed([10.0, 0.0], [0, 0, 300, 100]), 1.0);
        let group = Group {
            first: 1,
            end: 2,
            opacity: Number(0.4),
        };
        let frame = Frame {
            groups: List::new(vec![group]).expect("one"),
            ..Frame::clone(&own.frame)
        };
        tab.show(Picture {
            frame: Arc::new(frame),
            ..own
        });
        tab.show(within(1, Vec::new()));
        tab.paint(&mut target, 300, false);
        let seen = [[9, 10], [20, 10], [20, 30]].map(|of| at(&target, of));
        assert_eq!(seen, [GROUND, mixed(BLUE, GROUND, 102), GROUND]);
    }

    /// A renderer that says that its frames show what it is in itself.
    #[test]
    fn no_picture_is_drawn_twice() {
        let mut tab = tab();
        let mut target = vec![0; 300 * 100];
        let inner = Embed {
            of: Whose::Window {
                window: Navigable(9),
            },
            ..embed([5.0, 5.0], [0, 0, 300, 100])
        };
        tab.show(around(1, embed([10.0, 20.0], [0, 0, 300, 100]), 1.0));
        let own = within(1, vec![inner]);
        let again = Picture {
            within: Some((
                PageId::for_test(8),
                Whose::Window {
                    window: Navigable(9),
                },
            )),
            of: (PageId::for_test(8), Document(2)),
            ..own.clone()
        };
        tab.show(own);
        tab.show(again);
        tab.paint(&mut target, 300, false);
        assert_eq!(tab.sees().len(), 3);
        // The second one shows its own below, once.
        assert_eq!(at(&target, [20, 30]), BLUE);
    }
}

//! The page in the window: the last picture that its renderer drew, where the person has scrolled it. The pixels are the renderer's word
//! and may change while they are read, which spoils its own picture alone; which tiles there are, and where, is what the zone checked.
//!
//! Each turn of the wheel is the page's to have, whose next frame says how many it had. The others move the window's picture at once,
//! but where the page says that one may be for something else in it, which then waits for the page.
//!
//! Residual. Not covered: a thumb that the person drags, of the window or of a box in the page, which goes on once the page has the pointer's
//! move, as the thumb of such a box does after a turn of the wheel; and a frame of another renderer that scrolls, which has the turn once the
//! page around it gave it on. The next diff builds: the bars of a box from the frame's `Scroller`, as those of the window are, the thumb that
//! is held as a turn that waits, and the turn of such a frame here. Absence shows as: a thumb that comes behind the pointer or its list in a
//! page whose scripts run long.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use apiclient_messages::List as Few;
use apiclient_messages::picture::{
    Area, COVERED, Embed, Frame, GROUP, Ground, Group, Number, Scroller, TILE, TILE_BYTES, TILES,
    Tile, Wanted, Whose, Within,
};
use apiclient_messages::visit::Size;
use apiclient_sandbox::region::Region;

use crate::backdrop;
use crate::compose::{self, Damage, Drawing, Placed, Stands, side};
use crate::embeds::{Cover, Embeds, Onto};
use crate::page_bars;
use crate::solving::{PageId, Root};
use raster::list::{self, List};
use raster::scroll_bar::{self, Colors};
use std::collections::HashSet;

/// A picture of a page that the zone has the renderer's word for.
#[derive(Clone)]
pub struct Picture {
    pub of: Root,
    /// The document of the tab that it is in.
    pub top: Root,
    /// Where that is in a frame, or a film: the page that has it, and by what number.
    pub within: Option<(PageId, Whose)>,
    /// It is that of the picker which is open: see `picker`.
    pub is_picker: bool,
    pub memory: Arc<Region>,
    pub frame: Arc<Frame>,
}

/// What the window shows of a page, for its renderer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sees {
    pub of: Root,
    pub frame: u32,
    /// The columns and rows of tiles that are seen, and those that are to be drawn: of the page, and of the boxes that scroll in it by their
    /// numbers.
    tiles: [[u32; 4]; 2],
    scrollers: Vec<(u32, [[u32; 4]; 2])>,
    /// See `Wanted`.
    map: Option<[Number; 6]>,
    /// How large the picture of a frame or a film is to be, before the map.
    size: [u32; 2],
}

impl Sees {
    /// Nothing of a picture.
    pub fn nothing(of: &Picture) -> Sees {
        Sees {
            of: of.of,
            frame: of.frame.number,
            tiles: [[0; 4]; 2],
            scrollers: Vec::new(),
            map: None,
            size: [0; 2],
        }
    }

    pub fn size(&self) -> Size {
        let [width, height] = self.size;
        Size { width, height }
    }

    pub fn wants(&self) -> Wanted {
        let within = |(scroller, tiles): &(u32, [[u32; 4]; 2])| {
            let [seen, all] = in_pixels(*tiles);
            Within {
                scroller: *scroller,
                seen,
                all,
            }
        };
        let scrollers = self.scrollers.iter().map(within).collect();
        let [seen, all] = in_pixels(self.tiles);
        Wanted {
            seen,
            all,
            scrollers: Few::new(scrollers).expect("a frame has no more"),
            map: self.map,
        }
    }
}

/// A part of the window, in its pixels.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Place {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// The columns and rows of tiles that a window of this size shows of a page from this place on, and those that it wants: one window's
/// height more above and below as far as half of the shared memory has room for them.
fn wanted(size: [u32; 2], at: [u32; 2]) -> [[u32; 4]; 2] {
    let [left, top] = at;
    let columns = [left / TILE, left.saturating_add(size[0]).div_ceil(TILE)];
    let rows = [top / TILE, top.saturating_add(size[1]).div_ceil(TILE)];
    let wide = (columns[1] - columns[0]).max(1);
    let room = u32::try_from(TILES / 2).expect("a few hundred") / wide;
    let more = room.saturating_sub(rows[1] - rows[0]) / 2;
    let more = more.min(size[1].div_ceil(TILE));
    let around = [rows[0].saturating_sub(more), rows[1] + more];
    [rows, around].map(|rows| [columns[0], rows[0], columns[1], rows[1]])
}

fn in_pixels(tiles: [[u32; 4]; 2]) -> [Area; 2] {
    tiles.map(|tiles| {
        let [left, top, right, bottom] = tiles.map(|at| at.saturating_mul(TILE));
        Area {
            left,
            top,
            right,
            bottom,
        }
    })
}

/// The columns and rows of the tiles that an area has something of.
fn tiles_of([left, top, right, bottom]: [u32; 4]) -> [u32; 4] {
    let [right, bottom] = [right, bottom].map(|side| side.div_ceil(TILE));
    [left / TILE, top / TILE, right, bottom]
}

fn count_of([left, top, right, bottom]: [u32; 4]) -> usize {
    right.saturating_sub(left) as usize * bottom.saturating_sub(top) as usize
}

/// What a renderer is to draw before anything of the page was shown.
pub fn first(size: [u32; 2]) -> Wanted {
    let [seen, all] = in_pixels(wanted(size, [0, 0]));
    Wanted {
        seen,
        all,
        scrollers: Few::new(Vec::new()).expect("there is none"),
        map: None,
    }
}

/// Which page is seen, how far it and what in it is scrolled, where it is seen, and how wide the window is.
type Key = (Root, [u32; 2], Vec<[u32; 2]>, raster::path::Area, u32);

/// What a turn of the wheel moves.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Turned {
    Page,
    /// A box in it, by its number.
    Scroller(u32),
    /// The page says it.
    Unknown,
}

/// What the turns of the wheel go on with though the pointer may be over something else by now, as `renderer_dom::pointed::latched` has it for
/// the page: until there was none for a while, or the pointer is further away than its slop.
#[derive(Clone, Copy)]
struct Latch {
    of: Turned,
    from: (f64, f64),
    last: Instant,
}

impl Latch {
    const PAUSE: Duration = Duration::from_millis(500);
    const SLOP: f64 = 10.0;

    fn is_on(&self, over: (f64, f64), now: Instant) -> bool {
        let (x, y) = (over.0 - self.from.0, over.1 - self.from.1);
        let is_far = x * x + y * y > Self::SLOP * Self::SLOP;
        !is_far && now.duration_since(self.last) < Self::PAUSE
    }
}

/// What the window's pixels show, by which it is known what is another now.
struct Shown {
    picture: Picture,
    stands: Stands,
    place: raster::path::Area,
    seen: raster::path::Area,
    width: u32,
}

impl Shown {
    /// What has to be drawn again for another picture. A renderer draws where a tile is only once a later frame without it was shown, so what
    /// has its place still is as it was, from each picture to the next.
    fn damage(&self, new: &Shown, room: raster::path::Area) -> Option<Damage> {
        let (old, frame) = (&*self.picture.frame, &*new.picture.frame);
        let of_layers = |of: &Frame| -> Vec<(Ground, bool)> {
            let is_filter = |at: usize| of.backdrops.iter().any(|own| own.layer as usize == at);
            let layers = of.layers.iter().enumerate();
            layers
                .map(|(at, of)| (of.on.clone(), is_filter(at)))
                .collect()
        };
        let numbers =
            |of: &Frame| -> Vec<u32> { of.scrollers.iter().map(|of| of.number).collect() };
        let bars = |of: &Frame| {
            [
                of.width, of.height, of.across, of.down, of.thumb, of.track, of.ground,
            ]
        };
        let is_alike = self.picture.of == new.picture.of
            && (self.place, self.seen, self.width) == (new.place, new.seen, new.width)
            && self.stands.of(&Ground::Page) == new.stands.of(&Ground::Page)
            && bars(old) == bars(frame)
            && old.bars == frame.bars
            && old.map == frame.map
            && of_layers(old) == of_layers(frame)
            && numbers(old) == numbers(frame);
        if !is_alike {
            return None;
        }
        let mut damage = Damage::default();
        let all = self.stands.scrollers.iter().zip(&new.stands.scrollers);
        for (old, new) in all.filter(|(old, new)| old != new) {
            damage.add(old.clip);
            damage.add(new.clip);
        }
        // What sticks may stand elsewhere though all that moves it is where it was.
        let is_elsewhere = |at: usize| {
            let on = &frame.layers[at].on;
            matches!(on, Ground::Sticky { .. }) && self.stands.of(on) != new.stands.of(on)
        };
        let opacity = |of: &Frame, at: usize| {
            let is_in = |of: &&Group| (of.first..of.end).contains(&(at as u32));
            let group = of.groups.iter().find(is_in).map(|of| of.opacity);
            (of.layers[at].opacity, group)
        };
        let is_other = |tile: &Tile| {
            let at = tile.layer as usize;
            opacity(old, at) != opacity(frame, at) || is_elsewhere(at)
        };
        let area = |of: &Shown, tile: &Tile| {
            let on = &of.picture.frame.layers[tile.layer as usize].on;
            of.stands.of(on).tile([tile.column, tile.row]).1
        };
        let has = |of: &Frame| -> HashSet<([u32; 3], u32)> {
            let name = |of: &Tile| ([of.layer, of.column, of.row], of.place);
            of.tiles.iter().map(name).collect()
        };
        let (had, has) = (has(old), has(frame));
        for (of, others) in [(self, &has), (new, &had)] {
            for tile in &*of.picture.frame.tiles {
                let name = ([tile.layer, tile.column, tile.row], tile.place);
                if !others.contains(&name) || is_other(tile) {
                    damage.add(area(of, tile));
                }
            }
        }
        let embeds = |of: &Frame, layer: usize| {
            let mut all = of.embeds.iter();
            all.find(|own| own.layer as usize == layer).cloned()
        };
        for at in 0..frame.layers.len() {
            let [was, is] = [old, frame].map(|of| embeds(of, at));
            let is_other = opacity(old, at) != opacity(frame, at) || is_elsewhere(at);
            if was != is || is.is_some() && is_other {
                for (of, embed) in [(self, was), (new, is)] {
                    let stand = of.stands.of(&of.picture.frame.layers[at].on);
                    damage.add(embed.map(|of| stand.embed(&of).seen).unwrap_or_default());
                }
            }
        }
        // What is filtered is made of all that is below it there.
        let filters = [old, frame].map(|of| of.backdrops.iter());
        for of in filters.into_iter().flatten() {
            let on = &frame.layers[of.layer as usize].on;
            for stands in [&self.stands, &new.stands] {
                let area = backdrop::placed(of, stands.of(on).origin).meet(room);
                if damage.meets(area) || old.backdrops != frame.backdrops {
                    damage.add(area);
                }
            }
        }
        Some(damage)
    }
}

#[derive(Default)]
pub struct PageView {
    picture: Option<Picture>,
    /// Where it stands in the window, with its bars, and what of that is seen.
    place: raster::path::Area,
    seen: raster::path::Area,
    /// What of the window's surroundings its picture is drawn for ahead, where it is that of a document in a frame.
    near: Option<raster::path::Area>,
    /// The map that such a picture is wanted by: see `Wanted`. The one that is there may be by another.
    map: Option<[Number; 6]>,
    /// How large such a one is by itself.
    whole: [u32; 2],
    /// Where it shows its picture from, whatever that says: one of several views of one picture.
    from: Option<[u32; 2]>,
    /// The last frame of one whose tiles its renderer was given back, until which nothing of it can be seen.
    let_go: u32,
    /// How far the person has it scrolled, to the right and down, and each box of the frame that scrolls, by its place there.
    at: [f64; 2],
    inner: Vec<[f64; 2]>,
    /// How many turns of the wheel the page was told of, and what each moves that the picture is not behind yet.
    turns: u32,
    ahead: VecDeque<(Turned, [f64; 2])>,
    latch: Option<Latch>,
    /// What the zone was told last.
    told: Option<Sees>,
    backdrops: backdrop::Kept<Key>,
    /// What the window's pixels are of, and whether another picture came to that since they were drawn.
    shown: Option<Shown>,
    is_new: bool,
}

impl PageView {
    pub fn is_empty(&self) -> bool {
        self.picture.is_none()
    }

    /// Another picture, or none. Another page begins where it is, and one that its script scrolls goes there.
    pub fn show(&mut self, new: Option<Picture>) {
        let of = |of: &Option<Picture>| of.as_ref().map(|of| of.of);
        if of(&self.picture) != of(&new) {
            self.let_go = 0;
            (self.turns, self.ahead, self.latch) = (0, VecDeque::new(), None);
        }
        // It may say of turns that nobody made.
        let had = new.as_ref().map_or(0, |new| new.frame.wheels);
        let left = self.turns.saturating_sub(had) as usize;
        self.ahead.drain(..self.ahead.len().saturating_sub(left));
        self.picture = new;
        self.stands_again();
    }

    /// Where the picture has the page, with the turns of the wheel that it is not behind.
    fn stands_again(&mut self) {
        let frame = self.picture.as_ref().map(|of| &of.frame);
        let own = frame.map_or([0; 2], |frame| [frame.left, frame.top]);
        self.at = self.from.unwrap_or(own).map(f64::from);
        let inner = frame.map(|frame| {
            let at = |of: &Scroller| [of.left, of.top].map(f64::from);
            frame.scrollers.iter().map(at).collect()
        });
        self.inner = inner.unwrap_or_default();
        for i in 0..self.ahead.len() {
            let (of, by) = self.ahead[i];
            self.moves(of, by);
        }
        self.within();
    }

    /// The place of a box that scrolls among those of the frame.
    fn scroller(&self, number: u32) -> Option<(usize, &Scroller)> {
        let frame = &self.picture.as_ref()?.frame;
        let mut all = frame.scrollers.iter().enumerate();
        all.find(|(_, of)| of.number == number)
    }

    /// How far a box that scrolls goes.
    fn most(of: &Scroller) -> [f64; 2] {
        let port = [
            of.port.right.saturating_sub(of.port.left),
            of.port.bottom.saturating_sub(of.port.top),
        ];
        let whole = [of.width, of.height];
        [0, 1].map(|axis: usize| f64::from(whole[axis].saturating_sub(port[axis])))
    }

    fn moves(&mut self, of: Turned, by: [f64; 2]) {
        match of {
            Turned::Page => {
                self.at = [self.at[0] + by[0], self.at[1] + by[1]];
                self.within();
            }
            Turned::Scroller(number) => {
                let Some((at, of)) = self.scroller(number) else {
                    return;
                };
                let most = Self::most(of);
                let own = &mut self.inner[at];
                *own = [0, 1].map(|axis: usize| (own[axis] + by[axis]).clamp(0.0, most[axis]));
            }
            Turned::Unknown => {}
        }
    }

    /// Where all that moves stands now.
    fn stands(&self, frame: &Frame) -> Stands {
        let inner = self.inner.iter().map(|at| at.map(|at| at.round() as u32));
        let inner: Vec<[u32; 2]> = inner.collect();
        Stands::new(frame, self.area(), self.scrolled(), &inner)
    }

    /// The part of the window that shows the page, without its bars.
    fn area(&self) -> raster::path::Area {
        let ([wide, high], raster::path::Area { left, top, .. }) = (self.room(), self.place);
        let to = |from: i32, size: u32| side(i64::from(from) + i64::from(size));
        raster::path::Area {
            left,
            top,
            right: to(left, wide),
            bottom: to(top, high),
        }
    }

    /// What a turn over a place of the window moves: the innermost box there that goes on in that direction, as Chrome 159 has it.
    fn turned(&self, frame: &Frame, over: (f64, f64), delta: (f64, f64)) -> Turned {
        let stands = self.stands(frame);
        let [x, y] = [over.0, over.1].map(|at| at as i32);
        let is_at = |of: &raster::path::Area| {
            (of.left..of.right).contains(&x) && (of.top..of.bottom).contains(&y)
        };
        let all = stands.scrollers.iter().rposition(|of| is_at(&of.clip));
        let mut next = all.map(|at| Ground::Scroller { at: at as u32 });
        while let Some(on) = next {
            let at = match on {
                Ground::Scroller { at } => at,
                Ground::Sticky { at } => {
                    next = Some(frame.stickies[at as usize].on.clone());
                    continue;
                }
                Ground::Window | Ground::Page => break,
            };
            let (of, own) = (&frame.scrollers[at as usize], self.inner[at as usize]);
            let most = Self::most(of);
            let goes = |axis: usize, by: f64| match by {
                by if by > 0.0 => own[axis] < most[axis],
                by if by < 0.0 => own[axis] > 0.0,
                _ => false,
            };
            if goes(0, delta.0) || goes(1, delta.1) {
                return Turned::Scroller(of.number);
            }
            next = Some(of.on.clone());
        }
        Turned::Page
    }

    /// Whose picture it is.
    pub fn page(&self) -> Option<PageId> {
        self.picture.as_ref().map(|of| of.of.0)
    }

    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    pub fn root(&self) -> Option<Root> {
        self.picture.as_ref().map(|of| of.of)
    }

    /// What is seen of its place in the window.
    pub fn seen(&self) -> raster::path::Area {
        self.seen
    }

    /// The window's pixels have nothing of it.
    pub fn is_unseen(&mut self) {
        self.shown = None;
    }

    pub fn map(&self) -> Option<&[Number; 6]> {
        self.map.as_ref()
    }

    /// Whether its tiles are of what is seen in its place, and not of the page.
    fn is_mapped(&self) -> bool {
        self.picture
            .as_ref()
            .is_some_and(|of| of.frame.map.is_some())
    }

    /// Where its area begins in the window.
    pub fn corner(&self) -> (f64, f64) {
        (self.place.left.into(), self.place.top.into())
    }

    /// Where it stands in the window.
    pub fn place(&mut self, place: Place) {
        let to = |from: u32, size: u32| side(i64::from(from) + i64::from(size));
        self.place = raster::path::Area {
            left: to(place.left, 0),
            top: to(place.top, 0),
            right: to(place.left, place.width),
            bottom: to(place.top, place.height),
        };
        self.seen = self.place;
        self.stands_again();
    }

    /// It shows this part of its picture from now on.
    pub fn shows_from(&mut self, from: [u32; 2]) {
        self.from = Some(from);
        self.stands_again();
    }

    /// The same of one in a frame, with what of the window's surroundings it is drawn ahead for.
    pub fn place_in(&mut self, to: Placed, near: raster::path::Area) {
        (self.seen, self.near) = (to.seen, Some(near));
        (self.map, self.whole) = (to.map, to.size);
        let place = to.place;
        if self.place != place {
            self.place = place;
            self.stands_again();
        }
    }

    /// The windows in it that other documents are shown in, and the films, by the numbers that its page has for them.
    pub fn embeds(&self) -> Vec<(Whose, Placed)> {
        let Some(picture) = &self.picture else {
            return Vec::new();
        };
        let frame = &picture.frame;
        if frame.number <= self.let_go {
            return Vec::new();
        }
        let stands = self.stands(frame);
        let of = |embed: &Embed| {
            let on = &frame.layers[embed.layer as usize].on;
            let own = stands.of(on).embed(embed);
            let seen = own.seen.meet(self.seen);
            (embed.of, Placed { seen, ..own })
        };
        frame.embeds.iter().map(of).collect()
    }

    /// Whether it may be seen once the person scrolls a little.
    pub fn is_near(&self) -> bool {
        self.near
            .is_none_or(|near| !near.meet(self.place).is_empty())
    }

    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        let is_in = |at: f64, from: i32, to: i32| at >= f64::from(from) && at < f64::from(to);
        let of = &self.place;
        is_in(x, of.left, of.right) && is_in(y, of.top, of.bottom)
    }

    /// The person turned the wheel by so many pixels at this place of the window, which the page is told. Whether the picture moved.
    pub fn turn(&mut self, over: (f64, f64), delta: (f64, f64)) -> bool {
        self.turn_at(Instant::now(), over, delta)
    }

    fn turn_at(&mut self, now: Instant, over: (f64, f64), delta: (f64, f64)) -> bool {
        let Some(picture) = &self.picture else {
            return false;
        };
        let was = self.scrolled();
        let corner = self.corner();
        let at = [
            over.0 - corner.0 + f64::from(was[0]),
            over.1 - corner.1 + f64::from(was[1]),
        ];
        let is_in = |of: &Area| {
            let sides = [[of.left, of.right], [of.top, of.bottom]];
            (0..2).all(|axis| {
                let [from, to] = sides[axis].map(f64::from);
                (from..to).contains(&at[axis])
            })
        };
        let is_held = picture.frame.holds.iter().any(is_in);
        self.turns += 1;
        let latch = self.latch.filter(|of| of.is_on(over, now));
        let is_there = |of: &Latch| match of.of {
            Turned::Scroller(number) => self.scroller(number).is_some(),
            Turned::Page => true,
            Turned::Unknown => false,
        };
        let latch = latch.filter(is_there);
        let of = match (is_held, latch) {
            (true, _) => Turned::Unknown,
            (false, Some(latch)) => latch.of,
            (false, None) => self.turned(&picture.frame, over, delta),
        };
        self.latch = Some(Latch {
            of,
            from: latch.map_or(over, |latch| latch.from),
            last: now,
        });
        let inner = self.inner.clone();
        self.ahead.push_back((of, [delta.0, delta.1]));
        self.stands_again();
        self.scrolled() != was || self.inner != inner
    }

    fn within(&mut self) {
        let size = self
            .picture
            .as_ref()
            .map_or([0; 2], |of| [of.frame.width, of.frame.height]);
        let room = self.room();
        self.at = std::array::from_fn(|axis| {
            let most = size[axis].saturating_sub(room[axis]);
            self.at[axis].clamp(0.0, f64::from(most))
        });
    }

    /// How much of the page is seen: the area without its scroll bars, which are in the tiles of one that is mapped.
    fn room(&self) -> [u32; 2] {
        let frame = self.picture.as_ref().map(|of| &of.frame);
        let frame = frame.filter(|of| of.map.is_none() && self.map.is_none());
        let bars = frame.map_or([0; 2], |frame| [frame.across, frame.down]);
        let [width, height] = self.size();
        [
            width.saturating_sub(bars[0]),
            height.saturating_sub(bars[1]),
        ]
    }

    /// How large its place is.
    fn size(&self) -> [u32; 2] {
        [self.place.width(), self.place.height()].map(|side| u32::try_from(side).unwrap_or(0))
    }

    /// The bars and the corner between them, in the area's own pixels.
    fn bars(&self, frame: &Frame) -> List {
        let color = |of: u32| {
            let [_, red, green, blue] = of.to_be_bytes();
            [red, green, blue, 255]
        };
        let colors = Colors {
            thumb: color(frame.thumb),
            track: color(frame.track),
        };
        let whole = [frame.width, frame.height];
        let sizes = [self.size(), self.room(), whole, self.scrolled()];
        let all = scroll_bar::of_window(sizes, colors);
        let mut bars = List::default();
        all.into_iter()
            .for_each(|item| bars.put(list::Place::default(), item));
        bars
    }

    /// Draws them where they are in some of these parts of the window.
    fn paint_bars(
        &self,
        Picture { frame, memory, .. }: &Picture,
        parts: &[raster::path::Area],
        target: &mut [u32],
        across: u32,
    ) {
        let ([width, height], raster::path::Area { left, top, .. }) = (self.size(), self.place);
        if let Some(bars) = &frame.bars {
            let place = bars.place as usize * TILE_BYTES;
            let read = |from: usize, to: &mut [[u8; 4]]| {
                memory.read(place + from * size_of::<[u8; 4]>(), to);
            };
            let page = page_bars::Page {
                whole: [frame.width, frame.height],
                seen: self.room(),
                scrolled: self.scrolled(),
            };
            let target = (target, across as usize);
            return page_bars::draw(&bars.parts, &read, &page, parts, [left, top], target);
        }
        let list = self.bars(frame);
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let whole = raster::path::Area {
            left: 0,
            top: 0,
            right: side(width),
            bottom: side(height),
        };
        let [wide, high] = self.room().map(side);
        let picture = raster::list::Picture::new(&list, whole);
        let bars = [
            raster::path::Area {
                left: wide,
                ..whole
            },
            raster::path::Area {
                top: high,
                right: wide,
                ..whole
            },
        ];
        let own = parts.iter().map(|part| part.shifted(-left, -top));
        for part in own.flat_map(|part| bars.map(|bar| bar.meet(part))) {
            if part.is_empty() {
                continue;
            }
            let mut tile = raster::Tile::new(part);
            picture.draw(&mut tile);
            let rows = tile.pixels.chunks_exact(part.width() as usize);
            for (y, row) in (part.top..).zip(rows) {
                // The parts are in the window.
                let start = (top + y) as usize * across as usize;
                let from = (left + part.left) as usize;
                let to = (from + row.len()).min(across as usize);
                let Some(line) = target.get_mut(start + from.min(to)..start + to) else {
                    break;
                };
                for (to, [r, g, b, _]) in line.iter_mut().zip(row) {
                    *to = u32::from_be_bytes([0, *r, *g, *b]);
                }
            }
        }
    }

    /// How far its tiles go by from its corner.
    fn scrolled(&self) -> [u32; 2] {
        match self.is_mapped() {
            true => [0; 2],
            false => self.at.map(|at| at.round() as u32),
        }
    }

    /// Where the next text goes that the person writes in the document, in the pixels of its window, and how often it left one, with whether it
    /// is a password: see `Writes`.
    pub fn writes_at(&self) -> Option<(raster::path::Area, (u32, bool))> {
        let frame = &self.picture.as_ref()?.frame;
        let of = frame.writes.as_ref()?;
        let [x, y] = self.at.map(|at| at.round() as i64);
        let to = |of: u32, by: i64| side(i64::from(of) - by);
        let at = raster::path::Area {
            left: to(of.at.left.min(frame.width), x),
            top: to(of.at.top.min(frame.height), y),
            right: to(of.at.right.min(frame.width), x),
            bottom: to(of.at.bottom.min(frame.height), y),
        };
        Some((at, (of.left, of.is_secret)))
    }

    /// What its renderer is to be told, where that is another than the last.
    pub fn sees(&mut self) -> Option<Sees> {
        let picture = self.picture.as_ref()?;
        let sees = Sees {
            of: picture.of,
            frame: picture.frame.number,
            tiles: match self.near {
                None => wanted(self.size(), self.scrolled()),
                Some(near) => self.wanted_near(near),
            },
            scrollers: self.wanted_within(&picture.frame),
            map: self.map,
            size: self.whole,
        };
        if self.told.as_ref() == Some(&sees) {
            return None;
        }
        self.told = Some(sees.clone());
        Some(sees)
    }

    /// Its renderer has the memory of its tiles back, if it was told of them: it is far from what is seen.
    pub fn lets_go(&mut self) -> Option<Sees> {
        self.told.take()?;
        let picture = self.picture.as_ref()?;
        self.let_go = picture.frame.number;
        Some(Sees::nothing(picture))
    }

    /// What tiles of a document in a frame are seen, and which are where the person may be soon: as many as `wanted` has.
    fn wanted_near(&self, near: raster::path::Area) -> [[u32; 4]; 2] {
        // In a picture of the map that is wanted, and not of that which is there.
        let by = match self.map {
            Some(_) => [0; 2],
            None => self.at.map(|at| at.round() as u32),
        };
        let tiles = |part: raster::path::Area| {
            let of = part.meet(self.place);
            if of.is_empty() {
                return [0; 4];
            }
            let along = |at: i32, from: i32, by: u32| by.saturating_add((at - from) as u32);
            tiles_of([
                along(of.left, self.place.left, by[0]),
                along(of.top, self.place.top, by[1]),
                along(of.right, self.place.left, by[0]),
                along(of.bottom, self.place.top, by[1]),
            ])
        };
        let (seen, near) = (tiles(self.seen), tiles(near));
        let all = if count_of(near) <= TILES / 2 {
            near
        } else {
            seen
        };
        [seen, all]
    }

    /// The same of the boxes that scroll, of those that are no further from the window than it is high: what they show, and as much more to
    /// each side as they show, as far as a quarter of the shared memory has room for all of them.
    fn wanted_within(&self, frame: &Frame) -> Vec<(u32, [[u32; 4]; 2])> {
        let (stands, area) = (self.stands(frame), self.area());
        let far = area.height();
        let near = raster::path::Area {
            left: area.left.saturating_sub(far),
            top: area.top.saturating_sub(far),
            right: area.right.saturating_add(far),
            bottom: area.bottom.saturating_add(far),
        };
        let mut room = TILES / 4;
        let mut all = Vec::new();
        for (of, (stand, at)) in frame
            .scrollers
            .iter()
            .zip(stands.scrollers.iter().zip(&self.inner))
        {
            let [left, top] = at.map(|at| at.round() as u32);
            let wide = of.port.right.saturating_sub(of.port.left);
            let high = of.port.bottom.saturating_sub(of.port.top);
            let port = raster::path::Area {
                left: side(stand.origin[0] + i64::from(left)),
                top: side(stand.origin[1] + i64::from(top)),
                right: side(stand.origin[0] + i64::from(left) + i64::from(wide)),
                bottom: side(stand.origin[1] + i64::from(top) + i64::from(high)),
            };
            if port.meet(near).is_empty() {
                continue;
            }
            let around = |more: u32| {
                let to = |at: u32, size: u32, whole: u32| {
                    let end = at
                        .saturating_add(size)
                        .saturating_add(more.saturating_mul(size));
                    end.min(whole)
                };
                tiles_of([
                    left.saturating_sub(more * wide),
                    top.saturating_sub(more * high),
                    to(left, wide, of.width),
                    to(top, high, of.height),
                ])
            };
            let (seen, more) = (around(0), around(1));
            let more = if count_of(more) <= room { more } else { seen };
            room = room.saturating_sub(count_of(more));
            all.push((of.number, [seen, more]));
        }
        all
    }

    /// Draws it over a window's pixels, `width` to a row. `has_last`: they are still those that this gave them last, but for what others drew
    /// over it. The parts that are drawn.
    pub fn paint(
        &mut self,
        target: &mut [u32],
        width: u32,
        has_last: bool,
    ) -> Vec<raster::path::Area> {
        self.paint_with(&mut Embeds::default(), target, width, has_last)
    }

    /// The same with the pictures of the documents in its frames.
    pub fn paint_with(
        &mut self,
        embeds: &mut Embeds,
        target: &mut [u32],
        width: u32,
        has_last: bool,
    ) -> Vec<raster::path::Area> {
        let rows = side(i64::from(target.len() as u32 / width.max(1)));
        // As far as the window has it.
        let whole = self.place.meet(raster::path::Area {
            left: 0,
            top: 0,
            right: side(i64::from(width)),
            bottom: rows,
        });
        self.seen = whole;
        embeds.settle(self);
        let Some(mut others) = self.damage(width) else {
            return Vec::new();
        };
        embeds.add_damage(width, &mut others);
        // What of the page is another, and what is drawn, which is all where the pixels are not the last ones.
        let damage = match has_last {
            true => others.clone(),
            false => Damage::of(whole),
        };
        let size = [whole.width(), whole.height()].map(|side| u64::try_from(side).unwrap_or(0));
        let room = size[0] * size[1] * COVERED;
        let onto = Onto {
            target,
            width,
            left: [room; 2],
        };
        self.draw((damage.areas(), others.areas()), embeds, onto);
        damage.areas().to_vec()
    }

    /// What of its picture is another than it was, which the pixels are of from now on: all where nothing is known of that. None where
    /// there is no picture.
    pub fn damage(&mut self, width: u32) -> Option<Damage> {
        let picture = self.picture.clone();
        let Some(picture) = picture.filter(|of| of.frame.number > self.let_go) else {
            self.shown = None;
            return None;
        };
        let new = Shown {
            stands: self.stands(&picture.frame),
            picture,
            place: self.place,
            seen: self.seen,
            width,
        };
        let old = self.shown.take();
        let known = old
            .as_ref()
            .and_then(|old| old.damage(&new, self.area().meet(self.seen)));
        let is_new = old.is_none_or(|old| !Arc::ptr_eq(&old.picture.frame, &new.picture.frame));
        self.is_new |= is_new;
        self.shown = Some(new);
        let mut own = Damage::default();
        let known = known.unwrap_or_else(|| Damage::of(self.seen));
        for area in known.areas() {
            own.add(area.meet(self.seen));
        }
        Some(own)
    }

    /// Draws its picture, whose damage was asked for, in these parts of the window, of which the others are not as they were.
    /// How much may be covered for other frames yet.
    pub fn draw(
        &mut self,
        (parts, others): (&[raster::path::Area], &[raster::path::Area]),
        embeds: &mut Embeds,
        onto: Onto<'_>,
    ) -> u64 {
        let Onto {
            target,
            width,
            mut left,
        } = onto;
        let Some(shown) = self.shown.take() else {
            return left[1];
        };
        let (Shown { stands, .. }, frame) = (&shown, &*shown.picture.frame);
        let is_within = shown.picture.within.is_some();
        let room = self.area().meet(self.seen);
        for part in parts.iter().filter(|_| !is_within) {
            for y in part.top..part.bottom {
                let start = y as usize * width as usize;
                let own = start + part.left as usize..start + part.right as usize;
                target[own].fill(frame.ground & 0x00FF_FFFF);
            }
        }
        let inside: Vec<_> = parts.iter().map(|area| area.meet(room)).collect();
        let drawing = Drawing {
            frame,
            memory: &shown.picture.memory,
            stands,
            parts: &inside,
            is_within,
        };
        let inner = self.inner.iter().map(|at| at.map(|at| at.round() as u32));
        let key = (
            shown.picture.of,
            self.scrolled(),
            inner.collect(),
            room,
            width,
        );
        self.backdrops.begin(key, std::mem::take(&mut self.is_new));
        // What of the window is not as it was, of the layers so far.
        let others: Vec<_> = others.iter().map(|area| area.meet(room)).collect();
        let mut changed = None;
        let fits = Drawing::layers(frame, self.area(), &mut left[usize::from(is_within)]);
        let mut tiles: Vec<&Tile> = frame.tiles.iter().collect();
        tiles.retain(|tile| fits[tile.layer as usize]);
        tiles.sort_by_key(|tile| tile.layer);
        let mut tiles = tiles.chunk_by(|a, b| a.layer == b.layer).peekable();
        // What was below a group, in each of the parts.
        let mut below: Option<(&Group, Vec<Vec<u32>>)> = None;
        let mut groups = frame.groups.iter().peekable();
        for (number, layer) in (0..).zip(&*frame.layers) {
            if let Some((of, kept)) = below.take_if(|(of, _)| of.end == number) {
                compose::fade((&mut *target, width), &inside, kept, of.opacity);
            }
            if let Some(of) = groups.next_if(|of| of.first == number) {
                // It is seen whole where there are too many.
                let size = |part: &raster::path::Area| part.width() as u64 * part.height() as u64;
                let costs = GROUP * inside.iter().map(size).sum::<u64>();
                let left = &mut left[usize::from(is_within)];
                if let Some(rest) = left.checked_sub(costs) {
                    *left = rest;
                    below = Some((of, compose::kept((&*target, width), &inside)));
                }
            }
            let own = tiles.next_if(|own| own[0].layer == number);
            let own = own.unwrap_or_default();
            if let Some(embed) = frame.embeds.iter().find(|of| of.layer == number) {
                let key = (shown.picture.of.0, embed.of);
                let cover = Cover {
                    drawing: &drawing,
                    embed,
                    tiles: own,
                };
                let onto = Onto {
                    target: &mut *target,
                    width,
                    left,
                };
                left[1] = embeds.draw(key, &cover, &others, onto);
                continue;
            }
            let backdrop = frame.backdrops.iter().find(|of| of.layer == number);
            // The picture of a frame filters nothing that is below it.
            let backdrop = backdrop.filter(|_| !is_within);
            let stand = stands.of(&layer.on);
            for tile in own {
                let made = backdrop.map(|of| {
                    changed =
                        (others.iter()).fold(changed, |all, area| backdrop::around(all, *area));
                    let room = room.meet(stand.clip);
                    let pixels = (&*target, width);
                    (self.backdrops).picture(of, stand.origin, room, pixels, &mut changed)
                });
                drawing.tile(tile, (&mut *target, width), made);
            }
        }
        if let Some((of, kept)) = below {
            compose::fade((&mut *target, width), &inside, kept, of.opacity);
        }
        if inside != parts {
            self.paint_bars(&shown.picture, parts, target, width);
        }
        self.shown = Some(shown);
        left[1]
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use apiclient_messages::Document;
    use apiclient_messages::picture::{
        Backdrop, Cut, FILTERED, Held, LAYERS, Layer, MEMORY, Number, STEPS, Step, Sticky,
        TILE_BYTES,
    };

    fn on(grounds: &[Ground]) -> Few<Layer, { LAYERS as usize }> {
        let layer = |on: &Ground| Layer {
            on: on.clone(),
            opacity: Number(1.0),
        };
        Few::new(grounds.iter().map(layer).collect()).expect("no more than that")
    }

    pub fn picture(
        number: u32,
        height: u32,
        (top, wheels): (u32, u32),
        holds: Vec<Area>,
    ) -> Picture {
        let memory = Region::new(MEMORY);
        // The tile of the second row is red, and its last line green.
        memory.write(
            3 * TILE_BYTES,
            &vec![[255, 0, 0, 255]; (TILE * TILE) as usize],
        );
        let last = 3 * TILE_BYTES + TILE_BYTES - 4 * TILE as usize;
        memory.write(last, &[[0, 255, 0, 255]; TILE as usize]);
        let tile = Tile {
            place: 3,
            column: 0,
            row: 1,
            layer: 0,
        };
        Picture {
            of: (PageId::for_test(7), Document(1)),
            top: (PageId::for_test(7), Document(1)),
            within: None,
            is_picker: false,
            memory: Arc::new(memory),
            frame: Arc::new(Frame {
                number,
                at: 0,
                width: 300,
                height,
                left: 0,
                top,
                wheels,
                across: 0,
                down: 0,
                thumb: 0,
                track: 0,
                bars: None,
                writes: None,
                lines: Few::new(Vec::new()).expect("none"),
                letters: Few::new(Vec::new()).expect("none"),
                holds: Few::new(holds).expect("a few"),
                ground: 0x00AB_CDEF,
                scrollers: Few::new(Vec::new()).expect("none"),
                stickies: Few::new(Vec::new()).expect("none"),
                layers: on(&[Ground::Page]),
                tiles: Few::new(vec![tile]).expect("one"),
                backdrops: Few::new(Vec::new()).expect("none"),
                embeds: Few::new(Vec::new()).expect("none"),
                groups: Few::new(Vec::new()).expect("none"),
                map: None,
            }),
        }
    }

    #[test]
    fn a_page_is_drawn_where_the_person_has_it() {
        let mut view = PageView::default();
        view.place(Place {
            left: 10,
            top: 5,
            width: 300,
            height: 100,
        });
        view.show(Some(picture(1, 1000, (0, 0), Vec::new())));
        assert!(view.turn((20.0, 20.0), (50.0, 420.0)));
        let mut target = vec![1; 320 * 110];
        view.paint(&mut target, 320, false);
        let at = |x: usize, y: usize| target[y * 320 + x];
        // Nothing around it, and the page is no wider than its place, so it does not go to the side.
        assert_eq!([at(9, 50), at(310, 50), at(20, 4), at(20, 105)], [1; 4]);
        // Row 512 of the page, behind the tile, is 92 below the upper edge.
        assert_eq!(
            [at(10, 95), at(10, 96), at(10, 97)],
            [0xFF_0000, 0x00_FF00, 0xAB_CDEF]
        );
        assert_eq!([at(265, 50), at(266, 50)], [0xFF_0000, 0xAB_CDEF]);
        // No further than its end.
        assert!(view.turn((20.0, 20.0), (0.0, 9000.0)));
        assert_eq!(view.scrolled(), [0, 900]);
        assert!(!view.turn((20.0, 20.0), (0.0, 1.0)));
    }

    /// Half of a red one that stands still over a green one that goes by.
    #[test]
    fn a_layer_that_stands_still_is_over_what_goes_by() {
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 100,
            ..Place::default()
        });
        let below = picture(1, 1000, (100, 0), Vec::new());
        let pixels = (TILE * TILE) as usize;
        let red = vec![[128, 0, 0, 128]; pixels];
        below.memory.write(4 * TILE_BYTES, &red);
        let green = vec![[0, 200, 0, 255]; pixels];
        below.memory.write(3 * TILE_BYTES, &green);
        let tile = |place, layer| Tile {
            place,
            column: 0,
            row: 0,
            layer,
        };
        let frame = Frame {
            layers: on(&[Ground::Page, Ground::Window]),
            tiles: Few::new(vec![tile(4, 1), tile(3, 0)]).expect("two"),
            ..Frame::clone(&below.frame)
        };
        view.show(Some(Picture {
            frame: Arc::new(frame),
            ..below
        }));
        let seen = |view: &mut PageView| {
            let mut target = vec![1; 300 * 100];
            view.paint(&mut target, 300, false);
            [target[0], target[99 * 300]]
        };
        assert_eq!(seen(&mut view), [0x80_6400; 2]);
        assert!(view.turn((20.0, 20.0), (0.0, 60.0)));
        // The green one ends at row 256 of the page, 96 below the upper edge.
        assert_eq!(seen(&mut view), [0x80_6400, 0xD5_6677]);
    }

    /// The left half of a layer that stands still turns what goes by below it into its opposite.
    #[test]
    fn a_layer_that_filters_has_what_is_below_it_as_that_goes_by() {
        let mut view = PageView::default();
        view.place(Place {
            left: 2,
            top: 3,
            width: 300,
            height: 100,
        });
        let below = picture(1, 1000, (100, 0), Vec::new());
        let row: Vec<_> = (0..TILE)
            .map(|x| [0, 0, 0, if x < 128 { 255 } else { 0 }])
            .collect();
        below
            .memory
            .write(4 * TILE_BYTES, &row.repeat(TILE as usize));
        let green = vec![[0, 200, 0, 255]; (TILE * TILE) as usize];
        below.memory.write(3 * TILE_BYTES, &green);
        let tile = |place, layer| Tile {
            place,
            column: 0,
            row: 0,
            layer,
        };
        let mut by = [0.0; 20];
        for at in 0..3 {
            (by[at * 5 + at], by[at * 5 + 4]) = (-1.0, 1.0);
        }
        by[18] = 1.0;
        let number = |v: f32| Number(v);
        let backdrop = Backdrop {
            layer: 1,
            area: Area {
                left: 0,
                top: 0,
                right: 200,
                bottom: 50,
            },
            map: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(number),
            steps: Few::new(vec![Step::Colors { by: by.map(number) }]).expect("one"),
        };
        let frame = Frame {
            layers: on(&[Ground::Page, Ground::Window]),
            tiles: Few::new(vec![tile(4, 1), tile(3, 0)]).expect("two"),
            backdrops: Few::new(vec![backdrop]).expect("one"),
            ..Frame::clone(&below.frame)
        };
        view.show(Some(Picture {
            frame: Arc::new(frame),
            ..below
        }));
        let seen = |view: &mut PageView| {
            let mut target = vec![1; 310 * 110];
            view.paint(&mut target, 310, false);
            [(2, 3), (129, 52), (130, 3), (2, 53), (2, 39)].map(|(x, y)| target[y * 310 + x])
        };
        let (own, other, ground) = (0xC800, 0xFF_37FF, 0x54_3210);
        assert_eq!(seen(&mut view), [other, other, own, own, other]);
        // The green one ends at row 256 of the page, 36 below the upper edge.
        assert!(view.turn((20.0, 20.0), (0.0, 120.0)));
        assert_eq!(seen(&mut view), [other, ground, own, 0xAB_CDEF, ground]);
    }

    /// What the window kept of the pictures before is what it makes of each picture alone, and what changed nothing is not made again.
    #[test]
    fn a_picture_that_follows_others_is_drawn_as_it_is_alone() {
        let memory = Arc::new(Region::new(MEMORY));
        // Each tile has a pattern of its own, and lets through what is below it here and there.
        for place in 0..24_u32 {
            let pixel = |at: u32| {
                let [x, y] = [at % TILE, at / TILE];
                let v = ((x / 9 + place * 5) * (y / 7 + place) * 37 % 256) as u8;
                let alpha = [255, 0, 130][((x / 40 + y / 30 + place) % 3) as usize];
                [v, v / 2, 255 - v, 255].map(|v| (u32::from(v) * alpha / 255) as u8)
            };
            let all: Vec<_> = (0..TILE * TILE).map(pixel).collect();
            memory.write(place as usize * TILE_BYTES, &all);
        }
        let place = Place {
            left: 7,
            top: 5,
            width: 500,
            height: 400,
        };
        let seen = |view: &mut PageView| {
            let mut target = vec![0x33_4455; 520 * 420];
            view.paint(&mut target, 520, false);
            target
        };
        let shadow = Step::Shadow {
            across: Number(30.0),
            down: Number(-20.0),
            sigma: Number(2.0),
            color: 0x40_00FF,
        };
        let filter = |layer, [left, right]: [u32; 2], steps: Vec<Step>| Backdrop {
            layer,
            area: Area {
                left,
                top: 20,
                right,
                bottom: 380,
            },
            map: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(Number),
            steps: Few::new(steps).expect("a few"),
        };
        let blur = |sigma| Step::Blur {
            sigma: Number(sigma),
        };
        let two = |right| {
            vec![
                filter(1, [30, 300], vec![blur(4.0)]),
                filter(2, [100, right], vec![blur(2.0), shadow.clone()]),
            ]
        };
        // The places of two tiles of each layer, beside each other, and the filters.
        let pictures = [
            ([[0, 1], [2, 3], [4, 5], [6, 7]], two(460)),
            ([[0, 8], [2, 3], [4, 5], [6, 7]], two(460)),
            ([[0, 8], [2, 3], [4, 5], [9, 7]], two(460)),
            ([[0, 8], [10, 3], [4, 5], [9, 7]], two(460)),
            ([[11, 8], [10, 3], [4, 12], [9, 7]], two(460)),
            ([[11, 8], [10, 3], [4, 12], [9, 7]], two(300)),
            ([[11, 8], [10, 3], [4, 12], [9, 7]], two(300)[1..].to_vec()),
            ([[11, 13], [10, 3], [4, 12], [9, 7]], two(460)),
        ];
        let mut view = PageView::default();
        view.place(place);
        // One whose pixels stay, as those of a window do.
        let (mut kept, mut pixels) = (PageView::default(), vec![0x33_4455; 520 * 420]);
        kept.place(place);
        for (number, (places, backdrops)) in (1..).zip(pictures) {
            let tiles = (0..).zip(places).flat_map(|(layer, places)| {
                (0..).zip(places).map(move |(column, place)| Tile {
                    place,
                    column,
                    row: 0,
                    layer,
                })
            });
            let new = picture(number, 1000, (0, 0), Vec::new());
            let frame = Frame {
                width: 600,
                layers: on(&[Ground::Page, Ground::Window, Ground::Window, Ground::Window]),
                tiles: Few::new(tiles.collect()).expect("eight"),
                backdrops: Few::new(backdrops).expect("two"),
                ..Frame::clone(&new.frame)
            };
            let new = || Picture {
                of: (PageId::for_test(7), Document(1)),
                top: (PageId::for_test(7), Document(1)),
                within: None,
                is_picker: false,
                memory: memory.clone(),
                frame: Arc::new(frame.clone()),
            };
            view.show(Some(new()));
            kept.show(Some(new()));
            let parts = kept.paint(&mut pixels, 520, number > 1);
            let drawn = parts.iter().map(|of| of.width() * of.height()).sum::<i32>();
            assert!(number != 2 || drawn < 500 * 400, "{parts:?}");
            if number == 5 {
                // It is not drawn, and the next one has what changed.
                continue;
            }
            let mut alone = PageView::default();
            alone.place(place);
            alone.show(Some(new()));
            let alone = seen(&mut alone);
            assert!(seen(&mut view) == alone, "picture {number}");
            assert!(pixels == alone, "picture {number} by its parts");
        }
        // A tile that says it is as it was is taken for that, below what filters it.
        let last = seen(&mut view);
        let made = |view: &PageView| {
            let own = view.backdrops.made(1).expect("it filters");
            own.pixels.to_vec()
        };
        let before = made(&view);
        let shown = view.picture.take().expect("it is there");
        let frame = Arc::new(Frame::clone(&shown.frame));
        view.picture = Some(shown);
        memory.write(11 * TILE_BYTES, &[[9; 4]; (TILE * TILE) as usize]);
        view.show(Some(Picture {
            of: (PageId::for_test(7), Document(1)),
            top: (PageId::for_test(7), Document(1)),
            within: None,
            is_picker: false,
            memory,
            frame,
        }));
        assert!(seen(&mut view) != last && made(&view) == before);
    }

    /// A list in a round box in the page, and a longer one in that: the window moves the innermost that goes on, cuts them off, and draws no
    /// more than that again.
    #[test]
    fn a_box_in_the_page_moves_before_the_page_hears_of_it() {
        let area = |[left, top, right, bottom]: [u32; 4]| Area {
            left,
            top,
            right,
            bottom,
        };
        let scroller = |number, on, port: [u32; 4], round, height| Scroller {
            number,
            on,
            port: area(port),
            cut: Cut {
                area: area(port),
                corners: [Number(round); 4],
            },
            width: port[2] - port[0],
            height,
            left: 0,
            top: 0,
        };
        let new = picture(1, 1000, (0, 0), Vec::new());
        // Each row of a tile has its number as its colour, half seen in the inner one.
        let row = |at: u32, alpha: u32| {
            [at % 256 * alpha / 255, 0, 0, alpha].map(|v| u8::try_from(v).expect("a colour"))
        };
        for (place, alpha) in [(4, 255), (5, 102)] {
            let all: Vec<_> = (0..TILE * TILE).map(|at| row(at / TILE, alpha)).collect();
            new.memory.write(place * TILE_BYTES, &all);
        }
        let tile = |place, layer| Tile {
            place,
            column: 0,
            row: 0,
            layer,
        };
        let frame = Frame {
            scrollers: Few::new(vec![
                scroller(7, Ground::Page, [20, 10, 120, 90], 20.0, 200),
                scroller(9, Ground::Scroller { at: 0 }, [10, 20, 60, 60], 0.0, 90),
            ])
            .expect("two"),
            layers: on(&[
                Ground::Page,
                Ground::Scroller { at: 0 },
                Ground::Scroller { at: 1 },
            ]),
            tiles: Few::new(vec![tile(4, 1), tile(5, 2)]).expect("two"),
            ..Frame::clone(&new.frame)
        };
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 100,
            ..Place::default()
        });
        view.show(Some(Picture {
            frame: Arc::new(frame),
            ..new
        }));
        let mut target = vec![0; 300 * 100];
        view.paint(&mut target, 300, false);
        let ground = 0x00AB_CDEF;
        let at = |target: &[u32], x: usize, y: usize| target[y * 300 + x];
        // Its corner is round, and nothing of it is beside it.
        assert_eq!(
            [(20, 10), (19, 50), (120, 50)].map(|(x, y)| at(&target, x, y)),
            [ground; 3]
        );
        assert_eq!(
            [(21, 50), (60, 10)].map(|(x, y)| at(&target, x, y)),
            [40 << 16, 0]
        );
        let mixed = |inner: u32, outer: u32| (inner * 102 / 255 + (outer * 153 + 127) / 255) << 16;
        assert_eq!(at(&target, 40, 50), mixed(20, 40));
        // Of the page nothing is another, and of the inner one 50 are left, which is all that it goes.
        assert!(view.turn((40.0, 50.0), (0.0, 30.0)));
        let parts = view.paint(&mut target, 300, true);
        let inner = raster::path::Area {
            left: 30,
            top: 30,
            right: 80,
            bottom: 70,
        };
        assert_eq!(parts, [inner]);
        assert_eq!(at(&target, 40, 50), mixed(50, 40));
        assert!(view.turn((40.0, 50.0), (0.0, 90.0)));
        // It ends there, and the next turn is for the one around it once the person paused.
        assert!(!view.turn((40.0, 50.0), (0.0, 15.0)));
        let later = Instant::now() + Latch::PAUSE;
        assert!(view.turn_at(later, (40.0, 50.0), (0.0, 15.0)));
        view.paint(&mut target, 300, true);
        assert_eq!(at(&target, 40, 50), mixed(85, 55));
        assert_eq!(view.scrolled(), [0, 0]);
        let mut alone = vec![0; 300 * 100];
        view.paint(&mut alone, 300, false);
        assert!(target == alone);
        // Beside both it is the page's.
        assert!(view.turn((200.0, 50.0), (0.0, 25.0)));
        assert_eq!(view.scrolled(), [0, 25]);
        let wants = view.sees().expect("it is new").wants();
        let seen = wants
            .scrollers
            .iter()
            .map(|of| (of.scroller, of.seen.bottom));
        assert_eq!(seen.collect::<Vec<_>>(), [(7, 256), (9, 256)]);
    }

    /// A head that sticks once it is 50 pixels from the upper edge, as long as the box that it is in goes on for 100 more.
    #[test]
    fn what_sticks_stays_before_the_page_hears_of_a_turn() {
        let new = picture(1, 1000, (0, 0), Vec::new());
        new.memory.write(
            4 * TILE_BYTES,
            &vec![[0, 0, 255, 255]; (TILE * TILE) as usize],
        );
        let nothing = Held {
            end: None,
            start: None,
        };
        let tile = |place, layer, row| Tile {
            place,
            column: 0,
            row,
            layer,
        };
        let frame = Frame {
            stickies: Few::new(vec![Sticky {
                on: Ground::Page,
                across: nothing,
                down: Held {
                    end: None,
                    start: Some([Number(-50.0), Number(100.0)]),
                },
            }])
            .expect("one"),
            layers: on(&[Ground::Page, Ground::Sticky { at: 0 }]),
            tiles: Few::new(vec![tile(3, 0, 2), tile(4, 1, 0)]).expect("two"),
            ..Frame::clone(&new.frame)
        };
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 300,
            ..Place::default()
        });
        view.show(Some(Picture {
            frame: Arc::new(frame),
            ..new
        }));
        let mut target = vec![0; 300 * 300];
        // Where the tile of the head ends, which has its place at the page's beginning.
        let ends = |view: &mut PageView, target: &mut [u32]| {
            view.paint(target, 300, true);
            (0..300).take_while(|y| target[y * 300] == 0xFF).count()
        };
        assert_eq!(ends(&mut view, &mut target), 256);
        for (by, wanted) in [(30.0, 226), (50.0, 206), (70.0, 206), (40.0, 166)] {
            assert!(view.turn((5.0, 5.0), (0.0, by)));
            assert_eq!(ends(&mut view, &mut target), wanted, "{by}");
        }
    }

    /// A frame that asks for more than the window does: each of its layers makes what is below it a little lighter.
    #[test]
    fn what_a_frame_asks_beyond_the_limit_is_not_filtered() {
        let of = |steps: Vec<Step>| {
            let below = picture(1, 1000, (0, 0), Vec::new());
            let black = vec![[0, 0, 0, 255]; (TILE * TILE) as usize];
            below.memory.write(3 * TILE_BYTES, &black);
            let tile = |layer| Tile {
                place: 3,
                column: 0,
                row: 0,
                layer,
            };
            let area = Area {
                left: 0,
                top: 0,
                right: u32::MAX,
                bottom: u32::MAX,
            };
            let backdrop = |layer| Backdrop {
                layer,
                area: area.clone(),
                map: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(Number),
                steps: Few::new(steps.clone()).expect("a few"),
            };
            let frame = Frame {
                layers: on(&vec![Ground::Window; LAYERS as usize]),
                tiles: Few::new((0..LAYERS).map(tile).collect()).expect("one for each"),
                backdrops: Few::new((1..LAYERS).map(backdrop).collect()).expect("so many"),
                ..Frame::clone(&below.frame)
            };
            let memory = below.memory.clone();
            let mut view = PageView::default();
            view.place(Place {
                width: 300,
                height: 400,
                ..Place::default()
            });
            view.show(Some(Picture {
                frame: Arc::new(frame),
                ..below
            }));
            let mut target = vec![1; 300 * 400];
            view.paint(&mut target, 300, false);
            // The same picture again is not filtered again.
            let first = target[0];
            memory.write(3 * TILE_BYTES, &[[9, 9, 9, 255]; TILE as usize]);
            view.paint(&mut target, 300, false);
            let has_any = first != 0;
            assert_eq!(target[0], if has_any { first } else { 0x09_0909 });
            first & 0xFF
        };
        let mut lighter = [0.0; 20];
        for at in 0..3 {
            (lighter[at * 5 + at], lighter[at * 5 + 4]) = (1.0, 2.0 / 255.0);
        }
        lighter[18] = 1.0;
        let lighter = Step::Colors {
            by: lighter.map(Number),
        };
        let fit = FILTERED / (300 * 400);
        assert!(fit < u64::from(LAYERS - 1));
        assert_eq!(u64::from(of(vec![lighter.clone()])), 2 * fit);
        // A blur that reaches far is as much as all that it reaches, however large it says it is.
        let sigma = Number(f32::MAX);
        assert_eq!(of(vec![lighter.clone(), Step::Blur { sigma }]), 0);
        let far = Step::Shadow {
            across: Number(f32::MIN),
            down: Number(f32::MAX),
            sigma,
            color: 0xFF,
        };
        assert_eq!(of(vec![far; STEPS]), 0);
    }

    #[test]
    fn a_later_picture_stays_where_the_person_is() {
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 100,
            ..Place::default()
        });
        view.show(Some(picture(1, 1000, (0, 0), Vec::new())));
        let first = view.sees().expect("the first");
        assert_eq!(view.sees(), None);
        view.turn((20.0, 20.0), (0.0, 300.0));
        view.show(Some(picture(2, 1200, (0, 0), Vec::new())));
        assert_eq!(view.scrolled(), [0, 300]);
        assert_ne!(view.sees(), Some(first));
        // The page has it elsewhere behind that turn, and nowhere yet with the next one.
        view.show(Some(picture(3, 1200, (40, 1), Vec::new())));
        assert_eq!(view.scrolled(), [0, 40]);
        assert!(view.turn((20.0, 20.0), (0.0, 10.0)));
        view.show(Some(picture(4, 1200, (60, 1), Vec::new())));
        assert_eq!(view.scrolled(), [0, 70]);
    }

    /// Over a list that scrolls by itself the page says first what the turn did.
    #[test]
    fn a_turn_that_may_be_for_something_else_waits_for_the_page() {
        let mut view = PageView::default();
        view.place(Place {
            left: 10,
            width: 300,
            height: 100,
            ..Place::default()
        });
        let list = Area {
            left: 0,
            top: 300,
            right: 50,
            bottom: 400,
        };
        view.show(Some(picture(1, 1000, (0, 0), vec![list])));
        assert!(view.turn((20.0, 20.0), (0.0, 310.0)));
        assert!(!view.turn((20.0, 20.0), (0.0, 50.0)));
        assert!(view.turn((70.0, 20.0), (0.0, 50.0)));
        view.show(Some(picture(2, 1000, (310, 2), Vec::new())));
        assert_eq!(view.scrolled(), [0, 360]);
    }

    #[test]
    fn no_window_wants_more_than_half_of_the_memory() {
        for size in [[1280, 720], [3840, 2160], [100, 4000]] {
            let [_, [left, top, right, bottom]] = wanted(size, [700, 90_000]);
            assert!(
                (right - left) * (bottom - top) <= TILES as u32 / 2,
                "{size:?}"
            );
            assert!(top * TILE <= 90_000 && bottom * TILE >= 90_000 + size[1]);
        }
    }
}

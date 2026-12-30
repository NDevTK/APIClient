//! What the window shows of one film: which picture that is by the film's clock, and its tiles in the memory that is shared with the zone, which go by
//! the rules of `ToRenderer::Shown` and `ToHost::Drawn`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use apiclient_messages::List;
use apiclient_messages::films::{self, Break, Clock, Does, Times};
use apiclient_messages::picture::{
    Area, Frame, Ground, Layer, Number, TILE, TILE_BYTES, TILES, Tile, UNSHOWN, Wanted,
};
use apiclient_messages::visit::Size;
use apiclient_sandbox::region::Region;

use crate::crew::Crew;
use crate::draw::{Back, Look, Pixels};
use crate::reel::Reel;
use crate::strip::{Held, Name};
use video::Budget;

/// The shared memory, of which all films of the page have tiles.
pub struct Wall {
    pub memory: Arc<Region>,
    free: Mutex<BTreeSet<u32>>,
}

impl Wall {
    pub fn new(memory: Arc<Region>) -> Wall {
        Wall {
            memory,
            free: Mutex::new((0..TILES as u32).collect()),
        }
    }

    /// So many places, or none where there are not as many.
    fn takes(&self, count: usize) -> Option<Vec<u32>> {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        let has_room = free.len() >= count;
        has_room.then(|| (0..count).filter_map(|_| free.pop_first()).collect())
    }

    fn gives(&self, places: impl IntoIterator<Item = u32>) {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        free.extend(places);
    }
}

/// What the zone wants of it.
#[derive(Clone, PartialEq)]
struct Wants {
    size: [u32; 2],
    of: Wanted,
}

/// What the last frame shows.
struct Drawn {
    /// The picture and its number in the film, with that of the clock by which it has its turn.
    name: Name,
    number: usize,
    clock: u32,
    size: [u32; 2],
    map: Option<[Number; 6]>,
    tiles: BTreeMap<[u32; 2], u32>,
}

/// So long before its moment a picture is drawn, in milliseconds: what is said once the clock is another comes no later than that.
const AHEAD: f64 = 100.0;
/// So many are decoded behind the last that is drawn: some take a few times as long as others.
const DECODED: usize = 8;
/// How far one goes on at once that is behind its clock, in microseconds of the film: a picture is seen now and then while it comes after.
const BEHIND: u64 = 250_000;

pub struct Screen {
    reel: Reel,
    /// What came of a file, of which more comes.
    file: Vec<u8>,
    clock: Option<Clock>,
    crew: Crew,
    budget: Budget,
    /// Whether it was told that it is broken.
    is_told: bool,
    /// How many clocks it had.
    clocks: u32,
    wants: Option<Wants>,
    /// The last frame's number, and that of the one that is shown.
    last: u32,
    shown: u32,
    /// The places of the frames that may be seen.
    frames: VecDeque<(u32, Vec<u32>)>,
    drawn: Option<Drawn>,
    /// The pictures that canvases are to have, by a time of the film and a size, and the places of those that the zone has not taken yet.
    asked: VecDeque<(u64, Size)>,
    given: VecDeque<Vec<u32>>,
}

/// What came of drawing a picture.
enum Came {
    Drawn,
    /// All that is wanted of it was there.
    Nothing,
    /// The decoder makes none of it: the one before stays.
    Broken,
    /// Other films have the memory.
    Full,
}

/// When there is something to do for a film.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Next {
    Now,
    /// In so many milliseconds.
    In(f64),
    /// Once the zone says something.
    Told,
}

impl Screen {
    /// `file`: where its pictures are, if they are in one that is there.
    pub fn new(file: Option<Held>, crew: Crew, budget: Budget) -> Screen {
        Screen {
            reel: match file {
                Some(file) => Reel::of_file(file, crew.clone(), budget.clone()),
                None => Reel::new(crew.clone(), budget.clone()),
            },
            crew,
            budget,
            file: Vec::new(),
            clock: None,
            is_told: false,
            clocks: 0,
            wants: None,
            last: 0,
            shown: 0,
            frames: VecDeque::new(),
            drawn: None,
            asked: VecDeque::new(),
            given: VecDeque::new(),
        }
    }

    pub fn goes(&mut self, clock: Clock) {
        self.clock = Some(clock);
        self.clocks += 1;
    }

    /// Where the film stops, once.
    pub fn breaks(&mut self) -> Option<Break> {
        let broken = self.reel.broken().filter(|_| !self.is_told);
        self.is_told |= broken.is_some();
        broken
    }

    /// Its page does this with it.
    pub fn does(&mut self, does: &Does) {
        match does {
            Does::Part { bytes, is_last } => {
                self.file.extend_from_slice(bytes);
                if *is_last {
                    self.reel = Reel::of_file(
                        Box::new(std::mem::take(&mut self.file)),
                        self.crew.clone(),
                        self.budget.clone(),
                    );
                    self.clocks += 1;
                }
            }
            Does::Head { .. } | Does::Shots { .. } | Does::Bytes { .. } => self.reel.does(does),
            Does::Line { .. } => {
                self.reel.does(does);
                // What is drawn may have another number, or be gone.
                self.clocks += 1;
            }
            Does::Shows { at, size } => self.asked.push_back((*at, size.clone())),
            Does::File { .. } | Does::Goes { .. } | Does::Opens | Does::Ends => {
                unreachable!("the zone says them by itself")
            }
        }
    }

    /// The window shows this frame, and wants this, or nothing.
    pub fn is_shown(&mut self, frame: u32, size: &Size, wants: Wanted, wall: &Wall) {
        self.shown = frame;
        if wants.all.right == 0 {
            self.wants = None;
            self.reel.rests();
            self.lets_go(wall);
            return;
        }
        self.wants = Some(Wants {
            size: [size.width, size.height],
            of: wants,
        });
        self.frees(frame, wall);
    }

    /// Gives back what no frame from this one on has.
    fn frees(&mut self, from: u32, wall: &Wall) {
        let mut old = BTreeSet::new();
        while let Some((_, places)) = self.frames.pop_front_if(|(number, _)| *number < from) {
            old.extend(places);
        }
        for (_, places) in &self.frames {
            for place in places {
                old.remove(place);
            }
        }
        let own = self.drawn.iter().flat_map(|of| of.tiles.values());
        for place in own {
            old.remove(place);
        }
        wall.gives(old);
    }

    /// Gives back all.
    pub fn lets_go(&mut self, wall: &Wall) {
        self.drawn = None;
        self.frees(u32::MAX, wall);
    }

    /// The first picture that was given for a canvas is taken.
    pub fn is_taken(&mut self, wall: &Wall) {
        wall.gives(self.given.pop_front().unwrap_or_default());
    }

    /// Whether a canvas waits for a picture.
    pub fn has_asks(&self) -> bool {
        !self.asked.is_empty()
    }

    /// The places of the next picture that a canvas is to have and its times, or none where there is none, or no room for it now. One that is not has no places.
    pub fn shows(&mut self, wall: &Wall) -> Option<(Vec<u32>, Times)> {
        const NEVER: Times = Times { begins: 0, ends: 0 };
        let (at, size) = self.asked.front()?;
        let tiles = films::tiles_of(size).filter(|_| !self.reel.is_empty());
        let Some([across, down]) = tiles else {
            self.asked.pop_front();
            self.given.push_back(Vec::new());
            return Some((Vec::new(), NEVER));
        };
        let places = wall.takes((across * down) as usize)?;
        let (at, size) = (*at, [size.width, size.height]);
        self.asked.pop_front();
        self.reel.lingers();
        let number = self.reel.at(at);
        let Some(picture) = self.reel.picture(number) else {
            wall.gives(places);
            self.given.push_back(Vec::new());
            return Some((Vec::new(), NEVER));
        };
        let look = Look::new(picture, size, self.reel.is_file());
        let (memory, own) = (wall.memory.clone(), places.clone());
        self.crew.all(places.len(), move |i| {
            let corner = [i as u32 % across, i as u32 / across].map(|at| at * TILE);
            let mut pixels: Box<Pixels> = Box::new([[0; 4]; _]);
            look.tile(corner, &mut pixels);
            memory.write(own[i] as usize * TILE_BYTES, &pixels[..]);
        });
        // A page that draws a film goes on to its next pictures.
        while self.reel.goes_ahead(number + 1..number + 1 + DECODED) {}
        self.given.push_back(places.clone());
        Some((places, self.reel.times(number)))
    }

    /// Does what is next, at this moment of the page's clock: a frame, if one comes of that, and when there is more.
    pub fn next(&mut self, now: f64, wall: &Wall) -> (Option<Frame>, Next) {
        if self.last == 0 {
            // The window asks for tiles of what it has a frame of.
            return (Some(self.frame(now, [0; 2], None)), Next::Told);
        }
        let wants = self.clock.zip(self.wants.clone());
        let Some((clock, wants)) = wants.filter(|_| !self.reel.is_empty()) else {
            return (None, Next::Told);
        };
        if self.last - self.shown >= UNSHOWN {
            return (None, self.goes_ahead(&clock, now).unwrap_or(Next::Told));
        }
        let reel = &self.reel;
        let is_now = reel.at(clock.at(now));
        let (mut number, mut at) = (is_now, now);
        let own = self.drawn.as_ref();
        if let Some(own) = own.filter(|own| own.clock == self.clocks && own.number >= is_now) {
            (number, at) = (own.number, now);
            // All of that is there: the next one has its turn.
            if self.missing(&wants).is_empty() {
                let next = own.number + 1;
                let when = (next < reel.len()).then(|| clock.when(reel.begins(next)));
                let Some(when) = when.flatten() else {
                    return (None, Next::Told);
                };
                if when - now > AHEAD {
                    let next = self.goes_ahead(&clock, now);
                    return (None, next.unwrap_or(Next::In(when - now - AHEAD)));
                }
                (number, at) = (next, when.max(now));
            }
        } else if let Some(own) = own.filter(|own| own.clock == self.clocks) {
            let middle = reel.at(reel.begins(own.number) + BEHIND);
            let all = own.number + 1..is_now + 1;
            number = reel.catches_up(all, middle.max(own.number + 1));
        }
        if self.reel.broken().is_some() && own.is_none_or(|own| own.number != number) {
            return (None, Next::Told);
        }
        match self.draws(number, &wants, wall) {
            Came::Drawn => {
                let frame = self.frame(at, wants.size, wants.of.map);
                (Some(frame), Next::Now)
            }
            // It goes on from there by the new clock.
            Came::Nothing => (None, Next::Now),
            Came::Full => (None, Next::In(AHEAD)),
            Came::Broken => (None, Next::Told),
        }
    }

    /// Decodes a picture of those that come next, while nothing else is to be done.
    fn goes_ahead(&mut self, clock: &Clock, now: f64) -> Option<Next> {
        let own = self.drawn.as_ref().filter(|_| clock.rate.0 > 0.0)?;
        let next = (own.number + 1).max(self.reel.at(clock.at(now)));
        let is_more = self.reel.goes_ahead(next..next + DECODED);
        is_more.then_some(Next::Now)
    }

    /// The tiles that are wanted of the picture that is drawn and are not there.
    fn missing(&self, wants: &Wants) -> Vec<[u32; 2]> {
        let all = tiles_of(wants);
        match &self.drawn {
            Some(own) if own.size == wants.size && own.map == wants.of.map => {
                let is_missing = |at: &[u32; 2]| !own.tiles.contains_key(at);
                all.into_iter().filter(is_missing).collect()
            }
            _ => all,
        }
    }

    /// Draws what is wanted of a picture and is not there.
    fn draws(&mut self, number: usize, wants: &Wants, wall: &Wall) -> Came {
        let name = self.reel.name(number);
        let is_same =
            |own: &Drawn| own.name == name && own.size == wants.size && own.map == wants.of.map;
        let clock = self.clocks;
        if !self.drawn.as_ref().is_some_and(is_same) {
            self.drawn = Some(Drawn {
                name,
                number,
                clock,
                size: wants.size,
                map: wants.of.map,
                tiles: BTreeMap::new(),
            });
        }
        let missing = self.missing(wants);
        let own = self.drawn.as_mut().expect("just made");
        (own.number, own.clock) = (number, clock);
        if missing.is_empty() {
            return Came::Nothing;
        }
        let Some(picture) = self.reel.picture(number) else {
            return Came::Broken;
        };
        let Some(places) = wall.takes(missing.len()) else {
            return Came::Full;
        };
        let look = Look::new(picture, wants.size, self.reel.is_file());
        let back = wants.of.map.as_ref().map(Back::new);
        let memory = wall.memory.clone();
        let tiles: Vec<([u32; 2], u32)> = missing.into_iter().zip(places).collect();
        own.tiles.extend(tiles.iter().copied());
        self.crew.all(tiles.len(), move |i| {
            let (at, place) = tiles[i];
            let corner = at.map(|at| at * TILE);
            let mut pixels: Box<Pixels> = Box::new([[0; 4]; _]);
            match &back {
                None => look.tile(corner, &mut pixels),
                Some(Some(back)) => look.mapped(corner, back, &mut pixels),
                Some(None) => {}
            }
            memory.write(place as usize * TILE_BYTES, &pixels[..]);
        });
        Came::Drawn
    }

    /// The next frame, of what is drawn.
    fn frame(&mut self, at: f64, size: [u32; 2], map: Option<[Number; 6]>) -> Frame {
        self.last += 1;
        let tiles: Vec<Tile> = (self.drawn.iter().flat_map(|of| &of.tiles))
            .map(|([column, row], place)| Tile {
                place: *place,
                column: *column,
                row: *row,
                layer: 0,
            })
            .collect();
        let places = tiles.iter().map(|of| of.place).collect();
        self.frames.push_back((self.last, places));
        let layer = Layer {
            on: Ground::Page,
            opacity: Number(1.0),
        };
        Frame {
            number: self.last,
            at: at.max(0.0) as u32,
            width: size[0],
            height: size[1],
            left: 0,
            top: 0,
            wheels: 0,
            map,
            across: 0,
            down: 0,
            thumb: 0,
            track: 0,
            bars: None,
            holds: List::default(),
            writes: None,
            lines: List::default(),
            letters: List::default(),
            ground: 0,
            scrollers: List::default(),
            layers: List::new(vec![layer]).expect("one"),
            stickies: List::default(),
            groups: List::default(),
            tiles: List::new(tiles).expect("each has a place of its own"),
            backdrops: List::default(),
            embeds: List::default(),
        }
    }
}

/// The tiles that are seen, or where nothing is, those that are near to it.
fn tiles_of(wants: &Wants) -> Vec<[u32; 2]> {
    let part = match wants.of.seen.right {
        0 => &wants.of.all,
        _ => &wants.of.seen,
    };
    let Area {
        left,
        top,
        right,
        bottom,
    } = *part;
    let [across, down] = match wants.of.map {
        // It is cut off where the map ends.
        Some(_) => [right, bottom],
        None => [right.min(wants.size[0]), bottom.min(wants.size[1])],
    };
    let along = |from: u32, to: u32| from / TILE..to.div_ceil(TILE);
    let row = |row: u32| along(left, across).map(move |column| [column, row]);
    along(top, down).flat_map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::tests::crew;
    use crate::reel::tests::{FILM, budget, reel};
    use apiclient_messages::picture::MEMORY;

    const SIZE: Size = Size {
        width: 300,
        height: 200,
    };

    fn part(right: u32, bottom: u32) -> Area {
        Area {
            left: 0,
            top: 0,
            right,
            bottom,
        }
    }

    fn wants(right: u32, bottom: u32) -> Wanted {
        Wanted {
            seen: part(right, bottom),
            all: part(right, bottom),
            scrollers: List::default(),
            map: None,
        }
    }

    fn clock(since: u32, at: u64, rate: f32) -> Clock {
        Clock {
            since,
            at,
            end: 10_000_000,
            rate: Number(rate),
            loud: Number(0.0),
            is_shifted: false,
        }
    }

    fn begun() -> (Screen, Wall) {
        let wall = Wall::new(Arc::new(Region::new(MEMORY)));
        let mut screen = Screen::new(Some(Box::new(FILM)), crew(2), budget());
        screen.goes(clock(0, 0, 0.0));
        let (first, next) = screen.next(0.0, &wall);
        assert_eq!((first.expect("a frame").number, next), (1, Next::Told));
        screen.is_shown(1, &SIZE, wants(512, 256), &wall);
        (screen, wall)
    }

    #[test]
    fn one_that_stands_is_drawn_once() {
        let (mut screen, wall) = begun();
        let (frame, _) = screen.next(5.0, &wall);
        let frame = frame.expect("a picture");
        assert_eq!((frame.number, frame.at, frame.tiles.len()), (2, 5, 2));
        assert!(matches!(screen.next(6.0, &wall), (None, Next::Told)));
        // Of less it has all.
        screen.is_shown(2, &SIZE, wants(256, 256), &wall);
        assert!(screen.next(7.0, &wall).0.is_none());
    }

    #[test]
    fn one_that_goes_has_each_picture_at_its_moment() {
        let (mut screen, wall) = begun();
        screen.goes(clock(100, 0, 1.0));
        let reel = reel();
        let mut now = 100.0;
        let mut seen = Vec::new();
        while seen.len() < reel.len() {
            let (frame, next) = screen.next(now, &wall);
            if let Some(frame) = frame {
                seen.push(frame.at);
                screen.is_shown(frame.number, &SIZE, wants(512, 256), &wall);
            }
            if let Next::In(more) = next {
                now += more;
            }
        }
        let when: Vec<u32> = (0..reel.len())
            .map(|at| 100 + (reel.begins(at) / 1000) as u32)
            .collect();
        let near = |(a, b): (&u32, &u32)| a.abs_diff(*b) <= 1;
        assert!(seen.iter().zip(&when).all(near), "{seen:?} {when:?}");
        // All tiles but those of the last are free again.
        assert_eq!(wall.free.lock().expect("nobody else has it").len(), 318);
        screen.lets_go(&wall);
        assert_eq!(wall.free.lock().expect("nobody else has it").len(), 320);
    }

    #[test]
    fn one_that_stood_goes_on() {
        let (mut screen, wall) = begun();
        assert!(screen.next(0.0, &wall).0.is_some());
        screen.is_shown(2, &SIZE, wants(512, 256), &wall);
        screen.goes(clock(10, 0, 1.0));
        assert!(matches!(screen.next(10.0, &wall), (None, Next::Now)));
        let (frame, _) = screen.next(10.0, &wall);
        assert_eq!(frame.expect("the second picture").at, 110);
    }

    #[test]
    fn a_late_one_passes_over_what_is_gone_by() {
        let (mut screen, wall) = begun();
        screen.goes(clock(0, 0, 1.0));
        let reel = reel();
        let (frame, _) = screen.next(reel.begins(10) as f64 / 1000.0 + 1.0, &wall);
        assert!(frame.is_some());
        assert_eq!(screen.drawn.expect("a picture").number, 10);
    }

    #[test]
    fn no_more_wait_than_may() {
        let (mut screen, wall) = begun();
        screen.goes(clock(0, 0, 1.0));
        assert!(screen.next(0.0, &wall).0.is_some());
        assert!(screen.next(1.0, &wall).0.is_some());
        // Those that come next are decoded meanwhile.
        let more = std::iter::repeat_with(|| screen.next(2.0, &wall));
        let count = more.take_while(|next| matches!(next, (None, Next::Now)));
        assert!((1..=DECODED).contains(&count.count()));
    }
}

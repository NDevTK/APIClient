//! The pictures of films that canvases have. A page that draws a film at each frame asks a little later each time, so what it asks for next is asked for
//! ahead: the picture has gone through the film's process and the zone by the time that somebody waits for it.

use apiclient_messages::films::{Does, Film, Times};
use apiclient_messages::picture::{TILE, TILE_BYTES};
use apiclient_messages::visit::Size;
use apiclient_messages::{Document, ToHost};
use apiclient_sandbox::region::View;
use raster::Pixel;
use raster::image::Pixels;
use renderer_page::FilmPicture;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::Poll;

/// How far pictures are asked for ahead, in microseconds of the film, and how many samples these have at most: a picture takes about a third of that time through the
/// film's process and the zone.
const AHEAD: u64 = 150_000;
const MOST: u64 = 16 << 20;
/// The longest between two frames of a page that draws at each.
const LONGEST: u64 = 200_000;
/// How many are kept beside those.
const KEPT: usize = 3;
/// How much later than its time a picture may come that is asked for: a page that draws a film at each frame has the last one that is there until then, as in
/// Chrome, and does not wait.
const LATE: u64 = 50_000;

/// The pixels of a picture whose tiles have these places, row by row. Nothing is seen through one, whatever is there.
pub fn pixels(sheet: &View, size: &Size, places: &[u32]) -> Vec<Pixel> {
    const WIDE: usize = TILE as usize;
    let [width, height] = [size.width, size.height].map(|side| side as usize);
    let across = width.div_ceil(WIDE);
    let mut all = vec![[0; 4]; width * height];
    for (y, row) in all.chunks_mut(width).enumerate() {
        let places = &places[y / WIDE * across..];
        for (part, place) in row.chunks_mut(WIDE).zip(places) {
            sheet.read(*place as usize * TILE_BYTES + y % WIDE * WIDE * 4, part);
            part.iter_mut().for_each(|pixel| pixel[3] = 255);
        }
    }
    all
}

#[derive(PartialEq)]
enum What {
    /// Nobody was asked yet, as the zone may not know the film.
    Waits,
    Comes,
    /// There, and not had by anybody.
    Is(Pixels),
    Had,
    /// The film has none then.
    Nothing,
}

struct Picture {
    /// The time that it was asked for with, that of the film as it was, and how many were asked for and not there.
    asked: u64,
    since: u64,
    before: u64,
    /// When it is shown: as the pictures before it let us think until it is there.
    times: Times,
    what: What,
}

impl Picture {
    fn is_at(&self, at: u64) -> bool {
        (self.times.begins..self.times.ends).contains(&at)
    }

    fn is_there(&self) -> bool {
        !matches!(self.what, What::Waits | What::Comes)
    }
}

/// What the canvases of one size have of a film.
#[derive(Default)]
struct Line {
    pictures: Vec<Picture>,
    /// The time that was asked for last, and whether somebody waits for its picture.
    last: Option<u64>,
    is_waited_for: bool,
    /// How much of the film went by until the last picture came, and how many had to come before it.
    lead: [u64; 2],
    /// How much of it goes by from one that comes to the next, and when the last one did.
    pace: Option<u64>,
    came: u64,
    /// When the picture begins that was drawn last.
    drawn: u64,
    /// Whether somebody waited for this one, and for the one before.
    has_waited: [bool; 2],
    /// The film is gone.
    is_over: bool,
}

/// Those of all documents of this process.
#[derive(Default)]
pub struct Pictures(Mutex<All>);

#[derive(Default)]
struct All {
    lines: HashMap<(u32, [i32; 2]), Line>,
    /// The document of each film that the zone was told of.
    films: HashMap<u32, Document>,
}

impl Line {
    fn asks(&mut self, asked: u64, times: Times) {
        let before = self.pending();
        self.pictures.push(Picture {
            asked,
            since: self.last.unwrap_or(asked),
            before,
            times,
            what: What::Waits,
        });
    }

    fn pending(&self) -> u64 {
        self.pictures.iter().filter(|of| !of.is_there()).count() as u64
    }

    /// How much of the film goes by until one comes that is asked for now.
    fn long(&self) -> u64 {
        let ([lead, before], pace) = (self.lead, self.pace.unwrap_or(0));
        (lead + self.pending() * pace).saturating_sub(before * pace)
    }

    /// Asks for what is shown behind the picture of these times, so many at most: those that follow it, or of a film that goes by faster than the page draws one for each of its frames.
    fn goes_ahead(&mut self, at: u64, times: Times, most: u64) {
        let step = self.last.and_then(|last| at.checked_sub(last));
        let Some(step) = step.filter(|step| (1..LONGEST).contains(step) && !self.is_over) else {
            return;
        };
        if times.ends == u64::MAX {
            return;
        }
        let long = times.ends - times.begins;
        let place = |at: u64| times.begins + (at - times.begins) / long * long;
        let is_fast = self.has_waited == [false; 2] && step >= long * 3 / 2;
        let (step, first) = match self.has_waited[0] {
            // Behind a frame that waited the next one is as far as it was from the one before, and those from there on as any others.
            true => (long, times.ends.max(place(at + step))),
            false if is_fast => (step, at + step),
            false => (long, place(at) + long),
        };
        // Two until it is known how fast they come.
        let most = if self.pace.is_none() {
            most.min(2)
        } else {
            most
        };
        let waits = self.pictures.iter().filter(|of| !of.is_there());
        let behind = waits.map(|of| of.times.ends).max().unwrap_or(0);
        for of in 0..(AHEAD / step).clamp(1, most) {
            let next = place(first + of * step);
            if self.pictures.iter().any(|own| own.is_at(next + long / 2)) {
                continue;
            }
            // Pictures are mostly as long as those before them.
            let (begins, ends) = (next, next + long);
            // They come one behind the other. So none is asked for behind a later one, nor one that would come when it is not drawn any more.
            let pending = self.pending();
            let is_late = pending > 0 && ends + LATE < at + self.long();
            if pending >= most || begins < behind || is_late {
                continue;
            }
            self.asks(next + long / 2, Times { begins, ends });
        }
    }

    /// Lets go of those that are behind this time first, up to as many as are kept.
    fn trims(&mut self, at: u64, most: usize) {
        while self.pictures.len() > most {
            let far = |of: &Picture| match of.times.ends <= at {
                true => u64::MAX - of.times.ends,
                false => of.times.begins.saturating_sub(at),
            };
            let there = self.pictures.iter().enumerate();
            let there = there.filter(|(_, of)| of.is_there() && !of.is_at(at));
            let Some((first, _)) = there.max_by_key(|(_, of)| far(of)) else {
                return;
            };
            self.pictures.remove(first);
        }
    }
}

impl Pictures {
    fn all(&self) -> MutexGuard<'_, All> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// When the picture begins that is shown then, or none of a film that has none.
    pub fn shown(&self, of: FilmPicture, goes_on: bool) -> Poll<Option<u64>> {
        let mut all = self.all();
        let line = all.lines.entry((of.film, of.size)).or_default();
        let step = line.last.and_then(|last| of.at.checked_sub(last));
        let is_drawn_on = goes_on && step.is_some_and(|step| step < LONGEST);
        let there = line.pictures.iter().filter(|own| {
            own.is_there()
                && own.what != What::Nothing
                && (line.drawn..of.at).contains(&own.times.begins)
        });
        let late = there.max_by_key(|own| own.times.begins);
        let late = late.filter(|_| is_drawn_on);
        let mut own = line.pictures.iter().find(|own| own.is_at(of.at));
        if own.is_none_or(|own| !own.is_there()) {
            own = late.or(own);
        }
        let Some(own) = own else {
            // Whoever waits is told of its time alone.
            let (begins, ends) = (of.at, of.at.saturating_add(1));
            line.asks(of.at, Times { begins, ends });
            (line.is_waited_for, line.has_waited[0]) = (true, true);
            return Poll::Pending;
        };
        line.is_waited_for = !own.is_there();
        let (times, is_one) = (own.times, own.what != What::Nothing);
        if line.is_waited_for {
            line.has_waited[0] = true;
            return Poll::Pending;
        }
        let [width, height] = of.size.map(|side| u64::from(side.unsigned_abs()));
        let most = (MOST / (width * height).max(1)).max(1);
        if is_one {
            line.goes_ahead(of.at, times, most);
        }
        (line.last, line.drawn) = (Some(of.at), times.begins);
        line.has_waited = [false, line.has_waited[0]];
        line.trims(of.at, most as usize + KEPT);
        Poll::Ready(is_one.then_some(times.begins))
    }

    /// The pixels of the one that is shown then, which is there, for whoever asks first. It is asked for once more behind that.
    pub fn takes(&self, of: FilmPicture) -> Poll<Option<Pixels>> {
        let mut all = self.all();
        let key = (of.film, of.size);
        let Some(line) = all.lines.get_mut(&key) else {
            return Poll::Ready(None);
        };
        let own = line.pictures.iter_mut().find(|own| own.is_at(of.at));
        let Some(own) = own else {
            return Poll::Ready(None);
        };
        let pixels = match std::mem::replace(&mut own.what, What::Had) {
            What::Is(pixels) => Some(pixels),
            What::Nothing => {
                own.what = What::Nothing;
                None
            }
            What::Had => {
                (own.what, line.is_waited_for) = (What::Waits, true);
                return Poll::Pending;
            }
            what @ (What::Waits | What::Comes) => {
                own.what = what;
                return Poll::Pending;
            }
        };
        if line.is_over {
            all.lines.remove(&key);
        }
        Poll::Ready(pixels)
    }

    /// The zone was told of a film of this document.
    pub fn has(&self, film: u32, document: Document) {
        self.all().films.insert(film, document);
    }

    /// The film is gone. What a canvas waits for of it comes yet.
    pub fn ends(&self, film: u32) {
        let All { lines, films } = &mut *self.all();
        films.remove(&film);
        lines.retain(|(of, _), line| {
            line.is_over |= *of == film;
            !line.is_over || line.is_waited_for
        });
    }

    /// What the zone is to be asked now: of the films that it knows.
    pub fn questions(&self) -> Vec<ToHost> {
        let All { lines, films } = &mut *self.all();
        let mut asked = Vec::new();
        for ((film, size), line) in lines {
            let Some(document) = films.get(film) else {
                continue;
            };
            let [width, height] = size.map(|side| side.unsigned_abs());
            let waits = line.pictures.iter_mut();
            for own in waits.filter(|of| of.what == What::Waits) {
                own.what = What::Comes;
                asked.push(ToHost::Film {
                    document: *document,
                    film: Film(*film),
                    does: Does::Shows {
                        at: own.asked,
                        size: Size { width, height },
                    },
                });
            }
        }
        asked
    }

    /// The answer to one.
    pub fn came(&self, of: FilmPicture, shown: Option<(Times, Vec<Pixel>)>) {
        let mut all = self.all();
        let Some(line) = all.lines.get_mut(&(of.film, of.size)) else {
            return;
        };
        let its = |own: &Picture| own.asked == of.at && own.what == What::Comes;
        let Some(at) = line.pictures.iter().position(its) else {
            return;
        };
        if let Some(last) = line.last {
            let own = &line.pictures[at];
            line.lead = [last.saturating_sub(own.since), own.before];
            if own.before > 0 {
                let own = last.saturating_sub(line.came).min(LONGEST);
                line.pace = Some(line.pace.map_or(own, |pace| (7 * pace + own) / 8));
            }
            line.came = last;
        }
        let Some((times, pixels)) = shown else {
            // There may have been no room for one that was asked for ahead. Who waits for it asks once more.
            let own = &mut line.pictures[at];
            match own.times.ends - own.times.begins {
                1 => own.what = What::Nothing,
                _ => _ = line.pictures.remove(at),
            }
            return;
        };
        // Whoever waits for that time finds it.
        let times = Times {
            begins: times.begins.min(of.at),
            ends: times.ends.max(of.at.saturating_add(1)),
        };
        let mut others = line.pictures.iter().enumerate();
        let is_known = |(i, own): (usize, &Picture)| {
            i != at && own.is_there() && own.what != What::Had && own.times == times
        };
        if others.any(is_known) {
            line.pictures.remove(at);
            return;
        }
        // One that was had is had again.
        line.pictures
            .retain(|own| own.what != What::Had || own.times != times);
        let own = line.pictures.iter_mut().find(|own| its(own));
        let own = own.expect("it waits yet");
        own.times = times;
        own.what = What::Is(Pixels::multiplied(of.size, pixels));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [i32; 2] = [2, 1];

    fn of(at: u64) -> FilmPicture {
        FilmPicture {
            film: 1,
            at,
            size: SIZE,
        }
    }

    /// The times that the zone is asked for.
    fn asked(all: &Pictures) -> Vec<u64> {
        let questions = all.questions().into_iter();
        let asked = questions.map(|question| match question {
            ToHost::Film {
                does: Does::Shows { at, .. },
                ..
            } => at,
            _ => panic!("another question"),
        });
        asked.collect()
    }

    /// The answer to one, of a film whose pictures last so long.
    fn answers(all: &Pictures, at: u64, long: u64) {
        let begins = at / long * long;
        let ends = begins + long;
        let pixels = vec![[(begins / long) as u8, 0, 0, 255]; 2];
        all.came(of(at), Some((Times { begins, ends }, pixels)));
    }

    fn new() -> Pictures {
        let all = Pictures::default();
        all.has(1, apiclient_messages::Document(1));
        all
    }

    /// How many pictures of a film a page has seen that draws 600 times, one frame in 16.7 ms, if each comes so long after it was asked for, and one no sooner than so long
    /// after another, how many it asked for, and how late the latest was. The page stands while it waits.
    fn drawn(long: u64, delay: u64, each: u64) -> [usize; 3] {
        let (all, mut comes, mut free) = (new(), Vec::new(), 0);
        let (mut waits, mut last, mut seen, mut count, mut late) = (None, u64::MAX, 0, 0, 0);
        for now in (0..600).map(|frame| 5_000 + frame * 16_667) {
            let there = comes.extract_if(.., |(due, _): &mut (u64, u64)| *due <= now);
            there.for_each(|(_, at)| answers(&all, at, long));
            let at = waits.unwrap_or(now);
            waits = Some(at);
            if let Poll::Ready(begins) = all.shown(of(at), true) {
                let begins = begins.expect("a picture");
                late = late.max(at.saturating_sub(begins + long));
                assert!(last == u64::MAX || begins >= last);
                if begins == last {
                    waits = None;
                } else if let Poll::Ready(pixels) = all.takes(of(begins)) {
                    let own = pixels.expect("it is there").pixels[0][0];
                    assert_eq!(own, (begins / long) as u8);
                    (waits, last, seen) = (None, begins, seen + 1);
                }
            }
            for at in asked(&all) {
                free = free.max(now) + each;
                comes.push((free + delay, at));
                count += 1;
            }
        }
        [seen, count, late as usize]
    }

    /// 600 frames are 10 seconds: once the first pictures came each is there in its time, and hardly one is asked for that nobody sees.
    #[test]
    fn a_film_that_is_drawn_on_is_there_ahead() {
        for (long, delay, least) in [
            (16_667, 50_000, 590),
            (16_667, 100_000, 575),
            (33_333, 50_000, 295),
            (33_333, 110_000, 285),
            (41_708, 30_000, 238),
            (40_000, 90_000, 240),
        ] {
            let [seen, count, _] = drawn(long, delay, 0);
            assert!(seen >= least, "{long}, {delay}: {seen}");
            assert!(count < seen + 30, "{long}, {delay}: {count} for {seen}");
        }
        // One of more pictures than the page draws.
        assert!(drawn(8_333, 50_000, 0)[0] >= 590);
    }

    /// Where fewer can be made than the film has, those that are made are seen, and not long after their time.
    #[test]
    fn what_a_slow_machine_makes_is_drawn() {
        for (each, delay) in [
            (18_000, 20_000),
            (25_000, 60_000),
            (40_000, 20_000),
            (60_000, 20_000),
        ] {
            let [seen, count, late] = drawn(16_667, delay, each);
            assert!(seen * each as usize > 9_500_000, "{each}: {seen}");
            assert!(count < seen + 30, "{each}: {count} for {seen}");
            assert!(late < 200_000, "{each}: {late}");
        }
    }

    /// What was had is asked for again, and a film that is gone keeps no more than what somebody waits for.
    #[test]
    fn pixels_are_had_once_and_go_with_their_film() {
        let all = new();
        assert!(all.shown(of(7), false).is_pending());
        assert_eq!(asked(&all), [7]);
        answers(&all, 7, 100);
        assert!(all.takes(of(7)).is_ready() && all.takes(of(9)).is_pending());
        assert_eq!(asked(&all), [7]);
        answers(&all, 7, 100);
        assert!(all.takes(of(9)).is_ready());
        assert!(all.shown(of(150), false).is_pending());
        all.questions();
        all.ends(1);
        all.came(of(150), None);
        assert_eq!(all.shown(of(150), false), Poll::Ready(None));
        assert_eq!(all.takes(of(150)), Poll::Ready(None));
        assert!(all.all().lines.is_empty());
    }
}

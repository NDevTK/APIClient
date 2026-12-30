//! The pictures of a film by the times at which they are shown, each decoded as it is asked for.

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;

use apiclient_messages::films::{Break, Coding, Does, Times};
use media::track::Codec;

use crate::crew::Crew;
use crate::strip::{Head, Held, Name, Placed, Shots, Strip, shots};
use video::{Budget, Decoder, Frame, Wrong};

#[derive(Default)]
pub struct Reel {
    strip: Strip,
    /// The places of the pictures there, in the order in which they are shown.
    order: Vec<u32>,
    /// With the head that it is for, and the last picture that it took.
    decoder: Option<(u32, Decoder)>,
    /// Who makes its pictures, and what the frames of that may have, together with those of the other films.
    crew: Crew,
    budget: Budget,
    last: Option<Name>,
    /// Those that are made, or will be, and may be asked for yet.
    ready: BTreeMap<Name, Arc<Frame>>,
    /// Those of which it is not known yet whether they are whole, in the order in which they are decoded.
    begun: VecDeque<Begun>,
    /// When the last picture that was asked for is shown, and the one that the decoder began with.
    floor: i64,
    began: i64,
    /// How long before that one the pictures are kept, in microseconds.
    behind: i64,
    /// The first of which the decoder made nothing, behind which it makes none.
    broken: Option<Break>,
}

/// A picture that the decoder has taken.
struct Begun {
    name: Name,
    /// None of one that is none by its first bytes.
    frame: Option<Arc<Frame>>,
    /// What is said of the film where the picture is not whole, or none where that may be so.
    breaks: Option<Break>,
}

impl Reel {
    /// One without any picture yet.
    pub fn new(crew: Crew, budget: Budget) -> Reel {
        Reel {
            crew,
            budget,
            ..Reel::default()
        }
    }

    /// Nobody sees it: it keeps nothing that its bytes make again.
    pub fn rests(&mut self) {
        (self.decoder, self.last) = (None, None);
        self.ready.clear();
        self.begun.clear();
    }

    /// Of the first track of a file whose pictures are decoded here, or one without any.
    pub fn of_file(file: Held, crew: Crew, budget: Budget) -> Reel {
        let mut reel = Reel::new(crew, budget);
        if let Some((head, shots)) = read(&file) {
            reel.strip = Strip::of_file(head, shots, file);
            reel.is_laid();
        }
        reel
    }

    /// Does what the page says of its pictures, which come in pieces.
    pub fn does(&mut self, does: &Does) {
        if self.strip.does(does) {
            self.is_laid();
        }
    }

    /// Its pictures are others from now on.
    fn is_laid(&mut self) {
        let all = self.strip.all();
        self.order = (0..all.len() as u32).collect();
        self.order.sort_by_key(|at| all[*at as usize].shown);
        self.ready
            .retain(|(piece, _), _| self.strip.has_piece(*piece));
    }

    /// How many pictures it has.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_file(&self) -> bool {
        self.strip.is_file()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn placed(&self, number: usize) -> Placed {
        self.strip.all()[self.order[number] as usize]
    }

    pub fn name(&self, number: usize) -> Name {
        self.placed(number).name
    }

    /// When the picture of this number is shown first, in the order in which they are.
    pub fn begins(&self, number: usize) -> u64 {
        u64::try_from(self.placed(number).shown).unwrap_or(0)
    }

    /// From when until before when it is shown: the last one without end.
    pub fn times(&self, number: usize) -> Times {
        Times {
            begins: self.begins(number),
            ends: if number + 1 < self.len() {
                self.begins(number + 1)
            } else {
                u64::MAX
            },
        }
    }

    /// The number of the picture that is shown at a time: the first before any.
    pub fn at(&self, time: u64) -> usize {
        let shown = |at: &u32| self.strip.all()[*at as usize].shown;
        let time = i64::try_from(time).unwrap_or(i64::MAX);
        let behind = self.order.partition_point(|at| shown(at) <= time);
        behind.saturating_sub(1)
    }

    /// Where a decoder begins that is to come to a picture: one that needs none before it, and which is not shown behind it.
    fn start(&self, to: usize) -> usize {
        let shown = self.strip.all()[to].shown;
        let is_one =
            |at: &usize| self.strip.all()[*at].is_sync && self.strip.all()[*at].shown <= shown;
        (0..=to).rev().find(is_one).unwrap_or(0)
    }

    /// Which picture the decoder takes next, if it goes on where it is.
    fn next(&self, to: usize) -> Option<usize> {
        let last = self.last?;
        let is_last = |at: &usize| self.strip.all()[*at].name == last;
        (self.start(to).saturating_sub(1)..to)
            .rev()
            .find(is_last)
            .map(|at| at + 1)
    }

    /// The picture of this number, or none of one that is none. Those that are shown before it are let go.
    pub fn picture(&mut self, number: usize) -> Option<Arc<Frame>> {
        let Placed { name, shown, .. } = self.placed(number);
        self.floor = shown;
        let to = self.order[number] as usize;
        if !self.ready.contains_key(&name) && self.next(to).is_none() {
            // It is at another place of the film, and those that were decoded ahead are of the one before.
            self.ready.clear();
            self.begun.clear();
        }
        let is_begun = self.reaches(number, true);
        // One of those before it that is broken is where the film stops.
        let is_open = |reel: &Reel| match is_begun {
            true => reel.begun.iter().any(|of| of.name == name),
            false => !reel.begun.is_empty(),
        };
        while self.broken.is_none() && is_open(self) {
            self.looks();
        }
        let strip = &self.strip;
        self.ready
            .retain(|name, _| strip.find(*name).shot.shown >= shown.saturating_sub(self.behind));
        let picture = self.ready.get(&name);
        picture.filter(|of| of.is_whole()).cloned()
    }

    /// Canvases have pictures of it too, by the page's own time, which is behind that of the pictures that the window is given ahead.
    pub fn lingers(&mut self) {
        self.behind = 200_000;
    }

    /// Which picture is seen next of one that is behind its time: none of these but the last has its moment yet. The latest that is made already, or else one from
    /// the middle of them on that the decoder comes to soon, where it does not begin anew behind that.
    pub fn catches_up(&self, numbers: Range<usize>, middle: usize) -> usize {
        let last = numbers.end - 1;
        let is_made = |of: &Arc<Frame>| of.is_over();
        let is_ready = |number: &usize| self.ready.get(&self.name(*number)).is_some_and(is_made);
        let comes = |number: usize| self.next(self.order[number] as usize).is_some();
        let made = numbers.rev().find(is_ready);
        let next = (middle..last).find(|number| comes(*number));
        made.or(next.filter(|_| comes(last))).unwrap_or(last)
    }

    /// Begins one of these pictures behind the last that was asked for, the first that is not begun, if there is one and room for it.
    pub fn goes_ahead(&mut self, numbers: Range<usize>) -> bool {
        if numbers.start < self.len() {
            // Those before are late, and passed over where they can be.
            self.floor = self.floor.max(self.placed(numbers.start).shown);
        }
        let is_over = |of: &Begun| of.frame.as_ref().is_none_or(|of| of.is_over());
        while self.begun.front().is_some_and(is_over) {
            self.looks();
        }
        // The one that is wanted next has room beside it.
        let has_room = self.decoder.as_ref().is_none_or(|(_, of)| of.fits() > 1);
        let mut next = numbers.start..numbers.end.min(self.len());
        let next = next.find(|number| !self.ready.contains_key(&self.name(*number)));
        let next = next.filter(|_| has_room && self.broken.is_none());
        next.is_some_and(|number| self.reaches(number, false))
    }

    pub fn broken(&self) -> Option<Break> {
        self.broken
    }

    /// Waits for the first of those that were begun, and learns whether it is whole.
    fn looks(&mut self) {
        let Some(first) = self.begun.pop_front() else {
            return;
        };
        if first.breaks.is_some() && !first.frame.is_some_and(|of| of.is_whole()) {
            self.broken = first.breaks;
            self.begun.clear();
        }
    }

    /// Has the decoder take all up to this one. Whether it did. `is_wanted`: now, and not once there is room for it.
    fn reaches(&mut self, number: usize, is_wanted: bool) -> bool {
        let to = self.order[number] as usize;
        if self.ready.contains_key(&self.strip.all()[to].name) {
            return true;
        }
        let next = self.next(to).unwrap_or_else(|| {
            self.last = None;
            self.start(to)
        });
        (next..=to).all(|at| self.takes(at, is_wanted))
    }

    /// Has the decoder take this one. Not so where there is no room for it, or where the film ends with it.
    fn takes(&mut self, at: usize, is_wanted: bool) -> bool {
        let Placed { name, shown, .. } = self.strip.all()[at];
        let found = self.strip.find(name);
        let (number, head) = found.head;
        let is_first = self.last.is_none();
        if self.decoder.as_ref().map(|(head, _)| *head) != Some(number) {
            let budget = self.budget.clone();
            let new = head.and_then(|of| match of.coding {
                Coding::Avc => Decoder::h264(&of.record, budget).ok(),
                Coding::Vp9 => Some(Decoder::vp9(budget)),
                Coding::Av1 => Some(Decoder::av1(budget)),
                _ => None,
            });
            self.decoder = new.map(|new| (number, new));
        }
        let decoder = self.decoder.as_mut().map(|(_, decoder)| decoder);
        let mut begun = Err(Wrong::Broken);
        if let (Some(decoder), Some(bytes)) = (decoder, found.bytes) {
            if is_first {
                decoder.resets();
            }
            if shown < self.floor.saturating_sub(self.behind) && decoder.is_last(bytes) {
                // Its time is over, and nobody else needs it.
                self.last = Some(name);
                return true;
            }
            begun = decoder.begins(bytes);
            let is_full = |of: &Result<_, Wrong>| of.as_ref().is_err_and(|why| *why == Wrong::Full);
            if is_full(&begun) && !is_wanted {
                return false;
            }
            while is_full(&begun) {
                // The first of those that are made now leaves room behind it, and then those that somebody might ask for: the ones that canvases had, and at last those that
                // were made ahead.
                let first = self.begun.pop_front();
                if let Some(first) = &first {
                    let is_whole = first.frame.as_ref().is_some_and(|of| of.is_whole());
                    if first.breaks.is_some() && !is_whole {
                        (self.broken, self.last) = (first.breaks, Some(name));
                        self.begun.clear();
                        return false;
                    }
                }
                let floor = self.floor;
                let far = |of: &Placed| match of.shown < floor {
                    true => (1, i64::MAX - of.shown),
                    false => (0, of.shown),
                };
                let all = self.strip.all().iter();
                let all = all.filter(|of| self.ready.contains_key(&of.name));
                let old = all.max_by_key(|of| far(of)).map(|of| of.name);
                if old.is_none() && first.is_none() {
                    break;
                }
                if let Some(old) = old.filter(|_| first.is_none()) {
                    self.ready.remove(&old);
                }
                begun = decoder.begins(bytes);
            }
        }
        self.last = Some(name);
        if is_first {
            self.began = shown;
        }
        // What is shown before the first may be made of pictures before that. Chrome 159 names the picture that comes to the decoder behind the broken one.
        let next = self.strip.all().get(at + 1);
        let next = next.filter(|_| found.bytes.is_some());
        let next = next.map(|of| self.strip.find(of.name).shot);
        let breaks = (shown >= self.began).then(|| Break {
            shot: next.unwrap_or(Break::GONE.shot),
            is_cut: next.is_none(),
        });
        let (frame, works) = begun.ok().unzip();
        if let Some(frame) = frame
            .as_ref()
            .filter(|_| shown >= self.floor.saturating_sub(self.behind))
        {
            self.ready.insert(name, frame.clone());
        }
        let is_end = frame.is_none() && breaks.is_some();
        self.begun.push_back(Begun {
            name,
            frame,
            breaks,
        });
        for work in works.into_iter().flatten() {
            // Whether it is whole its frame says.
            self.crew.later(move || _ = work.run());
        }
        !is_end
    }
}

/// How a file's pictures are coded, and where they are.
fn read(file: &[u8]) -> Option<(Head, Shots)> {
    let one = |of: &Codec| {
        Some(match of {
            Codec::Avc(record) => (Coding::Avc, record.clone()),
            Codec::Vp9 => (Coding::Vp9, Box::default()),
            // Its samples have themselves what the record says.
            Codec::Av1(_) => (Coding::Av1, Box::default()),
            _ => return None,
        })
    };
    let (track, samples) = media::samples(file, |of| one(of).is_some())?;
    let (coding, record) = one(&track.codec)?;
    u32::try_from(samples.len()).ok()?;
    Some((Head { coding, record }, shots(&track, &samples)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::crew::tests::crew;
    use apiclient_messages::films::{Kind, Shot, Stretch};
    use apiclient_messages::{Bytes, List};

    /// 16 pictures, of which some are shown before others that are decoded first.
    pub const FILM: &[u8] = include_bytes!("../../../video/tests/films/arithmetic.mp4");
    /// As many of the same size, with another record.
    const OTHER: &[u8] = include_bytes!("../../../video/tests/films/lengths.mp4");

    pub fn budget() -> Budget {
        Budget::new(1 << 24)
    }

    pub fn reel() -> Reel {
        Reel::of_file(Box::new(FILM), crew(3), budget())
    }

    fn sum(of: &Frame) -> u64 {
        let rows = |plane: usize| {
            (0..of.height >> usize::from(plane > 0)).flat_map(move |row| of.row(plane, row))
        };
        let all = (0..3).flat_map(rows).zip(1..);
        all.map(|(of, at): (&u8, u64)| u64::from(*of) * at).sum()
    }

    fn sums(reel: &mut Reel) -> Vec<u64> {
        let all = 0..reel.len();
        all.map(|at| sum(&reel.picture(at).expect("a picture")))
            .collect()
    }

    #[test]
    fn a_picture_is_the_same_whichever_was_asked_for_before() {
        let mut reel = reel();
        let all = sums(&mut reel);
        for step in [7, 11, 3] {
            for at in (0..all.len()).map(|at| at * step % all.len()) {
                assert_eq!(sum(&reel.picture(at).expect("a picture")), all[at], "{at}");
            }
        }
    }

    #[test]
    fn a_time_has_the_last_picture_that_began() {
        let reel = reel();
        for at in 0..reel.len() {
            let begins = reel.begins(at);
            assert_eq!(reel.at(begins), at);
            assert_eq!(reel.at(begins.saturating_sub(1)), at.saturating_sub(1));
        }
        assert_eq!(reel.at(u64::MAX), reel.len() - 1);
    }

    #[test]
    fn what_is_no_film_has_no_pictures() {
        for end in [0, 8, 40, 700] {
            assert!(Reel::of_file(Box::new(&FILM[..end]), Crew::default(), budget()).is_empty());
        }
    }

    #[test]
    fn a_broken_one_names_the_picture_behind() {
        let mut film = FILM.to_vec();
        // From the picture at 1.1 seconds on, behind which that at 1.2 comes to the decoder.
        film[5218..6280].fill(0xFF);
        let mut reel = Reel::of_file(Box::new(film), Crew::default(), budget());
        assert!(reel.picture(10).is_some() && reel.broken().is_none());
        assert!(reel.picture(11).is_none());
        let broken = reel.broken().expect("where it is");
        assert!(!broken.is_cut);
        assert_eq!((broken.shot.shown, broken.shot.length), (1_200_000, 139));
    }

    fn laid(stretches: &[Stretch]) -> Does {
        Does::Line {
            of: Kind::Pictures,
            stretches: List::new(stretches.to_vec()).expect("a few"),
            is_last: true,
        }
    }

    /// A film as a page appends it: this one, the other behind it, and then this one's last eight pictures in place of some of that.
    #[test]
    fn pieces_are_a_film_in_the_order_of_their_line() {
        let mut film = Reel::new(crew(2), budget());
        let mut wanted = Vec::new();
        let mut line = Vec::new();
        for (number, file, by) in [(0, FILM, 0), (1, OTHER, 1_600_000)] {
            let (head, shots) = read(file).expect("a film");
            film.does(&Does::Head {
                of: Kind::Pictures,
                head: number,
                coding: head.coding,
                record: Bytes::new(&head.record[..]).expect("short"),
            });
            let shots = shots.into_iter().map(|(at, shot)| {
                let bytes = &file[at as usize..][..shot.length as usize];
                let shown = shot.shown + by;
                (Shot { shown, ..shot }, bytes)
            });
            let (shots, bytes): (Vec<Shot>, Vec<&[u8]>) = shots.unzip();
            for some in [&shots[..5], &shots[5..]] {
                film.does(&Does::Shots {
                    of: Kind::Pictures,
                    piece: number,
                    head: number,
                    shots: List::new(some.to_vec()).expect("a few"),
                });
            }
            for of in bytes {
                film.does(&Does::Bytes {
                    of: Kind::Pictures,
                    piece: number,
                    bytes: Bytes::new(of).expect("short"),
                });
            }
            wanted.extend(sums(&mut Reel::of_file(
                Box::new(file),
                Crew::default(),
                budget(),
            )));
            line.push(Stretch {
                piece: number,
                from: 0,
                to: 16,
            });
            film.does(&laid(&line));
            assert_eq!(sums(&mut film), wanted);
        }
        let last = film.name(31);
        assert!(film.picture(31).is_some());
        // The first is gone, and the decoder goes on where it was.
        film.does(&laid(&line[1..]));
        assert_eq!((film.len(), film.name(15)), (16, last));
        assert_eq!(sums(&mut film), wanted[16..]);
    }

    /// Of a film that is asked for ahead in a jump, each picture is had with room for hardly more than what the decoder keeps.
    #[test]
    fn what_was_made_ahead_gives_way() {
        // A picture and what it is made at have 5.5 bytes for each of 112 by 80 samples, and this film keeps four.
        for count in [6, 9, 30] {
            let mut reel = Reel::of_file(Box::new(FILM), crew(3), Budget::new(count * 49_280));
            reel.lingers();
            for number in [0, 3, 4, 2, 8, 9, 7, 15, 10, 11] {
                assert!(reel.picture(number).is_some(), "{count}: {number}");
                while reel.goes_ahead(number + 1..number + 9) {}
            }
        }
    }
}

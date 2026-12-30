//! The pictures of a film by the times at which they are shown, each decoded as it is asked for.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use apiclient_messages::films::{Break, Coding, Does};
use media::isobmff;
use media::track::Codec;

use crate::strip::{Head, Held, Name, Placed, Shots, Strip, shots};
use video::Budget;
use video::h264::{Decoder, Frame};

#[derive(Default)]
pub struct Reel {
    strip: Strip,
    /// The places of the pictures there, in the order in which they are shown.
    order: Vec<u32>,
    /// With the head that it is for, and the last picture that it took.
    decoder: Option<(u32, Decoder)>,
    /// What the frames of that may have, together with those of the other films.
    budget: Budget,
    last: Option<Name>,
    /// Those that are decoded and may be asked for yet, or none where that was in vain.
    ready: BTreeMap<Name, Option<Arc<Frame>>>,
    /// When the last picture that was asked for is shown, and the one that the decoder began with.
    floor: i64,
    began: i64,
    /// The first of which the decoder made nothing, behind which it makes none.
    broken: Option<Break>,
}

impl Reel {
    /// One without any picture yet.
    pub fn new(budget: Budget) -> Reel {
        Reel {
            budget,
            ..Reel::default()
        }
    }

    /// Nobody sees it: it keeps nothing that its bytes make again.
    pub fn rests(&mut self) {
        (self.decoder, self.last) = (None, None);
        self.ready.clear();
    }

    /// Of the first track of a file whose pictures are decoded here, or one without any.
    pub fn of_file(file: Held, budget: Budget) -> Reel {
        let mut reel = Reel::new(budget);
        if let Some((record, shots)) = read(&file) {
            let coding = Coding::Avc;
            reel.strip = Strip::of_file(Head { coding, record }, shots, file);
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
        }
        self.reaches(number);
        let strip = &self.strip;
        self.ready
            .retain(|name, _| strip.find(*name).shot.shown >= shown);
        self.ready.get(&name).cloned().flatten()
    }

    /// Decodes one of these pictures behind the last that was asked for, the first that is not there, if there is one.
    pub fn goes_ahead(&mut self, numbers: Range<usize>) -> bool {
        let mut next = numbers.start..numbers.end.min(self.len());
        let next = next.find(|number| !self.ready.contains_key(&self.name(*number)));
        let next = next.filter(|_| self.broken.is_none());
        next.map(|number| self.reaches(number)).is_some()
    }

    pub fn broken(&self) -> Option<Break> {
        self.broken
    }

    fn reaches(&mut self, number: usize) {
        let to = self.order[number] as usize;
        if self.ready.contains_key(&self.strip.all()[to].name) {
            return;
        }
        let next = self.next(to).unwrap_or_else(|| {
            self.last = None;
            self.start(to)
        });
        for at in next..=to {
            let picture = self.decodes(at);
            if self.broken.is_some() {
                return;
            }
            if self.strip.all()[at].shown >= self.floor {
                self.ready.insert(self.strip.all()[at].name, picture);
            }
        }
    }

    fn decodes(&mut self, at: usize) -> Option<Arc<Frame>> {
        let Placed { name, shown, .. } = self.strip.all()[at];
        let found = self.strip.find(name);
        let (number, head) = found.head;
        let is_first = self.last.replace(name).is_none();
        if is_first {
            self.began = shown;
        }
        if self.decoder.as_ref().map(|(head, _)| *head) != Some(number) {
            let head = head.filter(|of| of.coding == Coding::Avc);
            let new = head.map(|of| Decoder::new(&of.record, self.budget.clone()));
            self.decoder = new.and_then(Result::ok).map(|new| (number, new));
        }
        let (decoder, bytes) = (self.decoder.as_mut(), found.bytes);
        let picture = decoder.zip(bytes).and_then(|((_, decoder), bytes)| {
            if is_first {
                decoder.resets();
            }
            decoder.decode(bytes).ok()
        });
        // What is shown before the first may be made of pictures before that. Chrome 159 names the picture that comes to the decoder behind the broken one.
        if picture.is_none() && shown >= self.began {
            let next = self.strip.all().get(at + 1);
            let next = next.filter(|_| bytes.is_some());
            let next = next.map(|of| self.strip.find(of.name).shot);
            self.broken = Some(Break {
                shot: next.unwrap_or(Break::GONE.shot),
                is_cut: next.is_none(),
            });
        }
        picture
    }
}

/// The record of the decoder of a file's pictures, and where these are.
fn read(file: &[u8]) -> Option<(Box<[u8]>, Shots)> {
    let is_one = |of: &Codec| matches!(of, Codec::Avc(_));
    let (track, samples) = isobmff::samples(file, is_one)?;
    let Codec::Avc(record) = &track.codec else {
        unreachable!("it was asked for");
    };
    u32::try_from(samples.len()).ok()?;
    Some((record.clone(), shots(&track, &samples)))
}

#[cfg(test)]
pub mod tests {
    use super::*;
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
        Reel::of_file(Box::new(FILM), budget())
    }

    fn sum(of: &Frame) -> u64 {
        let all = of.planes.iter().flat_map(|plane| &plane.samples);
        let all = all.zip(1..).map(|(of, at): (&u8, u64)| u64::from(*of) * at);
        all.sum()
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
            assert!(Reel::of_file(Box::new(&FILM[..end]), budget()).is_empty());
        }
    }

    #[test]
    fn a_broken_one_names_the_picture_behind() {
        let mut film = FILM.to_vec();
        // From the picture at 1.1 seconds on, behind which that at 1.2 comes to the decoder.
        film[5218..6280].fill(0xFF);
        let mut reel = Reel::of_file(Box::new(film), budget());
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
        let mut film = Reel::new(budget());
        let mut wanted = Vec::new();
        let mut line = Vec::new();
        for (number, file, by) in [(0, FILM, 0), (1, OTHER, 1_600_000)] {
            let (record, shots) = read(file).expect("a film");
            film.does(&Does::Head {
                of: Kind::Pictures,
                head: number,
                coding: Coding::Avc,
                record: Bytes::new(&record[..]).expect("short"),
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
            wanted.extend(sums(&mut Reel::of_file(Box::new(file), budget())));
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
}

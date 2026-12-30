//! The pictures of a film by the times at which they are shown, each decoded as it is asked for. They are in one file, or in pieces, of which the page says
//! how they follow each other.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, Range};
use std::sync::Arc;

use apiclient_messages::films::{Break, Shot, Stretch};
use media::isobmff::{self, fragment, movie};
use media::track::{Codec, Sample, micros};
use video::Budget;
use video::h264::{Decoder, Frame};

/// A picture by its piece and its place there.
pub type Name = (u32, u32);

/// Bytes that somebody keeps for it.
pub type Held = Box<dyn Deref<Target = [u8]> + Send>;

enum Bytes {
    File(Held),
    Pieces(Vec<u8>),
}

/// Where the bytes of each picture begin, and what is known of it.
type Shots = Vec<(u64, Shot)>;

struct Piece {
    /// Which of the records its pictures are decoded by.
    head: u32,
    shots: Shots,
    bytes: Bytes,
}

impl Piece {
    fn bytes(&self, at: u32) -> Option<&[u8]> {
        let (from, shot) = self.shots.get(at as usize)?;
        let all = match &self.bytes {
            Bytes::File(file) => file,
            Bytes::Pieces(bytes) => &bytes[..],
        };
        let from = usize::try_from(*from).ok()?;
        all.get(from..)?.get(..shot.length as usize)
    }
}

/// A picture in its place among all.
#[derive(Clone, Copy)]
struct Placed {
    name: Name,
    shown: i64,
    is_sync: bool,
}

#[derive(Default)]
pub struct Reel {
    heads: BTreeMap<u32, Box<[u8]>>,
    pieces: BTreeMap<u32, Piece>,
    /// In the order in which they are decoded, and their places there in the order in which they are shown.
    all: Vec<Placed>,
    order: Vec<u32>,
    /// The stretches of the next line, of which not all came.
    line: Vec<Stretch>,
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
        let Some((record, shots)) = read(&file) else {
            return reel;
        };
        let to = shots.len() as u32;
        let piece = Piece {
            head: 0,
            shots,
            bytes: Bytes::File(file),
        };
        reel.heads.insert(0, record);
        reel.pieces.insert(0, piece);
        let all = Stretch {
            piece: 0,
            from: 0,
            to,
        };
        reel.lays(&[all], true);
        reel
    }

    pub fn has_head(&mut self, head: u32, record: &[u8]) {
        self.heads.insert(head, record.into());
    }

    /// The next pictures of a piece.
    pub fn has_shots(&mut self, piece: u32, head: u32, shots: &[Shot]) {
        let of = self.pieces.entry(piece).or_insert_with(|| Piece {
            head,
            shots: Vec::new(),
            bytes: Bytes::Pieces(Vec::new()),
        });
        let last = of.shots.last();
        let mut at = last.map_or(0, |(at, of)| at + u64::from(of.length));
        for shot in shots {
            of.shots.push((at, *shot));
            at += u64::from(shot.length);
        }
    }

    pub fn has_bytes(&mut self, piece: u32, more: &[u8]) {
        let of = self.pieces.get_mut(&piece).map(|of| &mut of.bytes);
        if let Some(Bytes::Pieces(bytes)) = of {
            bytes.extend_from_slice(more);
        }
    }

    /// The next stretches of what it has from now on.
    pub fn lays(&mut self, next: &[Stretch], is_last: bool) {
        self.line.extend_from_slice(next);
        if !is_last {
            return;
        }
        let line = std::mem::take(&mut self.line);
        self.all.clear();
        for of in &line {
            // The page's own word: what it does not have is not there.
            let Some(piece) = self.pieces.get(&of.piece) else {
                continue;
            };
            let all = (of.from..of.to).zip(piece.shots.iter().skip(of.from as usize));
            self.all.extend(all.map(|(at, (_, shot))| Placed {
                name: (of.piece, at),
                shown: shot.shown,
                is_sync: shot.is_sync,
            }));
        }
        let named: BTreeSet<u32> = line.iter().map(|of| of.piece).collect();
        self.pieces.retain(|piece, _| named.contains(piece));
        let heads: BTreeSet<u32> = self.pieces.values().map(|of| of.head).collect();
        // One that came last may be for what comes next.
        let last = self.heads.keys().next_back().copied();
        self.heads
            .retain(|head, _| heads.contains(head) || Some(*head) == last);
        self.order = (0..self.all.len() as u32).collect();
        let all = &self.all;
        self.order.sort_by_key(|at| all[*at as usize].shown);
        self.ready.retain(|(piece, _), _| named.contains(piece));
    }

    /// How many pictures it has.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Whether it came as a file, and not in pieces.
    pub fn is_file(&self) -> bool {
        let first = self.pieces.values().next();
        first.is_some_and(|of| matches!(of.bytes, Bytes::File(_)))
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn placed(&self, number: usize) -> Placed {
        self.all[self.order[number] as usize]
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
        let shown = |at: &u32| self.all[*at as usize].shown;
        let time = i64::try_from(time).unwrap_or(i64::MAX);
        let behind = self.order.partition_point(|at| shown(at) <= time);
        behind.saturating_sub(1)
    }

    /// Where a decoder begins that is to come to a picture: one that needs none before it, and which is not shown behind it.
    fn start(&self, to: usize) -> usize {
        let shown = self.all[to].shown;
        let is_one = |at: &usize| self.all[*at].is_sync && self.all[*at].shown <= shown;
        (0..=to).rev().find(is_one).unwrap_or(0)
    }

    /// Which picture the decoder takes next, if it goes on where it is.
    fn next(&self, to: usize) -> Option<usize> {
        let last = self.last?;
        let is_last = |at: &usize| self.all[*at].name == last;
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
        let pieces = &self.pieces;
        self.ready.retain(|(piece, at), _| {
            let own = &pieces[piece].shots[*at as usize].1;
            own.shown >= shown
        });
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
        if self.ready.contains_key(&self.all[to].name) {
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
            if self.all[at].shown >= self.floor {
                self.ready.insert(self.all[at].name, picture);
            }
        }
    }

    fn decodes(&mut self, at: usize) -> Option<Arc<Frame>> {
        let Placed { name, shown, .. } = self.all[at];
        let piece = &self.pieces[&name.0];
        let is_first = self.last.replace(name).is_none();
        if is_first {
            self.began = shown;
        }
        if self.decoder.as_ref().map(|(head, _)| *head) != Some(piece.head) {
            let new = self.heads.get(&piece.head);
            let new = new.map(|of| Decoder::new(of, self.budget.clone()));
            self.decoder = new.and_then(Result::ok).map(|new| (piece.head, new));
        }
        let (decoder, bytes) = (self.decoder.as_mut(), piece.bytes(name.1));
        let picture = decoder.zip(bytes).and_then(|((_, decoder), bytes)| {
            if is_first {
                decoder.resets();
            }
            decoder.decode(bytes).ok()
        });
        // What is shown before the first may be made of pictures before that. Chrome 159 names the picture that comes to the decoder behind the broken one.
        if picture.is_none() && shown >= self.began {
            let next = self.all.get(at + 1).filter(|_| bytes.is_some());
            let next = next.map(|of| self.pieces[&of.name.0].shots[of.name.1 as usize].1);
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
    let movie = isobmff::outer(file, b"moov").next()?.1;
    let tracks: Vec<_> = movie::tracks(movie).collect();
    let (track, record) = tracks.iter().find_map(|of| match &of.track.codec {
        Codec::Avc(record) if !of.track.is_encrypted => Some((of, record.clone())),
        _ => None,
    })?;
    let scale = track.track.scale;
    let shot = |of: Sample| {
        let shot = Shot {
            shown: micros(of.shown, scale),
            duration: micros(of.duration.into(), scale),
            length: of.length,
            is_sync: of.is_sync,
        };
        (of.at, shot)
    };
    let mut shots: Vec<_> = track.samples().into_iter().flatten().map(shot).collect();
    for (at, content) in isobmff::outer(file, b"moof") {
        // What is behind one that is none is not shown.
        let Ok(all) = fragment::samples(content, at, (movie, &tracks)) else {
            break;
        };
        let own = all.into_iter().filter(|(id, _)| *id == track.track.id);
        shots.extend(own.flat_map(|(_, all)| all).map(shot));
    }
    let is_countable = u32::try_from(shots.len()).is_ok();
    is_countable.then_some((record, shots))
}

#[cfg(test)]
pub mod tests {
    use super::*;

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

    /// A film as a page appends it: this one, the other behind it, and then this one's last eight pictures in place of some of that.
    #[test]
    fn pieces_are_a_film_in_the_order_of_their_line() {
        let mut film = Reel::new(budget());
        let mut wanted = Vec::new();
        let mut line = Vec::new();
        for (number, file, by) in [(0, FILM, 0), (1, OTHER, 1_600_000)] {
            let (record, shots) = read(file).expect("a film");
            film.has_head(number, &record);
            let shots = shots.into_iter().map(|(at, shot)| {
                let bytes = &file[at as usize..][..shot.length as usize];
                let shown = shot.shown + by;
                (Shot { shown, ..shot }, bytes)
            });
            let (shots, bytes): (Vec<Shot>, Vec<&[u8]>) = shots.unzip();
            film.has_shots(number, number, &shots[..5]);
            film.has_shots(number, number, &shots[5..]);
            bytes.iter().for_each(|of| film.has_bytes(number, of));
            wanted.extend(sums(&mut Reel::of_file(Box::new(file), budget())));
            line.push(Stretch {
                piece: number,
                from: 0,
                to: 16,
            });
            film.lays(&line, true);
            assert_eq!(sums(&mut film), wanted);
        }
        let last = film.name(31);
        assert!(film.picture(31).is_some());
        // The first is gone, and the decoder goes on where it was.
        film.lays(&line[1..], true);
        assert_eq!((film.len(), film.name(15)), (16, last));
        assert_eq!(sums(&mut film), wanted[16..]);
    }
}

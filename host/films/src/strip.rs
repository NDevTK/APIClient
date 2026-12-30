//! What a film has of pictures or of sound: its samples in the order in which they are decoded. They are in one file, or in pieces, of which the page says how they
//! follow each other.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

use apiclient_messages::films::{Coding, Does, Shot, Stretch};
use media::track::{Sample, Track, micros};

/// A sample by its piece and its place there.
pub type Name = (u32, u32);

/// Bytes that somebody keeps for it.
pub type Held = Box<dyn Deref<Target = [u8]> + Send>;

enum Bytes {
    File(Held),
    Pieces(Vec<u8>),
}

/// Where the bytes of each sample begin, and what is known of it.
pub type Shots = Vec<(u64, Shot)>;

/// Those of the samples of a track.
pub fn shots(track: &Track, samples: &[Sample]) -> Shots {
    let shot = |of: &Sample| {
        let shot = Shot {
            shown: micros(of.shown, track.scale),
            duration: micros(of.duration.into(), track.scale),
            length: of.length,
            is_sync: of.is_sync,
        };
        (of.at, shot)
    };
    samples.iter().map(shot).collect()
}

/// What a decoder is to know.
pub struct Head {
    pub coding: Coding,
    pub record: Box<[u8]>,
}

struct Piece {
    /// Which of the heads its samples are decoded by.
    head: u32,
    shots: Shots,
    bytes: Bytes,
}

/// A sample in its place among all.
#[derive(Clone, Copy)]
pub struct Placed {
    pub name: Name,
    pub shown: i64,
    pub is_sync: bool,
}

#[derive(Default)]
pub struct Strip {
    heads: BTreeMap<u32, Head>,
    pieces: BTreeMap<u32, Piece>,
    /// In the order in which they are decoded.
    all: Vec<Placed>,
    /// The stretches of the next line, of which not all came.
    line: Vec<Stretch>,
}

/// A sample with what it is decoded by, where all of that is there.
pub struct Found<'a> {
    pub shot: Shot,
    /// The number of its head, and that.
    pub head: (u32, Option<&'a Head>),
    pub bytes: Option<&'a [u8]>,
}

impl Strip {
    /// All of a file that is there.
    pub fn of_file(head: Head, shots: Shots, file: Held) -> Strip {
        let mut own = Strip::default();
        let to = shots.len() as u32;
        let piece = Piece {
            head: 0,
            shots,
            bytes: Bytes::File(file),
        };
        own.heads.insert(0, head);
        own.pieces.insert(0, piece);
        let all = Stretch {
            piece: 0,
            from: 0,
            to,
        };
        own.lays(&[all], true);
        own
    }

    /// Does what the page says of its pieces. Whether its samples are others now.
    pub fn does(&mut self, does: &Does) -> bool {
        match does {
            Does::Head {
                head,
                coding,
                record,
                ..
            } => {
                let new = Head {
                    coding: *coding,
                    record: record[..].into(),
                };
                self.heads.insert(*head, new);
            }
            Does::Shots {
                piece, head, shots, ..
            } => self.has_shots(*piece, *head, shots),
            Does::Bytes { piece, bytes, .. } => self.has_bytes(*piece, bytes),
            Does::Line {
                stretches, is_last, ..
            } => return self.lays(stretches, *is_last),
            _ => unreachable!("{does:?} is nothing of its pieces"),
        }
        false
    }

    /// The next samples of a piece.
    fn has_shots(&mut self, piece: u32, head: u32, shots: &[Shot]) {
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

    fn has_bytes(&mut self, piece: u32, more: &[u8]) {
        let of = self.pieces.get_mut(&piece).map(|of| &mut of.bytes);
        if let Some(Bytes::Pieces(bytes)) = of {
            bytes.extend_from_slice(more);
        }
    }

    /// The next stretches of what it has from now on. Whether it has all of that.
    fn lays(&mut self, next: &[Stretch], is_last: bool) -> bool {
        self.line.extend_from_slice(next);
        if !is_last {
            return false;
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
        true
    }

    /// All samples, in the order in which they are decoded.
    pub fn all(&self) -> &[Placed] {
        &self.all
    }

    pub fn has_piece(&self, piece: u32) -> bool {
        self.pieces.contains_key(&piece)
    }

    /// The sample of this name, which is one of `all`.
    pub fn find(&self, (piece, at): Name) -> Found<'_> {
        let piece = &self.pieces[&piece];
        let (from, shot) = piece.shots[at as usize];
        let all = match &piece.bytes {
            Bytes::File(file) => file,
            Bytes::Pieces(bytes) => &bytes[..],
        };
        let from = usize::try_from(from).ok();
        let own = from.and_then(|from| all.get(from..)?.get(..shot.length as usize));
        Found {
            shot,
            head: (piece.head, self.heads.get(&piece.head)),
            bytes: own,
        }
    }

    /// Whether it came as a file, and not in pieces.
    pub fn is_file(&self) -> bool {
        let first = self.pieces.values().next();
        first.is_some_and(|of| matches!(of.bytes, Bytes::File(_)))
    }
}

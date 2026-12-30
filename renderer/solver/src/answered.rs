//! What a request was answered with. A page has a reply whole or as it comes, its head first, by how it asks, so nothing else of the solver looks
//! at which of the two it was: it asks [`Answered::said`] what the server says, or [`Answered::next`] what a path hears next.

use crate::network::Came;
use renderer_page::{Answer, Comes, Ends, Reply};

/// What came of a request until now, for all paths that made it. One that did not leave has no pieces, and one that comes in pieces is never whole.
#[derive(Default)]
pub(crate) struct Answered {
    whole: Option<Came>,
    /// Each so many milliseconds behind the asking.
    pieces: Vec<(Comes, f64)>,
    /// Whether one of these had bytes, and whether they are not there any more: see [`Answered::takes`].
    has_body: bool,
    is_taken: bool,
}

/// What the server says, as far as it is there.
pub(crate) enum Said<'a> {
    Nothing,
    /// The request did not leave.
    Unsent,
    /// It is a network error.
    Failed,
    Reply(Told<'a>),
    /// What a socket, a document's text or the browser itself says, which has no status.
    Other,
}

pub(crate) struct Told<'a> {
    /// Its status and headers. Its body is in [`Told::body`].
    pub head: &'a Reply,
    pieces: &'a [(Comes, f64)],
    has_body: bool,
    /// Whether the visit of a person took its bytes, so that there is no [`Told::body`] any more.
    pub is_taken: bool,
    /// Whether nothing comes behind this, and how it ended.
    pub ends: Option<Ends>,
}

/// What a path that heard so many pieces hears next, so many milliseconds behind the asking.
pub(crate) enum Next<'a> {
    Nothing,
    Unsent,
    Piece(&'a Comes, f64),
    Whole(&'a Answer, f64),
}

impl Answered {
    pub fn unsent() -> Answered {
        Answered {
            whole: Some(Came::Unsent),
            ..Answered::default()
        }
    }

    pub fn comes(&mut self, came: Came) {
        let is_first = self.whole.is_none() && self.pieces.is_empty();
        assert!(is_first, "a request was answered twice");
        self.whole = Some(came);
    }

    /// Whether it is the first piece.
    pub fn hears(&mut self, comes: Comes, took: f64) -> bool {
        assert!(self.whole.is_none(), "a request did not leave, or has all");
        self.has_body |= matches!(&comes, Comes::Bytes(bytes) if !bytes.is_empty());
        self.pieces.push((comes, took));
        self.pieces.len() == 1
    }

    pub fn said<'a>(&'a self) -> Said<'a> {
        let whole = |head: &'a Reply| Told {
            head,
            pieces: &[],
            has_body: !head.body.is_empty(),
            is_taken: false,
            ends: Some(Ends::Whole),
        };
        match (&self.whole, &self.pieces[..]) {
            (Some(Came::Unsent), _) => Said::Unsent,
            (Some(Came::Answer { answer, .. }), _) => match answer {
                Answer::Failed | Answer::Forbidden(_) => Said::Failed,
                Answer::Reply(reply) => Said::Reply(whole(reply)),
                _ => Said::Other,
            },
            (None, []) => Said::Nothing,
            (None, [(Comes::Head(head), _), pieces @ ..]) => Said::Reply(Told {
                head,
                pieces,
                has_body: self.has_body || !head.body.is_empty(),
                is_taken: self.is_taken,
                ends: match pieces.last() {
                    Some((Comes::Ends(ends), _)) => Some(*ends),
                    Some((Comes::Forbidden(_), _)) => Some(Ends::Refused),
                    _ => None,
                },
            }),
            (None, [(Comes::Ends(_) | Comes::Forbidden(_), _), ..]) => Said::Failed,
            (None, _) => Said::Other,
        }
    }

    /// Whether nothing more comes of it.
    pub fn is_over(&self) -> bool {
        self.whole.is_some() || self.pieces.last().is_some_and(|(last, _)| last.is_last())
    }

    pub fn next(&self, heard: u32) -> Next<'_> {
        match &self.whole {
            Some(Came::Unsent) => Next::Unsent,
            Some(Came::Answer { answer, took }) => Next::Whole(answer, *took),
            None => match self.pieces.get(heard as usize) {
                Some((comes, took)) => Next::Piece(comes, *took),
                None => Next::Nothing,
            },
        }
    }

    /// A piece for a path after which nobody hears it: of what comes between a head and the end nothing is kept.
    pub fn takes(&mut self, piece: u32) -> Option<Comes> {
        let (comes, _) = self.pieces.get_mut(piece as usize)?;
        self.is_taken |= matches!(comes, Comes::Bytes(bytes) if !bytes.is_empty());
        let is_kept = matches!(comes, Comes::Head(_)) || comes.is_last();
        Some(match is_kept {
            true => comes.clone(),
            false => std::mem::replace(comes, Comes::Bytes(Vec::new())),
        })
    }
}

impl Told<'_> {
    /// The body as far as it is there.
    pub fn body(&self) -> Vec<u8> {
        debug_assert!(!self.is_taken, "a visit took the bytes of this body");
        let pieces = self.pieces.iter().filter_map(|(comes, _)| match comes {
            Comes::Bytes(bytes) => Some(&bytes[..]),
            _ => None,
        });
        let all: Vec<&[u8]> = [&self.head.body[..]].into_iter().chain(pieces).collect();
        all.concat()
    }

    /// Whether the server refuses what was asked of it.
    pub fn is_refused(&self) -> bool {
        self.head.status >= 400
    }

    /// Whether the reply is over and had no body.
    pub fn is_empty(&self) -> bool {
        self.ends.is_some() && !self.has_body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(status: u16, body: &[u8]) -> Reply {
        let body = body.into();
        Reply {
            status,
            body,
            ..Reply::default()
        }
    }

    /// Whether it is there, over, refused and empty, and its body.
    fn told(of: &Answered) -> Option<(bool, bool, bool, Vec<u8>)> {
        match of.said() {
            Said::Reply(told) => Some((
                told.ends.is_some(),
                told.is_refused(),
                told.is_empty(),
                told.body(),
            )),
            _ => None,
        }
    }

    #[test]
    fn a_reply_in_pieces_says_what_a_whole_one_does() {
        for (status, body) in [(401, &b"no"[..]), (200, b"yes"), (204, b"")] {
            let mut whole = Answered::default();
            let answer = Answer::Reply(reply(status, body));
            whole.comes(Came::Answer { answer, took: 1.0 });
            let mut pieces = Answered::default();
            assert!(matches!(pieces.said(), Said::Nothing) && !pieces.is_over());
            pieces.hears(Comes::Head(reply(status, b"")), 1.0);
            assert_eq!(
                told(&pieces),
                Some((false, status == 401, false, Vec::new()))
            );
            for unit in body {
                pieces.hears(Comes::Bytes(vec![*unit]), 1.0);
            }
            assert!(!pieces.is_over());
            pieces.hears(Comes::Ends(Ends::Whole), 1.0);
            assert_eq!(told(&pieces), told(&whole));
            assert!(pieces.is_over() && whole.is_over());
        }
        let mut taken = Answered::default();
        for comes in [
            Comes::Head(reply(200, b"")),
            Comes::Bytes(vec![1]),
            Comes::Ends(Ends::Whole),
        ] {
            taken.hears(comes, 1.0);
        }
        (0..3).for_each(|piece| _ = taken.takes(piece));
        let Said::Reply(told) = taken.said() else {
            panic!("its head is kept");
        };
        assert!(told.is_taken && !told.is_empty() && taken.is_over());
        let mut lost = Answered::default();
        lost.hears(Comes::Ends(Ends::Failed), 1.0);
        assert!(matches!(lost.said(), Said::Failed) && lost.is_over());
    }
}

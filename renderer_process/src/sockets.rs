//! A socket of a page between the solver, which has messages, and the zone, which has pieces of them and says how much room there is.

use apiclient_messages::sockets::{CAPACITY, Hears, Says as Said};
use apiclient_messages::{Bytes, Document, Request, Str, ToHost, ToRenderer};
use renderer_solver::{Ask, Heard, Says};
use std::collections::VecDeque;

/// What the page said, and there was no room for.
enum Waiting {
    /// A message, whose first bytes may have been sent.
    Message {
        is_text: bool,
        bytes: Vec<u8>,
        sent: usize,
    },
    Closes(Option<u16>, String),
}

pub struct Socket {
    request: Request,
    /// The page that asked for it, the number that its solver gave the request, and when that was, by the page's clock.
    pub page: Document,
    pub number: u32,
    at: f64,
    room: usize,
    waits: VecDeque<Waiting>,
    /// The message of which not all came.
    comes: Vec<u8>,
    /// Whether it is the visit's, whose connection it is.
    is_visits: bool,
    is_dropped: bool,
}

impl Socket {
    pub fn new(request: Request, page: Document, is_visits: bool, ask: &Ask) -> Socket {
        Socket {
            request,
            is_visits,
            page,
            number: ask.number,
            at: ask.at,
            room: CAPACITY,
            waits: VecDeque::new(),
            comes: Vec::new(),
            is_dropped: false,
        }
    }

    fn says(&self, says: Said) -> ToHost {
        ToHost::Socket {
            request: self.request,
            says,
        }
    }

    /// The page does this at this moment. What the zone is told, and what the solver is, so many milliseconds behind the asking.
    pub fn does(
        &mut self,
        at: f64,
        says: Says,
        bytes: Vec<u8>,
    ) -> (Vec<ToHost>, Option<Heard>, f64) {
        let waiting = match says {
            Says::Text | Says::Bytes => Waiting::Message {
                is_text: says == Says::Text,
                bytes,
                sent: 0,
            },
            Says::Closes(code) => {
                let reason = String::from_utf8(bytes);
                Waiting::Closes(code, reason.expect("a reason is written in UTF-8"))
            }
            Says::Drops => {
                self.is_dropped = true;
                return (vec![self.says(Said::Drops)], None, 0.0);
            }
        };
        self.waits.push_back(waiting);
        let (messages, left) = self.sends();
        (messages, left, at - self.at)
    }

    /// Sends what there is room for, in as many pieces as it takes.
    fn sends(&mut self) -> (Vec<ToHost>, Option<Heard>) {
        let mut messages = Vec::new();
        let was = self.room;
        while let Some(mut next) = self.waits.pop_front() {
            let says = match &mut next {
                Waiting::Closes(code, reason) => Said::Closes {
                    code: code.map(u32::from),
                    reason: Str::new(&reason[..]).expect("the page was refused a longer one"),
                },
                Waiting::Message {
                    is_text,
                    bytes,
                    sent,
                } => {
                    let left = bytes.len() - *sent;
                    let count = left.min(self.room).min(ToRenderer::BODY);
                    if count == 0 && left > 0 {
                        self.waits.push_front(next);
                        break;
                    }
                    let piece = &bytes[*sent..*sent + count];
                    *sent += count;
                    self.room -= count;
                    Said::Piece {
                        is_text: *is_text,
                        bytes: Bytes::new(piece).expect("it is no longer"),
                        last: count == left,
                    }
                }
            };
            if matches!(says, Said::Piece { last: false, .. }) {
                self.waits.push_front(next);
            }
            messages.push(self.says(says));
        }
        let left = (was - self.room) as u32;
        (messages, (left > 0).then_some(Heard::Left(left)))
    }

    /// This came of it. What the zone is told, and what the solver is.
    pub fn hears(&mut self, hears: Hears) -> (Vec<ToHost>, Option<Heard>) {
        if self.is_dropped {
            return (Vec::new(), None);
        }
        let heard = match hears {
            Hears::Opened {
                protocol,
                extensions,
            } => Heard::Open {
                protocol: protocol.to_string(),
                extensions: extensions.to_string(),
            },
            Hears::Piece {
                is_text,
                bytes,
                last,
            } => {
                self.comes.extend_from_slice(&bytes);
                let read = Said::Read {
                    bytes: bytes.len() as u32,
                };
                let read = (self.is_visits && !bytes.is_empty()).then(|| self.says(read));
                let whole = last.then(|| std::mem::take(&mut self.comes));
                let heard = whole.map(|whole| match is_text {
                    true => {
                        let text = String::from_utf8(whole);
                        Heard::Text(text.expect("the network process fails a text that is none"))
                    }
                    false => Heard::Bytes(whole),
                });
                return (read.into_iter().collect(), heard);
            }
            Hears::Read { bytes } => {
                self.room += bytes as usize;
                return self.sends();
            }
            Hears::Closing => Heard::Closing,
            Hears::Closed {
                is_clean,
                code,
                reason,
            } => Heard::Closed {
                is_clean,
                code: u16::try_from(code).expect("a close code has two bytes"),
                reason: reason.to_string(),
            },
            Hears::Failed => Heard::Failed,
        };
        (Vec::new(), Some(heard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(messages: &[ToHost]) -> Vec<(usize, bool)> {
        let size = |of: &ToHost| match of {
            ToHost::Socket {
                says: Said::Piece { bytes, last, .. },
                ..
            } => (bytes.len(), *last),
            ToHost::Socket { .. } => (0, false),
            of => panic!("{of:?}"),
        };
        messages.iter().map(size).collect()
    }

    /// A message longer than there is room for waits, and what is said behind it waits for its last piece.
    #[test]
    fn a_long_message_waits_for_room() {
        let mut socket = Socket {
            request: Request(1),
            page: Document(1),
            number: 0,
            at: 5.0,
            room: CAPACITY,
            waits: VecDeque::new(),
            comes: Vec::new(),
            is_visits: true,
            is_dropped: false,
        };
        let most = ToRenderer::BODY;
        let long = vec![1; CAPACITY + 10];
        let (messages, left, took) = socket.does(8.0, Says::Bytes, long);
        assert_eq!(
            sizes(&messages),
            [(most, false), (most, false), (CAPACITY - 2 * most, false)]
        );
        assert_eq!((left, took), (Some(Heard::Left(CAPACITY as u32)), 3.0));
        assert!(socket.does(9.0, Says::Text, Vec::new()).0.is_empty());
        assert!(
            socket
                .does(9.0, Says::Closes(None), Vec::new())
                .0
                .is_empty()
        );
        let (messages, left) = socket.hears(Hears::Read { bytes: 4 });
        assert_eq!(
            (sizes(&messages), left),
            (vec![(4, false)], Some(Heard::Left(4)))
        );
        let (messages, _) = socket.hears(Hears::Read { bytes: 9 });
        assert_eq!(sizes(&messages), [(6, true), (0, true), (0, false)]);
    }
}

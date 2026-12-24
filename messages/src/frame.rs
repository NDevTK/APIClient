//! How messages stand in a stream: the length of each, four bytes with the least first, and then the message.

use crate::{Field, Piece, Wrong};
use std::marker::PhantomData;

/// No message is larger. What is, travels as shared memory of a length that the zone set.
pub const LARGEST: usize = 64 * 1024;

const LENGTH: usize = 4;

/// The bytes that send this message.
pub fn frame<M: Field>(message: &M) -> Vec<u8> {
    const { assert!(M::MOST <= LARGEST) };
    let mut bytes = vec![0; LENGTH];
    message.write(&mut bytes);
    let length = bytes.len() - LENGTH;
    debug_assert!(length <= M::MOST, "a message is larger than its type says");
    let length = u32::try_from(length).expect("it is at most LARGEST");
    bytes[..LENGTH].copy_from_slice(&length.to_le_bytes());
    bytes
}

/// Messages from a stream's bytes as they come. A length above what the type can take is refused as soon as it is read, so the
/// reader keeps no more than one message and what came in one piece behind it.
pub struct Reader<M> {
    bytes: Vec<u8>,
    /// Where the next frame begins.
    at: usize,
    of: PhantomData<fn() -> M>,
}

impl<M> Default for Reader<M> {
    fn default() -> Reader<M> {
        Reader {
            bytes: Vec::new(),
            at: 0,
            of: PhantomData,
        }
    }
}

impl<M: Field> Reader<M> {
    /// Adds bytes. All messages before them are to be taken first.
    pub fn push(&mut self, bytes: &[u8]) {
        self.bytes.drain(..self.at);
        self.at = 0;
        self.bytes.extend_from_slice(bytes);
    }

    /// The next message, or `None` while it is not whole. Nothing can be read behind one that is wrong.
    pub fn take(&mut self) -> Result<Option<M>, Wrong> {
        const { assert!(M::MOST <= LARGEST) };
        let bytes = &self.bytes[self.at..];
        let Some((length, rest)) = bytes.split_first_chunk::<LENGTH>() else {
            return Ok(None);
        };
        let is = u32::from_le_bytes(*length);
        let length = match usize::try_from(is) {
            Ok(length) if length <= M::MOST => length,
            _ => {
                let most = M::MOST;
                return Err(Wrong::Long {
                    is: is.into(),
                    most,
                });
            }
        };
        let Some(message) = rest.get(..length) else {
            return Ok(None);
        };
        let message = Piece::whole(message)?;
        self.at += LENGTH + length;
        Ok(Some(message))
    }

    /// Whether the stream may end here: not inside of a message.
    pub fn is_between(&self) -> bool {
        self.at == self.bytes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Bytes, Document, Filter, Finding, List, Request, Sink, Source, Step, Str, ToHost,
        ToRenderer, Waits,
    };

    fn step(source: Source, text: &str) -> Step {
        let text = Str::new(text).unwrap();
        Step { source, text }
    }

    fn found() -> ToHost {
        let steps = vec![step(Source::Name, "<b>\u{e9}"), step(Source::Query, "")];
        ToHost::Found {
            document: Document(7),
            finding: Finding {
                sink: Sink::DocumentWrite,
                steps: List::new(steps).unwrap(),
                not_asked: true,
            },
        }
    }

    fn read(bytes: &[u8]) -> Result<Option<ToHost>, Wrong> {
        let mut reader = Reader::default();
        reader.push(bytes);
        reader.take()
    }

    #[test]
    fn messages_come_back_however_the_stream_is_cut() {
        let resting = ToHost::Resting {
            document: Document(7),
            waits: Waits::Searches { tried: 4 },
        };
        let bytes = [frame(&found()), frame(&resting)].concat();
        for cut in 1..=bytes.len() {
            let mut reader = Reader::<ToHost>::default();
            let mut messages = Vec::new();
            for piece in bytes.chunks(cut) {
                reader.push(piece);
                while let Some(message) = reader.take().unwrap() {
                    messages.push(message);
                }
            }
            assert_eq!(messages, [found(), resting.clone()], "cut every {cut}");
            assert!(reader.is_between());
        }
    }

    #[test]
    fn a_message_that_ends_early_or_late_is_wrong() {
        let whole = frame(&found());
        for length in 0..whole.len() - LENGTH {
            let mut bytes = whole.clone();
            bytes[..LENGTH].copy_from_slice(&(length as u32).to_le_bytes());
            assert_eq!(read(&bytes), Err(Wrong::Ends), "{length}");
        }
        let mut bytes = whole;
        bytes[0] += 1;
        bytes.push(0);
        assert_eq!(read(&bytes), Err(Wrong::Left(1)));
    }

    #[test]
    fn a_length_is_refused_before_its_message_comes() {
        let most = <ToHost as Field>::MOST;
        assert_eq!(read(&(most as u32).to_le_bytes()), Ok(None));
        let is = most as u32 + 1;
        let long = Err(Wrong::Long {
            is: is.into(),
            most,
        });
        assert_eq!(read(&is.to_le_bytes()), long);
    }

    /// The number of a kind, a truth, a sink, a text's bytes and its length, each changed to what none of its type has.
    #[test]
    fn a_value_of_no_type_is_wrong() {
        let whole = frame(&found());
        let changed = |at: usize, byte: u8| {
            let mut bytes = whole.clone();
            bytes[at] = byte;
            read(&bytes)
        };
        let number = |of, is| Err(Wrong::Number { of, is });
        assert_eq!(changed(4, 200), number("ToHost", 200));
        assert_eq!(changed(9, 77), number("Sink", 77));
        assert_eq!(changed(whole.len() - 1, 2), number("bool", 2));
        assert_eq!(changed(19, 0xFF), Err(Wrong::Text));
        let long = changed(18, 0xFF);
        assert!(matches!(long, Err(Wrong::Long { .. })), "{long:?}");
    }

    #[test]
    fn what_is_too_long_is_no_field() {
        assert!(Str::<3>::new("abc").is_some());
        assert!(Str::<3>::new("ab\u{e9}").is_none());
        assert!(Bytes::<1>::new(*b"ab").is_none());
        assert!(List::<u32, 1>::new(vec![1, 2]).is_none());
    }

    /// The largest value of each type is as large as the type says.
    #[test]
    fn the_largest_message_fits() {
        let body = ToRenderer::Body {
            document: Document(u32::MAX),
            bytes: Bytes::new(vec![0; ToRenderer::BODY]).unwrap(),
            last: true,
        };
        assert!(frame(&body).len() - LENGTH <= ToRenderer::MOST);
        let answered = ToRenderer::Answered {
            request: Request(1),
            address: Str::new("a".repeat(ToRenderer::ADDRESS)).unwrap(),
            redirected: true,
            filter: Filter::Basic,
            status: 200,
            status_text: Bytes::new(vec![b'a'; ToRenderer::HEADER_NAME]).unwrap(),
            headers: 4,
        };
        assert!(frame(&answered).len() - LENGTH <= ToRenderer::MOST);
        let header = ToRenderer::AnswerHeader {
            request: Request(1),
            name: Str::new("a".repeat(ToRenderer::HEADER_NAME)).unwrap(),
            value: Bytes::new(vec![0; ToRenderer::HEADER_VALUE]).unwrap(),
        };
        assert_eq!(frame(&header).len() - LENGTH, ToRenderer::MOST);
    }
}

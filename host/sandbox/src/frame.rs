//! The framing every channel protocol shares: a frame is a little-endian payload length of a fixed width and
//! the payload. `FrameBuffer` reads frames from bytes as they arrive (the pump's deliveries, on the zone's
//! side), and `FrameReader` reads them from a blocking stream (a sandboxed program's channel). A length over
//! the reader's maximum is refused as soon as its length bytes are in, so a peer cannot make the reader hold
//! a payload it announced and never sends.

use std::io::{ErrorKind, Read};

/// A frame the reader refuses: the peer broke the framing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadFrame(pub String);

pub struct FrameBuffer {
    len_bytes: usize,
    max: u64,
    buf: Vec<u8>,
    /// Where the next frame starts in `buf`; the bytes before it are taken.
    start: usize,
}

impl FrameBuffer {
    /// A reader of frames whose length is `len_bytes` wide (4 or 8) and whose payload is at most `max` bytes.
    pub fn new(len_bytes: usize, max: u64) -> FrameBuffer {
        assert!(
            len_bytes == 4 || len_bytes == 8,
            "a frame length is a u32 or a u64, not {len_bytes} bytes"
        );
        FrameBuffer {
            len_bytes,
            max,
            buf: Vec::new(),
            start: 0,
        }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        if self.start == self.buf.len() {
            self.buf.clear();
            self.start = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// The next whole frame's payload, None while it has not all arrived, or the refusal of its length.
    pub fn take(&mut self) -> Option<Result<Vec<u8>, BadFrame>> {
        let max = self.max;
        self.take_within(0, |_| max)
    }

    /// `take`, the frame's length held to what `most` answers of its first `head` bytes (all of a shorter one), so a
    /// frame is refused before the bytes its kind may not have arrive.
    pub fn take_within(
        &mut self,
        head: u64,
        most: impl FnOnce(&[u8]) -> u64,
    ) -> Option<Result<Vec<u8>, BadFrame>> {
        let have = &self.buf[self.start..];
        if have.len() < self.len_bytes {
            return None;
        }
        let mut len = [0u8; 8];
        len[..self.len_bytes].copy_from_slice(&have[..self.len_bytes]);
        let n = u64::from_le_bytes(len);
        let over = |most: u64| {
            let why = format!("a frame of {n} bytes, over the {most} its reader takes of it");
            Some(Err(BadFrame(why)))
        };
        if n > self.max {
            return over(self.max);
        }
        let head = n.min(head) as usize;
        if have.len() < self.len_bytes + head {
            return None;
        }
        let most = most(&have[self.len_bytes..][..head]);
        if n > most {
            return over(most);
        }
        let end = self.len_bytes as u64 + n;
        if (have.len() as u64) < end {
            return None;
        }
        let end = end as usize;
        if have.len() == end {
            // The one frame the buffer ends with is handed over rather than copied.
            let mut payload = std::mem::take(&mut self.buf);
            payload.drain(..self.start + self.len_bytes);
            self.start = 0;
            return Some(Ok(payload));
        }
        let payload = have[self.len_bytes..end].to_vec();
        self.start += end;
        Some(Ok(payload))
    }

    /// At the end of the stream: a stream that ends between frames ended cleanly; one that ends inside a frame
    /// did not.
    pub fn finish(&self) -> Result<(), BadFrame> {
        let left = self.buf.len() - self.start;
        if left == 0 {
            Ok(())
        } else {
            Err(BadFrame(format!(
                "the stream ended {left} bytes into a frame"
            )))
        }
    }
}

/// Frames from a blocking stream, through one `FrameBuffer`.
pub struct FrameReader<R: Read> {
    r: R,
    frames: FrameBuffer,
    chunk: Vec<u8>,
}

impl<R: Read> FrameReader<R> {
    pub fn new(r: R, len_bytes: usize, max: u64) -> FrameReader<R> {
        FrameReader {
            r,
            frames: FrameBuffer::new(len_bytes, max),
            chunk: vec![0u8; 1 << 16],
        }
    }

    /// The next frame's payload, None at a clean end of the stream before a frame starts.
    pub fn read_frame(&mut self) -> std::io::Result<Option<Result<Vec<u8>, BadFrame>>> {
        loop {
            if let Some(f) = self.frames.take() {
                return Ok(Some(f));
            }
            match self.r.read(&mut self.chunk) {
                Ok(0) => return Ok(self.frames.finish().err().map(Err)),
                Ok(n) => self.frames.push(&self.chunk[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// The stream itself, for a caller that reads the next frame from it unbuffered; None while bytes of a
    /// frame are buffered here, which the stream no longer holds.
    pub fn drained(&mut self) -> Option<&mut R> {
        (self.frames.start == self.frames.buf.len()).then_some(&mut self.r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(len_bytes: usize, payload: &[u8]) -> Vec<u8> {
        let mut f = (payload.len() as u64).to_le_bytes()[..len_bytes].to_vec();
        f.extend_from_slice(payload);
        f
    }

    #[test]
    fn frames_split_anywhere_arrive_whole_and_in_order() {
        let mut bytes = frame(8, b"one");
        bytes.extend(frame(8, b""));
        bytes.extend(frame(8, b"three"));
        for cut in 0..bytes.len() {
            let mut b = FrameBuffer::new(8, 16);
            let mut got = Vec::new();
            for part in [&bytes[..cut], &bytes[cut..]] {
                b.push(part);
                while let Some(f) = b.take() {
                    got.push(f.expect("well formed"));
                }
            }
            assert_eq!(
                got,
                [b"one".to_vec(), vec![], b"three".to_vec()],
                "cut at {cut}"
            );
            assert_eq!(b.finish(), Ok(()));
        }
    }

    #[test]
    fn an_oversized_length_is_refused_before_its_payload() {
        let mut b = FrameBuffer::new(4, 16);
        b.push(&17u32.to_le_bytes());
        assert!(matches!(b.take(), Some(Err(_))));
        let mut control = FrameBuffer::new(4, 16);
        control.push(&16u32.to_le_bytes());
        assert_eq!(control.take(), None);
    }

    /// A frame is held to its kind's length as soon as its kind is in.
    #[test]
    fn a_length_over_its_kinds_is_refused_at_its_head() {
        let most = |head: &[u8]| if head == b"b" { 9 } else { 2 };
        for (kind, n, refused) in [
            (b'b', 9u32, false),
            (b'b', 10, true),
            (b's', 2, false),
            (b's', 3, true),
        ] {
            let mut b = FrameBuffer::new(4, 16);
            b.push(&n.to_le_bytes());
            assert_eq!(b.take_within(1, most), None);
            b.push(&[kind]);
            assert_eq!(b.take_within(1, most).is_some(), refused, "{n} bytes");
        }
        let mut empty = FrameBuffer::new(4, 16);
        empty.push(&0u32.to_le_bytes());
        assert_eq!(empty.take_within(1, most), Some(Ok(Vec::new())));
    }

    /// The stream is handed out only once every byte read from it has been taken as a frame.
    #[test]
    fn the_stream_is_handed_out_drained() {
        let mut bytes = frame(8, b"one");
        bytes.extend(frame(8, b"two"));
        let mut r = FrameReader::new(&bytes[..], 8, 16);
        assert!(r.drained().is_some());
        assert_eq!(r.read_frame().expect("readable"), Some(Ok(b"one".to_vec())));
        assert!(r.drained().is_none(), "the second frame is buffered");
        assert_eq!(r.read_frame().expect("readable"), Some(Ok(b"two".to_vec())));
        assert!(r.drained().is_some());
    }

    #[test]
    fn a_stream_ending_inside_a_frame_is_refused() {
        let mut r = FrameReader::new(&[5u8, 0, 0, 0, 0, 0, 0, 0, 1][..], 8, 16);
        assert!(matches!(r.read_frame(), Ok(Some(Err(_)))));
        let mut r = FrameReader::new(&[1u8, 0][..], 8, 16);
        assert!(matches!(r.read_frame(), Ok(Some(Err(_)))));
        let mut r = FrameReader::new(&[][..], 8, 16);
        assert!(matches!(r.read_frame(), Ok(None)));
    }
}

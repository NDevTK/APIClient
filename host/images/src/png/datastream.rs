//! PNG §10 Compression: a frame's image data inflated, a row at a time.
//!
//! Which rows of a broken datastream Chrome draws is the png crate's doing, and is kept here. It inflates 8 KiB at a time, and what
//! the call that meets the fault made is lost. It unfilters a row in the buffer its inflater looks back into, so a row waits until it
//! lies more than 32 KiB behind: a fault costs the rows that wait, and the end of the file does not.
//!
//! Named residual. Not covered: how far ahead fdeflate reads. It takes two literals as one code where it can, and at the file's end
//! loses the first with the second; and it meets a fault after the last block in the same call where that block ended a stride of its
//! fast loop. Next diff builds: an inflater of the same strides. Absence shows as: one row more than Chrome's in a cut file whose last
//! whole code ends a row, and the rows of a small image whose data is whole and followed by a broken block, which Chrome loses.

use apiclient_compression::zlib::contrib::optimizations::inflate::InflateState;
use apiclient_compression::zlib::{MAX_WBITS, Z_BUF_ERROR, Z_OK, Z_STREAM_END};

use super::chunks::{Chunks, Stop};
use super::rows::unfilter;

/// UnfilteringBuffer's GROWTH_BYTES.
const CALL: usize = 8 * 1024;
/// ZlibStream's LOOKBACK_SIZE.
const LOOK_BACK: u64 = 32 * 1024;

const BROKEN: Stop = Stop::Broken("a broken datastream");

/// Where in RFC 1950 §2.2's zlib stream the reader is.
enum At {
    /// Its two header bytes, of which these were read.
    Header(Vec<u8>),
    Deflate,
    /// Its check value, of which so many bytes are left. Its value is not looked at.
    Check(usize),
    End,
}

pub struct Datastream {
    at: At,
    inflate: InflateState,
    /// A fault met after the output room was full: it is the next call's.
    fault: bool,
    /// The bytes inflated and not yet a row.
    data: Vec<u8>,
    /// How many of `data` were rows.
    used: usize,
    /// How many bytes the frame has inflated to, how many of them no longer wait, and how many are left.
    filled: u64,
    settled: u64,
    left: u64,
    /// The bytes of `filled` before `used`.
    taken: u64,
    prev: Vec<u8>,
    row: Vec<u8>,
}

impl Datastream {
    /// A frame's, of `len` bytes.
    pub fn new(len: u64) -> Datastream {
        let mut inflate = InflateState::new(-MAX_WBITS).expect("raw deflate's window bits");
        inflate.reserved_ends_block = true;
        Datastream {
            at: At::Header(Vec::new()),
            inflate,
            fault: false,
            data: Vec::new(),
            used: 0,
            filled: 0,
            settled: 0,
            left: len,
            taken: 0,
            prev: Vec::new(),
            row: Vec::new(),
        }
    }

    /// The next row of `len` bytes, unfiltered. `first` is a pass's first, which has none above it. Where it answers Rest, the same is
    /// asked again.
    pub fn row(
        &mut self,
        chunks: &mut Chunks,
        len: usize,
        distance: usize,
        first: bool,
    ) -> Result<&[u8], Stop> {
        let end = self.taken + 1 + len as u64;
        let mut over = false;
        while self.settled < end {
            if over {
                return Err(Stop::Broken("too little image data"));
            }
            match chunks.step(Some(self)) {
                Ok(ended) => over = ended,
                Err(Stop::Cut) if self.filled >= end => break,
                Err(stop) => return Err(stop),
            }
        }
        let (filter, row) = self.data[self.used..][..1 + len]
            .split_first()
            .expect("a filter type");
        self.row.clear();
        self.row.extend_from_slice(row);
        if first {
            self.prev.clear();
            self.prev.resize(len, 0);
        }
        if !unfilter(*filter, distance, &self.prev, &mut self.row) {
            return Err(Stop::Broken("an unknown filter type"));
        }
        self.used += 1 + len;
        self.taken = end;
        std::mem::swap(&mut self.prev, &mut self.row);
        Ok(&self.prev)
    }

    /// One call of the inflater over `input`: how many bytes of it were read, and how many made.
    pub fn inflate(&mut self, input: &[u8]) -> Result<(usize, usize), Stop> {
        let mut rest = input;
        let before = self.filled;
        if let At::Header(head) = &mut self.at {
            let n = rest.len().min(2 - head.len());
            head.extend_from_slice(&rest[..n]);
            rest = &rest[n..];
            if let [cmf, flags] = head[..] {
                // Deflate, a window of up to 32 KiB, no preset dictionary, and the two bytes' own check.
                if cmf & 0x0f != 8
                    || cmf >> 4 > 7
                    || flags & 0x20 != 0
                    || u16::from_be_bytes([cmf, flags]) % 31 != 0
                {
                    return Err(BROKEN);
                }
                self.at = At::Deflate;
            }
        }
        if matches!(self.at, At::Deflate) {
            self.call(&mut rest)?;
        }
        if let At::Check(left) = &mut self.at {
            let n = rest.len().min(*left);
            *left -= n;
            rest = &rest[n..];
            if *left == 0 {
                self.at = At::End;
            }
        }
        if matches!(self.at, At::End) {
            // What follows the stream in the image data is passed over.
            self.settled = self.filled;
            rest = &[];
        } else {
            self.settled = self.settled.max(self.filled.saturating_sub(LOOK_BACK));
        }
        if self.left == 0 {
            self.settled = self.filled;
        }
        Ok((input.len() - rest.len(), (self.filled - before) as usize))
    }

    /// Inflates a call's worth of `input` onto `data`.
    fn call(&mut self, input: &mut &[u8]) -> Result<(), Stop> {
        if self.fault {
            return Err(BROKEN);
        }
        if self.used >= 4 * CALL {
            self.data.drain(..self.used);
            self.used = 0;
        }
        let old = self.data.len();
        let room = self.left.min(CALL as u64) as usize;
        self.data.resize(old + room, 0);
        let mut out = &mut self.data[old..];
        let answer = self.inflate.inflate(input, &mut out);
        let made = room - out.len();
        self.data.truncate(old + made);
        match answer {
            Z_OK | Z_BUF_ERROR => (),
            Z_STREAM_END => self.at = At::Check(4),
            _ if made == room && room > 0 => self.fault = true,
            _ => return Err(BROKEN),
        }
        self.filled += made as u64;
        self.left -= made as u64;
        Ok(())
    }

    /// The image data is over: what the inflater still holds comes out. False where that is more than a call makes.
    pub fn finish(&mut self) -> Result<bool, Stop> {
        let started = !matches!(&self.at, At::Header(head) if head.is_empty());
        if !started || matches!(self.at, At::End) || self.left == 0 {
            return Ok(true);
        }
        let before = self.filled;
        if matches!(self.at, At::Deflate) {
            self.call(&mut &[][..])?;
        }
        if self.filled > before && (self.left == 0 || self.filled - before == CALL as u64) {
            self.settled = self.settled.max(self.filled.saturating_sub(LOOK_BACK));
            return Ok(false);
        }
        Err(BROKEN)
    }
}

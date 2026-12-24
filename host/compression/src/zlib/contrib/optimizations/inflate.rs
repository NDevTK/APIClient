//! Chromium's contrib/optimizations/inflate.c (and inflate.h): zlib's inflate(), the RFC 1951 DEFLATE decoder
//! with the RFC 1950 zlib wrapper or none, as a state machine that takes input and output in any pieces.
//!
//! `inflate` decodes from `input` into `output`, advancing both past what it consumed and wrote. Between calls
//! the state keeps the bit accumulator and, once output has been written before the stream's end, a sliding
//! window of the last 2^wbits bytes, which later matches may copy from.

use std::sync::OnceLock;

use super::inffast_chunk::{INFLATE_FAST_MIN_INPUT, INFLATE_FAST_MIN_OUTPUT, inflate_fast};
use crate::zlib::adler32::adler32;
use crate::zlib::inftrees::{Code, CodeType, ENOUGH, inflate_table};
use crate::zlib::{
    Z_BUF_ERROR, Z_DATA_ERROR, Z_DEFLATED, Z_NEED_DICT, Z_OK, Z_STREAM_END, Z_STREAM_ERROR,
};

/// inflate_mode: what the decoder waits for. Each state can go to Bad on an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Mode {
    /// The zlib header.
    Head,
    /// The dictionary's check value.
    DictId,
    /// inflateSetDictionary, which is not ported, so a stream that names a dictionary stops here.
    Dict,
    /// A block's type bits, last-block bit included.
    Type,
    /// As Type, without Z_BLOCK's return before a block.
    TypeDo,
    /// A stored block's length and its complement.
    Stored,
    /// As Copy, the first time in.
    Copy_,
    /// Input or output to copy a stored block.
    Copy,
    /// A dynamic block's table lengths.
    Table,
    LenLens,
    CodeLens,
    /// As Len, the first time in.
    Len_,
    /// A literal, length or end-of-block code.
    Len,
    LenExt,
    Dist,
    DistExt,
    /// Output space to copy a match.
    Match,
    /// Output space to write a literal.
    Lit,
    /// The zlib trailer's Adler-32.
    Check,
    Done,
    Bad,
}

/// The fixed block's tables (RFC 1951 §3.2.6), built once as BUILDFIXED builds them; inffixed.h is their
/// printout.
struct FixedTables {
    codes: Vec<Code>,
    /// Where the distance table starts in `codes`.
    distfix: usize,
}

fn fixed_tables() -> &'static FixedTables {
    static FIXED: OnceLock<FixedTables> = OnceLock::new();
    FIXED.get_or_init(|| {
        let mut lens = [0u16; 288];
        lens[..144].fill(8);
        lens[144..256].fill(9);
        lens[256..280].fill(7);
        lens[280..].fill(8);
        let mut codes = vec![Code::default(); 544];
        let mut work = [0u16; 288];
        let mut next = 0;
        let mut bits = 9;
        let rv = inflate_table(
            CodeType::Lens,
            &lens,
            &mut codes,
            &mut next,
            &mut bits,
            &mut work,
        );
        assert!(
            rv == 0 && bits == 9,
            "the fixed literal/length code is complete"
        );
        let distfix = next;
        let mut bits = 5;
        let rv = inflate_table(
            CodeType::Dists,
            &[5; 32],
            &mut codes,
            &mut next,
            &mut bits,
            &mut work,
        );
        assert!(rv == 0 && bits == 5, "the fixed distance code is complete");
        FixedTables { codes, distfix }
    })
}

/// Where the current block's tables are: the fixed ones, or this state's `codes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tables {
    Fixed,
    Dynamic,
}

/// The permutation of the code length codes (RFC 1951 §3.2.7).
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// inflate_state, with z_stream's fields this decoder keeps between calls.
pub struct InflateState {
    pub(super) mode: Mode,
    /// Processing the last block.
    last: bool,
    /// Bit 0 for a zlib wrapper, bit 2 to validate its check value; 0 for raw deflate.
    wrap: u32,
    /// Whether a dictionary was provided; inflateSetDictionary is not ported, so never.
    havedict: bool,
    /// The running Adler-32 of the output.
    check: u32,
    /// log2 of the window size; 0 until a zlib header sets it.
    wbits: u32,
    /// The window size asked for, which a reset returns to: 0 for each stream's own header's.
    reqbits: u32,
    /// The window's size, or 0 while no window is in use.
    pub(super) wsize: usize,
    /// Valid bytes in the window.
    pub(super) whave: usize,
    /// The window's write index.
    pub(super) wnext: usize,
    pub(super) window: Vec<u8>,
    /// The input bit accumulator and how many bits it holds.
    pub(super) hold: u64,
    pub(super) bits: u32,
    /// The literal or length of data to copy, and the distance back to copy from.
    length: usize,
    offset: usize,
    /// Extra bits a length or distance needs.
    extra: u32,
    tables: Tables,
    /// The literal/length and distance tables' starts and root index bits.
    pub(super) lencode: usize,
    pub(super) distcode: usize,
    pub(super) lenbits: u32,
    pub(super) distbits: u32,
    /// The dynamic table's code counts and the lengths read so far.
    ncode: usize,
    nlen: usize,
    ndist: usize,
    have: usize,
    /// The next free entry of `codes`.
    next: usize,
    lens: [u16; 320],
    work: [u16; 288],
    codes: Box<[Code; ENOUGH]>,
    /// False allows a distance past the window's start (inflateUndermine); always true here.
    pub(super) sane: bool,
    /// The message of the error that put the state in Bad.
    pub msg: Option<&'static str>,
    /// Set by a reader of PNG alone: a code of the fixed table that stands for nothing (RFC 1951 §3.2.6's 286 and 287, which "will
    /// never actually occur in the compressed data") ends its block, as in fdeflate, the inflater of Chrome 159's PNG decoder. zlib,
    /// which Chrome reads a reply's body with, calls it an error, as this does by default.
    pub reserved_ends_block: bool,
}

impl InflateState {
    /// Whether a literal or length code that stands for nothing, met in the current block, ends the block.
    pub(super) fn reserved_code_ends_block(&self) -> bool {
        self.reserved_ends_block && self.tables == Tables::Fixed
    }

    /// inflateInit2: `window_bits` -8..=-15 for raw deflate with a window of 2^-window_bits bytes; 8..=15 for a
    /// zlib stream whose header's window may be no larger; 0 for a zlib stream taking its header's window. Any
    /// other value is Z_STREAM_ERROR (a gzip wrapper, 16 and above, is not ported).
    pub fn new(window_bits: i32) -> Result<Self, i32> {
        let (wrap, wbits) = if window_bits < 0 {
            (0, window_bits.unsigned_abs())
        } else {
            (5, window_bits.unsigned_abs())
        };
        if wbits != 0 && !(8..=15).contains(&wbits) {
            return Err(Z_STREAM_ERROR);
        }
        let mut state = Self {
            mode: Mode::Head,
            last: false,
            wrap,
            havedict: false,
            check: 1,
            wbits,
            reqbits: wbits,
            wsize: 0,
            whave: 0,
            wnext: 0,
            window: Vec::new(),
            hold: 0,
            bits: 0,
            length: 0,
            offset: 0,
            extra: 0,
            tables: Tables::Dynamic,
            lencode: 0,
            distcode: 0,
            lenbits: 0,
            distbits: 0,
            ncode: 0,
            nlen: 0,
            ndist: 0,
            have: 0,
            next: 0,
            lens: [0; 320],
            work: [0; 288],
            codes: Box::new([Code::default(); ENOUGH]),
            sane: true,
            msg: None,
            reserved_ends_block: false,
        };
        state.reset();
        Ok(state)
    }

    /// inflateReset: a new stream on the same wrapper and window size; the window's contents are forgotten.
    pub fn reset(&mut self) {
        if self.wbits != self.reqbits {
            self.window = Vec::new();
            self.wbits = self.reqbits;
        }
        self.wsize = 0;
        self.whave = 0;
        self.wnext = 0;
        // inflateResetKeep.
        self.msg = None;
        self.mode = Mode::Head;
        self.last = false;
        self.havedict = false;
        self.hold = 0;
        self.bits = 0;
        self.tables = Tables::Dynamic;
        self.lencode = 0;
        self.distcode = 0;
        self.next = 0;
        self.sane = true;
    }

    /// The current block's tables: the fixed ones or `codes`.
    pub(super) fn table(&self) -> &[Code] {
        match self.tables {
            Tables::Fixed => &fixed_tables().codes,
            Tables::Dynamic => &self.codes[..],
        }
    }

    /// fixedtables.
    fn fixed_tables(&mut self) {
        self.tables = Tables::Fixed;
        self.lencode = 0;
        self.lenbits = 9;
        self.distcode = fixed_tables().distfix;
        self.distbits = 5;
    }

    /// updatewindow: keeps the last `wsize` bytes of `output`'s first `end` bytes, of which the last `copy`
    /// were written by this call, in the circular window, allocating it on first use.
    fn update_window(&mut self, output: &[u8], end: usize, copy: usize) {
        if self.window.is_empty() {
            self.window = vec![0; 1 << self.wbits];
        }
        if self.wsize == 0 {
            self.wsize = 1 << self.wbits;
            self.wnext = 0;
            self.whave = 0;
        }
        if copy >= self.wsize {
            self.window[..self.wsize].copy_from_slice(&output[end - self.wsize..end]);
            self.wnext = 0;
            self.whave = self.wsize;
            return;
        }
        let dist = (self.wsize - self.wnext).min(copy);
        self.window[self.wnext..self.wnext + dist]
            .copy_from_slice(&output[end - copy..end - copy + dist]);
        let rest = copy - dist;
        if rest != 0 {
            self.window[..rest].copy_from_slice(&output[end - rest..end]);
            self.wnext = rest;
            self.whave = self.wsize;
        } else {
            self.wnext += dist;
            if self.wnext == self.wsize {
                self.wnext = 0;
            }
            if self.whave < self.wsize {
                self.whave += dist;
            }
        }
    }

    /// inflate with Z_NO_FLUSH: decodes as much of `input` into `output` as both allow. Z_OK on progress,
    /// Z_STREAM_END at the stream's end (its trailer checked), Z_NEED_DICT for a zlib stream that names a preset
    /// dictionary, Z_DATA_ERROR for a malformed stream (`msg` says how; every later call answers it again), and
    /// Z_BUF_ERROR where neither input was consumed nor output written.
    pub fn inflate(&mut self, input: &mut &[u8], output: &mut &mut [u8]) -> i32 {
        let inp = *input;
        let out_buf = std::mem::take(output);
        let (in_len, out_len) = (inp.len(), out_buf.len());
        let (consumed, written, ret) = self.inflate_internal(inp, out_buf);
        *input = &inp[consumed..];
        *output = &mut out_buf[written..];
        if ret == Z_OK && consumed == 0 && written == 0 {
            return Z_BUF_ERROR;
        }
        debug_assert!(consumed <= in_len && written <= out_len);
        ret
    }

    /// inflate()'s body: the input consumed, the output written, and the return code before Z_BUF_ERROR.
    fn inflate_internal(&mut self, inp: &[u8], out_buf: &mut [u8]) -> (usize, usize, i32) {
        if self.mode == Mode::Type {
            self.mode = Mode::TypeDo;
        }
        // LOAD: the input and output positions and the bit accumulator as locals.
        let mut next = 0usize;
        let mut have = inp.len();
        let mut put = 0usize;
        let mut left = out_buf.len();
        let mut hold = self.hold;
        let mut bits = self.bits;
        // The output left when the check value was last brought up to date.
        let mut out = left;
        let mut ret = Z_OK;

        'leave: loop {
            macro_rules! pullbyte {
                () => {{
                    if have == 0 {
                        break 'leave;
                    }
                    have -= 1;
                    hold += u64::from(inp[next]) << bits;
                    next += 1;
                    bits += 8;
                }};
            }
            macro_rules! needbits {
                ($n:expr) => {
                    while bits < ($n) as u32 {
                        pullbyte!();
                    }
                };
            }
            macro_rules! bits_of {
                ($n:expr) => {
                    (hold as u32) & ((1u32 << ($n)) - 1)
                };
            }
            macro_rules! dropbits {
                ($n:expr) => {{
                    let n = ($n) as u32;
                    hold >>= n;
                    bits -= n;
                }};
            }
            macro_rules! initbits {
                () => {{
                    hold = 0;
                    bits = 0;
                }};
            }
            macro_rules! bad {
                ($msg:expr) => {{
                    self.msg = Some($msg);
                    self.mode = Mode::Bad;
                    continue 'leave;
                }};
            }

            match self.mode {
                Mode::Head => {
                    if self.wrap == 0 {
                        self.mode = Mode::TypeDo;
                        continue;
                    }
                    needbits!(16);
                    if !((bits_of!(8) << 8) + (hold >> 8) as u32).is_multiple_of(31) {
                        bad!("incorrect header check");
                    }
                    if bits_of!(4) != Z_DEFLATED {
                        bad!("unknown compression method");
                    }
                    dropbits!(4);
                    let len = bits_of!(4) + 8;
                    if len > 15 || (self.wbits != 0 && len > self.wbits) {
                        bad!("invalid window size");
                    }
                    if self.wbits == 0 {
                        self.wbits = len;
                    }
                    // adler32(0, Z_NULL, 0): the checksum of no data.
                    self.check = 1;
                    self.mode = if hold & 0x200 != 0 {
                        Mode::DictId
                    } else {
                        Mode::Type
                    };
                    initbits!();
                }
                Mode::DictId => {
                    needbits!(32);
                    self.check = (hold as u32).swap_bytes();
                    initbits!();
                    self.mode = Mode::Dict;
                }
                Mode::Dict => {
                    debug_assert!(!self.havedict, "inflateSetDictionary is not ported");
                    // RESTORE, without inf_leave's window update.
                    self.hold = hold;
                    self.bits = bits;
                    return (next, put, Z_NEED_DICT);
                }
                Mode::Type | Mode::TypeDo => {
                    if self.last {
                        // BYTEBITS: to a byte boundary.
                        dropbits!(bits & 7);
                        self.mode = Mode::Check;
                        continue;
                    }
                    needbits!(3);
                    self.last = bits_of!(1) != 0;
                    dropbits!(1);
                    match bits_of!(2) {
                        0 => self.mode = Mode::Stored,
                        1 => {
                            self.fixed_tables();
                            self.mode = Mode::Len_;
                        }
                        2 => self.mode = Mode::Table,
                        _ => {
                            self.msg = Some("invalid block type");
                            self.mode = Mode::Bad;
                        }
                    }
                    dropbits!(2);
                }
                Mode::Stored => {
                    dropbits!(bits & 7);
                    needbits!(32);
                    if (hold & 0xffff) != ((hold >> 16) ^ 0xffff) {
                        bad!("invalid stored block lengths");
                    }
                    self.length = (hold & 0xffff) as usize;
                    initbits!();
                    self.mode = Mode::Copy_;
                }
                Mode::Copy_ => self.mode = Mode::Copy,
                Mode::Copy => {
                    let copy = self.length;
                    if copy == 0 {
                        self.mode = Mode::Type;
                        continue;
                    }
                    let copy = copy.min(have).min(left);
                    if copy == 0 {
                        break 'leave;
                    }
                    out_buf[put..put + copy].copy_from_slice(&inp[next..next + copy]);
                    have -= copy;
                    next += copy;
                    left -= copy;
                    put += copy;
                    self.length -= copy;
                }
                Mode::Table => {
                    needbits!(14);
                    self.nlen = bits_of!(5) as usize + 257;
                    dropbits!(5);
                    self.ndist = bits_of!(5) as usize + 1;
                    dropbits!(5);
                    self.ncode = bits_of!(4) as usize + 4;
                    dropbits!(4);
                    if self.nlen > 286 || self.ndist > 30 {
                        bad!("too many length or distance symbols");
                    }
                    self.have = 0;
                    self.mode = Mode::LenLens;
                }
                Mode::LenLens => {
                    while self.have < self.ncode {
                        needbits!(3);
                        self.lens[ORDER[self.have]] = bits_of!(3) as u16;
                        self.have += 1;
                        dropbits!(3);
                    }
                    while self.have < 19 {
                        self.lens[ORDER[self.have]] = 0;
                        self.have += 1;
                    }
                    self.tables = Tables::Dynamic;
                    self.next = 0;
                    self.lencode = 0;
                    self.distcode = 0;
                    self.lenbits = 7;
                    let rv = inflate_table(
                        CodeType::Codes,
                        &self.lens[..19],
                        &mut self.codes[..],
                        &mut self.next,
                        &mut self.lenbits,
                        &mut self.work,
                    );
                    if rv != 0 {
                        bad!("invalid code lengths set");
                    }
                    self.have = 0;
                    self.mode = Mode::CodeLens;
                }
                Mode::CodeLens => {
                    while self.have < self.nlen + self.ndist {
                        let here = loop {
                            let here = self.codes[self.lencode + bits_of!(self.lenbits) as usize];
                            if u32::from(here.bits) <= bits {
                                break here;
                            }
                            pullbyte!();
                        };
                        if here.val < 16 {
                            dropbits!(here.bits);
                            self.lens[self.have] = here.val;
                            self.have += 1;
                            continue;
                        }
                        let (len, copy) = if here.val == 16 {
                            needbits!(u32::from(here.bits) + 2);
                            dropbits!(here.bits);
                            if self.have == 0 {
                                self.msg = Some("invalid bit length repeat");
                                self.mode = Mode::Bad;
                                break;
                            }
                            let len = self.lens[self.have - 1];
                            let copy = 3 + bits_of!(2) as usize;
                            dropbits!(2);
                            (len, copy)
                        } else if here.val == 17 {
                            needbits!(u32::from(here.bits) + 3);
                            dropbits!(here.bits);
                            let copy = 3 + bits_of!(3) as usize;
                            dropbits!(3);
                            (0, copy)
                        } else {
                            needbits!(u32::from(here.bits) + 7);
                            dropbits!(here.bits);
                            let copy = 11 + bits_of!(7) as usize;
                            dropbits!(7);
                            (0, copy)
                        };
                        if self.have + copy > self.nlen + self.ndist {
                            self.msg = Some("invalid bit length repeat");
                            self.mode = Mode::Bad;
                            break;
                        }
                        self.lens[self.have..self.have + copy].fill(len);
                        self.have += copy;
                    }
                    if self.mode == Mode::Bad {
                        continue;
                    }
                    if self.lens[256] == 0 {
                        bad!("invalid code -- missing end-of-block");
                    }
                    // The roots of 10 and 9 bits are the ones ENOUGH_LENS and ENOUGH_DISTS are computed for.
                    self.next = 0;
                    self.lencode = 0;
                    self.lenbits = 10;
                    let rv = inflate_table(
                        CodeType::Lens,
                        &self.lens[..self.nlen],
                        &mut self.codes[..],
                        &mut self.next,
                        &mut self.lenbits,
                        &mut self.work,
                    );
                    if rv != 0 {
                        bad!("invalid literal/lengths set");
                    }
                    self.distcode = self.next;
                    self.distbits = 9;
                    let rv = inflate_table(
                        CodeType::Dists,
                        &self.lens[self.nlen..self.nlen + self.ndist],
                        &mut self.codes[..],
                        &mut self.next,
                        &mut self.distbits,
                        &mut self.work,
                    );
                    if rv != 0 {
                        bad!("invalid distances set");
                    }
                    self.mode = Mode::Len_;
                }
                Mode::Len_ => self.mode = Mode::Len,
                Mode::Len => {
                    if have >= INFLATE_FAST_MIN_INPUT && left >= INFLATE_FAST_MIN_OUTPUT {
                        // RESTORE, the fast loop, LOAD.
                        self.hold = hold;
                        self.bits = bits;
                        inflate_fast(
                            self, inp, &mut next, &mut have, out_buf, &mut put, &mut left,
                        );
                        hold = self.hold;
                        bits = self.bits;
                        continue;
                    }
                    let table = self.table();
                    let mut here = loop {
                        let here = table[self.lencode + bits_of!(self.lenbits) as usize];
                        if u32::from(here.bits) <= bits {
                            break here;
                        }
                        pullbyte!();
                    };
                    if here.op != 0 && here.op & 0xf0 == 0 {
                        let last = here;
                        here = loop {
                            let here = table[self.lencode
                                + usize::from(last.val)
                                + (bits_of!(u32::from(last.bits) + u32::from(last.op)) >> last.bits)
                                    as usize];
                            if u32::from(last.bits) + u32::from(here.bits) <= bits {
                                break here;
                            }
                            pullbyte!();
                        };
                        dropbits!(last.bits);
                    }
                    dropbits!(here.bits);
                    self.length = usize::from(here.val);
                    if here.op == 0 {
                        self.mode = Mode::Lit;
                        continue;
                    }
                    if here.op & 32 != 0 {
                        self.mode = Mode::Type;
                        continue;
                    }
                    if here.op & 64 != 0 {
                        if self.reserved_code_ends_block() {
                            self.mode = Mode::Type;
                            continue;
                        }
                        bad!("invalid literal/length code");
                    }
                    self.extra = u32::from(here.op & 15);
                    self.mode = Mode::LenExt;
                }
                Mode::LenExt => {
                    if self.extra != 0 {
                        needbits!(self.extra);
                        self.length += bits_of!(self.extra) as usize;
                        dropbits!(self.extra);
                    }
                    self.mode = Mode::Dist;
                }
                Mode::Dist => {
                    let table = self.table();
                    let mut here = loop {
                        let here = table[self.distcode + bits_of!(self.distbits) as usize];
                        if u32::from(here.bits) <= bits {
                            break here;
                        }
                        pullbyte!();
                    };
                    if here.op & 0xf0 == 0 {
                        let last = here;
                        here = loop {
                            let here = table[self.distcode
                                + usize::from(last.val)
                                + (bits_of!(u32::from(last.bits) + u32::from(last.op)) >> last.bits)
                                    as usize];
                            if u32::from(last.bits) + u32::from(here.bits) <= bits {
                                break here;
                            }
                            pullbyte!();
                        };
                        dropbits!(last.bits);
                    }
                    dropbits!(here.bits);
                    if here.op & 64 != 0 {
                        bad!("invalid distance code");
                    }
                    self.offset = usize::from(here.val);
                    self.extra = u32::from(here.op & 15);
                    self.mode = Mode::DistExt;
                }
                Mode::DistExt => {
                    if self.extra != 0 {
                        needbits!(self.extra);
                        self.offset += bits_of!(self.extra) as usize;
                        dropbits!(self.extra);
                    }
                    self.mode = Mode::Match;
                }
                Mode::Match => {
                    if left == 0 {
                        break 'leave;
                    }
                    let copy = if self.offset > put {
                        // From the window: `back` bytes before this call's output.
                        let back = self.offset - put;
                        if back > self.whave {
                            debug_assert!(self.sane, "inflateUndermine is not ported");
                            bad!("invalid distance too far back");
                        }
                        let (from, avail) = if back > self.wnext {
                            let b = back - self.wnext;
                            (self.wsize - b, b)
                        } else {
                            (self.wnext - back, back)
                        };
                        let copy = avail.min(self.length).min(left);
                        out_buf[put..put + copy].copy_from_slice(&self.window[from..from + copy]);
                        copy
                    } else {
                        // From this call's output, which may overlap what it writes.
                        let copy = self.length.min(left);
                        copy_lapped(out_buf, put, self.offset, copy);
                        copy
                    };
                    put += copy;
                    left -= copy;
                    self.length -= copy;
                    if self.length == 0 {
                        self.mode = Mode::Len;
                    }
                }
                Mode::Lit => {
                    if left == 0 {
                        break 'leave;
                    }
                    out_buf[put] = self.length as u8;
                    put += 1;
                    left -= 1;
                    self.mode = Mode::Len;
                }
                Mode::Check => {
                    if self.wrap != 0 {
                        needbits!(32);
                        let written = out - left;
                        if self.wrap & 4 != 0 && written != 0 {
                            self.check = adler32(self.check, &out_buf[put - written..put]);
                        }
                        out = left;
                        if self.wrap & 4 != 0 && (hold as u32).swap_bytes() != self.check {
                            bad!("incorrect data check");
                        }
                        initbits!();
                    }
                    self.mode = Mode::Done;
                }
                Mode::Done => {
                    ret = Z_STREAM_END;
                    break 'leave;
                }
                Mode::Bad => {
                    ret = Z_DATA_ERROR;
                    break 'leave;
                }
            }
        }

        // inf_leave: RESTORE, then the window and the check value brought up to date.
        self.hold = hold;
        self.bits = bits;
        let written = out - left;
        if self.wsize != 0 || (written != 0 && self.mode < Mode::Bad) {
            self.update_window(out_buf, put, written);
        }
        if self.wrap & 4 != 0 && written != 0 {
            self.check = adler32(self.check, &out_buf[put - written..put]);
        }
        (next, put, ret)
    }
}

/// chunkcopy_lapped_safe's result: `len` bytes copied to `out[put..]` from `dist` bytes back in `out`, each byte
/// read after the one `dist` before it was written, so a distance shorter than the length repeats a pattern.
pub(super) fn copy_lapped(out: &mut [u8], put: usize, dist: usize, len: usize) {
    if dist >= len {
        out.copy_within(put - dist..put - dist + len, put);
    } else {
        for i in put..put + len {
            out[i] = out[i - dist];
        }
    }
}

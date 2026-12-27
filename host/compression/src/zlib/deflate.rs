//! Chromium's third_party/zlib/deflate.c and insert_string.h: deflate (RFC 1951) as net's WebSocketDeflater asks for
//! it, which is a raw stream at the default level (6: `deflate_slow`, matches taken lazily), memory level 8, flushed
//! by `Flush::Sync`. The bytes are what Chrome sends, so every choice of a match and of a block is zlib's, the
//! hash is Chromium's own over four bytes, and the output comes in the caller's pieces: a flush that ends exactly at
//! a piece's end writes its empty block once more, as zlib.h says of `avail_out`.

use super::trees::Trees;
use super::{Z_BUF_ERROR, Z_OK};

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
/// WINDOW_PADDING: the hash and the comparison read past the last byte.
const WINDOW_PADDING: usize = 8;
const HASH_BITS: u32 = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;
/// Matches of three bytes further back than this are not taken.
const TOO_FAR: usize = 4096;
/// A block's symbols at memory level 8.
const LIT_BUFSIZE: usize = 1 << 14;

/// configuration_table's row for level 6.
const GOOD_MATCH: usize = 8;
const MAX_LAZY_MATCH: usize = 16;
const NICE_MATCH: usize = 128;
const MAX_CHAIN_LENGTH: usize = 128;

/// deflate's `flush`, of which two are asked for here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flush {
    /// Z_NO_FLUSH.
    No,
    /// Z_SYNC_FLUSH: everything so far, and an empty stored block that ends at a byte.
    Sync,
}

/// block_state, without the two that Z_FINISH alone reaches.
enum BlockState {
    NeedMore,
    BlockDone,
}

/// deflate_state, with z_stream's fields that last between calls.
pub struct DeflateState {
    w_size: usize,
    window: Vec<u8>,
    prev: Vec<u16>,
    head: Vec<u16>,
    high_water: usize,
    /// Where in the window the block starts; below zero once that byte has left it.
    block_start: isize,
    strstart: usize,
    match_start: usize,
    lookahead: usize,
    /// Bytes before `strstart` that are not in the hash yet.
    insert: usize,
    match_length: usize,
    prev_length: usize,
    prev_match: usize,
    match_available: bool,
    last_flush: Option<Flush>,
    trees: Trees,
    /// pending_out: how much of `trees.pending` is handed out.
    pending_out: usize,
}

/// What one call reads and writes: z_stream's next_in and next_out.
struct Io<'a, 'b> {
    input: &'a mut &'b [u8],
    output: &'a mut [u8],
    written: usize,
}

impl Io<'_, '_> {
    fn is_full(&self) -> bool {
        self.written == self.output.len()
    }
}

impl DeflateState {
    /// deflateInit2 with a window of `window_bits`, 9 to 15.
    #[must_use]
    pub fn new(window_bits: u32) -> Self {
        assert!(
            (9..=15).contains(&window_bits),
            "a raw deflate stream's window is of 9 to 15 bits, not {window_bits}"
        );
        let w_size = 1 << window_bits;
        Self {
            w_size,
            window: vec![0; (w_size + WINDOW_PADDING) * 2],
            prev: vec![0; w_size],
            head: vec![0; HASH_SIZE],
            high_water: 0,
            block_start: 0,
            strstart: 0,
            match_start: 0,
            lookahead: 0,
            insert: 0,
            match_length: MIN_MATCH - 1,
            prev_length: MIN_MATCH - 1,
            prev_match: 0,
            match_available: false,
            last_flush: None,
            trees: Trees::new(LIT_BUFSIZE - 1),
            pending_out: 0,
        }
    }

    /// deflateReset: the next bytes are a stream of their own.
    pub fn reset(&mut self) {
        self.trees.reset();
        self.pending_out = 0;
        self.last_flush = None;
        self.head.fill(0);
        self.block_start = 0;
        self.strstart = 0;
        self.lookahead = 0;
        self.insert = 0;
        self.match_length = MIN_MATCH - 1;
        self.prev_length = MIN_MATCH - 1;
        self.match_available = false;
    }

    /// deflate(): takes `input` and writes to `output`, whose filled length it gives with the return code. Z_BUF_ERROR
    /// says that there was nothing to do; a caller goes on until then.
    pub fn deflate(&mut self, input: &mut &[u8], flush: Flush, output: &mut [u8]) -> (usize, i32) {
        if output.is_empty() {
            return (0, Z_BUF_ERROR);
        }
        let mut io = Io {
            input,
            output,
            written: 0,
        };
        let old_flush = self.last_flush.replace(flush);
        if self.pending_out < self.trees.pending.len() {
            self.flush_pending(&mut io);
            if io.is_full() {
                self.last_flush = None;
                return (io.written, Z_OK);
            }
        } else if io.input.is_empty()
            && old_flush.is_some_and(|old| old == flush || flush == Flush::No)
        {
            return (io.written, Z_BUF_ERROR);
        }
        if !io.input.is_empty() || self.lookahead != 0 || flush == Flush::Sync {
            match self.deflate_slow(flush, &mut io) {
                BlockState::NeedMore => {
                    if io.is_full() {
                        self.last_flush = None;
                    }
                    return (io.written, Z_OK);
                }
                BlockState::BlockDone => {
                    self.trees.stored_block(&[]);
                    self.flush_pending(&mut io);
                    if io.is_full() {
                        self.last_flush = None;
                    }
                }
            }
        }
        (io.written, Z_OK)
    }

    fn flush_pending(&mut self, io: &mut Io<'_, '_>) {
        self.trees.flush_bits();
        let waits = &self.trees.pending[self.pending_out..];
        let len = waits.len().min(io.output.len() - io.written);
        io.output[io.written..][..len].copy_from_slice(&waits[..len]);
        io.written += len;
        self.pending_out += len;
        if self.pending_out == self.trees.pending.len() {
            self.trees.pending.clear();
            self.pending_out = 0;
        }
    }

    /// insert_string: puts the string at `at` into the hash. The one before it with the same hash.
    fn insert_string(&mut self, at: usize) -> usize {
        let value = u32::from_le_bytes(
            self.window[at..at + 4]
                .try_into()
                .expect("four bytes are four"),
        );
        let hash = value.wrapping_mul(66521).wrapping_add(66521) >> 16;
        let head = &mut self.head[hash as usize & (HASH_SIZE - 1)];
        let was = *head;
        self.prev[at & (self.w_size - 1)] = was;
        *head = at as u16;
        usize::from(was)
    }

    fn slide_hash(&mut self) {
        let by = self.w_size as u32;
        for one in self.head.iter_mut().chain(&mut self.prev) {
            *one = u32::from(*one).saturating_sub(by) as u16;
        }
    }

    fn max_dist(&self) -> usize {
        self.w_size - MIN_LOOKAHEAD
    }

    fn fill_window(&mut self, io: &mut Io<'_, '_>) {
        let window_size = 2 * self.w_size;
        loop {
            let mut more = window_size - self.lookahead - self.strstart;
            if self.strstart >= self.w_size + self.max_dist() {
                self.window.copy_within(self.w_size..window_size - more, 0);
                // The last match may start one byte before the window now; its distance is still read, by wrapping.
                self.match_start = self.match_start.wrapping_sub(self.w_size);
                self.strstart -= self.w_size;
                self.block_start -= self.w_size as isize;
                self.insert = self.insert.min(self.strstart);
                self.slide_hash();
                more += self.w_size;
            }
            if io.input.is_empty() {
                break;
            }
            let n = more.min(io.input.len());
            let (now, rest) = io.input.split_at(n);
            self.window[self.strstart + self.lookahead..][..n].copy_from_slice(now);
            *io.input = rest;
            self.lookahead += n;
            // Chromium's hash reads four bytes.
            if self.lookahead + self.insert > MIN_MATCH {
                let mut at = self.strstart - self.insert;
                while self.insert != 0 {
                    self.insert_string(at);
                    at += 1;
                    self.insert -= 1;
                    if self.lookahead + self.insert <= MIN_MATCH {
                        break;
                    }
                }
            }
            if self.lookahead >= MIN_LOOKAHEAD || io.input.is_empty() {
                break;
            }
        }
        // What the comparison and the hash read past the data is zero where nothing was written before.
        if self.high_water < window_size {
            let current = self.strstart + self.lookahead;
            let from = self.high_water.max(current);
            let to = (current + MAX_MATCH).min(window_size);
            if from < to {
                self.window[from..to].fill(0);
                self.high_water = to;
            }
        }
    }

    /// longest_match: the best match of the string at `strstart` along the chain from `cur_match`, by `match_start`.
    fn longest_match(&mut self, mut cur_match: usize) -> usize {
        let mut chain_length = MAX_CHAIN_LENGTH;
        let mut best_len = self.prev_length;
        if self.prev_length >= GOOD_MATCH {
            chain_length >>= 2;
        }
        let nice_match = NICE_MATCH.min(self.lookahead);
        let limit = self.strstart.saturating_sub(self.max_dist());
        let scan = &self.window[self.strstart..][..MAX_MATCH];
        loop {
            let matched = &self.window[cur_match..][..MAX_MATCH];
            if matched[best_len - 1..=best_len] == scan[best_len - 1..=best_len]
                && matched[..2] == scan[..2]
            {
                let len = scan
                    .iter()
                    .zip(matched)
                    .take_while(|(one, other)| one == other)
                    .count();
                if len > best_len {
                    self.match_start = cur_match;
                    best_len = len;
                    if len >= nice_match {
                        break;
                    }
                }
            }
            cur_match = usize::from(self.prev[cur_match & (self.w_size - 1)]);
            chain_length -= 1;
            if cur_match <= limit || chain_length == 0 {
                break;
            }
        }
        best_len.min(self.lookahead)
    }

    /// FLUSH_BLOCK_ONLY.
    fn flush_block(&mut self, io: &mut Io<'_, '_>) {
        let bytes = usize::try_from(self.block_start)
            .ok()
            .map(|from| &self.window[from..self.strstart]);
        self.trees.flush_block(bytes);
        self.block_start = self.strstart as isize;
        self.flush_pending(io);
    }

    fn deflate_slow(&mut self, flush: Flush, io: &mut Io<'_, '_>) -> BlockState {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window(io);
                if self.lookahead < MIN_LOOKAHEAD && flush == Flush::No {
                    return BlockState::NeedMore;
                }
                if self.lookahead == 0 {
                    break;
                }
            }
            let hash_head = if self.lookahead >= MIN_MATCH {
                self.insert_string(self.strstart)
            } else {
                0
            };
            self.prev_length = self.match_length;
            self.prev_match = self.match_start;
            self.match_length = MIN_MATCH - 1;
            if hash_head != 0
                && self.prev_length < MAX_LAZY_MATCH
                && self.strstart - hash_head <= self.max_dist()
            {
                self.match_length = self.longest_match(hash_head);
                if self.match_length == MIN_MATCH
                    && self.strstart.wrapping_sub(self.match_start) > TOO_FAR
                {
                    self.match_length = MIN_MATCH - 1;
                }
            }
            if self.prev_length >= MIN_MATCH && self.match_length <= self.prev_length {
                let max_insert = self.strstart + self.lookahead - MIN_MATCH;
                let full = self.trees.tally(
                    (self.strstart - 1).wrapping_sub(self.prev_match),
                    (self.prev_length - MIN_MATCH) as u8,
                );
                self.lookahead -= self.prev_length - 1;
                for _ in 0..self.prev_length - 2 {
                    self.strstart += 1;
                    if self.strstart <= max_insert {
                        self.insert_string(self.strstart);
                    }
                }
                self.prev_length = 0;
                self.match_available = false;
                self.match_length = MIN_MATCH - 1;
                self.strstart += 1;
                if full {
                    self.flush_block(io);
                    if io.is_full() {
                        return BlockState::NeedMore;
                    }
                }
            } else if self.match_available {
                if self.trees.tally(0, self.window[self.strstart - 1]) {
                    self.flush_block(io);
                }
                self.strstart += 1;
                self.lookahead -= 1;
                if io.is_full() {
                    return BlockState::NeedMore;
                }
            } else {
                self.match_available = true;
                self.strstart += 1;
                self.lookahead -= 1;
            }
        }
        debug_assert!(flush == Flush::Sync, "without a flush the input waits");
        if self.match_available {
            // The block's last symbol: the block is sent below, full or not.
            let _full = self.trees.tally(0, self.window[self.strstart - 1]);
            self.match_available = false;
        }
        self.insert = self.strstart.min(MIN_MATCH - 1);
        if self.trees.has_symbols() {
            self.flush_block(io);
            if io.is_full() {
                return BlockState::NeedMore;
            }
        }
        BlockState::BlockDone
    }
}

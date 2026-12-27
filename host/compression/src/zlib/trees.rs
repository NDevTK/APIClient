//! Chromium's third_party/zlib/trees.c: the Huffman coding of deflate's output. A block's literals and matches are
//! counted as they come (`tally`), and `flush_block` sends them by the shortest of a stored block, the fixed codes
//! and codes of the block's own (RFC 1951 §3.2.3 to §3.2.7).

/// deflate.h's sizes: the codes for bytes, for match lengths and for distances, and the codes of the code lengths.
const LITERALS: usize = 256;
const LENGTH_CODES: usize = 29;
const L_CODES: usize = LITERALS + 1 + LENGTH_CODES;
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1;
const MAX_BITS: usize = 15;
const MAX_BL_BITS: usize = 7;

const END_BLOCK: usize = 256;
/// Repeats the last bit length 3 to 6 times (two bits of count).
const REP_3_6: usize = 16;
/// Repeats a zero length 3 to 10 times (three bits of count).
const REPZ_3_10: usize = 17;
/// Repeats a zero length 11 to 138 times (seven bits of count).
const REPZ_11_138: usize = 18;

const STORED_BLOCK: u64 = 0;
const STATIC_TREES: u64 = 1;
const DYN_TREES: u64 = 2;

const EXTRA_LBITS: [u8; LENGTH_CODES] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const EXTRA_DBITS: [u8; D_CODES] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const EXTRA_BLBITS: [u8; BL_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; BL_CODES] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// ct_data: a symbol's count and then its code in `fc`, its parent in the tree and then its bit length in `dl`.
#[derive(Clone, Copy, Debug, Default)]
struct CtData {
    fc: u16,
    dl: u16,
}

/// The tables trees.h prints and tr_static_init computes.
struct StaticTables {
    ltree: [CtData; L_CODES + 2],
    dtree: [CtData; D_CODES],
    dist_code: [u8; 512],
    length_code: [u8; 256],
    base_length: [u16; LENGTH_CODES],
    base_dist: [u16; D_CODES],
}

static STATIC: StaticTables = static_tables();

const fn static_tables() -> StaticTables {
    let none = CtData { fc: 0, dl: 0 };
    let mut t = StaticTables {
        ltree: [none; L_CODES + 2],
        dtree: [none; D_CODES],
        dist_code: [0; 512],
        length_code: [0; 256],
        base_length: [0; LENGTH_CODES],
        base_dist: [0; D_CODES],
    };
    let mut length = 0;
    let mut code = 0;
    while code < LENGTH_CODES - 1 {
        t.base_length[code] = length as u16;
        let end = length + (1 << EXTRA_LBITS[code]);
        while length < end {
            t.length_code[length] = code as u8;
            length += 1;
        }
        code += 1;
    }
    // A match of 258 has a code of its own beside code 284's last value.
    t.length_code[255] = code as u8;
    let mut dist = 0;
    code = 0;
    while code < 16 {
        t.base_dist[code] = dist as u16;
        let end = dist + (1 << EXTRA_DBITS[code]);
        while dist < end {
            t.dist_code[dist] = code as u8;
            dist += 1;
        }
        code += 1;
    }
    // From here on a distance is looked up by its 128ths.
    dist >>= 7;
    while code < D_CODES {
        t.base_dist[code] = (dist << 7) as u16;
        let end = dist + (1 << (EXTRA_DBITS[code] - 7));
        while dist < end {
            t.dist_code[256 + dist] = code as u8;
            dist += 1;
        }
        code += 1;
    }
    let mut n = 0;
    while n < L_CODES + 2 {
        // RFC 1951 §3.2.6's lengths and first codes.
        let (len, first, from) = match n {
            0..=143 => (8, 0x30, 0),
            144..=255 => (9, 0x190, 144),
            256..=279 => (7, 0, 256),
            _ => (8, 0xc0, 280),
        };
        t.ltree[n] = CtData {
            fc: reversed(first + (n - from) as u32, len),
            dl: len,
        };
        n += 1;
    }
    n = 0;
    while n < D_CODES {
        t.dtree[n] = CtData {
            fc: reversed(n as u32, 5),
            dl: 5,
        };
        n += 1;
    }
    t
}

/// bi_reverse: the first `len` bits of a code in the order they are sent.
const fn reversed(code: u32, len: u16) -> u16 {
    (code.reverse_bits() >> (32 - len as u32)) as u16
}

/// d_code: the code of a distance less one.
fn d_code(dist: usize) -> usize {
    STATIC.dist_code[if dist < 256 { dist } else { 256 + (dist >> 7) }] as usize
}

/// tree_desc and its static_tree_desc: one of the three trees with what its symbols cost.
struct TreeDesc<const N: usize> {
    tree: [CtData; N],
    /// The largest code of a count above zero.
    max_code: usize,
    fixed: Option<&'static [CtData]>,
    extra: &'static [u8],
    base: usize,
    elems: usize,
    max_length: usize,
}

/// The counts and the symbols of the block being gathered, and the output that waits.
pub(super) struct Trees {
    l: TreeDesc<HEAP_SIZE>,
    d: TreeDesc<{ 2 * D_CODES + 1 }>,
    bl: TreeDesc<{ 2 * BL_CODES + 1 }>,
    work: Work,
    /// The block's symbols: a distance and a length less three, or zero and a byte.
    symbols: Vec<(u16, u8)>,
    /// How many symbols end a block.
    sym_end: usize,
    /// pending_buf: what is written and not yet handed out.
    pub(super) pending: Vec<u8>,
    bi_buf: u64,
    bi_valid: u32,
}

/// The scratch of building one tree, and the two lengths of the block that it adds to.
struct Work {
    bl_count: [u16; MAX_BITS + 1],
    heap: [usize; HEAP_SIZE],
    heap_len: usize,
    heap_max: usize,
    depth: [u8; HEAP_SIZE],
    /// The block's bits with its own codes and with the fixed ones.
    opt_len: i64,
    static_len: i64,
}

impl Work {
    /// smaller(): the tree's depth decides between equal counts.
    fn smaller(&self, tree: &[CtData], n: usize, m: usize) -> bool {
        tree[n].fc < tree[m].fc || (tree[n].fc == tree[m].fc && self.depth[n] <= self.depth[m])
    }

    fn pqdownheap(&mut self, tree: &[CtData], mut k: usize) {
        let v = self.heap[k];
        let mut j = k << 1;
        while j <= self.heap_len {
            if j < self.heap_len && self.smaller(tree, self.heap[j + 1], self.heap[j]) {
                j += 1;
            }
            if self.smaller(tree, v, self.heap[j]) {
                break;
            }
            self.heap[k] = self.heap[j];
            k = j;
            j <<= 1;
        }
        self.heap[k] = v;
    }

    /// gen_bitlen: each code's length, the longest cut to what the format allows.
    fn gen_bitlen<const N: usize>(&mut self, desc: &mut TreeDesc<N>) {
        let tree = &mut desc.tree;
        self.bl_count = [0; MAX_BITS + 1];
        let mut overflow = 0;
        tree[self.heap[self.heap_max]].dl = 0;
        for h in self.heap_max + 1..HEAP_SIZE {
            let n = self.heap[h];
            let mut bits = tree[tree[n].dl as usize].dl as usize + 1;
            if bits > desc.max_length {
                bits = desc.max_length;
                overflow += 1;
            }
            tree[n].dl = bits as u16;
            if n > desc.max_code {
                continue;
            }
            self.bl_count[bits] += 1;
            let xbits = n
                .checked_sub(desc.base)
                .map_or(0, |at| i64::from(desc.extra[at]));
            let f = i64::from(tree[n].fc);
            self.opt_len += f * (bits as i64 + xbits);
            if let Some(fixed) = desc.fixed {
                self.static_len += f * (i64::from(fixed[n].dl) + xbits);
            }
        }
        if overflow == 0 {
            return;
        }
        while overflow > 0 {
            let mut bits = desc.max_length - 1;
            while self.bl_count[bits] == 0 {
                bits -= 1;
            }
            self.bl_count[bits] -= 1;
            self.bl_count[bits + 1] += 2;
            self.bl_count[desc.max_length] -= 1;
            overflow -= 2;
        }
        let mut h = HEAP_SIZE;
        for bits in (1..=desc.max_length).rev() {
            let mut n = self.bl_count[bits];
            while n != 0 {
                h -= 1;
                let m = self.heap[h];
                if m > desc.max_code {
                    continue;
                }
                self.opt_len += (bits as i64 - i64::from(tree[m].dl)) * i64::from(tree[m].fc);
                tree[m].dl = bits as u16;
                n -= 1;
            }
        }
    }

    /// build_tree: a tree's lengths and codes from its counts.
    fn build_tree<const N: usize>(&mut self, desc: &mut TreeDesc<N>) {
        let mut max_code = None;
        self.heap_len = 0;
        self.heap_max = HEAP_SIZE;
        for n in 0..desc.elems {
            if desc.tree[n].fc != 0 {
                self.heap_len += 1;
                self.heap[self.heap_len] = n;
                max_code = Some(n);
                self.depth[n] = 0;
            } else {
                desc.tree[n].dl = 0;
            }
        }
        // The format asks for one distance code at the least, and pkzip for two codes in each tree.
        while self.heap_len < 2 {
            let node = match max_code {
                None => 0,
                Some(at) if at < 2 => at + 1,
                Some(_) => 0,
            };
            if max_code.is_none_or(|at| at < 2) {
                max_code = Some(node);
            }
            self.heap_len += 1;
            self.heap[self.heap_len] = node;
            desc.tree[node].fc = 1;
            self.depth[node] = 0;
            self.opt_len -= 1;
            if let Some(fixed) = desc.fixed {
                self.static_len -= i64::from(fixed[node].dl);
            }
        }
        desc.max_code = max_code.expect("two codes were put on the heap");
        for n in (1..=self.heap_len / 2).rev() {
            self.pqdownheap(&desc.tree, n);
        }
        let mut node = desc.elems;
        loop {
            let n = self.heap[1];
            self.heap[1] = self.heap[self.heap_len];
            self.heap_len -= 1;
            self.pqdownheap(&desc.tree, 1);
            let m = self.heap[1];
            self.heap_max -= 2;
            self.heap[self.heap_max + 1] = n;
            self.heap[self.heap_max] = m;
            desc.tree[node].fc = desc.tree[n].fc + desc.tree[m].fc;
            self.depth[node] = self.depth[n].max(self.depth[m]) + 1;
            desc.tree[n].dl = node as u16;
            desc.tree[m].dl = node as u16;
            self.heap[1] = node;
            node += 1;
            self.pqdownheap(&desc.tree, 1);
            if self.heap_len < 2 {
                break;
            }
        }
        self.heap_max -= 1;
        self.heap[self.heap_max] = self.heap[1];
        self.gen_bitlen(desc);
        gen_codes(&mut desc.tree[..=desc.max_code], &self.bl_count);
    }
}

/// gen_codes: RFC 1951 §3.2.2's codes of the given lengths.
fn gen_codes(tree: &mut [CtData], bl_count: &[u16; MAX_BITS + 1]) {
    let mut next = [0u32; MAX_BITS + 1];
    let mut code = 0;
    for bits in 1..=MAX_BITS {
        code = (code + u32::from(bl_count[bits - 1])) << 1;
        next[bits] = code;
    }
    debug_assert_eq!(
        code + u32::from(bl_count[MAX_BITS]) - 1,
        (1 << MAX_BITS) - 1,
        "the lengths make a complete code"
    );
    for one in tree {
        if one.dl != 0 {
            let at = &mut next[usize::from(one.dl)];
            one.fc = reversed(*at, one.dl);
            *at += 1;
        }
    }
}

/// The runs that a tree's lengths are sent in, by the rule scan_tree and send_tree share: `(length, count, code)`,
/// where without a code the length's own is sent `count` times, and a run's code is sent once.
fn runs(tree: &[CtData], mut each: impl FnMut(usize, usize, Option<usize>)) {
    let mut prevlen = None;
    let mut count = 0;
    let limits = |next: Option<usize>, same: bool| match next {
        Some(0) => (138, 3),
        _ if same => (6, 3),
        _ => (7, 4),
    };
    let (mut max, mut min) = limits(tree.first().map(|one| usize::from(one.dl)), false);
    for (n, one) in tree.iter().enumerate() {
        let cur = usize::from(one.dl);
        let next = tree.get(n + 1).map(|one| usize::from(one.dl));
        count += 1;
        if count < max && Some(cur) == next {
            continue;
        }
        if count < min {
            each(cur, count, None);
        } else if cur != 0 {
            if prevlen != Some(cur) {
                each(cur, 1, None);
                count -= 1;
            }
            each(cur, count, Some(REP_3_6));
        } else if count <= 10 {
            each(cur, count, Some(REPZ_3_10));
        } else {
            each(cur, count, Some(REPZ_11_138));
        }
        count = 0;
        prevlen = Some(cur);
        (max, min) = limits(next, Some(cur) == next);
    }
}

impl Trees {
    /// _tr_init, with blocks of at most `sym_end` symbols.
    pub(super) fn new(sym_end: usize) -> Self {
        let mut made = Self {
            l: TreeDesc {
                tree: [CtData::default(); HEAP_SIZE],
                max_code: 0,
                fixed: Some(&STATIC.ltree),
                extra: &EXTRA_LBITS,
                base: LITERALS + 1,
                elems: L_CODES,
                max_length: MAX_BITS,
            },
            d: TreeDesc {
                tree: [CtData::default(); 2 * D_CODES + 1],
                max_code: 0,
                fixed: Some(&STATIC.dtree),
                extra: &EXTRA_DBITS,
                base: 0,
                elems: D_CODES,
                max_length: MAX_BITS,
            },
            bl: TreeDesc {
                tree: [CtData::default(); 2 * BL_CODES + 1],
                max_code: 0,
                fixed: None,
                extra: &EXTRA_BLBITS,
                base: 0,
                elems: BL_CODES,
                max_length: MAX_BL_BITS,
            },
            work: Work {
                bl_count: [0; MAX_BITS + 1],
                heap: [0; HEAP_SIZE],
                heap_len: 0,
                heap_max: 0,
                depth: [0; HEAP_SIZE],
                opt_len: 0,
                static_len: 0,
            },
            symbols: Vec::new(),
            sym_end,
            pending: Vec::new(),
            bi_buf: 0,
            bi_valid: 0,
        };
        made.init_block();
        made
    }

    /// _tr_init for a stream begun again.
    pub(super) fn reset(&mut self) {
        self.pending.clear();
        self.bi_buf = 0;
        self.bi_valid = 0;
        self.init_block();
    }

    fn init_block(&mut self) {
        for one in &mut self.l.tree[..L_CODES] {
            one.fc = 0;
        }
        for one in &mut self.d.tree[..D_CODES] {
            one.fc = 0;
        }
        for one in &mut self.bl.tree[..BL_CODES] {
            one.fc = 0;
        }
        self.l.tree[END_BLOCK].fc = 1;
        self.work.opt_len = 0;
        self.work.static_len = 0;
        self.symbols.clear();
    }

    pub(super) fn has_symbols(&self) -> bool {
        !self.symbols.is_empty()
    }

    /// _tr_tally: puts a byte (`dist` zero) or a match of `lc` plus three into the block. Whether the block is full.
    #[must_use]
    pub(super) fn tally(&mut self, dist: usize, lc: u8) -> bool {
        self.symbols.push((dist as u16, lc));
        if dist == 0 {
            self.l.tree[usize::from(lc)].fc += 1;
        } else {
            self.l.tree[usize::from(STATIC.length_code[usize::from(lc)]) + LITERALS + 1].fc += 1;
            self.d.tree[d_code(dist - 1)].fc += 1;
        }
        self.symbols.len() == self.sym_end
    }

    fn send_bits(&mut self, value: u64, length: u32) {
        self.bi_buf |= value << self.bi_valid;
        self.bi_valid += length;
        if self.bi_valid >= 32 {
            self.pending
                .extend_from_slice(&(self.bi_buf as u32).to_le_bytes());
            self.bi_buf >>= 32;
            self.bi_valid -= 32;
        }
    }

    fn send_code(&mut self, code: CtData) {
        debug_assert!(code.dl != 0, "a symbol that is sent has a code");
        self.send_bits(u64::from(code.fc), u32::from(code.dl));
    }

    /// _tr_flush_bits: at most seven bits stay behind.
    pub(super) fn flush_bits(&mut self) {
        while self.bi_valid >= 8 {
            self.pending.push(self.bi_buf as u8);
            self.bi_buf >>= 8;
            self.bi_valid -= 8;
        }
    }

    /// bi_windup: the bits up to a byte's end.
    fn windup(&mut self) {
        self.flush_bits();
        if self.bi_valid > 0 {
            self.pending.push(self.bi_buf as u8);
        }
        self.bi_buf = 0;
        self.bi_valid = 0;
    }

    /// _tr_stored_block (RFC 1951 §3.2.4), never the stream's last.
    pub(super) fn stored_block(&mut self, bytes: &[u8]) {
        self.send_bits(STORED_BLOCK << 1, 3);
        self.windup();
        let len = u16::try_from(bytes.len()).expect("a stored block's length is of two bytes");
        self.pending.extend_from_slice(&len.to_le_bytes());
        self.pending.extend_from_slice(&(!len).to_le_bytes());
        self.pending.extend_from_slice(bytes);
    }

    fn send_tree(&mut self, literals: bool, codes: usize) {
        let mut sent = Vec::new();
        let tree: &[CtData] = if literals { &self.l.tree } else { &self.d.tree };
        runs(&tree[..codes], |len, count, code| {
            sent.push((len, count, code));
        });
        for (len, count, code) in sent {
            let Some(code) = code else {
                for _ in 0..count {
                    self.send_code(self.bl.tree[len]);
                }
                continue;
            };
            self.send_code(self.bl.tree[code]);
            let (least, bits) = match code {
                REP_3_6 => (3, 2),
                REPZ_3_10 => (3, 3),
                _ => (11, 7),
            };
            self.send_bits((count - least) as u64, bits);
        }
    }

    /// build_bl_tree: the tree of the two trees' lengths. The place in BL_ORDER of the last length sent.
    fn build_bl_tree(&mut self) -> usize {
        let bl = &mut self.bl.tree;
        let mut count = |len: usize, count: usize, code: Option<usize>| match code {
            None => bl[len].fc += count as u16,
            Some(code) => bl[code].fc += 1,
        };
        runs(&self.l.tree[..=self.l.max_code], &mut count);
        runs(&self.d.tree[..=self.d.max_code], &mut count);
        self.work.build_tree(&mut self.bl);
        // At the least four lengths are sent.
        let last = (4..BL_CODES)
            .rev()
            .find(|at| self.bl.tree[BL_ORDER[*at]].dl != 0)
            .unwrap_or(3);
        self.work.opt_len += 3 * (last as i64 + 1) + 5 + 5 + 4;
        last
    }

    fn compress_block(&mut self, own: bool) {
        let symbols = std::mem::take(&mut self.symbols);
        let lcode = |trees: &Self, at: usize| {
            if own {
                trees.l.tree[at]
            } else {
                STATIC.ltree[at]
            }
        };
        for (dist, lc) in &symbols {
            if *dist == 0 {
                self.send_code(lcode(self, usize::from(*lc)));
                continue;
            }
            let code = usize::from(STATIC.length_code[usize::from(*lc)]);
            self.send_code(lcode(self, code + LITERALS + 1));
            if EXTRA_LBITS[code] != 0 {
                let rest = u64::from(*lc) - u64::from(STATIC.base_length[code]);
                self.send_bits(rest, u32::from(EXTRA_LBITS[code]));
            }
            let dist = usize::from(*dist) - 1;
            let code = d_code(dist);
            self.send_code(if own {
                self.d.tree[code]
            } else {
                STATIC.dtree[code]
            });
            if EXTRA_DBITS[code] != 0 {
                let rest = dist as u64 - u64::from(STATIC.base_dist[code]);
                self.send_bits(rest, u32::from(EXTRA_DBITS[code]));
            }
        }
        self.symbols = symbols;
        self.send_code(lcode(self, END_BLOCK));
    }

    /// _tr_flush_block: sends the block, never the stream's last. `bytes` is what it stands for, or none where its
    /// start has left the window.
    pub(super) fn flush_block(&mut self, bytes: Option<&[u8]>) {
        self.work.build_tree(&mut self.l);
        self.work.build_tree(&mut self.d);
        let max_blindex = self.build_bl_tree();
        let own = (self.work.opt_len + 3 + 7) >> 3;
        let fixed = (self.work.static_len + 3 + 7) >> 3;
        let least = own.min(fixed);
        match bytes {
            Some(bytes) if bytes.len() as i64 + 4 <= least => self.stored_block(bytes),
            _ if fixed == least => {
                self.send_bits(STATIC_TREES << 1, 3);
                self.compress_block(false);
            }
            _ => {
                self.send_bits(DYN_TREES << 1, 3);
                let (l, d) = (self.l.max_code + 1, self.d.max_code + 1);
                self.send_bits((l - 257) as u64, 5);
                self.send_bits((d - 1) as u64, 5);
                self.send_bits((max_blindex + 1 - 4) as u64, 4);
                for at in &BL_ORDER[..=max_blindex] {
                    self.send_bits(u64::from(self.bl.tree[*at].dl), 3);
                }
                self.send_tree(true, l);
                self.send_tree(false, d);
                self.compress_block(true);
            }
        }
        self.init_block();
    }
}

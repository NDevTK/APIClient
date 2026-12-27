//! §5 Indexes, in `tables.bin` as `generate.mjs` writes it.

use std::sync::OnceLock;

static TABLES: &[u8] = include_bytes!("tables.bin");

/// An index: where its first pointer is in the table, and how many it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Index {
    from: usize,
    len: usize,
}

/// How many indexes of a single byte there are, each of 128 pointers.
const SINGLE: usize = 27;

pub fn single(place: usize) -> Index {
    assert!(place < SINGLE, "an encoding of a single byte");
    Index {
        from: place * 128,
        len: 128,
    }
}

const fn behind(before: Index, len: usize) -> Index {
    Index {
        from: before.from + before.len,
        len,
    }
}

const ALL_SINGLE: Index = Index {
    from: 0,
    len: SINGLE * 128,
};
pub const BIG5: Index = behind(ALL_SINGLE, 19782);
pub const EUC_KR: Index = behind(BIG5, 23940);
pub const GB18030: Index = behind(EUC_KR, 23940);
pub const JIS0208: Index = behind(GB18030, 11280);
pub const JIS0212: Index = behind(JIS0208, 8836);
pub const KATAKANA: Index = behind(JIS0212, 63);
/// A bit for each pointer of Big5: whether its code point lies in plane 2.
const FAR: usize = 2 * (KATAKANA.from + KATAKANA.len);
const RANGES: usize = FAR + BIG5.len.div_ceil(8);
const RANGE_COUNT: usize = 207;

const _: () = assert!(
    TABLES.len() == RANGES + 8 * RANGE_COUNT,
    "generate.mjs writes the tables"
);

impl Index {
    /// "Index code point".
    pub fn code(self, pointer: usize) -> Option<u32> {
        if pointer >= self.len {
            return None;
        }
        let at = 2 * (self.from + pointer);
        let unit = u32::from(u16::from_le_bytes([TABLES[at], TABLES[at + 1]]));
        let is_far = self == BIG5 && TABLES[FAR + pointer / 8] >> (pointer % 8) & 1 != 0;
        let code = unit | u32::from(is_far) << 17;
        (code != 0).then_some(code)
    }
}

/// The pointers of an index by their code points, for an encoder.
pub struct Reverse(Vec<(u32, u16)>);

impl Reverse {
    /// Of the pointers from `from` on but those that `is_out`, the first of each code point, or the last of those that `is_last`.
    fn of(
        index: Index,
        from: usize,
        is_out: fn(usize) -> bool,
        is_last: fn(u32) -> bool,
    ) -> Reverse {
        let pointers = (from..index.len).filter(|pointer| !is_out(*pointer));
        let mut all: Vec<(u32, u16)> = pointers
            .filter_map(|pointer| Some((index.code(pointer)?, pointer as u16)))
            .collect();
        all.sort_unstable_by_key(|&(code, pointer)| {
            (
                code,
                if is_last(code) {
                    u16::MAX - pointer
                } else {
                    pointer
                },
            )
        });
        all.dedup_by_key(|of| of.0);
        Reverse(all)
    }

    pub fn pointer(&self, code: u32) -> Option<usize> {
        let at = self.0.binary_search_by_key(&code, |of| of.0).ok()?;
        Some(usize::from(self.0[at].1))
    }
}

fn once(cell: &'static OnceLock<Reverse>, index: Index) -> &'static Reverse {
    cell.get_or_init(|| Reverse::of(index, 0, |_| false, |_| false))
}

pub fn euc_kr() -> &'static Reverse {
    static ALL: OnceLock<Reverse> = OnceLock::new();
    once(&ALL, EUC_KR)
}

pub fn gb18030() -> &'static Reverse {
    static ALL: OnceLock<Reverse> = OnceLock::new();
    once(&ALL, GB18030)
}

pub fn jis0208() -> &'static Reverse {
    static ALL: OnceLock<Reverse> = OnceLock::new();
    once(&ALL, JIS0208)
}

/// "Index Shift_JIS pointer".
pub fn shift_jis() -> &'static Reverse {
    static ALL: OnceLock<Reverse> = OnceLock::new();
    ALL.get_or_init(|| {
        Reverse::of(
            JIS0208,
            0,
            |pointer| (8272..=8835).contains(&pointer),
            |_| false,
        )
    })
}

/// "Index Big5 pointer".
pub fn big5() -> &'static Reverse {
    static ALL: OnceLock<Reverse> = OnceLock::new();
    let is_last = |code| matches!(code, 0x2550 | 0x255E | 0x2561 | 0x256A | 0x5341 | 0x5345);
    ALL.get_or_init(|| Reverse::of(BIG5, (0xA1 - 0x81) * 157, |_| false, is_last))
}

/// The pointer of a code point in an index of a single byte.
pub fn single_pointer(index: Index, code: u32) -> Option<usize> {
    (0..index.len).find(|pointer| index.code(*pointer) == Some(code))
}

/// The pointer and the code point with which each range begins.
fn range(at: usize) -> (u32, u32) {
    let word = |at: usize| {
        let at = RANGES + 4 * at;
        u32::from_le_bytes([TABLES[at], TABLES[at + 1], TABLES[at + 2], TABLES[at + 3]])
    };
    (word(2 * at), word(2 * at + 1))
}

/// The last range for which this does not grow past `value`.
fn last_range(value: u32, of: fn((u32, u32)) -> u32) -> (u32, u32) {
    let (mut low, mut high) = (0, RANGE_COUNT);
    while high - low > 1 {
        let middle = low.midpoint(high);
        if of(range(middle)) <= value {
            low = middle;
        } else {
            high = middle;
        }
    }
    range(low)
}

/// "Index gb18030 ranges code point".
pub fn ranges_code(pointer: u32) -> Option<u32> {
    if pointer > 39419 && pointer < 189_000 || pointer > 1_237_575 {
        return None;
    }
    if pointer == 7457 {
        return Some(0xE7C7);
    }
    let (offset, code) = last_range(pointer, |range| range.0);
    Some(code + pointer - offset)
}

/// "Index gb18030 ranges pointer".
pub fn ranges_pointer(code: u32) -> u32 {
    if code == 0xE7C7 {
        return 7457;
    }
    let (pointer, offset) = last_range(code, |range| range.1);
    pointer + code - offset
}

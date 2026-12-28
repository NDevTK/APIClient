//! ISO/IEC 18181-1 "Entropy decoding": streams of numbers, each by the code of its context, as asymmetric numeral systems or prefix codes, with
//! copies of what came before (LZ77) where a stream has them.

use super::Fault;
use super::bits::Bits;
use crate::prefix::Code as Prefix;

const BROKEN: Fault = Fault::Broken("a distribution of numbers");

/// The bits that all the chances of a distribution add up to.
const TOTAL: u32 = 12;
/// "Alias mapping": what the state is at the end.
const LAST_STATE: u32 = 0x13_0000;

/// How many bits tell so many things apart.
pub fn width_of(count: u32) -> u32 {
    count.next_power_of_two().trailing_zeros()
}

/// "Hybrid integer coding": how a symbol and the bits behind it are a number.
#[derive(Clone, Copy, Debug)]
struct Hybrid {
    split: u32,
    high: u32,
    low: u32,
}

impl Hybrid {
    fn next(bits: &mut Bits, log_alphabet: u32) -> Result<Hybrid, Fault> {
        let split = bits.read(width_of(log_alphabet + 1))?;
        let (mut high, mut low) = (0, 0);
        if split != log_alphabet {
            high = bits.read(width_of(split + 1))?;
            if high > split {
                return Err(BROKEN);
            }
            low = bits.read(width_of(split - high + 1))?;
        }
        if high + low > split {
            return Err(BROKEN);
        }
        Ok(Hybrid { split, high, low })
    }

    #[inline]
    fn value(self, symbol: u32, bits: &mut Bits) -> u32 {
        let split = 1 << self.split;
        if symbol < split {
            return symbol;
        }
        let inside = self.high + self.low;
        // One of more bits than a number has is of a damaged file, which the state at the end shows.
        let count = (self.split - inside + ((symbol - split) >> inside)) & 31;
        let low = symbol & ((1 << self.low) - 1);
        let high = symbol >> self.low & ((1 << self.high) - 1) | 1 << self.high;
        (high << count | bits.take(count)) << self.low | low
    }
}

/// "Alias mapping": what a part of the states stands for, below `cutoff` its own symbol and else another.
#[derive(Clone, Copy, Default)]
struct Bucket {
    chance: u16,
    cutoff: u16,
    other: u16,
    other_chance: u16,
    offset: u16,
}

/// The chances of the symbols, as `HistogramInfo` states them.
fn chances(bits: &mut Bits, log_alphabet: u32) -> Result<Vec<u16>, Fault> {
    const WHOLE: u16 = 1 << TOTAL;
    let mut all = vec![0u16; 1 << log_alphabet];
    if bits.flag()? {
        let is_two = bits.flag()?;
        let first = bits.small()? as usize;
        if !is_two {
            *all.get_mut(first).ok_or(BROKEN)? = WHOLE;
            return Ok(all);
        }
        let second = bits.small()? as usize;
        if first == second || first.max(second) >= all.len() {
            return Err(BROKEN);
        }
        all[first] = bits.read(TOTAL)? as u16;
        all[second] = WHOLE - all[first];
        return Ok(all);
    }
    if bits.flag()? {
        let count = bits.small()? as usize + 1;
        let all_of = all.get_mut(..count).ok_or(BROKEN)?;
        for (i, of) in all_of.iter_mut().enumerate() {
            *of = (usize::from(WHOLE) / count) as u16 + u16::from(i < usize::from(WHOLE) % count);
        }
        return Ok(all);
    }
    let mut len = 0;
    while len < 3 && bits.flag()? {
        len += 1;
    }
    let shift = (bits.read(len)? + (1 << len) - 1) as i32;
    if shift > 13 {
        return Err(BROKEN);
    }
    let count = bits.small()? as usize + 3;
    if count > all.len() {
        return Err(BROKEN);
    }
    // How many bits each chance has and one more, or the end of a run of the one before.
    const RUN: u32 = TOTAL + 1;
    let mut widths = vec![0u32; count];
    let mut run_to = vec![0usize; count];
    let mut omitted: Option<usize> = None;
    let mut i = 0;
    while i < count {
        widths[i] = width(bits)?;
        if widths[i] == RUN {
            let end = i + bits.small()? as usize + 4;
            if end > count {
                return Err(BROKEN);
            }
            run_to[i] = end;
            i = end;
            continue;
        }
        if omitted.is_none_or(|omitted| widths[i] > widths[omitted]) {
            omitted = Some(i);
        }
        i += 1;
    }
    let omitted = omitted.ok_or(BROKEN)?;
    if widths.get(omitted + 1) == Some(&RUN) {
        return Err(BROKEN);
    }
    let (mut sum, mut last, mut i) = (0u32, 0u16, 0);
    while i < count {
        if run_to[i] > 0 {
            for of in &mut all[i..run_to[i]] {
                *of = last;
                sum += u32::from(last);
            }
            i = run_to[i];
        } else {
            last = 0;
            if i != omitted && widths[i] > 0 {
                let own = widths[i] as i32 - 1;
                let stated = (shift - ((TOTAL as i32 - own) >> 1)).clamp(0, own);
                let more = bits.read(stated as u32)? << (own - stated);
                last = (1 << own) + more as u16;
                all[i] = last;
                sum += u32::from(last);
            }
            i += 1;
        }
        if sum >= u32::from(WHOLE) {
            return Err(BROKEN);
        }
    }
    all[omitted] = WHOLE - sum as u16;
    Ok(all)
}

/// The width of a chance, by a prefix code of its own.
fn width(bits: &mut Bits) -> Result<u32, Fault> {
    let next = bits.peek() as u32;
    let has = |bit: u32| next >> bit & 1 == 1;
    let (width, count) = match next & 7 {
        0 => (10, 3),
        2 => (7, 3),
        4 => (6, 3),
        5 => (8, 3),
        6 => (9, 3),
        3 => (if has(3) { 1 } else { 3 }, 4),
        7 => (if has(3) { 2 } else { 5 }, 4),
        _ if has(3) => (4, 4),
        _ if has(4) => (0, 5),
        _ if has(5) => (11, 6),
        _ => (if has(6) { 13 } else { 12 }, 7),
    };
    bits.read(count)?;
    Ok(width)
}

/// The parts of the states, each as large as the others, that stand for the symbols by their chances.
fn buckets(chances: &[u16]) -> Vec<Bucket> {
    let size = (1 << TOTAL) / chances.len() as u16;
    if let Some(only) = chances.iter().position(|of| *of == 1 << TOTAL) {
        let bucket = |(i, chance): (usize, &u16)| Bucket {
            chance: *chance,
            cutoff: 0,
            other: only as u16,
            other_chance: 1 << TOTAL,
            offset: size * i as u16,
        };
        return chances.iter().enumerate().map(bucket).collect();
    }
    let mut cutoffs = chances.to_vec();
    let mut others: Vec<(usize, u16)> = (0..chances.len()).map(|i| (i, 0)).collect();
    let which = |is: fn(&u16, &u16) -> bool| -> Vec<usize> {
        (0..chances.len())
            .filter(|i| is(&chances[*i], &size))
            .collect()
    };
    let (mut below, mut above) = (which(u16::lt), which(u16::gt));
    while let (Some(over), Some(under)) = (above.pop(), below.pop()) {
        cutoffs[over] -= size - cutoffs[under];
        others[under] = (over, cutoffs[over]);
        match cutoffs[over].cmp(&size) {
            std::cmp::Ordering::Less => below.push(over),
            std::cmp::Ordering::Equal => {}
            std::cmp::Ordering::Greater => above.push(over),
        }
    }
    let bucket = |i: usize| {
        let (other, offset) = others[i];
        let is_whole = cutoffs[i] == size;
        let cutoff = if is_whole { 0 } else { cutoffs[i] };
        let (other, offset) = if is_whole {
            (i, 0)
        } else {
            (other, offset - cutoff)
        };
        Bucket {
            chance: chances[i],
            cutoff,
            other: other as u16,
            other_chance: chances[other],
            offset,
        }
    };
    (0..chances.len()).map(bucket).collect()
}

enum Kind {
    Prefix(Vec<Prefix>),
    /// The buckets of each distribution, one behind the other, and how many bits tell those of one apart.
    Numerals(Vec<Bucket>, u32),
}

/// "LZ77": the first symbol that is a copy, the shortest one, how the others are stated, and the distribution of the distances.
#[derive(Clone, Copy)]
struct Copies {
    first: u32,
    least: u32,
    length: Hybrid,
    distances: usize,
}

/// The distributions of a stream.
pub struct Code {
    /// Of each context its distribution.
    map: Vec<u8>,
    copies: Option<Copies>,
    hybrids: Vec<Hybrid>,
    kind: Kind,
}

/// "Distribution clustering": of each context its distribution, of which none is left out.
pub fn context_map(bits: &mut Bits, count: usize) -> Result<Vec<u8>, Fault> {
    const WRONG: Fault = Fault::Broken("a map of contexts");
    let mut map = vec![0u8; count];
    if bits.flag()? {
        let width = bits.read(2)?;
        for of in &mut map {
            *of = bits.read(width)? as u8;
        }
    } else {
        let is_moved = bits.flag()?;
        let code = Code::next_of(bits, 1, count > 2)?;
        let mut symbols = Symbols::new(&code, bits, 0)?;
        for of in &mut map {
            *of = u8::try_from(symbols.read(&code, bits, 0)).map_err(|_| WRONG)?;
        }
        symbols.end(&code, bits)?;
        if is_moved {
            // "Move-to-front".
            let mut order: [u8; 256] = std::array::from_fn(|i| i as u8);
            for of in &mut map {
                let at = usize::from(*of);
                *of = order[at];
                order.copy_within(..at, 1);
                order[0] = *of;
            }
        }
    }
    let mut is_used = [false; 256];
    map.iter().for_each(|of| is_used[usize::from(*of)] = true);
    let most = map.iter().max().map_or(0, |of| usize::from(*of));
    is_used[..=most]
        .iter()
        .all(|is| *is)
        .then_some(map)
        .ok_or(WRONG)
}

/// "Prefix codes": a code of an alphabet of so many symbols.
fn prefix(bits: &mut Bits, alphabet: usize) -> Result<Prefix, Fault> {
    const BROKEN: Fault = Fault::Broken("a prefix code");
    let mut lengths = vec![0u8; alphabet];
    if alphabet == 1 {
        lengths[0] = 1;
        return Prefix::of(&lengths).ok_or(BROKEN);
    }
    let kind = bits.read(2)?;
    if kind == 1 {
        let count = bits.read(2)? as usize + 1;
        let mut symbols = [0; 4];
        for symbol in &mut symbols[..count] {
            *symbol = bits.read(width_of(alphabet as u32))? as usize;
        }
        let own: &[u8] = match count {
            1 => &[1],
            2 => &[1, 1],
            3 => &[1, 2, 2],
            _ if bits.flag()? => &[1, 2, 3, 3],
            _ => &[2, 2, 2, 2],
        };
        for (symbol, own) in symbols.iter().zip(own) {
            let length = lengths.get_mut(*symbol).filter(|of| **of == 0);
            *length.ok_or(BROKEN)? = *own;
        }
        return Prefix::of(&lengths).ok_or(BROKEN);
    }
    const ORDER: [usize; 18] = [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let mut own = [0u8; 18];
    let (mut left, mut count) = (32i32, 0);
    for at in &ORDER[kind as usize..] {
        if left <= 0 {
            break;
        }
        let next = bits.peek() & 15;
        let (length, width) = match next & 3 {
            0 => (0, 2),
            1 => (4, 2),
            2 => (3, 2),
            _ if next & 4 == 0 => (2, 3),
            _ => (if next & 8 == 0 { 1 } else { 5 }, 4),
        };
        bits.read(width)?;
        own[*at] = length;
        if length > 0 {
            left -= 32 >> length;
            count += 1;
        }
    }
    if count != 1 && left != 0 {
        return Err(BROKEN);
    }
    let code = Prefix::of(&own).ok_or(BROKEN)?;
    let mut left = 1i32 << 15;
    let (mut at, mut last) = (0, 8u8);
    // Of a run that goes on its length and how long it was so far.
    let (mut again, mut before) = (0usize, 0u8);
    while at < alphabet && left > 0 {
        let (symbol, width) = code.find(bits.peek() as u32);
        bits.read(width)?;
        if symbol < 16 {
            again = 0;
            lengths[at] = symbol as u8;
            at += 1;
            if symbol > 0 {
                last = symbol as u8;
                left -= 1 << 15 >> symbol;
            }
        } else {
            let more = symbol as u32 - 14;
            let length = if symbol == 16 { last } else { 0 };
            if before != length {
                (again, before) = (0, length);
            }
            let was = again;
            if again > 0 {
                again = (again - 2) << more;
            }
            again += bits.read(more)? as usize + 3;
            let run = at..at + again - was;
            at = run.end;
            left -= if length > 0 {
                (run.len() as i32) << (15 - length)
            } else {
                0
            };
            lengths.get_mut(run).ok_or(BROKEN)?.fill(length);
        }
        if left < 0 {
            return Err(BROKEN);
        }
    }
    if left != 0 {
        return Err(BROKEN);
    }
    Prefix::of(&lengths).ok_or(BROKEN)
}

impl Code {
    /// The distributions of a stream with so many contexts.
    pub fn next(bits: &mut Bits, contexts: usize) -> Result<Code, Fault> {
        Code::next_of(bits, contexts, true)
    }

    fn next_of(bits: &mut Bits, contexts: usize, may_copy: bool) -> Result<Code, Fault> {
        let mut copies = None;
        if bits.flag()? {
            if !may_copy {
                return Err(BROKEN);
            }
            copies = Some(Copies {
                first: bits.one_of([(0, 224), (0, 512), (0, 4096), (15, 8)])?,
                least: bits.one_of([(0, 3), (0, 4), (2, 5), (8, 9)])?,
                length: Hybrid::next(bits, 8)?,
                distances: 0,
            });
        }
        let contexts = contexts + usize::from(copies.is_some());
        let map = match contexts {
            1 => vec![0],
            _ => context_map(bits, contexts)?,
        };
        if let (Some(copies), Some(last)) = (&mut copies, map.last()) {
            copies.distances = usize::from(*last);
        }
        let count = usize::from(*map.iter().max().expect("a context")) + 1;
        let is_prefix = bits.flag()?;
        let log_alphabet = if is_prefix { 15 } else { bits.read(2)? + 5 };
        let hybrids = (0..count).map(|_| Hybrid::next(bits, log_alphabet));
        let hybrids = hybrids.collect::<Result<_, _>>()?;
        let kind = if is_prefix {
            let mut sizes = Vec::with_capacity(count);
            for _ in 0..count {
                let mut size = 1;
                if bits.flag()? {
                    let width = bits.read(4)?;
                    size += (1 << width) + bits.read(width)? as usize;
                }
                if size >= 1 << 15 {
                    return Err(BROKEN);
                }
                sizes.push(size);
            }
            let codes = sizes.into_iter().map(|size| prefix(bits, size));
            Kind::Prefix(codes.collect::<Result<_, _>>()?)
        } else {
            let mut all = Vec::with_capacity(count << log_alphabet);
            for _ in 0..count {
                all.extend(buckets(&chances(bits, log_alphabet)?));
            }
            Kind::Numerals(all, log_alphabet)
        };
        Ok(Code {
            map,
            copies,
            hybrids,
            kind,
        })
    }

    /// The distribution of a context.
    #[inline]
    pub fn of(&self, context: usize) -> usize {
        self.map[context].into()
    }

    /// Has contexts behind the last, up to so many, be of the first distribution: a damaged stream asks for them.
    pub fn widen(&mut self, contexts: usize) {
        self.map.resize(contexts, 0);
    }
}

/// What was read, and where the copy that goes on is.
struct Window {
    all: Vec<u32>,
    count: usize,
    from: usize,
    left: u32,
    /// How many numbers stand in a row of the image.
    row: usize,
}

const WINDOW: usize = 1 << 20;

/// The distances that stand for a number near to it, to the right and up.
#[rustfmt::skip]
const NEAR: [(i8, u8); 120] = [
    (0, 1), (1, 0), (1, 1), (-1, 1), (0, 2), (2, 0), (1, 2), (-1, 2), (2, 1), (-2, 1), (2, 2), (-2, 2), (0, 3), (3, 0), (1, 3), (-1, 3), (3, 1),
    (-3, 1), (2, 3), (-2, 3), (3, 2), (-3, 2), (0, 4), (4, 0), (1, 4), (-1, 4), (4, 1), (-4, 1), (3, 3), (-3, 3), (2, 4), (-2, 4), (4, 2), (-4, 2),
    (0, 5), (3, 4), (-3, 4), (4, 3), (-4, 3), (5, 0), (1, 5), (-1, 5), (5, 1), (-5, 1), (2, 5), (-2, 5), (5, 2), (-5, 2), (4, 4), (-4, 4), (3, 5),
    (-3, 5), (5, 3), (-5, 3), (0, 6), (6, 0), (1, 6), (-1, 6), (6, 1), (-6, 1), (2, 6), (-2, 6), (6, 2), (-6, 2), (4, 5), (-4, 5), (5, 4), (-5, 4),
    (3, 6), (-3, 6), (6, 3), (-6, 3), (0, 7), (7, 0), (1, 7), (-1, 7), (5, 5), (-5, 5), (7, 1), (-7, 1), (4, 6), (-4, 6), (6, 4), (-6, 4), (2, 7),
    (-2, 7), (7, 2), (-7, 2), (3, 7), (-3, 7), (7, 3), (-7, 3), (5, 6), (-5, 6), (6, 5), (-6, 5), (8, 0), (4, 7), (-4, 7), (7, 4), (-7, 4), (8, 1),
    (8, 2), (6, 6), (-6, 6), (8, 3), (5, 7), (-5, 7), (7, 5), (-7, 5), (8, 4), (6, 7), (-6, 7), (7, 6), (-7, 6), (8, 5), (7, 7), (-7, 7), (8, 6),
    (8, 7),
];

/// The numbers of a stream as they are read.
pub struct Symbols {
    state: u32,
    window: Option<Window>,
    is_broken: bool,
}

impl Symbols {
    /// `row`: how many numbers stand in a row of the image that they are of, or 0 where they are of none.
    pub fn new(code: &Code, bits: &mut Bits, row: usize) -> Result<Symbols, Fault> {
        let state = match code.kind {
            Kind::Prefix(_) => LAST_STATE,
            Kind::Numerals(..) => bits.read(32)?,
        };
        let window = code.copies.map(|_| Window {
            all: Vec::new(),
            count: 0,
            from: 0,
            left: 0,
            row,
        });
        Ok(Symbols {
            state,
            window,
            is_broken: false,
        })
    }

    #[inline]
    fn symbol(&mut self, code: &Code, bits: &mut Bits, own: usize) -> u32 {
        let (all, log_alphabet) = match &code.kind {
            Kind::Prefix(all) => {
                let (symbol, width) = all[own].find(bits.peek() as u32);
                bits.skip(width);
                return symbol as u32;
            }
            Kind::Numerals(all, log_alphabet) => (all, *log_alphabet),
        };
        let place = self.state & ((1 << TOTAL) - 1);
        let width = TOTAL - log_alphabet;
        let (i, at) = (place >> width, place & ((1 << width) - 1));
        let of = all[own << log_alphabet | i as usize];
        let (symbol, chance, offset) = match at < u32::from(of.cutoff) {
            true => (i, of.chance, 0),
            false => (of.other.into(), of.other_chance, of.offset),
        };
        self.state = (self.state >> TOTAL) * u32::from(chance) + u32::from(offset) + at;
        if self.state < 1 << 16 {
            self.state = self.state << 16 | bits.take(16);
        }
        symbol
    }

    /// The next number, of a context. It is any where the file is damaged, which `check` says.
    #[inline]
    pub fn read(&mut self, code: &Code, bits: &mut Bits, context: usize) -> u32 {
        self.read_of(code, bits, code.of(context))
    }

    /// The same of a distribution.
    #[inline]
    pub fn read_of(&mut self, code: &Code, bits: &mut Bits, own: usize) -> u32 {
        if self.window.is_some() {
            return self.read_or_copy(code, bits, own);
        }
        let symbol = self.symbol(code, bits, own);
        code.hybrids[own].value(symbol, bits)
    }

    #[inline]
    pub fn read_signed(&mut self, code: &Code, bits: &mut Bits, own: usize) -> i32 {
        signed(self.read_of(code, bits, own))
    }

    fn read_or_copy(&mut self, code: &Code, bits: &mut Bits, own: usize) -> u32 {
        let copies = code.copies.expect("a code with copies has a window");
        if self.window.as_ref().is_some_and(|of| of.left == 0) {
            let symbol = self.symbol(code, bits, own);
            let Some(length) = symbol.checked_sub(copies.first) else {
                let value = code.hybrids[own].value(symbol, bits);
                self.window.as_mut().expect("just seen").push(value);
                return value;
            };
            let length = copies.length.value(length, bits).checked_add(copies.least);
            let distance = self.symbol(code, bits, copies.distances);
            let distance = code.hybrids[copies.distances].value(distance, bits) as usize;
            let window = self.window.as_mut().expect("just seen");
            let (Some(length), 1..) = (length, window.count) else {
                self.is_broken = true;
                return 0;
            };
            let distance = match NEAR.get(distance) {
                _ if window.row == 0 => distance + 1,
                Some((right, up)) => {
                    let of = (window.row * usize::from(*up)).checked_add_signed((*right).into());
                    of.unwrap_or_default().max(1)
                }
                None => distance - NEAR.len() + 1,
            };
            window.left = length;
            window.from = window.count - distance.min(WINDOW).min(window.count);
        }
        let window = self.window.as_mut().expect("just seen");
        let value = window.all[window.from % WINDOW];
        (window.from, window.left) = (window.from + 1, window.left - 1);
        window.push(value);
        value
    }

    /// Whether all that was read is in the file.
    pub fn check(&self, bits: &Bits) -> Result<(), Fault> {
        bits.check()?;
        if self.is_broken {
            return Err(Fault::Broken("a copy of nothing"));
        }
        Ok(())
    }

    /// The same once the stream is over.
    pub fn end(self, code: &Code, bits: &Bits) -> Result<(), Fault> {
        self.check(bits)?;
        match code.kind {
            Kind::Numerals(..) if self.state != LAST_STATE => {
                Err(Fault::Broken("a stream of numbers"))
            }
            _ => Ok(()),
        }
    }
}

impl Window {
    fn push(&mut self, value: u32) {
        match self.all.get_mut(self.count % WINDOW) {
            Some(of) => *of = value,
            None => self.all.push(value),
        }
        self.count += 1;
    }
}

/// `UnpackSigned`.
#[inline]
pub fn signed(value: u32) -> i32 {
    (value >> 1) as i32 ^ -((value & 1) as i32)
}

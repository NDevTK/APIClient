//! §F.2.2 "Huffman decoding procedures", §G.2 "Progressive decoding of the DCT" and §H.2.2's lossless ones, as libjpeg-turbo's
//! jdhuff.c, jdphuff.c and jdlhuff.c decode them, damaged data included.

use super::markers::{Codes, Markers, NATURAL, Read, Stop};

pub type Block = [i16; 64];

/// Codes of up to so many bits are looked up.
const AHEAD: u32 = 8;

/// §F.2.2.3's tables for a set of codes.
pub struct Table {
    symbols: [u8; 256],
    /// The largest code of each length, -1 for none; the last is no code's and larger than any.
    largest: [i32; 18],
    /// What makes a code of each length its symbol's index.
    offset: [i32; 18],
    /// By the next eight bits: the length of the code there with its symbol, a length of nine where it is longer.
    ahead: [u16; 256],
}

impl Table {
    /// `dc` tables' symbols are lengths, of at most 15 bits and 16 in a lossless frame.
    pub fn new(codes: Option<&Codes>, dc: Option<u8>) -> Read<Table> {
        const BAD: Stop = Stop::Failed("a Huffman table of no codes");
        let codes = codes.ok_or(Stop::Failed("a scan by a Huffman table that is not there"))?;
        let mut t = Table {
            symbols: codes.symbols,
            largest: [-1; 18],
            offset: [0; 18],
            ahead: [9 << AHEAD; 256],
        };
        t.largest[17] = 0xf_ffff;
        let (mut code, mut p) = (0i32, 0usize);
        for length in 1..=16u32 {
            let n = i32::from(codes.counts[length as usize]);
            if n > 0 {
                t.offset[length as usize] = p as i32 - code;
                for _ in 0..n {
                    if length <= AHEAD {
                        let first = (code << (AHEAD - length)) as usize;
                        let of = (length as u16) << AHEAD | u16::from(codes.symbols[p]);
                        let last = first + (1 << (AHEAD - length));
                        t.ahead.get_mut(first..last).ok_or(BAD)?.fill(of);
                    }
                    code += 1;
                    p += 1;
                }
                t.largest[length as usize] = code - 1;
                if code >= 1 << length {
                    return Err(BAD);
                }
            }
            code <<= 1;
        }
        if dc.is_some_and(|most| codes.symbols[..p].iter().any(|s| *s > most)) {
            return Err(BAD);
        }
        Ok(t)
    }
}

/// The value §F.1.2.1.1's Table F.1 gives `bits` of a category's `n` bits.
#[inline(always)]
fn extend(bits: i32, n: u32) -> i32 {
    if n > 0 && bits < 1 << (n - 1) {
        bits - (1 << n) + 1
    } else {
        bits
    }
}

/// The bits a refill stops at.
const ENOUGH: u32 = 57;

/// The coded data's bits: BITREAD_STATE and jpeg_fill_bit_buffer.
#[derive(Clone, Copy, Default)]
pub struct Bits {
    held: u64,
    left: u32,
    /// The data ended at a marker and more was asked for, so that zeroes stand in for it.
    pub insufficient: bool,
    /// A block's quiet decoding came to a marker.
    pub met: bool,
}

impl Bits {
    /// Reads on until there are enough bits, or a marker stands. `n` are needed. Where the bytes end this suspends though the bits
    /// that are there might do, as libjpeg does.
    #[cold]
    fn fill_slowly(&mut self, m: &mut Markers, n: u32) -> Read<()> {
        while self.left < ENOUGH && m.unread == 0 {
            let mut byte = m.u8()?;
            if byte == 0xff {
                while byte == 0xff {
                    byte = m.u8()?;
                }
                if byte != 0 {
                    m.unread = byte;
                    break;
                }
                byte = 0xff;
            }
            self.held = self.held << 8 | u64::from(byte);
            self.left += 8;
        }
        if n > self.left {
            if !self.insufficient {
                m.corrupt += 1;
                self.insufficient = true;
            }
            self.held <<= ENOUGH - self.left;
            self.left = ENOUGH;
        }
        Ok(())
    }

    #[inline(always)]
    fn fill(&mut self, m: &mut Markers, n: u32) -> Read<()> {
        if m.unread == 0
            && let Some(next) = m.rest().first_chunk().map(|b| u64::from_be_bytes(*b))
            /* None of them is a marker's 0xff. */
            && next & 0x8080_8080_8080_8080 & (!next).wrapping_sub(0x0101_0101_0101_0101) == 0
        {
            let bytes = (64 - self.left) / 8;
            self.held = if bytes == 8 {
                next
            } else {
                self.held << (8 * bytes) | next >> (64 - 8 * bytes)
            };
            self.left += 8 * bytes;
            m.at += bytes as usize;
            return Ok(());
        }
        self.fill_slowly(m, n)
    }

    /// FILL_BIT_BUFFER_FAST: six bytes where few bits are left. A marker's stand for zeroes, and `met` says so.
    #[inline(always)]
    fn fill_quietly(&mut self, m: &mut Markers) {
        if self.left > 16 {
            return;
        }
        let next = m
            .rest()
            .first_chunk()
            .map_or(u64::MAX, |b| u64::from_be_bytes(*b))
            >> 16;
        if next & 0x8080_8080_8080 & (!next).wrapping_sub(0x0101_0101_0101) == 0 {
            self.held = self.held << 48 | next;
            m.at += 6;
        } else {
            for _ in 0..6 {
                let byte = match m.rest() {
                    [0xff, 0, ..] => 0xff,
                    [0xff, ..] | [] => {
                        self.met = true;
                        0
                    }
                    [byte, ..] => *byte,
                };
                m.at += if self.met {
                    0
                } else {
                    1 + usize::from(byte == 0xff)
                };
                self.held = self.held << 8 | u64::from(byte);
            }
        }
        self.left += 48;
    }

    /// `QUIET` as `block`'s, and so for the two below.
    #[inline(always)]
    fn take<const QUIET: bool>(&mut self, m: &mut Markers, n: u32) -> Read<i32> {
        if QUIET {
            if n > 0 {
                self.fill_quietly(m);
            }
        } else if self.left < n {
            self.fill(m, n)?;
        }
        Ok(self.bits(n))
    }

    /// The next `n` bits, which are there.
    #[inline(always)]
    fn bits(&mut self, n: u32) -> i32 {
        self.left -= n;
        self.held.wrapping_shr(self.left) as i32 & ((1 << n) - 1)
    }

    #[inline(always)]
    fn symbol<const QUIET: bool>(&mut self, m: &mut Markers, t: &Table) -> Read<u32> {
        if QUIET {
            self.fill_quietly(m);
        } else if self.left < AHEAD {
            self.fill(m, 0)?;
        }
        let mut length = 1;
        if self.left >= AHEAD {
            let of = t.ahead[(self.held >> (self.left - AHEAD)) as usize & 0xff];
            length = u32::from(of >> AHEAD);
            if length <= AHEAD {
                self.left -= length;
                return Ok(u32::from(of & 0xff));
            }
        }
        self.long::<QUIET>(m, t, length)
    }

    /// jpeg_huff_decode: a code of at least `length` bits. One of no symbol is 0's.
    #[cold]
    fn long<const QUIET: bool>(
        &mut self,
        m: &mut Markers,
        t: &Table,
        mut length: u32,
    ) -> Read<u32> {
        let mut more = |bits: &mut Bits, n| {
            if QUIET {
                Ok(bits.bits(n))
            } else {
                bits.take::<false>(m, n)
            }
        };
        let mut code = more(self, length)?;
        while code > t.largest[length as usize] {
            code = code << 1 | more(self, 1)?;
            length += 1;
        }
        if length > 16 {
            m.corrupt += u32::from(!QUIET);
            return Ok(0);
        }
        Ok(t.symbols[(code + t.offset[length as usize]) as usize].into())
    }

    /// The restart a scan stands before, whatever is left of its interval.
    pub fn restart(&mut self, m: &mut Markers) -> Read<()> {
        m.discarded += self.left as usize / 8;
        self.left = 0;
        m.restart()?;
        if m.unread == 0 {
            self.insufficient = false;
        }
        Ok(())
    }

    /// A block of a sequential scan: `dc` is its component's last DC value. `QUIET` where the scan has no restarts and there are 512
    /// bytes and more left for each block of the MCU, which jdhuff.c's decode_mcu_fast decodes: it warns of no bad code, and it reads
    /// ahead otherwise, which tells where a file that is cut suspends. An MCU that `met` is set in is to be decoded again without.
    #[inline]
    pub fn block<const QUIET: bool>(
        &mut self,
        m: &mut Markers,
        tables: (&Table, &Table),
        dc: &mut i32,
        to: &mut Block,
    ) -> Read<()> {
        let n = self.symbol::<QUIET>(m, tables.0)?;
        *dc = dc.wrapping_add(extend(self.take::<QUIET>(m, n)?, n));
        to[0] = *dc as i16;
        let mut k = 1;
        while k < 64 {
            let of = self.symbol::<QUIET>(m, tables.1)?;
            let (zeroes, n) = (of >> 4, of & 15);
            if n != 0 {
                k += zeroes as usize;
                to[usize::from(NATURAL[k])] = extend(self.take::<QUIET>(m, n)?, n) as i16;
            } else if zeroes == 15 {
                k += 15;
            } else {
                break;
            }
            k += 1;
        }
        Ok(())
    }

    /// §H.1.2.2's difference of a sample.
    pub fn difference(&mut self, m: &mut Markers, t: &Table) -> Read<i32> {
        match self.symbol::<false>(m, t)? {
            16 => Ok(32768),
            n => Ok(extend(self.take::<false>(m, n)?, n)),
        }
    }
}

/// A progressive scan's band and the bits it brings.
#[derive(Clone, Copy)]
pub struct Band {
    pub first: usize,
    pub last: usize,
    pub low: u32,
}

impl Bits {
    /// §G.1.2.1's first scan of a DC coefficient.
    pub fn first_dc(
        &mut self,
        m: &mut Markers,
        t: &Table,
        low: u32,
        dc: &mut i32,
        to: &mut i16,
    ) -> Read<()> {
        let n = self.symbol::<false>(m, t)?;
        let step = extend(self.take::<false>(m, n)?, n);
        *dc = dc
            .checked_add(step)
            .ok_or(Stop::Failed("a DC coefficient past 32 bits"))?;
        *to = (*dc << low) as i16;
        Ok(())
    }

    pub fn refine_dc(&mut self, m: &mut Markers, low: u32, to: &mut i16) -> Read<()> {
        if self.take::<false>(m, 1)? != 0 {
            *to |= 1 << low;
        }
        Ok(())
    }

    /// §G.1.2.2's first scan of a band; `run` is how many blocks more have nothing in it.
    pub fn first_ac(
        &mut self,
        m: &mut Markers,
        t: &Table,
        band: Band,
        run: &mut u32,
        to: &mut Block,
    ) -> Read<()> {
        if *run > 0 {
            *run -= 1;
            return Ok(());
        }
        let mut k = band.first;
        while k <= band.last {
            let of = self.symbol::<false>(m, t)?;
            let (zeroes, n) = (of >> 4, of & 15);
            if n != 0 {
                k += zeroes as usize;
                let v = extend(self.take::<false>(m, n)?, n);
                to[usize::from(NATURAL[k])] = (v << band.low) as i16;
            } else if zeroes == 15 {
                k += 15;
            } else {
                *run = (1 << zeroes) - 1 + self.take::<false>(m, zeroes)? as u32;
                break;
            }
            k += 1;
        }
        Ok(())
    }

    /// §G.1.2.3's further scans of a band. A block the bytes end in keeps no coefficient this gave it.
    pub fn refine_ac(
        &mut self,
        m: &mut Markers,
        t: &Table,
        band: Band,
        run: &mut u32,
        to: &mut Block,
    ) -> Read<()> {
        let mut new = [0u8; 64];
        let mut made = 0;
        let mut ran = *run;
        let done = self.refined(m, t, band, &mut ran, to, |at| {
            new[made] = at;
            made += 1;
        });
        match done {
            Ok(()) => *run = ran,
            Err(_) => new[..made].iter().for_each(|at| to[usize::from(*at)] = 0),
        }
        done
    }

    fn refined(
        &mut self,
        m: &mut Markers,
        t: &Table,
        band: Band,
        run: &mut u32,
        to: &mut Block,
        mut new: impl FnMut(u8),
    ) -> Read<()> {
        let one = 1i16 << band.low;
        let refine = |bits: &mut Bits, m: &mut Markers, c: &mut i16| -> Read<()> {
            if bits.take::<false>(m, 1)? != 0 && *c & one == 0 {
                *c = c.wrapping_add(if *c >= 0 { one } else { -one });
            }
            Ok(())
        };
        let mut k = band.first;
        if *run == 0 {
            while k <= band.last {
                let of = self.symbol::<false>(m, t)?;
                let (mut zeroes, n) = (of >> 4, of & 15);
                let mut value = 0;
                if n != 0 {
                    if n != 1 {
                        m.corrupt += 1;
                    }
                    value = if self.take::<false>(m, 1)? != 0 {
                        one
                    } else {
                        -one
                    };
                } else if zeroes != 15 {
                    *run = (1 << zeroes) + self.take::<false>(m, zeroes)? as u32;
                    break;
                }
                while k <= band.last {
                    let c = &mut to[usize::from(NATURAL[k])];
                    if *c != 0 {
                        refine(self, m, c)?;
                    } else if zeroes == 0 {
                        break;
                    } else {
                        zeroes -= 1;
                    }
                    k += 1;
                }
                if value != 0 {
                    let at = NATURAL[k];
                    to[usize::from(at)] = value;
                    new(at);
                }
                k += 1;
            }
        }
        if *run > 0 {
            for at in &NATURAL[k.min(80)..(band.last + 1).max(k).min(80)] {
                let c = &mut to[usize::from(*at)];
                if *c != 0 {
                    refine(self, m, c)?;
                }
            }
            *run -= 1;
        }
        Ok(())
    }
}

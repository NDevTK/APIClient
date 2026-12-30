//! RFC 6716 §4.2.7.5 Normalized Line Spectral Frequency (LSF) and Linear Predictive Coding (LPC) Coefficients. All of it is bit by bit as the text says, as a filter
//! that is another one drifts from what the encoder heard.

use super::fixed::{fraction, inverse, rounds, times_word};
use super::tables as t;
use crate::opus::range::{Range, ilog};

/// The filters of narrow and medium sound have ten taps, those of wide sound sixteen.
pub const TAPS: usize = 16;
pub type Taps = [i16; TAPS];

struct Book {
    taps: usize,
    step: i32,
    first: &'static [[u8; 32]; 2],
    /// Of each of the first indices its vector, and which codes and weights each two have.
    vectors: &'static [&'static [u8]],
    which: &'static [&'static [u8]],
    codes: &'static [[u8; 9]; 8],
    predicts: &'static [&'static [u8]; 2],
    apart: &'static [i16],
}

const fn rows<const N: usize>(of: &'static [[u8; N]; 32]) -> [&'static [u8]; 32] {
    let mut all: [&'static [u8]; 32] = [&[]; 32];
    let mut at = 0;
    while at < 32 {
        all[at] = &of[at];
        at += 1;
    }
    all
}

static NARROW: Book = Book {
    taps: 10,
    step: 11796,
    first: &t::NARROW_LSF_FIRST,
    vectors: &const { rows(&t::NARROW_LSF) },
    which: &const { rows(&t::NARROW_LSF_WHICH) },
    codes: &t::NARROW_LSF_CODES,
    predicts: &[&t::NARROW_LSF_PREDICTS[0], &t::NARROW_LSF_PREDICTS[1]],
    apart: &t::NARROW_LSF_APART,
};
static WIDE: Book = Book {
    taps: 16,
    step: 9830,
    first: &t::WIDE_LSF_FIRST,
    vectors: &const { rows(&t::WIDE_LSF) },
    which: &const { rows(&t::WIDE_LSF_WHICH) },
    codes: &t::WIDE_LSF_CODES,
    predicts: &[&t::WIDE_LSF_PREDICTS[0], &t::WIDE_LSF_PREDICTS[1]],
    apart: &t::WIDE_LSF_APART,
};

fn book(is_wide: bool) -> &'static Book {
    if is_wide { &WIDE } else { &NARROW }
}

/// What a frame has of them: the first index and the others.
pub struct Indices(usize, [i8; TAPS]);

/// §4.2.7.5.1 and §4.2.7.5.2
pub fn read(range: &mut Range<'_>, is_wide: bool, is_voiced: bool) -> Indices {
    let book = book(is_wide);
    let first = range.symbol(&book.first[usize::from(is_voiced)], 8);
    let mut all = [0i8; TAPS];
    for (at, own) in all[..book.taps].iter_mut().enumerate() {
        let which = book.which[first][at / 2] >> (4 * (at % 2));
        let mut index = range.symbol(&book.codes[usize::from(which >> 1 & 7)], 8) as i8;
        if index == 0 {
            index -= range.symbol(&t::LSF_MORE, 8) as i8;
        } else if index == 8 {
            index += range.symbol(&t::LSF_MORE, 8) as i8;
        }
        *own = index - 4;
    }
    Indices(first, all)
}

/// §4.2.7.5.3 Reconstructing the Normalized LSF Coefficients
pub fn frequencies(indices: &Indices, is_wide: bool) -> Taps {
    let book = book(is_wide);
    let Indices(first, indices) = indices;
    let vector = book.vectors[*first];
    let mut residual = 0;
    let mut all = [0; TAPS];
    for at in (0..book.taps).rev() {
        let predicted = match at + 1 < book.taps {
            true => {
                let which = book.which[*first][at / 2] >> (4 * (at % 2)) & 1;
                (residual * i32::from(book.predicts[usize::from(which)][at])) >> 8
            }
            false => 0,
        };
        let index = i32::from(indices[at]);
        residual = predicted + ((((index << 10) - index.signum() * 102) * book.step) >> 16);
        let side = |at: Option<usize>, end: i32| {
            at.and_then(|at| vector.get(at))
                .map_or(end, |of| i32::from(*of))
        };
        let own = i32::from(vector[at]);
        let [below, above] = [side(at.checked_sub(1), 0), side(Some(at + 1), 256)];
        let square = ((1024 / (own - below) + 1024 / (above - own)) << 16) as u32;
        let wide = ilog(square);
        let part = (square >> (wide - 8)) as i32 & 127;
        let root = (if wide & 1 == 1 { 32768 } else { 46214 }) >> ((32 - wide) >> 1);
        let weight = root + ((213 * part * root) >> 16);
        all[at] = ((own << 7) + (residual << 14) / weight).clamp(0, 32767) as i16;
    }
    stabilizes(&mut all[..book.taps], book.apart);
    all
}

/// §4.2.7.5.4 Normalized LSF Stabilization
fn stabilizes(all: &mut [i16], apart: &[i16]) {
    let count = all.len();
    let apart = |at: usize| i32::from(apart[at]);
    for _ in 0..20 {
        let space = |at: usize| {
            let below = at.checked_sub(1).map_or(0, |at| i32::from(all[at]));
            let own = all.get(at).map_or(32768, |of| i32::from(*of));
            own - below - apart(at)
        };
        let least = (0..=count)
            .min_by_key(|at| space(*at))
            .expect("there are some");
        if space(least) >= 0 {
            return;
        }
        if least == 0 {
            all[0] = apart(0) as i16;
        } else if least == count {
            all[count - 1] = (32768 - apart(count)) as i16;
        } else {
            let half = apart(least) >> 1;
            let low = half + (0..least).map(apart).sum::<i32>();
            let high = 32768 - half - (least + 1..=count).map(apart).sum::<i32>();
            let sum = i32::from(all[least - 1]) + i32::from(all[least]);
            let middle = ((sum + 1) >> 1).clamp(low, high);
            all[least - 1] = (middle - half) as i16;
            all[least] = (i32::from(all[least - 1]) + apart(least)) as i16;
        }
    }
    all.sort_unstable();
    let mut last = 0;
    for (at, own) in all.iter_mut().enumerate() {
        last = i32::from(*own).max(last + apart(at)).min(32767);
        *own = last as i16;
    }
    let mut next = 32768;
    for (at, own) in all.iter_mut().enumerate().rev() {
        next = i32::from(*own).min(next - apart(at + 1));
        *own = next as i16;
    }
}

/// §4.2.7.5.6 Converting Normalized LSFs to LPC Coefficients
pub fn filter(frequencies: &Taps, is_wide: bool) -> Taps {
    const WIDE: [usize; 16] = [0, 15, 8, 7, 4, 11, 12, 3, 2, 13, 10, 5, 6, 9, 14, 1];
    const NARROW: [usize; 10] = [0, 9, 6, 3, 4, 5, 8, 1, 2, 7];
    let order: &[usize] = if is_wide { &WIDE } else { &NARROW };
    let (count, half) = (order.len(), order.len() / 2);
    let mut cosines = [0i32; TAPS];
    for (own, to) in frequencies.iter().zip(order) {
        let (at, part) = ((own >> 8) as usize, i32::from(own & 255));
        let [this, next] = [at, at + 1].map(|at| i32::from(t::COSINES[at]));
        // The table has them doubled, as each is here.
        cosines[*to] = (this * 256 + (next - this) * part + 8) >> 4;
    }
    let product = |from: usize| {
        let mut all = [0i32; TAPS / 2 + 1];
        (all[0], all[1]) = (1 << 16, -cosines[from]);
        for at in 1..half {
            let by = cosines[2 * at + from];
            let times = |of: i32| rounds(i64::from(by) * i64::from(of), 16) as i32;
            all[at + 1] = all[at - 1].wrapping_mul(2).wrapping_sub(times(all[at]));
            for place in (2..=at).rev() {
                let more = all[place - 2].wrapping_sub(times(all[place - 1]));
                all[place] = all[place].wrapping_add(more);
            }
            all[1] = all[1].wrapping_sub(by);
        }
        all
    };
    let [even, odd] = [product(0), product(1)];
    let mut own = [0i32; TAPS];
    for at in 0..half {
        let sum = even[at + 1].wrapping_add(even[at]);
        let less = odd[at + 1].wrapping_sub(odd[at]);
        own[at] = less.wrapping_add(sum).wrapping_neg();
        own[count - at - 1] = less.wrapping_sub(sum);
    }
    limited(&mut own[..count])
}

/// The bandwidth expansion of §4.2.7.5.7.
fn widens(all: &mut [i32], mut by: i32) {
    let less = by - 65536;
    for own in all {
        *own = fraction(by, *own);
        by += rounds(i64::from(by) * i64::from(less), 16) as i32;
    }
}

fn shortened(all: &[i32]) -> Taps {
    let mut taps = [0; TAPS];
    for (to, own) in taps.iter_mut().zip(all) {
        *to = rounds((*own).into(), 5) as i16;
    }
    taps
}

/// §4.2.7.5.7 Limiting the Range of the LPC Coefficients, and §4.2.7.5.8 Limiting the Prediction Gain of the LPC Filter
fn limited(all: &mut [i32]) -> Taps {
    let mut is_in = false;
    for _ in 0..10 {
        let size = |at: &usize| (all[*at].unsigned_abs(), usize::MAX - at);
        let most = (0..all.len()).max_by_key(size).expect("there are some");
        let size = rounds(i64::from(all[most].unsigned_abs()), 5).min(163_838) as i32;
        if size <= 32767 {
            is_in = true;
            break;
        }
        let by = 65470 - ((size - 32767) << 14) / ((size * (most as i32 + 1)) >> 2);
        widens(all, by);
    }
    if !is_in {
        for own in all.iter_mut() {
            *own = (rounds((*own).into(), 5).clamp(-32768, 32767) as i32) << 5;
        }
    }
    let mut taps = shortened(all);
    for round in 0..16 {
        if is_stable(&taps[..all.len()]) {
            break;
        }
        widens(all, 65536 - (2 << round));
        taps = shortened(all);
    }
    taps
}

fn is_stable(taps: &[i16]) -> bool {
    if taps.iter().map(|of| i32::from(*of)).sum::<i32>() >= 4096 {
        return false;
    }
    let mut row = [0i32; TAPS];
    for (to, own) in row.iter_mut().zip(taps) {
        *to = i32::from(*own) << 12;
    }
    let high = |a: i32, b: i32| ((i64::from(a) * i64::from(b)) >> 32) as i32;
    let mut gain = 1 << 30;
    for at in (0..taps.len()).rev() {
        if row[at].unsigned_abs() > 16_773_022 {
            return false;
        }
        let reflects = -(row[at] << 7);
        let rest = (1 << 30) - high(reflects, reflects);
        gain = high(gain, rest) << 2;
        if at > 0 {
            let wide = ilog(rest as u32);
            let by = inverse(rest, wide as i32 + 30);
            let last = row;
            for place in 0..at {
                let less = rounds(i64::from(last[at - place - 1]) * i64::from(reflects), 31);
                let own = last[place].saturating_sub(less as i32);
                let own = rounds(i64::from(own) * i64::from(by), wide);
                // RFC 8251 §6: one that is larger is of no stable filter.
                let Ok(own) = i32::try_from(own) else {
                    return false;
                };
                row[place] = own;
            }
        }
    }
    gain >= 107_374
}

/// §4.2.7.5.5 Normalized LSF Interpolation, by so many fourths.
pub fn between(last: &Taps, next: &Taps, by: i32) -> Taps {
    std::array::from_fn(|at| {
        let [last, next] = [last[at], next[at]].map(i32::from);
        (last + ((by * (next - last)) >> 2)) as i16
    })
}

/// What the filter makes of a sound, at each place without its first taps, less that sound itself: the residual (§4.2.7.9.1).
pub fn residual(taps: &[i16], sound: &[i16], to: &mut [i32]) {
    debug_assert_eq!(sound.len(), to.len(), "a place for each sample");
    for at in taps.len()..sound.len() {
        let before = sound[at - taps.len()..at].iter().rev();
        let sum = taps.iter().zip(before).fold(0i32, |all, (tap, of)| {
            all.wrapping_add(i32::from(*tap) * i32::from(*of))
        });
        let own = (i32::from(sound[at]) << 12).wrapping_sub(sum);
        to[at] = rounds(own.into(), 12).clamp(-32768, 32767) as i32;
    }
}

/// The sound of a residual, by those samples of it before, which `sound` begins with.
pub fn sounds(taps: &[i16], residual: &[i32], sound: &mut [i32]) {
    let first = sound.len() - residual.len();
    for (at, own) in (first..).zip(residual) {
        let before = sound[at - taps.len()..at].iter().rev();
        let start = taps.len() as i32 / 2;
        let sum = taps.iter().zip(before).fold(start, |all, (tap, of)| {
            all.wrapping_add(times_word(*of, *tap))
        });
        sound[at] = own.wrapping_add(sum.wrapping_shl(4));
    }
}

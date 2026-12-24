//! §A.3.3 "FDCT and IDCT": the inverse transform of a block, as the AVX2 and SSE2 code of libjpeg-turbo's accurate integer method
//! (simd/x86_64/jidctint-avx2.asm) computes it, which is what Chrome runs. It is the C code's (jidctint.c) but where a damaged file's
//! coefficients go past 16 bits: products and four sums wrap there, and the samples saturate.

const CONST_BITS: u32 = 13;
const PASS1_BITS: u32 = 2;

/// Eight columns' values of one row.
type Row = [i16; 8];

const fn fix(v: f64) -> i32 {
    (v * (1 << CONST_BITS) as f64 + 0.5) as i32
}

const F_0_298: i32 = fix(0.298631336);
const F_0_390: i32 = fix(0.390180644);
const F_0_541: i32 = fix(0.541196100);
const F_0_765: i32 = fix(0.765366865);
const F_0_899: i32 = fix(0.899976223);
const F_1_175: i32 = fix(1.175875602);
const F_1_501: i32 = fix(1.501321110);
const F_1_847: i32 = fix(1.847759065);
const F_1_961: i32 = fix(1.961570560);
const F_2_053: i32 = fix(2.053119869);
const F_2_562: i32 = fix(2.562915447);
const F_3_072: i32 = fix(3.072711026);

/// `a` of `x` and `b` of `y`: constants of 16 bits, which one instruction multiplies and adds.
#[inline(always)]
fn both(x: i16, a: i32, y: i16, b: i32) -> i32 {
    i32::from(x) * a + i32::from(y) * b
}

/// The transform of eight columns, their values scaled down by `DOWN` bits at the end. One loop, for the compiler to do the columns
/// at once.
#[inline(always)]
fn pass<const DOWN: u32>(v: &[Row; 8]) -> [Row; 8] {
    let mut out = [[0i32; 8]; 8];
    for i in 0..8 {
        /* The even part. */
        let t2 = both(v[2][i], F_0_541 + F_0_765, v[6][i], F_0_541);
        let t3 = both(v[2][i], F_0_541, v[6][i], F_0_541 - F_1_847);
        let t0 = i32::from(v[0][i].wrapping_add(v[4][i])) << CONST_BITS;
        let t1 = i32::from(v[0][i].wrapping_sub(v[4][i])) << CONST_BITS;
        let even = [
            t0.wrapping_add(t2),
            t1.wrapping_add(t3),
            t1.wrapping_sub(t3),
            t0.wrapping_sub(t2),
        ];
        /* The odd part. */
        let z3 = v[7][i].wrapping_add(v[3][i]);
        let z4 = v[5][i].wrapping_add(v[1][i]);
        let y3 = both(z3, F_1_175 - F_1_961, z4, F_1_175);
        let y4 = both(z3, F_1_175, z4, F_1_175 - F_0_390);
        let odd = [
            both(v[7][i], -F_0_899, v[1][i], F_1_501 - F_0_899).wrapping_add(y4),
            both(v[5][i], -F_2_562, v[3][i], F_3_072 - F_2_562).wrapping_add(y3),
            both(v[5][i], F_2_053 - F_2_562, v[3][i], -F_2_562).wrapping_add(y4),
            both(v[7][i], F_0_298 - F_0_899, v[1][i], -F_0_899).wrapping_add(y3),
        ];
        let scaled = |v: i32| v.wrapping_add(1 << (DOWN - 1)) >> DOWN;
        out[0][i] = scaled(even[0].wrapping_add(odd[0]));
        out[7][i] = scaled(even[0].wrapping_sub(odd[0]));
        out[1][i] = scaled(even[1].wrapping_add(odd[1]));
        out[6][i] = scaled(even[1].wrapping_sub(odd[1]));
        out[2][i] = scaled(even[2].wrapping_add(odd[2]));
        out[5][i] = scaled(even[2].wrapping_sub(odd[2]));
        out[3][i] = scaled(even[3].wrapping_add(odd[3]));
        out[4][i] = scaled(even[3].wrapping_sub(odd[3]));
    }
    let mut saturated = [[0; 8]; 8];
    for (to, v) in saturated
        .as_flattened_mut()
        .iter_mut()
        .zip(out.as_flattened())
    {
        *to = (*v).clamp(-32768, 32767) as i16;
    }
    saturated
}

/// The first and the last halves of two rows, their values by turns.
#[inline(always)]
fn by_turns(a: Row, b: Row) -> [Row; 2] {
    [
        [a[0], b[0], a[1], b[1], a[2], b[2], a[3], b[3]],
        [a[4], b[4], a[5], b[5], a[6], b[6], a[7], b[7]],
    ]
}

#[inline(always)]
fn transposed(mut v: [Row; 8]) -> [Row; 8] {
    for _ in 0..3 {
        let [a, b] = by_turns(v[0], v[4]);
        let [c, d] = by_turns(v[1], v[5]);
        let [e, f] = by_turns(v[2], v[6]);
        let [g, h] = by_turns(v[3], v[7]);
        v = [a, b, c, d, e, f, g, h];
    }
    v
}

/// The block's samples into `to`, whose rows are `stride` apart.
pub fn block(coefficients: &[i16; 64], quant: &[u16; 64], to: &mut [u8], stride: usize) {
    let mut whole = [0; 64];
    for (whole, (c, q)) in whole.iter_mut().zip(coefficients.iter().zip(quant)) {
        *whole = c.wrapping_mul(*q as i16);
    }
    let rows: &[Row; 8] = whole.as_chunks::<8>().0.try_into().expect("eight rows");
    let any = |of: &[i16]| of.iter().fold(0, |all, c| all | c) != 0;
    let columns = if any(&coefficients[8..]) {
        pass::<{ CONST_BITS - PASS1_BITS }>(rows)
    } else {
        /* Rows of one value are not scaled down, and so do not saturate. */
        let row = rows[0].map(|c| c.wrapping_mul(1 << PASS1_BITS));
        if !any(&coefficients[1..8]) {
            let all =
                sample(((i32::from(row[0]) + (1 << (PASS1_BITS + 2))) >> (PASS1_BITS + 3)) as i16);
            to.chunks_mut(stride)
                .take(8)
                .for_each(|to| to[..8].fill(all));
            return;
        }
        [row; 8]
    };
    let samples = transposed(pass::<{ CONST_BITS + PASS1_BITS + 3 }>(&transposed(
        columns,
    )));
    let mut bytes = [[0; 8]; 8];
    for (to, v) in bytes
        .as_flattened_mut()
        .iter_mut()
        .zip(samples.as_flattened())
    {
        *to = sample(*v);
    }
    for (to, row) in to.chunks_mut(stride).zip(&bytes) {
        to[..8].copy_from_slice(row);
    }
}

#[inline(always)]
fn sample(v: i16) -> u8 {
    (v.clamp(-128, 127) + 128) as u8
}

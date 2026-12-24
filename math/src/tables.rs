//! Numbers that no double holds, as `constant` takes them. The tests below make each of them again.

use crate::real::{Constant, constant};

/// The bits of 2 / pi behind the point, from the first on.
pub const TWO_OVER_PI: [u64; 22] = [
    0xa2f9836e4e441529,
    0xfc2757d1f534ddc0,
    0xdb6295993c439041,
    0xfe5163abdebbc561,
    0xb7246e3a424dd2e0,
    0x06492eea09d1921c,
    0xfe1deb1cb129a73e,
    0xe88235f52ebb4484,
    0xe99c7026b45f7e41,
    0x3991d639835339f4,
    0x9c845f8bbdf9283b,
    0x1ff897ffde05980f,
    0xef2f118b5a0a6d1f,
    0x6d367ecf27cb09b7,
    0x4f463f669e5fea2d,
    0x7527bac7ebe5f17b,
    0x3d0739f78a5292ea,
    0x6bfb5fb11f8d5d08,
    0x56033046fc7b6bab,
    0xf0cfbc209af4361d,
    0xa9e391615ee61b08,
    0x6599855f14a06840,
];

pub const HALF_PI: Constant = constant(
    1,
    [0x29024e088a67cc74, 0xc4c6628b80dc1cd1, 0xc90fdaa22168c234],
);
pub const PI: Constant = constant(
    2,
    [0x29024e088a67cc74, 0xc4c6628b80dc1cd1, 0xc90fdaa22168c234],
);
pub const LN_2: Constant = constant(
    0,
    [0x40f343267298b62d, 0xc9e3b39803f2f6af, 0xb17217f7d1cf79ab],
);
pub const ONE_OVER_LN_2: Constant = constant(
    1,
    [0xeb577aa8dd695a58, 0xbe87fed0691d3e88, 0xb8aa3b295c17f0bb],
);
pub const ONE_OVER_LN_10: Constant = constant(
    -1,
    [0x3ee3460245c9a202, 0x355baaafad33dc32, 0xde5bd8a937287195],
);

/// 1 / n! by n.
pub const INVERSE_FACTORIALS: [Constant; 46] = [
    constant(
        1,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        1,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        0,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        -2,
        [0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa],
    ),
    constant(
        -4,
        [0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa],
    ),
    constant(
        -6,
        [0x8888888888888888, 0x8888888888888888, 0x8888888888888888],
    ),
    constant(
        -9,
        [0x0b60b60b60b60b60, 0x60b60b60b60b60b6, 0xb60b60b60b60b60b],
    ),
    constant(
        -12,
        [0x0d00d00d00d00d00, 0x00d00d00d00d00d0, 0xd00d00d00d00d00d],
    ),
    constant(
        -15,
        [0x0d00d00d00d00d00, 0x00d00d00d00d00d0, 0xd00d00d00d00d00d],
    ),
    constant(
        -18,
        [0xd2ab6399c7d560e4, 0x560e4472800b8ef1, 0xb8ef1d2ab6399c7d],
    ),
    constant(
        -21,
        [0x0eef82e16caab3e9, 0x780b69f5333c725b, 0x93f27dbbc4fae397],
    ),
    constant(
        -25,
        [0x15b9788db55562c8, 0x3a3f25c1bee38f10, 0xd7322b3faa271c7f],
    ),
    constant(
        -28,
        [0x0e7ba5b3ce38ec85, 0x26d4c3d67f425f60, 0x8f76c77fc6c4bdaa],
    ),
    constant(
        -32,
        [0x9babdfa238e39942, 0x1c198e91d7b4269d, 0xb092309d43684be5],
    ),
    constant(
        -36,
        [0x68c46d4baebaf84b, 0xd6f8a2efd1f27546, 0xc9cba54603e4e905],
    ),
    constant(
        -40,
        [0x5eaf6383ed943c0c, 0xc32b58774657f48f, 0xd73f9f399dc0f88e],
    ),
    constant(
        -44,
        [0x5eaf6383ed943c0c, 0xc32b58774657f48f, 0xd73f9f399dc0f88e],
    ),
    constant(
        -48,
        [0xa468d621d08b83cf, 0x3028cbbb8d7ff53b, 0xca963b81856a5359],
    ),
    constant(
        -52,
        [0x3ccef73a807c0362, 0x8024435161554bc3, 0xb413c31dcbecbbdd],
    ),
    constant(
        -56,
        [0x5ba0d03143c6bf7b, 0x50f61dbdcb3a5abf, 0x97a4da340a0ab926],
    ),
    constant(
        -61,
        [0xf9014d1b9fa46592, 0x4e5695fc785d5dfe, 0xf2a15d201011283d],
    ),
    constant(
        -65,
        [0x43d03abfb695a2b8, 0x78a37e77372290c2, 0xb8dc77b6e7ab8c5f],
    ),
    constant(
        -69,
        [0xd43a59459c0fbc29, 0x86485bf99c763abb, 0x8671cb6dbfc294a2],
    ),
    constant(
        -74,
        [0xb7f82329322c272e, 0xdc3826ebfb13cc26, 0xbb0da098b1c0cecb],
    ),
    constant(
        -79,
        [0x9ff58436ed90343d, 0x25a033e54ec51033, 0xf96780cb97abbe65],
    ),
    constant(
        -83,
        [0xfff94a60980a5edf, 0x22520cbbb7885c49, 0x9f9e66e8b2fd46a7],
    ),
    constant(
        -88,
        [0xb132d1b1f63425ff, 0x790285d3580a4a33, 0xc4742fe35272cd1c],
    ),
    constant(
        -93,
        [0x3a4f316a9f0e65ed, 0x4d0c78aea13b9a50, 0xe8d58e16e6751905],
    ),
    constant(
        -97,
        [0x6a7665617f75f119, 0xe2e28e1aa546a152, 0x850c5131a842e9b9],
    ),
    constant(
        -102,
        [0x37aec824f693cc3f, 0xf1873bb378948eb3, 0x92cfcc5a1ac56bd5],
    ),
    constant(
        -107,
        [0xc3eda2498f8c9599, 0x56f6a614c4e2ba58, 0x9c9962823eb07306],
    ),
    constant(
        -112,
        [0xb1796db749db7122, 0x0f7237d35fe1c89d, 0xa1a6973c1fade217],
    ),
    constant(
        -117,
        [0xb1796db749db7122, 0x0f7237d35fe1c89d, 0xa1a6973c1fade217],
    ),
    constant(
        -122,
        [0x6e092492b439a402, 0xc166ffd4ba113ea8, 0x9cc092a6e86a8da9],
    ),
    constant(
        -127,
        [0x2b53e62fb8aeb87a, 0xc515a57ceb5b8644, 0x9388118e07ebd09f],
    ),
    constant(
        -132,
        [0xed1981ffbecba15a, 0x9e3fad3f0311d9d7, 0x86e2ce38b6c8f941],
    ),
    constant(
        -138,
        [0x1749caaa36bf57bc, 0x35c6895393adf50e, 0xefcc194861654958],
    ),
    constant(
        -143,
        [0x5954939a2182e418, 0x3c58ae1ec4e979fe, 0xcf6468e4a742d7a6],
    ),
    constant(
        -148,
        [0x1554b230f3cc8a2f, 0x9e9b85276273c50c, 0xaea565ce061d5748],
    ),
    constant(
        -153,
        [0x81178ba4e24bee1a, 0x8223b575a61d5979, 0x8f4ca24d25d66f00],
    ),
    constant(
        -159,
        [0x9b58df6e36dfe35d, 0xd0392255d6955bf5, 0xe5476a1509571800],
    ),
    constant(
        -164,
        [0xd0a9443d0b9c02a0, 0x12e7e8d8d96e5442, 0xb2f30e1ce812063f],
    ),
    constant(
        -169,
        [0x0cb1ba162139e99e, 0x26c912ee5c84d27c, 0x8857a93a986f41b6],
    ),
    constant(
        -175,
        [0x0cf0b5b5c64a49da, 0x5d72b6f79b901b83, 0xcaeda292bf28916e],
    ),
    constant(
        -180,
        [0x7dc6559b78f035b5, 0xcf993f3fb6f47119, 0x93958d81ff63527e],
    ),
    constant(
        -186,
        [0xa1d01ebafba546b2, 0x162f48e32655f62f, 0xd1e5c39110323c70],
    ),
];

/// 1 / n by n, and nothing for 0.
pub const INVERSES: [Constant; 31] = [
    constant(0, [0; 3]),
    constant(
        1,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        0,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        -1,
        [0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa],
    ),
    constant(
        -1,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        -2,
        [0xcccccccccccccccc, 0xcccccccccccccccc, 0xcccccccccccccccc],
    ),
    constant(
        -2,
        [0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa],
    ),
    constant(
        -2,
        [0x4924924924924924, 0x2492492492492492, 0x9249249249249249],
    ),
    constant(
        -2,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        -3,
        [0x8e38e38e38e38e38, 0x38e38e38e38e38e3, 0xe38e38e38e38e38e],
    ),
    constant(
        -3,
        [0xcccccccccccccccc, 0xcccccccccccccccc, 0xcccccccccccccccc],
    ),
    constant(
        -3,
        [0x2e8ba2e8ba2e8ba2, 0xa2e8ba2e8ba2e8ba, 0xba2e8ba2e8ba2e8b],
    ),
    constant(
        -3,
        [0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa],
    ),
    constant(
        -3,
        [0x89d89d89d89d89d8, 0xd89d89d89d89d89d, 0x9d89d89d89d89d89],
    ),
    constant(
        -3,
        [0x4924924924924924, 0x2492492492492492, 0x9249249249249249],
    ),
    constant(
        -3,
        [0x8888888888888888, 0x8888888888888888, 0x8888888888888888],
    ),
    constant(
        -3,
        [0x0000000000000000, 0x0000000000000000, 0x8000000000000000],
    ),
    constant(
        -4,
        [0xf0f0f0f0f0f0f0f0, 0xf0f0f0f0f0f0f0f0, 0xf0f0f0f0f0f0f0f0],
    ),
    constant(
        -4,
        [0x8e38e38e38e38e38, 0x38e38e38e38e38e3, 0xe38e38e38e38e38e],
    ),
    constant(
        -4,
        [0x5e50d79435e50d79, 0x50d79435e50d7943, 0xd79435e50d79435e],
    ),
    constant(
        -4,
        [0xcccccccccccccccc, 0xcccccccccccccccc, 0xcccccccccccccccc],
    ),
    constant(
        -4,
        [0x0c30c30c30c30c30, 0x30c30c30c30c30c3, 0xc30c30c30c30c30c],
    ),
    constant(
        -4,
        [0x2e8ba2e8ba2e8ba2, 0xa2e8ba2e8ba2e8ba, 0xba2e8ba2e8ba2e8b],
    ),
    constant(
        -4,
        [0x0b21642c8590b216, 0x2c8590b21642c859, 0xb21642c8590b2164],
    ),
    constant(
        -4,
        [0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa, 0xaaaaaaaaaaaaaaaa],
    ),
    constant(
        -4,
        [0xd70a3d70a3d70a3d, 0x3d70a3d70a3d70a3, 0xa3d70a3d70a3d70a],
    ),
    constant(
        -4,
        [0x89d89d89d89d89d8, 0xd89d89d89d89d89d, 0x9d89d89d89d89d89],
    ),
    constant(
        -4,
        [0x5ed097b425ed097b, 0xd097b425ed097b42, 0x97b425ed097b425e],
    ),
    constant(
        -4,
        [0x4924924924924924, 0x2492492492492492, 0x9249249249249249],
    ),
    constant(
        -4,
        [0xcb08d3dcb08d3dcb, 0x3dcb08d3dcb08d3d, 0x8d3dcb08d3dcb08d],
    ),
    constant(
        -4,
        [0x8888888888888888, 0x8888888888888888, 0x8888888888888888],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real::{Real, Wide};

    /// But for the last bits, in which the operations err.
    fn check(name: &str, found: Wide, expected: Wide) {
        let off = ((found - expected) / expected).lead().abs();
        assert!(off < crate::power_of_two(-186), "{name} is off by {off}");
    }

    /// The hyperbolic or the circular arc tangent of 1 / n.
    fn arc(n: f64, is_circular: bool) -> Wide {
        let by = Wide::of(1.0) / Wide::of(n);
        let (mut power, mut sum) = (by, by);
        for k in 1..130 {
            power = power * by * by;
            let term = power / Wide::of(f64::from(2 * k + 1));
            sum = if is_circular && k % 2 == 1 {
                sum - term
            } else {
                sum + term
            };
        }
        sum
    }

    #[test]
    fn numbers_are_what_their_series_say() {
        let of = |c: &Constant| Wide::constant(c);
        // Machin's formula.
        let pi = (arc(5.0, true).scaled(2) - arc(239.0, true)).scaled(2);
        check("pi", of(&PI), pi);
        check("pi / 2", of(&HALF_PI), pi.scaled(-1));
        let two = arc(3.0, false).scaled(1);
        let ten = two * Wide::of(3.0) + arc(9.0, false).scaled(1);
        check("ln 2", of(&LN_2), two);
        check("1 / ln 2", of(&ONE_OVER_LN_2), Wide::of(1.0) / two);
        check("1 / ln 10", of(&ONE_OVER_LN_10), Wide::of(1.0) / ten);
        let [a, b, c] = [2, 1, 0].map(|i| TWO_OVER_PI[i]);
        check(
            "2 / pi",
            Wide::of_bits(false, 0, [a, b, c]),
            Wide::of(2.0) / pi,
        );
        let mut factorial = Wide::of(1.0);
        for (n, inverse) in INVERSE_FACTORIALS.iter().enumerate() {
            factorial = factorial * Wide::of(n.max(1) as f64);
            check("1 / n!", of(inverse) * factorial, Wide::of(1.0));
        }
        for (n, inverse) in INVERSES.iter().enumerate().skip(1) {
            check("1 / n", of(inverse) * Wide::of(n as f64), Wide::of(1.0));
        }
    }
}

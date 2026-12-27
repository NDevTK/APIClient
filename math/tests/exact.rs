//! Powers whose true value whole numbers or the reading of a decimal numeral give, many of them half way between two doubles.

#[test]
fn powers_of_ten_are_what_their_numerals_say() {
    for n in -345..=310 {
        let expected: f64 = format!("1e{n}").parse().expect("a numeral");
        assert_eq!(math::pow(10.0, n.into()), expected, "10^{n}");
    }
}

#[test]
fn powers_of_whole_numbers_are_rounded_once() {
    let mut n = 3_u64;
    while n < 1 << 40 {
        let mut power = u128::from(n);
        for by in 2.. {
            let Some(next) = power.checked_mul(n.into()) else {
                break;
            };
            power = next;
            assert_eq!(math::pow(n as f64, by.into()), power as f64, "{n}^{by}");
            // Of a square by halves, which is the same number.
            if n < 1 << 26 {
                let half = f64::from(by) / 2.0;
                assert_eq!(
                    math::pow((n * n) as f64, half),
                    power as f64,
                    "{n}^2^{half}"
                );
            }
        }
        n += n / 512 + 2 - (n & 1);
    }
}

//! Every year of every calendar is the one that Chrome has.

use renderer_locale::calendar::Calendar;

#[test]
fn every_year_is_the_one_that_chrome_has() {
    let expected = include_str!("years.txt").lines().skip(1);
    for line in expected {
        let mut parts = line.split(' ');
        let mut next = || parts.next().expect("four parts");
        let of = Calendar::of(next()).expect("a calendar");
        let mut number = || next().parse::<i64>().expect("a number");
        let (from, to, wanted) = (number(), number(), number());
        let mut sum = 0x811C_9DC5_u32;
        for number in from..=to {
            let year = of.year(number);
            let lengths = (1..=year.months()).map(|month| year.length(month) as u8);
            let first = (year.first as i32).to_le_bytes();
            for byte in first.into_iter().chain([year.leap]).chain(lengths) {
                sum = (sum ^ u32::from(byte)).wrapping_mul(0x0100_0193);
            }
            assert_eq!(of.year_of(year.first), (number, year), "{line}");
            let last = year.first + i64::from(year.days()) - 1;
            assert_eq!(of.year_of(last).0, number, "{line}");
        }
        assert_eq!(i64::from(sum), wanted, "{line}");
    }
}

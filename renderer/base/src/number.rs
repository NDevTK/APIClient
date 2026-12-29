//! Text to number and back, in one place for every language that writes one. A numeral is taken digit by digit and keeps
//! what decides its value and no more, so who reads one of a megabyte may rest at any digit.

use math::power_of_two;

/// The digits of a decimal numeral that can decide its double, 767 for the longest halfway case, and one more that says
/// whether anything stood behind them.
const DECISIVE: usize = 768;

/// A decimal numeral while it is read.
#[derive(Clone, Debug, Default)]
pub struct Decimal {
    /// From the first digit that is not zero.
    digits: Vec<u8>,
    /// Whether a digit past the decisive ones is not zero.
    more: bool,
    /// The power of ten the last of `digits` counts.
    scale: i64,
    behind_point: bool,
}

impl Decimal {
    pub fn digit(&mut self, digit: u32) {
        let digit = u8::try_from(digit).expect("a decimal digit");
        debug_assert!(digit < 10, "a decimal digit is below ten");
        if self.digits.is_empty() && digit == 0 {
            self.scale -= i64::from(self.behind_point);
        } else if self.digits.len() < DECISIVE {
            self.digits.push(b'0' + digit);
            self.scale -= i64::from(self.behind_point);
        } else {
            self.more |= digit != 0;
            self.scale += i64::from(!self.behind_point);
        }
    }

    /// The digits from here on stand behind the point.
    pub fn point(&mut self) {
        debug_assert!(!self.behind_point, "a numeral has one point");
        self.behind_point = true;
    }

    /// `value` where the digits and the power are doubles themselves, whose product or quotient is rounded once.
    fn small(&self, exponent: i64) -> Option<f64> {
        const POWERS: [f64; 23] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
            1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
        ];
        if self.more || self.digits.len() > 15 {
            return None;
        }
        let whole = self
            .digits
            .iter()
            .fold(0_u64, |whole, digit| whole * 10 + u64::from(digit - b'0'));
        let scale = self.scale.checked_add(exponent)?;
        let power = *POWERS.get(usize::try_from(scale.unsigned_abs()).ok()?)?;
        Some(if scale < 0 {
            whole as f64 / power
        } else {
            whole as f64 * power
        })
    }

    /// The double nearest to the numeral times ten to the power `exponent`, the even one of two.
    pub fn value(&self, exponent: i64) -> f64 {
        if self.digits.is_empty() {
            return 0.0;
        }
        if let Some(near) = self.small(exponent) {
            return near;
        }
        let mut text = String::with_capacity(DECISIVE + 24);
        text.push_str(std::str::from_utf8(&self.digits).expect("decimal digits"));
        let mut scale = self.scale;
        if self.more {
            // Above the digits kept and below the next numeral of that length, as the whole one is.
            text.push('1');
            scale -= 1;
        }
        // No double is reached from so far: past it every numeral is infinite or zero.
        let exponent = scale.saturating_add(exponent).clamp(-100_000, 100_000);
        text.push_str(&format!("e{exponent}"));
        text.parse().expect("digits and an exponent are a numeral")
    }
}

/// An exponent while it is read: past any double's it stays where it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Exponent {
    size: i64,
    pub negative: bool,
}

impl Exponent {
    pub fn digit(&mut self, digit: u32) {
        self.size = (self.size * 10 + i64::from(digit)).min(i64::MAX / 100);
    }

    pub fn value(self) -> i64 {
        if self.negative { -self.size } else { self.size }
    }
}

/// A numeral in a radix that is a power of two while it is read.
#[derive(Clone, Copy, Debug)]
pub struct Binary {
    bits_each: u32,
    /// The first 64 bits from the first that is set.
    bits: u64,
    /// The power of two the last of them counts.
    scale: i64,
    more: bool,
}

impl Binary {
    pub fn new(radix: u32) -> Binary {
        assert!(
            radix.is_power_of_two() && radix > 1,
            "a radix of {radix} has no whole bits a digit"
        );
        Binary {
            bits_each: radix.ilog2(),
            bits: 0,
            scale: 0,
            more: false,
        }
    }

    pub fn digit(&mut self, digit: u32) {
        debug_assert!(digit >> self.bits_each == 0, "a digit is below its radix");
        for at in (0..self.bits_each).rev() {
            let bit = u64::from(digit >> at & 1);
            if self.bits >> 63 == 0 {
                self.bits = self.bits << 1 | bit;
            } else {
                self.scale += 1;
                self.more |= bit == 1;
            }
        }
    }

    /// The double nearest to the numeral, the even one of two.
    pub fn value(&self) -> f64 {
        // The last of 64 bits lies far below a double's 53, so it can stand for every bit that was left out.
        let mut value = (self.bits | u64::from(self.more)) as f64;
        let mut scale = self.scale.min(2_000);
        while scale > 0 {
            let step = scale.min(1_000);
            value *= power_of_two(i32::try_from(step).expect("at most a thousand"));
            scale -= step;
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal(text: &str) -> f64 {
        let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
        let mut decimal = Decimal::default();
        for c in mantissa.chars() {
            match c.to_digit(10) {
                Some(digit) => decimal.digit(digit),
                None => decimal.point(),
            }
        }
        let mut e = Exponent::default();
        for c in exponent.chars() {
            match c.to_digit(10) {
                Some(digit) => e.digit(digit),
                None => e.negative = true,
            }
        }
        decimal.value(e.value())
    }

    #[test]
    fn a_numeral_has_its_nearest_double() {
        for text in [
            "0",
            "0.000",
            "1",
            "0.1",
            "123.456",
            "1e21",
            "5e-324",
            "2.4703282292062327e-324",
            "2.4703282292062328e-324",
            "1.7976931348623157e308",
            "1.7976931348623159e308",
            "9007199254740993",
            "0.00001e-320",
            "100000e303",
            "1e99999999999999999999",
            "1e-99999999999999999999",
            "0e99999999999999999999",
        ] {
            let expected: f64 = text.parse().expect("a numeral");
            assert_eq!(decimal(text).to_bits(), expected.to_bits(), "{text}");
        }
        for digits in 1..18 {
            for scale in -24..25 {
                let text = format!("{}e{scale}", &"987654321234567893"[..digits]);
                let expected: f64 = text.parse().expect("a numeral");
                assert_eq!(decimal(&text).to_bits(), expected.to_bits(), "{text}");
            }
        }
    }

    #[test]
    fn what_stands_behind_the_decisive_digits_counts() {
        // Halfway between 1 and the next double, then the same with a one a thousand digits on.
        let half = format!(
            "{}{}",
            "1.00000000000000011102230246251565404236316680908203125",
            "0".repeat(2_000)
        );
        assert_eq!(decimal(&half), 1.0);
        assert_eq!(decimal(&format!("{half}1")), 1.0 + f64::EPSILON);
        assert_eq!(decimal(&format!("1{}e-2000", "0".repeat(2_000))), 1.0);
        assert_eq!(decimal(&format!("0.{}1e2001", "0".repeat(2_000))), 1.0);
    }

    #[test]
    fn a_binary_numeral_is_rounded_once() {
        let value = |text: &str| {
            let mut binary = Binary::new(16);
            text.chars()
                .for_each(|c| binary.digit(c.to_digit(16).expect("a digit")));
            binary.value()
        };
        assert_eq!(value("20000000000001"), 9007199254740992.0);
        assert_eq!(value("20000000000003"), 9007199254740996.0);
        assert_eq!(value("80000000000004000000"), power_of_two(79));
        assert_eq!(
            value("80000000000004000001"),
            power_of_two(79) + power_of_two(27)
        );
        assert_eq!(value(&"f".repeat(256)), f64::INFINITY);
        assert_eq!(value(&"f".repeat(100_000)), f64::INFINITY);
        assert_eq!(value(&format!("1{}", "0".repeat(255))), power_of_two(1020));
    }
}

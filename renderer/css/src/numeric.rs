//! css-values-4 §5 Numeric Data Types and §6 Distance Units: a number with its unit, and how the CSSOM writes it.

macro_rules! units {
    ($($unit:ident $name:literal,)*) => {
        /// What a number counts. The names of the lengths' units stand in the order of the alphabet, in which a sum has its terms.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        #[repr(u8)]
        pub enum Unit {
            $($unit,)*
        }

        const NAMES: &[&str] = &[$($name),*];
        const UNITS: &[Unit] = &[$(Unit::$unit),*];
    };
}

#[rustfmt::skip]
units! {
    Integer "", Number "", Percent "%",
    Cap "cap", Ch "ch", Cm "cm", Cqb "cqb", Cqh "cqh", Cqi "cqi", Cqmax "cqmax", Cqmin "cqmin", Cqw "cqw", Dvb "dvb",
    Dvh "dvh", Dvi "dvi", Dvmax "dvmax", Dvmin "dvmin", Dvw "dvw", Em "em", Ex "ex", Ic "ic", In "in", Lh "lh", Lvb
    "lvb", Lvh "lvh", Lvi "lvi", Lvmax "lvmax", Lvmin "lvmin", Lvw "lvw", Mm "mm", Pc "pc", Pt "pt", Px "px", Q "q",
    Rcap "rcap", Rch "rch", Rem "rem", Rex "rex", Ric "ric", Rlh "rlh", Svb "svb", Svh "svh", Svi "svi", Svmax "svmax",
    Svmin "svmin", Svw "svw", Vb "vb", Vh "vh", Vi "vi", Vmax "vmax", Vmin "vmin", Vw "vw", Deg "deg", Grad "grad", Rad
    "rad", Turn "turn", Ms "ms", S "s", Dpcm "dpcm", Dpi "dpi", Dppx "dppx", X "x", Fr "fr",
}

/// What a number measures.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Measure {
    Number,
    Percent,
    Length,
    Angle,
    Time,
    Resolution,
    Flex,
}

impl Unit {
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// The unit of a dimension token. The name is an ASCII one in lower case.
    pub fn of(name: &str) -> Option<Unit> {
        let at = NAMES[3..].iter().position(|n| *n == name)?;
        Some(UNITS[at + 3])
    }

    pub fn measure(self) -> Measure {
        match self {
            Unit::Integer | Unit::Number => Measure::Number,
            Unit::Percent => Measure::Percent,
            Unit::Deg | Unit::Grad | Unit::Rad | Unit::Turn => Measure::Angle,
            Unit::Ms | Unit::S => Measure::Time,
            Unit::Dpcm | Unit::Dpi | Unit::Dppx | Unit::X => Measure::Resolution,
            Unit::Fr => Measure::Flex,
            _ => Measure::Length,
        }
    }

    /// §4.2, §6.2, §7: the unit that its measure is computed to, and how much of that one is. None of what depends on an element.
    pub fn canonical(self) -> Option<(Unit, f64)> {
        Some(match self {
            Unit::Px => (Unit::Px, 1.0),
            Unit::In => (Unit::Px, 96.0),
            Unit::Cm => (Unit::Px, 96.0 / 2.54),
            Unit::Mm => (Unit::Px, 96.0 / 25.4),
            Unit::Q => (Unit::Px, 96.0 / 101.6),
            Unit::Pt => (Unit::Px, 96.0 / 72.0),
            Unit::Pc => (Unit::Px, 16.0),
            Unit::Deg => (Unit::Deg, 1.0),
            Unit::Grad => (Unit::Deg, 0.9),
            Unit::Rad => (Unit::Deg, 180.0 / std::f64::consts::PI),
            Unit::Turn => (Unit::Deg, 360.0),
            Unit::S => (Unit::S, 1.0),
            Unit::Ms => (Unit::S, 0.001),
            Unit::Dppx | Unit::X => (Unit::Dppx, 1.0),
            Unit::Dpi => (Unit::Dppx, 1.0 / 96.0),
            Unit::Dpcm => (Unit::Dppx, 2.54 / 96.0),
            _ => return None,
        })
    }
}

/// A number as decimal digits and a power of ten, where nine digits say it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Digits {
    pub digits: i32,
    pub scale: i16,
}

/// The most that `Digits` has.
const MOST: u32 = 1_000_000_000;

impl Digits {
    /// The digits of a finite number, if they are few enough. A zero has no sign.
    pub fn of(value: f64) -> Option<Digits> {
        if value == 0.0 {
            return Some(Digits {
                digits: 0,
                scale: 0,
            });
        }
        if value.fract() == 0.0 && value.abs() < f64::from(MOST) {
            return Some(Digits::short(value as i32, 0));
        }
        let text = format!("{value:e}");
        let (number, power) = text.split_once('e')?;
        let mut digits = 0i64;
        let mut behind = 0i16;
        let mut point = false;
        for c in number.bytes() {
            match c {
                b'.' => point = true,
                b'0'..=b'9' if digits < i64::from(MOST) / 10 => {
                    digits = digits * 10 + i64::from(c - b'0');
                    behind += i16::from(point);
                }
                b'0'..=b'9' => return None,
                _ => {}
            }
        }
        let scale = power.parse::<i16>().ok()? - behind;
        let digits = if value < 0.0 { -digits } else { digits } as i32;
        Some(Digits { digits, scale })
    }

    /// The same number with no zero at its end.
    pub fn short(mut digits: i32, mut scale: i16) -> Digits {
        if digits == 0 {
            return Digits { digits, scale: 0 };
        }
        while digits % 10 == 0 {
            digits /= 10;
            scale += 1;
        }
        Digits { digits, scale }
    }

    pub fn value(self) -> f64 {
        const POWERS: [f64; 23] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
            1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
        ];
        let digits = f64::from(self.digits);
        // One operation on two exact numbers is rounded once.
        match (
            self.scale,
            POWERS.get(usize::from(self.scale.unsigned_abs())),
        ) {
            (0.., Some(power)) => digits * power,
            (_, Some(power)) => digits / power,
            _ => format!("{}e{}", self.digits, self.scale)
                .parse()
                .expect("digits and a power of ten are a number"),
        }
    }
}

/// A number of a colour or of a path as Chrome 159 writes it: as ECMAScript's toPrecision(6) does, without zeros at the end of a plain one.
pub fn write_as_script(value: f64, to: &mut String) {
    debug_assert!(value.is_finite(), "a number of a style is finite");
    let size = value.abs();
    if size == 0.0 || (1e-4..1e6).contains(&size) {
        return write(value, to);
    }
    if (1e-6..1e-4).contains(&size) {
        let decimals = if size < 1e-5 { 11 } else { 10 };
        let text = format!("{value:.decimals$}");
        return to.push_str(text.trim_end_matches('0'));
    }
    let text = format!("{value:.5e}");
    to.push_str(&text.replace('e', if size < 1.0 { "e" } else { "e+" }));
}

/// cssom-1 §6.7.2 Serializing CSS Values has "at most six decimals"; Chrome 159 writes six significant digits, with a power of ten
/// where C's `%g` does.
pub fn write(value: f64, to: &mut String) {
    use std::fmt::Write;
    if value.fract() == 0.0 && value.abs() < 1e6 {
        write!(to, "{}", value as i32).expect("a String takes all");
        return;
    }
    let text = format!("{value:.5e}");
    let (number, power) = text.split_once('e').expect("a power of ten was asked for");
    let power: i32 = power.parse().expect("it is an integer");
    let (sign, number) = match number.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", number),
    };
    let digits = number.replacen('.', "", 1);
    let digits = digits.trim_end_matches('0');
    to.push_str(sign);
    if !(-4..6).contains(&power) {
        to.push_str(&digits[..1]);
        if digits.len() > 1 {
            to.push('.');
            to.push_str(&digits[1..]);
        }
        let sign = if power < 0 { '-' } else { '+' };
        write!(to, "e{sign}{:02}", power.abs()).expect("a String takes all");
    } else if power < 0 {
        to.push_str("0.");
        to.extend(std::iter::repeat_n('0', (-power - 1) as usize));
        to.push_str(digits);
    } else {
        let whole = power as usize + 1;
        to.push_str(&digits[..whole.min(digits.len())]);
        to.extend(std::iter::repeat_n('0', whole.saturating_sub(digits.len())));
        if digits.len() > whole {
            to.push('.');
            to.push_str(&digits[whole..]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Digits, Unit, write, write_as_script};

    #[test]
    fn a_number_is_written_as_chrome_does() {
        for (value, text) in [
            (0.1234565, "0.123456"),
            (1234567.5, "1.23457e+06"),
            (123456.75, "123457"),
            (0.00001234565, "1.23456e-05"),
            (1e10, "1e+10"),
            (999999.5, "1e+06"),
            (-0.0, "0"),
            (-0.5, "-0.5"),
            (1200.0, "1200"),
            (0.000123456789, "0.000123457"),
        ] {
            let mut written = String::new();
            write(value, &mut written);
            assert_eq!(written, text);
        }
    }

    #[test]
    fn a_number_of_a_path_is_written_as_chrome_does() {
        for (value, text) in [
            (0.0, "0"),
            (1e6, "1.00000e+6"),
            (-1234567.0, "-1.23457e+6"),
            (999999.0, "999999"),
            (0.0001, "0.0001"),
            (0.00001234565, "0.0000123456"),
            (0.0000012, "0.0000012"),
            (-1.5e-7, "-1.50000e-7"),
        ] {
            let mut written = String::new();
            write_as_script(value, &mut written);
            assert_eq!(written, text);
        }
    }

    #[test]
    fn digits_are_the_number() {
        for value in [1.05, 33.3333, -0.001, 1e30, 5e-7, 1200.0, 0.0] {
            assert_eq!(Digits::of(value).map(Digits::value), Some(value));
        }
        assert_eq!(Digits::of(1.0 / 3.0), None);
        assert_eq!(Digits::of(1200.0), Some(Digits::short(1200, 0)));
    }

    #[test]
    fn each_unit_has_its_name() {
        for name in ["em", "px", "vw", "cap", "fr", "dppx", "x", "q"] {
            assert_eq!(Unit::of(name).map(Unit::name), Some(name));
        }
        assert_eq!(Unit::of("rpx"), None);
    }
}

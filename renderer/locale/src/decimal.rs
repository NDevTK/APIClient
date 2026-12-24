//! Numbers as their decimal digits: ECMA-402 §16.5.16 ToIntlMathematicalValue ( value ), and their rounding.

/// `0.digits * 10^point`, the first digit not zero. Zero has none, and keeps its sign.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Decimal {
    pub is_negative: bool,
    digits: Vec<u8>,
    point: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Number {
    Finite(Decimal),
    Infinite { is_negative: bool },
    Nan,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Ceil,
    Floor,
    Expand,
    Trunc,
    HalfCeil,
    HalfFloor,
    HalfExpand,
    HalfTrunc,
    HalfEven,
}

impl Mode {
    /// Whether what lies between two neighbours goes to the one that is farther from zero. `to_half` compares it with the middle.
    fn grows(self, is_negative: bool, to_half: std::cmp::Ordering, is_even: bool) -> bool {
        match self {
            Mode::Ceil => !is_negative,
            Mode::Floor => is_negative,
            Mode::Expand => true,
            Mode::Trunc => false,
            _ if to_half.is_ne() => to_half.is_gt(),
            Mode::HalfCeil => !is_negative,
            Mode::HalfFloor => is_negative,
            Mode::HalfExpand => true,
            Mode::HalfTrunc => false,
            Mode::HalfEven => !is_even,
        }
    }
}

impl Number {
    /// Of a numeral as Number::toString and BigInt::toString write it.
    pub fn parse(text: &str) -> Number {
        let (is_negative, text) = match text.strip_prefix('-') {
            Some(text) => (true, text),
            None => (false, text),
        };
        if text == "NaN" {
            return Number::Nan;
        }
        if text == "Infinity" {
            return Number::Infinite { is_negative };
        }
        let (text, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
        let exponent: i32 = exponent.parse().expect("an exponent");
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits = whole.bytes().chain(fraction.bytes()).map(|b| b - b'0');
        let mut decimal = Decimal {
            is_negative,
            digits: digits.collect(),
            point: whole.len() as i32 + exponent,
        };
        decimal.trim();
        Number::Finite(decimal)
    }
}

impl Decimal {
    fn trim(&mut self) {
        let zeros = self.digits.iter().take_while(|digit| **digit == 0).count();
        self.digits.drain(..zeros);
        self.point -= zeros as i32;
        while self.digits.last() == Some(&0) {
            self.digits.pop();
        }
        if self.digits.is_empty() {
            self.point = 0;
        }
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// The power of ten of its first digit, and 0 for zero.
    pub fn magnitude(&self) -> i32 {
        if self.is_zero() { 0 } else { self.point - 1 }
    }

    /// Times ten to the power.
    pub fn scaled(mut self, by: i32) -> Decimal {
        if !self.is_zero() {
            self.point += by;
        }
        self
    }

    /// To a multiple of `increment` times ten to the power `place`. Every increment divides ten thousand.
    pub fn round(&mut self, place: i32, increment: u32, mode: Mode) {
        if self.is_zero() {
            return;
        }
        // The digits from that place on up, and what is behind them compared with the middle of a unit.
        let kept = (self.point - place).max(0) as usize;
        let behind = match self.point - place {
            before if before < 0 => (false, std::cmp::Ordering::Less),
            _ => {
                let rest = self.digits.get(kept..).unwrap_or(&[]);
                let half = rest.first().map_or(std::cmp::Ordering::Less, |first| {
                    first.cmp(&5).then((rest.len() > 1).cmp(&false))
                });
                (rest.is_empty(), half)
            }
        };
        let mut digits: Vec<u8> = self.digits.iter().copied().take(kept).collect();
        digits.resize(kept, 0);
        let tail = digits.iter().rev().take(4).rev();
        let tail = tail.fold(0, |sum, digit| sum * 10 + u32::from(*digit));
        let over = tail % increment;
        let is_exact = behind.0 && over == 0;
        let half = (2 * over + 1).cmp(&increment);
        // Below the middle by a unit or more, above it, or decided by what is behind the last unit.
        let to_half = match (
            increment.is_multiple_of(2),
            2 * over == increment,
            half.is_eq(),
        ) {
            (true, true, _) if behind.0 => std::cmp::Ordering::Equal,
            (true, true, _) => std::cmp::Ordering::Greater,
            (false, _, true) => behind.1,
            _ => half,
        };
        let is_even = (tail / increment).is_multiple_of(2);
        let mut change = -(over as i32);
        if !is_exact && mode.grows(self.is_negative, to_half, is_even) {
            change += increment as i32;
        }
        for digit in digits.iter_mut().rev() {
            let sum = i32::from(*digit) + change;
            *digit = sum.rem_euclid(10) as u8;
            change = sum.div_euclid(10);
        }
        let mut front = Vec::new();
        while change > 0 {
            front.insert(0, (change % 10) as u8);
            change /= 10;
        }
        self.point = place + (front.len() + digits.len()) as i32;
        front.append(&mut digits);
        self.digits = front;
        self.trim();
    }

    /// The digits before the point, at least one, and behind it.
    pub fn split(&self) -> (String, String) {
        let digit = |at: i32| match usize::try_from(at) {
            Ok(at) => char::from(b'0' + self.digits.get(at).copied().unwrap_or(0)),
            Err(_) => '0',
        };
        let whole: String = (0..self.point.max(0)).map(digit).collect();
        let fraction = (self.point..self.digits.len() as i32).map(digit).collect();
        (
            if whole.is_empty() {
                "0".to_owned()
            } else {
                whole
            },
            fraction,
        )
    }
}

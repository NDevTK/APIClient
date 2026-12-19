//! serde_json_lenient 0.2.4 src/de.rs: the Deserializer's grammar over a SliceRead (deserialize_any, its
//! SeqAccess and MapAccess, MapKey and end), with the float_roundtrip number parse. A Visitor receives each value
//! as serde's data model would hand it: null as unit, an integer as u64 or i64, and every other number as f64.

use super::error::{Error, ErrorCode, Result};
use super::read::SliceRead;

/// What deserialize_any hands its visitor, one call per value.
pub trait Visitor: Sized {
    fn visit_unit(self) -> Result<()>;
    fn visit_bool(self, value: bool) -> Result<()>;
    fn visit_i64(self, value: i64) -> Result<()>;
    fn visit_u64(self, value: u64) -> Result<()>;
    fn visit_f64(self, value: f64) -> Result<()>;
    fn visit_str(self, value: &str) -> Result<()>;
    fn visit_seq(self, seq: &mut SeqAccess<'_, '_>) -> Result<()>;
    fn visit_map(self, map: &mut MapAccess<'_, '_>) -> Result<()>;
}

/// ParserNumber, without arbitrary_precision.
enum ParserNumber {
    F64(f64),
    U64(u64),
    I64(i64),
}

impl ParserNumber {
    fn visit<V: Visitor>(self, visitor: V) -> Result<()> {
        match self {
            ParserNumber::F64(x) => visitor.visit_f64(x),
            ParserNumber::U64(x) => visitor.visit_u64(x),
            ParserNumber::I64(x) => visitor.visit_i64(x),
        }
    }
}

/// overflow!(a * 10 + b, c): whether the step would pass `c`.
fn overflows_u64(a: u64, b: u64) -> bool {
    a >= u64::MAX / 10 && (a > u64::MAX / 10 || b > u64::MAX % 10)
}

fn overflows_i32(a: i32, b: i32) -> bool {
    a >= i32::MAX / 10 && (a > i32::MAX / 10 || b > i32::MAX % 10)
}

/// lexical's parse_truncated_float: the f64 nearest `integer`.`fraction` × 10^`exponent`, rounding half to even
/// over every digit. core's decimal parse rounds the same way.
fn parse_truncated_float(integer: &[u8], fraction: &[u8], exponent: i32) -> f64 {
    let integer = if integer.is_empty() {
        b"0".as_slice()
    } else {
        integer
    };
    let mut text = String::with_capacity(integer.len() + fraction.len() + 13);
    text.push_str(std::str::from_utf8(integer).expect("the scratch holds ASCII digits"));
    if !fraction.is_empty() {
        text.push('.');
        text.push_str(std::str::from_utf8(fraction).expect("the scratch holds ASCII digits"));
    }
    text.push('e');
    text.push_str(&exponent.to_string());
    text.parse::<f64>()
        .expect("digits with an exponent are a decimal literal")
}

/// Deserializer over a slice, as JSONReader's wrapper builds it.
pub struct Deserializer<'a> {
    read: SliceRead<'a>,
    scratch: Vec<u8>,
    ignore_trailing_commas: bool,
    allow_comments: bool,
}

impl<'a> Deserializer<'a> {
    /// Deserializer::new, which ignores trailing commas and allows comments until told otherwise.
    pub fn new(read: SliceRead<'a>) -> Self {
        Self {
            read,
            scratch: Vec::new(),
            ignore_trailing_commas: true,
            allow_comments: true,
        }
    }

    pub fn set_ignore_trailing_commas(&mut self, ignore: bool) {
        self.ignore_trailing_commas = ignore;
    }

    pub fn set_allow_comments(&mut self, allow: bool) {
        self.allow_comments = allow;
    }

    /// end: only whitespace may follow the value.
    pub fn end(&mut self) -> Result<()> {
        match self.parse_whitespace()? {
            Some(_) => Err(self.peek_error(ErrorCode::TrailingCharacters)),
            None => Ok(()),
        }
    }

    fn peek_or_null(&self) -> u8 {
        self.read.peek().unwrap_or(b'\x00')
    }

    fn eat_char(&mut self) {
        self.read.discard();
    }

    /// error: caused by the byte next() returned.
    fn error(&self, reason: ErrorCode) -> Error {
        let position = self.read.position();
        Error::syntax(reason, position.line, position.column)
    }

    /// peek_error: caused by the byte peek() returns.
    fn peek_error(&self, reason: ErrorCode) -> Error {
        let position = self.read.peek_position();
        Error::syntax(reason, position.line, position.column)
    }

    fn fix_position(&self, err: Error) -> Error {
        if err.line == 0 {
            self.error(err.code)
        } else {
            err
        }
    }

    /// parse_whitespace: the first byte past whitespace and, when allowed, comments; None at the end.
    fn parse_whitespace(&mut self) -> Result<Option<u8>> {
        loop {
            match self.read.peek() {
                Some(b' ' | b'\n' | b'\t' | b'\r') => self.eat_char(),
                Some(b'/') if self.allow_comments => {
                    self.eat_char();
                    match self.read.peek() {
                        Some(b'/') => loop {
                            match self.read.peek() {
                                Some(b'\n') => {
                                    self.eat_char();
                                    break;
                                }
                                Some(_) => self.eat_char(),
                                None => return Ok(None),
                            }
                        },
                        Some(b'*') => loop {
                            match self.read.peek() {
                                Some(b'*') => {
                                    self.eat_char();
                                    match self.read.peek() {
                                        Some(b'/') => {
                                            self.eat_char();
                                            break;
                                        }
                                        Some(_) => {}
                                        None => {
                                            return Err(self.peek_error(
                                                ErrorCode::EofWhileParsingBlockComment,
                                            ));
                                        }
                                    }
                                }
                                Some(_) => self.eat_char(),
                                None => {
                                    return Err(
                                        self.peek_error(ErrorCode::EofWhileParsingBlockComment)
                                    );
                                }
                            }
                        },
                        _ => return Err(self.peek_error(ErrorCode::ExpectedCommentSlashOrStar)),
                    }
                }
                other => return Ok(other),
            }
        }
    }

    fn parse_ident(&mut self, ident: &[u8]) -> Result<()> {
        for expected in ident {
            match self.read.next() {
                None => return Err(self.error(ErrorCode::EofWhileParsingValue)),
                Some(next) if next != *expected => {
                    return Err(self.error(ErrorCode::ExpectedSomeIdent));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    fn parse_integer(&mut self, positive: bool) -> Result<ParserNumber> {
        let next = match self.read.next() {
            Some(b) => b,
            None => return Err(self.error(ErrorCode::EofWhileParsingValue)),
        };
        match next {
            b'0' => match self.peek_or_null() {
                // There can be only one leading '0'.
                b'0'..=b'9' => Err(self.peek_error(ErrorCode::InvalidNumber)),
                _ => self.parse_number(positive, 0),
            },
            c @ b'1'..=b'9' => {
                let mut significand = u64::from(c - b'0');
                loop {
                    match self.peek_or_null() {
                        c @ b'0'..=b'9' => {
                            let digit = u64::from(c - b'0');
                            if overflows_u64(significand, digit) {
                                return Ok(ParserNumber::F64(
                                    self.parse_long_integer(positive, significand)?,
                                ));
                            }
                            self.eat_char();
                            significand = significand * 10 + digit;
                        }
                        _ => return self.parse_number(positive, significand),
                    }
                }
            }
            _ => Err(self.error(ErrorCode::InvalidNumber)),
        }
    }

    fn parse_number(&mut self, positive: bool, significand: u64) -> Result<ParserNumber> {
        Ok(match self.peek_or_null() {
            b'.' => ParserNumber::F64(self.parse_decimal(positive, significand, 0)?),
            b'e' | b'E' => ParserNumber::F64(self.parse_exponent(positive, significand, 0)?),
            _ if positive => ParserNumber::U64(significand),
            _ => {
                let neg = (significand as i64).wrapping_neg();
                // -0, and a magnitude past i64, become an f64.
                if neg >= 0 {
                    ParserNumber::F64(-(significand as f64))
                } else {
                    ParserNumber::I64(neg)
                }
            }
        })
    }

    fn parse_decimal(
        &mut self,
        positive: bool,
        mut significand: u64,
        exponent_before_decimal_point: i32,
    ) -> Result<f64> {
        self.eat_char();
        let mut exponent_after_decimal_point = 0;
        while let c @ b'0'..=b'9' = self.peek_or_null() {
            let digit = u64::from(c - b'0');
            if overflows_u64(significand, digit) {
                let exponent = exponent_before_decimal_point + exponent_after_decimal_point;
                return self.parse_decimal_overflow(positive, significand, exponent);
            }
            self.eat_char();
            significand = significand * 10 + digit;
            exponent_after_decimal_point -= 1;
        }
        // At least one digit follows the decimal point.
        if exponent_after_decimal_point == 0 {
            return Err(match self.read.peek() {
                Some(_) => self.peek_error(ErrorCode::InvalidNumber),
                None => self.peek_error(ErrorCode::EofWhileParsingValue),
            });
        }
        let exponent = exponent_before_decimal_point + exponent_after_decimal_point;
        match self.peek_or_null() {
            b'e' | b'E' => self.parse_exponent(positive, significand, exponent),
            _ => self.f64_from_parts(positive, significand, exponent),
        }
    }

    /// The exponent's sign and digits after the `e`, or the error for a missing digit; None when its value
    /// passes i32, with the sign it had.
    fn parse_exponent_digits(&mut self) -> Result<(bool, Option<i32>)> {
        self.eat_char();
        let positive_exp = match self.peek_or_null() {
            b'+' => {
                self.eat_char();
                true
            }
            b'-' => {
                self.eat_char();
                false
            }
            _ => true,
        };
        let next = match self.read.next() {
            Some(b) => b,
            None => return Err(self.error(ErrorCode::EofWhileParsingValue)),
        };
        // A digit follows the exponent's sign.
        let mut exp = match next {
            c @ b'0'..=b'9' => i32::from(c - b'0'),
            _ => return Err(self.error(ErrorCode::InvalidNumber)),
        };
        while let c @ b'0'..=b'9' = self.peek_or_null() {
            self.eat_char();
            let digit = i32::from(c - b'0');
            if overflows_i32(exp, digit) {
                return Ok((positive_exp, None));
            }
            exp = exp * 10 + digit;
        }
        Ok((positive_exp, Some(exp)))
    }

    fn parse_exponent(
        &mut self,
        positive: bool,
        significand: u64,
        starting_exp: i32,
    ) -> Result<f64> {
        let (positive_exp, exp) = self.parse_exponent_digits()?;
        let Some(exp) = exp else {
            return self.parse_exponent_overflow(positive, significand == 0, positive_exp);
        };
        let final_exp = if positive_exp {
            starting_exp.saturating_add(exp)
        } else {
            starting_exp.saturating_sub(exp)
        };
        self.f64_from_parts(positive, significand, final_exp)
    }

    /// f64_from_parts under float_roundtrip: lexical's parse_concise_float, `significand` × 10^`exponent`.
    fn f64_from_parts(&mut self, positive: bool, significand: u64, exponent: i32) -> Result<f64> {
        let f = parse_truncated_float(significand.to_string().as_bytes(), &[], exponent);
        if f.is_infinite() {
            Err(self.error(ErrorCode::NumberOutOfRange))
        } else {
            Ok(if positive { f } else { -f })
        }
    }

    /// parse_long_integer: an integer past u64, its digits collected in the scratch.
    fn parse_long_integer(&mut self, positive: bool, partial_significand: u64) -> Result<f64> {
        self.scratch.clear();
        self.scratch
            .extend_from_slice(partial_significand.to_string().as_bytes());
        loop {
            match self.peek_or_null() {
                c @ b'0'..=b'9' => {
                    self.scratch.push(c);
                    self.eat_char();
                }
                b'.' => {
                    self.eat_char();
                    return self.parse_long_decimal(positive, self.scratch.len());
                }
                b'e' | b'E' => return self.parse_long_exponent(positive, self.scratch.len()),
                _ => return self.f64_long_from_parts(positive, self.scratch.len(), 0),
            }
        }
    }

    fn parse_long_decimal(&mut self, positive: bool, integer_end: usize) -> Result<f64> {
        let mut at_least_one_digit = integer_end < self.scratch.len();
        while let c @ b'0'..=b'9' = self.peek_or_null() {
            self.scratch.push(c);
            self.eat_char();
            at_least_one_digit = true;
        }
        if !at_least_one_digit {
            return Err(match self.read.peek() {
                Some(_) => self.peek_error(ErrorCode::InvalidNumber),
                None => self.peek_error(ErrorCode::EofWhileParsingValue),
            });
        }
        match self.peek_or_null() {
            b'e' | b'E' => self.parse_long_exponent(positive, integer_end),
            _ => self.f64_long_from_parts(positive, integer_end, 0),
        }
    }

    fn parse_long_exponent(&mut self, positive: bool, integer_end: usize) -> Result<f64> {
        let (positive_exp, exp) = self.parse_exponent_digits()?;
        let Some(exp) = exp else {
            let zero_significand = self.scratch.iter().all(|&digit| digit == b'0');
            return self.parse_exponent_overflow(positive, zero_significand, positive_exp);
        };
        let final_exp = if positive_exp { exp } else { -exp };
        self.f64_long_from_parts(positive, integer_end, final_exp)
    }

    /// parse_decimal_overflow under float_roundtrip: the digits so far move to the scratch, zero-padded so that
    /// `exponent`'s fraction digits follow integer_end.
    fn parse_decimal_overflow(
        &mut self,
        positive: bool,
        significand: u64,
        exponent: i32,
    ) -> Result<f64> {
        let significand = significand.to_string();
        let fraction_digits = exponent.unsigned_abs() as usize;
        debug_assert!(
            exponent <= 0,
            "a decimal's exponent counts fraction digits: {exponent}"
        );
        self.scratch.clear();
        if let Some(zeros) = fraction_digits.checked_sub(significand.len() + 1) {
            self.scratch.extend(std::iter::repeat_n(b'0', zeros + 1));
        }
        self.scratch.extend_from_slice(significand.as_bytes());
        let integer_end = self.scratch.len() - fraction_digits;
        self.parse_long_decimal(positive, integer_end)
    }

    /// parse_exponent_overflow: an exponent past i32 is out of range for a nonzero significand raised, and zero
    /// otherwise, after consuming its remaining digits.
    fn parse_exponent_overflow(
        &mut self,
        positive: bool,
        zero_significand: bool,
        positive_exp: bool,
    ) -> Result<f64> {
        if !zero_significand && positive_exp {
            return Err(self.error(ErrorCode::NumberOutOfRange));
        }
        while let b'0'..=b'9' = self.peek_or_null() {
            self.eat_char();
        }
        Ok(if positive { 0.0 } else { -0.0 })
    }

    fn f64_long_from_parts(
        &mut self,
        positive: bool,
        integer_end: usize,
        exponent: i32,
    ) -> Result<f64> {
        let f = parse_truncated_float(
            &self.scratch[..integer_end],
            &self.scratch[integer_end..],
            exponent,
        );
        if f.is_infinite() {
            Err(self.error(ErrorCode::NumberOutOfRange))
        } else {
            Ok(if positive { f } else { -f })
        }
    }

    fn parse_object_colon(&mut self) -> Result<()> {
        match self.parse_whitespace()? {
            Some(b':') => {
                self.eat_char();
                Ok(())
            }
            Some(_) => Err(self.peek_error(ErrorCode::ExpectedColon)),
            None => Err(self.peek_error(ErrorCode::EofWhileParsingObject)),
        }
    }

    fn end_seq(&mut self) -> Result<()> {
        match self.parse_whitespace()? {
            Some(b']') => {
                self.eat_char();
                Ok(())
            }
            Some(b',') => {
                self.eat_char();
                match self.parse_whitespace() {
                    Ok(Some(b']')) if self.ignore_trailing_commas => {
                        self.eat_char();
                        Ok(())
                    }
                    Ok(Some(b']')) => Err(self.peek_error(ErrorCode::TrailingComma)),
                    _ => Err(self.peek_error(ErrorCode::TrailingCharacters)),
                }
            }
            Some(_) => Err(self.peek_error(ErrorCode::TrailingCharacters)),
            None => Err(self.peek_error(ErrorCode::EofWhileParsingList)),
        }
    }

    fn end_map(&mut self) -> Result<()> {
        match self.parse_whitespace()? {
            Some(b'}') => {
                self.eat_char();
                Ok(())
            }
            Some(b',') => Err(self.peek_error(ErrorCode::TrailingComma)),
            Some(_) => Err(self.peek_error(ErrorCode::TrailingCharacters)),
            None => Err(self.peek_error(ErrorCode::EofWhileParsingObject)),
        }
    }

    /// deserialize_any: the next value, handed to `visitor`. A container's closing bracket is read even when its
    /// visitor failed, as serde_json_lenient pairs the two results, and an error without a position takes the
    /// one reached.
    pub fn deserialize_any<V: Visitor>(&mut self, visitor: V) -> Result<()> {
        let peek = match self.parse_whitespace()? {
            Some(b) => b,
            None => return Err(self.peek_error(ErrorCode::EofWhileParsingValue)),
        };
        let value = match peek {
            b'n' => {
                self.eat_char();
                self.parse_ident(b"ull")?;
                visitor.visit_unit()
            }
            b't' => {
                self.eat_char();
                self.parse_ident(b"rue")?;
                visitor.visit_bool(true)
            }
            b'f' => {
                self.eat_char();
                self.parse_ident(b"alse")?;
                visitor.visit_bool(false)
            }
            b'-' => {
                self.eat_char();
                self.parse_integer(false)?.visit(visitor)
            }
            b'0'..=b'9' => self.parse_integer(true)?.visit(visitor),
            b'"' => {
                self.eat_char();
                self.scratch.clear();
                let s = self.read.parse_str(&mut self.scratch)?;
                visitor.visit_str(&s)
            }
            b'[' => {
                self.eat_char();
                let ret = visitor.visit_seq(&mut SeqAccess {
                    de: &mut *self,
                    first: true,
                });
                let end = self.end_seq();
                ret.and(end)
            }
            b'{' => {
                self.eat_char();
                let ret = visitor.visit_map(&mut MapAccess {
                    de: &mut *self,
                    first: true,
                });
                let end = self.end_map();
                ret.and(end)
            }
            _ => Err(self.peek_error(ErrorCode::ExpectedSomeValue)),
        };
        value.map_err(|err| self.fix_position(err))
    }
}

/// SeqAccess: a list's elements, read between its brackets.
pub struct SeqAccess<'a, 'de> {
    de: &'a mut Deserializer<'de>,
    first: bool,
}

impl SeqAccess<'_, '_> {
    /// next_element_seed: hands the next element to `seed`; false once the list has no more.
    pub fn next_element<V: Visitor>(&mut self, seed: V) -> Result<bool> {
        if !self.has_next_element()? {
            return Ok(false);
        }
        self.de.deserialize_any(seed)?;
        Ok(true)
    }

    fn has_next_element(&mut self) -> Result<bool> {
        let peek = match self.de.parse_whitespace()? {
            Some(b) => b,
            None => return Err(self.de.peek_error(ErrorCode::EofWhileParsingList)),
        };
        if peek == b']' {
            Ok(false)
        } else if self.first {
            self.first = false;
            Ok(true)
        } else if peek == b',' {
            self.de.eat_char();
            match self.de.parse_whitespace()? {
                Some(b']') if self.de.ignore_trailing_commas => Ok(false),
                Some(b']') => Err(self.de.peek_error(ErrorCode::TrailingComma)),
                Some(_) => Ok(true),
                None => Err(self.de.peek_error(ErrorCode::EofWhileParsingList)),
            }
        } else {
            Err(self.de.peek_error(ErrorCode::ExpectedListCommaOrEnd))
        }
    }
}

/// MapAccess: an object's members, read between its braces.
pub struct MapAccess<'a, 'de> {
    de: &'a mut Deserializer<'de>,
    first: bool,
}

impl MapAccess<'_, '_> {
    /// next_key_seed through MapKey: the next key, or None once the object has no more.
    pub fn next_key(&mut self) -> Result<Option<String>> {
        if !self.has_next_key()? {
            return Ok(None);
        }
        // MapKey::deserialize_any: the key's string, after its opening quote.
        self.de.eat_char();
        self.de.scratch.clear();
        Ok(Some(self.de.read.parse_str(&mut self.de.scratch)?))
    }

    /// next_value_seed: the colon, then the value handed to `seed`.
    pub fn next_value<V: Visitor>(&mut self, seed: V) -> Result<()> {
        self.de.parse_object_colon()?;
        self.de.deserialize_any(seed)
    }

    fn has_next_key(&mut self) -> Result<bool> {
        let peek = match self.de.parse_whitespace()? {
            Some(b) => b,
            None => return Err(self.de.peek_error(ErrorCode::EofWhileParsingObject)),
        };
        if peek == b'}' {
            Ok(false)
        } else if self.first {
            self.first = false;
            if peek == b'"' {
                Ok(true)
            } else {
                Err(self.de.peek_error(ErrorCode::KeyMustBeAString))
            }
        } else if peek == b',' {
            self.de.eat_char();
            match self.de.parse_whitespace()? {
                Some(b'"') => Ok(true),
                Some(b'}') if self.de.ignore_trailing_commas => Ok(false),
                Some(b'}') => Err(self.de.peek_error(ErrorCode::TrailingComma)),
                Some(_) => Err(self.de.peek_error(ErrorCode::KeyMustBeAString)),
                None => Err(self.de.peek_error(ErrorCode::EofWhileParsingObject)),
            }
        } else {
            Err(self.de.peek_error(ErrorCode::ExpectedObjectCommaOrEnd))
        }
    }
}

//! DER value parsers (BoringSSL pki/parse_values.cc): the contents of booleans, integers, bit strings, UTC and
//! generalized times and the string types, each refused unless it is the DER encoding (X.690 §10, §11).

use crate::ssl::bytestring::Cbs;

/// ParseBoolInternal: one octet, 0x00 for false and 0xff for true (X.690 §11.1); `relaxed` takes any
/// non-zero octet as true, as BER does (§8.2.2).
fn parse_bool_internal(input: &[u8], relaxed: bool) -> Option<bool> {
    match input {
        [0] => Some(false),
        [0xff] => Some(true),
        [_] if relaxed => Some(true),
        _ => None,
    }
}

/// ParseBool: a DER BOOLEAN's contents.
pub fn parse_bool(input: &[u8]) -> Option<bool> {
    parse_bool_internal(input, false)
}

/// ParseBoolRelaxed: a BER BOOLEAN's contents, any non-zero octet true.
pub fn parse_bool_relaxed(input: &[u8]) -> Option<bool> {
    parse_bool_internal(input, true)
}

/// IsValidInteger: whether `input` is a minimal INTEGER encoding (X.690 §8.3.2), and if so whether it is
/// negative.
pub fn is_valid_integer(input: &[u8]) -> Option<bool> {
    Cbs::new(input).is_valid_asn1_integer()
}

/// GetUnsignedIntegerLength: the octets of a valid non-negative INTEGER's value, its leading zero octet aside.
fn unsigned_integer_length(input: &[u8]) -> usize {
    match input {
        [0, rest @ ..] if !rest.is_empty() => rest.len(),
        _ => input.len(),
    }
}

/// ParseUint64: a non-negative INTEGER that fits in 64 bits.
pub fn parse_uint64(input: &[u8]) -> Option<u64> {
    if is_valid_integer(input)? || unsigned_integer_length(input) > 8 {
        return None;
    }
    Some(input.iter().fold(0u64, |v, &b| (v << 8) | u64::from(b)))
}

/// ParseUint8: a non-negative INTEGER of at most 0xff.
pub fn parse_uint8(input: &[u8]) -> Option<u8> {
    u8::try_from(parse_uint64(input)?).ok()
}

/// BitString: a BIT STRING's value octets and how many bits of the last one are unused, which are zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitString<'a> {
    bytes: &'a [u8],
    unused_bits: u8,
}

impl<'a> BitString<'a> {
    /// BitString's constructor, whose callers have checked its invariants.
    pub(crate) fn new(bytes: &'a [u8], unused_bits: u8) -> Self {
        assert!(unused_bits < 8, "{unused_bits} unused bits");
        assert!(
            unused_bits == 0 || !bytes.is_empty(),
            "unused bits in an empty BIT STRING"
        );
        assert!(
            bytes
                .last()
                .is_none_or(|b| b & ((1u8 << unused_bits) - 1) == 0),
            "a BIT STRING's unused bits are zero"
        );
        Self { bytes, unused_bits }
    }

    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub fn unused_bits(&self) -> u8 {
        self.unused_bits
    }

    /// AssertsBit: whether bit `bit_index` is set, bit 0 being the most significant bit of the first octet
    /// (X.690 §8.6.2.1). A bit past the end is not set.
    pub fn asserts_bit(&self, bit_index: usize) -> bool {
        let byte_index = bit_index / 8;
        self.bytes
            .get(byte_index)
            .is_some_and(|b| b & (1 << (7 - (bit_index % 8))) != 0)
    }
}

/// ParseBitString: a BIT STRING's contents (X.690 §8.6.2): the unused-bit count, at most 7 and zero for an
/// empty string, then the octets, whose unused bits DER requires to be zero (§11.2.1).
pub fn parse_bit_string(input: &[u8]) -> Option<BitString<'_>> {
    let (&unused_bits, bytes) = input.split_first()?;
    if unused_bits > 7 {
        return None;
    }
    if unused_bits > 0 {
        let last = *bytes.last()?;
        let mask = 0xffu8 >> (8 - unused_bits);
        if last & mask != 0 {
            return None;
        }
    }
    Some(BitString::new(bytes, unused_bits))
}

/// GeneralizedTime: a UTC time to the second; ordered field by field, year first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GeneralizedTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
}

impl GeneralizedTime {
    /// InUTCTimeRange: the years UTCTime can encode (RFC 5280 §4.1.2.5.1).
    pub fn in_utc_time_range(&self) -> bool {
        (1950..2050).contains(&self.year)
    }
}

/// DecimalStringToUint: `digits` ASCII decimal digits.
fn decimal(reader: &mut Cbs, digits: usize) -> Option<u16> {
    let mut value = 0u16;
    for &d in reader.get_bytes(digits)? {
        if !d.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u16::from(d - b'0');
    }
    Some(value)
}

/// ValidateGeneralizedTime: a month, a day of that month (February 29 only in a Gregorian leap year), an hour,
/// a minute and a second up to a leap second.
fn validate_generalized_time(t: &GeneralizedTime) -> bool {
    if !(1..=12).contains(&t.month) || t.day < 1 || t.hours > 23 || t.minutes > 59 || t.seconds > 60
    {
        return false;
    }
    let leap =
        t.year.is_multiple_of(4) && (!t.year.is_multiple_of(100) || t.year.is_multiple_of(400));
    let days = match t.month {
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 31,
    };
    t.day <= days
}

/// The fields after the year, then "Z" and nothing more (X.690 §11.7 and §11.8: DER times are UTC and carry
/// seconds, no fraction for a certificate's).
fn parse_time_after_year(mut reader: Cbs, year: u16) -> Option<GeneralizedTime> {
    let mut field = || decimal(&mut reader, 2).map(|v| v as u8);
    let time = GeneralizedTime {
        year,
        month: field()?,
        day: field()?,
        hours: field()?,
        minutes: field()?,
        seconds: field()?,
    };
    if reader.get_u8()? != b'Z' || !reader.is_empty() {
        return None;
    }
    validate_generalized_time(&time).then_some(time)
}

/// ParseUTCTime: YYMMDDHHMMSSZ, a two-digit year below 50 in the 2000s (RFC 5280 §4.1.2.5.1).
pub fn parse_utc_time(input: &[u8]) -> Option<GeneralizedTime> {
    let mut reader = Cbs::new(input);
    let yy = decimal(&mut reader, 2)?;
    parse_time_after_year(reader, if yy < 50 { 2000 + yy } else { 1900 + yy })
}

/// ParseGeneralizedTime: YYYYMMDDHHMMSSZ (RFC 5280 §4.1.2.5.2).
pub fn parse_generalized_time(input: &[u8]) -> Option<GeneralizedTime> {
    let mut reader = Cbs::new(input);
    let year = decimal(&mut reader, 4)?;
    parse_time_after_year(reader, year)
}

/// ParseIA5String: ASCII (X.680 §41.4).
pub fn parse_ia5_string(input: &[u8]) -> Option<String> {
    input
        .is_ascii()
        .then(|| String::from_utf8(input.to_vec()).expect("ASCII is UTF-8"))
}

/// ParseVisibleString: printing ASCII, space to tilde (X.680 §41.4).
pub fn parse_visible_string(input: &[u8]) -> Option<String> {
    input
        .iter()
        .all(|c| (32..=126).contains(c))
        .then(|| String::from_utf8(input.to_vec()).expect("ASCII is UTF-8"))
}

/// ParsePrintableString: letters, digits, space and '()+,-./:=? (X.680 §41.4 Table 10), the digits and the
/// punctuation from ' to : being one range.
pub fn parse_printable_string(input: &[u8]) -> Option<String> {
    input
        .iter()
        .all(|&c| {
            c.is_ascii_alphabetic()
                || c == b' '
                || (b'\''..=b':').contains(&c)
                || c == b'='
                || c == b'?'
        })
        .then(|| String::from_utf8(input.to_vec()).expect("ASCII is UTF-8"))
}

/// ParseTeletexStringAsLatin1: every octet as the Latin-1 character of that value, which is how real
/// certificates use T61String, though X.690 gives it another repertoire.
pub fn parse_teletex_string_as_latin1(input: &[u8]) -> String {
    input.iter().map(|&b| char::from(b)).collect()
}

/// ParseUniversalString: UTF-32BE (X.680 §41.16), every code point valid.
pub fn parse_universal_string(input: &[u8]) -> Option<String> {
    if !input.len().is_multiple_of(4) {
        return None;
    }
    let mut cbs = Cbs::new(input);
    let mut out = String::with_capacity(input.len());
    while !cbs.is_empty() {
        out.push(cbs.get_utf32_be()?);
    }
    Some(out)
}

/// ParseBmpString: UCS-2BE (X.680 §41.16), without surrogates.
pub fn parse_bmp_string(input: &[u8]) -> Option<String> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let mut cbs = Cbs::new(input);
    let mut out = String::with_capacity(input.len());
    while !cbs.is_empty() {
        out.push(cbs.get_ucs2_be()?);
    }
    Some(out)
}

/// pki/parse_values_unittest.cc at b780f192, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bool_cases() {
        assert_eq!(parse_bool(&[0xff]), Some(true));
        assert_eq!(parse_bool(&[0]), Some(false));
        assert_eq!(parse_bool(&[1]), None);
        assert_eq!(parse_bool_relaxed(&[1]), Some(true));
        assert_eq!(parse_bool(&[0xff, 0]), None);
        assert_eq!(parse_bool(&[]), None);
    }

    #[test]
    fn parse_times() {
        let utc = |s: &[u8]| parse_utc_time(s);
        let generalized = |s: &[u8]| parse_generalized_time(s);
        assert!(utc(b"140218161200Z").is_some());
        assert!(utc(b"140218161200X").is_none());
        assert!(utc(b"-40218161200Z").is_none());
        assert!(utc(b"090218161200Z").is_some());
        assert!(utc(b"140218161200").is_none());
        assert!(utc(b"140218161200Z0").is_none());
        assert!(utc(b"1402181612Z").is_none());
        assert_eq!(generalized(b"00000101000000Z").unwrap().year, 0);
        assert_eq!(generalized(b"99991231235960Z").unwrap().year, 9999);
        assert!(generalized(b"20140218161260Z").is_some());
        for bad in [
            &b"20140218161261Z"[..],
            b"20140218166000Z",
            b"20140218240000Z",
            b"20140200161200Z",
            b"20140018161200Z",
            b"20141318161200Z",
            b"20140931000000Z",
            b"20140229000000Z",
            b"21000229000000Z",
            b"20001231010203Z\0",
            b"200\x001231010203Z",
            b"0x201231000000Z",
            b"20001231000000X",
            b"20140218161200",
            b"20140218161200Z0",
        ] {
            assert!(generalized(bad).is_none(), "{bad:?}");
        }
        for good in [
            &b"20140131000000Z"[..],
            b"20160229000000Z",
            b"20000229000000Z",
        ] {
            assert!(generalized(good).is_some(), "{good:?}");
        }
    }

    #[test]
    fn times_compare() {
        let t1 = parse_generalized_time(b"20140218161200Z").unwrap();
        let t2 = parse_utc_time(b"150218161200Z").unwrap();
        let t3 = parse_generalized_time(b"20160218161200Z").unwrap();
        assert!(t1 < t2 && t2 < t3 && t2 > t1 && t2 >= t1 && t2 <= t3 && t1 <= t1 && t1 >= t1);
    }

    #[test]
    fn utc_time_range() {
        let mut t = parse_generalized_time(b"20140218161200Z").unwrap();
        assert!(t.in_utc_time_range());
        for (year, inside) in [(1950, true), (1949, false), (2049, true), (2050, false)] {
            t.year = year;
            assert_eq!(t.in_utc_time_range(), inside, "{year}");
        }
    }

    #[test]
    fn parse_uint64_cases() {
        let cases: [(&[u8], Option<u64>); 11] = [
            (&[0x00], Some(0)),
            (&[0x00, 0x00], None),
            (&[0x01], Some(1)),
            (&[0xff], None),
            (
                &[0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
                Some(i64::MAX as u64),
            ),
            (
                &[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
                Some(u64::MAX),
            ),
            (&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], None),
            (&[0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], None),
            (&[0x00, 0x01], None),
            (
                &[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09],
                None,
            ),
            (&[], None),
        ];
        for (input, want) in cases {
            assert_eq!(parse_uint64(input), want, "{input:02x?}");
        }
    }

    #[test]
    fn parse_uint8_cases() {
        let cases: [(&[u8], Option<u8>); 11] = [
            (&[0x00], Some(0)),
            (&[0x00, 0x00], None),
            (&[0x01], Some(1)),
            (&[0x01, 0xff], None),
            (&[0x03, 0x83], None),
            (&[0x7f], Some(0x7f)),
            (&[0x00, 0xff], Some(0xff)),
            (&[0xff], None),
            (&[0x80], None),
            (&[0x00, 0x01], None),
            (&[], None),
        ];
        for (input, want) in cases {
            assert_eq!(parse_uint8(input), want, "{input:02x?}");
        }
    }

    #[test]
    fn is_valid_integer_cases() {
        let cases: [(&[u8], Option<bool>); 8] = [
            (&[], None),
            (&[0x00], Some(false)),
            (&[0x00, 0x00], None),
            (&[0x80], Some(true)),
            (&[0xff], Some(true)),
            (&[0xff, 0x80], None),
            (&[0x00, 0x80], Some(false)),
            (&[0xff, 0x7f], Some(true)),
        ];
        for (input, want) in cases {
            assert_eq!(is_valid_integer(input), want, "{input:02x?}");
        }
    }

    #[test]
    fn parse_bit_strings() {
        let empty = parse_bit_string(&[0x00]).unwrap();
        assert_eq!((empty.unused_bits(), empty.bytes().len()), (0, 0));
        assert!(!empty.asserts_bit(0) && !empty.asserts_bit(1) && !empty.asserts_bit(3));
        assert!(parse_bit_string(&[0x01]).is_none());
        assert!(parse_bit_string(&[0x08, 0x00]).is_none());
        let seven = parse_bit_string(&[0x01, 0xfe]).unwrap();
        assert_eq!((seven.unused_bits(), seven.bytes()), (1, &[0xfe][..]));
        assert!((0..7).all(|i| seven.asserts_bit(i)));
        assert!(!seven.asserts_bit(7) && !seven.asserts_bit(8));
        assert!(parse_bit_string(&[0x01, 0xff]).is_none());
    }

    #[test]
    fn parse_strings() {
        assert_eq!(
            parse_ia5_string(&[0x46, 0x6f, 0x6f, 0x20, 0x62, 0x61, 0x72, 0x01, 0x7f]).as_deref(),
            Some("Foo bar\x01\x7f")
        );
        assert!(parse_ia5_string(&[0x46, 0x6f, 0x80, 0x20, 0x62, 0x61, 0x72]).is_none());
        assert_eq!(
            parse_visible_string(&[0x46, 0x6f, 0x6f, 0x20, 0x62, 0x61, 0x72, 0x7e]).as_deref(),
            Some("Foo bar\x7e")
        );
        assert!(parse_visible_string(&[0x46, 0x6f, 0x7f, 0x20, 0x62, 0x61, 0x72]).is_none());
        assert!(parse_visible_string(&[0x46, 0x6f, 0x1f, 0x20, 0x62, 0x61, 0x72]).is_none());
        assert_eq!(
            parse_printable_string(&[0x46, 0x6f, 0x6f, 0x20, 0x62, 0x61, 0x72]).as_deref(),
            Some("Foo bar")
        );
        assert!(parse_printable_string(&[0x46, 0x6f, 0x5f, 0x20, 0x62, 0x61, 0x72]).is_none());
        assert_eq!(
            parse_teletex_string_as_latin1(&[0x46, 0x6f, 0xd6, 0x20, 0x62, 0x61, 0x72]),
            "FoÖ bar"
        );
        let bmp = [
            0x00, 0x66, 0x00, 0x6f, 0x00, 0x6f, 0x00, 0x62, 0x00, 0x61, 0x00, 0x72,
        ];
        assert_eq!(parse_bmp_string(&bmp).as_deref(), Some("foobar"));
        assert_eq!(
            parse_bmp_string(&[0x27, 0x28, 0x26, 0xa1, 0x2b, 0x50]).as_deref(),
            Some("✨⚡⭐")
        );
        assert!(parse_bmp_string(&[0x00, 0x66, 0x00, 0x6f, 0x00]).is_none());
        assert!(parse_bmp_string(&[0xd8, 0x34, 0xdd, 0x1e]).is_none());
        let utf32: Vec<u8> = "foobar".bytes().flat_map(|b| [0, 0, 0, b]).collect();
        assert_eq!(parse_universal_string(&utf32).as_deref(), Some("foobar"));
        let non_ascii = [
            0x0, 0x1, 0xf4, 0xe, 0x0, 0x0, 0x0, 0x20, 0x0, 0x1, 0xd1, 0x1e, 0x0, 0x0, 0x26, 0x69,
            0x0, 0x0, 0x26, 0x6b,
        ];
        assert_eq!(
            parse_universal_string(&non_ascii).as_deref(),
            Some("🐎 𝄞♩♫")
        );
        assert!(parse_universal_string(&[0x00, 0x00, 0x00, 0x66, 0x00, 0x00]).is_none());
    }
}

//! BoringSSL's CBS and CBB (include/openssl/bytestring.h): reading and writing big-endian integers and
//! length-prefixed children, the encoding TLS's presentation language uses (RFC 8446 §3 Presentation Language).

use crate::mem::crypto_memcmp;

/// A byte string being read (CBS). Each getter consumes what it returns, and answers None, consuming nothing,
/// when the input is too short: bytes a peer sent are input, so running out is the caller's decode_error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cbs<'a> {
    data: &'a [u8],
}

impl<'a> Cbs<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// CBS_mem_equal: whether the remaining bytes equal `data`, compared in constant time (CRYPTO_memcmp) once
    /// the lengths, which are public, agree.
    pub fn mem_equal(&self, data: &[u8]) -> bool {
        self.data.len() == data.len() && crypto_memcmp(self.data, data) == 0
    }

    pub fn get_bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.data.len() < n {
            return None;
        }
        let (head, rest) = self.data.split_at(n);
        self.data = rest;
        Some(head)
    }

    fn get_be(&mut self, n: usize) -> Option<u32> {
        let b = self.get_bytes(n)?;
        Some(b.iter().fold(0, |v, &x| (v << 8) | u32::from(x)))
    }

    pub fn get_u8(&mut self) -> Option<u8> {
        self.get_be(1).map(|v| v as u8)
    }

    pub fn get_u16(&mut self) -> Option<u16> {
        self.get_be(2).map(|v| v as u16)
    }

    pub fn get_u24(&mut self) -> Option<u32> {
        self.get_be(3)
    }

    pub fn get_u32(&mut self) -> Option<u32> {
        self.get_be(4)
    }

    /// CBS_get_u48: six big-endian bytes.
    pub fn get_u48(&mut self) -> Option<u64> {
        let b = self.get_bytes(6)?;
        Some(b.iter().fold(0, |v, &x| (v << 8) | u64::from(x)))
    }

    /// CBS_get_u64: eight big-endian bytes.
    pub fn get_u64(&mut self) -> Option<u64> {
        let b = self.get_bytes(8)?;
        Some(u64::from_be_bytes(b.try_into().expect("eight bytes")))
    }

    fn get_length_prefixed(&mut self, prefix: usize) -> Option<Cbs<'a>> {
        let saved = *self;
        let child = self
            .get_be(prefix)
            .and_then(|len| self.get_bytes(len as usize));
        if child.is_none() {
            *self = saved;
        }
        child.map(Cbs::new)
    }

    pub fn get_u8_length_prefixed(&mut self) -> Option<Cbs<'a>> {
        self.get_length_prefixed(1)
    }

    pub fn get_u16_length_prefixed(&mut self) -> Option<Cbs<'a>> {
        self.get_length_prefixed(2)
    }

    pub fn get_u24_length_prefixed(&mut self) -> Option<Cbs<'a>> {
        self.get_length_prefixed(3)
    }

    /// CBS_get_last_u8.
    pub fn get_last_u8(&mut self) -> Option<u8> {
        let (&last, rest) = self.data.split_last()?;
        self.data = rest;
        Some(last)
    }

    /// CBS_get_asn1_oid_component: one base-128 component, minimally encoded and at most 64 bits.
    fn get_asn1_oid_component(&mut self) -> Option<u64> {
        let saved = *self;
        let mut v: u64 = 0;
        loop {
            let Some(b) = self.get_u8() else {
                *self = saved;
                return None;
            };
            if v >> (64 - 7) != 0 || (v == 0 && b == 0x80) {
                *self = saved;
                return None;
            }
            v = (v << 7) | u64::from(b & 0x7f);
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
    }

    /// parse_asn1_tag: an identifier octet and, for tag numbers of 31 or more, the high-tag-number form
    /// (X.690 §8.1.2 Identifier octets). Tag [UNIVERSAL 0] is reserved and refused.
    fn parse_asn1_tag(&mut self) -> Option<Asn1Tag> {
        let tag_byte = self.get_u8()?;
        let mut tag = (u32::from(tag_byte) & 0xe0) << CBS_ASN1_TAG_SHIFT;
        let mut number = u32::from(tag_byte & 0x1f);
        if number == 0x1f {
            let v = self.get_asn1_oid_component()?;
            if v > u64::from(CBS_ASN1_TAG_NUMBER_MASK) || v < 0x1f {
                return None;
            }
            number = v as u32;
        }
        tag |= number;
        if tag & !CBS_ASN1_CONSTRUCTED == 0 {
            return None;
        }
        Some(tag)
    }

    /// CBS_get_any_asn1_element under DER (X.690 §10.1 Length forms): the whole element, its tag and its
    /// header length. Indefinite and non-minimal lengths, and lengths of more than four octets, are refused.
    pub fn get_any_asn1_element(&mut self) -> Option<(Cbs<'a>, Asn1Tag, usize)> {
        let mut header = *self;
        let tag = header.parse_asn1_tag()?;
        let length_byte = header.get_u8()?;
        let mut header_len = self.len() - header.len();
        let len = if length_byte & 0x80 == 0 {
            usize::from(length_byte)
        } else {
            let num_bytes = usize::from(length_byte & 0x7f);
            if num_bytes == 0 || num_bytes > 4 {
                return None;
            }
            let len = header.get_be(num_bytes)? as usize;
            if len < 128 || len >> ((num_bytes - 1) * 8) == 0 {
                return None;
            }
            header_len += num_bytes;
            len
        };
        let element = self.get_bytes(header_len.checked_add(len)?)?;
        Some((Cbs::new(element), tag, header_len))
    }

    /// cbs_get_asn1: the next element if its tag is `tag`, with or without its header.
    fn get_asn1_impl(&mut self, tag: Asn1Tag, skip_header: bool) -> Option<Cbs<'a>> {
        let saved = *self;
        match self.get_any_asn1_element() {
            Some((mut element, t, header_len)) if t == tag => {
                if skip_header {
                    element.get_bytes(header_len).expect("the header was read");
                }
                Some(element)
            }
            _ => {
                *self = saved;
                None
            }
        }
    }

    /// CBS_get_asn1: the contents of the next element, which must have tag `tag`.
    pub fn get_asn1(&mut self, tag: Asn1Tag) -> Option<Cbs<'a>> {
        self.get_asn1_impl(tag, true)
    }

    /// CBS_get_asn1_element: the next element with its header, which must have tag `tag`.
    pub fn get_asn1_element(&mut self, tag: Asn1Tag) -> Option<Cbs<'a>> {
        self.get_asn1_impl(tag, false)
    }

    /// CBS_peek_asn1_tag.
    pub fn peek_asn1_tag(&self, tag: Asn1Tag) -> bool {
        let mut copy = *self;
        copy.parse_asn1_tag() == Some(tag)
    }

    /// CBS_get_optional_asn1: the contents of the next element if it has tag `tag`, Some(None) if the next
    /// element has another tag, and None if an element with that tag does not parse.
    pub fn get_optional_asn1(&mut self, tag: Asn1Tag) -> Option<Option<Cbs<'a>>> {
        if self.peek_asn1_tag(tag) {
            self.get_asn1(tag).map(Some)
        } else {
            Some(None)
        }
    }

    /// CBS_get_asn1_uint64: the next INTEGER, which must be minimal, non-negative and fit in 64 bits.
    pub fn get_asn1_uint64(&mut self) -> Option<u64> {
        let saved = *self;
        let value = self
            .get_asn1(CBS_ASN1_INTEGER)
            .filter(Cbs::is_unsigned_asn1_integer)
            .and_then(|bytes| {
                bytes.data.iter().try_fold(0u64, |out, &b| {
                    (out >> 56 == 0).then_some((out << 8) | u64::from(b))
                })
            });
        if value.is_none() {
            *self = saved;
        }
        value
    }

    /// CBS_get_asn1_bool: the next BOOLEAN, whose one octet is DER's 0x00 or 0xff.
    pub fn get_asn1_bool(&mut self) -> Option<bool> {
        let saved = *self;
        let value = self
            .get_asn1(CBS_ASN1_BOOLEAN)
            .and_then(|bytes| match bytes.data {
                [0x00] => Some(false),
                [0xff] => Some(true),
                _ => None,
            });
        if value.is_none() {
            *self = saved;
        }
        value
    }

    /// CBS_get_optional_asn1_octet_string: the OCTET STRING explicitly tagged `tag`, if the next element has
    /// that tag (Some(None) otherwise); None when such an element does not hold exactly one OCTET STRING.
    pub fn get_optional_asn1_octet_string(&mut self, tag: Asn1Tag) -> Option<Option<Cbs<'a>>> {
        match self.get_optional_asn1(tag)? {
            None => Some(None),
            Some(mut child) => {
                let out = child.get_asn1(CBS_ASN1_OCTETSTRING)?;
                child.is_empty().then_some(Some(out))
            }
        }
    }

    /// CBS_get_optional_asn1_uint64: the INTEGER explicitly tagged `tag`, or `default_value` when the next
    /// element has another tag; None when such an element does not hold exactly one valid INTEGER.
    pub fn get_optional_asn1_uint64(&mut self, tag: Asn1Tag, default_value: u64) -> Option<u64> {
        match self.get_optional_asn1(tag)? {
            None => Some(default_value),
            Some(mut child) => {
                let out = child.get_asn1_uint64()?;
                child.is_empty().then_some(out)
            }
        }
    }

    /// CBS_get_optional_asn1_bool: the BOOLEAN explicitly tagged `tag`, or `default_value` when the next element
    /// has another tag; None when such an element does not hold exactly one DER BOOLEAN.
    pub fn get_optional_asn1_bool(&mut self, tag: Asn1Tag, default_value: bool) -> Option<bool> {
        match self.get_optional_asn1(tag)? {
            None => Some(default_value),
            Some(mut child) => {
                let out = child.get_asn1_bool()?;
                child.is_empty().then_some(out)
            }
        }
    }

    /// CBS_is_valid_asn1_bitstring: a BIT STRING's contents, whose unused bits number at most 7 and are zero.
    pub fn is_valid_asn1_bitstring(&self) -> bool {
        let mut c = *self;
        match c.get_u8() {
            Some(0) => true,
            Some(unused @ 1..=7) => c
                .get_last_u8()
                .is_some_and(|last| last & ((1 << unused) - 1) == 0),
            _ => false,
        }
    }

    /// CBS_asn1_bitstring_has_bit: whether bit `bit` (0 the most significant of the first octet) is set.
    pub fn asn1_bitstring_has_bit(&self, bit: usize) -> bool {
        let byte_num = (bit >> 3) + 1;
        let bit_num = 7 - (bit & 7);
        self.is_valid_asn1_bitstring()
            && byte_num < self.len()
            && self.data[byte_num] & (1 << bit_num) != 0
    }

    /// CBS_is_valid_asn1_integer: an INTEGER's contents that are minimal (X.690 §8.3.2), and whether the value is
    /// negative; None for an empty or non-minimal encoding.
    pub fn is_valid_asn1_integer(&self) -> Option<bool> {
        match self.data {
            [] => None,
            [0x00, second, ..] if second & 0x80 == 0 => None,
            [0xff, second, ..] if second & 0x80 != 0 => None,
            [first, ..] => Some(first & 0x80 != 0),
        }
    }

    /// CBS_get_ucs2_be: one UCS-2 code unit, which may not be a surrogate (BMPString has none) or otherwise an
    /// invalid code point.
    pub fn get_ucs2_be(&mut self) -> Option<char> {
        let saved = *self;
        let c = self.get_u16().and_then(|c| valid_code_point(u32::from(c)));
        if c.is_none() {
            *self = saved;
        }
        c
    }

    /// CBS_get_utf32_be: one UTF-32 code point, which must be valid.
    pub fn get_utf32_be(&mut self) -> Option<char> {
        let saved = *self;
        let c = self.get_u32().and_then(valid_code_point);
        if c.is_none() {
            *self = saved;
        }
        c
    }

    /// CBS_is_unsigned_asn1_integer: an INTEGER's contents that are minimal (X.690 §8.3.2) and not negative.
    pub fn is_unsigned_asn1_integer(&self) -> bool {
        match self.data {
            [] => false,
            [first, ..] if first & 0x80 != 0 => false,
            [0, second, ..] => second & 0x80 != 0,
            _ => true,
        }
    }

    /// CBS_asn1_oid_to_text: an OBJECT IDENTIFIER's contents in dotted decimal, the first two arcs split from
    /// the first component (X.690 §8.19.4); None if a component is not minimal, overflows or is cut short.
    pub fn asn1_oid_to_text(&self) -> Option<String> {
        let mut copy = *self;
        let v = copy.get_asn1_oid_component()?;
        let mut text = if v >= 80 {
            format!("2.{}", v - 80)
        } else {
            format!("{}.{}", v / 40, v % 40)
        };
        while !copy.is_empty() {
            text += &format!(".{}", copy.get_asn1_oid_component()?);
        }
        Some(text)
    }
}

impl Cbs<'_> {
    /// CBS_get_u64_decimal: the decimal digits at the front, consumed; None without a digit, with a leading
    /// zero before another digit, or on overflow.
    pub fn get_u64_decimal(&mut self) -> Option<u64> {
        let digits = self.data.iter().take_while(|c| c.is_ascii_digit()).count();
        let (text, rest) = self.data.split_at(digits);
        if text.is_empty() || (text.len() > 1 && text[0] == b'0') {
            return None;
        }
        let mut v: u64 = 0;
        for &c in text {
            v = v.checked_mul(10)?.checked_add(u64::from(c - b'0'))?;
        }
        self.data = rest;
        Some(v)
    }

    /// parse_dotted_decimal: one component of an OID in dotted decimal and the dot after it, which must not
    /// end the text.
    fn parse_dotted_decimal(&mut self) -> Option<u64> {
        let v = self.get_u64_decimal()?;
        match self.get_u8() {
            None => Some(v),
            Some(b'.') if !self.is_empty() => Some(v),
            Some(_) => None,
        }
    }

    /// CBS_is_valid_asn1_relative_oid: not empty, and every component minimal and ended. A component of any size
    /// is valid, though asn1_relative_oid_to_text gives none past 64 bits.
    pub fn is_valid_asn1_relative_oid(&self) -> bool {
        let mut prev = 0u8;
        for &v in self.data() {
            // A component starts after an octet whose high bit is clear, and 0x80 cannot start one.
            if prev & 0x80 == 0 && v == 0x80 {
                return false;
            }
            prev = v;
        }
        !self.is_empty() && prev & 0x80 == 0
    }

    /// CBS_asn1_relative_oid_to_text (through CBB_add_asn1_relative_oid_from_der_to_text): a RELATIVE-OID's
    /// contents (X.690 §8.20) in dotted decimal, every component as it is, with no first-arc split; None if it
    /// is empty, or a component is not minimal, overflows or is cut short.
    pub fn asn1_relative_oid_to_text(&self) -> Option<String> {
        let mut copy = *self;
        let mut text = copy.get_asn1_oid_component()?.to_string();
        while !copy.is_empty() {
            text += &format!(".{}", copy.get_asn1_oid_component()?);
        }
        Some(text)
    }
}

/// unicode.cc's is_valid_code_point: a Unicode scalar value (Unicode 15.0.0 §3.4 D9, §3.2 C1) that is not a
/// noncharacter (§3.4 D14): U+FDD0..U+FDEF and the last two of every plane are refused, as BoringSSL's APIs are
/// meant for open interchange such as ASN.1. CBB_add_utf8 encodes what this accepts as `char` does.
fn valid_code_point(v: u32) -> Option<char> {
    if v & 0xfffe == 0xfffe || (0xfdd0..=0xfdef).contains(&v) {
        return None;
    }
    char::from_u32(v)
}

/// A DER tag as BoringSSL's CBS_ASN1_TAG represents it: the class and constructed bits of the identifier
/// octet shifted to the top byte, over the tag number.
pub type Asn1Tag = u32;
const CBS_ASN1_TAG_SHIFT: u32 = 24;
const CBS_ASN1_TAG_NUMBER_MASK: u32 = (1 << (5 + CBS_ASN1_TAG_SHIFT)) - 1;
pub const CBS_ASN1_CONSTRUCTED: Asn1Tag = 0x20 << CBS_ASN1_TAG_SHIFT;
pub const CBS_ASN1_APPLICATION: Asn1Tag = 0x40 << CBS_ASN1_TAG_SHIFT;
pub const CBS_ASN1_CONTEXT_SPECIFIC: Asn1Tag = 0x80 << CBS_ASN1_TAG_SHIFT;
pub const CBS_ASN1_PRIVATE: Asn1Tag = 0xc0 << CBS_ASN1_TAG_SHIFT;
pub const CBS_ASN1_BOOLEAN: Asn1Tag = 0x1;
pub const CBS_ASN1_INTEGER: Asn1Tag = 0x2;
pub const CBS_ASN1_BITSTRING: Asn1Tag = 0x3;
pub const CBS_ASN1_OCTETSTRING: Asn1Tag = 0x4;
pub const CBS_ASN1_NULL: Asn1Tag = 0x5;
pub const CBS_ASN1_OBJECT: Asn1Tag = 0x6;
pub const CBS_ASN1_ENUMERATED: Asn1Tag = 0xa;
pub const CBS_ASN1_UTF8STRING: Asn1Tag = 0xc;
pub const CBS_ASN1_RELATIVE_OID: Asn1Tag = 0xd;
pub const CBS_ASN1_SEQUENCE: Asn1Tag = 0x10 | CBS_ASN1_CONSTRUCTED;
pub const CBS_ASN1_SET: Asn1Tag = 0x11 | CBS_ASN1_CONSTRUCTED;
pub const CBS_ASN1_PRINTABLESTRING: Asn1Tag = 0x13;
pub const CBS_ASN1_T61STRING: Asn1Tag = 0x14;
pub const CBS_ASN1_IA5STRING: Asn1Tag = 0x16;
pub const CBS_ASN1_UTCTIME: Asn1Tag = 0x17;
pub const CBS_ASN1_GENERALIZEDTIME: Asn1Tag = 0x18;
pub const CBS_ASN1_UNIVERSALSTRING: Asn1Tag = 0x1c;
pub const CBS_ASN1_BMPSTRING: Asn1Tag = 0x1e;

/// CBB_flush's failure (ERR_R_OVERFLOW): a child longer than its length prefix or ASN.1 length can state.
/// Every caller handles it, as BoringSSL's check CBB_flush; a Cbb whose add failed is not written to again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CbbError;

pub type CbbResult = Result<(), CbbError>;

/// What a child's closure returns: nothing, when it writes only fixed-size values, or the result of its own
/// length-prefixed or ASN.1 children.
pub trait CbbBody {
    fn into_result(self) -> CbbResult;
}

impl CbbBody for () {
    fn into_result(self) -> CbbResult {
        Ok(())
    }
}

impl CbbBody for CbbResult {
    fn into_result(self) -> CbbResult {
        self
    }
}

/// A byte string under construction. A length-prefixed child is written through a closure, so its prefix is
/// filled when the closure returns and no child outlives its parent.
#[derive(Default)]
pub struct Cbb {
    bytes: Vec<u8>,
}

impl Cbb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn add_u8(&mut self, v: u8) {
        self.bytes.push(v);
    }

    pub fn add_u16(&mut self, v: u16) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    pub fn add_u32(&mut self, v: u32) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// CBB_add_u64: eight big-endian bytes.
    pub fn add_u64(&mut self, v: u64) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    pub fn add_bytes(&mut self, b: &[u8]) {
        self.bytes.extend_from_slice(b);
    }

    pub fn add_zeros(&mut self, n: usize) {
        self.bytes.resize(self.bytes.len() + n, 0);
    }

    pub fn add_u8_length_prefixed<B: CbbBody>(
        &mut self,
        f: impl FnOnce(&mut Cbb) -> B,
    ) -> CbbResult {
        self.add_length_prefixed(1, f)
    }

    pub fn add_u16_length_prefixed<B: CbbBody>(
        &mut self,
        f: impl FnOnce(&mut Cbb) -> B,
    ) -> CbbResult {
        self.add_length_prefixed(2, f)
    }

    pub fn add_u24_length_prefixed<B: CbbBody>(
        &mut self,
        f: impl FnOnce(&mut Cbb) -> B,
    ) -> CbbResult {
        self.add_length_prefixed(3, f)
    }

    /// CBB_add_asn1: an element with tag `tag` whose contents `f` writes: the identifier octets, in the
    /// high-tag-number form from 31 on (X.690 §8.1.2), then the length in DER's minimal definite form
    /// (§8.1.3, §10.1), at most four octets and below 0xffffffff as CBB_flush allows. A longer element, or a
    /// failing child, writes nothing and fails.
    pub fn add_asn1<B: CbbBody>(
        &mut self,
        tag: Asn1Tag,
        f: impl FnOnce(&mut Cbb) -> B,
    ) -> CbbResult {
        let mut child = Cbb::new();
        f(&mut child).into_result()?;
        let len = u32::try_from(child.bytes.len())
            .ok()
            .filter(|&len| len <= 0xffff_fffe)
            .ok_or(CbbError)?;
        let tag_bits = u8::try_from((tag >> CBS_ASN1_TAG_SHIFT) & 0xe0)
            .expect("the class and constructed bits");
        let tag_number = tag & CBS_ASN1_TAG_NUMBER_MASK;
        if tag_number >= 0x1f {
            self.add_u8(tag_bits | 0x1f);
            self.add_base128_integer(u64::from(tag_number));
        } else {
            self.add_u8(tag_bits | u8::try_from(tag_number).expect("below 0x1f"));
        }
        if len < 0x80 {
            self.add_u8(u8::try_from(len).expect("below 0x80"));
        } else {
            let octets = len.to_be_bytes();
            let first = octets
                .iter()
                .position(|&b| b != 0)
                .expect("a length of 0x80 or more");
            self.add_u8(0x80 | u8::try_from(4 - first).expect("at most four octets"));
            self.add_bytes(&octets[first..]);
        }
        self.bytes.extend_from_slice(&child.bytes);
        Ok(())
    }

    /// CBB_add_asn1_uint64: `value` as a DER INTEGER, minimal, with a leading zero octet where its high bit
    /// would otherwise read as a sign. At most nine octets, so it cannot fail.
    pub fn add_asn1_uint64(&mut self, value: u64) {
        self.add_asn1(CBS_ASN1_INTEGER, |child| {
            let bytes = value.to_be_bytes();
            let first = bytes
                .iter()
                .position(|&b| b != 0)
                .unwrap_or(bytes.len() - 1);
            if bytes[first] & 0x80 != 0 {
                child.add_u8(0);
            }
            child.add_bytes(&bytes[first..]);
        })
        .expect("nine octets fit a one-octet ASN.1 length");
    }

    /// CBB_add_asn1_octet_string: `data` as an OCTET STRING.
    pub fn add_asn1_octet_string(&mut self, data: &[u8]) -> CbbResult {
        self.add_asn1(CBS_ASN1_OCTETSTRING, |child| child.add_bytes(data))
    }

    /// CBB_add_asn1_bool: DER's BOOLEAN, 0xff for true.
    pub fn add_asn1_bool(&mut self, value: bool) {
        self.add_asn1(CBS_ASN1_BOOLEAN, |child| {
            child.add_u8(if value { 0xff } else { 0 })
        })
        .expect("one octet fits a one-octet ASN.1 length");
    }

    /// CBB_add_asn1_element: an element of tag `tag` whose contents are `data`.
    pub fn add_asn1_element(&mut self, tag: Asn1Tag, data: &[u8]) -> CbbResult {
        self.add_asn1(tag, |child| child.add_bytes(data))
    }

    /// add_base128_integer: `v` big-endian in base 128, the high bit set on every byte but the last; zero is
    /// one byte.
    fn add_base128_integer(&mut self, v: u64) {
        let len = (1..=10)
            .find(|&n| n == 10 || v >> (7 * n) == 0)
            .expect("u64 fits ten base-128 digits");
        for i in (0..len).rev() {
            let byte = u8::try_from((v >> (7 * i)) & 0x7f).expect("seven bits");
            self.add_u8(if i == 0 { byte } else { byte | 0x80 });
        }
    }

    /// CBB_add_asn1_oid_from_text: the contents of the OBJECT IDENTIFIER `text` names in dotted decimal, at
    /// least two components with the first two folded as 40 * a + b (X.690 §8.19.4). False, writing nothing,
    /// for a text that is not one.
    pub fn add_asn1_oid_from_text(&mut self, text: &[u8]) -> bool {
        let mut cbs = Cbs::new(text);
        let (Some(a), Some(b)) = (cbs.parse_dotted_decimal(), cbs.parse_dotted_decimal()) else {
            return false;
        };
        if a > 2 || (a < 2 && b > 39) || b > u64::MAX - 80 {
            return false;
        }
        let mut contents = Cbb::new();
        contents.add_base128_integer(40 * a + b);
        while !cbs.is_empty() {
            let Some(v) = cbs.parse_dotted_decimal() else {
                return false;
            };
            contents.add_base128_integer(v);
        }
        self.bytes.extend_from_slice(&contents.bytes);
        true
    }

    /// CBB_flush_asn1_set_of: sorts the elements written so far into DER's SET OF order (X.690 §11.6),
    /// ascending by encoding, a prefix first. The contents are elements this codebase wrote, so one that does
    /// not parse is a broken invariant.
    pub fn flush_asn1_set_of(&mut self) {
        let copy = self.bytes.clone();
        let mut cbs = Cbs::new(&copy);
        let mut children = Vec::new();
        while !cbs.is_empty() {
            let (element, _, _) = cbs
                .get_any_asn1_element()
                .expect("a SET OF's contents are DER elements");
            children.push(element.data());
        }
        children.sort();
        self.bytes = children.concat();
    }

    /// CBB_flush's length check: a child too long for its prefix, which input can make, or a failing child,
    /// writes nothing and fails.
    fn add_length_prefixed<B: CbbBody>(
        &mut self,
        prefix: usize,
        f: impl FnOnce(&mut Cbb) -> B,
    ) -> CbbResult {
        let mut child = Cbb::new();
        f(&mut child).into_result()?;
        let len = child.bytes.len();
        if len >= 1usize << (8 * prefix) {
            return Err(CbbError);
        }
        self.bytes
            .extend_from_slice(&(len as u32).to_be_bytes()[4 - prefix..]);
        self.bytes.extend_from_slice(&child.bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{CBS_ASN1_BOOLEAN, CBS_ASN1_INTEGER, CBS_ASN1_SEQUENCE, Cbb, CbbError, Cbs};

    /// CBBTest.AddOIDFromText's text rows: each valid text's contents and their round trip, and each invalid
    /// text refused.
    #[test]
    fn add_oid_from_text() {
        let valid: &[(&str, &[u8])] = &[
            ("0.0", &[0x00]),
            ("0.2.3.4", &[0x2, 0x3, 0x4]),
            ("1.2.3.4", &[0x2a, 0x3, 0x4]),
            ("2.2.3.4", &[0x52, 0x3, 0x4]),
            (
                "1.2.840.113554.4.1.72585",
                &[
                    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09,
                ],
            ),
            ("0.39", &[0x27]),
            ("1.0", &[0x28]),
            ("1.39", &[0x4f]),
            ("2.0", &[0x50]),
            ("2.1", &[0x51]),
            ("2.40", &[0x78]),
            (
                "1.2.18446744073709551615",
                &[
                    0x2a, 0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
                ],
            ),
            (
                "2.18446744073709551535",
                &[0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
            ),
        ];
        for &(text, der) in valid {
            let mut cbb = Cbb::new();
            assert!(cbb.add_asn1_oid_from_text(text.as_bytes()), "{text}");
            assert_eq!(cbb.into_bytes(), der, "{text}");
            assert_eq!(Cbs::new(der).asn1_oid_to_text().as_deref(), Some(text));
        }
        let invalid = [
            "0.40",
            "1.40",
            "3.1",
            "",
            ".1.2.3.4.5",
            "1..2.3.4.5",
            "1.2.3.4.5.",
            "1",
            "00.1.2.3.4",
            "01.1.2.3.4",
            "1.2.18446744073709551616",
            "2.18446744073709551536",
        ];
        for text in invalid {
            let mut cbb = Cbb::new();
            assert!(!cbb.add_asn1_oid_from_text(text.as_bytes()), "{text}");
            assert!(cbb.is_empty(), "{text}");
        }
    }

    /// CBSTest.GetU64Decimal.
    #[test]
    fn get_u64_decimal() {
        let valid: &[(u64, &str)] = &[
            (0, "0"),
            (1, "1"),
            (123456, "123456"),
            (18446744073709551615, "18446744073709551615"),
        ];
        for &(val, text) in valid {
            let mut cbs = Cbs::new(text.as_bytes());
            assert_eq!(cbs.get_u64_decimal(), Some(val), "{text}");
            assert!(cbs.is_empty());
            let with_z = format!("{text}Z");
            let mut cbs = Cbs::new(with_z.as_bytes());
            assert_eq!(cbs.get_u64_decimal(), Some(val), "{text}Z");
            assert_eq!(cbs.data(), b"Z");
        }
        for invalid in [
            "",
            "nope",
            "-1",
            "18446744073709551616",
            "18446744073709551620",
        ] {
            assert_eq!(
                Cbs::new(invalid.as_bytes()).get_u64_decimal(),
                None,
                "{invalid}"
            );
        }
    }

    /// CBBTest.StickyError's length-prefix half: a child too long for its prefix fails, here leaving the parent
    /// as it was, and a failing grandchild fails each enclosing add.
    #[test]
    fn length_prefix_overflow_fails() {
        let mut cbb = Cbb::new();
        cbb.add_u8(7);
        assert_eq!(
            cbb.add_u8_length_prefixed(|c| c.add_bytes(&[0; 256])),
            Err(CbbError)
        );
        assert_eq!(
            cbb.add_u16_length_prefixed(|c| c.add_zeros(1 << 16)),
            Err(CbbError)
        );
        assert_eq!(
            cbb.add_u24_length_prefixed(|c| c.add_zeros(1 << 24)),
            Err(CbbError)
        );
        assert_eq!(
            cbb.add_u16_length_prefixed(|c| {
                c.add_u8(1);
                c.add_u8_length_prefixed(|c| c.add_bytes(&[0; 256]))
            }),
            Err(CbbError)
        );
        assert_eq!(
            cbb.add_asn1(CBS_ASN1_SEQUENCE, |c| c
                .add_u8_length_prefixed(|c| c.add_zeros(256))),
            Err(CbbError)
        );
        assert_eq!(cbb.into_bytes(), [7]);
        let mut cbb = Cbb::new();
        cbb.add_u8_length_prefixed(|c| c.add_bytes(&[0; 255]))
            .unwrap();
        cbb.add_u16_length_prefixed(|c| c.add_zeros(0xffff))
            .unwrap();
        assert_eq!(cbb.len(), 1 + 255 + 2 + 0xffff);
    }

    /// crypto/bytestring/bytestring_test.cc's CBSTest.ASN1Uint64, its CBB_add_asn1_uint64 half: kASN1Uint64Tests.
    #[test]
    fn add_asn1_uint64() {
        let tests: [(u64, &[u8]); 7] = [
            (0, b"\x02\x01\x00"),
            (1, b"\x02\x01\x01"),
            (127, b"\x02\x01\x7f"),
            (128, b"\x02\x02\x00\x80"),
            (0xdeadbeef, b"\x02\x05\x00\xde\xad\xbe\xef"),
            (
                0x0102030405060708,
                b"\x02\x08\x01\x02\x03\x04\x05\x06\x07\x08",
            ),
            (u64::MAX, b"\x02\x09\x00\xff\xff\xff\xff\xff\xff\xff\xff"),
        ];
        for (value, encoding) in tests {
            let mut cbb = Cbb::new();
            cbb.add_asn1_uint64(value);
            assert_eq!(cbb.into_bytes(), encoding, "{value}");
        }
    }

    /// CBSTest.ASN1Uint64, its CBS_get_asn1_uint64 half: kASN1Uint64Tests and kASN1InvalidUint64Tests.
    #[test]
    fn get_asn1_uint64() {
        let tests: [(u64, &[u8]); 7] = [
            (0, b"\x02\x01\x00"),
            (1, b"\x02\x01\x01"),
            (127, b"\x02\x01\x7f"),
            (128, b"\x02\x02\x00\x80"),
            (0xdeadbeef, b"\x02\x05\x00\xde\xad\xbe\xef"),
            (
                0x0102030405060708,
                b"\x02\x08\x01\x02\x03\x04\x05\x06\x07\x08",
            ),
            (u64::MAX, b"\x02\x09\x00\xff\xff\xff\xff\xff\xff\xff\xff"),
        ];
        for (value, encoding) in tests {
            let mut cbs = Cbs::new(encoding);
            assert_eq!(cbs.get_asn1_uint64(), Some(value));
            assert!(cbs.is_empty());
            let child = Cbs::new(encoding).get_asn1(CBS_ASN1_INTEGER).unwrap();
            assert_eq!(child.is_valid_asn1_integer(), Some(false));
            assert!(child.is_unsigned_asn1_integer());
        }
        // (encoding, whether it is a valid unsigned INTEGER too large for 64 bits)
        let invalid: [(&[u8], bool); 5] = [
            // Bad tag.
            (b"\x03\x01\x00", false),
            // Empty contents.
            (b"\x02\x00", false),
            // Negative number.
            (b"\x02\x01\x80", false),
            // Overflow.
            (b"\x02\x09\x01\x00\x00\x00\x00\x00\x00\x00\x00", true),
            // Leading zeros.
            (b"\x02\x02\x00\x01", false),
        ];
        for (encoding, overflow) in invalid {
            assert_eq!(Cbs::new(encoding).get_asn1_uint64(), None);
            if let Some(child) = Cbs::new(encoding).get_asn1(CBS_ASN1_INTEGER) {
                assert_eq!(child.is_unsigned_asn1_integer(), overflow);
            }
        }
    }

    /// CBSTest.GetOptionalASN1Bool.
    #[test]
    fn get_optional_asn1_bool() {
        let tag = 0x0a;
        assert_eq!(
            Cbs::new(&[]).get_optional_asn1_bool(tag, false),
            Some(false)
        );
        let k_true = [0x0a, 3, CBS_ASN1_BOOLEAN as u8, 1, 0xff];
        assert_eq!(
            Cbs::new(&k_true).get_optional_asn1_bool(tag, false),
            Some(true)
        );
        let k_false = [0x0a, 3, CBS_ASN1_BOOLEAN as u8, 1, 0x00];
        assert_eq!(
            Cbs::new(&k_false).get_optional_asn1_bool(tag, true),
            Some(false)
        );
        let k_invalid = [0x0a, 3, CBS_ASN1_BOOLEAN as u8, 1, 0x01];
        assert_eq!(Cbs::new(&k_invalid).get_optional_asn1_bool(tag, true), None);
    }

    /// CBBTest.AddRelativeOIDFromText, its CBS_asn1_relative_oid_to_text half: kValidOIDs and kInvalidDER.
    #[test]
    fn asn1_relative_oid_to_text() {
        let valid: [(&str, &[u8]); 8] = [
            ("0", &[0x00]),
            ("128", &[0x81, 0x00]),
            ("128.129", &[0x81, 0x00, 0x81, 0x01]),
            ("0.2.3.4", &[0x0, 0x2, 0x3, 0x4]),
            ("1.2.3.4", &[0x1, 0x2, 0x3, 0x4]),
            ("127.2.3.4", &[0x7f, 0x2, 0x3, 0x4]),
            (
                "1.2.840.113554.4.1.72585",
                &[
                    0x1, 0x2, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09,
                ],
            ),
            (
                "1.2.18446744073709551615",
                &[
                    0x1, 0x2, 0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
                ],
            ),
        ];
        for (text, der) in valid {
            assert_eq!(
                Cbs::new(der).asn1_relative_oid_to_text().as_deref(),
                Some(text)
            );
            assert!(Cbs::new(der).is_valid_asn1_relative_oid(), "{text}");
        }
        let invalid: [&[u8]; 4] = [
            &[],
            &[0x80, 0x01],
            &[0x83],
            &[
                0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09, 0x82, 0x80, 0x80, 0x80,
                0x80, 0x80, 0x80, 0x80, 0x80, 0x00,
            ],
        ];
        for (der, valid) in invalid.iter().zip([false, false, false, true]) {
            assert_eq!(Cbs::new(der).is_valid_asn1_relative_oid(), valid);
        }
        for der in invalid {
            assert_eq!(
                Cbs::new(der).asn1_relative_oid_to_text(),
                None,
                "{der:02x?}"
            );
        }
    }

    /// CBSTest.GetUint's CBS_get_u48 and CBBTest.Basic's CBB_add_u64, at the offsets those tests read and write
    /// them.
    #[test]
    fn u48_and_u64() {
        let data: Vec<u8> = (1..=26).collect();
        let mut c = Cbs::new(&data);
        c.get_bytes(10).unwrap();
        assert_eq!(c.get_u48(), Some(0xb0c0d0e0f10));
        let mut short = Cbs::new(&data[..5]);
        assert_eq!(short.get_u48(), None);
        assert_eq!(short.len(), 5);
        let mut cbb = Cbb::new();
        cbb.add_u64(0xb0c0d0e0f101112);
        assert_eq!(
            cbb.into_bytes(),
            [0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x12]
        );
    }

    #[test]
    fn reads() {
        let mut c = Cbs::new(&[0, 10, 2, b'h', b'2', 0, 0, 4, 1, 2, 3, 4]);
        let mut outer = c.get_u16_length_prefixed().unwrap();
        assert!(c.is_empty());
        assert_eq!(outer.get_u8_length_prefixed().unwrap().data(), b"h2");
        let mut inner = outer.get_u24_length_prefixed().unwrap();
        assert_eq!(inner.get_u32(), Some(0x0102_0304));
        assert_eq!(inner.get_u8(), None);
        let mut short = Cbs::new(&[0, 3, 1]);
        assert_eq!(short.get_u16_length_prefixed(), None);
        assert_eq!(short.len(), 3, "a failed read consumes nothing");
        assert_eq!(short.get_u24(), Some(0x0301));
    }

    #[test]
    fn prefixes() {
        let mut c = Cbb::new();
        c.add_u16_length_prefixed(|c| {
            c.add_u8_length_prefixed(|c| c.add_bytes(b"h2")).unwrap();
            c.add_u24_length_prefixed(|c| c.add_u32(0x0102_0304))
                .unwrap();
        })
        .unwrap();
        assert_eq!(c.into_bytes(), [0, 10, 2, b'h', b'2', 0, 0, 4, 1, 2, 3, 4]);
    }

    #[test]
    fn der() {
        use super::*;
        let mut c = Cbs::new(&[0x30, 0x03, 0x02, 0x01, 0x05, 0xff]);
        let mut seq = c.get_asn1(CBS_ASN1_SEQUENCE).unwrap();
        assert_eq!(c.data(), [0xff]);
        assert!(!seq.peek_asn1_tag(CBS_ASN1_SEQUENCE));
        assert_eq!(seq.get_asn1(CBS_ASN1_INTEGER).unwrap().data(), [5]);
        let long = [&[0x04, 0x81, 0x80][..], &[0u8; 128]].concat();
        assert_eq!(
            Cbs::new(&long)
                .get_asn1(CBS_ASN1_OCTETSTRING)
                .unwrap()
                .len(),
            128
        );
        for bad in [
            &[0x04, 0x81, 0x05, 0, 0, 0, 0, 0][..], // a short length in long form
            &[0x04, 0x82, 0x00, 0x80],              // a leading zero length octet
            &[0x04, 0x80],                          // indefinite
            &[0x00, 0x00],                          // [UNIVERSAL 0]
            &[0x1f, 0x05, 0x00],                    // a low tag number in high form
            &[0x04, 0x02, 0x00],                    // truncated
        ] {
            let mut c = Cbs::new(bad);
            assert_eq!(c.get_any_asn1_element(), None, "{bad:x?}");
            assert_eq!(c.len(), bad.len(), "a failed read consumes nothing");
        }
        let mut high = Cbs::new(&[0x9f, 0x81, 0x00, 0x00]);
        assert_eq!(
            high.get_any_asn1_element().map(|e| e.1),
            Some(CBS_ASN1_CONTEXT_SPECIFIC | 128)
        );
        let mut opt = Cbs::new(&[0x02, 0x01, 0x00]);
        assert_eq!(opt.get_optional_asn1(CBS_ASN1_CONTEXT_SPECIFIC), Some(None));
        assert!(Cbs::new(&[0x00]).is_unsigned_asn1_integer());
        assert!(Cbs::new(&[0x00, 0x80]).is_unsigned_asn1_integer());
        assert!(!Cbs::new(&[0x00, 0x7f]).is_unsigned_asn1_integer());
        assert!(!Cbs::new(&[0x80]).is_unsigned_asn1_integer());
        // KeyUsage digitalSignature (bit 0) and keyEncipherment (bit 2): 03 02 05 a0.
        let ku = Cbs::new(&[0x05, 0xa0]);
        assert!(
            ku.asn1_bitstring_has_bit(0)
                && ku.asn1_bitstring_has_bit(2)
                && !ku.asn1_bitstring_has_bit(1)
        );
        assert!(!Cbs::new(&[0x05, 0xa1]).is_valid_asn1_bitstring());
        assert!(!Cbs::new(&[0x08]).is_valid_asn1_bitstring());
    }

    /// crypto/bytestring/bytestring_test.cc at 7968531b, CBBTest.ASN1.
    #[test]
    fn add_asn1() {
        use super::{
            CBS_ASN1_APPLICATION, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC,
            CBS_ASN1_PRIVATE, CBS_ASN1_SEQUENCE,
        };
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |c| c.add_bytes(&[1, 2, 3]))
            .unwrap();
        cbb.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 4, |c| {
            c.add_bytes(&[4, 5, 6])
        })
        .unwrap();
        cbb.add_asn1(CBS_ASN1_APPLICATION | 30, |c| c.add_bytes(&[7, 8, 9]))
            .unwrap();
        cbb.add_asn1(CBS_ASN1_APPLICATION | 31, |c| c.add_bytes(&[10, 11, 12]))
            .unwrap();
        cbb.add_asn1(CBS_ASN1_PRIVATE | CBS_ASN1_CONSTRUCTED | 0x1fff_ffff, |c| {
            c.add_bytes(&[13, 14, 15])
        })
        .unwrap();
        assert_eq!(
            cbb.into_bytes(),
            [
                0x30, 3, 1, 2, 3, 0xa4, 3, 4, 5, 6, 0x5e, 3, 7, 8, 9, 0x5f, 0x1f, 3, 10, 11, 12,
                0xff, 0x81, 0xff, 0xff, 0xff, 0x7f, 3, 13, 14, 15
            ]
        );

        let test_data = vec![0x42u8; 100_000];
        for (len, header) in [
            (130, &[0x30, 0x81, 0x82][..]),
            (1000, &[0x30, 0x82, 0x03, 0xe8]),
        ] {
            let mut cbb = Cbb::new();
            cbb.add_asn1(CBS_ASN1_SEQUENCE, |c| c.add_bytes(&test_data[..len]))
                .unwrap();
            let out = cbb.into_bytes();
            assert_eq!(&out[..header.len()], header);
            assert_eq!(&out[header.len()..], &test_data[..len]);
        }
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |c| {
            c.add_asn1(CBS_ASN1_SEQUENCE, |c| c.add_bytes(&test_data))
        })
        .unwrap();
        let out = cbb.into_bytes();
        assert_eq!(
            &out[..10],
            [0x30, 0x83, 0x01, 0x86, 0xa5, 0x30, 0x83, 0x01, 0x86, 0xa0]
        );
        assert_eq!(&out[10..], test_data.as_slice());
    }

    /// CBBTest.FlushASN1SetOf.
    #[test]
    fn flush_asn1_set_of() {
        use super::CBS_ASN1_SET;
        for (input, output) in [
            (vec![], vec![]),
            (vec![0x30, 0x00], vec![0x30, 0x00]),
            (vec![0x30, 0x00, 0x30, 0x00], vec![0x30, 0x00, 0x30, 0x00]),
            (
                vec![
                    0x30, 0x02, 0x00, 0x00, 0x30, 0x00, 0x01, 0x00, 0x30, 0x02, 0x00, 0x00, 0x30,
                    0x03, 0x00, 0x00, 0x00, 0x30, 0x00, 0x30, 0x03, 0x00, 0x00, 0x01, 0x30, 0x01,
                    0x00, 0x01, 0x01, 0x00,
                ],
                vec![
                    0x01, 0x00, 0x01, 0x01, 0x00, 0x30, 0x00, 0x30, 0x00, 0x30, 0x01, 0x00, 0x30,
                    0x02, 0x00, 0x00, 0x30, 0x02, 0x00, 0x00, 0x30, 0x03, 0x00, 0x00, 0x00, 0x30,
                    0x03, 0x00, 0x00, 0x01,
                ],
            ),
        ] {
            let mut cbb = Cbb::new();
            cbb.add_asn1(CBS_ASN1_SET, |child| {
                child.add_bytes(&input);
                child.flush_asn1_set_of();
                assert_eq!(child.bytes, output);
                child.flush_asn1_set_of();
                assert_eq!(child.bytes, output, "idempotent");
            })
            .unwrap();
            assert_eq!(cbb.into_bytes()[0], 0x31);
        }
        for input in [
            &[0x30][..],
            &[0x30, 0x01],
            &[0x30, 0x00, 0x30, 0x00, 0x30, 0x01],
        ] {
            let refused = std::panic::catch_unwind(|| {
                let mut cbb = Cbb::new();
                cbb.add_bytes(input);
                cbb.flush_asn1_set_of();
            });
            assert!(refused.is_err(), "{input:02x?}");
        }
    }

    /// crypto/bytestring/bytestring_test.cc at 7968531b, CBBTest.AddOIDFromText's CBS_asn1_oid_to_text half.
    #[test]
    fn asn1_oid_to_text() {
        for (text, der) in [
            ("0.0", &[0x00][..]),
            ("0.2.3.4", &[0x2, 0x3, 0x4]),
            ("1.2.3.4", &[0x2a, 0x3, 0x4]),
            ("2.2.3.4", &[0x52, 0x3, 0x4]),
            (
                "1.2.840.113554.4.1.72585",
                &[
                    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09,
                ],
            ),
            ("0.39", &[0x27]),
            ("1.0", &[0x28]),
            ("1.39", &[0x4f]),
            ("2.0", &[0x50]),
            ("2.1", &[0x51]),
            ("2.40", &[0x78]),
            (
                "1.2.18446744073709551615",
                &[
                    0x2a, 0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
                ],
            ),
            (
                "2.18446744073709551535",
                &[0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f],
            ),
        ] {
            assert_eq!(Cbs::new(der).asn1_oid_to_text().as_deref(), Some(text));
        }
        for der in [
            &[][..],
            &[0x80, 0x01],
            &[0x01, 0x02, 0x83],
            &[
                0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x04, 0x01, 0x84, 0xb7, 0x09, 0x82, 0x80, 0x80,
                0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00,
            ],
        ] {
            assert_eq!(Cbs::new(der).asn1_oid_to_text(), None, "{der:02x?}");
        }
    }
}

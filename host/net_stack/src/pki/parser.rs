//! der::Parser (BoringSSL pki/parser.cc): reads a DER encoding element by element (X.690 §8.1 General rules
//! for encoding, under §10's DER restrictions), each read either consuming one whole element or nothing.

use super::parse_values::{
    BitString, GeneralizedTime, parse_bit_string, parse_generalized_time, parse_uint8, parse_uint64,
};
use crate::ssl::bytestring::{
    Asn1Tag, CBS_ASN1_BITSTRING, CBS_ASN1_CONSTRUCTED, CBS_ASN1_GENERALIZEDTIME, CBS_ASN1_INTEGER,
    CBS_ASN1_SEQUENCE, Cbs,
};

/// A cursor over DER elements. `advance_len` is the length of the element the last peek found, which advance
/// consumes; zero when nothing was peeked.
#[derive(Clone, Copy, Debug)]
pub struct Parser<'a> {
    cbs: Cbs<'a>,
    advance_len: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Self {
            cbs: Cbs::new(input),
            advance_len: 0,
        }
    }

    /// PeekTagAndValue: the next element's tag and contents, without consuming it; None if it does not
    /// parse as DER.
    pub fn peek_tag_and_value(&mut self) -> Option<(Asn1Tag, &'a [u8])> {
        let mut peeker = self.cbs;
        let (mut element, tag, header_len) = peeker.get_any_asn1_element()?;
        let element_len = element.len();
        element.get_bytes(header_len)?;
        self.advance_len = element_len;
        Some((tag, element.data()))
    }

    /// Advance: consumes the element the last peek found; false when there is none.
    pub fn advance(&mut self) -> bool {
        if self.advance_len == 0 {
            return false;
        }
        let ok = self.cbs.get_bytes(self.advance_len).is_some();
        self.advance_len = 0;
        ok
    }

    /// RemainingBytes: what has not been consumed.
    pub fn remaining_bytes(&self) -> &'a [u8] {
        self.cbs.data()
    }

    pub fn has_more(&self) -> bool {
        !self.cbs.is_empty()
    }

    /// ReadRawTLV: the next element whole, its tag and length included.
    pub fn read_raw_tlv(&mut self) -> Option<&'a [u8]> {
        self.cbs.get_any_asn1_element().map(|(e, _, _)| e.data())
    }

    /// ReadTagAndValue: the next element's tag and contents, consumed.
    pub fn read_tag_and_value(&mut self) -> Option<(Asn1Tag, &'a [u8])> {
        let read = self.peek_tag_and_value()?;
        assert!(self.advance(), "a peeked element advances");
        Some(read)
    }

    /// ReadOptionalTag: the next element's contents if its tag is `tag`, consumed; Some(None), consuming
    /// nothing, at the end or for another tag; None if the next element does not parse.
    pub fn read_optional_tag(&mut self, tag: Asn1Tag) -> Option<Option<&'a [u8]>> {
        if !self.has_more() {
            return Some(None);
        }
        let (actual, value) = self.peek_tag_and_value()?;
        if actual == tag {
            assert!(self.advance(), "a peeked element advances");
            Some(Some(value))
        } else {
            self.advance_len = 0;
            Some(None)
        }
    }

    /// SkipOptionalTag: read_optional_tag, answering only whether the element was there.
    pub fn skip_optional_tag(&mut self, tag: Asn1Tag) -> Option<bool> {
        self.read_optional_tag(tag).map(|v| v.is_some())
    }

    /// ReadTag: the next element's contents, which must have tag `tag`; nothing is consumed otherwise.
    pub fn read_tag(&mut self, tag: Asn1Tag) -> Option<&'a [u8]> {
        match self.peek_tag_and_value()? {
            (actual, value) if actual == tag => {
                assert!(self.advance(), "a peeked element advances");
                Some(value)
            }
            _ => None,
        }
    }

    /// SkipTag: consumes the next element if it has tag `tag`.
    pub fn skip_tag(&mut self, tag: Asn1Tag) -> bool {
        self.read_tag(tag).is_some()
    }

    /// ReadConstructed: a parser over the contents of the next element, which must be constructed and have tag
    /// `tag`.
    pub fn read_constructed(&mut self, tag: Asn1Tag) -> Option<Parser<'a>> {
        if tag & CBS_ASN1_CONSTRUCTED == 0 {
            return None;
        }
        self.read_tag(tag).map(Parser::new)
    }

    /// ReadSequence: read_constructed for a SEQUENCE.
    pub fn read_sequence(&mut self) -> Option<Parser<'a>> {
        self.read_constructed(CBS_ASN1_SEQUENCE)
    }

    /// ReadUint8: an INTEGER of at most 0xff.
    pub fn read_uint8(&mut self) -> Option<u8> {
        parse_uint8(self.read_tag(CBS_ASN1_INTEGER)?)
    }

    /// ReadUint64: a non-negative INTEGER that fits in 64 bits.
    pub fn read_uint64(&mut self) -> Option<u64> {
        parse_uint64(self.read_tag(CBS_ASN1_INTEGER)?)
    }

    /// ReadBitString: a BIT STRING (parse_bit_string). Its element is consumed even when its contents are
    /// refused, as BoringSSL's is.
    pub fn read_bit_string(&mut self) -> Option<BitString<'a>> {
        parse_bit_string(self.read_tag(CBS_ASN1_BITSTRING)?)
    }

    /// ReadGeneralizedTime: a GeneralizedTime (parse_generalized_time), its element consumed either way.
    pub fn read_generalized_time(&mut self) -> Option<GeneralizedTime> {
        parse_generalized_time(self.read_tag(CBS_ASN1_GENERALIZEDTIME)?)
    }
}

/// pki/parser_unittest.cc at b780f192, case for case.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::bytestring::{
        CBS_ASN1_APPLICATION, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_OCTETSTRING, CBS_ASN1_PRIVATE,
    };

    #[test]
    fn consumes_all_bytes_of_tlv() {
        let mut p = Parser::new(&[0x04, 0x00]);
        assert_eq!(p.read_tag_and_value().unwrap().0, CBS_ASN1_OCTETSTRING);
        assert!(!p.has_more());
    }

    #[test]
    fn can_read_raw_tlv() {
        let mut p = Parser::new(&[0x02, 0x01, 0x01]);
        assert_eq!(p.read_raw_tlv(), Some(&[0x02, 0x01, 0x01][..]));
        assert!(!p.has_more());
    }

    #[test]
    fn ignores_contents_of_inner_values() {
        assert!(
            Parser::new(&[0x30, 0x02, 0x30, 0x7e])
                .read_tag_and_value()
                .is_some()
        );
    }

    #[test]
    fn fails_if_length_overlaps_another_tlv() {
        let mut p = Parser::new(&[0x30, 0x02, 0x02, 0x01, 0x02, 0x01, 0x01]);
        let mut inner = p.read_sequence().unwrap();
        assert_eq!(p.read_uint64(), Some(1));
        assert!(!p.has_more());
        assert!(inner.read_tag_and_value().is_none());
    }

    #[test]
    fn optional_tags() {
        let der = [0x02, 0x01, 0x01, 0x04, 0x01, 0x02];
        let mut p = Parser::new(&der);
        assert_eq!(
            p.read_optional_tag(CBS_ASN1_INTEGER),
            Some(Some(&[0x01][..]))
        );
        assert_eq!(
            p.read_tag_and_value(),
            Some((CBS_ASN1_OCTETSTRING, &[0x02][..]))
        );
        assert!(!p.has_more());

        let mut p = Parser::new(&[0x04, 0x01, 0x02]);
        assert_eq!(p.read_optional_tag(CBS_ASN1_INTEGER), Some(None));
        assert_eq!(
            p.read_tag_and_value(),
            Some((CBS_ASN1_OCTETSTRING, &[0x02][..]))
        );
        assert!(!p.has_more());

        let mut p = Parser::new(&[0x02, 0x01, 0x01]);
        p.read_tag_and_value().unwrap();
        assert_eq!(p.read_optional_tag(CBS_ASN1_INTEGER), Some(None));
        assert!(!p.has_more());

        let mut p = Parser::new(&[0x02, 0x01, 0x01]);
        assert_eq!(p.skip_optional_tag(CBS_ASN1_OCTETSTRING), Some(false));
        assert_eq!(p.skip_optional_tag(CBS_ASN1_INTEGER), Some(true));
        assert!(!p.has_more());

        let mut p = Parser::new(&[0x02, 0x01, 0x01]);
        assert_eq!(p.read_optional_tag(0x04), Some(None));
        assert!(
            !p.advance(),
            "a refused optional tag leaves nothing to advance over"
        );
    }

    #[test]
    fn tags() {
        let tag = |der: &[u8]| Parser::new(der).read_tag_and_value().map(|(t, _)| t);
        assert_eq!(
            tag(&[0x9f, 0x1f, 0x00]),
            Some(CBS_ASN1_CONTEXT_SPECIFIC | 31)
        );
        assert_eq!(tag(&[0x04, 0x00]), Some(CBS_ASN1_OCTETSTRING));
        assert_eq!(tag(&[0x30, 0x00]), Some(CBS_ASN1_SEQUENCE));
        assert_eq!(tag(&[0x41, 0x00]), Some(CBS_ASN1_APPLICATION | 1));
        assert_eq!(
            tag(&[0xbe, 0x00]),
            Some(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 30)
        );
        assert_eq!(tag(&[0xcf, 0x00]), Some(CBS_ASN1_PRIVATE | 15));
    }

    #[test]
    fn incomplete_or_non_minimal_encodings() {
        let mut leading_zeros = vec![0x04, 0x83, 0x80, 0x81, 0x80];
        leading_zeros.resize(leading_zeros.len() + 128, 0);
        for der in [
            &[0x01][..],
            &[0x04, 0x81],
            &[0x04, 0x02, 0x84],
            &[0x01, 0x81, 0x01, 0x00],
            &leading_zeros,
        ] {
            let mut p = Parser::new(der);
            assert!(p.read_tag_and_value().is_none(), "{der:02x?}");
            assert!(p.has_more());
        }
    }

    #[test]
    fn read_constructed_fails_for_non_constructed_tags() {
        let mut p = Parser::new(&[0x10, 0x00]);
        assert!(p.read_constructed(0x10).is_none());
        assert_eq!(p.read_tag(0x10), Some(&[][..]));
        assert!(!p.has_more());
    }

    #[test]
    fn read_bit_strings() {
        let mut p = Parser::new(&[0x03, 0x03, 0x01, 0xaa, 0xbe]);
        let b = p.read_bit_string().unwrap();
        assert!(!p.has_more());
        assert_eq!((b.unused_bits(), b.bytes()), (1, &[0xaa, 0xbe][..]));
        assert!(
            Parser::new(&[0x05, 0x03, 0x01, 0xaa, 0xbe])
                .read_bit_string()
                .is_none()
        );
    }
}

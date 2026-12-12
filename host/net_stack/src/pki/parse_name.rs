//! BoringSSL pki/parse_name.cc: RFC 5280 §4.1.2.4's Name as a sequence of RelativeDistinguishedNames, each a
//! SET of AttributeTypeAndValue, with the attribute value conversions name matching uses and RFC 2253's string
//! form, which error messages print. Values are strings of bytes, as BoringSSL's std::string is: a UTF8String
//! is returned as sent, unchecked.

use super::parse_values::{
    parse_bmp_string, parse_ia5_string, parse_printable_string, parse_teletex_string_as_latin1,
    parse_universal_string,
};
use super::parser::Parser;
use super::string_util::hex_encode;
use crate::ssl::bytestring::{
    Asn1Tag, CBS_ASN1_BMPSTRING, CBS_ASN1_IA5STRING, CBS_ASN1_OBJECT, CBS_ASN1_PRINTABLESTRING,
    CBS_ASN1_SEQUENCE, CBS_ASN1_SET, CBS_ASN1_T61STRING, CBS_ASN1_UNIVERSALSTRING,
    CBS_ASN1_UTF8STRING, Cbs,
};

/// id-at-commonName, 2.5.4.3 (RFC 5280).
pub const TYPE_COMMON_NAME_OID: &[u8] = &[0x55, 0x04, 0x03];
/// id-at-surname, 2.5.4.4.
pub const TYPE_SURNAME_OID: &[u8] = &[0x55, 0x04, 0x04];
/// id-at-serialNumber, 2.5.4.5.
pub const TYPE_SERIAL_NUMBER_OID: &[u8] = &[0x55, 0x04, 0x05];
/// id-at-countryName, 2.5.4.6.
pub const TYPE_COUNTRY_NAME_OID: &[u8] = &[0x55, 0x04, 0x06];
/// id-at-localityName, 2.5.4.7.
pub const TYPE_LOCALITY_NAME_OID: &[u8] = &[0x55, 0x04, 0x07];
/// id-at-stateOrProvinceName, 2.5.4.8.
pub const TYPE_STATE_OR_PROVINCE_NAME_OID: &[u8] = &[0x55, 0x04, 0x08];
/// street (streetAddress), 2.5.4.9 (RFC 4519).
pub const TYPE_STREET_ADDRESS_OID: &[u8] = &[0x55, 0x04, 0x09];
/// id-at-organizationName, 2.5.4.10.
pub const TYPE_ORGANIZATION_NAME_OID: &[u8] = &[0x55, 0x04, 0x0a];
/// id-at-organizationalUnitName, 2.5.4.11.
pub const TYPE_ORGANIZATION_UNIT_NAME_OID: &[u8] = &[0x55, 0x04, 0x0b];
/// id-at-title, 2.5.4.12.
pub const TYPE_TITLE_OID: &[u8] = &[0x55, 0x04, 0x0c];
/// id-at-name, 2.5.4.41.
pub const TYPE_NAME_OID: &[u8] = &[0x55, 0x04, 0x29];
/// id-at-givenName, 2.5.4.42.
pub const TYPE_GIVEN_NAME_OID: &[u8] = &[0x55, 0x04, 0x2a];
/// id-at-initials, 2.5.4.43.
pub const TYPE_INITIALS_OID: &[u8] = &[0x55, 0x04, 0x2b];
/// id-at-generationQualifier, 2.5.4.44.
pub const TYPE_GENERATION_QUALIFIER_OID: &[u8] = &[0x55, 0x04, 0x2c];
/// dc (domainComponent), 0.9.2342.19200300.100.1.25 (RFC 4519).
pub const TYPE_DOMAIN_COMPONENT_OID: &[u8] =
    &[0x09, 0x92, 0x26, 0x89, 0x93, 0xf2, 0x2c, 0x64, 0x01, 0x19];
/// id-emailAddress, pkcs-9 1, 1.2.840.113549.1.9.1 (RFC 5280 §A.1).
pub const TYPE_EMAIL_ADDRESS_OID: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x01];

/// PrintableStringHandling: AsUtf8Hack reads a PrintableString as UTF-8, a non-standard reading //net uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintableStringHandling {
    Default,
    AsUtf8Hack,
}

/// X509NameAttribute: one AttributeTypeAndValue, its value's tag and contents unchecked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct X509NameAttribute<'a> {
    pub attribute_type: &'a [u8],
    pub value_tag: Asn1Tag,
    pub value: &'a [u8],
}

impl X509NameAttribute<'_> {
    /// ValueAsString: the value as UTF-8 for the DirectoryString types and IA5String, each checked against its
    /// type (a TeletexString read as Latin-1); None for another tag or an invalid value.
    pub fn value_as_string(&self) -> Option<Vec<u8>> {
        match self.value_tag {
            CBS_ASN1_T61STRING => Some(parse_teletex_string_as_latin1(self.value).into_bytes()),
            CBS_ASN1_IA5STRING => parse_ia5_string(self.value).map(String::into_bytes),
            CBS_ASN1_PRINTABLESTRING => parse_printable_string(self.value).map(String::into_bytes),
            CBS_ASN1_UTF8STRING => Some(self.value.to_vec()),
            CBS_ASN1_UNIVERSALSTRING => parse_universal_string(self.value).map(String::into_bytes),
            CBS_ASN1_BMPSTRING => parse_bmp_string(self.value).map(String::into_bytes),
            _ => None,
        }
    }

    /// ValueAsStringWithUnsafeOptions.
    pub fn value_as_string_with_unsafe_options(
        &self,
        printable_string_handling: PrintableStringHandling,
    ) -> Option<Vec<u8>> {
        if printable_string_handling == PrintableStringHandling::AsUtf8Hack
            && self.value_tag == CBS_ASN1_PRINTABLESTRING
        {
            return Some(self.value.to_vec());
        }
        self.value_as_string()
    }

    /// ValueAsStringUnsafe: the single-byte string types' bytes as sent, and UniversalString and BMPString
    /// converted to UTF-8. Another tag is refused: as_rfc2253_string passes a server's attribute of any tag, so
    /// BoringSSL's NOTREACHED assert does not hold, and its release build returns false there as this does.
    /// In Chrome 155 that arm reaches only CertPathErrors' debug string (NetLog and VLOG), no net error,
    /// cert_status or certificate viewer text.
    pub fn value_as_string_unsafe(&self) -> Option<Vec<u8>> {
        match self.value_tag {
            CBS_ASN1_IA5STRING
            | CBS_ASN1_PRINTABLESTRING
            | CBS_ASN1_T61STRING
            | CBS_ASN1_UTF8STRING => Some(self.value.to_vec()),
            CBS_ASN1_UNIVERSALSTRING => parse_universal_string(self.value).map(String::into_bytes),
            CBS_ASN1_BMPSTRING => parse_bmp_string(self.value).map(String::into_bytes),
            _ => None,
        }
    }

    /// AsRFC2253String: `type=value` (RFC 2253 §2.3). A known type is named and its value escaped byte by
    /// byte (§2.4), a byte outside 32..=126 as `\XX`; an unknown type is dotted decimal with the value's DER as
    /// `#hex`, and so is a TeletexString holding a non-printable byte, since its control codes are not read.
    pub fn as_rfc2253_string(&self) -> Option<String> {
        let known = [
            (TYPE_COMMON_NAME_OID, "CN"),
            (TYPE_SURNAME_OID, "SN"),
            (TYPE_COUNTRY_NAME_OID, "C"),
            (TYPE_LOCALITY_NAME_OID, "L"),
            (TYPE_STATE_OR_PROVINCE_NAME_OID, "ST"),
            (TYPE_ORGANIZATION_NAME_OID, "O"),
            (TYPE_ORGANIZATION_UNIT_NAME_OID, "OU"),
            (TYPE_GIVEN_NAME_OID, "givenName"),
            (TYPE_EMAIL_ADDRESS_OID, "emailAddress"),
        ];
        let Some(&(_, type_string)) = known.iter().find(|(oid, _)| *oid == self.attribute_type)
        else {
            let type_string = Cbs::new(self.attribute_type).asn1_oid_to_text()?;
            return Some(format!("{type_string}=#{}", hex_encode(self.value)));
        };
        let unescaped = self.value_as_string_unsafe()?;
        let mut value_string = String::new();
        let mut nonprintable = false;
        let last = unescaped.len().wrapping_sub(1);
        for (i, &c) in unescaped.iter().enumerate() {
            match c {
                b'#' if i == 0 => value_string += "\\#",
                b' ' if i == 0 || i == last => value_string += "\\ ",
                b',' | b'+' | b'"' | b'\\' | b'<' | b'>' | b';' => {
                    value_string.push('\\');
                    value_string.push(char::from(c));
                }
                32..=126 => value_string.push(char::from(c)),
                _ => {
                    nonprintable = true;
                    value_string += &format!("\\{}", hex_encode(&[c]));
                }
            }
        }
        if nonprintable && self.value_tag == CBS_ASN1_T61STRING {
            value_string = format!("#{}", hex_encode(self.value));
        }
        Some(format!("{type_string}={value_string}"))
    }
}

pub type RelativeDistinguishedName<'a> = Vec<X509NameAttribute<'a>>;
pub type RdnSequence<'a> = Vec<RelativeDistinguishedName<'a>>;

/// ReadRdn: every `AttributeTypeAndValue ::= SEQUENCE { type OBJECT IDENTIFIER, value ANY }` left in
/// `parser`, a RelativeDistinguishedName's contents, which RFC 5280 §4.1.2.4 sizes 1..MAX.
pub fn read_rdn<'a>(parser: &mut Parser<'a>) -> Option<RelativeDistinguishedName<'a>> {
    let mut out = Vec::new();
    while parser.has_more() {
        let mut attr_type_and_value = parser.read_sequence()?;
        let attribute_type = attr_type_and_value.read_tag(CBS_ASN1_OBJECT)?;
        let (value_tag, value) = attr_type_and_value.read_tag_and_value()?;
        if attr_type_and_value.has_more() {
            return None;
        }
        out.push(X509NameAttribute {
            attribute_type,
            value_tag,
            value,
        });
    }
    (!out.is_empty()).then_some(out)
}

/// ParseName: a Name TLV, `SEQUENCE OF RelativeDistinguishedName`. Bytes after the SEQUENCE are not checked,
/// as BoringSSL does not check them.
pub fn parse_name(name_tlv: &[u8]) -> Option<RdnSequence<'_>> {
    parse_name_value(Parser::new(name_tlv).read_tag(CBS_ASN1_SEQUENCE)?)
}

/// ParseNameValue: a Name SEQUENCE's contents, each RelativeDistinguishedName a SET.
pub fn parse_name_value(name_value: &[u8]) -> Option<RdnSequence<'_>> {
    let mut rdn_sequence_parser = Parser::new(name_value);
    let mut out = Vec::new();
    while rdn_sequence_parser.has_more() {
        let mut rdn_parser = rdn_sequence_parser.read_constructed(CBS_ASN1_SET)?;
        out.push(read_rdn(&mut rdn_parser)?);
    }
    Some(out)
}

/// ConvertToRFC2253: the RDNs last first, joined by `,`, each RDN's attributes joined by `+` (RFC 2253 §2.1).
pub fn convert_to_rfc2253(rdn_sequence: &RdnSequence<'_>) -> Option<String> {
    let mut rdns = Vec::with_capacity(rdn_sequence.len());
    for rdn in rdn_sequence.iter().rev() {
        let atvs: Option<Vec<String>> = rdn
            .iter()
            .map(X509NameAttribute::as_rfc2253_string)
            .collect();
        rdns.push(atvs?.join("+"));
    }
    Some(rdns.join(","))
}

/// pki/parse_name_unittest.cc at b780f192, case for case, reading pki/testdata/verify_name_match_unittest.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{
        read_test_data_from_pem_file, required, sequence_value_from_string,
    };

    fn h(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
            .collect()
    }

    fn attribute(value_tag: Asn1Tag, value: &[u8]) -> X509NameAttribute<'_> {
        X509NameAttribute {
            attribute_type: &[],
            value_tag,
            value,
        }
    }

    /// LoadTestData: names/<prefix>-<value_type>-<suffix>.pem's NAME block.
    fn load_test_data(prefix: &str, value_type: &str, suffix: &str) -> Vec<u8> {
        let path =
            format!("testdata/verify_name_match_unittest/names/{prefix}-{value_type}-{suffix}.pem");
        let mut blocks = read_test_data_from_pem_file(&path, &[required("NAME")]);
        blocks.remove("NAME").expect("required")
    }

    #[test]
    fn string_values() {
        let safe = h("466f6f20626172");
        for tag in [
            CBS_ASN1_IA5STRING,
            CBS_ASN1_PRINTABLESTRING,
            CBS_ASN1_T61STRING,
        ] {
            let value = attribute(tag, &safe);
            assert_eq!(value.value_as_string_unsafe().unwrap(), b"Foo bar");
            assert_eq!(value.value_as_string().unwrap(), b"Foo bar");
        }

        let ia5_unsafe = h("466fff20626172");
        let value = attribute(CBS_ASN1_IA5STRING, &ia5_unsafe);
        assert_eq!(value.value_as_string_unsafe().unwrap(), b"Fo\xff bar");
        assert!(value.value_as_string().is_none());

        let printable_unsafe = h("466f5f20626172");
        let value = attribute(CBS_ASN1_PRINTABLESTRING, &printable_unsafe);
        assert_eq!(value.value_as_string_unsafe().unwrap(), b"Fo_ bar");
        assert!(value.value_as_string().is_none());
        assert!(
            value
                .value_as_string_with_unsafe_options(PrintableStringHandling::Default)
                .is_none()
        );
        assert_eq!(
            value
                .value_as_string_with_unsafe_options(PrintableStringHandling::AsUtf8Hack)
                .unwrap(),
            b"Fo_ bar"
        );

        let latin1 = h("466fd620626172");
        let value = attribute(CBS_ASN1_T61STRING, &latin1);
        assert_eq!(value.value_as_string_unsafe().unwrap(), b"Fo\xd6 bar");
        assert_eq!(value.value_as_string().unwrap(), "FoÖ bar".as_bytes());

        let bmp = h("0066006f006f006200610072");
        let universal = h("000000660000006f0000006f000000620000006100000072");
        for value in [
            attribute(CBS_ASN1_BMPSTRING, &bmp),
            attribute(CBS_ASN1_UNIVERSALSTRING, &universal),
        ] {
            assert_eq!(value.value_as_string_unsafe().unwrap(), b"foobar");
            assert_eq!(value.value_as_string().unwrap(), b"foobar");
        }

        // A BMPString is pairs of bytes and a UniversalString groups of four.
        let odd = h("666f6f62617272");
        let six = h("666f6f626172");
        for value in [
            attribute(CBS_ASN1_BMPSTRING, &odd),
            attribute(CBS_ASN1_UNIVERSALSTRING, &six),
        ] {
            assert!(value.value_as_string_unsafe().is_none());
            assert!(value.value_as_string().is_none());
        }
    }

    #[test]
    fn empty_name() {
        assert_eq!(parse_name(&[0x30, 0x00]), Some(vec![]));
    }

    #[test]
    fn valid_name() {
        let der = h(concat!(
            "303c310b300906035504061302555331143012060355040a130b476f6f676c6520496e632e311730150603",
            "550403130e476f6f676c652054657374204341"
        ));
        let atv = parse_name(&der).unwrap();
        let flat: Vec<(&[u8], &[u8])> = atv
            .iter()
            .map(|rdn| {
                assert_eq!(rdn.len(), 1);
                (rdn[0].attribute_type, rdn[0].value)
            })
            .collect();
        assert_eq!(
            flat,
            [
                (TYPE_COUNTRY_NAME_OID, &b"US"[..]),
                (TYPE_ORGANIZATION_NAME_OID, b"Google Inc."),
                (TYPE_COMMON_NAME_OID, b"Google Test CA"),
            ]
        );
    }

    #[test]
    fn invalid_names() {
        for (value_type, suffix) in [
            ("AttributeTypeAndValue", "extradata"),
            ("AttributeTypeAndValue", "empty"),
            ("AttributeTypeAndValue", "badAttributeType"),
            ("AttributeTypeAndValue", "setNotSequence"),
            ("RDN", "sequenceInsteadOfSet"),
            ("RDN", "empty"),
        ] {
            let invalid = load_test_data("invalid", value_type, suffix);
            assert!(
                parse_name(sequence_value_from_string(&invalid)).is_none(),
                "{value_type}-{suffix}"
            );
        }
    }

    fn rfc2253(hex: &str) -> Option<String> {
        convert_to_rfc2253(&parse_name(&h(hex)).expect("a Name"))
    }

    #[test]
    fn rfc2253_format() {
        assert_eq!(
            rfc2253(concat!(
                "303b310b300906035504061302474231163014060355040a130d49736f6465204c696d6974656431143012",
                "0603550403130b5374657665204b696c6c65"
            ))
            .unwrap(),
            "CN=Steve Kille,O=Isode Limited,C=GB"
        );
        assert_eq!(
            rfc2253(concat!(
                "3044310b300906035504061302555331143012060355040a130b57696467657420496e632e311f300c0603",
                "55040b130553616c6573300f060355040313084a2e20536d697468"
            ))
            .unwrap(),
            "OU=Sales+CN=J. Smith,O=Widget Inc.,C=US"
        );
        assert_eq!(
            rfc2253(concat!(
                "3040310b3009060355040613024742311e301c060355040a13155375652c204772616262697420616e6420",
                "52756e6e3111300f060355040313084c2e204561676c65"
            ))
            .unwrap(),
            "CN=L. Eagle,O=Sue\\, Grabbit and Runn,C=GB"
        );
        assert_eq!(
            rfc2253(concat!(
                "3033310b3009060355040613024742310d300b060355040a130454657374311530130603550403130c4265",
                "666f72650d4166746572"
            ))
            .unwrap(),
            "CN=Before\\0DAfter,O=Test,C=GB"
        );
        assert_eq!(
            rfc2253(concat!(
                "3030310b3009060355040613024742310d300b060355040a1304546573743112301006082b060104018b3a",
                "00130404024869"
            ))
            .unwrap(),
            "1.3.6.1.4.1.1466.0=#04024869,O=Test,C=GB"
        );
        assert_eq!(
            rfc2253("301631143012060a810d06019921018b3a00130474657374").unwrap(),
            "2.61.6.1.3233.1.1466.0=#74657374"
        );
        // The OID's last byte is 0x80, a component cut short.
        assert_eq!(
            rfc2253("301631143012060a810d06019921018b3a80130474657374"),
            None
        );
        assert_eq!(
            rfc2253("30123110300e060355040413074c75c48d69c487").unwrap(),
            "SN=Lu\\C4\\8Di\\C4\\87"
        );
    }
}

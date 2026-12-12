//! GeneralNames (BoringSSL pki/general_names.cc): RFC 5280 §4.2.1.6's GeneralNames, as subjectAltName,
//! issuerAltName and name constraints carry it, split into one list per name type with a bitfield of the types
//! present. The lists borrow the input.

use super::cert_error_id::CertErrorId;
use super::cert_error_params::create_cert_error_params_1_size_t;
use super::cert_errors::CertErrors;
use super::ip_util::{IPV4_ADDRESS_SIZE, IPV6_ADDRESS_SIZE, is_valid_netmask};
use super::parser::Parser;
use crate::ssl::bytestring::{
    Asn1Tag, CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_SEQUENCE,
};

pub static FAILED_PARSING_GENERAL_NAME: CertErrorId =
    CertErrorId::new("Failed parsing GeneralName");
static RFC822_NAME_NOT_ASCII: CertErrorId = CertErrorId::new("rfc822Name is not ASCII");
static DNS_NAME_NOT_ASCII: CertErrorId = CertErrorId::new("dNSName is not ASCII");
static URI_NOT_ASCII: CertErrorId = CertErrorId::new("uniformResourceIdentifier is not ASCII");
static FAILED_PARSING_IP: CertErrorId = CertErrorId::new("Failed parsing iPAddress");
static UNKNOWN_GENERAL_NAME_TYPE: CertErrorId = CertErrorId::new("Unknown GeneralName type");
static FAILED_READING_GENERAL_NAMES: CertErrorId =
    CertErrorId::new("Failed reading GeneralNames SEQUENCE");
static GENERAL_NAMES_TRAILING_DATA: CertErrorId =
    CertErrorId::new("GeneralNames contains trailing data after the sequence");
static GENERAL_NAMES_EMPTY: CertErrorId =
    CertErrorId::new("GeneralNames is a sequence of 0 elements");
static FAILED_READING_GENERAL_NAME: CertErrorId =
    CertErrorId::new("Failed reading GeneralName TLV");

/// GeneralNameTypes: one bit per GeneralName CHOICE, in RFC 5280's order.
pub type GeneralNameTypes = u32;
pub const GENERAL_NAME_NONE: GeneralNameTypes = 0;
pub const GENERAL_NAME_OTHER_NAME: GeneralNameTypes = 1 << 0;
pub const GENERAL_NAME_RFC822_NAME: GeneralNameTypes = 1 << 1;
pub const GENERAL_NAME_DNS_NAME: GeneralNameTypes = 1 << 2;
pub const GENERAL_NAME_X400_ADDRESS: GeneralNameTypes = 1 << 3;
pub const GENERAL_NAME_DIRECTORY_NAME: GeneralNameTypes = 1 << 4;
pub const GENERAL_NAME_EDI_PARTY_NAME: GeneralNameTypes = 1 << 5;
pub const GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER: GeneralNameTypes = 1 << 6;
pub const GENERAL_NAME_IP_ADDRESS: GeneralNameTypes = 1 << 7;
pub const GENERAL_NAME_REGISTERED_ID: GeneralNameTypes = 1 << 8;
pub const GENERAL_NAME_ALL_TYPES: GeneralNameTypes = (1 << 9) - 1;

/// ParseGeneralNameIPAddressType: an iPAddress is an address in a subjectAltName (§4.2.1.6) and an address
/// followed by its netmask in name constraints (§4.2.1.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseGeneralNameIpAddressType {
    IpAddressOnly,
    IpAddressAndNetmask,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeneralNames<'a> {
    /// DER-encoded OtherName values.
    pub other_names: Vec<&'a [u8]>,
    pub rfc822_names: Vec<&'a str>,
    pub dns_names: Vec<&'a str>,
    /// DER-encoded ORAddress values.
    pub x400_addresses: Vec<&'a [u8]>,
    /// DER-encoded Name values, without the SEQUENCE tag.
    pub directory_names: Vec<&'a [u8]>,
    /// DER-encoded EDIPartyName values.
    pub edi_party_names: Vec<&'a [u8]>,
    pub uniform_resource_identifiers: Vec<&'a str>,
    /// Addresses of 4 or 16 bytes in network byte order, from a subjectAltName.
    pub ip_addresses: Vec<&'a [u8]>,
    /// Address and netmask pairs from name constraints, each 4 or 16 bytes, the mask ones then zeros. The bits
    /// the mask clears are not checked to be zero in the address.
    pub ip_address_ranges: Vec<(&'a [u8], &'a [u8])>,
    /// DER-encoded OBJECT IDENTIFIERs.
    pub registered_ids: Vec<&'a [u8]>,
    /// The bitfield of GeneralNameTypes present.
    pub present_name_types: GeneralNameTypes,
}

impl<'a> GeneralNames<'a> {
    /// Create: a GeneralNames TLV, `SEQUENCE SIZE (1..MAX) OF GeneralName` (RFC 5280 §4.2.1.6), with nothing
    /// after it.
    pub fn create(general_names_tlv: &'a [u8], errors: &mut CertErrors) -> Option<Self> {
        let mut parser = Parser::new(general_names_tlv);
        let Some(sequence_value) = parser.read_tag(CBS_ASN1_SEQUENCE) else {
            errors.add_error(&FAILED_READING_GENERAL_NAMES);
            return None;
        };
        if parser.has_more() {
            errors.add_error(&GENERAL_NAMES_TRAILING_DATA);
            return None;
        }
        Self::create_from_value(sequence_value, errors)
    }

    /// CreateFromValue: the GeneralNames SEQUENCE's contents, at least one GeneralName.
    pub fn create_from_value(
        general_names_value: &'a [u8],
        errors: &mut CertErrors,
    ) -> Option<Self> {
        let mut general_names = Self::default();
        let mut sequence_parser = Parser::new(general_names_value);
        if !sequence_parser.has_more() {
            errors.add_error(&GENERAL_NAMES_EMPTY);
            return None;
        }
        while sequence_parser.has_more() {
            let Some(raw_general_name) = sequence_parser.read_raw_tlv() else {
                errors.add_error(&FAILED_READING_GENERAL_NAME);
                return None;
            };
            if !parse_general_name(
                raw_general_name,
                ParseGeneralNameIpAddressType::IpAddressOnly,
                &mut general_names,
                errors,
            ) {
                errors.add_error(&FAILED_PARSING_GENERAL_NAME);
                return None;
            }
        }
        Some(general_names)
    }
}

/// The IA5String names (rfc822Name, dNSName, uniformResourceIdentifier) are checked to be ASCII, nothing more.
fn ascii_name<'a>(
    value: &'a [u8],
    not_ascii: &'static CertErrorId,
    errors: &mut CertErrors,
) -> Option<&'a str> {
    if !value.is_ascii() {
        errors.add_error(not_ascii);
        return None;
    }
    Some(std::str::from_utf8(value).expect("ASCII is UTF-8"))
}

/// ParseGeneralName: one GeneralName TLV (RFC 5280 §4.2.1.6), added to `subtrees`.
pub fn parse_general_name<'a>(
    input: &'a [u8],
    ip_address_type: ParseGeneralNameIpAddressType,
    subtrees: &mut GeneralNames<'a>,
    errors: &mut CertErrors,
) -> bool {
    const CONTEXT: Asn1Tag = CBS_ASN1_CONTEXT_SPECIFIC;
    const CONSTRUCTED: Asn1Tag = CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED;
    const OTHER_NAME: Asn1Tag = CONSTRUCTED;
    const RFC822_NAME: Asn1Tag = CONTEXT | 1;
    const DNS_NAME: Asn1Tag = CONTEXT | 2;
    const X400_ADDRESS: Asn1Tag = CONSTRUCTED | 3;
    const DIRECTORY_NAME: Asn1Tag = CONSTRUCTED | 4;
    const EDI_PARTY_NAME: Asn1Tag = CONSTRUCTED | 5;
    const UNIFORM_RESOURCE_IDENTIFIER: Asn1Tag = CONTEXT | 6;
    const IP_ADDRESS: Asn1Tag = CONTEXT | 7;
    const REGISTERED_ID: Asn1Tag = CONTEXT | 8;
    let mut parser = Parser::new(input);
    let Some((tag, value)) = parser.read_tag_and_value() else {
        return false;
    };
    let name_type = match tag {
        // otherName [0] OtherName
        OTHER_NAME => {
            subtrees.other_names.push(value);
            GENERAL_NAME_OTHER_NAME
        }
        // rfc822Name [1] IA5String
        RFC822_NAME => {
            let Some(s) = ascii_name(value, &RFC822_NAME_NOT_ASCII, errors) else {
                return false;
            };
            subtrees.rfc822_names.push(s);
            GENERAL_NAME_RFC822_NAME
        }
        // dNSName [2] IA5String
        DNS_NAME => {
            let Some(s) = ascii_name(value, &DNS_NAME_NOT_ASCII, errors) else {
                return false;
            };
            subtrees.dns_names.push(s);
            GENERAL_NAME_DNS_NAME
        }
        // x400Address [3] ORAddress
        X400_ADDRESS => {
            subtrees.x400_addresses.push(value);
            GENERAL_NAME_X400_ADDRESS
        }
        // directoryName [4] Name. Name is a CHOICE of one RDNSequence, so its SEQUENCE tag is explicit; the
        // name matchers take the SEQUENCE's contents.
        DIRECTORY_NAME => {
            let mut name_parser = Parser::new(value);
            let Some(name_value) = name_parser.read_tag(CBS_ASN1_SEQUENCE) else {
                return false;
            };
            if name_parser.has_more() {
                return false;
            }
            subtrees.directory_names.push(name_value);
            GENERAL_NAME_DIRECTORY_NAME
        }
        // ediPartyName [5] EDIPartyName
        EDI_PARTY_NAME => {
            subtrees.edi_party_names.push(value);
            GENERAL_NAME_EDI_PARTY_NAME
        }
        // uniformResourceIdentifier [6] IA5String
        UNIFORM_RESOURCE_IDENTIFIER => {
            let Some(s) = ascii_name(value, &URI_NOT_ASCII, errors) else {
                return false;
            };
            subtrees.uniform_resource_identifiers.push(s);
            GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER
        }
        // iPAddress [7] OCTET STRING: four or sixteen octets in network byte order (§4.2.1.6), or in name
        // constraints eight or thirty-two, the address then a CIDR netmask (§4.2.1.10).
        IP_ADDRESS => {
            match ip_address_type {
                ParseGeneralNameIpAddressType::IpAddressOnly => {
                    if value.len() != IPV4_ADDRESS_SIZE && value.len() != IPV6_ADDRESS_SIZE {
                        errors.add_error(&FAILED_PARSING_IP);
                        return false;
                    }
                    subtrees.ip_addresses.push(value);
                }
                ParseGeneralNameIpAddressType::IpAddressAndNetmask => {
                    if value.len() != IPV4_ADDRESS_SIZE * 2 && value.len() != IPV6_ADDRESS_SIZE * 2
                    {
                        errors.add_error(&FAILED_PARSING_IP);
                        return false;
                    }
                    let (addr, mask) = value.split_at(value.len() / 2);
                    if !is_valid_netmask(mask) {
                        errors.add_error(&FAILED_PARSING_IP);
                        return false;
                    }
                    subtrees.ip_address_ranges.push((addr, mask));
                }
            }
            GENERAL_NAME_IP_ADDRESS
        }
        // registeredID [8] OBJECT IDENTIFIER
        REGISTERED_ID => {
            subtrees.registered_ids.push(value);
            GENERAL_NAME_REGISTERED_ID
        }
        _ => {
            errors.add_error_with(
                &UNKNOWN_GENERAL_NAME_TYPE,
                create_cert_error_params_1_size_t("tag", tag as usize),
            );
            return false;
        }
    };
    subtrees.present_name_types |= name_type;
    true
}

/// pki/general_names_unittest.cc at b780f192, case for case, reading pki/testdata/name_constraints_unittest.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{
        read_test_data_from_pem_file, required, test_der_trailing_data,
    };

    /// LoadTestSubjectAltNameData.
    fn san(basename: &str) -> Vec<u8> {
        let path = format!("testdata/name_constraints_unittest/{basename}");
        let mut blocks =
            read_test_data_from_pem_file(&path, &[required("SUBJECT ALTERNATIVE NAME")]);
        blocks.remove("SUBJECT ALTERNATIVE NAME").expect("required")
    }

    /// ReplaceFirstSubstring over bytes.
    fn replace_first(data: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
        let i = data
            .windows(from.len())
            .position(|w| w == from)
            .expect("the name is in the test file");
        [&data[..i], to, &data[i + from.len()..]].concat()
    }

    fn create(der: &[u8]) -> Option<GeneralNames<'_>> {
        GeneralNames::create(der, &mut CertErrors::new())
    }

    /// The trailing-data loop: every rewrite of a constructed element at index `parsed_below` or above is past
    /// what the parser reads, so only the ones above it must be refused.
    fn rejects_trailing_data(der: &[u8], parsed_below: usize) {
        test_der_trailing_data(der, |rewritten, n| {
            if n < parsed_below {
                assert!(create(rewritten).is_none(), "element {n}: {rewritten:02x?}");
            }
        });
    }

    #[test]
    fn create_fails_on_empty_subject_alt_name() {
        assert!(create(&san("san-invalid-empty.pem")).is_none());
    }

    #[test]
    fn other_name() {
        let der = san("san-othername.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_OTHER_NAME);
        assert_eq!(
            names.other_names,
            [&[
                0x06, 0x04, 0x2a, 0x03, 0x04, 0x05, 0x04, 0x04, 0xde, 0xad, 0xbe, 0xef
            ][..]]
        );
        // OtherName's contents are not parsed.
        rejects_trailing_data(&der, 1);
    }

    #[test]
    fn rfc822_name() {
        let der = san("san-rfc822name.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_RFC822_NAME);
        assert_eq!(names.rfc822_names, ["foo@example.com"]);
        rejects_trailing_data(&der, usize::MAX);
    }

    #[test]
    fn create_fails_on_non_ascii_rfc822_name() {
        let der = replace_first(
            &san("san-rfc822name.pem"),
            b"foo@example.com",
            b"f\xf6\xf6@example.com",
        );
        assert!(create(&der).is_none());
    }

    #[test]
    fn dns_name() {
        let der = san("san-dnsname.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_DNS_NAME);
        assert_eq!(names.dns_names, ["foo.example.com"]);
        rejects_trailing_data(&der, usize::MAX);
    }

    #[test]
    fn create_fails_on_non_ascii_dns_name() {
        let der = replace_first(
            &san("san-dnsname.pem"),
            b"foo.example.com",
            b"f\xf6\xf6.example.com",
        );
        assert!(create(&der).is_none());
    }

    #[test]
    fn x400_address() {
        let der = san("san-x400address.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_X400_ADDRESS);
        assert_eq!(
            names.x400_addresses,
            [&[0x30, 0x06, 0x61, 0x04, 0x13, 0x02, 0x55, 0x53][..]]
        );
        // X.400 addresses are not parsed.
        rejects_trailing_data(&der, 1);
    }

    #[test]
    fn directory_name() {
        let der = san("san-directoryname.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_DIRECTORY_NAME);
        assert_eq!(
            names.directory_names,
            [&[
                0x31, 0x0b, 0x30, 0x09, 0x06, 0x03, 0x55, 0x04, 0x06, 0x13, 0x02, 0x55, 0x53
            ][..]]
        );
        // A directoryName is parsed down to its SEQUENCE, not further.
        rejects_trailing_data(&der, 2);
    }

    #[test]
    fn edi_party_name() {
        let der = san("san-edipartyname.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_EDI_PARTY_NAME);
        assert_eq!(names.edi_party_names, [&[0x81, 0x03, 0x66, 0x6f, 0x6f][..]]);
        // EDIPartyName's contents are not parsed.
        rejects_trailing_data(&der, 1);
    }

    #[test]
    fn uri() {
        let der = san("san-uri.pem");
        let names = create(&der).unwrap();
        assert_eq!(
            names.present_name_types,
            GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER
        );
        assert_eq!(names.uniform_resource_identifiers, ["http://example.com"]);
        rejects_trailing_data(&der, usize::MAX);
    }

    #[test]
    fn create_fails_on_non_ascii_uri() {
        let der = replace_first(
            &san("san-uri.pem"),
            b"http://example.com",
            b"http://ex\xe4mple.com",
        );
        assert!(create(&der).is_none());
    }

    #[test]
    fn ip_address_v4() {
        let der = san("san-ipaddress4.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_IP_ADDRESS);
        assert_eq!(names.ip_addresses, [&[192, 168, 6, 7][..]]);
        assert!(names.ip_address_ranges.is_empty());
        rejects_trailing_data(&der, usize::MAX);
    }

    #[test]
    fn ip_address_v6() {
        let der = san("san-ipaddress6.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_IP_ADDRESS);
        assert_eq!(
            names.ip_addresses,
            [&[0xfe, 0x80, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14][..]]
        );
        assert!(names.ip_address_ranges.is_empty());
        rejects_trailing_data(&der, usize::MAX);
    }

    #[test]
    fn create_fails_on_invalid_length_ip_address() {
        assert!(create(&san("san-invalid-ipaddress.pem")).is_none());
    }

    #[test]
    fn registered_ids() {
        let der = san("san-registeredid.pem");
        let names = create(&der).unwrap();
        assert_eq!(names.present_name_types, GENERAL_NAME_REGISTERED_ID);
        assert_eq!(names.registered_ids, [&[0x2a, 0x03, 0x04][..]]);
        rejects_trailing_data(&der, usize::MAX);
    }
}

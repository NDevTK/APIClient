//! BoringSSL pki/verify_name_match.cc: RFC 5280 §7.1's comparison of distinguished names, exact and as a
//! subtree, and the normalized form of a Name. String values are compared after the ASCII subset of RFC 4518's
//! preparation: leading and trailing spaces dropped, inner runs of spaces folded to one, A-Z folded to a-z.
//! Full StringPrep is optional for RFC 3280 implementations, and the subset matches the certificates publicly
//! deployed. TeletexString and every other type are compared as bytes.

use super::cert_error_id::CertErrorId;
use super::cert_error_params::create_cert_error_params_1_size_t;
use super::cert_errors::CertErrors;
use super::parse_name::{TYPE_EMAIL_ADDRESS_OID, X509NameAttribute, read_rdn};
use super::parser::Parser;
use crate::ssl::bytestring::{
    Asn1Tag, CBS_ASN1_BMPSTRING, CBS_ASN1_IA5STRING, CBS_ASN1_OBJECT, CBS_ASN1_PRINTABLESTRING,
    CBS_ASN1_SEQUENCE, CBS_ASN1_SET, CBS_ASN1_UNIVERSALSTRING, CBS_ASN1_UTF8STRING, Cbb,
};

pub static FAILED_CONVERTING_ATTRIBUTE_VALUE: CertErrorId =
    CertErrorId::new("Failed converting AttributeValue to string");
pub static FAILED_NORMALIZING_STRING: CertErrorId = CertErrorId::new("Failed normalizing string");

/// CharsetEnforcement: the characters NormalizeDirectoryString accepts besides those it folds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CharsetEnforcement {
    NoEnforcement,
    /// PrintableString's set (X.680 §41.4): letters, digits, space and `'()+,-./:=?`.
    EnforcePrintableString,
    EnforceAscii,
}

/// NormalizeDirectoryString: `input`, a UTF-8 string, normalized as if it held only ASCII; None if a byte is
/// outside `charset_enforcement`'s set.
fn normalize_directory_string(
    charset_enforcement: CharsetEnforcement,
    input: &[u8],
) -> Option<Vec<u8>> {
    let start = input.iter().position(|&c| c != b' ').unwrap_or(input.len());
    let mut output = Vec::with_capacity(input.len() - start);
    for (i, &c) in input.iter().enumerate().skip(start) {
        match c {
            // A run of spaces becomes one when something other than a space follows it, and nothing at the end.
            b' ' => {
                if input.get(i + 1).is_some_and(|&next| next != b' ') {
                    output.push(b' ');
                }
            }
            b'A'..=b'Z' => output.push(c.to_ascii_lowercase()),
            _ => {
                // The bytes the arms above take are in every enforced set.
                let allowed = match charset_enforcement {
                    CharsetEnforcement::EnforcePrintableString => {
                        c.is_ascii_lowercase()
                            || (b'\''..=b':').contains(&c)
                            || c == b'='
                            || c == b'?'
                    }
                    CharsetEnforcement::EnforceAscii => c <= 0x7f,
                    CharsetEnforcement::NoEnforcement => true,
                };
                if !allowed {
                    return None;
                }
                output.push(c);
            }
        }
    }
    Some(output)
}

/// NormalizeValue: `attribute`'s value as UTF-8, normalized, for a tag is_normalizable_directory_string
/// accepts; None, its error recorded, if the value is not valid for its type.
fn normalize_value(attribute: &X509NameAttribute<'_>, errors: &mut CertErrors) -> Option<Vec<u8>> {
    let tag_param = || create_cert_error_params_1_size_t("tag", attribute.value_tag as usize);
    let Some(value) = attribute.value_as_string_unsafe() else {
        errors.add_error_with(&FAILED_CONVERTING_ATTRIBUTE_VALUE, tag_param());
        return None;
    };
    let enforcement = match attribute.value_tag {
        CBS_ASN1_PRINTABLESTRING => CharsetEnforcement::EnforcePrintableString,
        CBS_ASN1_BMPSTRING | CBS_ASN1_UNIVERSALSTRING | CBS_ASN1_UTF8STRING => {
            CharsetEnforcement::NoEnforcement
        }
        CBS_ASN1_IA5STRING => CharsetEnforcement::EnforceAscii,
        tag => panic!("NormalizeValue's callers pass a normalizable tag, not {tag:#x}"),
    };
    let normalized = normalize_directory_string(enforcement, &value);
    if normalized.is_none() {
        errors.add_error_with(&FAILED_NORMALIZING_STRING, tag_param());
    }
    normalized
}

/// IsNormalizableDirectoryString: the string types normalize_value reads. IA5String is included, though
/// RFC 5280 asks it only for domainComponent, so that no attribute type is a special case. TeletexString is
/// not: T.61 and Latin-1 readings of it disagree, so it is compared as bytes, as RFC 5280 permits.
fn is_normalizable_directory_string(tag: Asn1Tag) -> bool {
    matches!(
        tag,
        CBS_ASN1_PRINTABLESTRING
            | CBS_ASN1_UTF8STRING
            | CBS_ASN1_IA5STRING
            | CBS_ASN1_UNIVERSALSTRING
            | CBS_ASN1_BMPSTRING
    )
}

/// VerifyValueMatch: normalizable values are equal when their normalized forms are; other values of different
/// types are unequal, and of one type equal when their bytes are.
fn verify_value_match(a: &X509NameAttribute<'_>, b: &X509NameAttribute<'_>) -> bool {
    if is_normalizable_directory_string(a.value_tag)
        && is_normalizable_directory_string(b.value_tag)
    {
        let mut unused_errors = CertErrors::new();
        let Some(a_normalized) = normalize_value(a, &mut unused_errors) else {
            return false;
        };
        let Some(b_normalized) = normalize_value(b, &mut unused_errors) else {
            return false;
        };
        return a_normalized == b_normalized;
    }
    a.value_tag == b.value_tag && a.value == b.value
}

/// VerifyRdnMatch: two RDNs match when they have as many attributes and each of `a`'s matches a distinct one
/// of `b`'s, in any order, since denormalized values can sort differently in DER (RFC 5280 §7.1).
fn verify_rdn_match(a_parser: &mut Parser<'_>, b_parser: &mut Parser<'_>) -> bool {
    let (Some(a_type_and_values), Some(mut b_type_and_values)) =
        (read_rdn(a_parser), read_rdn(b_parser))
    else {
        return false;
    };
    if a_type_and_values.len() != b_type_and_values.len() {
        return false;
    }
    for a in &a_type_and_values {
        let Some(i) = b_type_and_values
            .iter()
            .position(|b| a.attribute_type == b.attribute_type && verify_value_match(a, b))
        else {
            return false;
        };
        // A matched attribute is used once, so a duplicate in `a` needs its own match.
        b_type_and_values.remove(i);
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameMatchType {
    ExactMatch,
    SubtreeMatch,
}

/// VerifyNameMatchInternal: whether RDNSequence contents `a` match `b` (RFC 5280 §7.1): the same number of
/// RDNs, each matching in order; for a subtree match, `b`'s RDNs are a prefix of `a`'s. An empty Name is
/// accepted; whether it is allowed where it appears (§4.1.2.4, §4.1.2.6) is the caller's question.
fn verify_name_match_internal(a: &[u8], b: &[u8], match_type: NameMatchType) -> bool {
    let mut a_counter = Parser::new(a);
    let mut b_counter = Parser::new(b);
    while a_counter.has_more() && b_counter.has_more() {
        if !a_counter.skip_tag(CBS_ASN1_SET) || !b_counter.skip_tag(CBS_ASN1_SET) {
            return false;
        }
    }
    if b_counter.has_more() || (match_type == NameMatchType::ExactMatch && a_counter.has_more()) {
        return false;
    }
    let mut a_rdn_sequence = Parser::new(a);
    let mut b_rdn_sequence = Parser::new(b);
    while a_rdn_sequence.has_more() && b_rdn_sequence.has_more() {
        let (Some(mut a_rdn), Some(mut b_rdn)) = (
            a_rdn_sequence.read_constructed(CBS_ASN1_SET),
            b_rdn_sequence.read_constructed(CBS_ASN1_SET),
        ) else {
            return false;
        };
        if !verify_rdn_match(&mut a_rdn, &mut b_rdn) {
            return false;
        }
    }
    true
}

/// NormalizeName: RDNSequence contents (no SEQUENCE tag) re-encoded with each normalizable value normalized
/// as a UTF8String, other values kept with their tag, and each RDN's attributes in DER's SET OF order. None,
/// with the error recorded where a value is at fault, if the Name does not parse or a value does not normalize.
pub fn normalize_name(name_rdn_sequence: &[u8], errors: &mut CertErrors) -> Option<Vec<u8>> {
    let mut rdn_sequence_parser = Parser::new(name_rdn_sequence);
    let mut cbb = Cbb::new();
    while rdn_sequence_parser.has_more() {
        let mut rdn_parser = rdn_sequence_parser.read_constructed(CBS_ASN1_SET)?;
        let type_and_values = read_rdn(&mut rdn_parser)?;
        let mut normalized = Vec::with_capacity(type_and_values.len());
        for type_and_value in &type_and_values {
            if is_normalizable_directory_string(type_and_value.value_tag) {
                normalized.push((
                    CBS_ASN1_UTF8STRING,
                    normalize_value(type_and_value, errors)?,
                ));
            } else {
                normalized.push((type_and_value.value_tag, type_and_value.value.to_vec()));
            }
        }
        // A name too long for ASN.1's lengths fails, as NormalizeName's CBB calls do.
        cbb.add_asn1(CBS_ASN1_SET, |rdn| {
            for (type_and_value, (value_tag, value)) in type_and_values.iter().zip(&normalized) {
                rdn.add_asn1(CBS_ASN1_SEQUENCE, |atv| {
                    atv.add_asn1(CBS_ASN1_OBJECT, |t| {
                        t.add_bytes(type_and_value.attribute_type)
                    })?;
                    atv.add_asn1(*value_tag, |v| v.add_bytes(value))
                })?;
            }
            rdn.flush_asn1_set_of();
            Ok(())
        })
        .ok()?;
    }
    Some(cbb.into_bytes())
}

/// VerifyNameMatch: whether RDNSequence contents `a_rdn_sequence` and `b_rdn_sequence` are the same name.
pub fn verify_name_match(a_rdn_sequence: &[u8], b_rdn_sequence: &[u8]) -> bool {
    verify_name_match_internal(a_rdn_sequence, b_rdn_sequence, NameMatchType::ExactMatch)
}

/// VerifyNameInSubtree: whether `name_rdn_sequence` is within the subtree `parent_rdn_sequence` names.
pub fn verify_name_in_subtree(name_rdn_sequence: &[u8], parent_rdn_sequence: &[u8]) -> bool {
    verify_name_match_internal(
        name_rdn_sequence,
        parent_rdn_sequence,
        NameMatchType::SubtreeMatch,
    )
}

/// FindEmailAddressesInName: every emailAddress attribute's value, each valid for its string type and as
/// UTF-8, otherwise unchecked; None if the Name does not parse or such a value is invalid.
pub fn find_email_addresses_in_name(name_rdn_sequence: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut rdn_sequence_parser = Parser::new(name_rdn_sequence);
    let mut contained_email_addresses = Vec::new();
    while rdn_sequence_parser.has_more() {
        let mut rdn_parser = rdn_sequence_parser.read_constructed(CBS_ASN1_SET)?;
        for type_and_value in read_rdn(&mut rdn_parser)? {
            if type_and_value.attribute_type == TYPE_EMAIL_ADDRESS_OID {
                contained_email_addresses.push(type_and_value.value_as_string()?);
            }
        }
    }
    Some(contained_email_addresses)
}

/// pki/verify_name_match_unittest.cc at b780f192, case for case (each parameterized suite over its full
/// cross product), reading pki/testdata/verify_name_match_unittest/names.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{
        read_test_data_from_pem_file, required, sequence_value_from_string,
    };

    /// LoadTestData: names/<prefix>-<value_type>-<suffix>.pem's NAME block.
    fn load_test_data(prefix: &str, value_type: &str, suffix: &str) -> Vec<u8> {
        let path =
            format!("testdata/verify_name_match_unittest/names/{prefix}-{value_type}-{suffix}.pem");
        let mut blocks = read_test_data_from_pem_file(&path, &[required("NAME")]);
        blocks.remove("NAME").expect("required")
    }

    fn ascii(value_type: &str, suffix: &str) -> Vec<u8> {
        load_test_data("ascii", value_type, suffix)
    }

    /// VerifyNameMatch over two whole Name TLVs, as the tests' SequenceValueFromString unwraps them.
    fn matches(a: &[u8], b: &[u8]) -> bool {
        verify_name_match(sequence_value_from_string(a), sequence_value_from_string(b))
    }

    fn in_subtree(name: &[u8], parent: &[u8]) -> bool {
        verify_name_in_subtree(
            sequence_value_from_string(name),
            sequence_value_from_string(parent),
        )
    }

    fn normalizes(der: &[u8]) -> Option<Vec<u8>> {
        normalize_name(sequence_value_from_string(der), &mut CertErrors::new())
    }

    fn types_are_comparable(type_1: &str, type_2: &str) -> bool {
        const NORMALIZABLE: [&str; 4] = ["PRINTABLESTRING", "UTF8", "BMPSTRING", "UNIVERSALSTRING"];
        type_1 == type_2 || (NORMALIZABLE.contains(&type_1) && NORMALIZABLE.contains(&type_2))
    }

    const VALUE_TYPES: [&str; 5] = [
        "PRINTABLESTRING",
        "T61STRING",
        "UTF8",
        "BMPSTRING",
        "UNIVERSALSTRING",
    ];
    const UNICODE_BMP_VALUE_TYPES: [&str; 3] = ["UTF8", "BMPSTRING", "UNIVERSALSTRING"];
    const UNICODE_SUPPLEMENTARY_VALUE_TYPES: [&str; 2] = ["UTF8", "UNIVERSALSTRING"];
    const MANGLE_TYPES: [&str; 3] = ["unmangled", "case_swap", "extra_whitespace"];

    /// VerifyNameMatchSimpleTest: ExactEquality, ExtraAttrDoesNotMatch, DupeAttrDoesNotMatch and
    /// ExtraRdnDoesNotMatch.
    #[test]
    fn simple() {
        for value_type in VALUE_TYPES {
            for suffix in MANGLE_TYPES {
                let der = ascii(value_type, suffix);
                let extra_attr = ascii(value_type, &format!("{suffix}-extra_attr"));
                let extra_rdn = ascii(value_type, &format!("{suffix}-extra_rdn"));
                let dupe_attr = ascii(value_type, &format!("{suffix}-dupe_attr"));
                let at = format!("{value_type}-{suffix}");
                for x in [&der, &extra_attr, &extra_rdn, &dupe_attr] {
                    assert!(matches(x, x), "{at}");
                }
                for (x, y) in [
                    (&der, &extra_attr),
                    (&dupe_attr, &extra_attr),
                    (&der, &extra_rdn),
                ] {
                    assert!(!matches(x, y) && !matches(y, x), "{at}");
                }
            }
        }
    }

    /// VerifyNameMatchNormalizationTest: CaseInsensitivity and CollapseWhitespace.
    #[test]
    fn normalization() {
        for (expected, value_type) in [
            (true, "PRINTABLESTRING"),
            (false, "T61STRING"),
            (true, "UTF8"),
            (true, "BMPSTRING"),
            (true, "UNIVERSALSTRING"),
        ] {
            let normal = ascii(value_type, "unmangled");
            for mangled in ["case_swap", "extra_whitespace"] {
                let other = ascii(value_type, mangled);
                assert_eq!(matches(&normal, &other), expected, "{value_type}-{mangled}");
                assert_eq!(matches(&other, &normal), expected, "{value_type}-{mangled}");
            }
        }
    }

    /// VerifyNameMatchDifferingTypesTest: NormalizableTypesAreEqual and NormalizableTypesInSubtrees.
    #[test]
    fn differing_types() {
        for type_1 in VALUE_TYPES {
            for type_2 in VALUE_TYPES {
                let at = format!("{type_1} {type_2}");
                let comparable = types_are_comparable(type_1, type_2);
                let der_1 = ascii(type_1, "unmangled");
                let der_1_extra_rdn = ascii(type_1, "unmangled-extra_rdn");
                let der_1_extra_attr = ascii(type_1, "unmangled-extra_attr");
                let der_2 = ascii(type_2, "unmangled");
                let der_2_extra_rdn = ascii(type_2, "unmangled-extra_rdn");
                let der_2_extra_attr = ascii(type_2, "unmangled-extra_attr");
                assert_eq!(matches(&der_1, &der_2), comparable, "{at}");
                for (name, parent) in [
                    (&der_1, &der_2),
                    (&der_2, &der_1),
                    (&der_1_extra_rdn, &der_2),
                    (&der_2_extra_rdn, &der_1),
                ] {
                    assert_eq!(in_subtree(name, parent), comparable, "{at}");
                }
                for (name, parent) in [
                    (&der_1, &der_2_extra_rdn),
                    (&der_2, &der_1_extra_rdn),
                    (&der_1_extra_attr, &der_2),
                    (&der_2_extra_attr, &der_1),
                    (&der_1, &der_2_extra_attr),
                    (&der_2, &der_1_extra_attr),
                ] {
                    assert!(!in_subtree(name, parent), "{at}");
                }
            }
        }
    }

    /// VerifyNameMatchUnicodeConversionTest, BMPConversion and SMPConversion.
    #[test]
    fn unicode_conversions_are_equal() {
        for (prefix, types) in [
            ("unicode_bmp", &UNICODE_BMP_VALUE_TYPES[..]),
            (
                "unicode_supplementary",
                &UNICODE_SUPPLEMENTARY_VALUE_TYPES[..],
            ),
        ] {
            for type_1 in types {
                for type_2 in types {
                    let der_1 = load_test_data(prefix, type_1, "unmangled");
                    let der_2 = load_test_data(prefix, type_2, "unmangled");
                    assert!(matches(&der_1, &der_2), "{prefix} {type_1} {type_2}");
                }
            }
        }
    }

    fn find(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("the marker is in the test file")
    }

    #[test]
    fn fail_on_invalid_printable_string_chars() {
        let mut der = ascii("PRINTABLESTRING", "unmangled");
        let at = find(&der, b"0123456789");
        for c in 0..=255u8 {
            if c.is_ascii_alphanumeric() || b" '()*+,-./:=?".contains(&c) {
                continue;
            }
            der[at] = c;
            assert!(!matches(&der, &der), "{c:#x}");
            assert!(normalizes(&der).is_none(), "{c:#x}");
        }
    }

    #[test]
    fn fail_on_invalid_ia5_string_chars() {
        let mut der = ascii("mixed", "rdn_dupetype_sorting_1");
        let at = find(&der, b"eXaMple");
        for c in 0..=255u8 {
            der[at] = c;
            assert_eq!(matches(&der, &der), c <= 127, "{c:#x}");
            assert_eq!(normalizes(&der).is_some(), c <= 127, "{c:#x}");
        }
    }

    #[test]
    fn fail_on_invalid_data() {
        for (value_type, suffix) in [
            ("AttributeTypeAndValue", "extradata"),
            ("AttributeTypeAndValue", "onlyOneElement"),
            ("AttributeTypeAndValue", "empty"),
            ("AttributeTypeAndValue", "badAttributeType"),
            ("AttributeTypeAndValue", "setNotSequence"),
            ("RDN", "sequenceInsteadOfSet"),
            ("RDN", "empty"),
        ] {
            let invalid = load_test_data("invalid", value_type, suffix);
            assert!(!matches(&invalid, &invalid), "{value_type}-{suffix}");
            assert!(normalizes(&invalid).is_none(), "{value_type}-{suffix}");
        }
    }

    #[test]
    fn fail_on_bmp_string_surrogates() {
        let mut der = load_test_data("unicode_bmp", "BMPSTRING", "unmangled");
        let at = find(&der, b"\x67\x71\x4e\xac");
        // U+1D400 MATHEMATICAL BOLD CAPITAL A, which UTF-16 spells with surrogates.
        der[at..at + 4].copy_from_slice(b"\xd8\x35\xdc\x00");
        assert!(!matches(&der, &der));
        assert!(normalizes(&der).is_none());
    }

    #[test]
    fn empty_name_matching() {
        let empty = load_test_data("valid", "Name", "empty");
        assert!(matches(&empty, &empty));
        assert_eq!(
            normalizes(&empty).unwrap(),
            sequence_value_from_string(&empty)
        );
        let non_empty = ascii("PRINTABLESTRING", "unmangled");
        assert!(!matches(&empty, &non_empty) && !matches(&non_empty, &empty));
    }

    #[test]
    fn rdn_sorting() {
        for (value_type, first, second) in [
            ("PRINTABLESTRING", "rdn_sorting_1", "rdn_sorting_2"),
            ("mixed", "rdn_dupetype_sorting_1", "rdn_dupetype_sorting_2"),
        ] {
            let a = ascii(value_type, first);
            let b = ascii(value_type, second);
            assert!(matches(&a, &b) && matches(&b, &a), "{value_type}");
        }
    }

    #[test]
    fn verify_name_in_subtree_cases() {
        let valid = ascii("PRINTABLESTRING", "unmangled");
        let invalid = load_test_data("invalid", "RDN", "empty");
        assert!(!in_subtree(&valid, &invalid));
        assert!(!in_subtree(&invalid, &valid));
        assert!(!in_subtree(&invalid, &invalid));

        let empty = load_test_data("valid", "Name", "empty");
        assert!(in_subtree(&empty, &empty));
        assert!(in_subtree(&valid, &empty));
        assert!(!in_subtree(&empty, &valid));
    }

    #[test]
    fn name_normalization_test_everything() {
        let expected = load_test_data("unicode", "mixed", "normalized");
        let raw = load_test_data("unicode", "mixed", "unnormalized");
        let normalized = normalizes(&raw).unwrap();
        assert_eq!(normalized, sequence_value_from_string(&expected));
        let renormalized = normalize_name(&normalized, &mut CertErrors::new()).unwrap();
        assert_eq!(normalized, renormalized);
    }

    #[test]
    fn name_normalization_custom() {
        let raw = load_test_data("custom", "custom", "normalized");
        assert_eq!(normalizes(&raw).unwrap(), sequence_value_from_string(&raw));
    }
}

//! Certificate policies (BoringSSL pki/certificate_policies.cc): the parsers of RFC 5280 §4.2.1.4 Certificate
//! Policies, §4.2.1.5 Policy Mappings, §4.2.1.11 Policy Constraints and §4.2.1.14 Inhibit anyPolicy, which
//! verify_certificate_chain's policy tree (§6.1) reads. Every OID is its DER contents, borrowed from the input.

use super::cert_error_id::CertErrorId;
use super::cert_error_params::create_cert_error_params_1_der;
use super::cert_errors::CertErrors;
use super::parse_values::parse_uint8;
use super::parser::Parser;
use crate::ssl::bytestring::{CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_OBJECT};

static POLICY_QUALIFIERS_EMPTY_SEQUENCE: CertErrorId =
    CertErrorId::new("The policy qualifiers SEQUENCE is empty");
static UNKNOWN_POLICY_QUALIFIER_OID: CertErrorId =
    CertErrorId::new("Unknown policy qualifier OID (not CPS or User Notice)");
static POLICIES_EMPTY_SEQUENCE: CertErrorId = CertErrorId::new("Policies is an empty SEQUENCE");
static POLICIES_DUPLICATE_OID: CertErrorId = CertErrorId::new("Policies contains duplicate OIDs");
static POLICY_INFORMATION_TRAILING_DATA: CertErrorId =
    CertErrorId::new("PolicyInformation has trailing data");
static FAILED_PARSING_POLICY_QUALIFIERS: CertErrorId =
    CertErrorId::new("Failed parsing policy qualifiers");
static MISSING_QUALIFIER: CertErrorId =
    CertErrorId::new("PolicyQualifierInfo is missing qualifier");
static POLICY_QUALIFIER_INFO_TRAILING_DATA: CertErrorId =
    CertErrorId::new("PolicyQualifierInfo has trailing data");

/// anyPolicy, 2.5.29.32.0 (§4.2.1.4).
pub const ANY_POLICY_OID: &[u8] = &[0x55, 0x1D, 0x20, 0x00];
/// id-ce-inhibitAnyPolicy, 2.5.29.54.
pub const INHIBIT_ANY_POLICY_OID: &[u8] = &[0x55, 0x1d, 0x36];
/// id-ce-policyMappings, 2.5.29.33.
pub const POLICY_MAPPINGS_OID: &[u8] = &[0x55, 0x1d, 0x21];
/// id-qt-cps, 1.3.6.1.5.5.7.2.1.
pub const CPS_POINTER_ID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x02, 0x01];
/// id-qt-unotice, 1.3.6.1.5.5.7.2.2.
pub const USER_NOTICE_ID: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x02, 0x02];

/// PolicyQualifierInfo: the qualifier's OID and its whole TLV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyQualifierInfo<'a> {
    pub qualifier_oid: &'a [u8],
    pub qualifier: &'a [u8],
}

/// PolicyInformation: one policy and its qualifiers, in the order the certificate lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolicyInformation<'a> {
    pub policy_oid: &'a [u8],
    pub policy_qualifiers: Vec<PolicyQualifierInfo<'a>>,
}

/// ParsePolicyQualifiers: `SEQUENCE SIZE (1..MAX) OF PolicyQualifierInfo`, each qualifier kept whole, appended
/// to `policy_qualifiers` when given. With `restrict_to_known_qualifiers`, a qualifier other than CPS or User
/// Notice is refused.
fn parse_policy_qualifiers<'a>(
    restrict_to_known_qualifiers: bool,
    policy_qualifiers_sequence_parser: &mut Parser<'a>,
    mut policy_qualifiers: Option<&mut Vec<PolicyQualifierInfo<'a>>>,
    errors: &mut CertErrors,
) -> bool {
    if !policy_qualifiers_sequence_parser.has_more() {
        errors.add_error(&POLICY_QUALIFIERS_EMPTY_SEQUENCE);
        return false;
    }
    while policy_qualifiers_sequence_parser.has_more() {
        let Some(mut policy_information_parser) = policy_qualifiers_sequence_parser.read_sequence()
        else {
            return false;
        };
        let Some(qualifier_oid) = policy_information_parser.read_tag(CBS_ASN1_OBJECT) else {
            return false;
        };
        if restrict_to_known_qualifiers
            && qualifier_oid != CPS_POINTER_ID
            && qualifier_oid != USER_NOTICE_ID
        {
            errors.add_error_with(
                &UNKNOWN_POLICY_QUALIFIER_OID,
                create_cert_error_params_1_der("oid", qualifier_oid),
            );
            return false;
        }
        let Some(qualifier) = policy_information_parser.read_raw_tlv() else {
            errors.add_error(&MISSING_QUALIFIER);
            return false;
        };
        if policy_information_parser.has_more() {
            errors.add_error(&POLICY_QUALIFIER_INFO_TRAILING_DATA);
            return false;
        }
        if let Some(policy_qualifiers) = policy_qualifiers.as_deref_mut() {
            policy_qualifiers.push(PolicyQualifierInfo {
                qualifier_oid,
                qualifier,
            });
        }
    }
    true
}

/// ParseCertificatePoliciesExtensionImpl: `certificatePolicies ::= SEQUENCE SIZE (1..MAX) OF
/// PolicyInformation`. Answers the policy OIDs sorted, appending each PolicyInformation to
/// `policy_informations` when given. Qualifiers on anyPolicy are limited to CPS and User Notice, as §4.2.1.4
/// requires, and a policy listed twice is refused.
fn parse_certificate_policies_extension_impl<'a>(
    extension_value: &'a [u8],
    fail_parsing_unknown_qualifier_oids: bool,
    mut policy_informations: Option<&mut Vec<PolicyInformation<'a>>>,
    errors: &mut CertErrors,
) -> Option<Vec<&'a [u8]>> {
    let mut extension_parser = Parser::new(extension_value);
    let mut policies_sequence_parser = extension_parser.read_sequence()?;
    if extension_parser.has_more() {
        return None;
    }
    if !policies_sequence_parser.has_more() {
        errors.add_error(&POLICIES_EMPTY_SEQUENCE);
        return None;
    }
    let mut policy_oids = Vec::new();
    while policies_sequence_parser.has_more() {
        let mut policy_information_parser = policies_sequence_parser.read_sequence()?;
        let policy_oid = policy_information_parser.read_tag(CBS_ASN1_OBJECT)?;
        policy_oids.push(policy_oid);

        let policy_qualifiers = match policy_informations.as_deref_mut() {
            Some(informations) => {
                informations.push(PolicyInformation {
                    policy_oid,
                    policy_qualifiers: Vec::new(),
                });
                let last = informations.last_mut().expect("just pushed");
                Some(&mut last.policy_qualifiers)
            }
            None => None,
        };

        if !policy_information_parser.has_more() {
            continue;
        }
        let mut policy_qualifiers_sequence_parser = policy_information_parser.read_sequence()?;
        if policy_information_parser.has_more() {
            errors.add_error(&POLICY_INFORMATION_TRAILING_DATA);
            return None;
        }
        if !parse_policy_qualifiers(
            fail_parsing_unknown_qualifier_oids || policy_oid == ANY_POLICY_OID,
            &mut policy_qualifiers_sequence_parser,
            policy_qualifiers,
            errors,
        ) {
            errors.add_error(&FAILED_PARSING_POLICY_QUALIFIERS);
            return None;
        }
    }

    policy_oids.sort_unstable();
    if let Some(dupe) = policy_oids.windows(2).find(|pair| pair[0] == pair[1]) {
        errors.add_error_with(
            &POLICIES_DUPLICATE_OID,
            create_cert_error_params_1_der("oid", dupe[0]),
        );
        return None;
    }
    Some(policy_oids)
}

/// ParseCertificatePoliciesExtension: each PolicyInformation with its qualifiers, in the certificate's order.
/// Unknown qualifiers are kept except on anyPolicy.
pub fn parse_certificate_policies_extension<'a>(
    extension_value: &'a [u8],
    errors: &mut CertErrors,
) -> Option<Vec<PolicyInformation<'a>>> {
    let mut policies = Vec::new();
    parse_certificate_policies_extension_impl(extension_value, false, Some(&mut policies), errors)?;
    Some(policies)
}

/// ParseCertificatePoliciesExtensionOids: the policy OIDs in sorted order. Qualifiers other than CPS and User
/// Notice are refused when `fail_parsing_unknown_qualifier_oids`, and otherwise skipped.
pub fn parse_certificate_policies_extension_oids<'a>(
    extension_value: &'a [u8],
    fail_parsing_unknown_qualifier_oids: bool,
    errors: &mut CertErrors,
) -> Option<Vec<&'a [u8]>> {
    parse_certificate_policies_extension_impl(
        extension_value,
        fail_parsing_unknown_qualifier_oids,
        None,
        errors,
    )
}

/// ParsedPolicyConstraints: §4.2.1.11's two SkipCerts, each absent or at most 255.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParsedPolicyConstraints {
    pub require_explicit_policy: Option<u8>,
    pub inhibit_policy_mapping: Option<u8>,
}

/// ParsePolicyConstraints: `PolicyConstraints ::= SEQUENCE { requireExplicitPolicy [0] SkipCerts OPTIONAL,
/// inhibitPolicyMapping [1] SkipCerts OPTIONAL }`. An empty SEQUENCE, which §4.2.1.11 forbids CAs to issue, is
/// refused, as is a SkipCerts above 255.
pub fn parse_policy_constraints(policy_constraints_tlv: &[u8]) -> Option<ParsedPolicyConstraints> {
    let mut parser = Parser::new(policy_constraints_tlv);
    let mut sequence_parser = parser.read_sequence()?;
    if !sequence_parser.has_more() {
        return None;
    }
    let mut out = ParsedPolicyConstraints::default();
    if let Some(require_value) = sequence_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC)? {
        out.require_explicit_policy = Some(parse_uint8(require_value)?);
    }
    if let Some(inhibit_value) = sequence_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | 1)? {
        out.inhibit_policy_mapping = Some(parse_uint8(inhibit_value)?);
    }
    if sequence_parser.has_more() || parser.has_more() {
        return None;
    }
    Some(out)
}

/// ParseInhibitAnyPolicy: `InhibitAnyPolicy ::= SkipCerts`, at most 255, with nothing after it.
pub fn parse_inhibit_any_policy(inhibit_any_policy_tlv: &[u8]) -> Option<u8> {
    let mut parser = Parser::new(inhibit_any_policy_tlv);
    let num_certs = parser.read_uint8()?;
    if parser.has_more() {
        return None;
    }
    Some(num_certs)
}

/// ParsedPolicyMapping: one issuerDomainPolicy to subjectDomainPolicy pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedPolicyMapping<'a> {
    pub issuer_domain_policy: &'a [u8],
    pub subject_domain_policy: &'a [u8],
}

/// ParsePolicyMappings: `PolicyMappings ::= SEQUENCE SIZE (1..MAX) OF SEQUENCE { issuerDomainPolicy
/// CertPolicyId, subjectDomainPolicy CertPolicyId }`, in the certificate's order.
pub fn parse_policy_mappings(policy_mappings_tlv: &[u8]) -> Option<Vec<ParsedPolicyMapping<'_>>> {
    let mut parser = Parser::new(policy_mappings_tlv);
    let mut sequence_parser = parser.read_sequence()?;
    if !sequence_parser.has_more() {
        return None;
    }
    let mut mappings = Vec::new();
    while sequence_parser.has_more() {
        let mut mapping_parser = sequence_parser.read_sequence()?;
        let issuer_domain_policy = mapping_parser.read_tag(CBS_ASN1_OBJECT)?;
        let subject_domain_policy = mapping_parser.read_tag(CBS_ASN1_OBJECT)?;
        if mapping_parser.has_more() {
            return None;
        }
        mappings.push(ParsedPolicyMapping {
            issuer_domain_policy,
            subject_domain_policy,
        });
    }
    if parser.has_more() {
        return None;
    }
    Some(mappings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

    /// LoadTestData: certificate_policies_unittest/<name>'s CERTIFICATE POLICIES block.
    fn load_test_data(name: &str) -> Vec<u8> {
        let path = format!("testdata/certificate_policies_unittest/{name}");
        let mut blocks = read_test_data_from_pem_file(&path, &[required("CERTIFICATE POLICIES")]);
        blocks.remove("CERTIFICATE POLICIES").expect("required")
    }

    const POLICY_1_2_3_DER: &[u8] = &[0x2A, 0x03];
    const POLICY_1_2_4_DER: &[u8] = &[0x2A, 0x04];

    /// ParseCertificatePoliciesExtensionOidsTest is instantiated with both values of
    /// `fail_parsing_unknown_qualifier_oids`.
    fn oids(name: &str, fail_parsing_unknown_qualifier_oids: bool) -> Option<Vec<Vec<u8>>> {
        let der = load_test_data(name);
        let mut errors = CertErrors::new();
        parse_certificate_policies_extension_oids(
            &der,
            fail_parsing_unknown_qualifier_oids,
            &mut errors,
        )
        .map(|v| v.into_iter().map(<[u8]>::to_vec).collect())
    }

    fn for_both(f: impl Fn(bool)) {
        f(false);
        f(true);
    }

    #[test]
    fn oids_invalid_empty() {
        for_both(|p| assert!(oids("invalid-empty.pem", p).is_none()));
    }

    #[test]
    fn oids_invalid_identifier_not_oid() {
        for_both(|p| assert!(oids("invalid-policy_identifier_not_oid.pem", p).is_none()));
    }

    #[test]
    fn oids_any_policy() {
        for_both(|p| assert_eq!(oids("anypolicy.pem", p).unwrap(), [ANY_POLICY_OID]));
    }

    #[test]
    fn oids_any_policy_with_qualifier() {
        for_both(|p| {
            assert_eq!(
                oids("anypolicy_with_qualifier.pem", p).unwrap(),
                [ANY_POLICY_OID]
            );
        });
    }

    #[test]
    fn oids_invalid_any_policy_with_custom_qualifier() {
        for_both(|p| {
            assert!(oids("invalid-anypolicy_with_custom_qualifier.pem", p).is_none());
        });
    }

    #[test]
    fn oids_one_policy() {
        for_both(|p| assert_eq!(oids("policy_1_2_3.pem", p).unwrap(), [POLICY_1_2_3_DER]));
    }

    #[test]
    fn oids_one_policy_with_qualifier() {
        for_both(|p| {
            assert_eq!(
                oids("policy_1_2_3_with_qualifier.pem", p).unwrap(),
                [POLICY_1_2_3_DER]
            );
        });
    }

    #[test]
    fn oids_one_policy_with_custom_qualifier() {
        for_both(|p| {
            let result = oids("policy_1_2_3_with_custom_qualifier.pem", p);
            if p {
                assert!(result.is_none());
            } else {
                assert_eq!(result.unwrap(), [POLICY_1_2_3_DER]);
            }
        });
    }

    #[test]
    fn oids_invalid_policy_with_duplicate_policy_oid() {
        for_both(|p| assert!(oids("invalid-policy_1_2_3_dupe.pem", p).is_none()));
    }

    #[test]
    fn oids_invalid_policy_with_empty_qualifiers_sequence() {
        for_both(|p| {
            assert!(oids("invalid-policy_1_2_3_with_empty_qualifiers_sequence.pem", p).is_none());
        });
    }

    #[test]
    fn oids_invalid_policy_information_has_unconsumed_data() {
        for_both(|p| {
            assert!(
                oids(
                    "invalid-policy_1_2_3_policyinformation_unconsumed_data.pem",
                    p
                )
                .is_none()
            );
        });
    }

    #[test]
    fn oids_invalid_policy_qualifier_info_has_unconsumed_data() {
        for_both(|p| {
            assert!(
                oids(
                    "invalid-policy_1_2_3_policyqualifierinfo_unconsumed_data.pem",
                    p
                )
                .is_none()
            );
        });
    }

    #[test]
    fn oids_two_policies() {
        for_both(|p| {
            assert_eq!(
                oids("policy_1_2_3_and_1_2_4.pem", p).unwrap(),
                [POLICY_1_2_3_DER, POLICY_1_2_4_DER]
            );
        });
    }

    #[test]
    fn oids_two_policies_with_qualifiers() {
        for_both(|p| {
            assert_eq!(
                oids("policy_1_2_3_and_1_2_4_with_qualifiers.pem", p).unwrap(),
                [POLICY_1_2_3_DER, POLICY_1_2_4_DER]
            );
        });
    }

    fn informations(name: &str, check: impl FnOnce(Option<Vec<PolicyInformation<'_>>>)) {
        let der = load_test_data(name);
        let mut errors = CertErrors::new();
        check(parse_certificate_policies_extension(&der, &mut errors));
    }

    #[test]
    fn extension_invalid_empty() {
        informations("invalid-empty.pem", |p| assert!(p.is_none()));
    }

    #[test]
    fn extension_invalid_policy_with_duplicate_policy_oid() {
        informations("invalid-policy_1_2_3_dupe.pem", |p| assert!(p.is_none()));
    }

    #[test]
    fn extension_one_policy_with_custom_qualifier() {
        informations("policy_1_2_3_with_custom_qualifier.pem", |policies| {
            let policies = policies.expect("parses");
            assert_eq!(policies.len(), 1);
            let policy = &policies[0];
            assert_eq!(policy.policy_oid, POLICY_1_2_3_DER);
            assert_eq!(policy.policy_qualifiers.len(), 1);
            let qualifier = policy.policy_qualifiers[0];
            assert_eq!(qualifier.qualifier_oid, [0x2a, 0x03, 0x04]);
            assert_eq!(qualifier.qualifier, [0x0c, 0x02, 0x68, 0x69]);
        });
    }

    #[test]
    fn extension_two_policies() {
        informations("policy_1_2_3_and_1_2_4.pem", |policies| {
            let policies = policies.expect("parses");
            assert_eq!(policies.len(), 2);
            assert_eq!(policies[0].policy_oid, POLICY_1_2_3_DER);
            assert!(policies[0].policy_qualifiers.is_empty());
            assert_eq!(policies[1].policy_oid, POLICY_1_2_4_DER);
            assert!(policies[1].policy_qualifiers.is_empty());
        });
    }

    #[test]
    fn extension_two_policies_with_qualifiers() {
        informations("policy_1_2_3_and_1_2_4_with_qualifiers.pem", |policies| {
            let policies = policies.expect("parses");
            assert_eq!(policies.len(), 2);
            let expected: [(&[u8], &[u8]); 2] = [
                (POLICY_1_2_3_DER, b"\x16\x19https://example.com/1_2_3"),
                (POLICY_1_2_4_DER, b"\x16\x18http://example.com/1_2_4"),
            ];
            for (policy, (oid, qualifier)) in policies.iter().zip(expected) {
                assert_eq!(policy.policy_oid, oid);
                assert_eq!(policy.policy_qualifiers.len(), 1);
                assert_eq!(policy.policy_qualifiers[0].qualifier_oid, CPS_POINTER_ID);
                assert_eq!(policy.policy_qualifiers[0].qualifier, qualifier);
            }
        });
    }
}

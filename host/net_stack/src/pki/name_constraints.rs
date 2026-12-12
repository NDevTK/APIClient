//! NameConstraints (BoringSSL pki/name_constraints.cc): RFC 5280 §4.2.1.10's name constraints extension and
//! the test of a certificate's names against it. rfc822Name, dNSName, directoryName and iPAddress are
//! processed; a constraint on any other form is honoured only as §4.2.1.10 requires of a critical extension,
//! by refusing every certificate that holds a name of that form.

use super::cert_errors::CertErrors;
use super::common_cert_errors::{
    NOT_PERMITTED_BY_NAME_CONSTRAINTS, TOO_MANY_NAME_CONSTRAINT_CHECKS,
};
use super::general_names::{
    FAILED_PARSING_GENERAL_NAME, GENERAL_NAME_ALL_TYPES, GENERAL_NAME_DIRECTORY_NAME,
    GENERAL_NAME_DNS_NAME, GENERAL_NAME_IP_ADDRESS, GENERAL_NAME_RFC822_NAME, GeneralNameTypes,
    GeneralNames, ParseGeneralNameIpAddressType, parse_general_name,
};
use super::ip_util::ip_address_matches_with_netmask;
use super::parser::Parser;
use super::verify_name_match::{find_email_addresses_in_name, verify_name_in_subtree};
use crate::ssl::bytestring::{CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC};

/// kSupportedNameTypes: the forms whose constraints are processed.
const SUPPORTED_NAME_TYPES: GeneralNameTypes = GENERAL_NAME_RFC822_NAME
    | GENERAL_NAME_DNS_NAME
    | GENERAL_NAME_DIRECTORY_NAME
    | GENERAL_NAME_IP_ADDRESS;

/// kMaxChecks: BoringSSL's bound on names times constraints, past which a certificate is refused with
/// TOO_MANY_NAME_CONSTRAINT_CHECKS rather than checked; Chrome's verdict on such a certificate is that error.
const MAX_CHECKS: usize = 1 << 20;

/// WildcardMatchType: with PartialMatch, `*.bar.com` matches the constraint `foo.bar.com`; with FullMatch it
/// matches `bar.com` and not `foo.bar.com`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WildcardMatchType {
    PartialMatch,
    FullMatch,
}

fn eq_no_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn ends_with_no_case(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len()
        && s.as_bytes()[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

/// DNSNameMatches: whether `name` is in the subtree `dns_constraint` names (§4.2.1.10: zero or more labels
/// added on the left), ASCII case-insensitively, after dropping one trailing dot from each. An empty constraint
/// matches everything, and one starting with a dot matches only subdomains, as other platforms read RFC 5280's
/// ambiguity. RFC 5280 does not specify wildcards; `wildcard_matching` treats `*.` names as verification does.
fn dns_name_matches(
    name: &str,
    dns_constraint: &str,
    wildcard_matching: WildcardMatchType,
) -> bool {
    if dns_constraint.is_empty() {
        return true;
    }
    let name = name.strip_suffix('.').unwrap_or(name);
    let mut dns_constraint = dns_constraint.strip_suffix('.').unwrap_or(dns_constraint);
    if wildcard_matching == WildcardMatchType::PartialMatch
        && name.len() > 2
        && name.starts_with("*.")
        && let Some(dot) = dns_constraint.find('.')
        && eq_no_case(&name[2..], &dns_constraint[dot + 1..])
    {
        return true;
    }
    if !ends_with_no_case(name, dns_constraint) {
        return false;
    }
    if name.len() == dns_constraint.len() {
        return true;
    }
    dns_constraint = dns_constraint.strip_prefix('.').unwrap_or(dns_constraint);
    // A subtree match ends at a label boundary: `foobar.com` is not under `bar.com`.
    name.len() > dns_constraint.len()
        && name.as_bytes()[name.len() - dns_constraint.len() - 1] == b'.'
}

/// ParseGeneralSubtrees: `GeneralSubtrees ::= SEQUENCE SIZE (1..MAX) OF GeneralSubtree`, each base added to
/// `subtrees` with iPAddress as address and netmask. §4.2.1.10 requires minimum zero and maximum absent; a
/// subtree with either is refused outright, which is stricter than §4.2.1.10 needs and rare in practice.
fn parse_general_subtrees<'a>(
    value: &'a [u8],
    subtrees: &mut GeneralNames<'a>,
    errors: &mut CertErrors,
) -> bool {
    let mut sequence_parser = Parser::new(value);
    if !sequence_parser.has_more() {
        return false;
    }
    while sequence_parser.has_more() {
        let Some(mut subtree_sequence) = sequence_parser.read_sequence() else {
            return false;
        };
        let Some(raw_general_name) = subtree_sequence.read_raw_tlv() else {
            return false;
        };
        if !parse_general_name(
            raw_general_name,
            ParseGeneralNameIpAddressType::IpAddressAndNetmask,
            subtrees,
            errors,
        ) {
            errors.add_error(&FAILED_PARSING_GENERAL_NAME);
            return false;
        }
        if subtree_sequence.has_more() {
            return false;
        }
    }
    true
}

/// A Dot-string's characters (RFC 2821 §4.1.2's atext and `.`), with no quoting and no whitespace.
fn is_allowed_rfc822_local_part(local_part: &str) -> bool {
    !local_part.is_empty()
        && local_part
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(&c))
}

/// A mailbox domain's characters, letters, digits, `-` and `.`; address literals are refused, since their
/// matching against domains is not specified.
fn is_allowed_rfc822_domain(domain: &str) -> bool {
    !domain.is_empty()
        && domain
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'.')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rfc822NameMatchType {
    Permitted,
    Excluded,
}

/// Rfc822NameMatches: §4.2.1.10's three rfc822Name constraint forms: a whole mailbox, `.domain` for any
/// address under the domain, and `host` for any address on the host. A constraint that does not parse answers
/// whichever way does not permit the name.
fn rfc822_name_matches(
    local_part: &str,
    domain: &str,
    rfc822_constraint: &str,
    match_type: Rfc822NameMatchType,
    case_insensitive_local_part: bool,
) -> bool {
    let error_value = match_type == Rfc822NameMatchType::Excluded;
    let components: Vec<&str> = rfc822_constraint.split('@').collect();
    let (constraint_local_part, constraint_domain) = match components[..] {
        [domain] => ("", domain),
        [local_part, domain] => {
            if !is_allowed_rfc822_local_part(local_part) {
                return error_value;
            }
            (local_part, domain)
        }
        _ => return error_value,
    };
    if !is_allowed_rfc822_domain(constraint_domain) {
        return error_value;
    }
    if !constraint_local_part.is_empty() {
        let local_matches = if case_insensitive_local_part {
            eq_no_case(local_part, constraint_local_part)
        } else {
            local_part == constraint_local_part
        };
        return local_matches && eq_no_case(domain, constraint_domain);
    }
    if constraint_domain.starts_with('.') {
        return ends_with_no_case(domain, constraint_domain);
    }
    eq_no_case(domain, constraint_domain)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameConstraints<'a> {
    permitted_subtrees: GeneralNames<'a>,
    excluded_subtrees: GeneralNames<'a>,
    constrained_name_types: GeneralNameTypes,
}

impl<'a> NameConstraints<'a> {
    /// Create: a NameConstraints extension's value, `SEQUENCE { permittedSubtrees [0] GeneralSubtrees
    /// OPTIONAL, excludedSubtrees [1] GeneralSubtrees OPTIONAL }` with at least one present (§4.2.1.10).
    pub fn create(
        extension_value: &'a [u8],
        is_critical: bool,
        errors: &mut CertErrors,
    ) -> Option<Self> {
        let mut name_constraints = Self::default();
        name_constraints
            .parse(extension_value, is_critical, errors)
            .then_some(name_constraints)
    }

    /// CreateFromPermittedSubtrees.
    pub fn create_from_permitted_subtrees(permitted_subtrees: GeneralNames<'a>) -> Self {
        Self {
            constrained_name_types: permitted_subtrees.present_name_types,
            permitted_subtrees,
            excluded_subtrees: GeneralNames::default(),
        }
    }

    /// Parse. An unsupported form constrains only when the extension is critical.
    fn parse(
        &mut self,
        extension_value: &'a [u8],
        is_critical: bool,
        errors: &mut CertErrors,
    ) -> bool {
        let mut extension_parser = Parser::new(extension_value);
        let Some(mut sequence_parser) = extension_parser.read_sequence() else {
            return false;
        };
        if extension_parser.has_more() {
            return false;
        }
        let counted = if is_critical {
            GENERAL_NAME_ALL_TYPES
        } else {
            SUPPORTED_NAME_TYPES
        };
        let Some(permitted_subtrees_value) =
            sequence_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED)
        else {
            return false;
        };
        if let Some(value) = permitted_subtrees_value
            && !parse_general_subtrees(value, &mut self.permitted_subtrees, errors)
        {
            return false;
        }
        self.constrained_name_types |= self.permitted_subtrees.present_name_types & counted;
        let Some(excluded_subtrees_value) =
            sequence_parser.read_optional_tag(CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED | 1)
        else {
            return false;
        };
        if let Some(value) = excluded_subtrees_value
            && !parse_general_subtrees(value, &mut self.excluded_subtrees, errors)
        {
            return false;
        }
        self.constrained_name_types |= self.excluded_subtrees.present_name_types & counted;
        if permitted_subtrees_value.is_none() && excluded_subtrees_value.is_none() {
            return false;
        }
        !sequence_parser.has_more()
    }

    /// IsPermittedCert: records NOT_PERMITTED_BY_NAME_CONSTRAINTS unless the certificate's names are
    /// permitted: its subjectAltName (None when absent), and its subject's RDNSequence contents, which with a
    /// subjectAltName present may be empty (§4.1.2.6; the SAN's criticality is the caller's to check). Without
    /// a SAN, the subject's emailAddress attributes are checked as rfc822Names (§4.2.1.10), their local part
    /// excluded case-insensitively since RFC 2821 and RFC 2985 disagree. A CN is not read as a host name.
    pub fn is_permitted_cert(
        &self,
        subject_rdn_sequence: &[u8],
        subject_alt_names: Option<&GeneralNames<'_>>,
        errors: &mut CertErrors,
    ) {
        let (ex, pe) = (&self.excluded_subtrees, &self.permitted_subtrees);
        let (name_count, constraint_count) = match subject_alt_names {
            Some(san) => (
                san.rfc822_names.len()
                    + san.dns_names.len()
                    + san.directory_names.len()
                    + san.ip_addresses.len(),
                ex.rfc822_names.len()
                    + pe.rfc822_names.len()
                    + ex.dns_names.len()
                    + pe.dns_names.len()
                    + ex.directory_names.len()
                    + pe.directory_names.len()
                    + ex.ip_address_ranges.len()
                    + pe.ip_address_ranges.len(),
            ),
            // BoringSSL counts the subject's bytes as its names.
            None => (
                subject_rdn_sequence.len(),
                ex.directory_names.len() + pe.directory_names.len(),
            ),
        };
        if constraint_count
            .checked_mul(name_count)
            .is_none_or(|check_count| check_count > MAX_CHECKS)
        {
            errors.add_error(&TOO_MANY_NAME_CONSTRAINT_CHECKS);
            return;
        }

        let mut subject_email_addresses_to_check = Vec::new();
        if subject_alt_names.is_none()
            && self.constrained_name_types & GENERAL_NAME_RFC822_NAME != 0
        {
            let Some(found) = find_email_addresses_in_name(subject_rdn_sequence) else {
                errors.add_error(&NOT_PERMITTED_BY_NAME_CONSTRAINTS);
                return;
            };
            subject_email_addresses_to_check = found;
        }

        if let Some(san) = subject_alt_names {
            // A form only a critical extension constrains, present in the SAN.
            let permitted = self.constrained_name_types & san.present_name_types & !SUPPORTED_NAME_TYPES == 0
                // rfc822Names are checked only under rfc822Name constraints, since a valid address may not parse.
                && (self.constrained_name_types & GENERAL_NAME_RFC822_NAME == 0
                    || san.rfc822_names.iter().all(|n| self.is_permitted_rfc822_name(n, false)))
                && san.dns_names.iter().all(|n| self.is_permitted_dns_name(n))
                && san.directory_names.iter().all(|n| self.is_permitted_directory_name(n))
                && san.ip_addresses.iter().all(|ip| self.is_permitted_ip(ip));
            if !permitted {
                errors.add_error(&NOT_PERMITTED_BY_NAME_CONSTRAINTS);
                return;
            }
        }

        for rfc822_name in &subject_email_addresses_to_check {
            // emailAddress values are valid for their string type, so a non-UTF-8 one cannot be a mailbox.
            let permitted = std::str::from_utf8(rfc822_name)
                .is_ok_and(|n| self.is_permitted_rfc822_name(n, true));
            if !permitted {
                errors.add_error(&NOT_PERMITTED_BY_NAME_CONSTRAINTS);
                return;
            }
        }

        if subject_alt_names.is_some() && subject_rdn_sequence.is_empty() {
            return;
        }
        if !self.is_permitted_directory_name(subject_rdn_sequence) {
            errors.add_error(&NOT_PERMITTED_BY_NAME_CONSTRAINTS);
        }
    }

    /// IsPermittedRfc822Name: whether the mailbox `name` (RFC 2821 §4.1.2, unquoted and without whitespace) is
    /// permitted. Quoted local parts are not parsed, so an address with characters only they allow is refused
    /// rather than compared naively.
    pub fn is_permitted_rfc822_name(
        &self,
        name: &str,
        case_insensitive_exclude_localpart: bool,
    ) -> bool {
        let components: Vec<&str> = name.split('@').collect();
        let [local_part, domain] = components[..] else {
            return false;
        };
        if !is_allowed_rfc822_local_part(local_part) || !is_allowed_rfc822_domain(domain) {
            return false;
        }
        if self.excluded_subtrees.rfc822_names.iter().any(|excluded| {
            rfc822_name_matches(
                local_part,
                domain,
                excluded,
                Rfc822NameMatchType::Excluded,
                case_insensitive_exclude_localpart,
            )
        }) {
            return false;
        }
        if self.permitted_subtrees.present_name_types & GENERAL_NAME_RFC822_NAME == 0 {
            return true;
        }
        self.permitted_subtrees
            .rfc822_names
            .iter()
            .any(|permitted| {
                rfc822_name_matches(
                    local_part,
                    domain,
                    permitted,
                    Rfc822NameMatchType::Permitted,
                    false,
                )
            })
    }

    /// IsPermittedDNSName: whether the host name `name` is permitted. A wildcard name is excluded when an
    /// exclusion could match any of its expansions, and permitted only when a permitted subtree holds them all.
    pub fn is_permitted_dns_name(&self, name: &str) -> bool {
        if self
            .excluded_subtrees
            .dns_names
            .iter()
            .any(|excluded| dns_name_matches(name, excluded, WildcardMatchType::PartialMatch))
        {
            return false;
        }
        if self.permitted_subtrees.present_name_types & GENERAL_NAME_DNS_NAME == 0 {
            return true;
        }
        self.permitted_subtrees
            .dns_names
            .iter()
            .any(|permitted| dns_name_matches(name, permitted, WildcardMatchType::FullMatch))
    }

    /// IsPermittedDirectoryName: whether RDNSequence contents `name_rdn_sequence` are permitted.
    pub fn is_permitted_directory_name(&self, name_rdn_sequence: &[u8]) -> bool {
        if self
            .excluded_subtrees
            .directory_names
            .iter()
            .any(|excluded| verify_name_in_subtree(name_rdn_sequence, excluded))
        {
            return false;
        }
        if self.permitted_subtrees.present_name_types & GENERAL_NAME_DIRECTORY_NAME == 0 {
            return true;
        }
        self.permitted_subtrees
            .directory_names
            .iter()
            .any(|permitted| verify_name_in_subtree(name_rdn_sequence, permitted))
    }

    /// IsPermittedIP: whether the address `ip` is permitted.
    pub fn is_permitted_ip(&self, ip: &[u8]) -> bool {
        if self
            .excluded_subtrees
            .ip_address_ranges
            .iter()
            .any(|(addr, mask)| ip_address_matches_with_netmask(ip, addr, mask))
        {
            return false;
        }
        if self.permitted_subtrees.present_name_types & GENERAL_NAME_IP_ADDRESS == 0 {
            return true;
        }
        self.permitted_subtrees
            .ip_address_ranges
            .iter()
            .any(|(addr, mask)| ip_address_matches_with_netmask(ip, addr, mask))
    }

    /// constrained_name_types: the forms constrained, an unsupported one only from a critical extension.
    pub fn constrained_name_types(&self) -> GeneralNameTypes {
        self.constrained_name_types
    }

    pub fn permitted_subtrees(&self) -> &GeneralNames<'a> {
        &self.permitted_subtrees
    }

    pub fn excluded_subtrees(&self) -> &GeneralNames<'a> {
        &self.excluded_subtrees
    }
}

/// pki/name_constraints_unittest.cc at b780f192, case for case: its statements translated one to one, each
/// TEST_P run with the extension critical and not, reading pki/testdata/name_constraints_unittest.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::cert_errors::Severity;
    use crate::pki::general_names::{
        GENERAL_NAME_EDI_PARTY_NAME, GENERAL_NAME_OTHER_NAME, GENERAL_NAME_REGISTERED_ID,
        GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER, GENERAL_NAME_X400_ADDRESS,
    };
    use crate::pki::test_helpers::{
        read_test_data_from_pem_file, required, sequence_value_from_string,
    };

    fn load_test_data(token: &'static str, basename: &str) -> Vec<u8> {
        let path = format!("testdata/name_constraints_unittest/{basename}");
        let mut blocks = read_test_data_from_pem_file(&path, &[required(token)]);
        blocks.remove(token).expect("required")
    }

    fn load_test_name(basename: &str) -> Vec<u8> {
        load_test_data("NAME", basename)
    }

    fn load_test_name_constraint(basename: &str) -> Vec<u8> {
        load_test_data("NAME CONSTRAINTS", basename)
    }

    fn load_test_subject_alt_name_data(basename: &str) -> Vec<u8> {
        load_test_data("SUBJECT ALTERNATIVE NAME", basename)
    }

    /// IsPermittedCert: no high-severity error, and the only one allowed is NOT_PERMITTED_BY_NAME_CONSTRAINTS.
    fn is_permitted_cert(
        name_constraints: &NameConstraints<'_>,
        subject_rdn_sequence: &[u8],
        subject_alt_names: Option<&GeneralNames<'_>>,
    ) -> bool {
        let mut errors = CertErrors::new();
        name_constraints.is_permitted_cert(subject_rdn_sequence, subject_alt_names, &mut errors);
        if !errors.contains_any_error_with_severity(Severity::High) {
            return true;
        }
        assert!(
            errors.contains_error(&NOT_PERMITTED_BY_NAME_CONSTRAINTS),
            "unexpected error {}",
            errors.to_debug_string()
        );
        false
    }

    fn find(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("the marker is in the test file")
    }

    #[test]
    fn parse_name_constraints_dns_names() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert!(name_constraints.is_permitted_dns_name("permitted.example.com"));
            assert!(name_constraints.is_permitted_dns_name("permitted.example.com."));
            assert!(name_constraints.is_permitted_dns_name("a.permitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("apermitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("apermitted.example.com."));
            assert!(name_constraints.is_permitted_dns_name("alsopermitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("excluded.permitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("a.excluded.permitted.example.com"));
            assert!(
                !name_constraints
                    .is_permitted_dns_name("stillnotpermitted.excluded.permitted.example.com")
            );
            assert!(
                !name_constraints
                    .is_permitted_dns_name("a.stillnotpermitted.excluded.permitted.example.com")
            );
            assert!(!name_constraints.is_permitted_dns_name("extraneousexclusion.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("a.extraneousexclusion.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("other.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("other.com"));
            // Wildcard names:
            // Pattern could match excluded.permitted.example.com, thus should not be
            // allowed.
            assert!(!name_constraints.is_permitted_dns_name("*.permitted.example.com"));
            // Entirely within excluded name, obviously not allowed.
            assert!(!name_constraints.is_permitted_dns_name("*.excluded.permitted.example.com"));
            // Within permitted.example.com and cannot match any exclusion, thus these are
            // allowed.
            assert!(name_constraints.is_permitted_dns_name("*.foo.permitted.example.com"));
            assert!(name_constraints.is_permitted_dns_name("*.alsopermitted.example.com"));
            // Matches permitted.example2.com, but also matches other .example2.com names
            // which are not in either permitted or excluded, so not allowed.
            assert!(!name_constraints.is_permitted_dns_name("*.example2.com"));
            // Partial wildcards are not supported, so these name are permitted even if
            // it seems like they shouldn't be. It's fine, since certificate verification
            // won't treat them as wildcard names either.
            assert!(name_constraints.is_permitted_dns_name("*xcluded.permitted.example.com"));
            assert!(name_constraints.is_permitted_dns_name("exclude*.permitted.example.com"));
            assert!(name_constraints.is_permitted_dns_name("excl*ded.permitted.example.com"));
            // Garbage wildcard data.
            assert!(!name_constraints.is_permitted_dns_name("*."));
            assert!(!name_constraints.is_permitted_dns_name("*.*"));
            assert!(!name_constraints.is_permitted_dns_name(".*"));
            assert!(!name_constraints.is_permitted_dns_name("*"));
            // Matches SAN with trailing dot.
            assert!(name_constraints.is_permitted_dns_name("permitted.example3.com"));
            assert!(name_constraints.is_permitted_dns_name("permitted.example3.com."));
            assert!(name_constraints.is_permitted_dns_name("a.permitted.example3.com"));
            assert!(name_constraints.is_permitted_dns_name("a.permitted.example3.com."));
            assert_eq!(
                GENERAL_NAME_DNS_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-permitted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-dnsname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-directoryname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-ipaddress.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_with_multiple_levels_between_excluded_and_permitted() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname2.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // Matches permitted exactly.
            assert!(name_constraints.is_permitted_dns_name("com"));
            // Contained within permitted and doesn't match excluded (foo.bar.com).
            assert!(name_constraints.is_permitted_dns_name("bar.com"));
            assert!(name_constraints.is_permitted_dns_name("baz.bar.com"));
            // Matches excluded exactly.
            assert!(!name_constraints.is_permitted_dns_name("foo.bar.com"));
            // Contained within excluded.
            assert!(!name_constraints.is_permitted_dns_name("baz.foo.bar.com"));
            // Cannot match anything within excluded.
            assert!(name_constraints.is_permitted_dns_name("*.baz.bar.com"));
            // Wildcard hostnames only match a single label, so cannot match excluded
            // which has two labels before .com.
            assert!(name_constraints.is_permitted_dns_name("*.com"));
            // Partial match of foo.bar.com.
            assert!(!name_constraints.is_permitted_dns_name("*.bar.com"));
            // All expansions of wildcard are within excluded.
            assert!(!name_constraints.is_permitted_dns_name("*.foo.bar.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_permitted_with_leading_dot() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname-permitted_with_leading_dot.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // A permitted dNSName constraint of ".bar.com" should only match subdomains
            // of .bar.com, but not bar.com itself.
            assert!(!name_constraints.is_permitted_dns_name("com"));
            assert!(!name_constraints.is_permitted_dns_name("bar.com"));
            assert!(!name_constraints.is_permitted_dns_name("foobar.com"));
            assert!(name_constraints.is_permitted_dns_name("foo.bar.com"));
            assert!(name_constraints.is_permitted_dns_name("*.bar.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_excluded_with_leading_dot() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname-excluded_with_leading_dot.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // An excluded dNSName constraint of ".bar.com" should only match subdomains
            // of .bar.com, but not bar.com itself.
            assert!(name_constraints.is_permitted_dns_name("com"));
            assert!(name_constraints.is_permitted_dns_name("bar.com"));
            assert!(name_constraints.is_permitted_dns_name("foobar.com"));
            assert!(!name_constraints.is_permitted_dns_name("foo.bar.com"));
            assert!(!name_constraints.is_permitted_dns_name("*.bar.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_permitted_two_dot() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname-permitted_two_dot.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // A dNSName constraint of ".." isn't meaningful. Shouldn't match anything.
            assert!(!name_constraints.is_permitted_dns_name("com"));
            assert!(!name_constraints.is_permitted_dns_name("com."));
            assert!(!name_constraints.is_permitted_dns_name("foo.com"));
            assert!(!name_constraints.is_permitted_dns_name("*.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_exclude_only() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // Only "excluded.permitted.example.com" is excluded, and since permitted is
            // empty, any dNSName outside that is allowed.
            assert!(name_constraints.is_permitted_dns_name(""));
            assert!(name_constraints.is_permitted_dns_name("foo.com"));
            assert!(name_constraints.is_permitted_dns_name("permitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("excluded.permitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("a.excluded.permitted.example.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_exclude_all() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname-excludeall.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // "permitted.example.com" is in the permitted section, but since "" is
            // excluded, nothing is permitted.
            assert!(!name_constraints.is_permitted_dns_name(""));
            assert!(!name_constraints.is_permitted_dns_name("foo.com"));
            assert!(!name_constraints.is_permitted_dns_name("permitted.example.com"));
            assert!(!name_constraints.is_permitted_dns_name("foo.permitted.example.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_exclude_dot() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("dnsname-exclude_dot.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // "." is excluded, which should match nothing.
            assert!(!name_constraints.is_permitted_dns_name("foo.com"));
            assert!(name_constraints.is_permitted_dns_name("permitted.example.com"));
            assert!(name_constraints.is_permitted_dns_name("foo.permitted.example.com"));
        }
    }

    #[test]
    fn parse_name_constraints_dns_names_fail_on_invalid_ia5_string() {
        for is_critical in [true, false] {
            let mut a = load_test_name_constraint("dnsname.pem");
            let replace_location = find(&a, b"permitted.example2.com");
            a[replace_location] = 0xff;
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&a, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_directory_names() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("directoryname.pem");
            let name_us = load_test_name("name-us.pem");
            let name_us_ca = load_test_name("name-us-california.pem");
            let name_us_ca_mountain_view = load_test_name("name-us-california-mountain_view.pem");
            let name_us_az = load_test_name("name-us-arizona.pem");
            let name_jp = load_test_name("name-jp.pem");
            let name_jp_tokyo = load_test_name("name-jp-tokyo.pem");
            let name_de = load_test_name("name-de.pem");
            let name_ca = load_test_name("name-ca.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // Not in any permitted subtree.
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_ca))
            );
            // Within the permitted C=US subtree.
            assert!(
                name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_us))
            );
            // Within the permitted C=US subtree.
            assert!(
                name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_us_az))
            );
            // Within the permitted C=US subtree, however the excluded C=US,ST=California
            // subtree takes priority.
            assert!(
                !name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_us_ca))
            );
            // Within the permitted C=US subtree as well as the permitted
            // C=US,ST=California,L=Mountain View subtree, however the excluded
            // C=US,ST=California subtree still takes priority.
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(
                    &name_us_ca_mountain_view
                ))
            );
            // Not in any permitted subtree, and also inside the extraneous excluded C=DE
            // subtree.
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_de))
            );
            // Not in any permitted subtree.
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_jp))
            );
            // Within the permitted C=JP,ST=Tokyo subtree.
            assert!(
                name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_jp_tokyo))
            );
            assert_eq!(
                GENERAL_NAME_DIRECTORY_NAME,
                name_constraints.constrained_name_types()
            );
            // Within the permitted C=US subtree.
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us),
                None /* subject_alt_names */
            ));
            // Within the permitted C=US subtree, however the excluded C=US,ST=California
            // subtree takes priority.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_ca),
                None /* subject_alt_names */
            ));
            let san_der = load_test_subject_alt_name_data("san-permitted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-dnsname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-directoryname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-ipaddress.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_directory_names_exclude_only() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("directoryname-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name_empty = load_test_name("name-empty.pem");
            let name_us = load_test_name("name-us.pem");
            let name_us_ca = load_test_name("name-us-california.pem");
            let name_us_ca_mountain_view = load_test_name("name-us-california-mountain_view.pem");
            // Only "C=US,ST=California" is excluded, and since permitted is empty,
            // any directoryName outside that is allowed.
            assert!(
                name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_empty))
            );
            assert!(
                name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_us))
            );
            assert!(
                !name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_us_ca))
            );
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(
                    &name_us_ca_mountain_view
                ))
            );
        }
    }

    #[test]
    fn parse_name_constraints_directory_names_exclude_all() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("directoryname-excludeall.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name_empty = load_test_name("name-empty.pem");
            let name_us = load_test_name("name-us.pem");
            let name_us_ca = load_test_name("name-us-california.pem");
            // Loaded and unused, as in BoringSSL's test.
            let _name_us_ca_mountain_view = load_test_name("name-us-california-mountain_view.pem");
            let name_jp = load_test_name("name-jp.pem");
            // "C=US" is in the permitted section, but since an empty
            // directoryName is excluded, nothing is permitted.
            assert!(
                !name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_empty))
            );
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_us))
            );
            assert!(
                !name_constraints
                    .is_permitted_directory_name(sequence_value_from_string(&name_us_ca))
            );
            assert!(
                !name_constraints.is_permitted_directory_name(sequence_value_from_string(&name_jp))
            );
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // IPv4 tests:
            // Not in any permitted range.
            assert!(!name_constraints.is_permitted_ip(&[192, 169, 0, 1]));
            // Within the permitted 192.168.0.0/255.255.0.0 range.
            assert!(name_constraints.is_permitted_ip(&[192, 168, 0, 1]));
            // Within the permitted 192.168.0.0/255.255.0.0 range, however the
            // excluded 192.168.5.0/255.255.255.0 takes priority.
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 5, 1]));
            // Within the permitted 192.168.0.0/255.255.0.0 range as well as the
            // permitted 192.168.5.32/255.255.255.224 range, however the excluded
            // 192.168.5.0/255.255.255.0 still takes priority.
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 5, 33]));
            // Not in any permitted range. (Just outside the
            // 192.167.5.32/255.255.255.224 range.)
            assert!(!name_constraints.is_permitted_ip(&[192, 167, 5, 31]));
            // Within the permitted 192.167.5.32/255.255.255.224 range.
            assert!(name_constraints.is_permitted_ip(&[192, 167, 5, 32]));
            // Within the permitted 192.167.5.32/255.255.255.224 range.
            assert!(name_constraints.is_permitted_ip(&[192, 167, 5, 63]));
            // Not in any permitted range. (Just outside the
            // 192.167.5.32/255.255.255.224 range.)
            assert!(!name_constraints.is_permitted_ip(&[192, 167, 5, 64]));
            // Not in any permitted range, and also inside the extraneous excluded
            // 192.166.5.32/255.255.255.224 range.
            assert!(!name_constraints.is_permitted_ip(&[192, 166, 5, 32]));
            // IPv6 tests:
            // Not in any permitted range.
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 0, 0, 0, 1])
            );
            // Within the permitted
            // 102:304:506:708:90a:b0c::/ffff:ffff:ffff:ffff:ffff:ffff:: range.
            assert!(
                name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0, 0, 0, 1])
            );
            // Within the permitted
            // 102:304:506:708:90a:b0c::/ffff:ffff:ffff:ffff:ffff:ffff:: range, however
            // the excluded
            // 102:304:506:708:90a:b0c:500:0/ffff:ffff:ffff:ffff:ffff:ffff:ff00:0 takes
            // priority.
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 5, 0, 0, 1])
            );
            // Within the permitted
            // 102:304:506:708:90a:b0c::/ffff:ffff:ffff:ffff:ffff:ffff:: range as well
            // as the permitted
            // 102:304:506:708:90a:b0c:520:0/ffff:ffff:ffff:ffff:ffff:ffff:ff60:0,
            // however the excluded
            // 102:304:506:708:90a:b0c:500:0/ffff:ffff:ffff:ffff:ffff:ffff:ff00:0 takes
            // priority.
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 5, 33, 0, 1])
            );
            // Not in any permitted range. (Just outside the
            // 102:304:506:708:90a:b0b:520:0/ffff:ffff:ffff:ffff:ffff:ffff:ff60:0
            // range.)
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 11, 5, 31, 255, 255])
            );
            // Within the permitted
            // 102:304:506:708:90a:b0b:520:0/ffff:ffff:ffff:ffff:ffff:ffff:ff60:0 range.
            assert!(
                name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 11, 5, 32, 0, 0])
            );
            // Within the permitted
            // 102:304:506:708:90a:b0b:520:0/ffff:ffff:ffff:ffff:ffff:ffff:ff60:0 range.
            assert!(
                name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 11, 5, 63, 255, 255])
            );
            // Not in any permitted range. (Just outside the
            // 102:304:506:708:90a:b0b:520:0/ffff:ffff:ffff:ffff:ffff:ffff:ff60:0
            // range.)
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 11, 5, 64, 0, 0])
            );
            // Not in any permitted range, and also inside the extraneous excluded
            // 102:304:506:708:90a:b0a:520:0/ffff:ffff:ffff:ffff:ffff:ffff:ff60:0 range.
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 10, 5, 33, 0, 1])
            );
            assert_eq!(
                GENERAL_NAME_IP_ADDRESS,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-permitted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-dnsname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-directoryname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-excluded-ipaddress.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_exclude_only() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // Only 192.168.5.0/255.255.255.0 is excluded, and since permitted is empty,
            // any iPAddress outside that is allowed.
            assert!(name_constraints.is_permitted_ip(&[192, 168, 0, 1]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 5, 1]));
            assert!(
                name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 0, 0, 0, 1])
            );
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_exclude_all() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-excludeall.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // 192.168.0.0/255.255.0.0 and
            // 102:304:506:708:90a:b0c::/ffff:ffff:ffff:ffff:ffff:ffff:: are permitted,
            // but since 0.0.0.0/0 and ::/0 are excluded nothing is permitted.
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 0, 1]));
            assert!(!name_constraints.is_permitted_ip(&[1, 1, 1, 1]));
            assert!(
                !name_constraints
                    .is_permitted_ip(&[2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1])
            );
            assert!(
                !name_constraints
                    .is_permitted_ip(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 0, 0, 0, 1])
            );
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_netmask_permit_single_host() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-permit_singlehost.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert!(!name_constraints.is_permitted_ip(&[0, 0, 0, 0]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 1]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 2]));
            assert!(name_constraints.is_permitted_ip(&[192, 168, 1, 3]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 4]));
            assert!(!name_constraints.is_permitted_ip(&[255, 255, 255, 255]));
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_netmask_permit_prefix_len31() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-permit_prefix31.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert!(!name_constraints.is_permitted_ip(&[0, 0, 0, 0]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 1]));
            assert!(name_constraints.is_permitted_ip(&[192, 168, 1, 2]));
            assert!(name_constraints.is_permitted_ip(&[192, 168, 1, 3]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 4]));
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 5]));
            assert!(!name_constraints.is_permitted_ip(&[255, 255, 255, 255]));
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_netmask_permit_prefix_len1() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-permit_prefix1.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert!(!name_constraints.is_permitted_ip(&[0, 0, 0, 0]));
            assert!(!name_constraints.is_permitted_ip(&[0x7F, 0xFF, 0xFF, 0xFF]));
            assert!(name_constraints.is_permitted_ip(&[0x80, 0, 0, 0]));
            assert!(name_constraints.is_permitted_ip(&[0xFF, 0xFF, 0xFF, 0xFF]));
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_netmask_permit_all() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-permit_all.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert!(name_constraints.is_permitted_ip(&[0, 0, 0, 0]));
            assert!(name_constraints.is_permitted_ip(&[192, 168, 1, 1]));
            assert!(name_constraints.is_permitted_ip(&[255, 255, 255, 255]));
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_fail_on_invalid_addr() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-invalid_addr.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&a, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_ip_addresses_fail_on_invalid_mask_not_contiguous() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-invalid_mask_not_contiguous_1.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&a, is_critical, &mut errors).is_none());
            let a = load_test_name_constraint("ipaddress-invalid_mask_not_contiguous_2.pem");
            assert!(NameConstraints::create(&a, is_critical, &mut errors).is_none());
            let a = load_test_name_constraint("ipaddress-invalid_mask_not_contiguous_3.pem");
            assert!(NameConstraints::create(&a, is_critical, &mut errors).is_none());
            let a = load_test_name_constraint("ipaddress-invalid_mask_not_contiguous_4.pem");
            assert!(NameConstraints::create(&a, is_critical, &mut errors).is_none());
        }
    }

    // Test that v4/v6 mapping is not applied when evaluating name constraints.
    #[test]
    fn parse_name_constraints_ip_addresses_mapped() {
        for is_critical in [true, false] {
            let a = load_test_name_constraint("ipaddress-mapped_addrs.pem");
            let mut errors = CertErrors::new();
            let name_constraints = NameConstraints::create(&a, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            // 192.168.1.0/24 is a permitted subtree.
            assert!(name_constraints.is_permitted_ip(&[192, 168, 1, 0]));
            // This does not cover ::ffff:192.168.1.0.
            assert!(
                !name_constraints
                    .is_permitted_ip(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 192, 168, 1, 0])
            );
            // 192.168.1.1 is excluded.
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 1, 1]));
            // ::ffff:192.168.1.2 is excluded, but that does not exclude 192.168.1.2.
            assert!(name_constraints.is_permitted_ip(&[192, 168, 1, 2]));
            // ::ffff:192.168.2.0/120 is a permitted subtree.
            assert!(
                name_constraints
                    .is_permitted_ip(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 192, 168, 2, 0])
            );
            // This does not cover 192.168.2.0.
            assert!(!name_constraints.is_permitted_ip(&[192, 168, 2, 0]));
            // ::ffff:192.168.2.1 is excluded.
            assert!(
                !name_constraints
                    .is_permitted_ip(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 192, 168, 2, 1])
            );
            // 192.168.2.2 is excluded, but that does not exclude ::ffff:192.168.2.2.
            assert!(
                name_constraints
                    .is_permitted_ip(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 192, 168, 2, 2])
            );
        }
    }

    #[test]
    fn parse_name_constraints_other_names_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("othername-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_OTHER_NAME,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-othername.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_other_names_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("othername-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_OTHER_NAME,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-othername.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_names_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-domaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-localpartcase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-quoted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // `"foo"@example.com` and `foo@example.com` are the same address, but we
            // don't support quoted address at all.
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-ipv4.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-multiple.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // SAN contains multiple email addresses, only the first matches the
            // permitted constraint.
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_names_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-domaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-localpartcase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // Excluded names are matched case-sensitive in the local-part for addresses
            // from subjectAlternativeName, so this is allowed.
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-ipv4.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_hostname_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted-hostname.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-domaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-localpartcase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty-localpart.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-quoted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // `"foo"@example.com` would match `example.com` hostname, but we don't
            // support quoted address at all.
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-multiple.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // SAN contains multiple email addresses, all match the permitted hostname.
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_hostname_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded-hostname.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-domaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-localpartcase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty-localpart.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_hostname_with_at_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der =
                load_test_name_constraint("rfc822name-permitted-hostnamewithat.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty-localpart.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-domaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-localpartcase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_hostname_with_at_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der =
                load_test_name_constraint("rfc822name-excluded-hostnamewithat.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty-localpart.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-domaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-localpartcase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_subdomain_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted-subdomains.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_subdomain_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded-subdomains.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomaincase.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain-no-at.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain-two-ats.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_empty_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted-empty.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_empty_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded-empty.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_i_pv4_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted-ipv4.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-ipv4.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_rfc822_name_i_pv4_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded-ipv4.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            assert_eq!(
                GENERAL_NAME_RFC822_NAME,
                name_constraints.constrained_name_types()
            );
            let san_der = load_test_subject_alt_name_data("san-rfc822name.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-empty.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
            let san_der = load_test_subject_alt_name_data("san-rfc822name-ipv4.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_quoted_rfc822_san_with_no_rfc822_constraints() {
        for is_critical in [true, false] {
            // Load an unrelated (non-rfc822) constraint.
            let constraints_der = load_test_name_constraint("othername-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let san_der = load_test_subject_alt_name_data("san-rfc822name-quoted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // A rfc822 in SAN with quotes should be allowed since we only try to parse
            // the name if we are enforcing a constraint against it.
            assert!(is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_quoted_rfc822_san_matches_quoted_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted-quoted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let san_der = load_test_subject_alt_name_data("san-rfc822name-quoted.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // Both SAN and constraint are `"foo"@example.com`, but we don't support
            // quoted address at all.
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_unquoted_rfc822_san_not_matching_quoted_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded-quoted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let san_der = load_test_subject_alt_name_data("san-rfc822name-subdomain.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            // The name `foo@subdomain.example.com` should be allowed since it doesn't
            // match an exclude of `"foo"@example.com`, but we don't support quoted
            // address at all so this is not allowed.
            assert!(!is_permitted_cert(&name_constraints, &[], Some(&san)));
        }
    }

    #[test]
    fn parse_name_constraints_x400_addresss_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("x400address-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_X400_ADDRESS,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-x400address.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_x400_addresss_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("x400address-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_X400_ADDRESS,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-x400address.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_edi_party_names_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("edipartyname-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_EDI_PARTY_NAME,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-edipartyname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_edi_party_names_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("edipartyname-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_EDI_PARTY_NAME,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-edipartyname.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_ur_is_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("uri-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-uri.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_ur_is_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("uri-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_UNIFORM_RESOURCE_IDENTIFIER,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-uri.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_registered_i_ds_in_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("registeredid-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_REGISTERED_ID,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-registeredid.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_registered_i_ds_in_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("registeredid-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            if is_critical {
                assert_eq!(
                    GENERAL_NAME_REGISTERED_ID,
                    name_constraints.constrained_name_types()
                );
            } else {
                assert_eq!(0, name_constraints.constrained_name_types());
            }
            let san_der = load_test_subject_alt_name_data("san-registeredid.pem");
            let san =
                GeneralNames::create(&san_der, &mut CertErrors::new()).expect("Create failed");
            assert_eq!(
                !is_critical,
                is_permitted_cert(&name_constraints, &[], Some(&san))
            );
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_general_subtree_with_minimum_zero_encoded_unnecessarily() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("dnsname-with_min_0.pem");
            // The value should not be in the DER encoding if it is the default. But this
            // could be changed to allowed if there are buggy encoders out there that
            // include it anyway.
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_general_subtree_with_minimum() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("dnsname-with_min_1.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_general_subtree_with_minimum_zero_encoded_unnecessarily_and_maximum()
     {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("dnsname-with_min_0_and_max.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_general_subtree_with_minimum_and_maximum() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("dnsname-with_min_1_and_max.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_general_subtree_with_maximum() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("dnsname-with_max.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_empty_extension_value() {
        for is_critical in [true, false] {
            let constraints_der: Vec<u8> = Vec::new();
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_no_permitted_and_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("invalid-no_subtrees.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_empty_permitted() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("invalid-empty_permitted_subtree.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_fails_on_empty_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("invalid-empty_excluded_subtree.pem");
            let mut errors = CertErrors::new();
            assert!(NameConstraints::create(&constraints_der, is_critical, &mut errors).is_none());
        }
    }

    #[test]
    fn parse_name_constraints_is_permitted_cert_subject_email_address_no_email_constraint() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("directoryname.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name = load_test_name("name-us-arizona-email.pem");
            // Name constraints don't contain rfc822Name, so emailAddress in subject is
            // allowed regardless.
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            let name = load_test_name("name-us-arizona-email-invalidstring.pem");
            // Name constraints don't contain rfc822Name, so emailAddress in subject is
            // allowed regardless.
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
        }
    }

    #[test]
    fn parse_name_constraints_is_permitted_cert_subject_email_address_is_ok() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted-hostname.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name = load_test_name("name-us-arizona-email.pem");
            // Name constraints contain rfc822Name, and the address matches the
            // constraint (which is all addresses on the hostname.)
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            let name = load_test_name("name-us-arizona-email-invalidstring.pem");
            // The bytes of the name string match, but the string type is VISIBLESTRING
            // which is not supported, so this should fail.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            let name = load_test_name("name-us-arizona-email-multiple.pem");
            // Subject contains multiple rfc822Names, and they all match the constraint
            // (which is all addresses on the hostname.)
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
        }
    }

    #[test]
    fn parse_name_constraints_is_permitted_cert_subject_email_address_is_not_ok() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-permitted.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name = load_test_name("name-us-arizona-email.pem");
            // Name constraints contain rfc822Name, and the address does not match the
            // constraint.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            // Address is a case-insensitive match, but name constraints (permitted) are
            // case-sensitive, so this fails.
            let name = load_test_name("name-us-arizona-email-localpartcase.pem");
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            let name = load_test_name("name-us-arizona-email-multiple.pem");
            // Subject contains multiple rfc822Names, and only the first one matches the
            // constraint.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
        }
    }

    #[test]
    fn parse_name_constraints_is_permitted_cert_subject_email_address_excluded() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("rfc822name-excluded.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name = load_test_name("name-us-arizona-email.pem");
            // Name constraints contain excluded rfc822Name, and the address does not
            // match the constraint.
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            // Name constraints for excluded are done case-insensitive in the local part,
            // so this is not allowed.
            let name = load_test_name("name-us-arizona-email-localpartcase.pem");
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
            let name = load_test_name("name-us-arizona-email-multiple.pem");
            // Subject contains multiple rfc822Names, and one of them is excluded by the
            // constraint.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name),
                /*subject_alt_names=*/ None
            ));
        }
    }

    // Hostname in commonName is not allowed (crbug.com/308330), so these are tests
    // are not particularly interesting, just verifying that the commonName is
    // ignored for dNSName constraints.
    #[test]
    fn parse_name_constraints_is_permitted_cert_subject_dns_names() {
        for is_critical in [true, false] {
            let constraints_der = load_test_name_constraint("directoryname_and_dnsname.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name_us_az_foocom = load_test_name("name-us-arizona-foo.com.pem");
            // The subject is within permitted directoryName constraints, so permitted.
            // (The commonName hostname is not within permitted dNSName constraints, so
            // this would not be permitted if hostnames in commonName were checked.)
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_az_foocom),
                None /* subject_alt_names */
            ));
            let name_us_az_permitted = load_test_name("name-us-arizona-permitted.example.com.pem");
            // The subject is in permitted directoryName and the commonName is within
            // permitted dNSName constraints, so this should be permitted regardless if
            // hostnames in commonName are checked or not.
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_az_permitted),
                None /* subject_alt_names */
            ));
            let name_us_ca_permitted =
                load_test_name("name-us-california-permitted.example.com.pem");
            // The subject is within the excluded C=US,ST=California directoryName, so
            // this should not be allowed, regardless of checking the
            // permitted.example.com in commonName.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_ca_permitted),
                None /* subject_alt_names */
            ));
        }
    }

    // IP addresses in commonName are not allowed (crbug.com/308330), so these are
    // tests are not particularly interesting, just verifying that the commonName is
    // ignored for iPAddress constraints.
    #[test]
    fn parse_name_constraints_is_permitted_cert_subject_ip_addresses() {
        for is_critical in [true, false] {
            let constraints_der =
                load_test_name_constraint("directoryname_and_dnsname_and_ipaddress.pem");
            let mut errors = CertErrors::new();
            let name_constraints =
                NameConstraints::create(&constraints_der, is_critical, &mut errors);
            let name_constraints = name_constraints.expect("NameConstraints::Create");
            let name_us_az_1_1_1_1 = load_test_name("name-us-arizona-1.1.1.1.pem");
            // The subject is within permitted directoryName constraints, so permitted.
            // (The commonName IP address is not within permitted iPAddresses constraints,
            // so this would not be permitted if IP addresses in commonName were checked.)
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_az_1_1_1_1),
                None /* subject_alt_names */
            ));
            let name_us_az_192_168_1_1 = load_test_name("name-us-arizona-192.168.1.1.pem");
            // The subject is in permitted directoryName and the commonName is within
            // permitted iPAddress constraints, so this should be permitted regardless if
            // IP addresses in commonName are checked or not.
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_az_192_168_1_1),
                None /* subject_alt_names */
            ));
            let name_us_ca_192_168_1_1 = load_test_name("name-us-california-192.168.1.1.pem");
            // The subject is within the excluded C=US,ST=California directoryName, so
            // this should not be allowed, regardless of checking the
            // IP address in commonName.
            assert!(!is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_ca_192_168_1_1),
                None /* subject_alt_names */
            ));
            let name_us_az_ipv6 = load_test_name("name-us-arizona-ipv6.pem");
            // The subject is within permitted directoryName constraints, so permitted.
            // (The commonName is an ipv6 address which wasn't supported in the past, but
            // since commonName checking is ignored entirely, this is permitted.)
            assert!(is_permitted_cert(
                &name_constraints,
                sequence_value_from_string(&name_us_az_ipv6),
                None /* subject_alt_names */
            ));
        }
    }
}

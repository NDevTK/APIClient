//! Chromium net/cert/cert_verify_proc.cc and .h at 159.0.8154.112: what every certificate verifier takes, and
//! CertVerifyProc::Verify, the checks Chrome adds around a verifier's own (VerifyInternal) whatever the
//! platform: the signature algorithms' consistency, the name match, the stapled OCSP response, known
//! interception keys, the name-constrained roots, weak keys, validity length and non-unique names.
//!
//! Chrome's UMA histograms (key sizes, trust anchors) and the NetLog are not ported; neither changes a result.

use std::rc::Rc;
use std::sync::Arc;

use public_suffix::{PrivateRegistryFilter, UnknownRegistryFilter};

use super::asn1_util::extract_signature_algorithms_from_der_cert;
use super::cert_status_flags::*;
use super::cert_verify_result::CertVerifyResult;
use super::crl_set::CrlSet;
use super::internal::revocation_checker::MAX_REVOCATION_LEAF_UPDATE_AGE;
use super::require_ct_delegate::RequireCtDelegate;
use super::x509_certificate::{PublicKeyType, X509Certificate};
use crate::base::net_errors::{NetError, OK, is_certificate_error};
use crate::base::registry_controlled_domains::host_has_registry_controlled_domain;
use crate::base::time::{Time, TimeDelta};
use crate::base::url_util::{canonicalize_host, is_hostname_non_unique};
use crate::pki::ocsp::{OcspVerifyResponseStatus, OcspVerifyResult, check_ocsp_der};
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::signature_algorithm::{SignatureAlgorithm, parse_signature_algorithm};
use crate::url::url_canon_ip::CanonHostInfo;

/// VerifyFlags.
pub type VerifyFlags = i32;
/// VERIFY_REV_CHECKING_ENABLED: soft-fail online revocation checking. No effect with
/// VERIFY_DISABLE_NETWORK_FETCHES.
pub const VERIFY_REV_CHECKING_ENABLED: VerifyFlags = 1 << 0;
/// VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS: hard-fail online revocation checking for chains to roots that
/// are not known roots. No effect with VERIFY_DISABLE_NETWORK_FETCHES.
pub const VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS: VerifyFlags = 1 << 1;
/// VERIFY_DISABLE_NETWORK_FETCHES: no AIA or revocation fetches.
pub const VERIFY_DISABLE_NETWORK_FETCHES: VerifyFlags = 1 << 2;
/// VERIFY_SXG_CT_REQUIREMENTS: Signed Exchanges' stricter CT requirements.
pub const VERIFY_SXG_CT_REQUIREMENTS: VerifyFlags = 1 << 3;

/// CIDR: an address and its netmask, each 4 or 16 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cidr {
    pub ip: Vec<u8>,
    pub mask: Vec<u8>,
}

/// CertificateWithConstraints: a certificate with name constraints given outside it.
#[derive(Clone)]
pub struct CertificateWithConstraints {
    pub certificate: Arc<ParsedCertificate>,
    pub permitted_dns_names: Vec<String>,
    pub permitted_cidrs: Vec<Cidr>,
}

/// InstanceParams: the trust configuration a verifier is created with.
#[derive(Clone, Default)]
pub struct InstanceParams {
    /// Anchors beside the system store's.
    pub additional_trust_anchors: ParsedCertificateList,
    /// Anchors whose own constraints and validity are enforced.
    pub additional_trust_anchors_with_enforced_constraints: ParsedCertificateList,
    /// Anchors with name constraints given outside them.
    pub additional_trust_anchors_with_constraints: Vec<CertificateWithConstraints>,
    /// Trusted leaves, possibly with name constraints given outside them.
    pub additional_trust_leafs: Vec<CertificateWithConstraints>,
    /// Certificates trusted as anchors or leaves, possibly with name constraints given outside them.
    pub additional_trust_anchors_and_leafs: Vec<CertificateWithConstraints>,
    /// Untrusted intermediates offered to path building.
    pub additional_untrusted_authorities: ParsedCertificateList,
    /// DER SubjectPublicKeyInfos to distrust.
    pub additional_distrusted_spkis: Vec<Vec<u8>>,
    /// Decides whether CT is required for each verification; None when CT is not enabled. The product leaves
    /// it None: Chrome's ChromeRequireCTDelegate answers REQUIRED, as None does, without enterprise policy,
    /// which the product has none of.
    pub require_ct_delegate: Option<Rc<dyn RequireCtDelegate>>,
}

/// IsWeakKey: an RSA key under 1024 bits. Weak keys of other types are not found.
fn is_weak_key(key_type: PublicKeyType, size_bits: usize) -> bool {
    match key_type {
        PublicKeyType::Rsa => size_bits < 1024,
        PublicKeyType::Unknown | PublicKeyType::Ecdsa => false,
    }
}

/// ExaminePublicKeys: whether any certificate of `cert`'s chain has a weak key.
fn examine_public_keys(cert: &X509Certificate) -> bool {
    cert.cert_buffers().iter().any(|buffer| {
        let (size_bits, key_type) = X509Certificate::get_public_key_info(buffer);
        is_weak_key(key_type, size_bits)
    })
}

/// BestEffortCheckOCSP: `raw_response` checked for `certificate`'s leaf against the certificate after it in the
/// chain, or the leaf itself when it is alone and self-signed. MISSING without a response; NOT_CHECKED when no
/// issuer is known.
fn best_effort_check_ocsp(
    raw_response: &[u8],
    certificate: &X509Certificate,
    now: Time,
    verify_result: &mut OcspVerifyResult,
) {
    if raw_response.is_empty() {
        *verify_result = OcspVerifyResult {
            response_status: OcspVerifyResponseStatus::Missing,
            ..OcspVerifyResult::default()
        };
        return;
    }
    let cert_der: &[u8] = certificate.cert_buffer();
    let issuer_der: &[u8] = match certificate.intermediate_buffers().first() {
        Some(issuer) => issuer,
        None if X509Certificate::is_self_signed(certificate.cert_buffer()) => cert_der,
        None => {
            *verify_result = OcspVerifyResult::default();
            return;
        }
    };
    *verify_result = check_ocsp_der(
        raw_response,
        cert_der,
        issuer_der,
        now.to_time_t(),
        Some(MAX_REVOCATION_LEAF_UPDATE_AGE.in_seconds_floored()),
    );
}

/// InspectSignatureAlgorithmForCert: false when the Certificate's signatureAlgorithm and the TBSCertificate's
/// signature are not found, do not parse, differ, or are a SHA-1 algorithm.
fn inspect_signature_algorithm_for_cert(cert: &[u8]) -> bool {
    let Some((cert_algorithm_sequence, tbs_algorithm_sequence)) =
        extract_signature_algorithms_from_der_cert(cert)
    else {
        return false;
    };
    let (Some(cert_algorithm), Some(tbs_algorithm)) = (
        parse_signature_algorithm(cert_algorithm_sequence),
        parse_signature_algorithm(tbs_algorithm_sequence),
    ) else {
        return false;
    };
    cert_algorithm == tbs_algorithm
        && !matches!(
            cert_algorithm,
            SignatureAlgorithm::RsaPkcs1Sha1 | SignatureAlgorithm::EcdsaSha1
        )
}

/// InspectSignatureAlgorithmsInChain: every certificate of the verified chain but the last (presumably the
/// anchor) passes InspectSignatureAlgorithmForCert. A chain of one certificate passes.
fn inspect_signature_algorithms_in_chain(verified_cert: &X509Certificate) -> bool {
    let certs = verified_cert.cert_buffers();
    certs[..certs.len() - 1]
        .iter()
        .all(|cert| inspect_signature_algorithm_for_cert(cert))
}

/// CheckNameConstraints: every name in `dns_names` that is not an IP address and is under a known ICANN or
/// private registry ends in one of `domains`, each of the form `.suffix`, with at least one label before it.
fn check_name_constraints(dns_names: &[impl AsRef<[u8]>], domains: &[&str]) -> bool {
    for host in dns_names {
        let mut host_info = CanonHostInfo::default();
        let dns_name = canonicalize_host(host.as_ref(), &mut host_info);
        if host_info.is_ip_address() {
            continue;
        }
        // A name outside every known registry is an internal server name, which the limit permits.
        if !host_has_registry_controlled_domain(
            &dns_name,
            UnknownRegistryFilter::ExcludeUnknownRegistries,
            PrivateRegistryFilter::IncludePrivateRegistries,
        ) {
            continue;
        }
        let ok = domains.iter().any(|domain| {
            debug_assert!(domain.starts_with('.'), "a limit names a suffix");
            dns_name.len() > domain.len()
                && dns_name[dns_name.len() - domain.len()..].eq_ignore_ascii_case(domain.as_bytes())
        });
        if !ok {
            return false;
        }
    }
    true
}

/// kDomainsANSSI: the French government's IGC/A root may issue only for France and its overseas territories.
const DOMAINS_ANSSI: &[&str] = &[
    ".fr", ".gp", ".gf", ".mq", ".re", ".yt", ".pm", ".bl", ".mf", ".wf", ".pf", ".nc", ".tf",
];

/// kDomainsTest.
const DOMAINS_TEST: &[&str] = &[".example.com"];

/// kLimits: SHA-256 of an SPKI, and the domains it may issue for.
const LIMITS: &[([u8; 32], &[&str])] = &[
    // C=FR, ST=France, L=Paris, O=PM/SGDN, OU=DCSSI, CN=IGC/A/emailAddress=igca@sgdn.pm.gouv.fr
    // (net/data/ssl/name_constrained/b9bea7860a962ea3611dab97ab6da3e21c1068b97d55575ed0e11279c11c8932.pem).
    (
        [
            0x86, 0xc1, 0x3a, 0x34, 0x08, 0xdd, 0x1a, 0xa7, 0x7e, 0xe8, 0xb6, 0x94, 0x7c, 0x03,
            0x95, 0x87, 0x72, 0xf5, 0x31, 0x24, 0x8c, 0x16, 0x27, 0xbe, 0xfb, 0x2c, 0x4f, 0x4b,
            0x04, 0xd0, 0x44, 0x96,
        ],
        DOMAINS_ANSSI,
    ),
    // Not a real certificate: net/data/ssl/certificates/name_constrained_key.pem.
    (
        [
            0xa2, 0x2a, 0x88, 0x82, 0xba, 0x0c, 0xae, 0x9d, 0xf2, 0xc4, 0x5b, 0x15, 0xa6, 0x1e,
            0xfd, 0xfd, 0x19, 0x6b, 0xb1, 0x09, 0x19, 0xfd, 0xac, 0x77, 0x9b, 0xd6, 0x08, 0x66,
            0xda, 0xa8, 0xd2, 0x88,
        ],
        DOMAINS_TEST,
    ),
];

/// HasNameConstraintsViolation: whether a key of the chain is one of kLimits' and the leaf names a host outside
/// its domains: the subjectAltName's dNSNames, or the common name when there is no dNSName or iPAddress.
pub fn has_name_constraints_violation(
    public_key_hashes: &[[u8; 32]],
    common_name: &[u8],
    dns_names: &[String],
    ip_addrs: &[Vec<u8>],
) -> bool {
    for (public_key_hash, domains) in LIMITS {
        for hash in public_key_hashes {
            if hash != public_key_hash {
                continue;
            }
            let ok = if dns_names.is_empty() && ip_addrs.is_empty() {
                check_name_constraints(&[common_name], domains)
            } else {
                check_name_constraints(dns_names, domains)
            };
            if !ok {
                return true;
            }
        }
    }
    false
}

/// HasTooLongValidity: whether `cert`'s validity is malformed or longer than the CA/Browser Forum Baseline
/// Requirements' §6.3.2 (Certificate operational periods and key pair usage periods) maximum for its issuance
/// date (version 2.1.7), or the Chrome Root Program's 398 days before those dates. Earlier limits are not
/// checked: no certificate issued under them can still be valid.
pub fn has_too_long_validity(cert: &X509Certificate) -> bool {
    let start = cert.valid_start();
    let expiry = cert.valid_expiry();
    if start.is_max() || start.is_null() || expiry.is_max() || expiry.is_null() || start > expiry {
        return true;
    }
    let validity_duration = expiry - start;
    const TIME_2029_03_15: Time = Time::from_milliseconds_since_unix_epoch(1868227200000);
    const TIME_2027_03_15: Time = Time::from_milliseconds_since_unix_epoch(1805068800000);
    const TIME_2026_03_15: Time = Time::from_milliseconds_since_unix_epoch(1773532800000);
    let limit_days = if start >= TIME_2029_03_15 {
        47
    } else if start >= TIME_2027_03_15 {
        100
    } else if start >= TIME_2026_03_15 {
        200
    } else {
        398
    };
    validity_duration > TimeDelta::from_days(limit_days)
}

/// CertVerifyProc: a certificate verifier. VerifyInternal is the verifier's own work; Verify runs it and then
/// the checks Chrome makes of every verifier's answer.
pub trait CertVerifyProc {
    /// crl_set: the CRLSet this verifier was created with.
    fn crl_set(&self) -> &CrlSet;

    /// VerifyInternal: verifies `cert` for `hostname` into `verify_result`, which arrives reset with
    /// verified_cert set to `cert`, and answers the net error. `now` is the system clock and `network_time` the
    /// time tracker's answer, both recorded by the zone.
    #[allow(clippy::too_many_arguments)]
    fn verify_internal(
        &self,
        cert: &X509Certificate,
        hostname: &str,
        ocsp_response: &[u8],
        sct_list: &[u8],
        flags: VerifyFlags,
        now: Time,
        network_time: Option<Time>,
        verify_result: &mut CertVerifyResult,
    ) -> NetError;

    /// Verify: VerifyInternal, then, in Chrome's order, the checks each of which adds a status bit and may
    /// replace the net error: inconsistent or SHA-1 signature algorithms (INVALID), the name match
    /// (COMMON_NAME_INVALID), the stapled OCSP response when VerifyInternal did not check it, a CRLSet-known
    /// interception key (BLOCKED when revoked, else DETECTED), the name-constrained roots, weak keys, and for a
    /// known root the validity length and a non-unique hostname.
    #[allow(clippy::too_many_arguments)]
    fn verify(
        &self,
        cert: &Arc<X509Certificate>,
        hostname: &str,
        ocsp_response: &[u8],
        sct_list: &[u8],
        flags: VerifyFlags,
        now: Time,
        network_time: Option<Time>,
        verify_result: &mut CertVerifyResult,
    ) -> NetError {
        *verify_result = CertVerifyResult {
            verified_cert: Some(cert.clone()),
            ..CertVerifyResult::default()
        };
        let mut rv = self.verify_internal(
            cert,
            hostname,
            ocsp_response,
            sct_list,
            flags,
            now,
            network_time,
            verify_result,
        );
        let verified_cert = verify_result
            .verified_cert
            .clone()
            .expect("VerifyInternal leaves a verified_cert");
        if rv == OK {
            assert_eq!(
                verified_cert.cert_buffers().len(),
                verify_result.public_key_hashes.len(),
                "a verified chain has one key hash per certificate"
            );
        }

        if !inspect_signature_algorithms_in_chain(&verified_cert) {
            verify_result.cert_status |= CERT_STATUS_INVALID;
            rv = map_cert_status_to_net_error(verify_result.cert_status);
        }

        if !cert.verify_name_match(hostname.as_bytes()) {
            verify_result.cert_status |= CERT_STATUS_COMMON_NAME_INVALID;
            rv = map_cert_status_to_net_error(verify_result.cert_status);
        }

        if verify_result.ocsp_result.response_status == OcspVerifyResponseStatus::NotChecked {
            best_effort_check_ocsp(
                ocsp_response,
                &verified_cert,
                now,
                &mut verify_result.ocsp_result,
            );
        }

        if verify_result
            .public_key_hashes
            .iter()
            .any(|hash| self.crl_set().is_known_interception_key(hash))
        {
            if verify_result.cert_status & CERT_STATUS_REVOKED != 0 {
                verify_result.cert_status |= CERT_STATUS_KNOWN_INTERCEPTION_BLOCKED;
                rv = map_cert_status_to_net_error(verify_result.cert_status);
            } else {
                // Informative only; the two bits are never both set.
                verify_result.cert_status |= CERT_STATUS_KNOWN_INTERCEPTION_DETECTED;
            }
        }

        let (mut dns_names, mut ip_addrs) = (Vec::new(), Vec::new());
        cert.get_subject_alt_name(&mut dns_names, &mut ip_addrs);
        if has_name_constraints_violation(
            &verify_result.public_key_hashes,
            &cert.subject().common_name,
            &dns_names,
            &ip_addrs,
        ) {
            verify_result.cert_status |= CERT_STATUS_NAME_CONSTRAINT_VIOLATION;
            rv = map_cert_status_to_net_error(verify_result.cert_status);
        }

        if examine_public_keys(&verified_cert) {
            verify_result.cert_status |= CERT_STATUS_WEAK_KEY;
            // A failure that is not a certificate error is more serious and is kept.
            if rv == OK || is_certificate_error(rv) {
                rv = map_cert_status_to_net_error(verify_result.cert_status);
            }
        }

        if verify_result.is_issued_by_known_root && has_too_long_validity(cert) {
            verify_result.cert_status |= CERT_STATUS_VALIDITY_TOO_LONG;
            if rv == OK {
                rv = map_cert_status_to_net_error(verify_result.cert_status);
            }
        }

        // Publicly trusted CAs may not issue for intranet names (CA/Browser Forum Baseline Requirements).
        // Chrome's non-Cronet build makes it an error.
        if verify_result.is_issued_by_known_root && is_hostname_non_unique(hostname.as_bytes()) {
            verify_result.cert_status |= CERT_STATUS_NON_UNIQUE_NAME;
            if rv == OK {
                rv = map_cert_status_to_net_error(verify_result.cert_status);
            }
        }
        rv
    }
}

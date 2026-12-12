//! Certification path validation (BoringSSL pki/verify_certificate_chain.cc): RFC 5280 §6.1 Basic Path
//! Validation over a chain already built, target first, with the trust anchor's constraints of RFC 5937 and
//! the Merkle Tree Certificate proof of draft-ietf-plants-merkle-tree-certs-04 §7.2 Verifying Certificate
//! Signatures. It deviates from RFC 5280 as BoringSSL does: extended key usage on an intermediate constrains
//! the certificates below it, and revocation is checked elsewhere.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::cert_error_params::create_cert_error_params_2_der;
use super::cert_errors::{CertErrors, CertPathErrors, Severity};
use super::certificate_policies::{
    ANY_POLICY_OID, INHIBIT_ANY_POLICY_OID, POLICY_MAPPINGS_OID,
    parse_certificate_policies_extension_oids,
};
use super::common_cert_errors as cert_errors;
use super::extended_key_usage::{
    ANY_EKU, CLIENT_AUTH, CODE_SIGNING, DOCUMENT_SIGNING, EMAIL_PROTECTION, OCSP_SIGNING,
    RCS_MLS_CLIENT, SERVER_AUTH, TIME_STAMPING,
};
use super::merkle_tree::{Subtree, TreeHash, evaluate_merkle_subtree_inclusion_proof};
use super::name_constraints::NameConstraints;
use super::parse_certificate::{
    BASIC_CONSTRAINTS_OID, CERTIFICATE_POLICIES_OID, CT_POISON_OID, CertificateVersion,
    EXT_KEY_USAGE_OID, KEY_USAGE_BIT_DIGITAL_SIGNATURE, KEY_USAGE_BIT_KEY_CERT_SIGN, KEY_USAGE_OID,
    MS_APPLICATION_POLICIES_OID, NAME_CONSTRAINTS_OID, POLICY_CONSTRAINTS_OID, ParsedExtension,
    RCS_MLS_ACS_PARTICIPANT_INFORMATION, RCS_MLS_PARTICIPANT_INFORMATION, SUBJECT_ALT_NAME_OID,
};
use super::parse_values::{BitString, GeneralizedTime, parse_uint64};
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::signature_algorithm::{SignatureAlgorithm, parse_signature_algorithm};
use super::string_util::hex_encode;
use super::trust_store::{CertificateTrust, CertificateTrustType, MtcAnchor, TrustAnchor};
use super::verify_signed_data::{
    PublicKey, SignatureVerifyCache, parse_public_key, verify_signed_data,
    verify_signed_data_with_key,
};
use crate::ssl::bytestring::{
    CBS_ASN1_CONSTRUCTED, CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_OCTETSTRING, CBS_ASN1_SEQUENCE, Cbb,
    CbbResult, Cbs,
};

/// KeyPurpose: the extended key usage the target must be valid for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPurpose {
    AnyEku,
    ServerAuth,
    ClientAuth,
    /// anyExtendedKeyUsage does not count, and the extension must be present.
    ServerAuthStrict,
    /// ServerAuthStrict for the leaf only.
    ServerAuthStrictLeaf,
    ClientAuthStrict,
    ClientAuthStrictLeaf,
    /// Client authentication for RCS-MLS.
    RcsMlsClientAuth,
    /// A leaf that signs C2PA timestamps.
    C2paTimestamping,
    /// A leaf that signs C2PA manifests.
    C2paManifest,
}

/// RFC 5280 §6.1.1 (f) initial-explicit-policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialExplicitPolicy {
    False,
    True,
}

/// RFC 5280 §6.1.1 (e) initial-policy-mapping-inhibit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialPolicyMappingInhibit {
    False,
    True,
}

/// RFC 5280 §6.1.1 (g) initial-any-policy-inhibit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialAnyPolicyInhibit {
    False,
    True,
}

/// VerifyCertificateChainDelegate::MTCCosigner: an additional cosigner's key, a DER SubjectPublicKeyInfo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MtcCosigner {
    pub signature_algorithm: SignatureAlgorithm,
    pub key: Vec<u8>,
}

/// VerifyCertificateChainDelegate: the policy questions verification asks its caller.
pub trait VerifyCertificateChainDelegate {
    /// Whether `signature_algorithm` may sign certificates. On false the caller adds
    /// kUnacceptableSignatureAlgorithm; the delegate may add warnings saying why.
    fn is_signature_algorithm_acceptable(
        &mut self,
        signature_algorithm: SignatureAlgorithm,
        errors: &mut CertErrors,
    ) -> bool;

    /// Whether a certificate's key, the target's included, is acceptable. On false the caller adds
    /// kUnacceptablePublicKey; the delegate may add warnings saying why.
    fn is_public_key_acceptable(&mut self, public_key: &PublicKey, errors: &mut CertErrors)
    -> bool;

    /// The signature verification cache, if any.
    fn get_verify_cache(&mut self) -> Option<&mut dyn SignatureVerifyCache>;

    /// Whether the CT precertificate poison extension is allowed; never for TLS.
    fn accept_pre_certificates(&mut self) -> bool;

    /// The key of the additional cosigner `cosigner_id`, if one is configured; never asked for the CA's own
    /// cosignature, whose key is the MTC anchor's.
    fn get_mtc_cosigner(&mut self, cosigner_id: &[u8]) -> Option<MtcCosigner>;

    /// Whether `mtc_anchor` with the additional cosigners that signed validly meets the cosigner policy; asked
    /// only after a valid CA cosignature, and the list never holds the CA's own ID.
    fn is_cosignature_verification_result_acceptable(
        &mut self,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: Vec<Vec<u8>>,
    ) -> bool;

    fn is_debug_log_enabled(&mut self) -> bool;

    /// Called only while is_debug_log_enabled answers true.
    fn debug_log(&mut self, msg: &str);
}

/// IsHandledCriticalExtension: an extension verification processes, so it may be critical. Key usage counts
/// although only callers check a leaf's. A critical certificatePolicies must parse with only the CPS and User
/// Notice qualifiers, which processing skips (RFC 5280 §4.2.1.4).
fn is_handled_critical_extension(extension: &ParsedExtension<'_>) -> bool {
    match extension.oid {
        BASIC_CONSTRAINTS_OID
        | KEY_USAGE_OID
        | EXT_KEY_USAGE_OID
        | NAME_CONSTRAINTS_OID
        | SUBJECT_ALT_NAME_OID
        | POLICY_MAPPINGS_OID
        | POLICY_CONSTRAINTS_OID
        | INHIBIT_ANY_POLICY_OID => true,
        CERTIFICATE_POLICIES_OID => {
            parse_certificate_policies_extension_oids(extension.value, true, &mut CertErrors::new())
                .is_some()
        }
        _ => false,
    }
}

/// VerifyNoUnconsumedCriticalExtensions. RCS-MLS's participant information extensions are handled for that
/// purpose, the CT poison where precertificates are accepted, and MSApplicationPolicies wherever extKeyUsage
/// is present, which it may then be ignored for (crbug.com/1439638).
fn verify_no_unconsumed_critical_extensions(
    cert: &ParsedCertificate,
    errors: &mut CertErrors,
    allow_precertificate: bool,
    key_purpose: KeyPurpose,
) {
    for extension in cert.extensions().values() {
        if !extension.critical {
            continue;
        }
        if key_purpose == KeyPurpose::RcsMlsClientAuth
            && (extension.oid == RCS_MLS_PARTICIPANT_INFORMATION
                || extension.oid == RCS_MLS_ACS_PARTICIPANT_INFORMATION)
        {
            continue;
        }
        if allow_precertificate && extension.oid == CT_POISON_OID {
            continue;
        }
        if extension.oid == MS_APPLICATION_POLICIES_OID && cert.extended_key_usage().is_some() {
            continue;
        }
        if !is_handled_critical_extension(extension) {
            errors.add_error_with(
                &cert_errors::UNCONSUMED_CRITICAL_EXTENSION,
                create_cert_error_params_2_der("oid", extension.oid, "value", extension.value),
            );
        }
    }
}

/// IsSelfIssued (RFC 5280 §6.1): the same name as subject and issuer, as §7.1 compares them.
fn is_self_issued(cert: &ParsedCertificate) -> bool {
    cert.normalized_subject() == cert.normalized_issuer()
}

/// VerifyTimeValidity: `time` within notBefore through notAfter, inclusive (RFC 5280 §4.1.2.5).
fn verify_time_validity(cert: &ParsedCertificate, time: &GeneralizedTime, errors: &mut CertErrors) {
    if *time < cert.tbs().validity_not_before {
        errors.add_error(&cert_errors::VALIDITY_FAILED_NOT_BEFORE);
    }
    if cert.tbs().validity_not_after < *time {
        errors.add_error(&cert_errors::VALIDITY_FAILED_NOT_AFTER);
    }
}

/// VerifySignatureAlgorithmsMatch: Certificate.signatureAlgorithm and TBSCertificate.signature are the same
/// (RFC 5280 §4.1.1.2, §4.1.2.3), byte for byte, or else two encodings of one algorithm, which is a warning.
fn verify_signature_algorithms_match(cert: &ParsedCertificate, errors: &mut CertErrors) -> bool {
    let alg1_tlv = cert.signature_algorithm_tlv();
    let alg2_tlv = cert.tbs().signature_algorithm_tlv;
    if alg1_tlv == alg2_tlv {
        return true;
    }
    let Some(alg1) = parse_signature_algorithm(alg1_tlv) else {
        errors.add_error(&cert_errors::UNACCEPTABLE_SIGNATURE_ALGORITHM);
        return false;
    };
    let Some(alg2) = parse_signature_algorithm(alg2_tlv) else {
        errors.add_error(&cert_errors::UNACCEPTABLE_SIGNATURE_ALGORITHM);
        return false;
    };
    let params = create_cert_error_params_2_der(
        "Certificate.algorithm",
        alg1_tlv,
        "TBSCertificate.signature",
        alg2_tlv,
    );
    if alg1 == alg2 {
        errors.add_warning_with(
            &cert_errors::SIGNATURE_ALGORITHMS_DIFFERENT_ENCODING,
            params,
        );
        return true;
    }
    errors.add_error_with(&cert_errors::SIGNATURE_ALGORITHM_MISMATCH, params);
    false
}

/// VerifyExtendedKeyUsage: whether `cert` may be used for `required_key_purpose`, at its place in the chain.
fn verify_extended_key_usage(
    cert: &ParsedCertificate,
    mut required_key_purpose: KeyPurpose,
    errors: &mut CertErrors,
    is_target_cert: bool,
    is_target_cert_issuer: bool,
) {
    use KeyPurpose as P;
    if required_key_purpose == P::AnyEku {
        return;
    }
    let ekus = cert.extended_key_usage();
    let has = |oid: &[u8]| ekus.is_some_and(|ekus| ekus.contains(&oid));
    let has_any_eku = has(ANY_EKU);
    let mut has_server_auth_eku = has(SERVER_AUTH);
    let mut has_client_auth_eku = has(CLIENT_AUTH);
    let has_code_signing_eku = has(CODE_SIGNING);
    let has_time_stamping_eku = has(TIME_STAMPING);
    let has_ocsp_signing_eku = has(OCSP_SIGNING);
    let has_rcs_mls_client_eku = has(RCS_MLS_CLIENT);
    let has_document_signing_eku = has(DOCUMENT_SIGNING);
    let has_email_protection_eku = has(EMAIL_PROTECTION);
    let eku_oid_count = ekus.map_or(0, <[&[u8]]>::len);

    if required_key_purpose == P::RcsMlsClientAuth {
        // The leaf's key usage of RCS-MLS's §A.3.8.3: digital signature, bit 0, and no other bit.
        if is_target_cert
            && cert.key_usage().is_none_or(|ku| {
                !ku.asserts_bit(KEY_USAGE_BIT_DIGITAL_SIGNATURE)
                    || ku.bytes().len() != 1
                    || ku.unused_bits() != 7
            })
        {
            errors.add_error(&cert_errors::KEY_USAGE_INCORRECT_FOR_RCS_MLS_CLIENT);
        }
        // Every certificate's extKeyUsage is exactly rcsMlsClient.
        if ekus.is_none() {
            errors.add_error(&cert_errors::EKU_NOT_PRESENT);
        } else if eku_oid_count != 1 || !has_rcs_mls_client_eku {
            errors.add_error(&cert_errors::EKU_INCORRECT_FOR_RCS_MLS_CLIENT);
        }
        return;
    }

    if required_key_purpose == P::C2paTimestamping {
        // C2PA 2.1's certificate profile for time stamp signing: the leaf has extKeyUsage with timeStamping and
        // without anyExtendedKeyUsage, OCSPSigning, documentSigning or emailProtection.
        if is_target_cert {
            if ekus.is_none() {
                errors.add_error(&cert_errors::EKU_NOT_PRESENT);
            }
            if has_any_eku
                || has_ocsp_signing_eku
                || has_document_signing_eku
                || has_email_protection_eku
                || !has_time_stamping_eku
            {
                errors.add_error(&cert_errors::EKU_INCORRECT_FOR_C2PA_TIME_STAMPING);
            }
        }
        return;
    }

    if required_key_purpose == P::C2paManifest {
        // C2PA 2.1's profile for manifest signing: the leaf has extKeyUsage without anyExtendedKeyUsage,
        // timeStamping or OCSPSigning, with documentSigning or emailProtection, and a key usage of
        // digitalSignature.
        if is_target_cert {
            if ekus.is_none() {
                errors.add_error(&cert_errors::EKU_NOT_PRESENT);
            }
            if cert
                .key_usage()
                .is_none_or(|ku| !ku.asserts_bit(KEY_USAGE_BIT_DIGITAL_SIGNATURE))
                || has_any_eku
                || has_ocsp_signing_eku
                || has_time_stamping_eku
                || (!has_email_protection_eku && !has_document_signing_eku)
            {
                errors.add_error(&cert_errors::EKU_INCORRECT_FOR_C2PA_MANIFEST);
            }
        }
        return;
    }

    // TLS client and server authentication. The _LEAF variants are strict for the target only.
    required_key_purpose = match required_key_purpose {
        P::ClientAuthStrictLeaf if is_target_cert => P::ClientAuthStrict,
        P::ClientAuthStrictLeaf => P::ClientAuth,
        P::ServerAuthStrictLeaf if is_target_cert => P::ServerAuthStrict,
        P::ServerAuthStrictLeaf => P::ServerAuth,
        purpose => purpose,
    };
    let strict = matches!(
        required_key_purpose,
        P::ServerAuthStrict | P::ClientAuthStrict
    );
    let add_error_if_strict = |errors: &mut CertErrors, id| {
        if strict {
            errors.add_error(id);
        } else {
            errors.add_warning(id);
        }
    };
    if is_target_cert {
        // CABF BR 1.8.4 §7.1.2.3(f), loosely: anyExtendedKeyUsage may be present but does not count; code
        // signing, OCSP signing and time stamping are refused; email protection is allowed.
        if ekus.is_none() {
            errors.add_warning(&cert_errors::EKU_NOT_PRESENT);
        } else {
            if has_code_signing_eku {
                add_error_if_strict(errors, &cert_errors::EKU_HAS_PROHIBITED_CODE_SIGNING);
            }
            if has_ocsp_signing_eku {
                add_error_if_strict(errors, &cert_errors::EKU_HAS_PROHIBITED_OCSP_SIGNING);
            }
            if has_time_stamping_eku {
                add_error_if_strict(errors, &cert_errors::EKU_HAS_PROHIBITED_TIME_STAMPING);
            }
        }
    } else if is_target_cert_issuer && ekus.is_some() {
        // CABF BR 1.8.4 §7.1.2.2(g), enforced at the target's issuer only, which may lack extKeyUsage.
        if has_code_signing_eku {
            add_error_if_strict(errors, &cert_errors::EKU_HAS_PROHIBITED_CODE_SIGNING);
        }
        if has_time_stamping_eku {
            add_error_if_strict(errors, &cert_errors::EKU_HAS_PROHIBITED_TIME_STAMPING);
        }
    }

    match required_key_purpose {
        P::ServerAuth | P::ServerAuthStrict => {
            if has_any_eku && !has_server_auth_eku {
                if is_target_cert || is_target_cert_issuer {
                    errors.add_warning(&cert_errors::EKU_LACKS_SERVER_AUTH_BUT_HAS_ANY_EKU);
                } else {
                    has_server_auth_eku = true;
                }
            }
            if is_target_cert_issuer && ekus.is_none() {
                has_server_auth_eku = true;
            }
            if required_key_purpose == P::ServerAuth {
                if ekus.is_some() && !has_server_auth_eku && !has_any_eku {
                    errors.add_error(&cert_errors::EKU_LACKS_SERVER_AUTH);
                }
            } else if !has_server_auth_eku {
                errors.add_error(&cert_errors::EKU_LACKS_SERVER_AUTH);
            }
        }
        P::ClientAuth | P::ClientAuthStrict => {
            if has_any_eku && !has_client_auth_eku {
                if is_target_cert || is_target_cert_issuer {
                    errors.add_warning(&cert_errors::EKU_LACKS_CLIENT_AUTH_BUT_HAS_ANY_EKU);
                } else {
                    has_client_auth_eku = true;
                }
            }
            if required_key_purpose == P::ClientAuth {
                if ekus.is_some() && !has_client_auth_eku && !has_any_eku {
                    errors.add_error(&cert_errors::EKU_LACKS_CLIENT_AUTH);
                }
            } else if !has_client_auth_eku {
                errors.add_error(&cert_errors::EKU_LACKS_CLIENT_AUTH);
            }
        }
        P::AnyEku
        | P::ClientAuthStrictLeaf
        | P::ServerAuthStrictLeaf
        | P::RcsMlsClientAuth
        | P::C2paTimestamping
        | P::C2paManifest => {
            unreachable!("{required_key_purpose:?} returned or was rewritten above")
        }
    }
}

/// ValidPolicyGraph::Node: a policy a certificate asserts; its OID is the key in its Level.
#[derive(Debug, Default)]
struct Node<'a> {
    /// The valid_policy of each parent other than anyPolicy; empty when the one parent is anyPolicy. A node
    /// never has both (§6.1.3 (d)(1)(ii) runs only without a match in (i)).
    parent_policies: Vec<&'a [u8]>,
    /// Whether a policy mapping gives its expected_policy_set; otherwise the set is the node's own policy.
    mapped: bool,
    /// Whether a valid policy of the target reaches it, computed by get_user_constrained_policy_set.
    reachable: bool,
}

/// LevelDetails: what only the bottom level keeps.
#[derive(Debug, Default)]
struct LevelDetails<'a> {
    /// expected_policy_set inverted: for each policy P other than anyPolicy, the nodes whose set holds P.
    expected_policy_map: BTreeMap<&'a [u8], Vec<&'a [u8]>>,
    /// Whether the level has an anyPolicy node; anyPolicy's expected set is always {anyPolicy}.
    has_any_policy: bool,
}

/// ValidPolicyGraph: RFC 5280 §6.1.2's valid_policy_tree as BoringSSL keeps it: no qualifier sets; a DAG in
/// which a policy matching several parents is one node; anyPolicy and expected_policy_set kept for the bottom
/// level only; and §6.1.3 (d)(3)'s pruning deferred to a reachability pass at the end.
#[derive(Debug, Default)]
struct ValidPolicyGraph<'a> {
    /// One level per certificate from the root, each the policies it asserts.
    levels: Vec<BTreeMap<&'a [u8], Node<'a>>>,
    current_level: LevelDetails<'a>,
}

impl<'a> ValidPolicyGraph<'a> {
    fn init(&mut self) {
        self.set_null();
        self.start_level();
        self.add_any_policy_node();
    }

    /// IsNull: §6.1.2's NULL valid_policy_tree.
    fn is_null(&self) -> bool {
        !self.current_level.has_any_policy && self.levels.last().is_none_or(BTreeMap::is_empty)
    }

    fn set_null(&mut self) {
        self.levels.clear();
        self.current_level = LevelDetails::default();
    }

    /// StartLevel: completes the previous level's expected_policy_map with each unmapped node's own policy,
    /// returns its details, and starts a new level.
    fn start_level(&mut self) -> LevelDetails<'a> {
        if let Some(last) = self.levels.last() {
            for (&policy, node) in last {
                if !node.mapped {
                    self.current_level
                        .expected_policy_map
                        .entry(policy)
                        .or_default()
                        .push(policy);
                }
            }
        }
        self.levels.push(BTreeMap::new());
        std::mem::take(&mut self.current_level)
    }

    /// GetUserConstrainedPolicySet: the policies valid at the bottom level, in the root's policy domain,
    /// intersected with `user_initial_policy_set` (X.509's user-constrained-policy-set). Called once, after
    /// the graph is built.
    fn get_user_constrained_policy_set(
        &mut self,
        user_initial_policy_set: &BTreeSet<&'a [u8]>,
    ) -> BTreeSet<&'a [u8]> {
        if self.levels.is_empty() {
            return BTreeSet::new();
        }
        let user_has_any_policy = user_initial_policy_set.contains(ANY_POLICY_OID);
        if self.current_level.has_any_policy {
            if user_has_any_policy {
                return BTreeSet::from([ANY_POLICY_OID]);
            }
            return user_initial_policy_set.clone();
        }
        // The root's domain is the nodes parented by anyPolicy, limited to those the target reaches.
        for node in self.levels.last_mut().expect("not empty").values_mut() {
            node.reachable = true;
        }
        let mut policy_set = BTreeSet::new();
        for i in (0..self.levels.len()).rev() {
            let (above, rest) = self.levels.split_at_mut(i);
            for (&policy, node) in &rest[0] {
                if !node.reachable {
                    continue;
                }
                if node.parent_policies.is_empty() {
                    if user_has_any_policy || user_initial_policy_set.contains(policy) {
                        policy_set.insert(policy);
                    }
                } else if let Some(previous) = above.last_mut() {
                    for parent in &node.parent_policies {
                        if let Some(parent_node) = previous.get_mut(parent) {
                            parent_node.reachable = true;
                        }
                    }
                }
            }
        }
        policy_set
    }

    fn add_any_policy_node(&mut self) {
        debug_assert!(
            !self.levels.is_empty(),
            "anyPolicy is added to a started level"
        );
        self.current_level.has_any_policy = true;
    }

    /// AddNode: a node for `policy` under `parent_policies` at the current level.
    fn add_node(&mut self, policy: &'a [u8], parent_policies: Vec<&'a [u8]>) {
        debug_assert!(policy != ANY_POLICY_OID, "anyPolicy is a flag, not a node");
        let previous = self.levels.last_mut().expect("a started level").insert(
            policy,
            Node {
                parent_policies,
                ..Node::default()
            },
        );
        debug_assert!(previous.is_none(), "a policy is added to a level once");
    }

    /// AddNodeWithParentAnyPolicy: an empty parent list means anyPolicy.
    fn add_node_with_parent_any_policy(&mut self, policy: &'a [u8]) {
        self.add_node(policy, Vec::new());
    }

    /// AddPolicyMapping: §6.1.4 (b)(1), `issuer_policy` mapped to `subject_policy`. Without a node for
    /// `issuer_policy`, an anyPolicy node at this level makes one parented by anyPolicy.
    fn add_policy_mapping(&mut self, issuer_policy: &'a [u8], subject_policy: &'a [u8]) {
        debug_assert!(
            issuer_policy != ANY_POLICY_OID && subject_policy != ANY_POLICY_OID,
            "VerifyPolicyMappings refuses anyPolicy in a mapping first"
        );
        let Some(level) = self.levels.last_mut() else {
            return;
        };
        if !level.contains_key(issuer_policy) {
            if !self.current_level.has_any_policy {
                return;
            }
            self.add_node(issuer_policy, Vec::new());
        }
        self.levels
            .last_mut()
            .expect("checked above")
            .get_mut(issuer_policy)
            .expect("present or just added")
            .mapped = true;
        self.current_level
            .expected_policy_map
            .entry(subject_policy)
            .or_default()
            .push(issuer_policy);
    }

    /// DeleteNode: removes `policy` from the current level.
    fn delete_node(&mut self, policy: &[u8]) {
        if let Some(level) = self.levels.last_mut() {
            level.remove(policy);
        }
    }
}

/// VerifyMTCResult.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VerifyMtcResult {
    /// Any failure the cases below do not name.
    Failed,
    /// A landmark-relative MTC (no signatures) whose range is not among the anchor's trusted subtrees; a range
    /// present with the wrong hash is Failed.
    LandmarkNotRecognized,
    /// A standalone MTC with a valid CA cosignature that the delegate's cosigner policy refused.
    UnacceptableCosignatureVerificationResult,
    Success,
}

/// The prefix §5.3.1 gives a cosigner_name or log_origin built from a trust anchor ID: "oid/1.3.6.1.4.1.".
const TAI_PREFIX: &[u8; 16] = b"oid/1.3.6.1.4.1.";

/// VerifyMTCProofSignaturePlants04: §7.2 step 12's check of one signature, over §5.3.1's CosignedMessage for
/// this subtree. False also where a name is too long for its u8 prefix, which the cosigner ID can make.
#[allow(clippy::too_many_arguments)]
fn verify_mtc_proof_signature_plants04(
    cosigner_id: &[u8],
    log_id_text: &str,
    start: u64,
    end: u64,
    expected_subtree_hash: &TreeHash,
    signature: &[u8],
    signature_algorithm: SignatureAlgorithm,
    key_bytes: &[u8],
    cache: Option<&mut dyn SignatureVerifyCache>,
) -> bool {
    let Some(cosigner_id_text) = Cbs::new(cosigner_id).asn1_relative_oid_to_text() else {
        return false;
    };
    let mut cosigned_message = Cbb::new();
    let written: CbbResult = (|| {
        // label[12] = "subtree/v1\n\0".
        cosigned_message.add_bytes(b"subtree/v1\n\0");
        // cosigner_name<1..2^8-1>, from the cosigner ID.
        cosigned_message.add_u8_length_prefixed(|c| {
            c.add_bytes(TAI_PREFIX);
            c.add_bytes(cosigner_id_text.as_bytes());
        })?;
        // timestamp, zero.
        cosigned_message.add_u64(0);
        // log_origin<1..2^8-1>, from log_id.
        cosigned_message.add_u8_length_prefixed(|c| {
            c.add_bytes(TAI_PREFIX);
            c.add_bytes(log_id_text.as_bytes());
        })?;
        cosigned_message.add_u64(start);
        cosigned_message.add_u64(end);
        // subtree_hash.
        cosigned_message.add_bytes(expected_subtree_hash);
        Ok(())
    })();
    if written.is_err() {
        return false;
    }
    verify_signed_data(
        signature_algorithm,
        &cosigned_message.into_bytes(),
        &BitString::new(signature, 0),
        key_bytes,
        cache,
    )
}

/// The MTCProof of §6.1's signatureValue: its extensions, subtree, inclusion proof and signatures.
struct MtcProof<'b> {
    extensions: &'b [u8],
    start: u64,
    end: u64,
    inclusion_proof: &'b [u8],
    signatures: Cbs<'b>,
}

/// §7.2 step 2: the signatureValue, of whole bytes, decoded as an MTCProof with nothing after it.
fn parse_mtc_proof<'b>(signature_value: &BitString<'b>) -> Option<MtcProof<'b>> {
    if signature_value.unused_bits() != 0 {
        return None;
    }
    let mut mtc_proof = Cbs::new(signature_value.bytes());
    let proof = MtcProof {
        extensions: mtc_proof.get_u16_length_prefixed()?.data(),
        start: mtc_proof.get_u48()?,
        end: mtc_proof.get_u48()?,
        inclusion_proof: mtc_proof.get_u16_length_prefixed()?.data(),
        signatures: mtc_proof.get_u16_length_prefixed()?,
    };
    mtc_proof.is_empty().then_some(proof)
}

/// §7.2 steps 7 to 9 in the single pass the section ends with: entry_hash, the hash of the log entry whose
/// TBSCertificate this certificate's carries, with the leaf domain separator 0x00 the -04 procedure omits
/// and the version, issuer, validity and subject fields its correction writes.
fn mtc_entry_hash(cert: &ParsedCertificate, extensions: &[u8]) -> Option<TreeHash> {
    let tbs = cert.tbs();
    let mut entry_hash_ctx = Sha256::new();
    entry_hash_ctx.update([0x00]);
    // The MTCProof's extensions field, with its u16 length.
    let extensions_length = u16::try_from(extensions.len()).expect("read under a u16 prefix");
    entry_hash_ctx.update(extensions_length.to_be_bytes());
    entry_hash_ctx.update(extensions);
    // tbs_cert_entry, 1.
    entry_hash_ctx.update([0, 1]);
    if tbs.version != CertificateVersion::V1 {
        let mut version_outer = Cbb::new();
        version_outer
            .add_asn1(
                CBS_ASN1_CONTEXT_SPECIFIC | CBS_ASN1_CONSTRUCTED,
                |version| {
                    version.add_asn1_uint64(tbs.version as u64);
                },
            )
            .expect("a version fits a one-octet length");
        entry_hash_ctx.update(version_outer.into_bytes());
    }
    entry_hash_ctx.update(tbs.issuer_tlv);
    entry_hash_ctx.update(tbs.validity_tlv);
    entry_hash_ctx.update(tbs.subject_tlv);
    // The subjectPublicKeyInfo's algorithm field, then OCTET STRING { SHA-256 of the whole field }.
    let mut spki = Cbs::new(tbs.spki_tlv);
    let mut spki_sequence = spki.get_asn1(CBS_ASN1_SEQUENCE)?;
    let spki_algorithm_tlv = spki_sequence.get_asn1_element(CBS_ASN1_SEQUENCE)?;
    entry_hash_ctx.update(spki_algorithm_tlv.data());
    entry_hash_ctx.update([CBS_ASN1_OCTETSTRING as u8, 32]);
    entry_hash_ctx.update(Sha256::digest(tbs.spki_tlv));
    // The rest of the TBSCertificate's contents.
    entry_hash_ctx.update(tbs.bytes_after_spki);
    Some(entry_hash_ctx.finalize().into())
}

/// VerifyMTC: draft-ietf-plants-merkle-tree-certs-04 §7.2 Verifying Certificate Signatures, for `cert`
/// issued by `mtc_anchor`. Step 4's revocation check is the caller's.
fn verify_mtc(
    cert: &ParsedCertificate,
    mtc_anchor: &MtcAnchor,
    delegate: &mut dyn VerifyCertificateChainDelegate,
) -> VerifyMtcResult {
    // Step 1: the signature field is id-alg-mtcProof; parsing it checked its parameters are omitted.
    if cert.signature_algorithm() != Some(SignatureAlgorithm::MtcProofDraftPlants04) {
        return VerifyMtcResult::Failed;
    }
    // Step 2.
    let Some(MtcProof {
        extensions,
        start,
        end,
        inclusion_proof,
        mut signatures,
    }) = parse_mtc_proof(cert.signature_value())
    else {
        return VerifyMtcResult::Failed;
    };
    // Step 3: a serial number from 0 to 2^64-1.
    let Some(serial) = parse_uint64(cert.tbs().serial_number) else {
        return VerifyMtcResult::Failed;
    };
    // Step 5: index is its low 48 bits and log_number the rest, which is not zero.
    let index = serial & ((1 << 48) - 1);
    let log_number = u16::try_from(serial >> 48).expect("64 - 48 bits");
    if log_number == 0 {
        return VerifyMtcResult::Failed;
    }
    // Steps 7 to 9; step 6 is needed only for step 12.
    let Some(entry_hash) = mtc_entry_hash(cert, extensions) else {
        return VerifyMtcResult::Failed;
    };
    // Step 10.
    let range = Subtree { start, end };
    let Some(expected_subtree_hash) =
        evaluate_merkle_subtree_inclusion_proof(inclusion_proof, index, &entry_hash, &range)
    else {
        return VerifyMtcResult::Failed;
    };
    // Step 11: a trusted subtree of the anchor, whose ID is the issuer's (the anchor was chosen by it).
    let trusted_subtree_hash = mtc_anchor.subtree_hash(log_number, range);
    let Some(ca_id_text) = Cbs::new(mtc_anchor.ca_id()).asn1_relative_oid_to_text() else {
        return VerifyMtcResult::Failed;
    };
    if delegate.is_debug_log_enabled() {
        let trusted = trusted_subtree_hash.map_or("not found".to_string(), |h| hex_encode(h));
        delegate.debug_log(&format!(
            "VerifyMTC:\n ca_id={ca_id_text}\n log_number={log_number}\n index={index}\n start={start}\n \
             end={end}\n expected_subtree_hash={}\n trusted_subtree_hash={trusted}\n \
             known_trusted_subtrees={}\n",
            hex_encode(&expected_subtree_hash),
            mtc_anchor.trusted_subtrees_debug_string()
        ));
    }
    if let Some(trusted_subtree_hash) = trusted_subtree_hash {
        return if bool::from(expected_subtree_hash.ct_eq(trusted_subtree_hash)) {
            VerifyMtcResult::Success
        } else {
            VerifyMtcResult::Failed
        };
    }
    if signatures.is_empty() {
        return VerifyMtcResult::LandmarkNotRecognized;
    }
    // Step 6: the log ID {caID logs(0) N} (§5.1).
    let log_id_text = format!("{ca_id_text}.0.{log_number}");
    // Step 12: enough valid cosignatures for the relying party's policy (§7.3); unknown cosigners are
    // ignored. §6.1's order (shorter IDs first, then lexicographic, no repeats) is enforced as BoringSSL
    // enforces it, beyond the procedure.
    let mut valid_additional_cosigners = Vec::new();
    let mut found_valid_ca_signature = false;
    let mut prev_cosigner_id: &[u8] = &[];
    while !signatures.is_empty() {
        let (Some(cosigner_id), Some(signature)) = (
            signatures
                .get_u8_length_prefixed()
                .filter(|id| !id.is_empty())
                .map(|id| id.data()),
            signatures.get_u16_length_prefixed(),
        ) else {
            return VerifyMtcResult::Failed;
        };
        if !prev_cosigner_id.is_empty()
            && (prev_cosigner_id.len() > cosigner_id.len()
                || (prev_cosigner_id.len() == cosigner_id.len() && prev_cosigner_id >= cosigner_id))
        {
            return VerifyMtcResult::Failed;
        }
        if cosigner_id == mtc_anchor.ca_id() {
            found_valid_ca_signature = verify_mtc_proof_signature_plants04(
                cosigner_id,
                &log_id_text,
                start,
                end,
                &expected_subtree_hash,
                signature.data(),
                mtc_anchor.ca_signature_algorithm(),
                mtc_anchor.ca_key(),
                delegate.get_verify_cache(),
            );
            if delegate.is_debug_log_enabled() {
                let validity = if found_valid_ca_signature {
                    "valid"
                } else {
                    "invalid"
                };
                delegate.debug_log(&format!("VerifyMTC: CA signature {validity}"));
            }
        } else {
            let cosigner = delegate.get_mtc_cosigner(cosigner_id);
            let mut this_cosignature_was_valid = false;
            if let Some(cosigner) = &cosigner
                && verify_mtc_proof_signature_plants04(
                    cosigner_id,
                    &log_id_text,
                    start,
                    end,
                    &expected_subtree_hash,
                    signature.data(),
                    cosigner.signature_algorithm,
                    &cosigner.key,
                    delegate.get_verify_cache(),
                )
            {
                valid_additional_cosigners.push(cosigner_id.to_vec());
                this_cosignature_was_valid = true;
            }
            if delegate.is_debug_log_enabled() {
                let id_text = Cbs::new(cosigner_id)
                    .asn1_relative_oid_to_text()
                    .unwrap_or("<invalid ID>".to_string());
                let result = match (&cosigner, this_cosignature_was_valid) {
                    (None, _) => "unknown cosigner",
                    (Some(_), true) => "valid",
                    (Some(_), false) => "invalid",
                };
                delegate.debug_log(&format!("VerifyMTC: cosignature {id_text} {result}"));
            }
        }
        prev_cosigner_id = cosigner_id;
    }
    if !found_valid_ca_signature {
        return VerifyMtcResult::Failed;
    }
    if delegate
        .is_cosignature_verification_result_acceptable(mtc_anchor, valid_additional_cosigners)
    {
        VerifyMtcResult::Success
    } else {
        VerifyMtcResult::UnacceptableCosignatureVerificationResult
    }
}

/// VerifyTargetCertIsNotCA: CABF BR 1.8.4 §7.1.2.3(d) refuses CA=true in an end-entity certificate, although
/// RFC 5280 §4.2.1.9 allows it: a warning for the legacy TLS purposes, an error for the strict ones.
fn verify_target_cert_is_not_ca(
    cert: &ParsedCertificate,
    required_key_purpose: KeyPurpose,
    errors: &mut CertErrors,
) {
    use KeyPurpose as P;
    if !cert.basic_constraints().is_some_and(|bc| bc.is_ca) {
        return;
    }
    match required_key_purpose {
        P::AnyEku => {}
        P::ServerAuth | P::ClientAuth => {
            errors.add_warning(&cert_errors::TARGET_CERT_SHOULD_NOT_BE_CA);
        }
        P::ServerAuthStrict
        | P::ClientAuthStrict
        | P::ClientAuthStrictLeaf
        | P::ServerAuthStrictLeaf
        | P::RcsMlsClientAuth
        | P::C2paTimestamping
        | P::C2paManifest => {
            errors.add_error(&cert_errors::TARGET_CERT_SHOULD_NOT_BE_CA);
        }
    }
}

/// PathVerifier: RFC 5280 §6.1.2's state variables over one run.
struct PathVerifier<'a, 'd> {
    valid_policy_graph: ValidPolicyGraph<'a>,
    user_constrained_policy_set: BTreeSet<&'a [u8]>,
    /// One NameConstraints per earlier certificate with nameConstraints: permitted_subtrees and
    /// excluded_subtrees.
    name_constraints_list: Vec<&'a NameConstraints<'a>>,
    /// explicit_policy: non-self-issued certificates left before a non-NULL valid_policy_tree is required.
    explicit_policy: usize,
    /// inhibit_anyPolicy: non-self-issued certificates left before anyPolicy stops matching.
    inhibit_any_policy: usize,
    /// policy_mapping: non-self-issued certificates left before mapping is inhibited.
    policy_mapping: usize,
    /// working_public_key with its algorithm and parameters, None where the issuer's SPKI did not parse.
    working_public_key: Option<PublicKey>,
    /// working_issuer_name, normalized.
    working_normalized_issuer_name: &'a [u8],
    /// The MTC anchor that issued the next certificate, which verifies it in place of a key.
    working_mtc_anchor: Option<&'a MtcAnchor>,
    max_path_length: usize,
    delegate: &'d mut dyn VerifyCertificateChainDelegate,
}

impl<'a, 'd> PathVerifier<'a, 'd> {
    /// VerifyPolicies: §6.1.3 (d) to (f).
    fn verify_policies(
        &mut self,
        cert: &'a ParsedCertificate,
        is_target_cert: bool,
        errors: &mut CertErrors,
    ) {
        // (d)
        if let Some(policy_oids) = cert.policy_oids()
            && !self.valid_policy_graph.is_null()
        {
            let mut previous_level = self.valid_policy_graph.start_level();
            // (d)(1)
            let mut cert_has_any_policy = false;
            for &p_oid in policy_oids {
                if p_oid == ANY_POLICY_OID {
                    cert_has_any_policy = true;
                    continue;
                }
                if let Some(parent_policies) = previous_level.expected_policy_map.remove(p_oid) {
                    // (d)(1)(i)
                    self.valid_policy_graph.add_node(p_oid, parent_policies);
                } else if previous_level.has_any_policy {
                    // (d)(1)(ii)
                    self.valid_policy_graph
                        .add_node_with_parent_any_policy(p_oid);
                }
            }
            // (d)(2)
            if cert_has_any_policy
                && (self.inhibit_any_policy > 0 || (!is_target_cert && is_self_issued(cert)))
            {
                for (p_oid, parent_policies) in
                    std::mem::take(&mut previous_level.expected_policy_map)
                {
                    self.valid_policy_graph.add_node(p_oid, parent_policies);
                }
                if previous_level.has_any_policy {
                    self.valid_policy_graph.add_any_policy_node();
                }
            }
            // (d)(3) is deferred to get_user_constrained_policy_set.
        }
        // (e)
        if cert.policy_oids().is_none() {
            self.valid_policy_graph.set_null();
        }
        // (f)
        if !(self.explicit_policy > 0 || !self.valid_policy_graph.is_null()) {
            errors.add_error(&cert_errors::NO_VALID_POLICY);
        }
    }

    /// VerifyPolicyMappings: §6.1.4 (a) and (b); (b)(2)(ii)'s pruning is deferred.
    fn verify_policy_mappings(&mut self, cert: &'a ParsedCertificate, errors: &mut CertErrors) {
        let Some(policy_mappings) = cert.policy_mappings() else {
            return;
        };
        // (a): processing continues after this error, so the graph is cleared to leave the output empty.
        if policy_mappings.iter().any(|m| {
            m.issuer_domain_policy == ANY_POLICY_OID || m.subject_domain_policy == ANY_POLICY_OID
        }) {
            self.valid_policy_graph.set_null();
            errors.add_error(&cert_errors::POLICY_MAPPING_ANY_POLICY);
            return;
        }
        if self.policy_mapping > 0 {
            // (b)(1)
            for mapping in policy_mappings {
                self.valid_policy_graph.add_policy_mapping(
                    mapping.issuer_domain_policy,
                    mapping.subject_domain_policy,
                );
            }
        } else {
            // (b)(2)(i)
            for mapping in policy_mappings {
                self.valid_policy_graph
                    .delete_node(mapping.issuer_domain_policy);
            }
        }
    }

    /// ApplyPolicyConstraints: §6.1.4 (i) and (j).
    fn apply_policy_constraints(&mut self, cert: &ParsedCertificate) {
        if let Some(policy_constraints) = cert.policy_constraints() {
            if let Some(require_explicit_policy) = policy_constraints.require_explicit_policy
                && usize::from(require_explicit_policy) < self.explicit_policy
            {
                self.explicit_policy = usize::from(require_explicit_policy);
            }
            if let Some(inhibit_policy_mapping) = policy_constraints.inhibit_policy_mapping
                && usize::from(inhibit_policy_mapping) < self.policy_mapping
            {
                self.policy_mapping = usize::from(inhibit_policy_mapping);
            }
        }
        if let Some(inhibit_any_policy) = cert.inhibit_any_policy()
            && usize::from(inhibit_any_policy) < self.inhibit_any_policy
        {
            self.inhibit_any_policy = usize::from(inhibit_any_policy);
        }
    }

    /// BasicCertificateProcessing: §6.1.3, after the two signature algorithm fields are checked to match
    /// (§4.1.1.2, §4.1.2.3). Returns whether the rest of the chain is skipped: a signature that does not
    /// verify, or an issuer key that did not parse.
    fn basic_certificate_processing(
        &mut self,
        cert: &'a ParsedCertificate,
        is_target_cert: bool,
        is_target_cert_issuer: bool,
        time: &GeneralizedTime,
        required_key_purpose: KeyPurpose,
        errors: &mut CertErrors,
    ) -> bool {
        let mut shortcircuit_chain_validation = false;
        if !verify_signature_algorithms_match(cert, errors) {
            assert!(
                errors.contains_any_error_with_severity(Severity::High),
                "a mismatch adds an error"
            );
            shortcircuit_chain_validation = true;
        }
        let Some(signature_algorithm) = cert
            .signature_algorithm()
            .filter(|&alg| self.delegate.is_signature_algorithm_acceptable(alg, errors))
        else {
            errors.add_error(&cert_errors::UNACCEPTABLE_SIGNATURE_ALGORITHM);
            return true;
        };
        if let Some(working_public_key) = &self.working_public_key {
            // (a)(1)
            if !verify_signed_data_with_key(
                signature_algorithm,
                cert.tbs_certificate_tlv(),
                cert.signature_value(),
                working_public_key,
                self.delegate.get_verify_cache(),
            ) {
                shortcircuit_chain_validation = true;
                errors.add_error(&cert_errors::VERIFY_SIGNED_DATA_FAILED);
            }
        } else if let Some(working_mtc_anchor) = self.working_mtc_anchor {
            if !is_target_cert {
                shortcircuit_chain_validation = true;
                errors.add_error(&cert_errors::MAX_PATH_LENGTH_VIOLATED);
            } else {
                match verify_mtc(cert, working_mtc_anchor, &mut *self.delegate) {
                    VerifyMtcResult::Success => {}
                    VerifyMtcResult::LandmarkNotRecognized => {
                        shortcircuit_chain_validation = true;
                        errors.add_error(&cert_errors::MTC_LANDMARK_NOT_RECOGNIZED);
                    }
                    VerifyMtcResult::UnacceptableCosignatureVerificationResult => {
                        shortcircuit_chain_validation = true;
                        errors.add_error(
                            &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
                        );
                    }
                    VerifyMtcResult::Failed => {
                        shortcircuit_chain_validation = true;
                        errors.add_error(&cert_errors::VERIFY_SIGNED_DATA_FAILED);
                    }
                }
            }
        } else {
            // The issuer's SPKI did not parse; its error is on the issuer's bucket, so run() checks the path's.
            shortcircuit_chain_validation = true;
        }
        if shortcircuit_chain_validation {
            return true;
        }
        // (a)(2); (a)(3)'s revocation is checked elsewhere.
        verify_time_validity(cert, time, errors);
        // (a)(4)
        if cert.normalized_issuer() != self.working_normalized_issuer_name {
            errors.add_error(&cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER);
        }
        // (b) and (c), skipped for a self-issued certificate that is not the last.
        if !self.name_constraints_list.is_empty() && (!is_self_issued(cert) || is_target_cert) {
            for nc in &self.name_constraints_list {
                nc.is_permitted_cert(cert.normalized_subject(), cert.subject_alt_names(), errors);
            }
        }
        // (d) to (f)
        self.verify_policies(cert, is_target_cert, errors);
        // Key purpose, also as a constraint from intermediates, beyond RFC 5280 (the de-facto standard).
        verify_extended_key_usage(
            cert,
            required_key_purpose,
            errors,
            is_target_cert,
            is_target_cert_issuer,
        );
        false
    }

    /// PrepareForNextCertificate: §6.1.4 for an intermediate.
    fn prepare_for_next_certificate(
        &mut self,
        cert: &'a ParsedCertificate,
        key_purpose: KeyPurpose,
        errors: &mut CertErrors,
    ) {
        // (a), (b)
        self.verify_policy_mappings(cert, errors);
        // (c)
        self.working_normalized_issuer_name = cert.normalized_subject();
        // (d), which with working_public_key's definition covers (e) and (f).
        self.working_public_key = self.parse_and_check_public_key(cert.tbs().spki_tlv, errors);
        self.working_mtc_anchor = None;
        // (g)
        if let Some(name_constraints) = cert.name_constraints() {
            self.name_constraints_list.push(name_constraints);
        }
        // (h)
        if !is_self_issued(cert) {
            self.explicit_policy = self.explicit_policy.saturating_sub(1);
            self.policy_mapping = self.policy_mapping.saturating_sub(1);
            self.inhibit_any_policy = self.inhibit_any_policy.saturating_sub(1);
        }
        // (i), (j)
        self.apply_policy_constraints(cert);
        // (k): v1 and v2 intermediates cannot carry basicConstraints, so they are refused.
        match cert.basic_constraints() {
            None => errors.add_error(&cert_errors::MISSING_BASIC_CONSTRAINTS),
            Some(bc) if !bc.is_ca => {
                errors.add_error(&cert_errors::BASIC_CONSTRAINTS_INDICATES_NOT_CA)
            }
            Some(_) => {}
        }
        // (l)
        if !is_self_issued(cert) {
            if self.max_path_length == 0 {
                errors.add_error(&cert_errors::MAX_PATH_LENGTH_VIOLATED);
            } else {
                self.max_path_length -= 1;
            }
        }
        // (m)
        if let Some(bc) = cert.basic_constraints()
            && bc.has_path_len
            && usize::from(bc.path_len) < self.max_path_length
        {
            self.max_path_length = usize::from(bc.path_len);
        }
        // (n)
        if cert
            .key_usage()
            .is_some_and(|ku| !ku.asserts_bit(KEY_USAGE_BIT_KEY_CERT_SIGN))
        {
            errors.add_error(&cert_errors::KEY_CERT_SIGN_BIT_NOT_SET);
        }
        // (o)
        let allow_precertificate = self.delegate.accept_pre_certificates();
        verify_no_unconsumed_critical_extensions(cert, errors, allow_precertificate, key_purpose);
    }

    /// WrapUp: §6.1.5 for the target; (c) to (e) are omitted as no working key is output.
    fn wrap_up(
        &mut self,
        cert: &'a ParsedCertificate,
        required_key_purpose: KeyPurpose,
        user_initial_policy_set: &BTreeSet<&'a [u8]>,
        allow_precertificate: bool,
        errors: &mut CertErrors,
    ) {
        // (a)
        self.explicit_policy = self.explicit_policy.saturating_sub(1);
        // (b)
        if cert
            .policy_constraints()
            .is_some_and(|pc| pc.require_explicit_policy == Some(0))
        {
            self.explicit_policy = 0;
        }
        // (f)
        verify_no_unconsumed_critical_extensions(
            cert,
            errors,
            allow_precertificate,
            required_key_purpose,
        );
        // (g)'s intersection, with the deferred pruning.
        self.user_constrained_policy_set = self
            .valid_policy_graph
            .get_user_constrained_policy_set(user_initial_policy_set);
        if self.explicit_policy == 0 && self.user_constrained_policy_set.is_empty() {
            errors.add_error(&cert_errors::NO_VALID_POLICY);
        }
        // Not §6.1.5, but implied by §4.2.1.9 and the CABF Baseline Requirements.
        verify_target_cert_is_not_ca(cert, required_key_purpose, errors);
        // The target's key, which PrepareForNextCertificate checks for every other certificate.
        self.parse_and_check_public_key(cert.tbs().spki_tlv, errors);
    }

    /// ApplyTrustAnchorConstraints: RFC 5937's trust anchor constraints, read from the anchor's own
    /// extensions. Policies and policy constraints are processed as an intermediate's are rather than seeding
    /// the initial inputs as RFC 5937 §3.2 says (crbug.com/1403258).
    fn apply_trust_anchor_constraints(
        &mut self,
        cert: &'a ParsedCertificate,
        required_key_purpose: KeyPurpose,
        errors: &mut CertErrors,
    ) {
        if cert.policy_oids().is_some() {
            self.verify_policies(cert, false, errors);
        }
        self.verify_policy_mappings(cert, errors);
        self.apply_policy_constraints(cert);
        if cert
            .key_usage()
            .is_some_and(|ku| !ku.asserts_bit(KEY_USAGE_BIT_KEY_CERT_SIGN))
        {
            errors.add_error(&cert_errors::KEY_CERT_SIGN_BIT_NOT_SET);
        }
        verify_extended_key_usage(cert, required_key_purpose, errors, false, false);
        // RFC 5937 §3.2: initial-permitted and -excluded-subtrees.
        if let Some(name_constraints) = cert.name_constraints() {
            self.name_constraints_list.push(name_constraints);
        }
        if let Some(bc) = cert.basic_constraints() {
            // CA=true where basicConstraints is present, as other verifiers require.
            if !bc.is_ca {
                errors.add_error(&cert_errors::BASIC_CONSTRAINTS_INDICATES_NOT_CA);
            }
            // §3.2: max_path_length from pathLenConstraint.
            if bc.has_path_len {
                self.max_path_length = usize::from(bc.path_len);
            }
        }
        // §2: an unrecognized critical extension refuses the anchor.
        verify_no_unconsumed_critical_extensions(cert, errors, false, required_key_purpose);
    }

    /// ProcessRootCertificate: initializes validation from the anchor (RFC 5937). Returns whether the chain
    /// does not start at a trust anchor, which skips the rest.
    fn process_root_certificate(
        &mut self,
        cert: &'a ParsedCertificate,
        trust_anchor: &'a TrustAnchor,
        time: &GeneralizedTime,
        required_key_purpose: KeyPurpose,
        errors: &mut CertErrors,
    ) -> bool {
        let trust = trust_anchor.cert_trust();
        match trust.r#type {
            CertificateTrustType::Unspecified | CertificateTrustType::TrustedLeaf => {
                errors.add_error(&cert_errors::CERT_IS_NOT_TRUST_ANCHOR);
                return true;
            }
            CertificateTrustType::Distrusted => {
                errors.add_error(&cert_errors::DISTRUSTED_BY_TRUST_STORE);
                return true;
            }
            CertificateTrustType::TrustedAnchor | CertificateTrustType::TrustedAnchorOrLeaf => {}
        }
        if trust.enforce_anchor_expiry {
            verify_time_validity(cert, time, errors);
        }
        if trust.enforce_anchor_constraints {
            if trust.require_anchor_basic_constraints
                && cert.basic_constraints().is_none()
                && cert.tbs().version == CertificateVersion::V3
            {
                errors.add_error(&cert_errors::MISSING_BASIC_CONSTRAINTS);
            }
            self.apply_trust_anchor_constraints(cert, required_key_purpose, errors);
        }
        // The anchor's key, or its MTC anchor, and its subject verify the next certificate.
        match trust_anchor.mtc_anchor() {
            Some(mtc_anchor) => self.working_mtc_anchor = Some(mtc_anchor),
            None => {
                self.working_public_key =
                    self.parse_and_check_public_key(cert.tbs().spki_tlv, errors);
            }
        }
        self.working_normalized_issuer_name = cert.normalized_subject();
        false
    }

    /// ProcessSingleCertChain: a lone certificate, which no standard defines; this follows what operating
    /// system verifiers enforce on a directly trusted leaf.
    fn process_single_cert_chain(
        &mut self,
        cert: &ParsedCertificate,
        trust: CertificateTrust,
        time: &GeneralizedTime,
        required_key_purpose: KeyPurpose,
        errors: &mut CertErrors,
    ) {
        match trust.r#type {
            CertificateTrustType::Unspecified | CertificateTrustType::TrustedAnchor => {
                errors.add_error(&cert_errors::CERT_IS_NOT_TRUST_ANCHOR);
                return;
            }
            CertificateTrustType::Distrusted => {
                errors.add_error(&cert_errors::DISTRUSTED_BY_TRUST_STORE);
                return;
            }
            CertificateTrustType::TrustedLeaf | CertificateTrustType::TrustedAnchorOrLeaf => {}
        }
        // The key is checked whether or not the leaf must be self-signed, as WrapUp checks it.
        self.parse_and_check_public_key(cert.tbs().spki_tlv, errors);
        if trust.require_leaf_selfsigned {
            let cache = self.delegate.get_verify_cache();
            if !verify_certificate_is_self_signed(cert, cache, Some(errors)) {
                if !errors.contains_any_error_with_severity(Severity::High) {
                    errors.add_error(&cert_errors::INTERNAL_ERROR);
                }
                return;
            }
        }
        verify_time_validity(cert, time, errors);
        verify_extended_key_usage(cert, required_key_purpose, errors, true, false);
        verify_no_unconsumed_critical_extensions(cert, errors, false, required_key_purpose);
    }

    /// ParseAndCheckPublicKey: the SPKI's key, with kFailedParsingSpki where it does not parse and
    /// kUnacceptablePublicKey where the delegate refuses it.
    fn parse_and_check_public_key(
        &mut self,
        spki: &[u8],
        errors: &mut CertErrors,
    ) -> Option<PublicKey> {
        let Some(pkey) = parse_public_key(spki) else {
            errors.add_error(&cert_errors::FAILED_PARSING_SPKI);
            return None;
        };
        if !self.delegate.is_public_key_acceptable(&pkey, errors) {
            errors.add_error(&cert_errors::UNACCEPTABLE_PUBLIC_KEY);
        }
        Some(pkey)
    }

    /// Run: VerifyCertificateChain's body, from the root to the target in RFC 5280 §6.1's order.
    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        certs: &'a ParsedCertificateList,
        last_cert_trust: &'a TrustAnchor,
        time: &GeneralizedTime,
        required_key_purpose: KeyPurpose,
        initial_explicit_policy: InitialExplicitPolicy,
        user_initial_policy_set: &BTreeSet<&'a [u8]>,
        initial_policy_mapping_inhibit: InitialPolicyMappingInhibit,
        initial_any_policy_inhibit: InitialAnyPolicyInhibit,
        user_constrained_policy_set: Option<&mut BTreeSet<&'a [u8]>>,
        errors: &mut CertPathErrors,
    ) {
        if certs.is_empty() {
            errors
                .get_other_errors()
                .add_error(&cert_errors::CHAIN_IS_EMPTY);
            return;
        }
        if certs.len() == 1 {
            self.process_single_cert_chain(
                &certs[0],
                last_cert_trust.cert_trust(),
                time,
                required_key_purpose,
                errors.get_errors_for_cert(0),
            );
            return;
        }
        // RFC 5280's n, which does not count the trust anchor.
        let n = certs.len() - 1;
        self.valid_policy_graph.init();
        // §6.1.2's initial values.
        self.explicit_policy = if initial_explicit_policy == InitialExplicitPolicy::True {
            0
        } else {
            n + 1
        };
        self.inhibit_any_policy = if initial_any_policy_inhibit == InitialAnyPolicyInhibit::True {
            0
        } else {
            n + 1
        };
        self.policy_mapping = if initial_policy_mapping_inhibit == InitialPolicyMappingInhibit::True
        {
            0
        } else {
            n + 1
        };
        self.max_path_length = n;
        // i = 0 is the root, i = n the target; certs lists them the other way.
        for i in 0..certs.len() {
            let index_into_certs = certs.len() - i - 1;
            let is_target_cert = index_into_certs == 0;
            let is_target_cert_issuer = index_into_certs == 1;
            let cert: &'a ParsedCertificate = &certs[index_into_certs];
            if i == 0 {
                let cert_errors = errors.get_errors_for_cert(index_into_certs);
                if self.process_root_certificate(
                    cert,
                    last_cert_trust,
                    time,
                    required_key_purpose,
                    cert_errors,
                ) {
                    // Errors from certificates below an untrusted root would mean nothing.
                    assert!(
                        cert_errors.contains_any_error_with_severity(Severity::High),
                        "an untrusted root adds an error"
                    );
                    return;
                }
                continue;
            }
            if self.basic_certificate_processing(
                cert,
                is_target_cert,
                is_target_cert_issuer,
                time,
                required_key_purpose,
                errors.get_errors_for_cert(index_into_certs),
            ) {
                // Below a bad signature or an unparsable key, further errors would mean nothing.
                assert!(
                    errors.contains_any_error_with_severity(Severity::High),
                    "a skipped chain has an error on some certificate"
                );
                return;
            }
            let cert_errors = errors.get_errors_for_cert(index_into_certs);
            if !is_target_cert {
                self.prepare_for_next_certificate(cert, required_key_purpose, cert_errors);
            } else {
                let allow_precertificate = self.delegate.accept_pre_certificates();
                self.wrap_up(
                    cert,
                    required_key_purpose,
                    user_initial_policy_set,
                    allow_precertificate,
                    cert_errors,
                );
            }
        }
        if let Some(out) = user_constrained_policy_set {
            *out = std::mem::take(&mut self.user_constrained_policy_set);
        }
    }
}

/// VerifyCertificateChain: RFC 5280 §6 path validation of `certs`, the target first and each certificate
/// issued by the next, the last trusted as `last_cert_trust` states (RFC 5280 §6.1.1 (d) with RFC 5937's
/// enforceTrustAnchorConstraints). `time`, `required_key_purpose` and the policy inputs are §6.1.1's (b), (c),
/// (e), (f) and (g). On success the caller still checks the target's key usage and its name, against
/// subjectAltName only, since dNSName constraints are not applied to the commonName.
/// `user_constrained_policy_set`, X.509's §10.2 output, is written when the walk reaches the target. A failed
/// verification leaves at least one high-severity error in `errors`.
#[allow(clippy::too_many_arguments)]
pub fn verify_certificate_chain<'a>(
    certs: &'a ParsedCertificateList,
    last_cert_trust: &'a TrustAnchor,
    delegate: &mut dyn VerifyCertificateChainDelegate,
    time: &GeneralizedTime,
    required_key_purpose: KeyPurpose,
    initial_explicit_policy: InitialExplicitPolicy,
    user_initial_policy_set: &BTreeSet<&'a [u8]>,
    initial_policy_mapping_inhibit: InitialPolicyMappingInhibit,
    initial_any_policy_inhibit: InitialAnyPolicyInhibit,
    user_constrained_policy_set: Option<&mut BTreeSet<&'a [u8]>>,
    errors: &mut CertPathErrors,
) {
    let mut verifier = PathVerifier {
        valid_policy_graph: ValidPolicyGraph::default(),
        user_constrained_policy_set: BTreeSet::new(),
        name_constraints_list: Vec::new(),
        explicit_policy: 0,
        inhibit_any_policy: 0,
        policy_mapping: 0,
        working_public_key: None,
        working_normalized_issuer_name: &[],
        working_mtc_anchor: None,
        max_path_length: 0,
        delegate,
    };
    verifier.run(
        certs,
        last_cert_trust,
        time,
        required_key_purpose,
        initial_explicit_policy,
        user_initial_policy_set,
        initial_policy_mapping_inhibit,
        initial_any_policy_inhibit,
        user_constrained_policy_set,
        errors,
    );
}

/// VerifyCertificateIsSelfSigned: whether `cert` names itself its issuer and its own key verifies its
/// signature, under any supported algorithm (a self-signed signature matters little); `errors`, if given,
/// says why not.
pub fn verify_certificate_is_self_signed(
    cert: &ParsedCertificate,
    cache: Option<&mut dyn SignatureVerifyCache>,
    errors: Option<&mut CertErrors>,
) -> bool {
    let refuse = |errors: Option<&mut CertErrors>, id| {
        if let Some(errors) = errors {
            errors.add_error(id);
        }
        false
    };
    if cert.normalized_subject() != cert.normalized_issuer() {
        return refuse(errors, &cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER);
    }
    let Some(signature_algorithm) = cert.signature_algorithm() else {
        return refuse(errors, &cert_errors::UNACCEPTABLE_SIGNATURE_ALGORITHM);
    };
    if !verify_signed_data(
        signature_algorithm,
        cert.tbs_certificate_tlv(),
        cert.signature_value(),
        cert.tbs().spki_tlv,
        cache,
    ) {
        return refuse(errors, &cert_errors::VERIFY_SIGNED_DATA_FAILED);
    }
    true
}

/// pki/verify_certificate_chain_unittest.cc at b780f192: VerifyCertificateChainSingleRootTest's 22 typed tests
/// (verify_certificate_chain_typed_unittest.h) through VerifyCertificateChainTestDelegate, case for case, each
/// reading its .test files under pki/testdata/verify_certificate_chain_unittest; and the three
/// VerifyCertificateIsSelfSigned tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::mock_signature_verify_cache::MockSignatureVerifyCache;
    use crate::pki::simple_path_builder_delegate::SimplePathBuilderDelegate;
    use crate::pki::test_helpers::{
        read_cert_from_file, read_verify_cert_chain_test_from_file, verify_cert_path_errors,
        verify_user_constrained_policy_set,
    };

    /// VerifyCertificateChainTest::RunTest with VerifyCertificateChainTestDelegate::Verify.
    fn run_test(file_name: &str) {
        let path = format!("testdata/verify_certificate_chain_unittest/{file_name}");
        let test = read_verify_cert_chain_test_from_file(&path);
        let mut delegate = SimplePathBuilderDelegate::new(1024, test.digest_policy);
        let mut errors = CertPathErrors::new();
        let mut user_constrained_policy_set = BTreeSet::new();
        let trust_anchor = TrustAnchor::new(test.last_cert_trust);
        verify_certificate_chain(
            &test.chain,
            &trust_anchor,
            &mut delegate,
            &test.time,
            test.key_purpose,
            test.initial_explicit_policy,
            &test.user_initial_policy_set,
            test.initial_policy_mapping_inhibit,
            test.initial_any_policy_inhibit,
            Some(&mut user_constrained_policy_set),
            &mut errors,
        );
        verify_cert_path_errors(&test.expected_errors, &errors, &test.chain, &path);
        verify_user_constrained_policy_set(
            &test.expected_user_constrained_policy_set,
            &user_constrained_policy_set,
            &path,
        );
    }

    #[test]
    fn simple() {
        run_test("target-and-intermediate/main.test");
        run_test("target-and-intermediate/ta-with-expiration.test");
        run_test("target-and-intermediate/ta-with-constraints.test");
        run_test("target-and-intermediate/trusted_leaf-and-trust_anchor.test");
    }

    #[test]
    fn basic_constraints_ca() {
        run_test("intermediate-lacks-basic-constraints/main.test");
        run_test("intermediate-basic-constraints-ca-false/main.test");
        run_test("intermediate-basic-constraints-not-critical/main.test");
        run_test("root-lacks-basic-constraints/main.test");
        run_test("root-lacks-basic-constraints/ta-with-constraints.test");
        run_test("root-lacks-basic-constraints/ta-with-require-basic-constraints.test");
        run_test("root-lacks-basic-constraints/ta-with-constraints-require-basic-constraints.test");
        run_test("root-basic-constraints-ca-false/main.test");
        run_test("root-basic-constraints-ca-false/ta-with-constraints.test");
        run_test("target-has-ca-basic-constraints/main.test");
        run_test("target-has-ca-basic-constraints/strict.test");
        run_test("target-has-ca-basic-constraints/target_only-trusted_leaf.test");
        run_test("target-has-ca-basic-constraints/target_only-trusted_leaf-strict.test");
    }

    #[test]
    fn basic_constraints_pathlen() {
        run_test("violates-basic-constraints-pathlen-0/main.test");
        run_test("basic-constraints-pathlen-0-self-issued/main.test");
        run_test("target-has-pathlen-but-not-ca/main.test");
        run_test("violates-pathlen-1-from-root/main.test");
        run_test("violates-pathlen-1-from-root/ta-with-constraints.test");
    }

    #[test]
    fn unknown_extension() {
        run_test("intermediate-unknown-critical-extension/main.test");
        run_test("intermediate-unknown-non-critical-extension/main.test");
        run_test("target-unknown-critical-extension/main.test");
        run_test("target-unknown-critical-extension/target_only-trusted_leaf.test");
    }

    #[test]
    fn ms_application_policies() {
        run_test("target-msapplicationpolicies-no-eku/main.test");
        run_test("target-msapplicationpolicies-and-eku/main.test");
    }

    #[test]
    fn weak_signature() {
        run_test("target-signed-with-sha1/main.test");
        run_test("intermediate-signed-with-sha1/main.test");
    }

    #[test]
    fn wrong_signature() {
        run_test("target-wrong-signature/main.test");
        run_test("intermediate-and-target-wrong-signature/main.test");
        run_test("incorrect-trust-anchor/main.test");
        run_test("target-wrong-signature-no-authority-key-identifier/main.test");
        run_test("intermediate-wrong-signature-no-authority-key-identifier/main.test");
    }

    #[test]
    fn last_certificate_not_trusted() {
        run_test("target-and-intermediate/distrusted-root.test");
        run_test("target-and-intermediate/distrusted-root-expired.test");
        run_test("target-and-intermediate/unspecified-trust-root.test");
        run_test("target-and-intermediate/trusted_leaf-root.test");
    }

    #[test]
    fn weak_public_key() {
        run_test("target-signed-by-512bit-rsa/main.test");
        run_test("target-has-512bit-rsa-key/main.test");
    }

    #[test]
    fn invalid_public_key() {
        run_test("intermediate-invalid-spki/main.test");
    }

    #[test]
    fn target_signed_using_ecdsa() {
        run_test("target-signed-using-ecdsa/main.test");
    }

    #[test]
    fn expired() {
        run_test("expired-target/not-before.test");
        run_test("expired-target/not-after.test");
        run_test("expired-intermediate/not-before.test");
        run_test("expired-intermediate/not-after.test");
        run_test("expired-root/not-before.test");
        run_test("expired-root/not-before-ta-with-expiration.test");
        run_test("expired-root/not-after.test");
        run_test("expired-root/not-after-ta-with-expiration.test");
        run_test("expired-root/not-after-ta-with-constraints.test");
        run_test("expired-root/not-after-ta-with-expiration-and-constraints.test");
    }

    #[test]
    fn target_not_end_entity() {
        run_test("target-not-end-entity/main.test");
        run_test("target-not-end-entity/strict.test");
        run_test("target-not-end-entity/strict-leaf.test");
    }

    #[test]
    fn key_usage() {
        run_test("intermediate-lacks-signing-key-usage/main.test");
        run_test("target-has-keycertsign-but-not-ca/main.test");
        run_test("target-serverauth-various-keyusages/rsa-decipherOnly.test");
        run_test("target-serverauth-various-keyusages/rsa-digitalSignature.test");
        run_test("target-serverauth-various-keyusages/rsa-keyAgreement.test");
        run_test("target-serverauth-various-keyusages/rsa-keyEncipherment.test");
        run_test("target-serverauth-various-keyusages/ec-decipherOnly.test");
        run_test("target-serverauth-various-keyusages/ec-digitalSignature.test");
        run_test("target-serverauth-various-keyusages/ec-keyAgreement.test");
        run_test("target-serverauth-various-keyusages/ec-keyEncipherment.test");
        run_test("root-lacks-keycertsign-key-usage/main.test");
        run_test("root-lacks-keycertsign-key-usage/ta-with-constraints.test");
    }

    #[test]
    fn extended_key_usage() {
        run_test("intermediate-eku-clientauth/any.test");
        run_test("intermediate-eku-clientauth/serverauth.test");
        run_test("intermediate-eku-clientauth/clientauth.test");
        run_test("intermediate-eku-clientauth/serverauth-strict.test");
        run_test("intermediate-eku-clientauth/serverauth-strict-leaf.test");
        run_test("intermediate-eku-clientauth/clientauth-strict.test");
        run_test("intermediate-eku-clientauth/clientauth-strict-leaf.test");
        run_test("intermediate-eku-mlsclientauth/any.test");
        run_test("intermediate-eku-mlsclientauth/serverauth.test");
        run_test("intermediate-eku-mlsclientauth/clientauth.test");
        run_test("intermediate-eku-mlsclientauth/mlsclientauth.test");
        run_test("intermediate-eku-mlsclientauth-extra/any.test");
        run_test("intermediate-eku-mlsclientauth-extra/mlsclientauth.test");
        run_test("intermediate-eku-mlsclientauth-extra/any.test");
        run_test("intermediate-eku-mlsclientauth-extra/mlsclientauth.test");
        run_test("intermediate-eku-c2patimestamping/any.test");
        run_test("intermediate-eku-c2patimestamping/serverauth.test");
        run_test("intermediate-eku-c2patimestamping/clientauth.test");
        run_test("intermediate-eku-c2patimestamping/c2patimestamp.test");
        run_test("intermediate-eku-c2patimestamping/c2pamanifest.test");
        run_test("intermediate-eku-c2pamanifest/any.test");
        run_test("intermediate-eku-c2pamanifest/serverauth.test");
        run_test("intermediate-eku-c2pamanifest/clientauth.test");
        run_test("intermediate-eku-c2pamanifest/c2patimestamp.test");
        run_test("intermediate-eku-c2pamanifest/c2pamanifest.test");
        run_test("intermediate-eku-any-and-clientauth/any.test");
        run_test("intermediate-eku-any-and-clientauth/serverauth.test");
        run_test("intermediate-eku-any-and-clientauth/serverauth-strict.test");
        run_test("intermediate-eku-any-and-clientauth/serverauth-strict-leaf.test");
        run_test("intermediate-eku-any-and-clientauth/clientauth.test");
        run_test("intermediate-eku-any-and-clientauth/clientauth-strict.test");
        run_test("intermediate-eku-any-and-clientauth/clientauth-strict-leaf.test");
        run_test("target-eku-clientauth/any.test");
        run_test("target-eku-clientauth/serverauth.test");
        run_test("target-eku-clientauth/clientauth.test");
        run_test("target-eku-clientauth/serverauth-strict.test");
        run_test("target-eku-clientauth/clientauth-strict.test");
        run_test("target-eku-any/any.test");
        run_test("target-eku-any/serverauth.test");
        run_test("target-eku-any/serverauth-strict-leaf.test");
        run_test("target-eku-any/clientauth.test");
        run_test("target-eku-any/serverauth-strict.test");
        run_test("target-eku-any/clientauth-strict.test");
        run_test("target-eku-any/clientauth-strict-leaf.test");
        run_test("target-eku-any/mlsclientauth.test");
        run_test("target-eku-many/any.test");
        run_test("target-eku-many/serverauth.test");
        run_test("target-eku-many/clientauth.test");
        run_test("target-eku-many/serverauth-strict.test");
        run_test("target-eku-many/serverauth-strict-leaf.test");
        run_test("target-eku-many/clientauth-strict.test");
        run_test("target-eku-many/clientauth-strict-leaf.test");
        run_test("target-eku-many/mlsclientauth.test");
        run_test("target-eku-none/any.test");
        run_test("target-eku-none/serverauth.test");
        run_test("target-eku-none/clientauth.test");
        run_test("target-eku-none/serverauth-strict.test");
        run_test("target-eku-none/clientauth-strict.test");
        run_test("target-eku-none/clientauth-strict-leaf.test");
        run_test("target-eku-none/mlsclientauth.test");
        run_test("root-eku-clientauth/serverauth.test");
        run_test("root-eku-clientauth/serverauth-strict.test");
        run_test("root-eku-clientauth/serverauth-ta-with-constraints.test");
        run_test("root-eku-clientauth/serverauth-ta-with-expiration.test");
        run_test("root-eku-clientauth/serverauth-ta-with-expiration-and-constraints.test");
        run_test("root-eku-clientauth/serverauth-ta-with-constraints-strict.test");
        run_test("intermediate-eku-server-gated-crypto/sha1-eku-any.test");
        run_test("intermediate-eku-server-gated-crypto/sha1-eku-clientAuth.test");
        run_test("intermediate-eku-server-gated-crypto/sha1-eku-clientAuth-strict.test");
        run_test("intermediate-eku-server-gated-crypto/sha1-eku-serverAuth.test");
        run_test("intermediate-eku-server-gated-crypto/sha1-eku-serverAuth-strict.test");
        run_test("intermediate-eku-server-gated-crypto/sha256-eku-any.test");
        run_test("intermediate-eku-server-gated-crypto/sha256-eku-clientAuth-strict.test");
        run_test("intermediate-eku-server-gated-crypto/sha256-eku-serverAuth.test");
        run_test("intermediate-eku-server-gated-crypto/sha256-eku-serverAuth-strict.test");
    }

    #[test]
    fn issuer_and_subject_not_byte_for_byte_equal() {
        run_test("issuer-and-subject-not-byte-for-byte-equal/target.test");
        run_test("issuer-and-subject-not-byte-for-byte-equal/anchor.test");
    }

    #[test]
    fn trust_anchor_not_self_signed() {
        run_test("non-self-signed-root/main.test");
        run_test("non-self-signed-root/ta-with-constraints.test");
    }

    #[test]
    fn key_rollover() {
        run_test("key-rollover/oldchain.test");
        run_test("key-rollover/rolloverchain.test");
        run_test("key-rollover/longrolloverchain.test");
        run_test("key-rollover/newchain.test");
    }

    #[test]
    fn policies() {
        run_test("unknown-critical-policy-qualifier/main.test");
        run_test("unknown-non-critical-policy-qualifier/main.test");
        run_test("policies-ok/main.test");
        run_test("policies-ok/ta-with-constraints.test");
        run_test("policies-on-root-ok/main.test");
        run_test("policies-on-root-ok/ta-with-constraints.test");
        run_test("policies-on-root-wrong/main.test");
        run_test("policies-on-root-wrong/ta-with-constraints.test");
        run_test("policies-required-by-root-ok/main.test");
        run_test("policies-required-by-root-ok/ta-with-constraints.test");
        run_test("policies-required-by-root-fail/main.test");
        run_test("policies-required-by-root-fail/ta-with-constraints.test");
        run_test("policies-inhibit-mapping-by-root-ok/main.test");
        run_test("policies-inhibit-mapping-by-root-ok/ta-with-constraints.test");
        run_test("policies-inhibit-mapping-by-root-fail/main.test");
        run_test("policies-inhibit-mapping-by-root-fail/ta-with-constraints.test");
        run_test("policy-mappings-on-root-ok/main.test");
        run_test("policy-mappings-on-root-ok/ta-with-constraints.test");
        run_test("policy-mappings-on-root-fail/main.test");
        run_test("policy-mappings-on-root-fail/ta-with-constraints.test");
        run_test("policies-inhibit-anypolicy-by-root-ok/main.test");
        run_test("policies-inhibit-anypolicy-by-root-ok/ta-with-constraints.test");
        run_test("policies-inhibit-anypolicy-by-root-fail/main.test");
        run_test("policies-inhibit-anypolicy-by-root-fail/ta-with-constraints.test");
    }

    // ManyNames: BoringSSL compiles its eight many-names cases out (`#if 0`, "TODO(bbe) fix this to run these
    // with correct numbers"): ok-all-types.pem's target has 341 dNSNames where its issuer permits 171, so its
    // empty expectation cannot hold. It runs none, and neither does this port.

    #[test]
    fn target_only() {
        run_test("target-only/trusted_anchor.test");
        run_test("target-only/trusted_leaf-and-trust_anchor.test");
        run_test("target-only/trusted_leaf.test");
        run_test("target-only/trusted_leaf_require_self_signed.test");
        run_test("target-only/trusted_leaf-not_after.test");
        run_test("target-only/trusted_leaf-wrong_eku.test");
        run_test("target-selfissued/trusted_anchor.test");
        run_test("target-selfissued/trusted_leaf-and-trust_anchor.test");
        run_test("target-selfissued/trusted_leaf.test");
        run_test("target-selfissued/trusted_leaf_require_self_signed.test");
    }

    #[test]
    fn target_self_signed() {
        run_test("target-selfsigned/trusted_leaf-and-trust_anchor.test");
        run_test("target-selfsigned/trusted_leaf.test");
        run_test("target-selfsigned/trusted_leaf_require_self_signed.test");
        run_test("target-selfsigned/trusted_leaf-not_after.test");
        run_test("target-selfsigned/trusted_leaf-wrong_eku.test");
    }

    /// VerifyCertificateIsSelfSigned.TargetOnly: names that differ fail before any signature is checked.
    #[test]
    fn verify_certificate_is_self_signed_target_only() {
        let cert =
            read_cert_from_file("testdata/verify_certificate_chain_unittest/target-only/chain.pem")
                .expect("one certificate");
        assert!(!verify_certificate_is_self_signed(&cert, None, None));
        let mut errors = CertErrors::new();
        let mut cache = MockSignatureVerifyCache::default();
        assert!(!verify_certificate_is_self_signed(
            &cert,
            Some(&mut cache),
            Some(&mut errors)
        ));
        assert!(errors.contains_any_error_with_severity(Severity::High));
        assert!(errors.contains_error(&cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER));
        assert_eq!(cache.counts(), (0, 0, 0));
    }

    /// VerifyCertificateIsSelfSigned.SelfIssued: a signature that does not verify, cached.
    #[test]
    fn verify_certificate_is_self_signed_self_issued() {
        let cert = read_cert_from_file(
            "testdata/verify_certificate_chain_unittest/target-selfissued/chain.pem",
        )
        .expect("one certificate");
        assert!(!verify_certificate_is_self_signed(&cert, None, None));
        let mut errors = CertErrors::new();
        let mut cache = MockSignatureVerifyCache::default();
        assert!(!verify_certificate_is_self_signed(
            &cert,
            Some(&mut cache),
            Some(&mut errors)
        ));
        assert!(errors.contains_any_error_with_severity(Severity::High));
        assert!(errors.contains_error(&cert_errors::VERIFY_SIGNED_DATA_FAILED));
        assert_eq!(cache.counts(), (0, 1, 1));
        assert!(!verify_certificate_is_self_signed(
            &cert,
            Some(&mut cache),
            Some(&mut errors)
        ));
        assert_eq!(cache.counts(), (1, 1, 1));
    }

    /// VerifyCertificateIsSelfSigned.SelfSigned.
    #[test]
    fn verify_certificate_is_self_signed_self_signed() {
        let cert = read_cert_from_file(
            "testdata/verify_certificate_chain_unittest/target-selfsigned/chain.pem",
        )
        .expect("one certificate");
        assert!(verify_certificate_is_self_signed(&cert, None, None));
        let mut errors = CertErrors::new();
        let mut cache = MockSignatureVerifyCache::default();
        assert!(verify_certificate_is_self_signed(
            &cert,
            Some(&mut cache),
            Some(&mut errors)
        ));
        assert!(!errors.contains_any_error_with_severity(Severity::Warning));
        assert!(!errors.contains_any_error_with_severity(Severity::High));
        assert_eq!(cache.counts(), (0, 1, 1));
        assert!(verify_certificate_is_self_signed(
            &cert,
            Some(&mut cache),
            Some(&mut errors)
        ));
        assert_eq!(cache.counts(), (1, 1, 1));
    }
}

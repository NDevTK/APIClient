//! CertVerifyProcBuiltin (Chromium net/cert/cert_verify_proc_builtin.cc at 155.0.8059.84): Chrome's certificate
//! verifier, CertPathBuilder over the system trust store with Chrome's policy added by PathBuilderDelegateImpl,
//! and the result it maps to cert_status bits and a net error.
//!
//! Named residual. Not covered: AIA fetching (CertIssuerSourceAia over the zone's CertNetFetcher), and the NetLog.
//! Next diff: AIA as a send the zone decides, which suspends path building at its issuer request (design steps 7
//! and §4). Absence shows as a chain whose server omits an intermediate failing with ERR_CERT_AUTHORITY_INVALID
//! where Chrome fetches it.
//!
//! Named residual. Not covered: MaybeVerify1QWAC, which marks a valid result CERT_STATUS_IS_QWAC when its leaf is
//! an EU qualified certificate under the EU Trusted List. Next diff: net/cert/qwac.cc's policy, QCStatements and
//! EKU checks, and the second path build over eutl_trust_store. Absence shows as Chrome naming such a site's
//! qualified identity in its page information where the host shows an ordinary certificate.

use std::cell::{Cell, Ref, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;

use super::cert_status_flags::*;
use super::cert_verify_proc::{
    CertVerifyProc, CertificateWithConstraints, InstanceParams, VERIFY_DISABLE_NETWORK_FETCHES,
    VERIFY_REV_CHECKING_ENABLED, VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS,
    VERIFY_SXG_CT_REQUIREMENTS, VerifyFlags,
};
use super::cert_verify_result::{
    CRS_ROOT_ID_PRIVATELY_TRUSTED_ROOT, CRS_ROOT_ID_UNKNOWN_ID, CertVerifyResult,
};
use super::crl_set::{CrlSet, CrlSetResult};
use super::ct_policy_enforcer::CtPolicyEnforcer;
use super::ct_policy_status::{CtPolicyCompliance, CtRequirementsStatus};
use super::ct_verifier::CtVerifier;
use super::ev_root_ca_metadata::EvRootCaMetadata;
use super::internal::revocation_checker::{
    RevocationPolicy, check_chain_revocation_using_crl_set, check_validated_chain_revocation,
};
use super::internal::system_trust_store::SystemTrustStore;
use super::internal::trust_store_chrome::{ChromeRootCertConstraints, MtcAnchorExtraData};
use super::require_ct_delegate::{RequireCtDelegate, check_ct_requirements};
use super::sct_status_flags::SctVerifyStatus;
use super::signed_certificate_timestamp::SctList;
use super::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use super::time_conversions::{encode_time_as_generalized_time, generalized_time_to_time};
use super::x509_certificate::X509Certificate;
use super::x509_util::default_parse_certificate_options;
use crate::base::features;
use crate::base::net_errors::*;
use crate::base::time::Time;
use crate::base::version_info;
use crate::crypto::fipsmodule::sha::sha256::sha256;
use crate::pki::cert_error_id::CertErrorId;
use crate::pki::cert_errors::{CertErrors, CertPathErrors, Severity};
use crate::pki::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest};
use crate::pki::cert_issuer_source_static::CertIssuerSourceStatic;
use crate::pki::certificate_policies::ANY_POLICY_OID;
use crate::pki::common_cert_errors as cert_errors;
use crate::pki::general_names::{GENERAL_NAME_DNS_NAME, GENERAL_NAME_IP_ADDRESS, GeneralNames};
use crate::pki::name_constraints::NameConstraints;
use crate::pki::ocsp::OcspVerifyResult;
use crate::pki::parse_values::parse_uint64;
use crate::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use crate::pki::path_builder::{
    CertPathBuilder, CertPathBuilderDelegate, CertPathBuilderResult, CertPathBuilderResultPath,
};
use crate::pki::signature_algorithm::SignatureAlgorithm;
use crate::pki::simple_path_builder_delegate::{DigestPolicy, SimplePathBuilderDelegate};
use crate::pki::trust_store::{CertificateTrust, MtcAnchor, TrustStore};
use crate::pki::trust_store_collection::TrustStoreCollection;
use crate::pki::trust_store_in_memory::TrustStoreInMemory;
use crate::pki::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
    MtcCosigner, VerifyCertificateChainDelegate,
};
use crate::pki::verify_signed_data::{PublicKey, SignatureVerifyCache};

/// kPathBuilderIterationLimit: path building is potentially exponential without one.
const PATH_BUILDER_ITERATION_LIMIT: u32 = 20;

/// kMinRsaModulusLengthBits.
const MIN_RSA_MODULUS_LENGTH_BITS: usize = 1024;

/// kCqrpMaxMtcLogNumber: the CQRP policy allows at most 5 logs.
const CQRP_MAX_MTC_LOG_NUMBER: u16 = 5;

/// kCtRequirementsNotMet.
pub static CT_REQUIREMENTS_NOT_MET: CertErrorId =
    CertErrorId::new("Path does not meet CT requirements");
/// kChromeRootConstraintsFailed.
pub static CHROME_ROOT_CONSTRAINTS_FAILED: CertErrorId =
    CertErrorId::new("Path does not satisfy CRS constraints");
/// kCertValidityTooLong.
pub static CERT_VALIDITY_TOO_LONG: CertErrorId = CertErrorId::new("Cert validity too long");

/// kPathLacksEVPolicy.
pub static PATH_LACKS_EV_POLICY: CertErrorId = CertErrorId::new("Path does not have an EV policy");

/// NoRevocationChecking.
fn no_revocation_checking() -> RevocationPolicy {
    RevocationPolicy {
        check_revocation: false,
        networking_allowed: false,
        crl_allowed: false,
        allow_missing_info: true,
        allow_unable_to_check: true,
        enforce_baseline_requirements: false,
    }
}

/// GetEVPolicyOids: the policies of `cert` that are EV policies of some root.
fn get_ev_policy_oids(
    ev_metadata: &EvRootCaMetadata,
    cert: &ParsedCertificate,
) -> BTreeSet<Vec<u8>> {
    cert.policy_oids()
        .unwrap_or_default()
        .iter()
        .filter(|oid| ev_metadata.is_ev_policy_oid(oid))
        .map(|oid| oid.to_vec())
        .collect()
}

/// IsEVCandidate: false means `cert` is not EV; true means it may be.
fn is_ev_candidate(ev_metadata: &EvRootCaMetadata, cert: &ParsedCertificate) -> bool {
    !get_ev_policy_oids(ev_metadata, cert).is_empty()
}

/// IsSelfSignedCertOnLocalNetwork. kSelfSignedLocalNetworkInterstitial is disabled by default in 155, and with
/// it disabled the answer is false; its enabled arm, which canonicalizes the host, is not ported.
fn is_self_signed_cert_on_local_network(_cert: &X509Certificate, _hostname: &str) -> bool {
    const _: () = assert!(!features::SELF_SIGNED_LOCAL_NETWORK_INTERSTITIAL);
    false
}

/// CalculatePublicKeyHashes: the SHA-256 of each SubjectPublicKeyInfo of `path`, leaf first.
fn calculate_public_key_hashes(path: &CertPathBuilderResultPath) -> Vec<[u8; 32]> {
    path.certs
        .iter()
        .map(|cert| sha256(cert.tbs().spki_tlv))
        .collect()
}

/// One of CertVerifyProcTrustStore's stores as the path builder holds it. Each call borrows the store, so the
/// delegate reads the same store between the builder's calls.
struct BorrowedTrustStore<'a, T: ?Sized> {
    store: &'a RefCell<T>,
    project: fn(&mut T) -> &mut dyn TrustStore,
}

impl<T: ?Sized> CertIssuerSource for BorrowedTrustStore<'_, T> {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        (self.project)(&mut self.store.borrow_mut()).sync_get_issuers_of(cert, issuers);
    }

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        (self.project)(&mut self.store.borrow_mut()).async_get_issuers_of(cert)
    }
}

impl<T: ?Sized> TrustStore for BorrowedTrustStore<'_, T> {
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        (self.project)(&mut self.store.borrow_mut()).get_trust(cert)
    }

    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        (self.project)(&mut self.store.borrow_mut()).get_trusted_mtc_issuer_of(cert)
    }
}

/// CertVerifyProcTrustStore: the system trust store with the verifier's additional certificates layered
/// before it.
struct CertVerifyProcTrustStore<'a> {
    system_trust_store: &'a RefCell<Box<dyn SystemTrustStore>>,
    additional_trust_store: &'a RefCell<TrustStoreInMemory>,
}

impl<'a> CertVerifyProcTrustStore<'a> {
    /// The two stores as path building's trust store, the additional one first.
    fn stores(&self) -> [BorrowedTrustStore<'a, dyn TrustStoreSource>; 2] {
        [
            BorrowedTrustStore {
                store: self.additional_trust_store as &RefCell<dyn TrustStoreSource>,
                project: |s| s.trust_store(),
            },
            BorrowedTrustStore {
                store: self.system_trust_store as &RefCell<dyn TrustStoreSource>,
                project: |s| s.trust_store(),
            },
        ]
    }

    fn is_known_root(&self, trust_anchor: &ParsedCertificate) -> bool {
        self.system_trust_store.borrow().is_known_root(trust_anchor)
    }

    fn is_known_mtc_anchor(&self, anchor: &MtcAnchor) -> bool {
        self.system_trust_store.borrow().is_known_mtc_anchor(anchor)
    }

    /// IsPathIssuedByKnownRoot: whether the path's anchor, a certificate or an MTC anchor, is a known one.
    fn is_path_issued_by_known_root(&self, path: &CertPathBuilderResultPath) -> bool {
        path.get_trusted_cert()
            .is_some_and(|trusted_cert| match path.trust_anchor.mtc_anchor() {
                Some(mtc_anchor) => self.is_known_mtc_anchor(mtc_anchor),
                None => self.is_known_root(trusted_cert),
            })
    }

    fn get_chrome_root_constraints(
        &self,
        path: &CertPathBuilderResultPath,
    ) -> Vec<ChromeRootCertConstraints> {
        self.system_trust_store
            .borrow()
            .get_chrome_root_constraints(path)
    }

    fn get_mtc_anchor_data(&self, ca_id: &[u8]) -> Option<Ref<'a, MtcAnchorExtraData>> {
        Ref::filter_map(self.system_trust_store.borrow(), |s| {
            s.get_mtc_anchor_data(ca_id)
        })
        .ok()
    }

    fn is_non_chrome_root_store_trust_anchor(&self, trust_anchor: &ParsedCertificate) -> bool {
        self.additional_trust_store
            .borrow_mut()
            .get_trust(trust_anchor)
            .is_trust_anchor()
            || self
                .system_trust_store
                .borrow()
                .is_locally_trusted_root(trust_anchor)
    }
}

/// The stores BorrowedTrustStore projects: the additional store is itself one, the system store hands its own.
trait TrustStoreSource {
    fn trust_store(&mut self) -> &mut dyn TrustStore;
}

impl TrustStoreSource for TrustStoreInMemory {
    fn trust_store(&mut self) -> &mut dyn TrustStore {
        self
    }
}

impl TrustStoreSource for Box<dyn SystemTrustStore> {
    fn trust_store(&mut self) -> &mut dyn TrustStore {
        self.get_trust_store()
    }
}

/// VerificationType: whether an attempt verifies as EV or DV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VerificationType {
    Ev,
    Dv,
}

/// PathBuilderDelegateDataImpl: what the delegate learns about a path, kept on it for AssignVerifyResult.
#[derive(Clone, Debug)]
struct PathBuilderDelegateDataImpl {
    stapled_ocsp_verify_result: OcspVerifyResult,
    scts: SignedCertificateTimestampAndStatusList,
    ct_policy_compliance: CtPolicyCompliance,
    ct_requirement_status: CtRequirementsStatus,
    public_key_hashes: Vec<[u8; 32]>,
    is_issued_by_known_root: bool,
}

impl PathBuilderDelegateDataImpl {
    fn get(path: &CertPathBuilderResultPath) -> Option<&Self> {
        path.delegate_data.as_ref().map(|data| {
            data.downcast_ref::<Self>()
                .expect("only PathBuilderDelegateImpl sets delegate_data")
        })
    }

    /// The data CheckPathAfterVerification made first for `path`.
    fn get_mut(path: &mut CertPathBuilderResultPath) -> &mut Self {
        path.delegate_data
            .as_mut()
            .and_then(|data| data.downcast_mut::<Self>())
            .expect("CheckPathAfterVerification made the path's data before any check of it")
    }

    fn create(path: &mut CertPathBuilderResultPath, trust_store: &CertVerifyProcTrustStore<'_>) {
        assert!(
            path.delegate_data.is_none(),
            "a path is checked after verification once"
        );
        path.delegate_data = Some(Box::new(Self {
            stapled_ocsp_verify_result: OcspVerifyResult::default(),
            scts: Vec::new(),
            ct_policy_compliance: CtPolicyCompliance::ComplianceDetailsNotAvailable,
            ct_requirement_status: CtRequirementsStatus::NotRequired,
            public_key_hashes: calculate_public_key_hashes(path),
            is_issued_by_known_root: trust_store.is_path_issued_by_known_root(path),
        }));
    }
}

/// PathBuilderDelegateImpl: SimplePathBuilderDelegate's policy (RSA keys of 1024 bits and up, no SHA-1) with
/// Chrome's checks after each path.
struct PathBuilderDelegateImpl<'a> {
    simple: SimplePathBuilderDelegate,
    target: Arc<ParsedCertificate>,
    hostname: &'a str,
    crl_set: &'a CrlSet,
    ct_verifier: &'a dyn CtVerifier,
    ct_policy_enforcer: &'a dyn CtPolicyEnforcer,
    require_ct_delegate: Option<&'a dyn RequireCtDelegate>,
    verification_type: VerificationType,
    flags: VerifyFlags,
    trust_store: &'a CertVerifyProcTrustStore<'a>,
    additional_constraints: &'a [CertificateWithConstraints],
    stapled_leaf_ocsp_response: &'a [u8],
    sct_list_from_tls_extension: &'a [u8],
    ev_metadata: &'a EvRootCaMetadata,
    current_time: Time,
    /// The clock CRLSet::IsExpired reads, which is the system time even on a network-time attempt.
    system_time: Time,
    checked_revocation_for_some_path: &'a Cell<bool>,
}

impl PathBuilderDelegateImpl<'_> {
    /// CheckPathAfterVerificationImpl: runs on every path, valid or not, and rejects one by adding an error.
    fn check_path_after_verification_impl(&mut self, path: &mut CertPathBuilderResultPath) {
        debug_assert!(
            !path.certs.is_empty(),
            "the path builder checks only paths with certificates"
        );
        PathBuilderDelegateDataImpl::create(path, self.trust_store);

        // CT is checked only on a path ending in a certificate anchor.
        let mut cert_for_ct_verify = None;
        if path.trust_anchor.mtc_anchor().is_none() {
            let intermediates = path.certs.get(1).map(|c| c.cert_buffer().clone());
            let cert = X509Certificate::create_from_buffer(
                path.certs[0].cert_buffer().clone(),
                intermediates.into_iter().collect(),
            )
            .expect("the target is the input X509Certificate's leaf, which parsed as one");
            let mut scts = Vec::new();
            self.ct_verifier.verify(
                &cert,
                self.sct_list_from_tls_extension,
                self.current_time,
                &mut scts,
            );
            PathBuilderDelegateDataImpl::get_mut(path).scts = scts;
            cert_for_ct_verify = Some(cert);
        }

        self.check_extra_constraints(&path.certs, &mut path.errors);
        self.check_chrome_root_constraints(path);

        // A chain already invalid gets no revocation check: it needs the right issuer, and expired
        // certificates may have no revocation status to find.
        if !path.is_valid() {
            return;
        }

        if self.verification_type == VerificationType::Ev && !self.conforms_to_ev_policy(path) {
            path.errors
                .get_errors_for_cert(0)
                .add_error(&PATH_LACKS_EV_POLICY);
            return;
        }

        let is_issued_by_known_root =
            PathBuilderDelegateDataImpl::get_mut(path).is_issued_by_known_root;
        let policy = self.choose_revocation_policy(is_issued_by_known_root);

        match check_chain_revocation_using_crl_set(
            self.crl_set,
            &path.certs,
            self.system_time,
            &mut path.errors,
        ) {
            CrlSetResult::Revoked => return,
            CrlSetResult::Good | CrlSetResult::Unknown => {}
        }

        if path.trust_anchor.mtc_anchor().is_some() {
            // MTCs use neither the revocation checks below nor CT; their cosigner policy is checked by
            // is_cosignature_verification_result_acceptable.
            self.check_mtc_revocation_and_policy(path, is_issued_by_known_root);
            return;
        }

        if policy.check_revocation {
            self.checked_revocation_for_some_path.set(true);
        }
        let mut stapled_ocsp_verify_result = OcspVerifyResult::default();
        check_validated_chain_revocation(
            &path.certs,
            &policy,
            self.stapled_leaf_ocsp_response,
            self.current_time,
            self,
            &mut path.errors,
            &mut stapled_ocsp_verify_result,
        );
        PathBuilderDelegateDataImpl::get_mut(path).stapled_ocsp_verify_result =
            stapled_ocsp_verify_result;

        let cert_for_ct_verify =
            cert_for_ct_verify.expect("a certificate anchor's path made cert_for_ct_verify above");
        self.check_certificate_transparency(path, &cert_for_ct_verify);
    }

    /// CheckMTCRevocationAndPolicy: the SignerSet's lifetime cap, log number bounds and revoked serial ranges
    /// for a leaf under an MTC anchor.
    fn check_mtc_revocation_and_policy(
        &mut self,
        path: &mut CertPathBuilderResultPath,
        is_issued_by_known_root: bool,
    ) {
        let mtc_anchor = path
            .trust_anchor
            .mtc_anchor()
            .expect("the caller saw an MTC anchor")
            .clone();
        let Some(mtc_anchor_data) = self.trust_store.get_mtc_anchor_data(mtc_anchor.ca_id()) else {
            return;
        };
        let leaf = path.certs[0].clone();

        if let Some(max_cert_lifetime) = mtc_anchor_data.signer_config.max_cert_lifetime {
            let (Some(not_before), Some(not_after)) = (
                generalized_time_to_time(&leaf.tbs().validity_not_before),
                generalized_time_to_time(&leaf.tbs().validity_not_after),
            ) else {
                // Verification has already refused validity times outside base::Time.
                path.errors
                    .get_errors_for_cert(0)
                    .add_error(&cert_errors::INTERNAL_ERROR);
                return;
            };
            if not_after - not_before > max_cert_lifetime {
                path.errors
                    .get_errors_for_cert(0)
                    .add_error(&CERT_VALIDITY_TOO_LONG);
                return;
            }
        }

        // BoringSSL verified this MTC, so its serial is a valid INTEGER.
        let serial = parse_uint64(leaf.tbs().serial_number)
            .expect("a verified MTC's serial number fits 64 bits");
        let log_number = (serial >> 48) as u16;
        let revoked = i32::from(log_number) < mtc_anchor_data.signer_config.min_log_number
            || (is_issued_by_known_root && log_number > CQRP_MAX_MTC_LOG_NUMBER)
            || mtc_anchor_data
                .revoked_serials
                .range((
                    std::ops::Bound::Excluded(serial),
                    std::ops::Bound::Unbounded,
                ))
                .next()
                .is_some_and(|(_, &start)| serial >= start);
        if revoked {
            path.errors
                .get_errors_for_cert(0)
                .add_error(&cert_errors::CERTIFICATE_REVOKED);
        }
    }

    /// CheckCertificateTransparency: the policy's compliance from the verified SCTs, and whether this host
    /// requires it.
    fn check_certificate_transparency(
        &mut self,
        path: &mut CertPathBuilderResultPath,
        cert_for_ct_verify: &X509Certificate,
    ) {
        if !self.ct_policy_enforcer.is_ct_enabled() {
            return;
        }
        let verified_scts: SctList = PathBuilderDelegateDataImpl::get_mut(path)
            .scts
            .iter()
            .filter(|s| s.status == SctVerifyStatus::Ok)
            .map(|s| s.sct.clone())
            .collect();
        let ct_policy_compliance = self.ct_policy_enforcer.check_compliance(
            cert_for_ct_verify,
            &verified_scts,
            self.current_time,
        );

        let delegate_data = PathBuilderDelegateDataImpl::get_mut(path);
        let is_issued_by_known_root = delegate_data.is_issued_by_known_root;
        let ct_requirement_status = check_ct_requirements(
            self.require_ct_delegate,
            self.hostname,
            is_issued_by_known_root,
            &delegate_data.public_key_hashes,
            cert_for_ct_verify,
            ct_policy_compliance,
        );
        delegate_data.ct_policy_compliance = ct_policy_compliance;
        delegate_data.ct_requirement_status = ct_requirement_status;

        match ct_requirement_status {
            CtRequirementsStatus::RequirementsNotMet => {
                path.errors
                    .get_errors_for_cert(0)
                    .add_error(&CT_REQUIREMENTS_NOT_MET);
            }
            CtRequirementsStatus::RequirementsMet => {}
            CtRequirementsStatus::RequirementOverridden
            | CtRequirementsStatus::RequirementOverriddenAppliesAcrossNames
            | CtRequirementsStatus::NotRequired => {
                // Signed Exchanges require CT of every chain to a known root, overrides included.
                if self.flags & VERIFY_SXG_CT_REQUIREMENTS != 0 && is_issued_by_known_root {
                    path.errors
                        .get_errors_for_cert(0)
                        .add_error(&CT_REQUIREMENTS_NOT_MET);
                }
            }
        }
    }

    /// ValidScts: the SCTs that verified and whose log was not disqualified by `current_time`.
    fn valid_scts(&self, scts: &SignedCertificateTimestampAndStatusList) -> SctList {
        scts.iter()
            .filter(|s| s.status == SctVerifyStatus::Ok)
            .filter(|s| {
                self.ct_policy_enforcer
                    .get_log_disqualification_time(&s.sct.log_id)
                    .is_none_or(|disqualified| self.current_time < disqualified)
            })
            .map(|s| s.sct.clone())
            .collect()
    }

    /// CheckPathSatisfiesChromeRootConstraint: whether `path` satisfies one constraint set of its anchor.
    fn check_path_satisfies_chrome_root_constraint(
        &self,
        path: &mut CertPathBuilderResultPath,
        constraint: &ChromeRootCertConstraints,
    ) -> bool {
        let not_before = path.certs[0].tbs().validity_not_before;
        if let Some(starts_not_after) = constraint.validity_starts_not_after {
            match encode_time_as_generalized_time(starts_not_after) {
                Some(t) if not_before <= t => {}
                _ => return false,
            }
        }
        if let Some(starts_after) = constraint.validity_starts_after {
            match encode_time_as_generalized_time(starts_after) {
                Some(t) if not_before > t => {}
                _ => return false,
            }
        }

        // SCT constraints apply only while the log list is up to date.
        if self.ct_policy_enforcer.is_ct_enabled()
            && self
                .ct_policy_enforcer
                .is_log_data_timely(self.current_time)
        {
            let valid_scts = self.valid_scts(&PathBuilderDelegateDataImpl::get_mut(path).scts);
            if constraint
                .sct_not_after
                .is_some_and(|not_after| !valid_scts.iter().any(|sct| sct.timestamp <= not_after))
            {
                return false;
            }
            if constraint.sct_all_after.is_some_and(|all_after| {
                valid_scts.is_empty() || valid_scts.iter().any(|sct| sct.timestamp <= all_after)
            }) {
                return false;
            }
        }

        if !constraint.permitted_dns_names.is_empty() {
            let permitted_names = GeneralNames {
                dns_names: constraint
                    .permitted_dns_names
                    .iter()
                    .map(String::as_str)
                    .collect(),
                present_name_types: GENERAL_NAME_DNS_NAME,
                ..Default::default()
            };
            let nc = NameConstraints::create_from_permitted_subtrees(permitted_names);
            let leaf_cert = &path.certs[0];
            let mut name_constraint_errors = CertErrors::new();
            nc.is_permitted_cert(
                leaf_cert.normalized_subject(),
                leaf_cert.subject_alt_names(),
                &mut name_constraint_errors,
            );
            if name_constraint_errors.contains_any_error_with_severity(Severity::High) {
                return false;
            }
        }

        let version = version_info::get_version();
        if constraint
            .min_version
            .as_ref()
            .is_some_and(|min| version < *min)
            || constraint
                .max_version_exclusive
                .as_ref()
                .is_some_and(|max| version >= *max)
        {
            return false;
        }

        // index_not_after and index_after bound the MTC leaf's serial number.
        if path.trust_anchor.mtc_anchor().is_some()
            && (constraint.index_not_after.is_some() || constraint.index_after.is_some())
        {
            let Some(serial) = parse_uint64(path.certs[0].tbs().serial_number) else {
                return false;
            };
            if constraint
                .index_not_after
                .is_some_and(|bound| serial > bound)
                || constraint.index_after.is_some_and(|bound| serial <= bound)
            {
                return false;
            }
        }
        true
    }

    /// CheckChromeRootConstraints: a path to a constrained Chrome Root Store anchor must satisfy one of its
    /// constraint sets. An anchor trusted outside the Chrome Root Store is not constrained.
    fn check_chrome_root_constraints(&self, path: &mut CertPathBuilderResultPath) {
        let root = path
            .certs
            .last()
            .expect("a checked path has certificates")
            .clone();
        if self
            .trust_store
            .is_non_chrome_root_store_trust_anchor(&root)
        {
            return;
        }
        let constraints = self.trust_store.get_chrome_root_constraints(path);
        if constraints.is_empty() {
            return;
        }
        let mut found_valid_constraint = false;
        for constraint in &constraints {
            found_valid_constraint |=
                self.check_path_satisfies_chrome_root_constraint(path, constraint);
        }
        if !found_valid_constraint {
            path.errors
                .get_other_errors()
                .add_error(&CHROME_ROOT_CONSTRAINTS_FAILED);
        }
    }

    /// CheckExtraConstraints: the name constraints given beside an additional anchor, applied to the leaf
    /// when the path ends in that anchor.
    fn check_extra_constraints(&self, certs: &ParsedCertificateList, errors: &mut CertPathErrors) {
        let root_cert = certs.last().expect("a checked path has certificates");
        let Some(cert_with_constraints) = self
            .additional_constraints
            .iter()
            .find(|c| c.certificate.der_cert() == root_cert.der_cert())
        else {
            return;
        };
        if cert_with_constraints.permitted_dns_names.is_empty()
            && cert_with_constraints.permitted_cidrs.is_empty()
        {
            return;
        }
        let mut permitted_names = GeneralNames::default();
        if !cert_with_constraints.permitted_dns_names.is_empty() {
            permitted_names.dns_names = cert_with_constraints
                .permitted_dns_names
                .iter()
                .map(String::as_str)
                .collect();
            permitted_names.present_name_types |= GENERAL_NAME_DNS_NAME;
        }
        if !cert_with_constraints.permitted_cidrs.is_empty() {
            permitted_names.ip_address_ranges = cert_with_constraints
                .permitted_cidrs
                .iter()
                .map(|cidr| (cidr.ip.as_slice(), cidr.mask.as_slice()))
                .collect();
            permitted_names.present_name_types |= GENERAL_NAME_IP_ADDRESS;
        }
        let nc = NameConstraints::create_from_permitted_subtrees(permitted_names);
        let leaf_cert = &certs[0];
        nc.is_permitted_cert(
            leaf_cert.normalized_subject(),
            leaf_cert.subject_alt_names(),
            errors.get_errors_for_cert(0),
        );
    }

    /// ChooseRevocationPolicy: from the flags and whether the chain's root is a known root.
    fn choose_revocation_policy(&self, is_known_root: bool) -> RevocationPolicy {
        if self.flags & VERIFY_DISABLE_NETWORK_FETCHES != 0 {
            return no_revocation_checking();
        }
        // Hard-fail checking for a chain to a root that is not a known root, when the flag asks.
        if self.flags & VERIFY_REV_CHECKING_REQUIRED_LOCAL_ANCHORS != 0 && !is_known_root {
            return RevocationPolicy {
                check_revocation: true,
                networking_allowed: true,
                crl_allowed: true,
                allow_missing_info: false,
                allow_unable_to_check: false,
                enforce_baseline_requirements: false,
            };
        }
        if self.flags & VERIFY_REV_CHECKING_ENABLED != 0 {
            // Known roots' chains must have OCSP (Baseline Requirements), and CRLs can be large.
            return RevocationPolicy {
                check_revocation: true,
                networking_allowed: true,
                crl_allowed: !is_known_root,
                allow_missing_info: true,
                allow_unable_to_check: true,
                enforce_baseline_requirements: is_known_root,
            };
        }
        no_revocation_checking()
    }

    /// ConformsToEVPolicy: the path's trusted root has one of the policies the path is valid for as an EV
    /// policy. The EV attempt asked for every candidate EV policy.
    fn conforms_to_ev_policy(&self, path: &CertPathBuilderResultPath) -> bool {
        let Some(root) = path.get_trusted_cert() else {
            return false;
        };
        let root_fingerprint = sha256(root.der_cert());
        path.user_constrained_policy_set
            .iter()
            .any(|oid| self.ev_metadata.has_ev_policy_oid(&root_fingerprint, oid))
    }
}

impl VerifyCertificateChainDelegate for PathBuilderDelegateImpl<'_> {
    fn is_signature_algorithm_acceptable(
        &mut self,
        signature_algorithm: SignatureAlgorithm,
        errors: &mut CertErrors,
    ) -> bool {
        self.simple
            .is_signature_algorithm_acceptable(signature_algorithm, errors)
    }

    fn is_public_key_acceptable(
        &mut self,
        public_key: &PublicKey,
        errors: &mut CertErrors,
    ) -> bool {
        self.simple.is_public_key_acceptable(public_key, errors)
    }

    fn get_verify_cache(&mut self) -> Option<&mut dyn SignatureVerifyCache> {
        self.simple.get_verify_cache()
    }

    fn accept_pre_certificates(&mut self) -> bool {
        self.simple.accept_pre_certificates()
    }

    fn get_mtc_cosigner(&mut self, cosigner_id: &[u8]) -> Option<MtcCosigner> {
        self.trust_store
            .system_trust_store
            .borrow()
            .get_mtc_mirror_key(cosigner_id)
    }

    /// The cosigner policy applies to publicly trusted MTCs only; a private PKI needs only the CA's signature.
    fn is_cosignature_verification_result_acceptable(
        &mut self,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: Vec<Vec<u8>>,
    ) -> bool {
        if !self.trust_store.is_known_mtc_anchor(mtc_anchor) {
            return true;
        }
        self.trust_store
            .system_trust_store
            .borrow()
            .is_mtc_cosigner_policy_satisfied(
                &self.target,
                self.current_time,
                mtc_anchor,
                &valid_additional_cosigners,
            )
    }

    fn is_debug_log_enabled(&mut self) -> bool {
        false
    }

    fn debug_log(&mut self, _msg: &str) {}
}

impl CertPathBuilderDelegate for PathBuilderDelegateImpl<'_> {
    fn check_path_after_verification(
        &mut self,
        _path_builder: &CertPathBuilder<'_>,
        path: &mut CertPathBuilderResultPath,
    ) {
        self.check_path_after_verification_impl(path);
    }

    /// Named residual. Not covered: kMaxVerificationTime, Chrome's 60 s wall-clock deadline over every
    /// attempt (with kPerAttemptMinVerificationTimeLimit's 5 s per attempt), which stops building with
    /// kDeadlineExceeded; the stack reads no clock, and the iteration limit's count bounds building the same
    /// way on every host. Next diff: design §5's differential rows read whether a chain reaches the deadline
    /// in Chrome. Absence shows as a chain Chrome abandons at the deadline being searched on to the limit.
    fn is_deadline_expired(&mut self) -> bool {
        false
    }
}

/// MapPathBuilderErrorsToCertStatus: sets the bits of `cert_status` for the errors of one path. A path with a
/// high-severity error none of the rows names gets CERT_STATUS_INVALID, since cert_status's error bits are what
/// says verification failed.
pub fn map_path_builder_errors_to_cert_status(
    errors: &CertPathErrors,
    cert_status: &mut CertStatus,
) {
    if !errors.contains_high_severity_errors() {
        return;
    }
    let rows: [(&[&'static CertErrorId], CertStatus); 9] = [
        (&[&cert_errors::CERTIFICATE_REVOKED], CERT_STATUS_REVOKED),
        (
            &[&cert_errors::NO_REVOCATION_MECHANISM],
            CERT_STATUS_NO_REVOCATION_MECHANISM,
        ),
        (
            &[&cert_errors::UNABLE_TO_CHECK_REVOCATION],
            CERT_STATUS_UNABLE_TO_CHECK_REVOCATION,
        ),
        (
            &[&cert_errors::UNACCEPTABLE_PUBLIC_KEY],
            CERT_STATUS_WEAK_KEY,
        ),
        (
            &[
                &cert_errors::VALIDITY_FAILED_NOT_AFTER,
                &cert_errors::VALIDITY_FAILED_NOT_BEFORE,
            ],
            CERT_STATUS_DATE_INVALID,
        ),
        (&[&CERT_VALIDITY_TOO_LONG], CERT_STATUS_VALIDITY_TOO_LONG),
        (
            &[
                &cert_errors::DISTRUSTED_BY_TRUST_STORE,
                &cert_errors::VERIFY_SIGNED_DATA_FAILED,
                &cert_errors::NO_ISSUERS_FOUND,
                &cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER,
                &cert_errors::DEADLINE_EXCEEDED,
                &cert_errors::ITERATION_LIMIT_EXCEEDED,
                &CHROME_ROOT_CONSTRAINTS_FAILED,
            ],
            CERT_STATUS_AUTHORITY_INVALID,
        ),
        // Chromium maps both MTC errors to AUTHORITY_INVALID until it adds their own statuses.
        (
            &[
                &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED,
                &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
            ],
            CERT_STATUS_AUTHORITY_INVALID,
        ),
        (
            &[&CT_REQUIREMENTS_NOT_MET],
            CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED,
        ),
    ];
    for (ids, bit) in rows {
        if ids.iter().any(|id| errors.contains_error(id)) {
            *cert_status |= bit;
        }
    }
    if !is_cert_status_error(*cert_status) {
        *cert_status |= CERT_STATUS_INVALID;
    }
}

/// CreateVerifiedCertChain: `target_cert`'s leaf with the rest of `path` as its intermediates.
fn create_verified_cert_chain(
    target_cert: &X509Certificate,
    path: &CertPathBuilderResultPath,
) -> Arc<X509Certificate> {
    target_cert.clone_with_different_intermediates(
        path.certs[1..]
            .iter()
            .map(|cert| cert.cert_buffer().clone())
            .collect(),
    )
}

/// BuildPathAttempt: one path building attempt. Verification retries as DV after EV, and with the system time
/// after a network-time attempt that failed on time.
#[derive(Clone, Copy, Debug)]
struct BuildPathAttempt {
    verification_type: VerificationType,
    use_system_time: bool,
}

/// CanTryAgainWithSystemTime: whether the system time might verify where the network time failed.
fn can_try_again_with_system_time(result: &CertPathBuilderResult) -> bool {
    [
        &cert_errors::VALIDITY_FAILED_NOT_AFTER,
        &cert_errors::VALIDITY_FAILED_NOT_BEFORE,
        &cert_errors::CERTIFICATE_REVOKED,
        &cert_errors::UNABLE_TO_CHECK_REVOCATION,
    ]
    .into_iter()
    .any(|id| result.any_path_contains_error(id))
}

/// CertVerifyProcBuiltin: the verifier, configured once. Its CRLSet is the one CertVerifyProc holds.
pub struct CertVerifyProcBuiltin {
    crl_set: CrlSet,
    ct_verifier: Box<dyn CtVerifier>,
    ct_policy_enforcer: Rc<dyn CtPolicyEnforcer>,
    require_ct_delegate: Option<Rc<dyn RequireCtDelegate>>,
    system_trust_store: RefCell<Box<dyn SystemTrustStore>>,
    additional_constraints: Vec<CertificateWithConstraints>,
    additional_trust_store: RefCell<TrustStoreInMemory>,
    /// EVRootCAMetadata::GetInstance's metadata.
    ev_metadata: EvRootCaMetadata,
}

impl CertVerifyProcBuiltin {
    /// CreateCertVerifyProcBuiltin. A certificate given in several of `instance_params`' lists keeps the
    /// first of: distrusted SPKI, anchor with constraints given outside it and in it, anchor with constraints
    /// in it, anchor without, unspecified.
    pub fn new(
        crl_set: CrlSet,
        ct_verifier: Box<dyn CtVerifier>,
        ct_policy_enforcer: Rc<dyn CtPolicyEnforcer>,
        system_trust_store: Box<dyn SystemTrustStore>,
        instance_params: &InstanceParams,
        ev_metadata: EvRootCaMetadata,
    ) -> Self {
        let mut additional_trust_store = TrustStoreInMemory::new();
        let mut additional_constraints = Vec::new();
        for spki in &instance_params.additional_distrusted_spkis {
            additional_trust_store.add_distrusted_certificate_by_spki(spki.clone());
        }
        let anchor_trust_enforcement = CertificateTrust::for_trust_anchor()
            .with_enforce_anchor_constraints(true)
            .with_enforce_anchor_expiry(true);
        for cert_with_constraints in &instance_params.additional_trust_anchors_with_constraints {
            additional_trust_store.add_certificate(
                cert_with_constraints.certificate.clone(),
                anchor_trust_enforcement,
            );
            additional_constraints.push(cert_with_constraints.clone());
        }
        let leaf_trust = CertificateTrust::for_trusted_leaf();
        let anchor_leaf_trust = CertificateTrust::for_trust_anchor_or_leaf()
            .with_enforce_anchor_constraints(true)
            .with_enforce_anchor_expiry(true);
        for (list, trust) in [
            (&instance_params.additional_trust_leafs, leaf_trust),
            (
                &instance_params.additional_trust_anchors_and_leafs,
                anchor_leaf_trust,
            ),
        ] {
            for cert_with_possible_constraints in list {
                let cert = &cert_with_possible_constraints.certificate;
                if additional_trust_store.contains(cert) {
                    continue;
                }
                if !cert_with_possible_constraints
                    .permitted_dns_names
                    .is_empty()
                    || !cert_with_possible_constraints.permitted_cidrs.is_empty()
                {
                    additional_constraints.push(cert_with_possible_constraints.clone());
                }
                additional_trust_store.add_certificate(cert.clone(), trust);
            }
        }
        for cert in &instance_params.additional_trust_anchors_with_enforced_constraints {
            if !additional_trust_store.contains(cert) {
                additional_trust_store.add_certificate(cert.clone(), anchor_trust_enforcement);
            }
        }
        // TrustStoreInMemory expects no duplicates, and an anchor added with enforced constraints keeps them.
        for cert in &instance_params.additional_trust_anchors {
            if !additional_trust_store.contains(cert) {
                additional_trust_store.add_trust_anchor(cert.clone());
            }
        }
        // An untrusted copy of an anchor already added would make it not an anchor.
        for cert in &instance_params.additional_untrusted_authorities {
            if !additional_trust_store.contains(cert) {
                additional_trust_store.add_certificate_with_unspecified_trust(cert.clone());
            }
        }
        Self {
            crl_set,
            ct_verifier,
            ct_policy_enforcer,
            require_ct_delegate: instance_params.require_ct_delegate.clone(),
            system_trust_store: RefCell::new(system_trust_store),
            additional_constraints,
            additional_trust_store: RefCell::new(additional_trust_store),
            ev_metadata,
        }
    }

    /// TryBuildPath: one attempt. The EV attempt asks for the target's EV policies, the DV attempt for
    /// anyPolicy; issuers come from the trust store and the intermediates the server sent.
    #[allow(clippy::too_many_arguments)]
    fn try_build_path(
        &self,
        target: &Arc<ParsedCertificate>,
        intermediates: &mut CertIssuerSourceStatic,
        hostname: &str,
        trust_store: &CertVerifyProcTrustStore<'_>,
        verification_time: Time,
        system_time: Time,
        verification_type: VerificationType,
        flags: VerifyFlags,
        ocsp_response: &[u8],
        sct_list: &[u8],
        checked_revocation: &Cell<bool>,
    ) -> CertPathBuilderResult {
        let der_verification_time = encode_time_as_generalized_time(verification_time)
            .expect("VerifyInternal encoded this time before attempting");
        let user_initial_policy_set: BTreeSet<Vec<u8>> = match verification_type {
            VerificationType::Ev => get_ev_policy_oids(&self.ev_metadata, target),
            VerificationType::Dv => BTreeSet::from([ANY_POLICY_OID.to_vec()]),
        };
        let user_initial_policy_set: BTreeSet<&[u8]> =
            user_initial_policy_set.iter().map(Vec::as_slice).collect();
        let delegate = PathBuilderDelegateImpl {
            simple: SimplePathBuilderDelegate::new(
                MIN_RSA_MODULUS_LENGTH_BITS,
                DigestPolicy::Strong,
            ),
            target: target.clone(),
            hostname,
            crl_set: &self.crl_set,
            ct_verifier: &*self.ct_verifier,
            ct_policy_enforcer: &*self.ct_policy_enforcer,
            require_ct_delegate: self.require_ct_delegate.as_deref(),
            verification_type,
            flags,
            trust_store,
            additional_constraints: &self.additional_constraints,
            stapled_leaf_ocsp_response: ocsp_response,
            sct_list_from_tls_extension: sct_list,
            ev_metadata: &self.ev_metadata,
            current_time: verification_time,
            system_time,
            checked_revocation_for_some_path: checked_revocation,
        };
        let [mut additional, mut system] = trust_store.stores();
        let mut collection = TrustStoreCollection::new();
        collection.add_trust_store(&mut additional);
        collection.add_trust_store(&mut system);
        let mut path_builder = CertPathBuilder::new(
            target.clone(),
            Box::new(collection),
            Box::new(delegate),
            der_verification_time,
            KeyPurpose::ServerAuth,
            InitialExplicitPolicy::False,
            &user_initial_policy_set,
            InitialPolicyMappingInhibit::False,
            InitialAnyPolicyInhibit::False,
        );
        path_builder.add_cert_issuer_source(Box::new(intermediates));
        // kVerifyQWACs: the EU Trusted List's certificates are issuers to try, though not anchors here.
        path_builder.add_cert_issuer_source(Box::new(BorrowedTrustStore {
            store: trust_store.system_trust_store,
            project: |s| s.eutl_trust_store(),
        }));
        path_builder.set_iteration_limit(PATH_BUILDER_ITERATION_LIMIT);
        match path_builder.run() {
            Poll::Ready(result) => result,
            Poll::Pending => unreachable!("no issuer source added here waits on a fetch"),
        }
    }
}

impl CertVerifyProc for CertVerifyProcBuiltin {
    fn crl_set(&self) -> &CrlSet {
        &self.crl_set
    }

    /// VerifyInternal: with a network time, attempts use it first and the system time only after one fails on
    /// time.
    fn verify_internal(
        &self,
        input_cert: &X509Certificate,
        hostname: &str,
        ocsp_response: &[u8],
        sct_list: &[u8],
        flags: VerifyFlags,
        now: Time,
        network_time: Option<Time>,
        verify_result: &mut CertVerifyResult,
    ) -> NetError {
        if encode_time_as_generalized_time(now).is_none() {
            // No error code fits a clock outside GeneralizedTime.
            verify_result.cert_status |= CERT_STATUS_AUTHORITY_INVALID;
            return ERR_CERT_AUTHORITY_INVALID;
        }
        // A network time GeneralizedTime cannot hold falls back to the system time.
        let network_time = network_time.filter(|t| encode_time_as_generalized_time(*t).is_some());

        let Some(target) = ParsedCertificate::create(
            input_cert.cert_buffer().clone(),
            &default_parse_certificate_options(),
            &mut CertErrors::new(),
        ) else {
            verify_result.cert_status |= CERT_STATUS_INVALID;
            return ERR_CERT_INVALID;
        };

        // AddIntermediatesToIssuerSource: the intermediates that parse.
        let mut intermediates = CertIssuerSourceStatic::new();
        for intermediate in input_cert.intermediate_buffers() {
            if let Some(cert) = ParsedCertificate::create(
                intermediate.clone(),
                &default_parse_certificate_options(),
                &mut CertErrors::new(),
            ) {
                intermediates.add_cert(cert);
            }
        }

        let trust_store = CertVerifyProcTrustStore {
            system_trust_store: &self.system_trust_store,
            additional_trust_store: &self.additional_trust_store,
        };

        // Whether online revocation checking ran for any path built, not only the one returned.
        let checked_revocation_for_some_path = Cell::new(false);

        // Attempts run in order until one finds a valid path; EV is tried first when the leaf could be EV.
        let mut attempts = Vec::new();
        if is_ev_candidate(&self.ev_metadata, &target) {
            attempts.push(BuildPathAttempt {
                verification_type: VerificationType::Ev,
                use_system_time: network_time.is_none(),
            });
        }
        attempts.push(BuildPathAttempt {
            verification_type: VerificationType::Dv,
            use_system_time: network_time.is_none(),
        });

        let mut result = CertPathBuilderResult::default();
        let mut cur_attempt = BuildPathAttempt {
            verification_type: VerificationType::Dv,
            use_system_time: true,
        };
        let mut cur_attempt_index = 0;
        while cur_attempt_index < attempts.len() {
            cur_attempt = attempts[cur_attempt_index];
            cur_attempt_index += 1;
            let verification_time = match (cur_attempt.use_system_time, network_time) {
                (true, _) => now,
                (false, Some(t)) => t,
                (false, None) => {
                    unreachable!("a network-time attempt is made only with a network time")
                }
            };
            result = self.try_build_path(
                &target,
                &mut intermediates,
                hostname,
                &trust_store,
                verification_time,
                now,
                cur_attempt.verification_type,
                flags,
                ocsp_response,
                sct_list,
                &checked_revocation_for_some_path,
            );
            if result.has_valid_path() || result.exceeded_deadline {
                break;
            }
            if !cur_attempt.use_system_time && can_try_again_with_system_time(&result) {
                attempts.push(BuildPathAttempt {
                    use_system_time: true,
                    ..cur_attempt
                });
            }
        }

        assign_verify_result(
            input_cert,
            hostname,
            result.get_best_path_possibly_invalid(),
            cur_attempt.verification_type,
            checked_revocation_for_some_path.get(),
            &trust_store,
            verify_result,
        )
    }
}

/// AssignVerifyResult: fills `verify_result` from the best path, valid or not, and answers its net error.
fn assign_verify_result(
    input_cert: &X509Certificate,
    hostname: &str,
    best_path_possibly_invalid: Option<&CertPathBuilderResultPath>,
    verification_type: VerificationType,
    checked_revocation_for_some_path: bool,
    trust_store: &CertVerifyProcTrustStore<'_>,
    verify_result: &mut CertVerifyResult,
) -> NetError {
    let Some(partial_path) = best_path_possibly_invalid else {
        verify_result.cert_status |= CERT_STATUS_AUTHORITY_INVALID;
        return ERR_CERT_AUTHORITY_INVALID;
    };

    let path_is_valid = partial_path.is_valid();

    match PathBuilderDelegateDataImpl::get(partial_path) {
        Some(delegate_data) => {
            verify_result.ocsp_result = delegate_data.stapled_ocsp_verify_result;
            verify_result.scts = delegate_data.scts.clone();
            verify_result.policy_compliance = delegate_data.ct_policy_compliance;
            verify_result.ct_requirement_status = delegate_data.ct_requirement_status;
            verify_result.public_key_hashes = delegate_data.public_key_hashes.clone();
            verify_result.is_issued_by_known_root = delegate_data.is_issued_by_known_root;
        }
        None => {
            verify_result.public_key_hashes = calculate_public_key_hashes(partial_path);
            verify_result.is_issued_by_known_root =
                trust_store.is_path_issued_by_known_root(partial_path);
        }
    }

    if partial_path.get_trusted_cert().is_some() {
        // crs_root_id is set only where the Chrome Root Store is in use (a non-zero version). Without an id,
        // the root is privately trusted, or a known root the store has no id for.
        let system_trust_store = trust_store.system_trust_store.borrow();
        if system_trust_store.chrome_root_store_version() != 0 {
            verify_result.crs_root_id = Some(
                system_trust_store
                    .get_crs_root_id_for_cert(partial_path)
                    .unwrap_or(if verify_result.is_issued_by_known_root {
                        CRS_ROOT_ID_UNKNOWN_ID
                    } else {
                        CRS_ROOT_ID_PRIVATELY_TRUSTED_ROOT
                    }),
            );
        }
    }

    if path_is_valid && verification_type == VerificationType::Ev {
        verify_result.cert_status |= CERT_STATUS_IS_EV;
    }
    if checked_revocation_for_some_path {
        verify_result.cert_status |= CERT_STATUS_REV_CHECKING_ENABLED;
    }
    verify_result.verified_cert = Some(create_verified_cert_chain(input_cert, partial_path));

    map_path_builder_errors_to_cert_status(&partial_path.errors, &mut verify_result.cert_status);
    assert!(
        path_is_valid || is_cert_status_error(verify_result.cert_status),
        "an invalid path maps to an error status; cert_status {:#x}",
        verify_result.cert_status
    );

    if is_cert_status_error(verify_result.cert_status) {
        if is_self_signed_cert_on_local_network(input_cert, hostname) {
            verify_result.cert_status |= CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK;
        }
        return map_cert_status_to_net_error(verify_result.cert_status);
    }
    OK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_for(ids: &[&'static CertErrorId]) -> CertStatus {
        let mut errors = CertPathErrors::new();
        for id in ids {
            errors.get_errors_for_cert(0).add_error(id);
        }
        let mut cert_status = 0;
        map_path_builder_errors_to_cert_status(&errors, &mut cert_status);
        cert_status
    }

    /// Each error the mapping names gives its bit, and only it.
    #[test]
    fn each_row() {
        let rows: &[(&'static CertErrorId, CertStatus)] = &[
            (&cert_errors::CERTIFICATE_REVOKED, CERT_STATUS_REVOKED),
            (
                &cert_errors::NO_REVOCATION_MECHANISM,
                CERT_STATUS_NO_REVOCATION_MECHANISM,
            ),
            (
                &cert_errors::UNABLE_TO_CHECK_REVOCATION,
                CERT_STATUS_UNABLE_TO_CHECK_REVOCATION,
            ),
            (&cert_errors::UNACCEPTABLE_PUBLIC_KEY, CERT_STATUS_WEAK_KEY),
            (
                &cert_errors::VALIDITY_FAILED_NOT_AFTER,
                CERT_STATUS_DATE_INVALID,
            ),
            (
                &cert_errors::VALIDITY_FAILED_NOT_BEFORE,
                CERT_STATUS_DATE_INVALID,
            ),
            (&CERT_VALIDITY_TOO_LONG, CERT_STATUS_VALIDITY_TOO_LONG),
            (
                &cert_errors::DISTRUSTED_BY_TRUST_STORE,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::VERIFY_SIGNED_DATA_FAILED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::NO_ISSUERS_FOUND,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::DEADLINE_EXCEEDED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::ITERATION_LIMIT_EXCEEDED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &CHROME_ROOT_CONSTRAINTS_FAILED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &CT_REQUIREMENTS_NOT_MET,
                CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED,
            ),
        ];
        for &(id, bit) in rows {
            assert_eq!(status_for(&[id]), bit, "{}", id.to_debug_string());
        }
    }

    /// Several errors set several bits; an error the mapping does not name gives INVALID, but only when no
    /// named one set an error bit.
    #[test]
    fn combinations_and_the_general_error() {
        assert_eq!(
            status_for(&[
                &cert_errors::CERTIFICATE_REVOKED,
                &cert_errors::VALIDITY_FAILED_NOT_AFTER
            ]),
            CERT_STATUS_REVOKED | CERT_STATUS_DATE_INVALID
        );
        assert_eq!(
            status_for(&[&cert_errors::INTERNAL_ERROR]),
            CERT_STATUS_INVALID
        );
        assert_eq!(
            status_for(&[&cert_errors::INTERNAL_ERROR, &cert_errors::NO_ISSUERS_FOUND]),
            CERT_STATUS_AUTHORITY_INVALID
        );
    }

    /// A path with only warnings sets nothing, and bits already set are kept.
    #[test]
    fn warnings_and_existing_bits() {
        let mut errors = CertPathErrors::new();
        errors
            .get_errors_for_cert(0)
            .add_warning(&cert_errors::CERTIFICATE_REVOKED);
        let mut cert_status = CERT_STATUS_IS_EV;
        map_path_builder_errors_to_cert_status(&errors, &mut cert_status);
        assert_eq!(cert_status, CERT_STATUS_IS_EV);
        errors
            .get_other_errors()
            .add_error(&cert_errors::NO_ISSUERS_FOUND);
        map_path_builder_errors_to_cert_status(&errors, &mut cert_status);
        assert_eq!(
            cert_status,
            CERT_STATUS_IS_EV | CERT_STATUS_AUTHORITY_INVALID
        );
    }
}

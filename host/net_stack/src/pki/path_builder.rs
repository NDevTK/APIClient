//! CertPathBuilder (BoringSSL pki/path_builder.cc): builds candidate paths from a target certificate to a trust
//! anchor, depth first with backtracking over the issuers its sources offer, verifies each with
//! verify_certificate_chain, and keeps every attempt with the best one marked.
//!
//! The builder owns its trust store, delegate and issuer sources, boxed with the lifetime the caller chooses:
//! owned values, so that a suspended verification is one value holding every certificate it has seen, or
//! `&mut` borrows, through the forwarding impls, when the caller reads them afterwards. Where BoringSSL blocks
//! in an issuer request (AIA), run answers Pending and resumes from the same request on its next call, without
//! counting that step again.
//!
//! The iteration limit is a count of issuer lookups, identical on every host. BoringSSL's delegate deadline
//! (IsDeadlineExpired) is kept as the delegate's to answer; this module reads no clock.

use std::any::Any;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::task::Poll;

use super::cert_error_id::CertErrorId;
use super::cert_errors::{CertErrors, CertPathErrors};
use super::cert_issuer_source::{CertIssuerSource, CertIssuerSourceRequest, GetNextResult};
use super::common_cert_errors as cert_errors;
use super::parse_name::{convert_to_rfc2253, parse_name};
use super::parse_values::GeneralizedTime;
use super::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use super::string_util::hex_encode;
use super::trust_store::{
    CertificateTrust, CertificateTrustType, MtcAnchor, TrustAnchor, TrustStore,
};
use super::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
    VerifyCertificateChainDelegate, verify_certificate_chain, verify_certificate_is_self_signed,
};
use super::verify_error::{StatusCode, VerifyError};
use super::verify_signed_data::SignatureVerifyCache;
use crate::crypto::fipsmodule::sha::sha256::sha256;

/// FingerPrintParsedCertificate: the hex SHA-256 of the certificate's DER.
fn finger_print_parsed_certificate(cert: &ParsedCertificate) -> String {
    hex_encode(&sha256(cert.der_cert()))
}

/// CertDebugString: the fingerprint and the subject in RFC 2253 form, or "???".
fn cert_debug_string(cert: &ParsedCertificate) -> String {
    let subject_str = parse_name(cert.tbs().subject_tlv)
        .and_then(|subject| convert_to_rfc2253(&subject))
        .unwrap_or_else(|| "???".to_string());
    format!("{} {subject_str}", finger_print_parsed_certificate(cert))
}

fn path_debug_string(certs: &ParsedCertificateList) -> String {
    certs
        .iter()
        .map(|cert| format!(" {}", cert_debug_string(cert)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// IssuerEntry: a candidate issuer with its trust and its priority (lower first).
#[derive(Clone)]
struct IssuerEntry {
    cert: Arc<ParsedCertificate>,
    trust: TrustAnchor,
    trust_and_key_id_match_ordering: i32,
}

/// KeyIdentifierMatch.
enum KeyIdentifierMatch {
    /// The target's authorityKeyIdentifier keyIdentifier matches the issuer's subjectKeyIdentifier.
    Match,
    /// Either side lacks the data.
    NoData,
    Mismatch,
}

fn calculate_key_identifier_match(
    target: &ParsedCertificate,
    issuer: &ParsedCertificate,
) -> KeyIdentifierMatch {
    let Some(aki) = target.authority_key_identifier() else {
        return KeyIdentifierMatch::NoData;
    };
    match (aki.key_identifier, issuer.subject_key_identifier()) {
        (Some(key_identifier), Some(ski)) if key_identifier != ski => KeyIdentifierMatch::Mismatch,
        (Some(_), Some(_)) => KeyIdentifierMatch::Match,
        _ => KeyIdentifierMatch::NoData,
    }
}

/// TrustAndKeyIdentifierMatchToOrder: trusted before unspecified before distrusted, a key ID match before no
/// data before a mismatch, except that a mismatched trust anchor ranks behind any unspecified issuer that does
/// not mismatch.
fn trust_and_key_identifier_match_to_order(
    target: &ParsedCertificate,
    issuer: &ParsedCertificate,
    issuer_trust: &CertificateTrust,
) -> i32 {
    use KeyIdentifierMatch::*;
    let key_id_match = calculate_key_identifier_match(target, issuer);
    match issuer_trust.r#type {
        CertificateTrustType::TrustedAnchor | CertificateTrustType::TrustedAnchorOrLeaf => {
            match key_id_match {
                Match => 0,
                NoData => 1,
                Mismatch => 4,
            }
        }
        CertificateTrustType::Unspecified | CertificateTrustType::TrustedLeaf => match key_id_match
        {
            Match => 2,
            NoData => 3,
            Mismatch => 5,
        },
        CertificateTrustType::Distrusted => match key_id_match {
            Match => 6,
            NoData => 7,
            Mismatch => 8,
        },
    }
}

/// CertIssuersIter: the candidate issuers of one certificate, from the sources' synchronous answers, the trust
/// store's MTC anchor, then the asynchronous requests in the order they were made.
struct CertIssuersIter {
    cert: Arc<ParsedCertificate>,
    /// Added to as results arrive; entries before cur_issuer were returned and keep their order.
    issuers: Vec<IssuerEntry>,
    cur_issuer: usize,
    /// Issuers the loop checker skipped.
    skipped_issuer_count: usize,
    issuers_needs_sort: bool,
    /// The DER of every certificate in `issuers`, so a duplicate is added once; different encodings of the same
    /// certificate are kept, to be tried in different candidate paths.
    present_issuers: HashSet<Arc<[u8]>>,
    did_initial_query: bool,
    did_async_issuer_query: bool,
    cur_async_request: usize,
    /// None once exhausted; dropping a request cancels it.
    pending_async_requests: Vec<Option<Box<dyn CertIssuerSourceRequest>>>,
}

impl CertIssuersIter {
    fn new(cert: Arc<ParsedCertificate>) -> Self {
        Self {
            cert,
            issuers: Vec::new(),
            cur_issuer: 0,
            skipped_issuer_count: 0,
            issuers_needs_sort: false,
            present_issuers: HashSet::new(),
            did_initial_query: false,
            did_async_issuer_query: false,
            cur_async_request: 0,
            pending_async_requests: Vec::new(),
        }
    }

    /// GetNextIssuer: the next candidate, None once every source is exhausted, or Pending while the request
    /// being read waits on a fetch.
    fn get_next_issuer(
        &mut self,
        trust_store: &mut dyn TrustStore,
        sources: &mut [Box<dyn CertIssuerSource + '_>],
    ) -> Poll<Option<IssuerEntry>> {
        if !self.did_initial_query {
            self.did_initial_query = true;
            let mut new_issuers = ParsedCertificateList::new();
            trust_store.sync_get_issuers_of(&self.cert, &mut new_issuers);
            self.add_issuers(new_issuers, trust_store);
            for source in sources.iter_mut() {
                let mut new_issuers = ParsedCertificateList::new();
                source.sync_get_issuers_of(&self.cert, &mut new_issuers);
                self.add_issuers(new_issuers, trust_store);
            }
            self.maybe_add_mtc_issuer(trust_store);
        }

        // Without issuers, wait on the asynchronous requests in the order they were made.
        if !self.has_current_issuer() {
            if !self.did_async_issuer_query {
                self.do_async_issuer_query(trust_store, sources);
            }
            while !self.has_current_issuer()
                && self.cur_async_request < self.pending_async_requests.len()
            {
                let mut new_issuers = ParsedCertificateList::new();
                let request = self.pending_async_requests[self.cur_async_request]
                    .as_mut()
                    .expect("requests before cur_async_request alone are exhausted");
                if request.get_next(&mut new_issuers) == GetNextResult::Pending {
                    return Poll::Pending;
                }
                if new_issuers.is_empty() {
                    self.pending_async_requests[self.cur_async_request] = None;
                    self.cur_async_request += 1;
                } else {
                    self.add_issuers(new_issuers, trust_store);
                }
            }
        }

        if self.has_current_issuer() {
            self.sort_remaining_issuers();
            let entry = self.issuers[self.cur_issuer].clone();
            self.cur_issuer += 1;
            return Poll::Ready(Some(entry));
        }
        Poll::Ready(None)
    }

    fn had_non_skipped_issuers(&self) -> bool {
        self.issuers.len() > self.skipped_issuer_count
    }

    fn add_issuers(
        &mut self,
        new_issuers: ParsedCertificateList,
        trust_store: &mut dyn TrustStore,
    ) {
        for issuer in new_issuers {
            if !self.present_issuers.insert(issuer.cert_buffer().clone()) {
                continue;
            }
            let trust = TrustAnchor::new(trust_store.get_trust(&issuer));
            let trust_and_key_id_match_ordering =
                trust_and_key_identifier_match_to_order(&self.cert, &issuer, &trust.cert_trust());
            self.issuers.push(IssuerEntry {
                cert: issuer,
                trust,
                trust_and_key_id_match_ordering,
            });
            self.issuers_needs_sort = true;
        }
    }

    /// MaybeAddMTCIssuer: the trust store's MTC anchor for the certificate, as its synthetic certificate, ranked
    /// as a trusted key ID match.
    fn maybe_add_mtc_issuer(&mut self, trust_store: &mut dyn TrustStore) {
        let Some(mtc_trust_anchor) = trust_store.get_trusted_mtc_issuer_of(&self.cert) else {
            return;
        };
        let trust_anchor_cert = mtc_trust_anchor
            .as_cert()
            .expect("a trust store holds only valid MTC anchors, which have a certificate")
            .clone();
        self.present_issuers
            .insert(trust_anchor_cert.cert_buffer().clone());
        let trust = TrustAnchor::with_mtc_anchor(mtc_trust_anchor.cert_trust(), mtc_trust_anchor);
        self.issuers.push(IssuerEntry {
            cert: trust_anchor_cert,
            trust,
            trust_and_key_id_match_ordering: 0,
        });
        self.issuers_needs_sort = true;
    }

    fn do_async_issuer_query(
        &mut self,
        trust_store: &mut dyn TrustStore,
        sources: &mut [Box<dyn CertIssuerSource + '_>],
    ) {
        assert!(!self.did_async_issuer_query);
        self.did_async_issuer_query = true;
        self.cur_async_request = 0;
        let trust_store_request = trust_store.async_get_issuers_of(&self.cert);
        debug_assert!(
            trust_store_request.is_none(),
            "a TrustStore never answers asynchronously; BoringSSL makes its AsyncGetIssuersOf final"
        );
        for source in sources.iter_mut() {
            if let Some(request) = source.async_get_issuers_of(&self.cert) {
                self.pending_async_requests.push(Some(request));
            }
        }
    }

    fn has_current_issuer(&self) -> bool {
        self.cur_issuer < self.issuers.len()
    }

    /// SortRemainingIssuers: from cur_issuer on, a stable sort by priority, then self-issued first, then the
    /// later notBefore and the later notAfter first.
    fn sort_remaining_issuers(&mut self) {
        if !self.issuers_needs_sort {
            return;
        }
        let is_self_issued =
            |e: &IssuerEntry| e.cert.normalized_subject() == e.cert.normalized_issuer();
        self.issuers[self.cur_issuer..].sort_by(|issuer1, issuer2| {
            let validity = |e: &IssuerEntry| -> (GeneralizedTime, GeneralizedTime) {
                let tbs = e.cert.tbs();
                (tbs.validity_not_before, tbs.validity_not_after)
            };
            (
                issuer1.trust_and_key_id_match_ordering,
                is_self_issued(issuer2),
                validity(issuer2),
            )
                .cmp(&(
                    issuer2.trust_and_key_id_match_ordering,
                    is_self_issued(issuer1),
                    validity(issuer1),
                ))
        });
        self.issuers_needs_sort = false;
    }
}

/// CertIssuerIterPath: the path being explored, refusing a certificate already in it by subject,
/// subjectAltName and SPKI (RFC 5280 §6.1 forbids repeats; RFC 4158 §2.4.2 recommends this key).
#[derive(Default)]
struct CertIssuerIterPath {
    cur_path: Vec<CertIssuersIter>,
    present_certs: BTreeSet<(Vec<u8>, Vec<u8>, Vec<u8>)>,
}

impl CertIssuerIterPath {
    /// GetKey: the subjectAltName part is empty when the certificate has none.
    fn get_key(cert: &ParsedCertificate) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        (
            cert.normalized_subject().to_vec(),
            cert.subject_alt_names_extension()
                .map_or(Vec::new(), |e| e.value.to_vec()),
            cert.tbs().spki_tlv.to_vec(),
        )
    }

    fn is_present(&self, cert: &ParsedCertificate) -> bool {
        self.present_certs.contains(&Self::get_key(cert))
    }

    fn append(&mut self, cert_issuers_iter: CertIssuersIter) {
        let added = self
            .present_certs
            .insert(Self::get_key(&cert_issuers_iter.cert));
        assert!(
            added,
            "a certificate is appended only when it is not present"
        );
        self.cur_path.push(cert_issuers_iter);
    }

    fn pop(&mut self) {
        let back = self.cur_path.pop().expect("pop on a non-empty path");
        let erased = self.present_certs.remove(&Self::get_key(&back.cert));
        assert!(erased, "every certificate on the path has its key");
    }

    fn copy_path(&self, out_path: &mut ParsedCertificateList) {
        out_path.clear();
        out_path.extend(self.cur_path.iter().map(|node| node.cert.clone()));
    }

    fn is_empty(&self) -> bool {
        self.cur_path.is_empty()
    }

    fn back(&mut self) -> &mut CertIssuersIter {
        self.cur_path.last_mut().expect("back of a non-empty path")
    }

    fn len(&self) -> usize {
        self.cur_path.len()
    }

    fn path_debug_string(&self) -> String {
        self.cur_path
            .iter()
            .map(|node| format!(" {}", cert_debug_string(&node.cert)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// CertPathIter: generates candidate paths from the target, using the trust store and the issuer sources.
struct CertPathIter {
    /// The next candidate issuer, until the step that uses it.
    next_issuer: Option<IssuerEntry>,
    cur_path: CertIssuerIterPath,
    /// Set when get_next_issuer answered Pending: the next call resumes there, its iteration already counted.
    pending_in_get_next_issuer: bool,
}

/// GetNextPath's outputs, which run gives a fresh CertPathBuilderResultPath.
struct PathOut<'o> {
    certs: &'o mut ParsedCertificateList,
    last_cert_trust: &'o mut TrustAnchor,
    errors: &'o mut CertPathErrors,
}

/// GetNextPath's limits and counter, the builder's own.
struct PathLimits<'l> {
    iteration_count: &'l mut u32,
    max_iteration_count: u32,
    max_path_building_depth: u32,
}

impl CertPathIter {
    /// The target is the first candidate, with its trust from the store.
    fn new(cert: Arc<ParsedCertificate>, trust_store: &mut dyn TrustStore) -> Self {
        let trust = TrustAnchor::new(trust_store.get_trust(&cert));
        Self {
            next_issuer: Some(IssuerEntry {
                cert,
                trust,
                trust_and_key_id_match_ordering: 0,
            }),
            cur_path: CertIssuerIterPath::default(),
            pending_in_get_next_issuer: false,
        }
    }

    /// GetNextPath: Ready(true) with a candidate path in `out`, unverified, or a partial one with an error,
    /// after which it may be called again to backtrack; Ready(false) when every path is exhausted, or with the
    /// current path when a limit or the deadline was reached; Pending while an issuer request waits.
    fn get_next_path(
        &mut self,
        trust_store: &mut dyn TrustStore,
        sources: &mut [Box<dyn CertIssuerSource + '_>],
        delegate: &mut dyn CertPathBuilderDelegate,
        out: PathOut<'_>,
        limits: PathLimits<'_>,
    ) -> Poll<bool> {
        out.certs.clear();
        *out.last_cert_trust = TrustAnchor::default();
        loop {
            let resuming = std::mem::take(&mut self.pending_in_get_next_issuer);
            debug_assert!(
                !resuming || (self.next_issuer.is_none() && !self.cur_path.is_empty()),
                "a request is pending only inside the current path's issuer lookup"
            );
            if !resuming {
                if delegate.is_deadline_expired() {
                    if self.cur_path.is_empty() {
                        // Expired before the first lookup: the target alone.
                        if let Some(next_issuer) = &self.next_issuer {
                            out.certs.push(next_issuer.cert.clone());
                        }
                    } else {
                        self.cur_path.copy_path(out.certs);
                    }
                    out.errors
                        .get_other_errors()
                        .add_error(&cert_errors::DEADLINE_EXCEEDED);
                    return Poll::Ready(false);
                }

                // At the depth limit, backtrack.
                if limits.max_path_building_depth > 0
                    && self.cur_path.len() >= limits.max_path_building_depth as usize
                {
                    self.cur_path.copy_path(out.certs);
                    out.errors
                        .get_other_errors()
                        .add_error(&cert_errors::DEPTH_LIMIT_EXCEEDED);
                    if delegate.is_debug_log_enabled() {
                        delegate.debug_log(&format!(
                            "CertPathIter reached depth limit. Returning partial path and backtracking:\n{}",
                            path_debug_string(out.certs)
                        ));
                    }
                    self.cur_path.pop();
                    return Poll::Ready(true);
                }
            }

            if self.next_issuer.is_none() {
                if !resuming {
                    if self.cur_path.is_empty() {
                        if delegate.is_debug_log_enabled() {
                            delegate.debug_log("CertPathIter exhausted all paths...");
                        }
                        return Poll::Ready(false);
                    }
                    *limits.iteration_count += 1;
                    if limits.max_iteration_count > 0
                        && *limits.iteration_count > limits.max_iteration_count
                    {
                        self.cur_path.copy_path(out.certs);
                        out.errors
                            .get_other_errors()
                            .add_error(&cert_errors::ITERATION_LIMIT_EXCEEDED);
                        return Poll::Ready(false);
                    }
                }

                match self.cur_path.back().get_next_issuer(trust_store, sources) {
                    Poll::Pending => {
                        self.pending_in_get_next_issuer = true;
                        return Poll::Pending;
                    }
                    Poll::Ready(next_issuer) => self.next_issuer = next_issuer,
                }
                if self.next_issuer.is_none() {
                    if !self.cur_path.back().had_non_skipped_issuers() {
                        // The end of a path without an anchor: return the partial path, then backtrack.
                        self.cur_path.copy_path(out.certs);
                        out.errors
                            .get_errors_for_cert(out.certs.len() - 1)
                            .add_error(&cert_errors::NO_ISSUERS_FOUND);
                        if delegate.is_debug_log_enabled() {
                            delegate.debug_log(&format!(
                                "CertPathIter returning partial path and backtracking:\n{}",
                                path_debug_string(out.certs)
                            ));
                        }
                        self.cur_path.pop();
                        return Poll::Ready(true);
                    }
                    // No more issuers here: go back up to the previous certificate's.
                    if delegate.is_debug_log_enabled() {
                        delegate.debug_log("CertPathIter backtracking...");
                    }
                    self.cur_path.pop();
                    continue;
                }
            }

            let next_issuer = self
                .next_issuer
                .as_mut()
                .expect("set by the lookup above or by the previous step");

            // Trust in the wrong place for its type: a leaf trusted only as an anchor, or a non-leaf trusted only
            // as a leaf, is taken as unspecified, which may still find a path.
            match next_issuer.trust.cert_trust().r#type {
                CertificateTrustType::TrustedAnchor if self.cur_path.is_empty() => {
                    if delegate.is_debug_log_enabled() {
                        delegate.debug_log("Leaf is a trust anchor, considering as UNSPECIFIED");
                    }
                    next_issuer
                        .trust
                        .override_cert_trust(CertificateTrust::for_unspecified());
                }
                CertificateTrustType::TrustedLeaf if !self.cur_path.is_empty() => {
                    if delegate.is_debug_log_enabled() {
                        delegate.debug_log("Issuer is a trust leaf, considering as UNSPECIFIED");
                    }
                    next_issuer
                        .trust
                        .override_cert_trust(CertificateTrust::for_unspecified());
                }
                CertificateTrustType::TrustedAnchor
                | CertificateTrustType::TrustedLeaf
                | CertificateTrustType::Distrusted
                | CertificateTrustType::Unspecified
                | CertificateTrustType::TrustedAnchorOrLeaf => {}
            }

            // A trusted leaf with require_leaf_selfsigned that is not self-signed is taken as unspecified.
            match next_issuer.trust.cert_trust().r#type {
                CertificateTrustType::TrustedLeaf | CertificateTrustType::TrustedAnchorOrLeaf => {
                    if self.cur_path.is_empty()
                        && next_issuer.trust.cert_trust().require_leaf_selfsigned
                        && !verify_certificate_is_self_signed(
                            &next_issuer.cert,
                            delegate.get_verify_cache(),
                            None,
                        )
                    {
                        if delegate.is_debug_log_enabled() {
                            delegate.debug_log(
                                "Leaf is trusted with require_leaf_selfsigned but is not self-signed, \
                                 considering as UNSPECIFIED",
                            );
                        }
                        next_issuer
                            .trust
                            .override_cert_trust(CertificateTrust::for_unspecified());
                    }
                }
                CertificateTrustType::TrustedAnchor
                | CertificateTrustType::Distrusted
                | CertificateTrustType::Unspecified => {}
            }

            match next_issuer.trust.cert_trust().r#type {
                // A known trust level, trusted or distrusted, ends the path.
                CertificateTrustType::Distrusted
                | CertificateTrustType::TrustedAnchor
                | CertificateTrustType::TrustedAnchorOrLeaf
                | CertificateTrustType::TrustedLeaf => {
                    let next_issuer = self.next_issuer.take().expect("matched above");
                    self.cur_path.copy_path(out.certs);
                    out.certs.push(next_issuer.cert);
                    if delegate.is_debug_log_enabled() {
                        delegate.debug_log(&format!(
                            "CertPathIter returning path:\n{}",
                            path_debug_string(out.certs)
                        ));
                    }
                    *out.last_cert_trust = next_issuer.trust;
                    return Poll::Ready(true);
                }
                CertificateTrustType::Unspecified => {
                    let next_issuer = self.next_issuer.take().expect("matched above");
                    // Skip a certificate already in the chain.
                    if self.cur_path.is_present(&next_issuer.cert) {
                        self.cur_path.back().skipped_issuer_count += 1;
                        if delegate.is_debug_log_enabled() {
                            delegate.debug_log(&format!(
                                "CertPathIter skipping dupe cert: {}",
                                cert_debug_string(&next_issuer.cert)
                            ));
                        }
                        continue;
                    }
                    self.cur_path.append(CertIssuersIter::new(next_issuer.cert));
                    if delegate.is_debug_log_enabled() {
                        delegate.debug_log(&format!(
                            "CertPathIter cur_path_ =\n{}",
                            self.cur_path.path_debug_string()
                        ));
                    }
                    // Continue descending the tree.
                    continue;
                }
            }
        }
    }
}

/// CertPathBuilderResultPath: one candidate path, valid or not.
#[derive(Default)]
pub struct CertPathBuilderResultPath {
    /// The target first; certs[i] was issued by certs[i + 1]; the last may or may not be trusted.
    pub certs: ParsedCertificateList,
    /// trust_anchor's trust, which BoringSSL deprecates this field for.
    pub last_cert_trust: CertificateTrust,
    pub trust_anchor: TrustAnchor,
    /// The policies the path is valid for, of those the caller asked for.
    pub user_constrained_policy_set: BTreeSet<Vec<u8>>,
    /// The delegate's own data for the path.
    pub delegate_data: Option<Box<dyn Any>>,
    /// Use is_valid for validity, not these alone.
    pub errors: CertPathErrors,
}

impl CertPathBuilderResultPath {
    /// IsValid: chains to a trusted certificate with no high-severity error.
    pub fn is_valid(&self) -> bool {
        self.get_trusted_cert().is_some() && !self.errors.contains_high_severity_errors()
    }

    /// GetTrustedCert: the last certificate when its trust is an anchor or a leaf.
    pub fn get_trusted_cert(&self) -> Option<&Arc<ParsedCertificate>> {
        let last = self.certs.last()?;
        match self.last_cert_trust.r#type {
            CertificateTrustType::TrustedAnchor
            | CertificateTrustType::TrustedAnchorOrLeaf
            | CertificateTrustType::TrustedLeaf => Some(last),
            CertificateTrustType::Unspecified | CertificateTrustType::Distrusted => None,
        }
    }

    /// GetVerifyError: internal errors first, then the limits, then the single high-severity error mapped
    /// to its status at the depth it is first seen; several give PATH_MULTIPLE_ERRORS.
    pub fn get_verify_error(&self) -> VerifyError {
        let diagnostic = self.errors.to_debug_string(&self.certs);
        if !self.errors.contains_high_severity_errors() {
            return if self.get_trusted_cert().is_some() {
                VerifyError::new(StatusCode::PathVerified, 0, diagnostic)
            } else {
                VerifyError::new(StatusCode::VerificationFailure, -1, diagnostic)
            };
        }
        let contains = |id: &'static CertErrorId| self.errors.contains_error(id);
        if contains(&cert_errors::INTERNAL_ERROR) || contains(&cert_errors::CHAIN_IS_EMPTY) {
            return VerifyError::new(StatusCode::VerificationFailure, -1, diagnostic);
        }
        if contains(&cert_errors::DEADLINE_EXCEEDED) {
            return VerifyError::new(StatusCode::PathDeadlineExceeded, -1, diagnostic);
        }
        if contains(&cert_errors::ITERATION_LIMIT_EXCEEDED) {
            return VerifyError::new(StatusCode::PathIterationCountExceeded, -1, diagnostic);
        }
        if contains(&cert_errors::DEPTH_LIMIT_EXCEEDED) {
            return VerifyError::new(StatusCode::PathDepthLimitReached, -1, diagnostic);
        }
        let Some((single_error, depth)) = self.errors.find_single_high_severity_error() else {
            return VerifyError::new(StatusCode::PathMultipleErrors, -1, diagnostic);
        };
        let depth = depth.map_or(-1, |d| d as isize);
        let is = |ids: &[&'static CertErrorId]| ids.contains(&single_error);
        let code = if is(&[&cert_errors::VALIDITY_FAILED_NOT_AFTER]) {
            StatusCode::CertificateExpired
        } else if is(&[&cert_errors::VALIDITY_FAILED_NOT_BEFORE]) {
            StatusCode::CertificateNotYetValid
        } else if is(&[
            &cert_errors::DISTRUSTED_BY_TRUST_STORE,
            &cert_errors::CERT_IS_NOT_TRUST_ANCHOR,
            &cert_errors::MAX_PATH_LENGTH_VIOLATED,
            &cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER,
            &cert_errors::NO_ISSUERS_FOUND,
        ]) {
            StatusCode::PathNotFound
        } else if is(&[
            &cert_errors::VERIFY_SIGNED_DATA_FAILED,
            &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED,
            &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
        ]) {
            StatusCode::CertificateInvalidSignature
        } else if is(&[&cert_errors::UNACCEPTABLE_SIGNATURE_ALGORITHM]) {
            StatusCode::CertificateUnsupportedSignatureAlgorithm
        } else if is(&[&cert_errors::UNACCEPTABLE_PUBLIC_KEY]) {
            StatusCode::CertificateUnsupportedKey
        } else if is(&[
            &cert_errors::EKU_LACKS_SERVER_AUTH,
            &cert_errors::EKU_LACKS_SERVER_AUTH_BUT_HAS_ANY_EKU,
            &cert_errors::EKU_LACKS_CLIENT_AUTH,
            &cert_errors::EKU_LACKS_CLIENT_AUTH_BUT_HAS_ANY_EKU,
            &cert_errors::EKU_LACKS_CLIENT_AUTH_OR_SERVER_AUTH,
        ]) {
            StatusCode::CertificateNoMatchingEku
        } else if is(&[&cert_errors::CERTIFICATE_REVOKED]) {
            StatusCode::CertificateRevoked
        } else if is(&[&cert_errors::NO_REVOCATION_MECHANISM]) {
            StatusCode::CertificateNoRevocationMechanism
        } else if is(&[&cert_errors::UNABLE_TO_CHECK_REVOCATION]) {
            StatusCode::CertificateUnableToCheckRevocation
        } else if depth < 0 {
            // Any other high-severity error: per certificate, or not specific to one.
            StatusCode::VerificationFailure
        } else {
            StatusCode::CertificateInvalid
        };
        VerifyError::new(code, depth, diagnostic)
    }
}

/// CertPathBuilderDelegate: the policy for verification and path building.
pub trait CertPathBuilderDelegate: VerifyCertificateChainDelegate {
    /// CheckPathAfterVerification: called on each candidate, verified or partial, which may already carry
    /// errors; the delegate rejects it by adding a high-severity error.
    fn check_path_after_verification(
        &mut self,
        path_builder: &CertPathBuilder<'_>,
        path: &mut CertPathBuilderResultPath,
    );

    /// IsDeadlineExpired: asked between candidate paths; true stops building with kDeadlineExceeded.
    fn is_deadline_expired(&mut self) -> bool;
}

/// CertPathBuilder::Result: every path attempted, the best of them, and why the search stopped.
#[derive(Default)]
pub struct CertPathBuilderResult {
    pub paths: Vec<CertPathBuilderResultPath>,
    /// An index into `paths`, which must be checked for emptiness first. A valid path is better than an
    /// invalid one; nothing else is promised.
    pub best_result_index: usize,
    pub iteration_count: u32,
    pub max_depth_seen: u32,
    pub exceeded_iteration_limit: bool,
    pub exceeded_deadline: bool,
}

impl CertPathBuilderResult {
    pub fn has_valid_path(&self) -> bool {
        self.get_best_valid_path().is_some()
    }

    pub fn any_path_contains_error(&self, error_id: &'static CertErrorId) -> bool {
        self.paths
            .iter()
            .any(|path| path.errors.contains_error(error_id))
    }

    /// GetBestPathVerifyError: the best valid path's, else the limits' (reported even beside other errors),
    /// else the best path's.
    pub fn get_best_path_verify_error(&self) -> VerifyError {
        if let Some(path) = self.get_best_valid_path() {
            return path.get_verify_error();
        }
        if self.exceeded_iteration_limit {
            return VerifyError::new(
                StatusCode::PathIterationCountExceeded,
                -1,
                "Iteration count exceeded, could not find a trusted path.".to_string(),
            );
        }
        if self.exceeded_deadline {
            return VerifyError::new(
                StatusCode::PathDeadlineExceeded,
                -1,
                "Deadline exceeded. Could not find a trusted path.".to_string(),
            );
        }
        if self.any_path_contains_error(&cert_errors::DEPTH_LIMIT_EXCEEDED) {
            return VerifyError::new(
                StatusCode::PathDepthLimitReached,
                -1,
                "Depth limit reached. Could not find a trusted path.".to_string(),
            );
        }
        if self.paths.is_empty() {
            return VerifyError::new(
                StatusCode::VerificationFailure,
                -1,
                "No paths in path builder result.".to_string(),
            );
        }
        self.paths[self.best_result_index].get_verify_error()
    }

    pub fn get_best_valid_path(&self) -> Option<&CertPathBuilderResultPath> {
        self.get_best_path_possibly_invalid()
            .filter(|path| path.is_valid())
    }

    pub fn get_best_path_possibly_invalid(&self) -> Option<&CertPathBuilderResultPath> {
        assert!(
            (self.paths.is_empty() && self.best_result_index == 0)
                || self.best_result_index < self.paths.len(),
            "best_result_index {} indexes {} paths",
            self.best_result_index,
            self.paths.len()
        );
        self.paths.get(self.best_result_index)
    }
}

/// CertPathBuilder: one verification of one target. Not meant to be shared across verifications.
pub struct CertPathBuilder<'a> {
    out_result: CertPathBuilderResult,
    cert_path_iter: CertPathIter,
    trust_store: Box<dyn TrustStore + 'a>,
    /// Taken out only while check_path_after_verification borrows the builder.
    delegate: Option<Box<dyn CertPathBuilderDelegate + 'a>>,
    cert_issuer_sources: Vec<Box<dyn CertIssuerSource + 'a>>,
    time: GeneralizedTime,
    key_purpose: KeyPurpose,
    initial_explicit_policy: InitialExplicitPolicy,
    user_initial_policy_set: BTreeSet<Vec<u8>>,
    initial_policy_mapping_inhibit: InitialPolicyMappingInhibit,
    initial_any_policy_inhibit: InitialAnyPolicyInhibit,
    max_iteration_count: u32,
    max_path_building_depth: u32,
    valid_path_limit: usize,
    valid_path_count: usize,
    /// Run's local in BoringSSL; kept here so a resumed run counts on from where it suspended.
    iteration_count: u32,
    /// Set by the first run; issuer sources are added only before it.
    started: bool,
    finished: bool,
}

impl<'a> CertPathBuilder<'a> {
    /// A builder looking for a path from `cert` to an anchor of `trust_store`, valid at `time`; the remaining
    /// parameters are verify_certificate_chain's. The trust store is also the first issuer source.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cert: Arc<ParsedCertificate>,
        mut trust_store: Box<dyn TrustStore + 'a>,
        delegate: Box<dyn CertPathBuilderDelegate + 'a>,
        time: GeneralizedTime,
        key_purpose: KeyPurpose,
        initial_explicit_policy: InitialExplicitPolicy,
        user_initial_policy_set: &BTreeSet<&[u8]>,
        initial_policy_mapping_inhibit: InitialPolicyMappingInhibit,
        initial_any_policy_inhibit: InitialAnyPolicyInhibit,
    ) -> Self {
        let cert_path_iter = CertPathIter::new(cert, &mut *trust_store);
        Self {
            out_result: CertPathBuilderResult::default(),
            cert_path_iter,
            trust_store,
            delegate: Some(delegate),
            cert_issuer_sources: Vec::new(),
            time,
            key_purpose,
            initial_explicit_policy,
            user_initial_policy_set: user_initial_policy_set.iter().map(|p| p.to_vec()).collect(),
            initial_policy_mapping_inhibit,
            initial_any_policy_inhibit,
            max_iteration_count: 20,
            max_path_building_depth: 0,
            valid_path_limit: 1,
            valid_path_count: 0,
            iteration_count: 0,
            started: false,
            finished: false,
        }
    }

    /// AddCertIssuerSource: a source of intermediates, asked after those added before it. Without any, the
    /// target verifies only if it is an anchor or an anchor signed it directly.
    pub fn add_cert_issuer_source(&mut self, cert_issuer_source: Box<dyn CertIssuerSource + 'a>) {
        assert!(!self.started, "issuer sources are added before run");
        self.cert_issuer_sources.push(cert_issuer_source);
    }

    /// SetIterationLimit: the number of issuer lookups over all paths; 0 disables it.
    pub fn set_iteration_limit(&mut self, limit: u32) {
        self.max_iteration_count = limit;
    }

    /// SetDepthLimit: the most certificates on a path from the target; 0, the default, disables it.
    pub fn set_depth_limit(&mut self, limit: u32) {
        self.max_path_building_depth = limit;
    }

    /// SetValidPathLimit: stop after `limit` valid paths; 0 explores every path. The default is 1.
    pub fn set_valid_path_limit(&mut self, limit: usize) {
        self.valid_path_limit = limit;
    }

    pub fn set_explore_all_paths(&mut self, explore_all_paths: bool) {
        self.valid_path_limit = if explore_all_paths { 0 } else { 1 };
    }

    /// Run: verifies the target, Ready with the result, or Pending while an issuer request waits on a fetch,
    /// after which it is called again to resume. Ready is answered once.
    pub fn run(&mut self) -> Poll<CertPathBuilderResult> {
        assert!(!self.finished, "Run must not be called after it answered");
        self.started = true;
        loop {
            let mut result_path = CertPathBuilderResultPath::default();
            let mut delegate = self
                .delegate
                .take()
                .expect("the delegate is back after each call");
            let next = self.cert_path_iter.get_next_path(
                &mut *self.trust_store,
                &mut self.cert_issuer_sources,
                &mut *delegate,
                PathOut {
                    certs: &mut result_path.certs,
                    last_cert_trust: &mut result_path.trust_anchor,
                    errors: &mut result_path.errors,
                },
                PathLimits {
                    iteration_count: &mut self.iteration_count,
                    max_iteration_count: self.max_iteration_count,
                    max_path_building_depth: self.max_path_building_depth,
                },
            );
            let more = match next {
                Poll::Pending => {
                    self.delegate = Some(delegate);
                    return Poll::Pending;
                }
                Poll::Ready(more) => more,
            };
            result_path.last_cert_trust = result_path.trust_anchor.cert_trust();
            if !more {
                // No more paths, or a limit was reached.
                if result_path
                    .errors
                    .contains_error(&cert_errors::ITERATION_LIMIT_EXCEEDED)
                {
                    self.out_result.exceeded_iteration_limit = true;
                }
                if result_path
                    .errors
                    .contains_error(&cert_errors::DEADLINE_EXCEEDED)
                {
                    self.out_result.exceeded_deadline = true;
                }
                if !result_path.certs.is_empty() {
                    // BoringSSL's own fallback for a partial path that reached here without an error.
                    if !result_path.errors.contains_high_severity_errors() {
                        result_path
                            .errors
                            .get_other_errors()
                            .add_error(&cert_errors::INTERNAL_ERROR);
                    }
                    // The delegate sees partial paths too, as it does those below.
                    delegate.check_path_after_verification(self, &mut result_path);
                    self.add_result_path(result_path);
                }
                self.delegate = Some(delegate);
                self.out_result.iteration_count = self.iteration_count;
                self.finished = true;
                return Poll::Ready(std::mem::take(&mut self.out_result));
            }

            if result_path.last_cert_trust.has_unspecified_trust() {
                // A partial path is not verified; it carries its error.
                if !result_path.errors.contains_high_severity_errors() {
                    result_path
                        .errors
                        .get_other_errors()
                        .add_error(&cert_errors::INTERNAL_ERROR);
                }
            } else {
                self.verify_result_path(&mut result_path, &mut *delegate);
            }

            delegate.check_path_after_verification(self, &mut result_path);
            self.delegate = Some(delegate);
            let path_is_good = result_path.is_valid();
            self.add_result_path(result_path);
            if path_is_good {
                self.valid_path_count += 1;
                if self.valid_path_limit > 0 && self.valid_path_count == self.valid_path_limit {
                    self.out_result.iteration_count = self.iteration_count;
                    self.finished = true;
                    return Poll::Ready(std::mem::take(&mut self.out_result));
                }
            }
        }
    }

    /// The whole chain through verify_certificate_chain, its policy set copied out of the borrowed form.
    fn verify_result_path(
        &self,
        result_path: &mut CertPathBuilderResultPath,
        delegate: &mut dyn CertPathBuilderDelegate,
    ) {
        let user_initial_policy_set: BTreeSet<&[u8]> = self
            .user_initial_policy_set
            .iter()
            .map(Vec::as_slice)
            .collect();
        let mut user_constrained_policy_set = BTreeSet::new();
        verify_certificate_chain(
            &result_path.certs,
            &result_path.trust_anchor,
            delegate,
            &self.time,
            self.key_purpose,
            self.initial_explicit_policy,
            &user_initial_policy_set,
            self.initial_policy_mapping_inhibit,
            self.initial_any_policy_inhibit,
            Some(&mut user_constrained_policy_set),
            &mut result_path.errors,
        );
        result_path.user_constrained_policy_set = user_constrained_policy_set
            .into_iter()
            .map(<[u8]>::to_vec)
            .collect();
    }

    /// AddResultPath: a path becomes the best when it is valid, or when it ends in a known trust and the
    /// previous best did not; once a valid path is best it stays.
    fn add_result_path(&mut self, result_path: CertPathBuilderResultPath) {
        if !self.out_result.has_valid_path() {
            let old_best_unspecified = self
                .out_result
                .get_best_path_possibly_invalid()
                .is_some_and(|old| old.last_cert_trust.has_unspecified_trust());
            if result_path.is_valid()
                || (!result_path.last_cert_trust.has_unspecified_trust() && old_best_unspecified)
            {
                self.out_result.best_result_index = self.out_result.paths.len();
            }
        }
        self.out_result.max_depth_seen = self
            .out_result
            .max_depth_seen
            .max(result_path.certs.len() as u32);
        self.out_result.paths.push(result_path);
    }
}

/// A trust store, issuer source or delegate the caller keeps and reads after the builder is done.
impl<T: CertIssuerSource + ?Sized> CertIssuerSource for &mut T {
    fn sync_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
        issuers: &mut ParsedCertificateList,
    ) {
        (**self).sync_get_issuers_of(cert, issuers);
    }

    fn async_get_issuers_of(
        &mut self,
        cert: &ParsedCertificate,
    ) -> Option<Box<dyn CertIssuerSourceRequest>> {
        (**self).async_get_issuers_of(cert)
    }
}

impl<T: TrustStore + ?Sized> TrustStore for &mut T {
    fn get_trust(&mut self, cert: &ParsedCertificate) -> CertificateTrust {
        (**self).get_trust(cert)
    }

    fn get_trusted_mtc_issuer_of(&mut self, cert: &ParsedCertificate) -> Option<Arc<MtcAnchor>> {
        (**self).get_trusted_mtc_issuer_of(cert)
    }
}

impl<T: CertPathBuilderDelegate + ?Sized> CertPathBuilderDelegate for &mut T {
    fn check_path_after_verification(
        &mut self,
        path_builder: &CertPathBuilder<'_>,
        path: &mut CertPathBuilderResultPath,
    ) {
        (**self).check_path_after_verification(path_builder, path);
    }

    fn is_deadline_expired(&mut self) -> bool {
        (**self).is_deadline_expired()
    }
}

impl<T: VerifyCertificateChainDelegate + ?Sized> VerifyCertificateChainDelegate for &mut T {
    fn is_signature_algorithm_acceptable(
        &mut self,
        signature_algorithm: super::signature_algorithm::SignatureAlgorithm,
        errors: &mut CertErrors,
    ) -> bool {
        (**self).is_signature_algorithm_acceptable(signature_algorithm, errors)
    }

    fn is_public_key_acceptable(
        &mut self,
        public_key: &super::verify_signed_data::PublicKey,
        errors: &mut CertErrors,
    ) -> bool {
        (**self).is_public_key_acceptable(public_key, errors)
    }

    fn get_verify_cache(&mut self) -> Option<&mut dyn SignatureVerifyCache> {
        (**self).get_verify_cache()
    }

    fn accept_pre_certificates(&mut self) -> bool {
        (**self).accept_pre_certificates()
    }

    fn get_mtc_cosigner(
        &mut self,
        cosigner_id: &[u8],
    ) -> Option<super::verify_certificate_chain::MtcCosigner> {
        (**self).get_mtc_cosigner(cosigner_id)
    }

    fn is_cosignature_verification_result_acceptable(
        &mut self,
        mtc_anchor: &MtcAnchor,
        valid_additional_cosigners: Vec<Vec<u8>>,
    ) -> bool {
        (**self)
            .is_cosignature_verification_result_acceptable(mtc_anchor, valid_additional_cosigners)
    }

    fn is_debug_log_enabled(&mut self) -> bool {
        (**self).is_debug_log_enabled()
    }

    fn debug_log(&mut self, msg: &str) {
        (**self).debug_log(msg);
    }
}

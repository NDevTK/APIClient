//! Chromium net/cert/crl_set.cc at 155.0.8059.84: CRLSet, Chrome's component-updated list of revoked serials,
//! blocked SPKIs and subjects limited to certain SPKIs.
//!
//! Named residual. Not covered: CRLSet::Parse, which reads the component's bytes, and BuiltinCRLSet with its
//! compiled-in SPKI block list. Next diff: Parse over the bytes the zone hands with the send (design step 7).
//! Absence shows as no CRLSet a verification outside tests can be given, so the network process has no
//! verifier to ask.

use std::collections::HashMap;

use crate::base::time::Time;
use crate::crypto::fipsmodule::sha::sha256::sha256;

/// CRLSet::Result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrlSetResult {
    /// REVOKED: the certificate is rejected.
    Revoked,
    /// UNKNOWN: the set holds no CRL for the certificate.
    Unknown,
    /// GOOD: the certificate is not listed.
    Good,
}

#[derive(Clone, Debug, Default)]
pub struct CrlSet {
    sequence: u32,
    /// Seconds since the Unix epoch after which the set is stale; 0 for none.
    not_after: u64,
    /// The SHA-256 of an issuer's SPKI to its revoked serials, each without leading zero bytes.
    crls: HashMap<Vec<u8>, Vec<Vec<u8>>>,
    /// Sorted SHA-256 hashes of SPKIs blocked wherever they appear in a chain.
    blocked_spkis: Vec<Vec<u8>>,
    /// Sorted SHA-256 hashes of SPKIs known to be used for interception by a party other than the device's owner.
    known_interception_spkis: Vec<Vec<u8>>,
    /// The SHA-256 of a DER subject Name to the SPKI hashes allowed with it.
    limited_subjects: HashMap<Vec<u8>, Vec<Vec<u8>>>,
}

impl CrlSet {
    /// CheckSPKI: whether `spki_hash`, an SPKI's SHA-256, is blocked.
    pub fn check_spki(&self, spki_hash: &[u8]) -> CrlSetResult {
        if self
            .blocked_spkis
            .binary_search_by(|h| h.as_slice().cmp(spki_hash))
            .is_ok()
        {
            return CrlSetResult::Revoked;
        }
        CrlSetResult::Good
    }

    /// CheckSubject: `encoded_subject` is a DER Name; a limited subject is revoked unless `spki_hash` is one
    /// allowed with it.
    pub fn check_subject(&self, encoded_subject: &[u8], spki_hash: &[u8]) -> CrlSetResult {
        let digest = sha256(encoded_subject);
        match self.limited_subjects.get(digest.as_slice()) {
            None => CrlSetResult::Good,
            Some(allowed) if allowed.iter().any(|j| j == spki_hash) => CrlSetResult::Good,
            Some(_) => CrlSetResult::Revoked,
        }
    }

    /// CheckSerial: `serial_number` is the DER INTEGER's contents and `issuer_spki_hash` the SHA-256 of the
    /// CRL signer's SPKI. A negative serial is UNKNOWN, as the generator refuses such certificates.
    pub fn check_serial(&self, serial_number: &[u8], issuer_spki_hash: &[u8]) -> CrlSetResult {
        let mut serial = serial_number;
        if serial.first().is_some_and(|b| b & 0x80 != 0) {
            return CrlSetResult::Unknown;
        }
        while serial.len() > 1 && serial[0] == 0x00 {
            serial = &serial[1..];
        }
        let Some(serials) = self.crls.get(issuer_spki_hash) else {
            return CrlSetResult::Unknown;
        };
        if serials.iter().any(|s| s == serial) {
            return CrlSetResult::Revoked;
        }
        CrlSetResult::Good
    }

    /// IsKnownInterceptionKey.
    pub fn is_known_interception_key(&self, spki_hash: &[u8]) -> bool {
        self.known_interception_spkis
            .binary_search_by(|h| h.as_slice().cmp(spki_hash))
            .is_ok()
    }

    /// IsExpired: whether `now`, the clock Chrome reads here, is past NotAfter.
    pub fn is_expired(&self, now: Time) -> bool {
        if self.not_after == 0 {
            return false;
        }
        now.to_time_t() > self.not_after as i64
    }

    pub fn sequence(&self) -> u32 {
        self.sequence
    }

    /// EmptyCRLSetForTesting.
    pub fn empty_crl_set_for_testing() -> Self {
        Self::for_testing(false, None, &[], "", &[])
    }

    /// ExpiredCRLSetForTesting.
    pub fn expired_crl_set_for_testing() -> Self {
        Self::for_testing(true, None, &[], "", &[])
    }

    /// A set whose only entries are `spki_hashes`, known interception keys: what a CRLSet file listing them in
    /// its known_interception_spkis parses to.
    #[cfg(test)]
    pub fn known_interception_for_testing(spki_hashes: &[[u8; 32]]) -> Self {
        let mut known_interception_spkis: Vec<Vec<u8>> =
            spki_hashes.iter().map(|h| h.to_vec()).collect();
        known_interception_spkis.sort();
        Self {
            known_interception_spkis,
            ..Self::default()
        }
    }

    /// ForTesting: expired when `is_expired`; covering certificates `issuer_spki` (an SPKI hash) issued, with
    /// `serial_number` (DER contents) revoked; and revoking a subject that is only `utf8_common_name` as a
    /// UTF8String unless its SPKI hash is in `acceptable_spki_hashes_for_cn`.
    pub fn for_testing(
        is_expired: bool,
        issuer_spki: Option<&[u8; 32]>,
        serial_number: &[u8],
        utf8_common_name: &str,
        acceptable_spki_hashes_for_cn: &[Vec<u8>],
    ) -> Self {
        let mut crl_set = CrlSet::default();
        if is_expired {
            crl_set.not_after = 1;
        }
        if let Some(issuer_spki) = issuer_spki {
            let mut serials = Vec::new();
            if !serial_number.is_empty() {
                assert_eq!(
                    serial_number[0] & 0x80,
                    0,
                    "negative serials are not allowed"
                );
                // DER's one leading zero, which CRLSets store without.
                let stripped = match serial_number {
                    [0x00, rest @ ..] => {
                        assert!(rest.first().is_some_and(|b| b & 0x80 != 0));
                        rest
                    }
                    s => s,
                };
                serials.push(stripped.to_vec());
            }
            crl_set.crls.insert(issuer_spki.to_vec(), serials);
        }
        if !utf8_common_name.is_empty() {
            // A Name of one RDN holding one commonName (2.5.4.3) as a UTF8String.
            let tlv = |tag: u8, body: &[u8]| {
                assert!(body.len() < 128, "short-form lengths only");
                let mut out = vec![tag, body.len() as u8];
                out.extend_from_slice(body);
                out
            };
            let attribute = [
                tlv(0x06, &[0x55, 0x04, 0x03]),
                tlv(0x0c, utf8_common_name.as_bytes()),
            ]
            .concat();
            let name = tlv(0x30, &tlv(0x31, &tlv(0x30, &attribute)));
            crl_set.limited_subjects.insert(
                sha256(&name).to_vec(),
                acceptable_spki_hashes_for_cn.to_vec(),
            );
        }
        crl_set
    }
}

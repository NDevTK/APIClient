//! Chromium net/cert/crl_set.cc at 159.0.8154.112: CRLSet, Chrome's component-updated list of revoked serials,
//! blocked SPKIs and subjects limited to certain SPKIs, and its parse from the component's bytes.
//!
//! Named residual. Not covered: a CRLSet newer than BuiltinCRLSet reaching the network process, as Chrome's
//! component updater hands it to CertVerifierServiceFactory::UpdateCRLSet. Next diff: the zone's CRLSet, the
//! component file docs/net-stack-verify-design.md §2 names, sent with the verification it serves. Absence shows
//! as a chain a current CRLSet revokes verifying where Chrome refuses it.

use std::collections::HashMap;

use super::cert_verify_proc_blocklist_inc::{KNOWN_INTERCEPTION_LIST, SPKI_BLOCK_LIST};
use crate::base::base64::{Base64DecodePolicy, base64_decode};
use crate::base::json::json_reader::{ABSOLUTE_MAX_DEPTH, JSON_ALLOW_TRAILING_COMMAS, read_dict};
use crate::base::time::Time;
use crate::base::values::DictValue;
use crate::crypto::fipsmodule::sha::sha256::sha256;

/// kCurrentFileVersion: the CRLSet file format version implemented.
const CURRENT_FILE_VERSION: i32 = 0;

/// The serial count past which ReadCRL refuses a CRL as implausible.
const MAX_SERIALS: u32 = 32 * 1024 * 1024;

/// SHA-256's output size, an issuer SPKI hash's length in the file.
const SHA256_SIZE: usize = 32;

/// ReadHeader: the JSON dictionary after a little-endian uint16 length, `data` advanced past both.
fn read_header(data: &mut &[u8]) -> Option<DictValue> {
    let (len_bytes, rest) = data.split_first_chunk::<2>()?;
    let header_len = usize::from(u16::from_le_bytes(*len_bytes));
    if rest.len() < header_len {
        return None;
    }
    let (header_bytes, rest) = rest.split_at(header_len);
    *data = rest;
    read_dict(header_bytes, JSON_ALLOW_TRAILING_COMMAS, ABSOLUTE_MAX_DEPTH)
}

/// ReadCRL: one issuer's SPKI hash and its serials (a little-endian uint32 count, then each as a length byte
/// and its bytes), `data` advanced past them.
fn read_crl(data: &mut &[u8]) -> Option<(Vec<u8>, Vec<Vec<u8>>)> {
    if data.len() < SHA256_SIZE {
        return None;
    }
    let (parent_spki_hash, rest) = data.split_at(SHA256_SIZE);
    let [a, b, c, d, rest @ ..] = rest else {
        return None;
    };
    let num_serials = u32::from_le_bytes([*a, *b, *c, *d]);
    if num_serials > MAX_SERIALS {
        return None;
    }
    let mut rest = rest;
    // Each serial takes at least its length byte, so what is left bounds the reservation.
    let mut serials = Vec::with_capacity(rest.len().min(num_serials as usize));
    for _ in 0..num_serials {
        let [serial_length, tail @ ..] = rest else {
            return None;
        };
        let serial_length = usize::from(*serial_length);
        if tail.len() < serial_length {
            return None;
        }
        let (serial, tail) = tail.split_at(serial_length);
        serials.push(serial.to_vec());
        rest = tail;
    }
    *data = rest;
    Some((parent_spki_hash.to_vec(), serials))
}

/// CopyHashListFromHeader: the base64 strings under `key`, decoded; Some(None) when the key is absent, which is
/// not an error, and None when an entry is not a base64 string.
fn copy_hash_list_from_header(header_dict: &DictValue, key: &str) -> Option<Option<Vec<Vec<u8>>>> {
    let Some(list) = header_dict.find_list(key) else {
        return Some(None);
    };
    let mut out = Vec::with_capacity(list.len());
    for i in list {
        out.push(base64_decode(
            i.get_if_string()?.as_bytes(),
            Base64DecodePolicy::Strict,
        )?);
    }
    Some(Some(out))
}

/// CopyHashToHashesMapFromHeader: the map under `key` from a base64 subject hash to base64 SPKI hashes, decoded;
/// empty when the key is absent. Keys are visited in the dict's order, so of two that decode alike the later
/// wins.
fn copy_hash_to_hashes_map_from_header(
    header_dict: &DictValue,
    key: &str,
) -> Option<HashMap<Vec<u8>, Vec<Vec<u8>>>> {
    let mut out = HashMap::new();
    let Some(dict) = header_dict.find_dict(key) else {
        return Some(out);
    };
    for (subject, value) in dict.iter() {
        let mut allowed_spkis = Vec::new();
        for j in value.get_if_list()? {
            allowed_spkis.push(base64_decode(
                j.get_if_string()?.as_bytes(),
                Base64DecodePolicy::Strict,
            )?);
        }
        let subject_hash = base64_decode(subject.as_bytes(), Base64DecodePolicy::Strict)?;
        out.insert(subject_hash, allowed_spkis);
    }
    Some(out)
}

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
    /// Parse: the CRLSet `data` holds, or None when it is not one. The file is a little-endian uint16 header
    /// length, a JSON header (ContentType "CRLSet", Version 0, Sequence, and optionally NotAfter and the hash
    /// lists), then one CRL per issuer to the end. Every parsed set blocks the compiled-in SPKI lists too.
    pub fn parse(data: &[u8]) -> Option<CrlSet> {
        let mut data = data;
        let header_dict = read_header(&mut data)?;
        if header_dict.find_string("ContentType") != Some("CRLSet") {
            return None;
        }
        if header_dict.find_int("Version") != Some(CURRENT_FILE_VERSION) {
            return None;
        }
        let sequence = header_dict.find_int("Sequence")?;
        // NotAfter is optional.
        let not_after = header_dict.find_double("NotAfter").unwrap_or(0.0);
        if not_after < 0.0 {
            return None;
        }
        let mut crl_set = CrlSet {
            sequence: sequence as u32,
            not_after: not_after as u64,
            ..CrlSet::default()
        };
        while !data.is_empty() {
            let (spki_hash, blocked_serials) = read_crl(&mut data)?;
            crl_set.crls.insert(spki_hash, blocked_serials);
        }
        if let Some(blocked_spkis) = copy_hash_list_from_header(&header_dict, "BlockedSPKIs")? {
            crl_set.blocked_spkis = blocked_spkis;
        }
        crl_set.limited_subjects =
            copy_hash_to_hashes_map_from_header(&header_dict, "LimitedSubjects")?;
        if let Some(known) = copy_hash_list_from_header(&header_dict, "KnownInterceptionSPKIs")? {
            crl_set.known_interception_spkis = known;
        }
        let blocked_interception_spkis =
            copy_hash_list_from_header(&header_dict, "BlockedInterceptionSPKIs")?
                .unwrap_or_default();
        // BlockedInterceptionSPKIs go on both lists: sent once, held twice.
        crl_set
            .blocked_spkis
            .extend(blocked_interception_spkis.iter().cloned());
        crl_set
            .known_interception_spkis
            .extend(blocked_interception_spkis);
        crl_set
            .blocked_spkis
            .extend(SPKI_BLOCK_LIST.iter().map(|h| h.to_vec()));
        crl_set
            .known_interception_spkis
            .extend(KNOWN_INTERCEPTION_LIST.iter().map(|h| h.to_vec()));
        // Sorted for binary search.
        crl_set.blocked_spkis.sort();
        crl_set.known_interception_spkis.sort();
        Some(crl_set)
    }

    /// BuiltinCRLSet: the CRLSet a verifier holds until the component's arrives, sequence 0 with only the
    /// compiled-in block lists.
    pub fn builtin_crl_set() -> Self {
        const CRL_SET: &[u8] = b"\x31\x00{\"ContentType\":\"CRLSet\",\"Sequence\":0,\"Version\":0}";
        CrlSet::parse(CRL_SET).expect("the builtin CRLSet parses")
    }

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

    /// IsExpired: whether `now`, the clock Chrome reads here, is past NotAfter, compared as unsigned seconds.
    pub fn is_expired(&self, now: Time) -> bool {
        if self.not_after == 0 {
            return false;
        }
        now.to_time_t() as u64 > self.not_after
    }

    pub fn sequence(&self) -> u32 {
        self.sequence
    }

    /// CrlsForTesting.
    #[cfg(test)]
    pub fn crls_for_testing(&self) -> &HashMap<Vec<u8>, Vec<Vec<u8>>> {
        &self.crls
    }

    /// EmptyCRLSetForTesting.
    pub fn empty_crl_set_for_testing() -> Self {
        Self::for_testing(false, None, &[], "", &[])
    }

    /// ExpiredCRLSetForTesting.
    pub fn expired_crl_set_for_testing() -> Self {
        Self::for_testing(true, None, &[], "", &[])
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

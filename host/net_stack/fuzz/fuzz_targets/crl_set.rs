//! net/cert/crl_set_unittest.cc's ParseDoesNotCrash over CRLSet::Parse, the component's bytes: the whole input
//! is parsed as a CRLSet, and so is its tail after a probe (a serial-length byte, an SPKI hash, an issuer SPKI
//! hash and a serial of 4 to 19 bytes) that the parsed set is then checked against.
//!
//! Nothing panics; every parsed set blocks the compiled-in SPKI block list and knows the compiled-in
//! interception keys; and a negative serial is UNKNOWN.

#![no_main]

use apiclient_net_stack::base::time::Time;
use apiclient_net_stack::cert::cert_verify_proc_blocklist_inc::{
    KNOWN_INTERCEPTION_LIST, SPKI_BLOCK_LIST,
};
use apiclient_net_stack::cert::crl_set::{CrlSet, CrlSetResult};

use libfuzzer_sys::fuzz_target;

fn check_parsed(crl_set: &CrlSet) {
    for hash in &SPKI_BLOCK_LIST {
        assert_eq!(crl_set.check_spki(hash), CrlSetResult::Revoked);
    }
    for hash in &KNOWN_INTERCEPTION_LIST {
        assert!(crl_set.is_known_interception_key(hash));
    }
    let _ = crl_set.is_expired(Time::from_time_t(1_765_000_000));
}

fuzz_target!(|input: &[u8]| {
    if let Some(crl_set) = CrlSet::parse(input) {
        check_parsed(&crl_set);
    }

    let Some((&serial_length, rest)) = input.split_first() else {
        return;
    };
    let serial_length = 4 + usize::from(serial_length % 16);
    if rest.len() < 64 + serial_length {
        return;
    }
    let (spki_hash, rest) = rest.split_at(32);
    let (issuer_hash, rest) = rest.split_at(32);
    let (serial, crl_set_data) = rest.split_at(serial_length);
    let Some(crl_set) = CrlSet::parse(crl_set_data) else {
        return;
    };
    check_parsed(&crl_set);
    let _ = crl_set.check_spki(spki_hash);
    let _ = crl_set.check_subject(spki_hash, issuer_hash);
    let result = crl_set.check_serial(serial, issuer_hash);
    if serial[0] & 0x80 != 0 {
        assert_eq!(result, CrlSetResult::Unknown);
    }
});

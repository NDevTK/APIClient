//! BoringSSL pki/trust_store.rs's MTCAnchor over a CA ID's bytes, as a certificate's issuer or a cosigner ID
//! carries one. A RELATIVE-OID's dotted text re-encodes to the input byte for byte, since DER's base-128
//! components are minimal; and an anchor is valid exactly when its ID has that text, so every ID with one
//! makes a synthetic certificate that parses, named by the text.

#![no_main]

use apiclient_net_stack::pki::signature_algorithm::SignatureAlgorithm;
use apiclient_net_stack::pki::trust_store::MtcAnchor;
use apiclient_net_stack::ssl::bytestring::Cbs;

use libfuzzer_sys::fuzz_target;

fn encode_base128(out: &mut Vec<u8>, v: u64) {
    let digits = (1..=10).find(|&n| n == 10 || v >> (7 * n) == 0).unwrap();
    for i in (0..digits).rev() {
        let byte = ((v >> (7 * i)) & 0x7f) as u8;
        out.push(if i == 0 { byte } else { byte | 0x80 });
    }
}

fuzz_target!(|ca_id: &[u8]| {
    let text = Cbs::new(ca_id).asn1_relative_oid_to_text();
    if let Some(text) = &text {
        let mut der = Vec::new();
        for component in text.split('.') {
            encode_base128(&mut der, component.parse().unwrap());
        }
        assert_eq!(der, ca_id);
    }
    let anchor = MtcAnchor::new(ca_id, SignatureAlgorithm::Mldsa44, Vec::new(), Vec::new());
    assert_eq!(anchor.is_valid(), text.is_some());
    if let Some(text) = text {
        let subject = anchor.normalized_subject();
        assert!(subject.windows(text.len()).any(|w| w == text.as_bytes()));
    }
});

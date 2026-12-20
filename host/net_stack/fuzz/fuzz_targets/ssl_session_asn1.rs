//! BoringSSL's ssl/ssl_asn1.cc, both ways. The first input byte picks the mode.
//!
//! Even: the rest is offered as an encoded session, as the zone decodes what a network process returns
//! (docs/net-stack-design.md §3). SSL_SESSION_from_bytes must not panic, and a session it accepts encodes with
//! SSL_SESSION_to_bytes to bytes that decode to it again, except for its certificates where it holds the leaf's
//! SHA-256: the encoder writes the certificates only without it, as BoringSSL's does. The bytes themselves need
//! not round-trip, since the decoder accepts a field the encoder leaves out at its default (isServer TRUE, say).
//!
//! Odd: the rest fills a session field by field (a version and a cipher from those the decoder accepts, each
//! integer and flag, each byte string's length then bytes), which must decode from its encoding to itself. DER
//! makes a mutated encoding's nested lengths hard to keep consistent, so this half is what reaches every field.

#![no_main]

use apiclient_net_stack::ssl::ssl_session::SslSession;
use apiclient_net_stack::ssl::ssl_session_asn1::{ssl_session_from_bytes, ssl_session_to_bytes};

use libfuzzer_sys::fuzz_target;

/// The input read field by field; zeros once it runs out.
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn u8(&mut self) -> u8 {
        let (&b, rest) = self.0.split_first().unwrap_or((&0, &[]));
        self.0 = rest;
        b
    }

    fn u16(&mut self) -> u16 {
        u16::from_be_bytes([self.u8(), self.u8()])
    }

    fn u32(&mut self) -> u32 {
        u32::from_be_bytes([self.u8(), self.u8(), self.u8(), self.u8()])
    }

    fn u64(&mut self) -> u64 {
        (u64::from(self.u32()) << 32) | u64::from(self.u32())
    }

    fn flag(&mut self) -> bool {
        self.u8() & 1 != 0
    }

    /// A byte string of at most `max` bytes.
    fn bytes(&mut self, max: usize) -> Vec<u8> {
        let n = usize::from(self.u8()).min(max).min(self.0.len());
        let (b, rest) = self.0.split_at(n);
        self.0 = rest;
        b.to_vec()
    }

    fn optional(&mut self, max: usize) -> Option<Vec<u8>> {
        self.flag().then(|| self.bytes(max))
    }
}

const VERSIONS: [u16; 7] = [0x0301, 0x0302, 0x0303, 0x0304, 0xfeff, 0xfefd, 0xfefc];
const CIPHERS: [u16; 6] = [0x1301, 0x1302, 0x1303, 0xc02b, 0xc02f, 0x002f];

/// A session as the encoder may be handed one: resumable, an X.509 chain or none, and ALPS only with ALPN.
fn build(f: &mut Fields<'_>) -> SslSession {
    let mut s = SslSession {
        ssl_version: VERSIONS[usize::from(f.u8()) % VERSIONS.len()],
        cipher: CIPHERS[usize::from(f.u8()) % CIPHERS.len()],
        group_id: f.u16(),
        peer_signature_algorithm: f.u16(),
        time: f.u64(),
        timeout: f.u32(),
        auth_timeout: f.u32(),
        ticket_lifetime_hint: f.u32(),
        ticket_age_add: f.u32(),
        ticket_age_add_valid: f.flag(),
        ticket_max_early_data: f.u32(),
        extended_master_secret: f.flag(),
        is_resumable_across_names: f.flag(),
        is_server: f.flag(),
        is_quic: f.flag(),
        verify_result: i64::from(f.u32()),
        session_id: f.bytes(32),
        secret: f.bytes(48),
        sid_ctx: f.bytes(32),
        original_handshake_hash: f.bytes(48),
        ticket: f.bytes(255),
        ocsp_response: f.optional(255),
        signed_cert_timestamp_list: f.optional(255),
        early_alpn: f.bytes(255),
        quic_early_data_context: f.bytes(255),
        ..SslSession::default()
    };
    s.psk_identity = f.optional(255).map(|mut p| {
        p.retain(|&b| b != 0);
        p
    });
    if f.flag() && !s.early_alpn.is_empty() {
        s.has_application_settings = true;
        s.local_application_settings = f.bytes(255);
        s.peer_application_settings = f.bytes(255);
    }
    if f.flag() {
        s.peer_sha256 = Some(std::array::from_fn(|_| f.u8()));
    } else {
        // Each certificate a DER element, as the chain field holds them.
        for _ in 0..f.u8() % 3 {
            let body = f.bytes(100);
            let mut cert = vec![0x30, u8::try_from(body.len()).expect("at most 100")];
            cert.extend_from_slice(&body);
            s.certs.push(cert);
        }
        if s.certs.is_empty() && f.flag() {
            s.peer_cert_type = 2;
        }
    }
    // A ticket age add without its flag is no value of the session's, and is never encoded.
    if !s.ticket_age_add_valid {
        s.ticket_age_add = 0;
    }
    if !s.is_resumable() {
        s.ticket = b"t".to_vec();
    }
    s
}

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    if mode & 1 != 0 {
        let session = build(&mut Fields(rest));
        let encoded = ssl_session_to_bytes(&session);
        assert_eq!(
            ssl_session_from_bytes(&encoded),
            Some(session),
            "a session encodes to itself"
        );
        return;
    }
    let Some(session) = ssl_session_from_bytes(rest) else {
        return;
    };
    // The encoder takes a resumable session; an unresumable one is never handed to the zone to encode.
    if !session.is_resumable() {
        return;
    }
    let encoded = ssl_session_to_bytes(&session);
    let mut expected = session;
    if expected.peer_sha256.is_some() {
        expected.certs.clear();
    }
    assert_eq!(
        ssl_session_from_bytes(&encoded),
        Some(expected),
        "a decoded session encodes to itself"
    );
});

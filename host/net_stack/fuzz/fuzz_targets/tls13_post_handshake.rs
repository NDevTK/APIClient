//! What a TLS 1.3 client reads after its handshake (ssl/ssl_lib.rs's Ssl::read over tls13_both.rs's
//! tls13_post_handshake): NewSessionTickets, KeyUpdates and application data. The handshake is RFC 8448 §3's
//! with data/rfc8448_resigned_flight.bin as the server's encrypted flight (the RFC's without record_size_limit,
//! re-signed with the RFC's RSA key), so the application keys are fixed. The input is records as
//! (inner content type, length, plaintext) triples, sealed here under the server's first application traffic
//! key. Reads run until they wait, close or fail; a failure carries an alert unless it is the peer's own.

#![no_main]

#[path = "../common/trusting.rs"]
mod trusting;

#[path = "../common/fixed_clock.rs"]
mod fixed_clock;
use apiclient_net_stack::crypto::fipsmodule::digest::EvpMd;
use apiclient_net_stack::ssl::client_hello::{ClientHello, Platform};
use apiclient_net_stack::ssl::extensions::tls_extension_find;
use apiclient_net_stack::ssl::key_share::SslKeyShare;
use apiclient_net_stack::ssl::ssl_aead_ctx::{SslAeadContext, TLS1_3_AES_128_GCM_SHA256};
use apiclient_net_stack::ssl::ssl_config::{SslConfig, SslContextConfig};
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, ReadStatus, Ssl};
use apiclient_net_stack::ssl::tls_record::Reason;
use apiclient_net_stack::ssl::tls13_enc::{
    KeySchedule, SERVER_APPLICATION_TRAFFIC, SERVER_HANDSHAKE_TRAFFIC, traffic_key,
};
use trusting::do_handshake_trusting;

use libfuzzer_sys::fuzz_target;

const MESSAGES: &str = include_str!("../../src/ssl/testdata/rfc8448_simple_1rtt_messages.txt");
const FLIGHT: &[u8] = include_bytes!("../data/rfc8448_resigned_flight.bin");

/// RFC 8448 §3's x25519 shared secret.
const SHARED: &str = "8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d";

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn rfc(name: &str) -> Vec<u8> {
    let line = MESSAGES
        .lines()
        .find(|l| l.split(' ').next() == Some(name))
        .unwrap();
    hex(line.split(' ').nth(1).unwrap())
}

fn rfc_hello() -> ClientHello {
    let message = rfc("client_hello");
    let mut exts = &message[4 + 2 + 32 + 1 + 2 + 6 + 2 + 2..];
    let mut extensions_sent = 0;
    while exts.len() >= 4 {
        let t = u16::from_be_bytes([exts[0], exts[1]]);
        let n = usize::from(u16::from_be_bytes([exts[2], exts[3]]));
        if let Some(i) = tls_extension_find(t) {
            extensions_sent |= 1 << i;
        }
        exts = &exts[4 + n..];
    }
    let key: [u8; 32] = rfc("client_private_key").try_into().unwrap();
    ClientHello {
        client_random: message[6..38].try_into().unwrap(),
        message,
        session_id: vec![],
        key_shares: vec![SslKeyShare::X25519(x25519_dalek::StaticSecret::from(key))],
        key_share_bytes: vec![],
        grease_seed: [0; 8],
        extension_permutation: std::array::from_fn(|i| i as u8),
        ech_outer: None,
        extensions_sent,
        previous_client_finished: vec![],
        session: None,
        pre_shared_keys: vec![],
    }
}

fn seal(aead: &mut SslAeadContext, inner: &[u8]) -> Vec<u8> {
    let len = (inner.len() + 16) as u16;
    let mut header = [23, 3, 3, 0, 0];
    header[3..].copy_from_slice(&len.to_be_bytes());
    let mut out = header.to_vec();
    out.extend(aead.seal(&header, inner).unwrap());
    out
}

/// The key schedule of the fixed handshake: (server handshake secret, server application secret).
fn secrets() -> (Vec<u8>, Vec<u8>) {
    let transcript = [rfc("client_hello"), rfc("server_hello")].concat();
    let mut ks = KeySchedule::new(EvpMd::Sha256, None);
    ks.advance(&hex(SHARED));
    let handshake = ks.derive_secret(SERVER_HANDSHAKE_TRAFFIC, &EvpMd::Sha256.digest(&transcript));
    ks.advance_to_master();
    let all = [&transcript[..], FLIGHT].concat();
    let application = ks.derive_secret(SERVER_APPLICATION_TRAFFIC, &EvpMd::Sha256.digest(&all));
    (handshake, application)
}

fn aead(secret: &[u8]) -> SslAeadContext {
    let (key, iv) = traffic_key(EvpMd::Sha256, secret, 16);
    SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &key, &iv)
}

fuzz_target!(|data: &[u8]| {
    let (handshake, application) = secrets();
    let mut ssl = Ssl::connect_with_hello(
        "server",
        SslContextConfig::chrome(),
        SslConfig::https(),
        Platform { aes_hardware: true },
        rfc_hello(),
        Box::new(rand_core::UnwrapErr(getrandom::SysRng)),
        fixed_clock::fixed_clock(),
    );
    ssl.do_handshake().expect("the ClientHello is written");
    let sh = rfc("server_hello");
    let mut record = vec![22, 3, 3, 0, sh.len() as u8];
    record.extend(&sh);
    ssl.provide_input(&record);
    ssl.provide_input(&seal(&mut aead(&handshake), &[FLIGHT, &[22]].concat()));
    assert_eq!(
        do_handshake_trusting(&mut ssl),
        Ok(HandshakeStatus::Complete)
    );

    let mut server = aead(&application);
    let mut rest = data;
    while let [inner_type, len, tail @ ..] = rest {
        let n = usize::from(*len).min(tail.len());
        ssl.provide_input(&seal(&mut server, &[&tail[..n], &[*inner_type]].concat()));
        rest = &tail[n..];
    }
    loop {
        match ssl.read() {
            Ok(ReadStatus::Data(_)) => {}
            Ok(ReadStatus::WantRead | ReadStatus::CloseNotify) => break,
            Ok(ReadStatus::WantClientCertificate) => unreachable!("TLS 1.3 does not renegotiate"),
            Err(e) => {
                assert!(
                    e.alert.is_some() || matches!(e.reason, Reason::PeerAlert(_)),
                    "{e:?}"
                );
                assert_eq!(ssl.read(), Err(e), "a failed read stays failed");
                return;
            }
        }
    }
    // A KeyUpdate acknowledgment, if one is queued, goes out with this write.
    let _ = ssl.write(b"x");
});

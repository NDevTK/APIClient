//! The TLS 1.2 client handshake (ssl/handshake_client.rs's TLS 1.2 states over ssl/ssl_lib.rs's Ssl, with
//! t1_enc.rs, ssl_cert.rs's chain parser and extensions.rs's ServerHello parsers) fed server bytes after Chrome's
//! ClientHello, drawn from a fixed-seed generator so the client random and key shares repeat and a seed input can
//! carry a ServerKeyExchange signed over them. The first input byte picks the framing: with its top bit, the
//! client offers a cached session (ID 07 x 32, ECDHE_RSA_WITH_AES_128_GCM_SHA256, extended_master_secret);
//! with the low seven bits even, the rest is the server's records as sent; odd, the rest is handshake messages
//! cut into plaintext records of ((byte & 0x7f) >> 1) * 64 + 1 bytes. A RSA-key-exchange flight reaches the client's second flight, the
//! NewSessionTicket and the ChangeCipherSpec; after False Start a read finishes the handshake. Each run either
//! waits, completes, or fails as check_failure allows.

#![no_main]

use apiclient_net_stack::ssl::client_hello::{Platform, client_hello};
use apiclient_net_stack::ssl::ssl_config::{SslConfig, SslContextConfig};
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, Ssl};
use apiclient_net_stack::ssl::ssl_session::SslSession;
use apiclient_net_stack::ssl::tls_record::{Reason, SslError};

use libfuzzer_sys::fuzz_target;

#[path = "../common/trusting.rs"]
mod trusting;
use trusting::do_handshake_trusting;
#[path = "../common/fixed_rng.rs"]
mod fixed_rng;

#[path = "../common/fixed_clock.rs"]
mod fixed_clock;
use fixed_rng::FixedRng;

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    let (context, mut config) = (SslContextConfig::chrome(), SslConfig::https());
    if mode & 0x80 != 0 {
        config.session = Some(SslSession {
            ssl_version: 0x0303,
            cipher: 0xc02f,
            secret: vec![0x61; 48],
            session_id: vec![7; 32],
            extended_master_secret: true,
            ..SslSession::default()
        });
    }
    let platform = Platform { aes_hardware: true };
    let mut rng = FixedRng(fixed_rng::SEED);
    let mut clock = fixed_clock::fixed_clock();
    let hello = client_hello("server", &context, &config, platform, &mut rng, &mut *clock)
        .expect("the target's hello fits");
    let mut ssl = Ssl::connect_with_hello(
        "server",
        context,
        config,
        platform,
        hello,
        Box::new(rng),
        clock,
    );
    ssl.do_handshake().expect("the ClientHello is written");
    if mode & 1 == 0 {
        ssl.provide_input(rest);
    } else {
        for piece in rest.chunks(usize::from((mode & 0x7f) >> 1) * 64 + 1) {
            let mut record = vec![22, 3, 3];
            record.extend((piece.len() as u16).to_be_bytes());
            record.extend(piece);
            ssl.provide_input(&record);
        }
    }
    let result = match do_handshake_trusting(&mut ssl) {
        Ok(HandshakeStatus::Complete) if ssl.in_false_start() => ssl.read().map(|_| ()),
        r => r.map(|_| ()),
    };
    if let Err(e) = result {
        check_failure(&mut ssl, e);
    }
});

/// A failure names an alert to send, unless the peer ended the connection, BoringSSL fails the KeyUsage check
/// without one, or a HelloRequest reached the unbuilt renegotiation; and it is sticky.
fn check_failure(ssl: &mut Ssl, e: SslError) {
    assert!(
        e.alert.is_some()
            || matches!(
                e.reason,
                Reason::PeerAlert(_)
                    | Reason::ZeroReturn
                    | Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO
                    | Reason::KEY_USAGE_BIT_INCORRECT
                    | Reason::CANNOT_PARSE_LEAF_CERT
                    | Reason::NotBuilt(_)
            ),
        "{e:?}"
    );
    assert_eq!(ssl.read(), Err(e), "a failed connection stays failed");
}

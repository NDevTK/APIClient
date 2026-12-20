//! What a TLS 1.2 client reads after its handshake (ssl/ssl_lib.rs's Ssl::read): HelloRequests and the
//! renegotiation they start (handshake_client.rs's states over an established connection, with
//! extensions.rs's renegotiation rules), and application data. The handshake is fixed: the fixed-seed client of
//! tls12_client and data/tls12_established_flight.bin, the server's random then its flight through its
//! Finished for ECDHE_RSA_WITH_AES_128_GCM_SHA256 with ALPN http/1.1, where Chrome renegotiates. The input is
//! handshake bytes cut into records of (byte >> 1) * 64 + 1 bytes, sealed here under the server's write key.
//! Reads run until they wait, close or fail; a failure carries an alert unless it is the peer's own.

#![no_main]

use apiclient_net_stack::crypto::fipsmodule::digest::EvpMd;
use apiclient_net_stack::ssl::client_hello::{Platform, client_hello};
use apiclient_net_stack::ssl::ssl_aead_ctx::SslAeadContext;
use apiclient_net_stack::ssl::ssl_config::{SslConfig, SslContextConfig};
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, ReadStatus, Ssl};
use apiclient_net_stack::ssl::t1_enc::tls1_prf;
use apiclient_net_stack::ssl::tls_record::Reason;

use libfuzzer_sys::fuzz_target;

#[path = "../common/trusting.rs"]
mod trusting;
use trusting::do_handshake_trusting;
#[path = "../common/fixed_rng.rs"]
mod fixed_rng;

#[path = "../common/fixed_clock.rs"]
mod fixed_clock;
use fixed_rng::FixedRng;

const FLIGHT: &[u8] = include_bytes!("../data/tls12_established_flight.bin");

/// The established connection, and the server's sealer after its Finished.
fn established() -> (Ssl, SslAeadContext) {
    let (context, config) = (SslContextConfig::chrome(), SslConfig::https());
    let platform = Platform { aes_hardware: true };
    let mut rng = FixedRng(fixed_rng::SEED);
    let mut clock = fixed_clock::fixed_clock();
    let hello = client_hello("server", &context, &config, platform, &mut rng, &mut *clock)
        .expect("the target's hello fits");
    let client_random = hello.client_random;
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
    let (server_random, records) = FLIGHT.split_at(32);
    ssl.provide_input(records);
    assert_eq!(
        do_handshake_trusting(&mut ssl),
        Ok(HandshakeStatus::Complete)
    );
    assert_eq!(
        ssl.read(),
        Ok(ReadStatus::WantRead),
        "the flight completes the handshake"
    );
    ssl.take_output();
    let master = &ssl.session().expect("established").secret;
    let block = tls1_prf(
        EvpMd::Sha256,
        40,
        master,
        b"key expansion",
        server_random,
        &client_random,
    );
    let mut server = SslAeadContext::tls12(0xc02f, &block[16..32], &[], &block[36..40]);
    // The flight's Finished took the server's first sequence number.
    server.seal_tls12(22, 0x0303, &[]).expect("sequence 0");
    (ssl, server)
}

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    let (mut ssl, mut server) = established();
    for piece in rest.chunks(usize::from(mode >> 1) * 64 + 1) {
        let sealed = server
            .seal_tls12(22, 0x0303, piece)
            .expect("a fresh sequence");
        let mut record = vec![22, 3, 3];
        record.extend((sealed.len() as u16).to_be_bytes());
        record.extend(sealed);
        ssl.provide_input(&record);
    }
    loop {
        match ssl.read() {
            Ok(ReadStatus::Data(_)) => {}
            Ok(_) => return,
            Err(e) => {
                assert!(
                    e.alert.is_some()
                        || matches!(
                            e.reason,
                            Reason::PeerAlert(_)
                                | Reason::ZeroReturn
                                | Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO
                                | Reason::KEY_USAGE_BIT_INCORRECT
                                | Reason::CANNOT_PARSE_LEAF_CERT
                        ),
                    "{e:?}"
                );
                assert_eq!(ssl.read(), Err(e), "a failed connection stays failed");
                return;
            }
        }
    }
});

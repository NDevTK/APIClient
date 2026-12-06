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
use rand_core::{TryCryptoRng, TryRng};

use libfuzzer_sys::fuzz_target;

/// SplitMix64 from a fixed seed: every run draws the same client random, GREASE, permutation and shares.
struct FixedRng(u64);

impl TryRng for FixedRng {
    type Error = core::convert::Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Ok(self.try_next_u64()? as u32)
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Ok(z ^ (z >> 31))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        for chunk in dst.chunks_mut(8) {
            let v = self.try_next_u64()?.to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
        Ok(())
    }
}

impl TryCryptoRng for FixedRng {}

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
    let mut rng = FixedRng(0x7431_3220_6675_7a7a);
    let hello = client_hello("server", &context, &config, platform, &mut rng);
    let mut ssl =
        Ssl::connect_with_hello("server", context, config, platform, hello, Box::new(rng));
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
    let result = match ssl.do_handshake() {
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
                    | Reason::KEY_USAGE_BIT_INCORRECT
                    | Reason::CANNOT_PARSE_LEAF_CERT
                    | Reason::NotBuilt(_)
            ),
        "{e:?}"
    );
    assert_eq!(ssl.read(), Err(e), "a failed connection stays failed");
}

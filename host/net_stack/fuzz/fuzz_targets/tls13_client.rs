//! The TLS 1.3 client handshake (ssl/ssl_lib.rs's Ssl over handshake_client.rs, tls13_client.rs and
//! tls13_both.rs) fed server bytes after RFC 8448 §3's ClientHello, whose x25519 key is the RFC's. The first
//! input byte picks the mode: even, the rest is the server's records as sent, reaching ServerHello and
//! HelloRetryRequest; odd, the rest is the plaintext of the server's encrypted flight after the RFC's
//! ServerHello, sealed here under the RFC's server handshake key in records of (byte >> 1) * 64 + 1 bytes, so
//! EncryptedExtensions, Certificate, CertificateVerify and Finished are reached. Each run either waits,
//! completes, or fails with an alert to send; only the peer's own alert or close_notify fails without one.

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
use apiclient_net_stack::ssl::ssl_lib::Ssl;
use apiclient_net_stack::ssl::tls_record::Reason;
use apiclient_net_stack::ssl::tls13_enc::traffic_key;
use trusting::do_handshake_trusting;

use libfuzzer_sys::fuzz_target;

const MESSAGES: &str = include_str!("../../src/ssl/testdata/rfc8448_simple_1rtt_messages.txt");

/// RFC 8448 §3's server_handshake_traffic_secret.
const SERVER_HS: &str = "b67b7d690cc16c4e75e54213cb2d37b4e9c912bcded9105d42befd59d391ad38";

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

/// The RFC's ClientHello as the first hello, with the kExtensions entries it carries.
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

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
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
    if mode & 1 == 0 {
        ssl.provide_input(rest);
    } else {
        let sh = rfc("server_hello");
        let mut record = vec![22, 3, 3, 0, sh.len() as u8];
        record.extend(&sh);
        ssl.provide_input(&record);
        let (key, iv) = traffic_key(EvpMd::Sha256, &hex(SERVER_HS), 16);
        let mut aead = SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &key, &iv);
        for piece in rest.chunks(usize::from(mode >> 1) * 64 + 1) {
            let mut inner = piece.to_vec();
            inner.push(22);
            let len = (inner.len() + 16) as u16;
            let mut header = [23, 3, 3, 0, 0];
            header[3..].copy_from_slice(&len.to_be_bytes());
            ssl.provide_input(&header);
            ssl.provide_input(&aead.seal(&header, &inner).unwrap());
        }
    }
    if let Err(e) = do_handshake_trusting(&mut ssl) {
        assert!(
            e.alert.is_some()
                || matches!(
                    e.reason,
                    Reason::PeerAlert(_)
                        | Reason::ZeroReturn
                        | Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO
                ),
            "{e:?}"
        );
        assert_eq!(
            ssl.do_handshake(),
            Err(e),
            "a failed handshake stays failed"
        );
    }
});

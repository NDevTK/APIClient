//! A ServerHello's parsers (ssl/handshake_client.rs, ssl/handshake.rs) and the key share decapsulation its
//! key_share feeds (ssl/key_share.rs), over server bytes: the input is a ServerHello body. Each parser either
//! answers or refuses with an alert; a refusal is never close_notify.

#![no_main]

use apiclient_net_stack::ssl::bytestring::Cbs;
use apiclient_net_stack::ssl::client_hello::ext;
use apiclient_net_stack::ssl::handshake::{SslExtension, ssl_parse_extensions};
use apiclient_net_stack::ssl::handshake_client::{
    SSL3_MT_SERVER_HELLO, parse_server_hello_tls13, parse_server_version, ssl_parse_server_hello,
};
use apiclient_net_stack::ssl::key_share::SslKeyShare;
use apiclient_net_stack::ssl::s3_both::SslMessage;
use apiclient_net_stack::ssl::ssl_config::{
    SSL_GROUP_X25519, SSL_GROUP_X25519_MLKEM768, SslContextConfig,
};
use apiclient_net_stack::ssl::tls_record::SslError;
use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;

/// One share per group the first ClientHello offers, generated once: decapsulation's outcome depends on the
/// server's bytes, not on which private key is held.
fn key_shares() -> &'static [SslKeyShare; 2] {
    static SHARES: OnceLock<[SslKeyShare; 2]> = OnceLock::new();
    SHARES.get_or_init(|| {
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        [SSL_GROUP_X25519, SSL_GROUP_X25519_MLKEM768].map(|g| SslKeyShare::generate(g, &mut rng).0)
    })
}

fn refused(e: SslError) {
    assert!(e.alert.is_some_and(|a| a != 0), "{e:?}");
}

fuzz_target!(|body: &[u8]| {
    let Ok(len) = u16::try_from(body.len()) else {
        return;
    };
    let mut raw = vec![SSL3_MT_SERVER_HELLO, 0];
    raw.extend_from_slice(&len.to_be_bytes());
    raw.extend_from_slice(body);
    let msg = SslMessage {
        msg_type: SSL3_MT_SERVER_HELLO,
        raw,
    };
    let sh = match ssl_parse_server_hello(&msg) {
        Ok(sh) => sh,
        Err(e) => return refused(e),
    };
    assert_eq!(sh.raw, &msg.raw[..]);
    if let Err(e) = parse_server_version(&sh, &SslContextConfig::chrome()) {
        refused(e);
    }
    if let Err(e) = parse_server_hello_tls13(&msg, sh.session_id) {
        refused(e);
    }
    let wanted = [
        SslExtension::new(ext::KEY_SHARE),
        SslExtension::new(ext::SUPPORTED_VERSIONS),
    ];
    match ssl_parse_extensions(sh.extensions, wanted, false) {
        Err(e) => refused(e),
        Ok([key_share, _]) => {
            let Some(mut key_share) = key_share else {
                return;
            };
            let (Some(_group), Some(share)) =
                (key_share.get_u16(), key_share.get_u16_length_prefixed())
            else {
                return;
            };
            for k in key_shares() {
                match k.decap(Cbs::data(&share)) {
                    Ok(secret) => assert!(secret.len() == 32 || secret.len() == 64),
                    Err(e) => refused(e),
                }
            }
        }
    }
});

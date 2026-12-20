//! The client handshake as BoringSSL's ssl/handshake_client.cc runs it: the ClientHello is sent, the ServerHello
//! (RFC 8446 §4.1.3 Server Hello) picks the protocol version, TLS 1.3 continues in tls13_client.rs, and TLS 1.2
//! (RFC 5246 §7.3 Handshake Protocol Overview) runs here: Certificate, CertificateStatus, ServerKeyExchange and
//! CertificateRequest, the ECDHE (RFC 8422) or static RSA key exchange, extended_master_secret (RFC 7627), a
//! NewSessionTicket (RFC 5077), False Start (RFC 7918) as Chrome enables it; a resumption of the zone's session,
//! whose server finishes first; and renegotiation (RFC 5746), the same states over the established connection,
//! whose server keeps its version, binding, extended_master_secret and certificate.
//! The server's chain is verified by the caller's verifier (handshake.rs ssl_verify_peer_cert), and again on
//! resumption, as Chrome's SSL_CTX_set_reverify_on_resume asks.

use crate::crypto::fipsmodule::sha::sha256::sha256;

use super::bytestring::{Cbb, Cbs};
use super::cipher_suites::{KeyExchange, SslCipher, tls12_cipher};
use super::client_hello::ext;
use super::extensions::{
    ssl_parse_serverhello_tlsext, tls1_check_group_id, tls1_parse_peer_sigalgs,
};
use super::handshake::{
    ClientState, SslExtension, SslHandshake, Verify, Wait, ssl_check_message_type,
    ssl_parse_extensions, ssl_reverify_peer_cert, ssl_verify_peer_cert,
};
use super::key_share::SslKeyShare;
use super::s3_both::SslMessage;
use super::ssl_cert::{
    KeyUsage, KeyUsageError, ssl_cert_check_key_usage, ssl_check_leaf_certificate,
    ssl_parse_ca_list, ssl_parse_cert_chain,
};
use super::ssl_config::{SslContextConfig, TLS1_2_VERSION, TLS1_3_VERSION};
use super::ssl_privkey::{PeerKey, ssl_public_key_verify};
use super::ssl_session::{CHROME_SESSION_TIMEOUT, SslSession, ssl_session_rebase_time};
use super::t1_enc::{tls1_change_cipher_state, tls1_generate_master_secret, tls12_finished_mac};
use super::tls_record::{
    Reason, SSL_AD_DECODE_ERROR, SSL_AD_DECRYPT_ERROR, SSL_AD_HANDSHAKE_FAILURE,
    SSL_AD_ILLEGAL_PARAMETER, SSL_AD_PROTOCOL_VERSION, SSL_AD_UNEXPECTED_MESSAGE, Ssl3State,
    SslError,
};
use super::tls13_both::{
    SSL3_MT_CERTIFICATE, SSL3_MT_CERTIFICATE_REQUEST, SSL3_MT_FINISHED, SSL3_MT_NEW_SESSION_TICKET,
    handshake_message, tls12_check_peer_sigalg,
};
use super::tls13_client::tls13_client_handshake;
use super::tls13_enc::Direction;
use crate::crypto::rsa::rsa_crypt::rsa_encrypt_pkcs1;

/// RFC 8446 §4 HandshakeType server_hello, and TLS 1.2's own types (RFC 5246 §7.4).
pub const SSL3_MT_SERVER_HELLO: u8 = 2;
pub const SSL3_MT_HELLO_REQUEST: u8 = 0;
pub const SSL3_MT_SERVER_KEY_EXCHANGE: u8 = 12;
pub const SSL3_MT_SERVER_HELLO_DONE: u8 = 14;
pub const SSL3_MT_CLIENT_KEY_EXCHANGE: u8 = 16;
pub const SSL3_MT_CERTIFICATE_STATUS: u8 = 22;

/// RFC 8446 §4.1.3's downgrade sentinels, the last 8 bytes of ServerHello.random: "DOWNGRD" then 0 from a
/// TLS 1.2 server negotiating below TLS 1.2 (kTLS12DowngradeRandom), then 1 from a TLS 1.3 server negotiating
/// TLS 1.2 (kTLS13DowngradeRandom); and the value JDK 11 sent in their place (kJDK11DowngradeRandom).
const K_TLS12_DOWNGRADE_RANDOM: [u8; 8] = *b"DOWNGRD\x00";
const K_TLS13_DOWNGRADE_RANDOM: [u8; 8] = *b"DOWNGRD\x01";
const K_JDK11_DOWNGRADE_RANDOM: [u8; 8] = [0xed, 0xbf, 0xb4, 0xa8, 0xc2, 0x47, 0x10, 0xff];

/// RFC 8422 §5.4 ECCurveType named_curve, and RFC 6066 §8 CertificateStatusType ocsp.
const NAMED_CURVE_TYPE: u8 = 3;
const TLSEXT_STATUSTYPE_OCSP: u8 = 1;

/// SSL_MAX_MASTER_KEY_LENGTH: static RSA's premaster secret, the client's version then 46 random bytes (RFC
/// 5246 §7.4.7.1).
const SSL_MAX_MASTER_KEY_LENGTH: usize = 48;

/// RFC 8446 §4.1.3: a HelloRetryRequest is a ServerHello whose random is SHA-256("HelloRetryRequest").
pub const K_HELLO_RETRY_REQUEST: [u8; 32] = [
    0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8, 0x91,
    0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8, 0x33, 0x9c,
];

/// SSL3_SESSION_ID_SIZE: the longest legacy_session_id.
const SSL3_SESSION_ID_SIZE: usize = 32;

/// ParsedServerHello: a ServerHello's fields, borrowed from its message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedServerHello<'a> {
    pub raw: &'a [u8],
    pub legacy_version: u16,
    pub random: &'a [u8],
    pub session_id: &'a [u8],
    pub cipher_suite: u16,
    pub compression_method: u8,
    pub extensions: Cbs<'a>,
}

impl ParsedServerHello<'_> {
    /// is_hello_retry_request.
    pub fn is_hello_retry_request(&self) -> bool {
        self.random == K_HELLO_RETRY_REQUEST
    }
}

fn decode_error() -> SslError {
    SslError::alert(Reason::DECODE_ERROR, SSL_AD_DECODE_ERROR)
}

/// ssl_parse_server_hello. TLS 1.2 lets an empty extensions block be omitted, and TLS 1.3 never omits it, so
/// both read alike.
pub fn ssl_parse_server_hello(msg: &SslMessage) -> Result<ParsedServerHello<'_>, SslError> {
    if msg.msg_type != SSL3_MT_SERVER_HELLO {
        return Err(SslError::alert(
            Reason::UNEXPECTED_MESSAGE,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    let mut body = Cbs::new(msg.body());
    let (
        Some(legacy_version),
        Some(random),
        Some(session_id),
        Some(cipher_suite),
        Some(compression_method),
    ) = (
        body.get_u16(),
        body.get_bytes(32),
        body.get_u8_length_prefixed(),
        body.get_u16(),
        body.get_u8(),
    )
    else {
        return Err(decode_error());
    };
    if session_id.len() > SSL3_SESSION_ID_SIZE {
        return Err(decode_error());
    }
    let extensions = if body.is_empty() {
        Cbs::new(&[])
    } else {
        body.get_u16_length_prefixed().ok_or_else(decode_error)?
    };
    if !body.is_empty() {
        return Err(decode_error());
    }
    Ok(ParsedServerHello {
        raw: &msg.raw,
        legacy_version,
        random,
        session_id: session_id.data(),
        cipher_suite,
        compression_method,
        extensions,
    })
}

/// parse_server_version: supported_versions' selection when the legacy version is TLS 1.2, else the legacy
/// version itself; then ssl_supports_version over the configured range (RFC 8446 §4.2.1 Supported Versions).
pub fn parse_server_version(
    server_hello: &ParsedServerHello,
    context: &SslContextConfig,
) -> Result<u16, SslError> {
    let version = if server_hello.legacy_version != TLS1_2_VERSION {
        server_hello.legacy_version
    } else {
        let [supported_versions] = ssl_parse_extensions(
            server_hello.extensions,
            [SslExtension::new(ext::SUPPORTED_VERSIONS)],
            true,
        )?;
        match supported_versions {
            None => server_hello.legacy_version,
            Some(mut data) => {
                let v = data.get_u16().ok_or_else(decode_error)?;
                if !data.is_empty() {
                    return Err(decode_error());
                }
                v
            }
        }
    };
    if !(context.version_min..=context.version_max).contains(&version) {
        return Err(SslError::alert(
            Reason::UNSUPPORTED_PROTOCOL,
            SSL_AD_PROTOCOL_VERSION,
        ));
    }
    Ok(version)
}

/// parse_server_hello_tls13: RFC 8446 fixes a TLS 1.3 ServerHello's legacy_version at TLS 1.2, its
/// compression at null, its legacy_session_id_echo at the ClientHello's `session_id` (Appendix D.4), and it
/// always carries extensions.
pub fn parse_server_hello_tls13<'a>(
    msg: &'a SslMessage,
    session_id: &[u8],
) -> Result<ParsedServerHello<'a>, SslError> {
    let sh = ssl_parse_server_hello(msg)?;
    if sh.legacy_version != TLS1_2_VERSION
        || sh.compression_method != 0
        || sh.session_id != session_id
        || sh.extensions.is_empty()
    {
        return Err(decode_error());
    }
    Ok(sh)
}

/// do_start_connect, after the ClientHello was built: it enters the transcript and the first flight.
fn do_start_connect(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    hs.transcript.update(&hs.hello.message);
    s3.add_message(&hs.hello.message)?;
    hs.state = ClientState::ReadServerHello;
    Ok(Wait::Flush)
}

/// do_read_server_hello: the server's version choice fixes the record version and the handshake to run. A TLS
/// 1.3 ServerHello stays held for tls13_client.rs's first state; a TLS 1.2 one is read here: no downgrade
/// sentinel (Chrome's maximum is TLS 1.3), a suite this client offers, the session ID (an echo resumes the
/// offered session, whose suite and extended_master_secret must match), null compression, then the
/// extensions.
fn do_read_server_hello(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadServerHello);
    };
    let server_hello = ssl_parse_server_hello(&msg)?;
    let version = parse_server_version(&server_hello, &hs.context)?;
    if s3.initial_handshake_complete {
        // A renegotiation keeps the connection's version.
        if s3.version() != Some(version) {
            return Err(SslError::alert(
                Reason::WRONG_SSL_VERSION,
                SSL_AD_PROTOCOL_VERSION,
            ));
        }
    } else {
        s3.set_version(version);
    }
    if version >= TLS1_3_VERSION {
        hs.state = ClientState::Tls13;
        return Ok(Wait::Ok);
    }

    // The TLS 1.3 shares and PSKs are no longer needed.
    hs.hello.key_shares.clear();
    hs.hello.pre_shared_keys.clear();
    s3.server_random.copy_from_slice(server_hello.random);
    if !s3.initial_handshake_complete && hs.context.version_max >= TLS1_3_VERSION {
        let suffix = &s3.server_random[24..];
        if [
            K_TLS12_DOWNGRADE_RANDOM,
            K_TLS13_DOWNGRADE_RANDOM,
            K_JDK11_DOWNGRADE_RANDOM,
        ]
        .iter()
        .any(|sentinel| suffix == sentinel)
        {
            return Err(SslError::alert(
                Reason::TLS13_DOWNGRADE,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
    }
    let Some(cipher) = tls12_cipher(server_hello.cipher_suite) else {
        return Err(SslError::alert(
            Reason::WRONG_CIPHER_RETURNED,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    };
    hs.new_cipher = Some(cipher.id);
    if !hs.hello.session_id.is_empty() && server_hello.session_id == hs.hello.session_id {
        // An echo resumes the offered session. Without one it was the compatibility-mode placeholder, and the
        // server claims a session it cannot hold (crbug.com/796910).
        let Some(session) = &hs.session else {
            return Err(SslError::alert(
                Reason::SERVER_ECHOED_INVALID_SESSION_ID,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        };
        if session.ssl_version != version {
            return Err(SslError::alert(
                Reason::OLD_SESSION_VERSION_NOT_RETURNED,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        if session.cipher != cipher.id {
            return Err(SslError::alert(
                Reason::OLD_SESSION_CIPHER_NOT_RETURNED,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        // ssl_session_is_context_valid: a client's session ID context is empty, as Chrome sets none.
        if !session.sid_ctx.is_empty() {
            return Err(SslError::alert(
                Reason::ATTEMPT_TO_REUSE_SESSION_IN_DIFFERENT_CONTEXT,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        s3.session_reused = true;
    } else {
        // ssl_get_new_session, with the server's session ID (empty when it will not cache, or will send a
        // ticket).
        hs.session = None;
        hs.new_session = Some(SslSession {
            ssl_version: TLS1_2_VERSION,
            cipher: cipher.id,
            time: (hs.current_time)(),
            session_id: server_hello.session_id.to_vec(),
            timeout: CHROME_SESSION_TIMEOUT,
            auth_timeout: CHROME_SESSION_TIMEOUT,
            ..SslSession::default()
        });
    }
    hs.transcript.init_hash(cipher.prf);
    hs.transcript.update(&msg.raw);
    // A resumption has no CertificateRequest, so no client CertificateVerify signs the buffer.
    if s3.session_reused {
        hs.transcript.free_buffer();
    }
    if server_hello.compression_method != 0 {
        return Err(SslError::alert(
            Reason::UNSUPPORTED_COMPRESSION_ALGORITHM,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    ssl_parse_serverhello_tlsext(hs, s3, server_hello.extensions)?;
    if let Some(session) = &hs.session
        && hs.extended_master_secret != session.extended_master_secret
    {
        return Err(SslError::alert(
            if session.extended_master_secret {
                Reason::RESUMED_EMS_SESSION_WITHOUT_EMS_EXTENSION
            } else {
                Reason::RESUMED_NON_EMS_SESSION_WITH_EMS_EXTENSION
            },
            SSL_AD_HANDSHAKE_FAILURE,
        ));
    }
    s3.next_message();
    hs.state = if s3.session_reused {
        ClientState::ReverifyServerCertificate
    } else {
        ClientState::ReadServerCertificate
    };
    Ok(Wait::Ok)
}

/// do_reverify_server_certificate: Chrome verifies a resumed session's chain again (reverify_on_resume).
fn do_reverify_server_certificate(hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if ssl_reverify_peer_cert(hs)? == Verify::Retry {
        return Ok(Wait::CertificateVerify);
    }
    hs.state = ClientState::ReadSessionTicket;
    Ok(Wait::Ok)
}

/// The suite the server chose (equal to a resumed session's), whose kCiphers row every TLS 1.2 state reads.
fn new_cipher(hs: &SslHandshake) -> SslCipher {
    tls12_cipher(hs.new_cipher.expect("chosen at ServerHello"))
        .expect("the server's suite was checked at ServerHello")
}

/// do_read_server_certificate (RFC 5246 §7.4.2): a non-empty chain with nothing after it, whose leaf suits the
/// suite. Every suite Chrome offers authenticates by certificate.
fn do_read_server_certificate(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    ssl_check_message_type(&msg, SSL3_MT_CERTIFICATE)?;
    hs.transcript.update(&msg.raw);
    let mut body = Cbs::new(msg.body());
    let (certs, pubkey) = ssl_parse_cert_chain(&mut body)?;
    let Some(pubkey) = pubkey.filter(|_| body.is_empty()) else {
        return Err(decode_error());
    };
    ssl_check_leaf_certificate(hs, new_cipher(hs).auth, &pubkey)?;
    hs.peer_pubkey = Some(pubkey);
    hs.new_session().certs = certs;
    s3.next_message();
    hs.state = ClientState::ReadCertificateStatus;
    Ok(Wait::Ok)
}

/// do_read_certificate_status (RFC 6066 §8): only after status_request, and optional even then; an OCSP
/// response that is not empty.
fn do_read_certificate_status(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if !hs.certificate_status_expected {
        hs.state = ClientState::VerifyServerCertificate;
        return Ok(Wait::Ok);
    }
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    if msg.msg_type != SSL3_MT_CERTIFICATE_STATUS {
        hs.state = ClientState::VerifyServerCertificate;
        return Ok(Wait::Ok);
    }
    hs.transcript.update(&msg.raw);
    let mut body = Cbs::new(msg.body());
    let (Some(TLSEXT_STATUSTYPE_OCSP), Some(response)) =
        (body.get_u8(), body.get_u24_length_prefixed())
    else {
        return Err(decode_error());
    };
    if response.is_empty() || !body.is_empty() {
        return Err(decode_error());
    }
    hs.new_session().ocsp_response = Some(response.data().to_vec());
    s3.next_message();
    hs.state = ClientState::VerifyServerCertificate;
    Ok(Wait::Ok)
}

/// do_verify_server_certificate: ssl_verify_peer_cert, which waits on the verifier until it answers.
fn do_verify_server_certificate(s3: &Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if ssl_verify_peer_cert(s3, hs)? == Verify::Retry {
        return Ok(Wait::CertificateVerify);
    }
    hs.state = ClientState::ReadServerKeyExchange;
    Ok(Wait::Ok)
}

/// do_read_server_key_exchange (RFC 8422 §5.4 Server Key Exchange): required for ECDHE and refused for static
/// RSA; a named curve this client supports at TLS 1.2 and its point, signed with an algorithm this client lists
/// over client_random, server_random and the parameters.
fn do_read_server_key_exchange(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    let cipher = new_cipher(hs);
    if msg.msg_type != SSL3_MT_SERVER_KEY_EXCHANGE {
        if cipher.mkey == KeyExchange::Ecdhe {
            return Err(unexpected_message());
        }
        hs.state = ClientState::ReadCertificateRequest;
        return Ok(Wait::Ok);
    }
    hs.transcript.update(&msg.raw);
    if cipher.mkey != KeyExchange::Ecdhe {
        return Err(unexpected_message());
    }
    let mut body = Cbs::new(msg.body());
    let (Some(NAMED_CURVE_TYPE), Some(group_id), Some(point)) =
        (body.get_u8(), body.get_u16(), body.get_u8_length_prefixed())
    else {
        return Err(decode_error());
    };
    if !tls1_check_group_id(hs, TLS1_2_VERSION, group_id) {
        return Err(SslError::alert(
            Reason::WRONG_CURVE,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    hs.new_session().group_id = group_id;
    hs.peer_key = point.data().to_vec();
    let parameters = &msg.body()[..msg.body().len() - body.len()];

    let sigalg = body.get_u16().ok_or_else(decode_error)?;
    tls12_check_peer_sigalg(hs, TLS1_2_VERSION, sigalg)?;
    hs.new_session().peer_signature_algorithm = sigalg;
    let signature = body
        .get_u16_length_prefixed()
        .filter(|_| body.is_empty())
        .ok_or_else(decode_error)?;
    let signed = [
        hs.hello.client_random.as_slice(),
        &s3.server_random,
        parameters,
    ]
    .concat();
    let key = hs
        .peer_pubkey
        .as_ref()
        .expect("checked by tls12_check_peer_sigalg");
    if !ssl_public_key_verify(key, sigalg, TLS1_2_VERSION, signature.data(), &signed) {
        return Err(SslError::alert(Reason::BAD_SIGNATURE, SSL_AD_DECRYPT_ERROR));
    }
    s3.next_message();
    hs.state = ClientState::ReadCertificateRequest;
    Ok(Wait::Ok)
}

/// do_read_certificate_request (RFC 5246 §7.4.4): optional; certificate types, signature algorithms and CA
/// names. Without one, the buffered transcript a client CertificateVerify would sign is freed.
fn do_read_certificate_request(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    if msg.msg_type == SSL3_MT_SERVER_HELLO_DONE {
        hs.transcript.free_buffer();
        hs.state = ClientState::ReadServerHelloDone;
        return Ok(Wait::Ok);
    }
    ssl_check_message_type(&msg, SSL3_MT_CERTIFICATE_REQUEST)?;
    hs.transcript.update(&msg.raw);
    let mut body = Cbs::new(msg.body());
    // The certificate types decide only which credential answers, and this client has none to choose.
    body.get_u8_length_prefixed().ok_or_else(decode_error)?;
    match body.get_u16_length_prefixed() {
        Some(sigalgs) if tls1_parse_peer_sigalgs(hs, sigalgs) => {}
        _ => return Err(decode_error()),
    }
    hs.ca_names = ssl_parse_ca_list(&mut body)?;
    if !body.is_empty() {
        return Err(decode_error());
    }
    hs.cert_request = true;
    s3.next_message();
    hs.state = ClientState::ReadServerHelloDone;
    Ok(Wait::Ok)
}

/// do_read_server_hello_done: empty, and the end of the server's flight.
fn do_read_server_hello_done(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    ssl_check_message_type(&msg, SSL3_MT_SERVER_HELLO_DONE)?;
    hs.transcript.update(&msg.raw);
    if !msg.body().is_empty() {
        return Err(decode_error());
    }
    if s3.has_unprocessed_handshake_data() {
        return Err(SslError::alert(
            Reason::EXCESS_HANDSHAKE_DATA,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    s3.next_message();
    hs.state = ClientState::SendClientCertificate;
    Ok(Wait::Ok)
}

/// do_send_client_certificate: answered only when the server asked, as tls13_client.rs answers: the person's
/// choice, which here is always to send none (an empty certificate_list, so no CertificateVerify follows and
/// the buffered transcript is freed), or a stop to ask.
fn do_send_client_certificate(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if !hs.cert_request {
        hs.state = ClientState::SendClientKeyExchange;
        return Ok(Wait::Ok);
    }
    s3.certificate_requested = true;
    if !hs.config.send_client_cert {
        return Ok(Wait::X509Lookup);
    }
    hs.transcript.free_buffer();
    let msg = handshake_message(SSL3_MT_CERTIFICATE, |c| c.add_u24_length_prefixed(|_| {}));
    hs.transcript.update(&msg);
    s3.add_message(&msg)?;
    hs.state = ClientState::SendClientKeyExchange;
    Ok(Wait::Ok)
}

/// do_send_client_key_exchange (RFC 5246 §7.4.7): the leaf's KeyUsage must allow the suite's use of its key;
/// static RSA encrypts a premaster secret of the ClientHello's version and 46 random bytes under it (RFC 8017
/// §7.2 RSAES-PKCS1-v1_5), ECDHE sends a fresh share in the server's group (RFC 8422 §5.7). The master secret
/// follows, over the transcript through this message when extended_master_secret was negotiated.
fn do_send_client_key_exchange(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let cipher = new_cipher(hs);
    let leaf = &hs.new_session.as_ref().expect("made at ServerHello").certs[0];
    let intended_use = match cipher.mkey {
        KeyExchange::Rsa => KeyUsage::KeyEncipherment,
        KeyExchange::Ecdhe => KeyUsage::DigitalSignature,
    };
    // BoringSSL fails here without an alert.
    ssl_cert_check_key_usage(leaf, intended_use).map_err(|e| {
        SslError::no_alert(match e {
            KeyUsageError::CannotParseLeafCert => Reason::CANNOT_PARSE_LEAF_CERT,
            KeyUsageError::KeyUsageBitIncorrect => Reason::KEY_USAGE_BIT_INCORRECT,
        })
    })?;

    let mut body = Cbb::new();
    let premaster = match cipher.mkey {
        KeyExchange::Rsa => {
            let Some(PeerKey::Rsa(rsa)) = hs.peer_pubkey.as_ref() else {
                unreachable!("ssl_check_leaf_certificate admitted only an RSA key for {cipher:?}")
            };
            let mut pms = vec![0u8; SSL_MAX_MASTER_KEY_LENGTH];
            // hs->client_version: TLS 1.2 whenever TLS 1.2 is offered.
            pms[..2].copy_from_slice(&TLS1_2_VERSION.to_be_bytes());
            hs.rng.fill_bytes(&mut pms[2..]);
            let encrypted = rsa_encrypt_pkcs1(rsa, &mut *hs.rng, &pms)
                .expect("a key of 512 bits or more holds a 48-byte PKCS#1 v1.5 message");
            body.add_u16_length_prefixed(|c| c.add_bytes(&encrypted))
                .expect("a ciphertext under a modulus of at most 16384 bits, the key parser's bound, fits a u16 prefix");
            pms
        }
        KeyExchange::Ecdhe => {
            let group_id = hs.new_session().group_id;
            let (public, secret) = SslKeyShare::encap(group_id, &hs.peer_key, &mut *hs.rng)?;
            body.add_u8_length_prefixed(|c| c.add_bytes(&public))
                .expect("an ECDHE share of a TLS 1.2 group fits a u8 prefix");
            hs.peer_key = Vec::new();
            secret
        }
    };
    let msg = handshake_message(SSL3_MT_CLIENT_KEY_EXCHANGE, |c| {
        c.add_bytes(&body.into_bytes())
    });
    hs.transcript.update(&msg);
    s3.add_message(&msg)?;
    let master = tls1_generate_master_secret(hs, s3, &premaster);
    let extended_master_secret = hs.extended_master_secret;
    let session = hs.new_session();
    session.secret = master;
    session.extended_master_secret = extended_master_secret;
    // do_send_client_certificate_verify passes: no credential signs.
    hs.state = ClientState::SendClientFinished;
    Ok(Wait::Ok)
}

/// do_send_client_finished: ChangeCipherSpec, the client write keys, and the Finished (ssl_send_finished),
/// whose verify_data renegotiation_info binds.
fn do_send_client_finished(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    s3.add_change_cipher_spec()?;
    tls1_change_cipher_state(s3, hs, Direction::Seal)?;
    let finished = tls12_finished_mac(hs, &hs.handshake_session().secret, false);
    s3.previous_client_finished = finished.clone();
    let msg = handshake_message(SSL3_MT_FINISHED, |c| c.add_bytes(&finished));
    hs.transcript.update(&msg);
    s3.add_message(&msg)?;
    hs.state = ClientState::FinishFlight;
    Ok(Wait::Flush)
}

/// can_false_start: TLS 1.2 with ECDHE and an AEAD, the strongest settings before TLS 1.3 (the ServerHello
/// downgrade sentinel guards the step from TLS 1.3), and ALPN negotiated, which BoringSSL requires unless
/// false_start_allowed_without_alpn is set, as Chrome does not.
fn can_false_start(s3: &Ssl3State, cipher: SslCipher) -> bool {
    cipher.mkey == KeyExchange::Ecdhe && cipher.aead && !s3.alpn_selected.is_empty()
}

/// do_finish_flight: a resumption's flight is its last. With SSL_MODE_ENABLE_FALSE_START, which Chrome sets, a
/// full handshake reports completion before the server's Finished where can_false_start allows, and
/// application data may follow.
fn do_finish_flight(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if s3.session_reused {
        hs.state = ClientState::FinishClientHandshake;
        return Ok(Wait::Ok);
    }
    hs.state = ClientState::ReadSessionTicket;
    // No False Start on renegotiation.
    if !s3.initial_handshake_complete && can_false_start(s3, new_cipher(hs)) {
        hs.in_false_start = true;
        hs.can_early_write = true;
        return Ok(Wait::EarlyReturn);
    }
    Ok(Wait::Ok)
}

/// do_read_session_ticket (RFC 5077 §3.3 NewSessionTicket): only after the session_ticket extension. An empty
/// ticket withdraws it; otherwise the session carries the ticket, its lifetime hint and the session ID
/// OpenSSL's convention derives from it. A resumption's new ticket goes in a copy of the resumed session,
/// which stays as it was.
fn do_read_session_ticket(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if !hs.ticket_expected {
        hs.state = ClientState::ProcessChangeCipherSpec;
        return Ok(Wait::ReadChangeCipherSpec);
    }
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    ssl_check_message_type(&msg, SSL3_MT_NEW_SESSION_TICKET)?;
    hs.transcript.update(&msg.raw);
    let mut body = Cbs::new(msg.body());
    let (Some(lifetime_hint), Some(ticket)) = (body.get_u32(), body.get_u16_length_prefixed())
    else {
        return Err(decode_error());
    };
    if !body.is_empty() {
        return Err(decode_error());
    }
    if ticket.is_empty() {
        hs.ticket_expected = false;
    } else {
        if let Some(resumed) = &hs.session {
            debug_assert!(hs.new_session.is_none(), "a resumption makes no session");
            hs.new_session = Some(resumed.clone());
        }
        // The lifetime hint is measured from when the ticket was issued.
        let now = (hs.current_time)();
        let session = hs.new_session();
        ssl_session_rebase_time(session, now);
        session.ticket = ticket.data().to_vec();
        session.ticket_lifetime_hint = lifetime_hint;
        session.session_id = sha256(ticket.data()).to_vec();
    }
    s3.next_message();
    hs.state = ClientState::ProcessChangeCipherSpec;
    Ok(Wait::ReadChangeCipherSpec)
}

/// do_process_change_cipher_spec: the server's ChangeCipherSpec was read; its write keys open what follows.
fn do_process_change_cipher_spec(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    tls1_change_cipher_state(s3, hs, Direction::Open)?;
    hs.state = ClientState::ReadServerFinished;
    Ok(Wait::Ok)
}

/// do_read_server_finished (ssl_get_finished): the server's verify_data over the transcript before it,
/// compared in constant time; the Finished ends the flight.
fn do_read_server_finished(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    ssl_check_message_type(&msg, SSL3_MT_FINISHED)?;
    let expected = tls12_finished_mac(hs, &hs.handshake_session().secret, true);
    hs.transcript.update(&msg.raw);
    if !Cbs::new(msg.body()).mem_equal(&expected) {
        return Err(SslError::alert(
            Reason::DIGEST_CHECK_FAILED,
            SSL_AD_DECRYPT_ERROR,
        ));
    }
    s3.previous_server_finished = expected;
    if s3.has_unprocessed_handshake_data() {
        return Err(SslError::alert(
            Reason::EXCESS_HANDSHAKE_DATA,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    s3.next_message();
    hs.state = if s3.session_reused {
        ClientState::SendClientFinished
    } else {
        ClientState::FinishClientHandshake
    };
    Ok(Wait::Ok)
}

fn unexpected_message() -> SslError {
    SslError::alert(Reason::UNEXPECTED_MESSAGE, SSL_AD_UNEXPECTED_MESSAGE)
}

/// do_finish_client_handshake: the record layer leaves the handshake and the new session is established, or
/// the resumed one when no ticket renewed it.
fn do_finish_client_handshake(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    s3.on_handshake_complete();
    // Renegotiations do not participate in session resumption.
    hs.has_new_session = hs.new_session.is_some() && !s3.initial_handshake_complete;
    s3.initial_handshake_complete = true;
    s3.established_session = Some(
        hs.new_session
            .take()
            .or_else(|| hs.session.take())
            .expect("a completed handshake made or resumed a session"),
    );
    hs.in_false_start = false;
    hs.state = ClientState::Done;
    Ok(Wait::Ok)
}

/// ssl_client_handshake: runs states until one waits; Ok(Wait::Ok) once the handshake is done.
pub fn ssl_client_handshake(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    loop {
        let wait = match hs.state {
            ClientState::StartConnect => do_start_connect(s3, hs)?,
            ClientState::ReadServerHello => do_read_server_hello(s3, hs)?,
            ClientState::Tls13 => {
                let wait = tls13_client_handshake(s3, hs)?;
                if wait == Wait::Ok {
                    hs.state = ClientState::FinishClientHandshake;
                }
                wait
            }
            ClientState::ReverifyServerCertificate => do_reverify_server_certificate(hs)?,
            ClientState::ReadServerCertificate => do_read_server_certificate(s3, hs)?,
            ClientState::ReadCertificateStatus => do_read_certificate_status(s3, hs)?,
            ClientState::VerifyServerCertificate => do_verify_server_certificate(s3, hs)?,
            ClientState::ReadServerKeyExchange => do_read_server_key_exchange(s3, hs)?,
            ClientState::ReadCertificateRequest => do_read_certificate_request(s3, hs)?,
            ClientState::ReadServerHelloDone => do_read_server_hello_done(s3, hs)?,
            ClientState::SendClientCertificate => do_send_client_certificate(s3, hs)?,
            ClientState::SendClientKeyExchange => do_send_client_key_exchange(s3, hs)?,
            ClientState::SendClientFinished => do_send_client_finished(s3, hs)?,
            ClientState::FinishFlight => do_finish_flight(s3, hs)?,
            ClientState::ReadSessionTicket => do_read_session_ticket(s3, hs)?,
            ClientState::ProcessChangeCipherSpec => do_process_change_cipher_spec(s3, hs)?,
            ClientState::ReadServerFinished => do_read_server_finished(s3, hs)?,
            ClientState::FinishClientHandshake => do_finish_client_handshake(s3, hs)?,
            ClientState::Done => return Ok(Wait::Ok),
        };
        if wait != Wait::Ok {
            return Ok(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::ssl_config::TLS1_3_VERSION;

    fn message(body: &[u8]) -> SslMessage {
        let mut raw = vec![
            SSL3_MT_SERVER_HELLO,
            0,
            (body.len() >> 8) as u8,
            body.len() as u8,
        ];
        raw.extend_from_slice(body);
        SslMessage {
            msg_type: SSL3_MT_SERVER_HELLO,
            raw,
        }
    }

    fn body(version: u16, random: [u8; 32], extensions: Option<&[u8]>) -> Vec<u8> {
        let mut b = version.to_be_bytes().to_vec();
        b.extend_from_slice(&random);
        b.push(32);
        b.extend_from_slice(&[0x55; 32]);
        b.extend_from_slice(&[0x13, 0x01, 0]);
        if let Some(e) = extensions {
            b.extend_from_slice(&(e.len() as u16).to_be_bytes());
            b.extend_from_slice(e);
        }
        b
    }

    /// RFC 8448 §3's ServerHello (the 90-byte message inside its 95-byte record): TLS 1.3 by supported_versions,
    /// TLS_AES_128_GCM_SHA256, an empty session ID echo, so the TLS 1.3 checks refuse it for a client that sent
    /// one and accept it for a client that sent none.
    #[test]
    fn rfc8448_server_hello() {
        let raw = (0..180)
            .step_by(2)
            .map(|i| {
                u8::from_str_radix(
                    &"020000560303a6af06a4121860dc5e6e60249cd34c95930c8ac5cb1434dac155772ed3e2692800130100002e00330024001d0020c9828876112095fe66762bdbf7c672e156d6cc253b833df1dd69b1b04e751f0f002b00020304"[i..i + 2],
                    16,
                )
                .unwrap()
            })
            .collect::<Vec<u8>>();
        let msg = SslMessage { msg_type: 2, raw };
        let sh = ssl_parse_server_hello(&msg).unwrap();
        assert_eq!((sh.cipher_suite, sh.session_id.len()), (0x1301, 0));
        assert!(!sh.is_hello_retry_request());
        assert_eq!(
            parse_server_version(&sh, &SslContextConfig::chrome()),
            Ok(TLS1_3_VERSION)
        );
        assert!(parse_server_hello_tls13(&msg, &[]).is_ok());
        assert_eq!(
            parse_server_hello_tls13(&msg, &[0x55; 32]),
            Err(decode_error())
        );
    }

    #[test]
    fn versions() {
        let c = SslContextConfig::chrome();
        let tls12 = message(&body(TLS1_2_VERSION, [1; 32], None));
        assert_eq!(
            parse_server_version(&ssl_parse_server_hello(&tls12).unwrap(), &c),
            Ok(TLS1_2_VERSION)
        );
        let tls11 = message(&body(0x0302, [1; 32], None));
        assert_eq!(
            parse_server_version(&ssl_parse_server_hello(&tls11).unwrap(), &c),
            Err(SslError::alert(
                Reason::UNSUPPORTED_PROTOCOL,
                SSL_AD_PROTOCOL_VERSION
            ))
        );
        let bad = message(&body(
            TLS1_2_VERSION,
            [1; 32],
            Some(&[0, 43, 0, 3, 3, 4, 0]),
        ));
        assert_eq!(
            parse_server_version(&ssl_parse_server_hello(&bad).unwrap(), &c),
            Err(decode_error())
        );
        let hrr = message(&body(
            TLS1_2_VERSION,
            K_HELLO_RETRY_REQUEST,
            Some(&[0, 43, 0, 2, 3, 4]),
        ));
        let sh = parse_server_hello_tls13(&hrr, &[0x55; 32]).unwrap();
        assert!(sh.is_hello_retry_request());
        assert_eq!(parse_server_version(&sh, &c), Ok(TLS1_3_VERSION));
    }

    #[test]
    fn malformed() {
        let ok = body(TLS1_2_VERSION, [1; 32], Some(&[]));
        assert!(ssl_parse_server_hello(&message(&ok)).is_ok());
        for cut in [1, 30, 40, ok.len() - 1] {
            assert_eq!(
                ssl_parse_server_hello(&message(&ok[..cut])),
                Err(decode_error()),
                "cut at {cut}"
            );
        }
        let mut trailing = ok.clone();
        trailing.push(0);
        assert_eq!(
            ssl_parse_server_hello(&message(&trailing)),
            Err(decode_error())
        );
        let mut long_id = ok.clone();
        long_id[34] = 33;
        assert_eq!(
            ssl_parse_server_hello(&message(&long_id)),
            Err(decode_error())
        );
        let wrong_type = SslMessage {
            msg_type: 11,
            raw: vec![11, 0, 0, 0],
        };
        assert_eq!(
            ssl_parse_server_hello(&wrong_type),
            Err(SslError::alert(
                Reason::UNEXPECTED_MESSAGE,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
    }
}

/// TLS 1.2 handshakes against a server written from RFC 5246's messages: RFC 8448 §2's RSA key or a P-256 key in
/// minimal certificates, an X25519 ServerKeyExchange, and the client's real ClientHello. The node and OpenSSL
/// oracle (testing/tls_server_oracle.mjs) checks the same states against a real server; these rows check the
/// refusals a conforming server never provokes, each with BoringSSL's reason and alert.
#[cfg(test)]
mod tls12_tests {
    use super::*;
    use crate::crypto::curve25519::curve25519::{x25519, x25519_public_from_private};
    use crate::crypto::fipsmodule::digest::EvpMd;
    use crate::ssl::client_hello::{Platform, client_hello};
    use crate::ssl::handshake::CertVerifyResult;
    use crate::ssl::ssl_aead_ctx::SslAeadContext;
    use crate::ssl::ssl_config::SslConfig;
    use crate::ssl::ssl_lib::{HandshakeStatus, ReadStatus, Ssl};
    use crate::ssl::t1_enc::tls1_prf;
    use crate::ssl::tls_record::{
        SSL_AD_CERTIFICATE_UNKNOWN, SSL_AD_NO_RENEGOTIATION, SSL_AD_UNSUPPORTED_EXTENSION,
    };
    use crate::ssl::{ParsedClientHello, test_vector};
    use crate::test::rsa_private::RsaPrivateKey;
    use rand_core::CryptoRng;

    const MESSAGES: &str = include_str!("testdata/rfc8448_simple_1rtt_messages.txt");

    fn rng() -> Box<dyn CryptoRng + Send> {
        Box::new(rand_core::UnwrapErr(getrandom::SysRng))
    }

    fn der(tag: u8, body: &[u8]) -> Vec<u8> {
        let mut v = vec![tag];
        match body.len() {
            n @ 0..128 => v.push(n as u8),
            n @ 128..256 => v.extend([0x81, n as u8]),
            n => v.extend([0x82, (n >> 8) as u8, n as u8]),
        }
        v.extend(body);
        v
    }

    /// A Certificate whose TBSCertificate holds only what ssl_cert reads: version, serial, the four skipped
    /// fields (empty), `spki`, and `extensions` if any.
    fn certificate_der(spki: &[u8], extensions: Option<&[u8]>) -> Vec<u8> {
        let mut tbs = der(0xa0, &der(0x02, &[2]));
        tbs.extend(der(0x02, &[1]));
        for _ in 0..4 {
            tbs.extend(der(0x30, &[]));
        }
        tbs.extend(spki);
        if let Some(e) = extensions {
            tbs.extend(der(0xa3, &der(0x30, e)));
        }
        let mut cert = der(0x30, &tbs);
        cert.extend(der(0x30, &[]));
        cert.extend(der(0x03, &[0]));
        der(0x30, &cert)
    }

    /// RFC 8448 §2's server RSA key.
    fn rsa_key() -> RsaPrivateKey {
        let n = |name| test_vector(MESSAGES, name);
        RsaPrivateKey::new(
            &n("server_rsa_modulus"),
            &n("server_rsa_public_exponent"),
            &n("server_rsa_private_exponent"),
        )
    }

    fn rsa_spki() -> Vec<u8> {
        let int = |name| {
            let mut v = test_vector(MESSAGES, name);
            if v[0] & 0x80 != 0 {
                v.insert(0, 0);
            }
            der(0x02, &v)
        };
        let key = der(
            0x30,
            &[int("server_rsa_modulus"), int("server_rsa_public_exponent")].concat(),
        );
        let algorithm = der(
            0x30,
            &[
                der(
                    0x06,
                    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01],
                ),
                vec![0x05, 0x00],
            ]
            .concat(),
        );
        der(
            0x30,
            &[algorithm, der(0x03, &[&[0][..], &key].concat())].concat(),
        )
    }

    fn ec_spki(curve_oid: &[u8], point: &[u8]) -> Vec<u8> {
        let algorithm = der(
            0x30,
            &[
                der(0x06, &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]),
                der(0x06, curve_oid),
            ]
            .concat(),
        );
        der(
            0x30,
            &[algorithm, der(0x03, &[&[0][..], point].concat())].concat(),
        )
    }

    const PRIME256V1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
    const SECP521R1: &[u8] = &[0x2b, 0x81, 0x04, 0x00, 0x23];

    fn p256_key() -> p256::ecdsa::SigningKey {
        p256::ecdsa::SigningKey::from_slice(&[7u8; 32]).unwrap()
    }

    fn p256_cert(compressed: bool) -> Vec<u8> {
        let point = p256_key().verifying_key().to_sec1_point(compressed);
        certificate_der(&ec_spki(PRIME256V1, point.as_bytes()), None)
    }

    fn record(content_type: u8, payload: &[u8]) -> Vec<u8> {
        let mut r = vec![content_type, 3, 3];
        r.extend((payload.len() as u16).to_be_bytes());
        r.extend(payload);
        r
    }

    /// What the server signs or proves its messages with.
    enum ServerKey {
        Rsa,
        P256,
    }

    /// One handshake: the client, its ClientHello, the server's randomness and X25519 share, and the transcript.
    struct Peer {
        ssl: Ssl,
        client_random: [u8; 32],
        client_session_id: Vec<u8>,
        server_random: [u8; 32],
        ecdhe: [u8; 32],
        transcript: Vec<u8>,
        /// After finish: the opener of the client's records, and both sides' verify_data.
        client_opener: Option<SslAeadContext>,
        verify_data: (Vec<u8>, Vec<u8>),
    }

    impl Peer {
        fn new(alpn: bool) -> Self {
            Self::offering(alpn, None)
        }

        /// A client offering the zone's `session`.
        fn offering(alpn: bool, session: Option<SslSession>) -> Self {
            let context = SslContextConfig::chrome();
            let mut config = SslConfig::https();
            config.session = session;
            if !alpn {
                config.alpn_protos.clear();
                config.application_settings.clear();
            }
            let platform = Platform { aes_hardware: true };
            let mut r = rng();
            let mut clock = crate::ssl::test_clock();
            let hello = client_hello("server", &context, &config, platform, &mut *r, &mut *clock)
                .expect("the test's hello fits");
            let (client_random, client_session_id) =
                (hello.client_random, hello.session_id.clone());
            let transcript = hello.message.clone();
            let mut ssl =
                Ssl::connect_with_hello("server", context, config, platform, hello, r, clock);
            assert_eq!(ssl.do_handshake(), Ok(HandshakeStatus::WantRead));
            ssl.take_output();
            let mut server_random = [0x42u8; 32];
            server_random[0] = 1;
            Self {
                ssl,
                client_random,
                client_session_id,
                server_random,
                ecdhe: [9u8; 32],
                transcript,
                client_opener: None,
                verify_data: (Vec::new(), Vec::new()),
            }
        }

        /// The server's message: it enters the transcript and is returned as a plaintext record.
        fn send(&mut self, msg: Vec<u8>) -> Vec<u8> {
            self.transcript.extend(&msg);
            record(22, &msg)
        }

        fn server_hello(&mut self, suite: u16, extensions: &[(u16, &[u8])]) -> Vec<u8> {
            self.server_hello_with_id(&[0x33; 32], suite, extensions)
        }

        fn server_hello_with_id(
            &mut self,
            session_id: &[u8],
            suite: u16,
            extensions: &[(u16, &[u8])],
        ) -> Vec<u8> {
            let random = self.server_random;
            self.send(handshake_message(SSL3_MT_SERVER_HELLO, |c| {
                c.add_u16(TLS1_2_VERSION);
                c.add_bytes(&random);
                c.add_u8_length_prefixed(|c| c.add_bytes(session_id))
                    .unwrap();
                c.add_u16(suite);
                c.add_u8(0);
                c.add_u16_length_prefixed(|c| {
                    for (t, body) in extensions {
                        c.add_u16(*t);
                        c.add_u16_length_prefixed(|c| c.add_bytes(body)).unwrap();
                    }
                })
                .unwrap();
            }))
        }

        fn certificate(&mut self, chain: &[&[u8]]) -> Vec<u8> {
            self.send(handshake_message(SSL3_MT_CERTIFICATE, |c| {
                c.add_u24_length_prefixed(|c| {
                    for cert in chain {
                        c.add_u24_length_prefixed(|c| c.add_bytes(cert)).unwrap();
                    }
                })
            }))
        }

        /// An X25519 ServerKeyExchange signed by `key` with `sigalg`; `tamper` flips a signature bit.
        fn server_key_exchange(
            &mut self,
            group: u16,
            key: ServerKey,
            sigalg: u16,
            tamper: bool,
        ) -> Vec<u8> {
            let mut params = vec![NAMED_CURVE_TYPE];
            params.extend(group.to_be_bytes());
            let public = x25519_public_from_private(&self.ecdhe);
            params.push(public.len() as u8);
            params.extend(public);
            let signed = [&self.client_random[..], &self.server_random, &params].concat();
            let mut signature = match key {
                ServerKey::Rsa => {
                    rsa_key().sign_pkcs1(EvpMd::Sha256, &EvpMd::Sha256.digest(&signed))
                }
                ServerKey::P256 => {
                    use ecdsa::signature::Signer;
                    let sig: p256::ecdsa::Signature = p256_key().sign(&signed);
                    sig.to_der().as_bytes().to_vec()
                }
            };
            if tamper {
                *signature.last_mut().unwrap() ^= 1;
            }
            self.send(handshake_message(SSL3_MT_SERVER_KEY_EXCHANGE, |c| {
                c.add_bytes(&params);
                c.add_u16(sigalg);
                c.add_u16_length_prefixed(|c| c.add_bytes(&signature))
                    .unwrap();
            }))
        }

        fn server_hello_done(&mut self) -> Vec<u8> {
            self.send(handshake_message(SSL3_MT_SERVER_HELLO_DONE, |_| {}))
        }

        /// A conforming first flight for ECDHE_RSA_WITH_AES_128_GCM_SHA256 with `extensions`.
        fn rsa_flight(&mut self, extensions: &[(u16, &[u8])]) -> Vec<u8> {
            let cert = certificate_der(&rsa_spki(), None);
            [
                self.server_hello(0xc02f, extensions),
                self.certificate(&[&cert]),
                self.server_key_exchange(29, ServerKey::Rsa, 0x0401, false),
                self.server_hello_done(),
            ]
            .concat()
        }

        /// The ClientHello record another client wrote, in place of this peer's own: its random, session ID
        /// and message start the transcript the server's messages are computed over.
        fn adopt_hello(&mut self, hello: &[u8]) {
            assert_eq!(hello[0], 22, "one handshake record");
            let msg = &hello[5..];
            assert_eq!((msg[0], hello.len()), (1, 5 + msg.len()), "one ClientHello");
            self.client_random = msg[6..38].try_into().unwrap();
            self.client_session_id = msg[39..39 + usize::from(msg[38])].to_vec();
            self.transcript = msg.to_vec();
        }

        fn handshake(&mut self, input: &[u8]) -> Result<HandshakeStatus, SslError> {
            self.ssl.provide_input(input);
            self.ssl.do_handshake_trusting()
        }

        /// Reads the client's second flight (ClientKeyExchange, ChangeCipherSpec, the sealed Finished), checks
        /// its Finished, and returns the server's last flight: `ticket` as a NewSessionTicket if any, its
        /// ChangeCipherSpec and Finished (corrupted when `tamper`); and a sealer of the server's later records.
        fn finish(
            &mut self,
            ems: bool,
            suite: u16,
            tamper: bool,
            ticket: Option<&[u8]>,
        ) -> (Vec<u8>, SslAeadContext) {
            let out = self.ssl.take_output();
            self.finish_flight(&out, ems, suite, tamper, ticket)
        }

        /// finish, over the client's second flight `out` as written elsewhere than this peer's own Ssl.
        fn finish_flight(
            &mut self,
            out: &[u8],
            ems: bool,
            suite: u16,
            tamper: bool,
            ticket: Option<&[u8]>,
        ) -> (Vec<u8>, SslAeadContext) {
            let (cke_len, rest) = (usize::from(u16::from_be_bytes([out[3], out[4]])), &out[5..]);
            let cke = rest[..cke_len].to_vec();
            assert_eq!(cke[0], SSL3_MT_CLIENT_KEY_EXCHANGE);
            assert_eq!(&rest[cke_len..cke_len + 6], &[20, 3, 3, 0, 1, 1]);
            let sealed = &rest[cke_len + 6..];
            let client_public: [u8; 32] = cke[5..].try_into().unwrap();
            let premaster = x25519(&self.ecdhe, &client_public).expect("a contributory share");
            self.transcript.extend(&cke);
            let digest = tls12_cipher(suite).unwrap().prf;
            let master = if ems {
                tls1_prf(
                    digest,
                    48,
                    &premaster,
                    b"extended master secret",
                    &digest.digest(&self.transcript),
                    &[],
                )
            } else {
                tls1_prf(
                    digest,
                    48,
                    &premaster,
                    b"master secret",
                    &self.client_random,
                    &self.server_random,
                )
            };
            let (key_len, mac_len, iv_len) = SslAeadContext::tls12_key_lengths(suite);
            let block = tls1_prf(
                digest,
                2 * (key_len + mac_len + iv_len),
                &master,
                b"key expansion",
                &self.server_random,
                &self.client_random,
            );
            let (ck, sk) = (&block[..key_len], &block[key_len..2 * key_len]);
            let (civ, siv) = (
                &block[2 * key_len..2 * key_len + iv_len],
                &block[2 * key_len + iv_len..],
            );
            let mut client = SslAeadContext::tls12(suite, ck, &[], civ);
            let finished = client
                .open_tls12(22, TLS1_2_VERSION, &sealed[5..])
                .expect("the client's Finished opens under the client write key");
            let client_verify = tls1_prf(
                digest,
                12,
                &master,
                b"client finished",
                &digest.digest(&self.transcript),
                &[],
            );
            assert_eq!(finished[4..], client_verify[..], "the client's Finished");
            self.transcript.extend(&finished);
            let mut flight = Vec::new();
            if let Some(ticket) = ticket {
                flight = self.send(handshake_message(SSL3_MT_NEW_SESSION_TICKET, |c| {
                    c.add_u32(300);
                    c.add_u16_length_prefixed(|c| c.add_bytes(ticket)).unwrap();
                }));
            }
            let mut server_verify = tls1_prf(
                digest,
                12,
                &master,
                b"server finished",
                &digest.digest(&self.transcript),
                &[],
            );
            if tamper {
                server_verify[11] ^= 1;
            }
            self.client_opener = Some(client);
            self.verify_data = (client_verify, server_verify.clone());
            let mut server = SslAeadContext::tls12(suite, sk, &[], siv);
            let fin = handshake_message(SSL3_MT_FINISHED, |c| c.add_bytes(&server_verify));
            flight.extend([20, 3, 3, 0, 1, 1]);
            flight.extend(record(
                22,
                &server.seal_tls12(22, TLS1_2_VERSION, &fin).unwrap(),
            ));
            (flight, server)
        }
    }

    impl Peer {
        /// The record keys of `master` for these randoms: the client's and the server's sealers.
        fn keys(&self, master: &[u8], suite: u16) -> (SslAeadContext, SslAeadContext) {
            let digest = tls12_cipher(suite).unwrap().prf;
            let (key_len, mac_len, iv_len) = SslAeadContext::tls12_key_lengths(suite);
            assert_eq!(mac_len, 0, "the rows here use AEAD suites");
            let block = tls1_prf(
                digest,
                2 * (key_len + iv_len),
                master,
                b"key expansion",
                &self.server_random,
                &self.client_random,
            );
            let (ck, sk) = (&block[..key_len], &block[key_len..2 * key_len]);
            let (civ, siv) = (
                &block[2 * key_len..2 * key_len + iv_len],
                &block[2 * key_len + iv_len..],
            );
            (
                SslAeadContext::tls12(suite, ck, &[], civ),
                SslAeadContext::tls12(suite, sk, &[], siv),
            )
        }

        /// A resumption's server flight after its ServerHello: a NewSessionTicket if `ticket`, the
        /// ChangeCipherSpec and the Finished under `master`; and the client's Finished it then expects.
        fn resumed_flight(
            &mut self,
            master: &[u8],
            suite: u16,
            ticket: Option<&[u8]>,
        ) -> (Vec<u8>, Vec<u8>) {
            let digest = tls12_cipher(suite).unwrap().prf;
            let mut flight = Vec::new();
            if let Some(ticket) = ticket {
                flight = self.send(handshake_message(SSL3_MT_NEW_SESSION_TICKET, |c| {
                    c.add_u32(600);
                    c.add_u16_length_prefixed(|c| c.add_bytes(ticket)).unwrap();
                }));
            }
            let (_, mut server) = self.keys(master, suite);
            let verify = tls1_prf(
                digest,
                12,
                master,
                b"server finished",
                &digest.digest(&self.transcript),
                &[],
            );
            let fin = handshake_message(SSL3_MT_FINISHED, |c| c.add_bytes(&verify));
            self.transcript.extend(&fin);
            flight.extend([20, 3, 3, 0, 1, 1]);
            flight.extend(record(
                22,
                &server.seal_tls12(22, TLS1_2_VERSION, &fin).unwrap(),
            ));
            let client = tls1_prf(
                digest,
                12,
                master,
                b"client finished",
                &digest.digest(&self.transcript),
                &[],
            );
            (flight, client)
        }
    }

    /// A TLS 1.2 session as the zone would hand it back: `ticket` or, without one, `id`.
    fn cached_session(suite: u16, ems: bool, id: &[u8], ticket: &[u8]) -> SslSession {
        SslSession {
            ssl_version: TLS1_2_VERSION,
            cipher: suite,
            secret: vec![0x61; 48],
            session_id: id.to_vec(),
            ticket: ticket.to_vec(),
            extended_master_secret: ems,
            certs: vec![certificate_der(&rsa_spki(), None)],
            time: crate::ssl::TEST_NOW,
            timeout: CHROME_SESSION_TIMEOUT,
            auth_timeout: CHROME_SESSION_TIMEOUT,
            ..SslSession::default()
        }
    }

    /// The ClientHello offers a ticket in session_ticket under a fresh placeholder ID, and an ID-only session
    /// by its ID; a TLS 1.3 session is a PSK (client_hello.rs's psk_offer), never in session_ticket.
    #[test]
    fn session_offer() {
        let offered = |session: SslSession| {
            let mut config = SslConfig::https();
            config.session = Some(session);
            let mut r = rng();
            client_hello(
                "server",
                &SslContextConfig::chrome(),
                &config,
                Platform { aes_hardware: true },
                &mut *r,
                &mut || crate::ssl::TEST_NOW,
            )
            .expect("the test's hello fits")
        };
        let ticket_of = |message: &[u8]| {
            ParsedClientHello::new(message)
                .extension(35)
                .expect("session_ticket is sent")
                .to_vec()
        };
        let h = offered(cached_session(0xc02f, true, &[], b"the ticket"));
        assert_eq!(ticket_of(&h.message), b"the ticket");
        assert_eq!(h.session_id.len(), 32);
        let h = offered(cached_session(0xc02f, true, &[7; 20], &[]));
        assert_eq!(
            (h.session_id.as_slice(), ticket_of(&h.message)),
            (&[7u8; 20][..], vec![])
        );
        let mut tls13 = cached_session(0x1301, false, &[], b"psk identity");
        tls13.ssl_version = TLS1_3_VERSION;
        tls13.secret = vec![0x61; 32];
        let h = offered(tls13);
        assert_eq!((h.session_id.len(), ticket_of(&h.message)), (32, vec![]));
        assert_eq!(h.pre_shared_keys.len(), 1);
        // A server's session, or a QUIC one, is dropped (do_start_connect): no ticket, and a fresh ID.
        for edit in [
            (|s: &mut SslSession| s.is_server = true) as fn(&mut SslSession),
            |s| s.is_quic = true,
        ] {
            let mut session = cached_session(0xc02f, true, &[7; 20], b"the ticket");
            edit(&mut session);
            let h = offered(session);
            assert_eq!(ticket_of(&h.message), b"");
            assert_ne!(h.session_id, [7; 20]);
        }
    }

    /// A ticket resumed: the server echoes the placeholder ID, renews the ticket and finishes first; the client
    /// answers with its ChangeCipherSpec and Finished, establishes the renewed session, and hands it to the
    /// zone. The resumed session itself stays as it was.
    #[test]
    fn ticket_resumption_with_renewal() {
        let session = cached_session(0xc02f, true, &[], b"old ticket");
        let mut p = Peer::offering(true, Some(session.clone()));
        let id = p.client_session_id.clone();
        let sh = p.server_hello_with_id(&id, 0xc02f, &[(23, &[]), (35, &[])]);
        let (flight, client_verify) =
            p.resumed_flight(&session.secret, 0xc02f, Some(b"new ticket"));
        assert_eq!(
            p.handshake(&[sh, flight].concat()),
            Ok(HandshakeStatus::Complete)
        );
        assert!(p.ssl.session_reused() && !p.ssl.in_false_start());
        let out = p.ssl.take_output();
        assert_eq!(&out[..6], &[20, 3, 3, 0, 1, 1]);
        let (mut client, _) = p.keys(&session.secret, 0xc02f);
        let fin = client.open_tls12(22, TLS1_2_VERSION, &out[11..]).unwrap();
        assert_eq!(fin[4..], client_verify[..]);
        let established = p.ssl.session().unwrap();
        assert_eq!(
            (established.ticket.as_slice(), established.secret.as_slice()),
            (&b"new ticket"[..], session.secret.as_slice())
        );
        assert_eq!(p.ssl.take_new_sessions().len(), 1);
    }

    /// A session ID resumed without a new ticket establishes the resumed session and gives the zone nothing
    /// new; SCTs a resuming server sends do not replace the session's.
    #[test]
    fn id_resumption() {
        let session = cached_session(0x009c, false, &[7; 32], &[]);
        let mut p = Peer::offering(false, Some(session.clone()));
        let sct = [0u8, 3, 0, 1, 9];
        let sh = p.server_hello_with_id(&[7; 32], 0x009c, &[(18, &sct)]);
        let (flight, _) = p.resumed_flight(&session.secret, 0x009c, None);
        assert_eq!(
            p.handshake(&[sh, flight].concat()),
            Ok(HandshakeStatus::Complete)
        );
        assert_eq!(p.ssl.session(), Some(&session));
        assert!(p.ssl.take_new_sessions().is_empty());
    }

    /// The chain waits on the verifier after Certificate, which a resumption asks again about the session's
    /// chain (reverify_on_resume); an invalid answer ends the handshake with certificate_unknown after the
    /// verifier's //net error, before the ServerKeyExchange is read.
    #[test]
    fn verifier_answers() {
        let mut p = Peer::new(true);
        let flight = p.rsa_flight(&[(0xff01, &[0])]);
        p.ssl.provide_input(&flight);
        assert_eq!(
            p.ssl.do_handshake(),
            Ok(HandshakeStatus::WantCertificateVerify)
        );
        let chain = p.ssl.certificate_verify_session().certs.clone();
        assert_eq!(chain, [certificate_der(&rsa_spki(), None)]);
        assert_eq!(
            p.ssl.do_handshake(),
            Ok(HandshakeStatus::WantCertificateVerify),
            "the handshake waits until the verifier answers"
        );
        p.ssl
            .set_certificate_verify_result(CertVerifyResult::Invalid {
                net_error: Some(-202),
            });
        let refused = SslError::alert(
            Reason::CERTIFICATE_VERIFY_FAILED,
            SSL_AD_CERTIFICATE_UNKNOWN,
        )
        .after(Reason::NetError(-202));
        assert_eq!(p.ssl.do_handshake(), Err(refused));
        assert_eq!(
            p.ssl.take_output(),
            [21, 3, 3, 0, 2, 2, SSL_AD_CERTIFICATE_UNKNOWN]
        );

        let session = cached_session(0x009c, false, &[7; 32], &[]);
        let mut p = Peer::offering(false, Some(session.clone()));
        let sh = p.server_hello_with_id(&[7; 32], 0x009c, &[]);
        let (flight, _) = p.resumed_flight(&session.secret, 0x009c, None);
        p.ssl.provide_input(&[sh, flight].concat());
        assert_eq!(
            p.ssl.do_handshake(),
            Ok(HandshakeStatus::WantCertificateVerify)
        );
        assert_eq!(p.ssl.certificate_verify_session().certs, session.certs);
        p.ssl.set_certificate_verify_result(CertVerifyResult::Ok);
        assert_eq!(p.ssl.do_handshake(), Ok(HandshakeStatus::Complete));
    }

    /// SSLClientSocketImpl, over a scripted transport, answers the verify wait with CertVerifyProc::Verify
    /// over the Chrome Root Store. A chain to a root the store lacks is ERR_CERT_AUTHORITY_INVALID and
    /// certificate_unknown on the wire; with that root an additional anchor, the chain completes the handshake
    /// for the leaf's name, and another name is ERR_CERT_COMMON_NAME_INVALID; past the leaf's notAfter it is
    /// ERR_CERT_DATE_INVALID. The connected socket then carries application data both ways.
    #[test]
    fn verifier_over_chrome_root_store() {
        use std::rc::Rc;
        use std::sync::Arc;

        use crate::base::net_errors::*;
        use crate::base::time::{Time, TimeDelta};
        use crate::cert::cert_status_flags::*;
        use crate::cert::cert_verify_proc::{CertVerifyProc, InstanceParams};
        use crate::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
        use crate::cert::crl_set::CrlSet;
        use crate::cert::ct_policy_enforcer::DefaultCtPolicyEnforcer;
        use crate::cert::do_nothing_ct_verifier::DoNothingCtVerifier;
        use crate::cert::ev_root_ca_metadata::EvRootCaMetadata;
        use crate::cert::internal::platform_trust_store::PlatformTrustStore;
        use crate::cert::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
        use crate::cert::internal::trust_store_chrome::TrustStoreChrome;
        use crate::cert::x509_util::parse_all_valid_certs;
        use crate::socket::socket_test_util::MockTransport;
        use crate::socket::ssl_client_socket_impl::{
            Completions, ConnectionInputs, SslClientContext, SslClientSocketImpl,
        };
        use crate::test::cert_builder::CertBuilder;

        let now = Time::from_time_t(1_765_000_000);
        let (leaf, intermediate, root) = CertBuilder::create_simple_chain3(now);
        leaf.set_key(p256_key());
        leaf.set_subject_alt_name("server");
        let (leaf, intermediate, root) = (
            leaf.get_cert_buffer(),
            intermediate.get_cert_buffer(),
            root.get_cert_buffer(),
        );
        let verifier = |anchors: Vec<Arc<[u8]>>| -> Rc<dyn CertVerifyProc> {
            Rc::new(CertVerifyProcBuiltin::new(
                CrlSet::empty_crl_set_for_testing(),
                Box::new(DoNothingCtVerifier),
                Rc::new(DefaultCtPolicyEnforcer),
                create_ssl_system_trust_store_chrome_root(
                    TrustStoreChrome::new(),
                    PlatformTrustStore::empty(),
                ),
                &InstanceParams {
                    additional_trust_anchors: parse_all_valid_certs(&anchors),
                    ..Default::default()
                },
                EvRootCaMetadata::compiled(),
            ))
        };
        let flight = |p: &mut Peer| {
            [
                p.server_hello(0xc02b, &[]),
                p.certificate(&[&leaf, &intermediate]),
                p.server_key_exchange(29, ServerKey::P256, 0x0403, false),
                p.server_hello_done(),
            ]
            .concat()
        };
        // The socket over a scripted transport, connected: its ClientHello written, and the peer computing
        // the server's messages for it.
        let connect = |anchors: Vec<Arc<[u8]>>, host: &str, at: Time| {
            let context = SslClientContext {
                config: SslContextConfig::chrome(),
                platform: Platform { aes_hardware: true },
                cert_verifier: verifier(anchors),
            };
            let mut config = SslConfig::https();
            config.alpn_protos.clear();
            config.application_settings.clear();
            let (transport, data) = MockTransport::new();
            let inputs = ConnectionInputs {
                rng: rng(),
                current_time: crate::ssl::test_clock(),
                verify_time: at,
                network_time: None,
            };
            let mut socket =
                SslClientSocketImpl::new(&context, Box::new(transport), host, config, 0, inputs);
            assert_eq!(socket.connect(), ERR_IO_PENDING);
            let hello = std::mem::take(&mut data.borrow_mut().writes).concat();
            let mut p = Peer::new(false);
            p.adopt_hello(&hello);
            (socket, data, p)
        };
        let connected = |net_error| Completions {
            connect: Some(net_error),
            ..Default::default()
        };

        for (anchors, host, at, net_error, cert_status) in [
            (
                vec![],
                "server",
                now,
                ERR_CERT_AUTHORITY_INVALID,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                vec![root.clone()],
                "other",
                now,
                ERR_CERT_COMMON_NAME_INVALID,
                CERT_STATUS_COMMON_NAME_INVALID,
            ),
            (
                vec![root.clone()],
                "server",
                now + TimeDelta::from_days(8),
                ERR_CERT_DATE_INVALID,
                CERT_STATUS_DATE_INVALID,
            ),
        ] {
            let (mut socket, data, mut p) = connect(anchors, host, at);
            data.borrow_mut().add_read(&flight(&mut p));
            assert_eq!(
                socket.on_transport_read_ready(OK),
                connected(net_error),
                "{host}"
            );
            assert_eq!(
                data.borrow().written(),
                [21, 3, 3, 0, 2, 2, SSL_AD_CERTIFICATE_UNKNOWN]
            );
            assert_eq!(socket.server_cert_verify_result().cert_status, cert_status);
        }

        let (mut socket, data, mut p) = connect(vec![root.clone()], "server", now);
        data.borrow_mut().add_read(&flight(&mut p));
        assert_eq!(socket.on_transport_read_ready(OK), Completions::default());
        let result = socket.server_cert_verify_result();
        assert_eq!(result.cert_status, 0);
        assert!(!result.is_issued_by_known_root);
        assert_eq!(result.public_key_hashes.len(), 3);
        let second_flight = std::mem::take(&mut data.borrow_mut().writes).concat();
        let (finished, mut server) = p.finish_flight(&second_flight, false, 0xc02b, false, None);
        data.borrow_mut().add_read(&finished);
        assert_eq!(socket.on_transport_read_ready(OK), connected(OK));
        assert_eq!(socket.negotiated_protocol(), None);

        // The posted peek finds nothing yet; a write goes out sealed, and a record's data arrives across two
        // reads of a smaller buffer, the second without the transport.
        assert!(socket.has_posted_tasks());
        assert_eq!(socket.run_posted_tasks(), Completions::default());
        assert_eq!(socket.write(b"GET"), 3);
        let written = std::mem::take(&mut data.borrow_mut().writes).concat();
        let opened = p
            .client_opener
            .as_mut()
            .unwrap()
            .open_tls12(23, TLS1_2_VERSION, &written[5..])
            .unwrap();
        assert_eq!(opened, b"GET");
        let mut buf = [0u8; 4];
        assert_eq!(socket.read_if_ready(&mut buf), ERR_IO_PENDING);
        data.borrow_mut()
            .add_read(&sealed(&mut server, &record(23, b"200 OK")));
        let read_ready = Completions {
            read: Some(OK),
            ..Default::default()
        };
        assert_eq!(socket.on_transport_read_ready(OK), read_ready);
        assert_eq!(socket.read_if_ready(&mut buf), 4);
        assert_eq!(&buf, b"200 ");
        let asked = data.borrow().reads_asked;
        assert_eq!(socket.read_if_ready(&mut buf), 2);
        assert_eq!(&buf[..2], b"OK");
        assert_eq!(data.borrow().reads_asked, asked);
        // A server's end without close_notify reads as a clean end.
        assert_eq!(socket.read_if_ready(&mut buf), ERR_IO_PENDING);
        data.borrow_mut().add_eof();
        assert_eq!(socket.on_transport_read_ready(OK), read_ready);
        assert_eq!(socket.read_if_ready(&mut buf), 0);
        assert!(socket.was_ever_used());
    }

    /// A resumption must keep the session's suite and its extended_master_secret; a server that does not
    /// echo the ID runs a full handshake, which drops the offered session.
    #[test]
    fn resumption_refusals() {
        let session = cached_session(0xc02f, true, &[7; 32], &[]);
        let mut p = Peer::offering(false, Some(session.clone()));
        let sh = p.server_hello_with_id(&[7; 32], 0xc030, &[(23, &[])]);
        assert_eq!(
            p.handshake(&sh),
            refused(
                Reason::OLD_SESSION_CIPHER_NOT_RETURNED,
                SSL_AD_ILLEGAL_PARAMETER
            )
        );
        let mut p = Peer::offering(false, Some(session.clone()));
        let sh = p.server_hello_with_id(&[7; 32], 0xc02f, &[]);
        assert_eq!(
            p.handshake(&sh),
            refused(
                Reason::RESUMED_EMS_SESSION_WITHOUT_EMS_EXTENSION,
                SSL_AD_HANDSHAKE_FAILURE
            )
        );
        let non_ems = cached_session(0xc02f, false, &[7; 32], &[]);
        let mut p = Peer::offering(false, Some(non_ems));
        let sh = p.server_hello_with_id(&[7; 32], 0xc02f, &[(23, &[])]);
        assert_eq!(
            p.handshake(&sh),
            refused(
                Reason::RESUMED_NON_EMS_SESSION_WITH_EMS_EXTENSION,
                SSL_AD_HANDSHAKE_FAILURE
            )
        );
        // A session from another session ID context (ssl_session_is_context_valid).
        let mut other_context = cached_session(0xc02f, true, &[7; 32], &[]);
        other_context.sid_ctx = b"context".to_vec();
        let mut p = Peer::offering(false, Some(other_context));
        let sh = p.server_hello_with_id(&[7; 32], 0xc02f, &[(23, &[])]);
        assert_eq!(
            p.handshake(&sh),
            refused(
                Reason::ATTEMPT_TO_REUSE_SESSION_IN_DIFFERENT_CONTEXT,
                SSL_AD_ILLEGAL_PARAMETER
            )
        );
        let mut p = Peer::offering(false, Some(session));
        let flight = p.rsa_flight(&[]);
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::WantRead));
        let (finished, _) = p.finish(false, 0xc02f, false, None);
        assert_eq!(p.handshake(&finished), Ok(HandshakeStatus::Complete));
        assert!(!p.ssl.session_reused());
        assert_eq!(p.ssl.session().unwrap().session_id, [0x33; 32]);
    }

    /// `records` (plaintext) sealed under the server's keys, record by record.
    fn sealed(server: &mut SslAeadContext, mut records: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        while !records.is_empty() {
            let len = usize::from(u16::from_be_bytes([records[3], records[4]]));
            let (content_type, payload) = (records[0], &records[5..5 + len]);
            out.extend(record(
                content_type,
                &server
                    .seal_tls12(content_type, TLS1_2_VERSION, payload)
                    .unwrap(),
            ));
            records = &records[5 + len..];
        }
        out
    }

    /// A completed ECDHE_RSA handshake without ALPN, whose ServerHello carried `extensions`; returns the client
    /// and the server's sealer.
    fn established(extensions: &[(u16, &[u8])]) -> (Peer, SslAeadContext) {
        let mut p = Peer::new(false);
        let flight = p.rsa_flight(extensions);
        p.handshake(&flight).unwrap();
        let ems = extensions.iter().any(|(t, _)| *t == 23);
        let (finished, server) = p.finish(ems, 0xc02f, false, None);
        assert_eq!(p.handshake(&finished), Ok(HandshakeStatus::Complete));
        (p, server)
    }

    /// The server's HelloRequest: the client answers with a renegotiation ClientHello under its keys, which
    /// this returns opened, and the peer's transcript restarts from it.
    fn renegotiation_hello(p: &mut Peer, server: &mut SslAeadContext) -> Vec<u8> {
        let request = sealed(server, &record(22, &[0, 0, 0, 0]));
        p.ssl.provide_input(&request);
        assert_eq!(p.ssl.read(), Ok(ReadStatus::WantRead));
        let out = p.ssl.take_output();
        let len = usize::from(u16::from_be_bytes([out[3], out[4]]));
        assert_eq!(
            (out[0], out.len()),
            (22, 5 + len),
            "one sealed handshake record"
        );
        let hello = p
            .client_opener
            .as_mut()
            .unwrap()
            .open_tls12(22, TLS1_2_VERSION, &out[5..])
            .unwrap();
        p.transcript = hello.clone();
        p.server_random = [0x77; 32];
        hello
    }

    /// A renegotiation's ClientHello binds the previous client verify_data in renegotiation_info, sends no
    /// session ID, and offers no ALPN.
    #[test]
    fn renegotiation_client_hello() {
        let (mut p, mut server) = established(&[(23, &[]), (0xff01, &[0])]);
        let hello = ParsedClientHello::new(&renegotiation_hello(&mut p, &mut server));
        assert!(hello.session_id.is_empty(), "an empty session ID");
        assert_eq!(hello.extension(16), None, "no ALPN");
        let mut binding = vec![12];
        binding.extend(&p.verify_data.0);
        assert_eq!(hello.extension(0xff01), Some(binding.as_slice()));
        assert_eq!(p.ssl.total_renegotiations(), 1);
    }

    /// A server's flight written for a renegotiation, given the renegotiation_info it binds.
    type ServerFlight = fn(&mut Peer, &[u8]) -> Vec<u8>;

    /// A renegotiation's server must keep binding the connection with the previous verify_data, keep
    /// extended_master_secret, keep TLS 1.2, and keep its certificate.
    #[test]
    fn renegotiation_refusals() {
        let ri = |p: &Peer| {
            let mut v = vec![24];
            v.extend(&p.verify_data.0);
            v.extend(&p.verify_data.1);
            v
        };
        let initial: &[(u16, &[u8])] = &[(23, &[]), (0xff01, &[0])];
        let cases: [(&str, ServerFlight, SslError); 5] = [
            (
                "no renegotiation_info",
                |p, _| p.server_hello(0xc02f, &[(23, &[])]),
                SslError::alert(Reason::RENEGOTIATION_MISMATCH, SSL_AD_HANDSHAKE_FAILURE),
            ),
            (
                "an initial handshake's renegotiation_info",
                |p, _| p.server_hello(0xc02f, &[(23, &[]), (0xff01, &[0])]),
                SslError::alert(Reason::RENEGOTIATION_MISMATCH, SSL_AD_HANDSHAKE_FAILURE),
            ),
            (
                "no extended_master_secret",
                |p, ri| p.server_hello(0xc02f, &[(0xff01, ri)]),
                SslError::alert(Reason::RENEGOTIATION_EMS_MISMATCH, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                "another certificate",
                |p, ri| {
                    let other = p256_cert(false);
                    [
                        p.server_hello(0xc02b, &[(23, &[]), (0xff01, ri)]),
                        p.certificate(&[&other]),
                    ]
                    .concat()
                },
                SslError::alert(Reason::SERVER_CERT_CHANGED, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                "TLS 1.3",
                |p, _| p.server_hello(0x1301, &[(43, &[3, 4])]),
                SslError::alert(Reason::WRONG_SSL_VERSION, SSL_AD_PROTOCOL_VERSION),
            ),
        ];
        for (name, flight, expected) in cases {
            let (mut p, mut server) = established(initial);
            renegotiation_hello(&mut p, &mut server);
            let binding = ri(&p);
            let records = flight(&mut p, &binding);
            p.ssl.provide_input(&sealed(&mut server, &records));
            assert_eq!(p.ssl.read(), Err(expected), "{name}");
        }
    }

    /// Where Chrome does not allow renegotiation (an h2 connection) a HelloRequest is answered with
    /// no_renegotiation; a HelloRequest with a body is decode_error.
    #[test]
    fn hello_request_refusals() {
        let mut p = Peer::new(true);
        let alpn = [0, 3, 2, b'h', b'2'];
        let flight = p.rsa_flight(&[(16, &alpn)]);
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::Complete));
        let (finished, mut server) = p.finish(false, 0xc02f, false, None);
        p.ssl.provide_input(&finished);
        p.ssl
            .provide_input(&sealed(&mut server, &record(22, &[0, 0, 0, 0])));
        assert_eq!(
            p.ssl.read(),
            Err(SslError::alert(
                Reason::NO_RENEGOTIATION,
                SSL_AD_NO_RENEGOTIATION
            ))
        );

        let (mut p, mut server) = established(&[]);
        p.ssl
            .provide_input(&sealed(&mut server, &record(22, &[0, 0, 0, 1, 0])));
        assert_eq!(
            p.ssl.read(),
            Err(SslError::alert(
                Reason::BAD_HELLO_REQUEST,
                SSL_AD_DECODE_ERROR
            ))
        );
    }

    fn refused(reason: Reason, alert: u8) -> Result<HandshakeStatus, SslError> {
        Err(SslError::alert(reason, alert))
    }

    /// A handshake_failure alert answering the ClientHello queues HANDSHAKE_FAILURE_ON_CLIENT_HELLO after the
    /// alert's reason (handshake.cc); the same alert after ServerHello does not.
    #[test]
    fn handshake_failure_on_client_hello() {
        let alert = [21, 3, 3, 0, 2, 2, 40];
        assert_eq!(
            Peer::new(true).handshake(&alert),
            Err(
                SslError::no_alert(Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO)
                    .after(Reason::PeerAlert(40))
            )
        );
        let mut p = Peer::new(true);
        let hello = p.server_hello(0xc02f, &[(0xff01, &[0])]);
        assert_eq!(
            p.handshake(&[hello, alert.to_vec()].concat()),
            Err(SslError::no_alert(Reason::PeerAlert(40)))
        );
    }

    /// A TLS 1.2 leaf that does not reach its key is refused with CANNOT_PARSE_LEAF_CERT alone, and one whose
    /// key is RSASSA-PSS (RFC 4055 §1.2's id-RSASSA-PSS) with EVP's unsupported algorithm alone.
    #[test]
    fn unparsed_leaf() {
        let mut p = Peer::new(true);
        let flight = [
            p.server_hello(0xc02f, &[(0xff01, &[0])]),
            p.certificate(&[b"garbage"]),
        ]
        .concat();
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::CANNOT_PARSE_LEAF_CERT, SSL_AD_DECODE_ERROR)
        );
        // rsaEncryption (1.2.840.113549.1.1.1) becomes id-RSASSA-PSS (1.2.840.113549.1.1.10).
        let rsa_encryption = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
        let mut leaf = certificate_der(&rsa_spki(), None);
        let at = leaf
            .windows(rsa_encryption.len())
            .position(|w| w == rsa_encryption)
            .expect("the leaf's key is rsaEncryption");
        leaf[at + rsa_encryption.len() - 1] = 10;
        let mut p = Peer::new(true);
        let flight = [
            p.server_hello(0xc02f, &[(0xff01, &[0])]),
            p.certificate(&[&leaf]),
        ]
        .concat();
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::EVP_UNSUPPORTED_ALGORITHM, SSL_AD_DECODE_ERROR)
        );
    }

    /// A full ECDHE_RSA handshake with EMS: the client's Finished checks, False Start returns early once ALPN
    /// is negotiated, a write goes out under the new keys, and a read finishes the handshake and hands the
    /// session with its ticket to the zone.
    #[test]
    fn ecdhe_rsa_false_start_and_ticket() {
        let mut p = Peer::new(true);
        let alpn = [0, 9, 8, b'h', b't', b't', b'p', b'/', b'1', b'.', b'1'];
        let flight = p.rsa_flight(&[(23, &[]), (35, &[]), (16, &alpn), (0xff01, &[0])]);
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::Complete));
        assert!(p.ssl.in_false_start());
        let (finished, mut server) = p.finish(true, 0xc02f, false, Some(b"opaque ticket"));
        p.ssl.write(b"early").unwrap();
        let early = p.ssl.take_output();
        assert_eq!(early[0], 23, "application data under the new keys");
        p.ssl.provide_input(&finished);
        let data = server.seal_tls12(23, TLS1_2_VERSION, b"reply").unwrap();
        p.ssl.provide_input(&record(23, &data));
        assert_eq!(p.ssl.read(), Ok(ReadStatus::Data(b"reply".to_vec())));
        assert!(!p.ssl.in_false_start());
        let session = p.ssl.session().unwrap();
        assert!(session.extended_master_secret);
        assert_eq!(
            (
                session.ticket.as_slice(),
                session.ticket_lifetime_hint,
                session.timeout
            ),
            (&b"opaque ticket"[..], 300, CHROME_SESSION_TIMEOUT)
        );
        assert_eq!(p.ssl.take_new_sessions().len(), 1);
    }

    /// Without ALPN there is no False Start: the handshake completes at the server's Finished, and the session
    /// goes to the zone by the server's session ID.
    #[test]
    fn no_alpn_completes_at_finished() {
        let mut p = Peer::new(false);
        let flight = p.rsa_flight(&[]);
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::WantRead));
        assert!(!p.ssl.in_false_start());
        let (finished, _) = p.finish(false, 0xc02f, false, None);
        assert_eq!(p.handshake(&finished), Ok(HandshakeStatus::Complete));
        assert!(!p.ssl.session().unwrap().extended_master_secret);
        let sessions = p.ssl.take_new_sessions();
        assert_eq!(
            (sessions.len(), sessions[0].session_id.as_slice()),
            (1, &[0x33; 32][..])
        );
    }

    #[test]
    fn server_finished_mismatch() {
        let mut p = Peer::new(false);
        let flight = p.rsa_flight(&[]);
        p.handshake(&flight).unwrap();
        let (finished, _) = p.finish(false, 0xc02f, true, None);
        assert_eq!(
            p.handshake(&finished),
            refused(Reason::DIGEST_CHECK_FAILED, SSL_AD_DECRYPT_ERROR)
        );
    }

    /// An ECDSA leaf for ECDHE_ECDSA_WITH_AES_128_GCM_SHA256; the same leaf for an RSA suite, a P-521 leaf, and
    /// a compressed P-256 point are refused at Certificate.
    #[test]
    fn ecdsa_leaf() {
        let mut p = Peer::new(false);
        let cert = p256_cert(false);
        let flight = [
            p.server_hello(0xc02b, &[]),
            p.certificate(&[&cert]),
            p.server_key_exchange(23, ServerKey::P256, 0x0403, false),
        ]
        .concat();
        // The ServerKeyExchange names P-256 but carries an X25519 point, which encapsulation refuses.
        p.handshake(&flight).unwrap();
        let done = p.server_hello_done();
        assert_eq!(
            p.handshake(&done),
            refused(Reason::BAD_ECPOINT, SSL_AD_ILLEGAL_PARAMETER)
        );

        let mut p = Peer::new(false);
        let flight = [
            p.server_hello(0xc02b, &[]),
            p.certificate(&[&cert]),
            p.server_key_exchange(29, ServerKey::P256, 0x0403, false),
            p.server_hello_done(),
        ]
        .concat();
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::WantRead));
        let (finished, _) = p.finish(false, 0xc02b, false, None);
        assert_eq!(p.handshake(&finished), Ok(HandshakeStatus::Complete));

        for (suite, leaf, reason) in [
            (0xc02f, p256_cert(false), Reason::WRONG_CERTIFICATE_TYPE),
            (
                0xc02b,
                certificate_der(&rsa_spki(), None),
                Reason::WRONG_CERTIFICATE_TYPE,
            ),
            (0xc02b, p256_cert(true), Reason::BAD_ECC_CERT),
        ] {
            let mut p = Peer::new(false);
            let flight = [p.server_hello(suite, &[]), p.certificate(&[&leaf])].concat();
            assert_eq!(
                p.handshake(&flight),
                refused(reason, SSL_AD_ILLEGAL_PARAMETER)
            );
        }
        let p521 = {
            let k = p521::ecdsa::SigningKey::from_slice(&[1u8; 66]).unwrap();
            let point = p521::ecdsa::VerifyingKey::from(&k).to_sec1_point(false);
            certificate_der(&ec_spki(SECP521R1, point.as_bytes()), None)
        };
        let mut p = Peer::new(false);
        let flight = [p.server_hello(0xc02b, &[]), p.certificate(&[&p521])].concat();
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::BAD_ECC_CERT, SSL_AD_ILLEGAL_PARAMETER)
        );
    }

    /// RFC 8446 §4.1.3: each downgrade sentinel ends the handshake, since Chrome's maximum is TLS 1.3.
    #[test]
    fn downgrade_sentinels() {
        for sentinel in [
            K_TLS12_DOWNGRADE_RANDOM,
            K_TLS13_DOWNGRADE_RANDOM,
            K_JDK11_DOWNGRADE_RANDOM,
        ] {
            let mut p = Peer::new(false);
            p.server_random[24..].copy_from_slice(&sentinel);
            let sh = p.server_hello(0xc02f, &[]);
            assert_eq!(
                p.handshake(&sh),
                refused(Reason::TLS13_DOWNGRADE, SSL_AD_ILLEGAL_PARAMETER)
            );
        }
    }

    /// ServerHello refusals: a suite not offered at TLS 1.2 (a TLS 1.3 suite, 3DES), the compatibility-mode
    /// session ID echoed, a compression method, and extensions TLS 1.2 refuses.
    #[test]
    fn server_hello_refusals() {
        for suite in [0x1301, 0x000a, 0xc009] {
            let mut p = Peer::new(false);
            let sh = p.server_hello(suite, &[]);
            assert_eq!(
                p.handshake(&sh),
                refused(Reason::WRONG_CIPHER_RETURNED, SSL_AD_ILLEGAL_PARAMETER),
                "{suite:#06x}"
            );
        }

        let mut p = Peer::new(false);
        let id = p.client_session_id.clone();
        let random = p.server_random;
        let echo = handshake_message(SSL3_MT_SERVER_HELLO, |c| {
            c.add_u16(TLS1_2_VERSION);
            c.add_bytes(&random);
            c.add_u8_length_prefixed(|c| c.add_bytes(&id)).unwrap();
            c.add_u16(0xc02f);
            c.add_u8(0);
        });
        assert_eq!(
            p.handshake(&record(22, &echo)),
            refused(
                Reason::SERVER_ECHOED_INVALID_SESSION_ID,
                SSL_AD_ILLEGAL_PARAMETER
            )
        );

        let mut p = Peer::new(false);
        let mut compressed = handshake_message(SSL3_MT_SERVER_HELLO, |c| {
            c.add_u16(TLS1_2_VERSION);
            c.add_bytes(&random);
            c.add_u8(0);
            c.add_u16(0xc02f);
            c.add_u8(1);
        });
        assert_eq!(
            p.handshake(&record(22, &compressed)),
            refused(
                Reason::UNSUPPORTED_COMPRESSION_ALGORITHM,
                SSL_AD_ILLEGAL_PARAMETER
            )
        );
        compressed.clear();

        let parse = |e: SslError| e;
        for (ext, body, expected) in [
            (
                17613u16,
                &[][..],
                parse(SslError::alert(
                    Reason::UNEXPECTED_EXTENSION,
                    SSL_AD_UNSUPPORTED_EXTENSION,
                )),
            ),
            (
                0xfe0d,
                &[0, 0][..],
                SslError::alert(Reason::UNEXPECTED_EXTENSION, SSL_AD_UNSUPPORTED_EXTENSION),
            ),
            (
                51,
                &[0, 29, 0, 0][..],
                SslError::alert(Reason::UNEXPECTED_EXTENSION, SSL_AD_UNSUPPORTED_EXTENSION),
            ),
            (
                23,
                &[0][..],
                SslError::alert(Reason::ERROR_PARSING_EXTENSION, SSL_AD_DECODE_ERROR),
            ),
            (
                35,
                &[1][..],
                SslError::alert(Reason::ERROR_PARSING_EXTENSION, SSL_AD_DECODE_ERROR),
            ),
            (
                11,
                &[1, 1][..],
                SslError::alert(Reason::ERROR_PARSING_EXTENSION, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                0xff01,
                &[1, 0][..],
                SslError::alert(Reason::RENEGOTIATION_MISMATCH, SSL_AD_HANDSHAKE_FAILURE),
            ),
            (
                0xff01,
                &[0, 0][..],
                SslError::alert(Reason::RENEGOTIATION_ENCODING_ERR, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                27,
                &[1, 0, 2][..],
                SslError::alert(Reason::ERROR_PARSING_EXTENSION, SSL_AD_DECODE_ERROR),
            ),
        ] {
            let mut p = Peer::new(false);
            let sh = p.server_hello(0xc02f, &[(ext, body)]);
            assert_eq!(p.handshake(&sh), Err(expected), "extension {ext}");
        }
    }

    /// ServerKeyExchange refusals: missing for ECDHE, sent for static RSA, a group not supported at TLS 1.2, a
    /// signature algorithm Chrome does not list, and a signature that does not verify.
    #[test]
    fn server_key_exchange_refusals() {
        let cert = certificate_der(&rsa_spki(), None);
        let mut p = Peer::new(false);
        let flight = [
            p.server_hello(0xc02f, &[]),
            p.certificate(&[&cert]),
            p.server_hello_done(),
        ]
        .concat();
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::UNEXPECTED_MESSAGE, SSL_AD_UNEXPECTED_MESSAGE)
        );

        let mut p = Peer::new(false);
        let flight = [
            p.server_hello(0x009c, &[]),
            p.certificate(&[&cert]),
            p.server_key_exchange(29, ServerKey::Rsa, 0x0401, false),
        ]
        .concat();
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::UNEXPECTED_MESSAGE, SSL_AD_UNEXPECTED_MESSAGE)
        );

        for (group, sigalg, tamper, expected) in [
            (
                0x11ec,
                0x0401,
                false,
                refused(Reason::WRONG_CURVE, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                25,
                0x0401,
                false,
                refused(Reason::WRONG_CURVE, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                29,
                0x0201,
                false,
                refused(Reason::WRONG_SIGNATURE_TYPE, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                29,
                0x0403,
                false,
                refused(Reason::WRONG_SIGNATURE_TYPE, SSL_AD_ILLEGAL_PARAMETER),
            ),
            (
                29,
                0x0401,
                true,
                refused(Reason::BAD_SIGNATURE, SSL_AD_DECRYPT_ERROR),
            ),
        ] {
            let mut p = Peer::new(false);
            let flight = [
                p.server_hello(0xc02f, &[]),
                p.certificate(&[&cert]),
                p.server_key_exchange(group, ServerKey::Rsa, sigalg, tamper),
            ]
            .concat();
            assert_eq!(
                p.handshake(&flight),
                expected,
                "{group} {sigalg:#06x} {tamper}"
            );
        }
    }

    /// Static RSA: the premaster secret decrypts under the server's key to TLS 1.2's version and 46 bytes, and
    /// the handshake completes; a leaf whose KeyUsage lacks keyEncipherment fails without an alert.
    #[test]
    fn static_rsa() {
        let mut p = Peer::new(false);
        let cert = certificate_der(&rsa_spki(), None);
        let flight = [
            p.server_hello(0x009c, &[]),
            p.certificate(&[&cert]),
            p.server_hello_done(),
        ]
        .concat();
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::WantRead));
        let out = p.ssl.take_output();
        let cke = &out[5..5 + usize::from(u16::from_be_bytes([out[3], out[4]]))];
        let pms = rsa_key().decrypt_pkcs1(&cke[6..]);
        assert_eq!((pms.len(), &pms[..2]), (48, &[3u8, 3][..]));

        // KeyUsage { digitalSignature }: an RSA key that may not encipher.
        let ku = [
            0x30, 0x0e, 0x06, 0x03, 0x55, 0x1d, 0x0f, 0x01, 0x01, 0xff, 0x04, 0x04, 0x03, 0x02,
            0x07, 0x80,
        ];
        let sign_only = certificate_der(&rsa_spki(), Some(&ku));
        let mut p = Peer::new(false);
        let flight = [
            p.server_hello(0x009c, &[]),
            p.certificate(&[&sign_only]),
            p.server_hello_done(),
        ]
        .concat();
        assert_eq!(
            p.handshake(&flight),
            Err(SslError::no_alert(Reason::KEY_USAGE_BIT_INCORRECT))
        );
    }

    /// A CertificateRequest stops the handshake to ask for the person's choice; with "no certificate" chosen
    /// the client sends an empty Certificate before its ClientKeyExchange.
    #[test]
    fn certificate_request() {
        let request = handshake_message(SSL3_MT_CERTIFICATE_REQUEST, |c| {
            c.add_u8_length_prefixed(|c| c.add_u8(1)).unwrap();
            c.add_u16_length_prefixed(|c| c.add_u16(0x0401)).unwrap();
            c.add_u16_length_prefixed(|c| c.add_u16_length_prefixed(|c| c.add_bytes(b"CA")))
                .unwrap();
        });
        let mut p = Peer::new(false);
        let cert = certificate_der(&rsa_spki(), None);
        let flight = [
            p.server_hello(0xc02f, &[]),
            p.certificate(&[&cert]),
            p.server_key_exchange(29, ServerKey::Rsa, 0x0401, false),
            p.send(request.clone()),
            p.server_hello_done(),
        ]
        .concat();
        assert_eq!(
            p.handshake(&flight),
            Ok(HandshakeStatus::WantClientCertificate)
        );

        let mut p = Peer::new(false);
        p.ssl = {
            let context = SslContextConfig::chrome();
            let mut config = SslConfig::https();
            config.alpn_protos.clear();
            config.application_settings.clear();
            config.send_client_cert = true;
            let platform = Platform { aes_hardware: true };
            let mut r = rng();
            let mut clock = crate::ssl::test_clock();
            let hello = client_hello("server", &context, &config, platform, &mut *r, &mut *clock)
                .expect("the test's hello fits");
            p.client_random = hello.client_random;
            p.transcript = hello.message.clone();
            let mut ssl =
                Ssl::connect_with_hello("server", context, config, platform, hello, r, clock);
            ssl.do_handshake_trusting().unwrap();
            ssl.take_output();
            ssl
        };
        let flight = [
            p.server_hello(0xc02f, &[]),
            p.certificate(&[&cert]),
            p.server_key_exchange(29, ServerKey::Rsa, 0x0401, false),
            p.send(request),
            p.server_hello_done(),
        ]
        .concat();
        assert_eq!(p.handshake(&flight), Ok(HandshakeStatus::WantRead));
        let out = p.ssl.take_output();
        assert_eq!(
            &out[..12],
            &[22, 3, 3, 0, 7, 11, 0, 0, 3, 0, 0, 0],
            "an empty certificate_list first"
        );
    }

    /// Flight-shape refusals: an empty chain, a non-empty ServerHelloDone, and a message after it.
    #[test]
    fn flight_refusals() {
        let mut p = Peer::new(false);
        let flight = [p.server_hello(0xc02f, &[]), p.certificate(&[])].concat();
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::DECODE_ERROR, SSL_AD_DECODE_ERROR)
        );

        let mut p = Peer::new(false);
        let mut flight = p.rsa_flight(&[]);
        let n = flight.len();
        flight.truncate(n - 9);
        flight.extend(record(22, &[14, 0, 0, 1, 0]));
        assert_eq!(
            p.handshake(&flight),
            refused(Reason::DECODE_ERROR, SSL_AD_DECODE_ERROR)
        );

        let mut p = Peer::new(false);
        let mut flight = p.rsa_flight(&[]);
        flight.extend(record(22, &[14, 0, 0, 0]));
        let n = flight.len();
        // The second ServerHelloDone in the same record as the first.
        let merged = [&flight[..n - 18], &record(22, &[14, 0, 0, 0, 14, 0, 0, 0])].concat();
        assert_eq!(
            p.handshake(&merged),
            refused(Reason::EXCESS_HANDSHAKE_DATA, SSL_AD_UNEXPECTED_MESSAGE)
        );
    }
}

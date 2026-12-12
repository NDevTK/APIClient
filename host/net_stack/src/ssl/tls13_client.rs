//! The TLS 1.3 client handshake (RFC 8446 §2 Protocol Overview) as BoringSSL's ssl/tls13_client.cc runs it,
//! from the server's first reply to the client's Finished. Each state reads at most one message; every refusal
//! names the alert BoringSSL sends for it.
//!
//! Named residual. Not covered: verification of the server's chain (ssl_verify_peer_cert, Chrome's
//! CertVerifyProcBuiltin), so any chain whose leaf key signs the transcript completes; a client certificate
//! with its CertificateVerify; resumption and early data. Next diffs: design §5's verifier (gate G2), then
//! tickets as zone state. Absent verification shows as a handshake completing with a certificate Chrome
//! refuses, which is why the switch commit waits on G2.

use sha2::Digest as _;

use super::bytestring::Cbs;
use super::client_hello::{HelloInputs, ext};
use super::extensions::{
    ssl_ext_key_share_parse_serverhello, ssl_parse_serverhello_tlsext, tls1_check_group_id,
    tls1_parse_peer_sigalgs,
};
use super::handshake::{
    SslExtension, SslHandshake, Tls13State, Wait, ssl_check_message_type, ssl_parse_extensions,
};
use super::handshake_client::{ParsedServerHello, parse_server_hello_tls13};
use super::s3_both::SslMessage;
use super::ssl_config::TLS1_3_VERSION;
use super::ssl_session::{
    SSL_DEFAULT_SESSION_AUTH_TIMEOUT, SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT, SslSession,
};
use super::tls_record::{
    Reason, SSL_AD_DECODE_ERROR, SSL_AD_ILLEGAL_PARAMETER, SSL_AD_MISSING_EXTENSION,
    SSL_AD_UNEXPECTED_MESSAGE, Ssl3State, SslError,
};
use super::tls13_both::{
    SSL3_MT_CERTIFICATE, SSL3_MT_CERTIFICATE_REQUEST, SSL3_MT_CERTIFICATE_VERIFY,
    SSL3_MT_COMPRESSED_CERTIFICATE, SSL3_MT_ENCRYPTED_EXTENSIONS, SSL3_MT_FINISHED,
    handshake_message, tls13_empty_certificate_message, tls13_finished_message,
    tls13_process_certificate, tls13_process_certificate_verify, tls13_process_finished,
};
use super::tls13_enc::{
    CLIENT_APPLICATION_TRAFFIC, CLIENT_HANDSHAKE_TRAFFIC, Direction, EXPORTER_MASTER, KeySchedule,
    RESUMPTION_MASTER, SERVER_APPLICATION_TRAFFIC, SERVER_HANDSHAKE_TRAFFIC, session_psk,
    tls13_digest, tls13_set_traffic_key,
};

/// RFC 9849 §7.2: the ECH acceptance signal's length in a HelloRetryRequest's encrypted_client_hello.
const ECH_CONFIRMATION_SIGNAL_LEN: usize = 8;

fn decode_error() -> SslError {
    SslError::alert(Reason::DECODE_ERROR, SSL_AD_DECODE_ERROR)
}

/// check_ech_confirmation for a client that offered no ECHConfig (ECH GREASE or none): nothing is accepted,
/// but a HelloRetryRequest's encrypted_client_hello must still be the 8-byte signal's length.
fn check_ech_confirmation(server_hello: &ParsedServerHello) -> Result<(), SslError> {
    if !server_hello.is_hello_retry_request() {
        return Ok(());
    }
    let [ech] = ssl_parse_extensions(
        server_hello.extensions,
        [SslExtension::new(ext::ENCRYPTED_CLIENT_HELLO)],
        true,
    )?;
    if ech.is_some_and(|e| e.len() != ECH_CONFIRMATION_SIGNAL_LEN) {
        return Err(decode_error());
    }
    Ok(())
}

/// do_read_hello_retry_request: the server's first message after it chose TLS 1.3. A ChangeCipherSpec is
/// queued for the next flight (RFC 8446 Appendix D.4), the suite fixes the transcript hash, and a
/// HelloRetryRequest (§4.1.4) records its cookie and requested group.
fn do_read_hello_retry_request(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    s3.add_change_cipher_spec()?;
    let server_hello = parse_server_hello_tls13(&msg, &hs.hello.session_id)?;
    let offered = super::cipher_suites::tls13_cipher_suites(hs.platform.aes_hardware);
    if !offered.contains(&server_hello.cipher_suite) {
        return Err(SslError::alert(
            Reason::WRONG_CIPHER_RETURNED,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    hs.new_cipher = Some(server_hello.cipher_suite);
    let is_hrr = server_hello.is_hello_retry_request();
    hs.transcript
        .init_hash(tls13_digest(server_hello.cipher_suite));
    if is_hrr {
        hs.transcript.update_for_hello_retry_request();
    }
    check_ech_confirmation(&server_hello)?;
    if !is_hrr {
        hs.tls13_state = Tls13State::ReadServerHello;
        return Ok(Wait::Ok);
    }

    let [cookie, key_share, _supported_versions, _ech] = ssl_parse_extensions(
        server_hello.extensions,
        [
            SslExtension::new(ext::COOKIE),
            SslExtension::new(ext::KEY_SHARE),
            SslExtension::new(ext::SUPPORTED_VERSIONS),
            SslExtension {
                ext_type: ext::ENCRYPTED_CLIENT_HELLO,
                allowed: hs.hello.ech_outer.is_some(),
            },
        ],
        false,
    )?;
    if cookie.is_none() && key_share.is_none() {
        return Err(SslError::alert(
            Reason::EMPTY_HELLO_RETRY_REQUEST,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    if let Some(mut data) = cookie {
        let value = data.get_u16_length_prefixed().ok_or_else(decode_error)?;
        if value.is_empty() || !data.is_empty() {
            return Err(decode_error());
        }
        hs.cookie = value.data().to_vec();
    }
    let mut group = None;
    if let Some(mut data) = key_share {
        let group_id = data.get_u16().ok_or_else(decode_error)?;
        if !data.is_empty() {
            return Err(decode_error());
        }
        let version = s3.version().expect("TLS 1.3 was negotiated");
        // The group must be supported, and not one the first ClientHello already shared.
        if !tls1_check_group_id(hs, version, group_id)
            || hs.hello.key_shares.iter().any(|k| k.group_id() == group_id)
        {
            return Err(SslError::alert(
                Reason::WRONG_CURVE,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        group = Some(group_id);
    }

    hs.transcript.update(&msg.raw);
    // HelloRetryRequest ends the server's flight.
    if s3.has_unprocessed_handshake_data() {
        return Err(SslError::alert(
            Reason::EXCESS_HANDSHAKE_DATA,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    s3.next_message();
    s3.used_hello_retry_request = true;
    hs.retry_group = group;
    hs.tls13_state = Tls13State::SendSecondClientHello;
    Ok(Wait::Ok)
}

/// do_send_second_client_hello.
fn do_send_second_client_hello(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let group = hs.retry_group.take();
    let inputs = HelloInputs {
        host: &hs.host,
        context: &hs.context,
        config: &hs.config,
        platform: hs.platform,
    };
    hs.hello.retry(&inputs, group, &hs.cookie, &mut *hs.rng);
    hs.transcript.update(&hs.hello.message);
    s3.add_message(&hs.hello.message)?;
    hs.tls13_state = Tls13State::ReadServerHello;
    Ok(Wait::Flush)
}

/// do_read_server_hello: the ServerHello after any retry. It must repeat the retry's suite and TLS 1.3, carry
/// the server's key share (this client offers no PSK and no PAKE), and starts the key schedule: the shared
/// secret becomes the Handshake Secret, and both directions move to handshake traffic keys.
fn do_read_server_hello(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    let server_hello = parse_server_hello_tls13(&msg, &hs.hello.session_id)?;
    if server_hello.is_hello_retry_request() {
        return Err(SslError::alert(
            Reason::UNEXPECTED_MESSAGE,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    let cipher = hs.new_cipher.expect("chosen in the server's first message");
    if server_hello.cipher_suite != cipher {
        return Err(SslError::alert(
            Reason::WRONG_CIPHER_RETURNED,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    s3.server_random.copy_from_slice(server_hello.random);

    let [key_share, _pre_shared_key, supported_versions, _pake] = ssl_parse_extensions(
        server_hello.extensions,
        [
            SslExtension {
                ext_type: ext::KEY_SHARE,
                allowed: !hs.hello.key_shares.is_empty(),
            },
            SslExtension {
                ext_type: ext::PRE_SHARED_KEY,
                allowed: false,
            },
            SslExtension::new(ext::SUPPORTED_VERSIONS),
            SslExtension {
                ext_type: ext::PAKE,
                allowed: false,
            },
        ],
        false,
    )?;
    let version_ok = supported_versions.is_some_and(|mut v| {
        v.get_u16() == Some(TLS1_3_VERSION) && v.is_empty() && s3.version() == Some(TLS1_3_VERSION)
    });
    if !version_ok {
        return Err(SslError::alert(
            Reason::SECOND_SERVERHELLO_VERSION_MISMATCH,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    // Certificate authentication with per-connection forward secrecy: the key share is required.
    let Some(key_share) = key_share else {
        return Err(SslError::alert(
            Reason::MISSING_KEY_SHARE,
            SSL_AD_MISSING_EXTENSION,
        ));
    };

    // ssl_get_new_session: TLS 1.3 tickets authenticate, so they live longer than TLS 1.2's.
    hs.new_session = Some(SslSession {
        ssl_version: TLS1_3_VERSION,
        cipher,
        timeout: SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT,
        auth_timeout: SSL_DEFAULT_SESSION_AUTH_TIMEOUT,
        ..SslSession::default()
    });
    let digest = tls13_digest(cipher);
    let mut key_schedule = KeySchedule::new(digest, None);
    let shared_secret = ssl_ext_key_share_parse_serverhello(hs, key_share)?;
    key_schedule.advance(&shared_secret);
    hs.transcript.update(&msg.raw);
    // tls13_derive_handshake_secrets over ClientHello..ServerHello.
    let hash = hs.transcript.get_hash();
    hs.client_handshake_secret = key_schedule.derive_secret(CLIENT_HANDSHAKE_TRAFFIC, &hash);
    hs.server_handshake_secret = key_schedule.derive_secret(SERVER_HANDSHAKE_TRAFFIC, &hash);
    hs.key_schedule = Some(key_schedule);
    tls13_set_traffic_key(s3, Direction::Seal, cipher, &hs.client_handshake_secret)?;
    tls13_set_traffic_key(s3, Direction::Open, cipher, &hs.server_handshake_secret)?;
    s3.next_message();
    hs.tls13_state = Tls13State::ReadEncryptedExtensions;
    Ok(Wait::Ok)
}

/// do_read_encrypted_extensions (RFC 8446 §4.3.1).
fn do_read_encrypted_extensions(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    ssl_check_message_type(&msg, SSL3_MT_ENCRYPTED_EXTENSIONS)?;
    let mut body = Cbs::new(msg.body());
    let extensions = body.get_u16_length_prefixed().ok_or_else(decode_error)?;
    if !body.is_empty() {
        return Err(decode_error());
    }
    ssl_parse_serverhello_tlsext(hs, s3, extensions)?;
    hs.new_session().early_alpn = s3.alpn_selected.clone();
    hs.transcript.update(&msg.raw);
    s3.next_message();
    hs.tls13_state = Tls13State::ReadCertificateRequest;
    Ok(Wait::Ok)
}

/// do_read_certificate_request (RFC 8446 §4.3.2): optional; an empty context during the handshake, the
/// signature algorithms required, certificate authorities a non-empty list of names when present.
fn do_read_certificate_request(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    if msg.msg_type != SSL3_MT_CERTIFICATE_REQUEST {
        hs.tls13_state = Tls13State::ReadServerCertificate;
        return Ok(Wait::Ok);
    }
    let mut body = Cbs::new(msg.body());
    let (Some(context), Some(extensions)) = (
        body.get_u8_length_prefixed(),
        body.get_u16_length_prefixed(),
    ) else {
        return Err(decode_error());
    };
    if !context.is_empty() || !body.is_empty() {
        return Err(decode_error());
    }
    let [sigalgs, ca] = ssl_parse_extensions(
        extensions,
        [
            SslExtension::new(ext::SIGNATURE_ALGORITHMS),
            SslExtension::new(ext::CERTIFICATE_AUTHORITIES),
        ],
        true,
    )
    .map_err(|e| {
        SslError {
            reason: Reason::DECODE_ERROR,
            ..e
        }
        .after(e.reason)
    })?;
    let Some(mut sigalgs) = sigalgs else {
        return Err(decode_error());
    };
    match sigalgs.get_u16_length_prefixed() {
        Some(list) if tls1_parse_peer_sigalgs(hs, list) => {}
        _ => return Err(decode_error()),
    }
    if let Some(mut ca) = ca {
        // SSL_parse_CA_list: a u16-prefixed list of u16-prefixed distinguished names.
        let parse_error = SslError::alert(Reason::ERROR_PARSING_EXTENSION, SSL_AD_DECODE_ERROR);
        let mut child = ca.get_u16_length_prefixed().ok_or(parse_error)?;
        let mut names = Vec::new();
        while !child.is_empty() {
            names.push(
                child
                    .get_u16_length_prefixed()
                    .ok_or(parse_error)?
                    .data()
                    .to_vec(),
            );
        }
        if names.is_empty() || !ca.is_empty() {
            return Err(parse_error);
        }
        hs.ca_names = names;
    }
    hs.cert_request = true;
    hs.transcript.update(&msg.raw);
    s3.next_message();
    hs.tls13_state = Tls13State::ReadServerCertificate;
    Ok(Wait::Ok)
}

/// do_read_server_certificate: a Certificate, or a CompressedCertificate.
fn do_read_server_certificate(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    if msg.msg_type != SSL3_MT_COMPRESSED_CERTIFICATE {
        ssl_check_message_type(&msg, SSL3_MT_CERTIFICATE)?;
    }
    tls13_process_certificate(hs, &msg)?;
    hs.transcript.update(&msg.raw);
    s3.next_message();
    hs.tls13_state = Tls13State::ReadServerCertificateVerify;
    Ok(Wait::Ok)
}

/// do_read_server_certificate_verify: the chain is verified, then the server's signature over the transcript.
fn do_read_server_certificate_verify(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    // ssl_verify_peer_cert: the named residual above; no verdict refuses the chain yet.
    ssl_check_message_type(&msg, SSL3_MT_CERTIFICATE_VERIFY)?;
    tls13_process_certificate_verify(hs, &msg)?;
    hs.transcript.update(&msg.raw);
    s3.next_message();
    hs.tls13_state = Tls13State::ReadServerFinished;
    Ok(Wait::Ok)
}

/// do_read_server_finished: the server's Finished, then the Master Secret and the application traffic
/// secrets over the transcript through it (tls13_derive_application_secrets). Finished ends the flight.
fn do_read_server_finished(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    ssl_check_message_type(&msg, SSL3_MT_FINISHED)?;
    tls13_process_finished(hs, &msg)?;
    hs.transcript.update(&msg.raw);
    let hash = hs.transcript.get_hash();
    let ks = hs.key_schedule.as_mut().expect("started at ServerHello");
    ks.advance_to_master();
    hs.client_traffic_secret_0 = ks.derive_secret(CLIENT_APPLICATION_TRAFFIC, &hash);
    hs.server_traffic_secret_0 = ks.derive_secret(SERVER_APPLICATION_TRAFFIC, &hash);
    s3.exporter_secret = ks.derive_secret(EXPORTER_MASTER, &hash);
    if s3.has_unprocessed_handshake_data() {
        return Err(SslError::alert(
            Reason::EXCESS_HANDSHAKE_DATA,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    s3.next_message();
    hs.tls13_state = Tls13State::SendClientEncryptedExtensions;
    Ok(Wait::Ok)
}

/// do_send_client_encrypted_extensions: with ALPS negotiated, the client's settings in an EncryptedExtensions
/// of its own under the new codepoint (alps_use_new_codepoint, as Chrome sets it).
fn do_send_client_encrypted_extensions(
    s3: &mut Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Wait, SslError> {
    let session = hs.new_session();
    if session.has_application_settings {
        let settings = session.local_application_settings.clone();
        let msg = handshake_message(SSL3_MT_ENCRYPTED_EXTENSIONS, |c| {
            c.add_u16_length_prefixed(|c| {
                c.add_u16(ext::APPLICATION_SETTINGS);
                c.add_u16_length_prefixed(|c| c.add_bytes(&settings));
            })
        });
        hs.transcript.update(&msg);
        s3.add_message(&msg)?;
    }
    hs.tls13_state = Tls13State::SendClientCertificate;
    Ok(Wait::Ok)
}

/// do_send_client_certificate: answered only when the server asked. Chrome's certificate callback either has
/// the person's choice, which here is always to send none, or stops the handshake to ask for one
/// (SSLClientSocketImpl::ClientCertRequestCallback, ERR_SSL_CLIENT_AUTH_CERT_NEEDED).
fn do_send_client_certificate(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    if !hs.cert_request {
        hs.tls13_state = Tls13State::CompleteSecondFlight;
        return Ok(Wait::Ok);
    }
    if !hs.config.send_client_cert {
        return Ok(Wait::X509Lookup);
    }
    let msg = tls13_empty_certificate_message();
    hs.transcript.update(&msg);
    s3.add_message(&msg)?;
    hs.tls13_state = Tls13State::CompleteSecondFlight;
    Ok(Wait::Ok)
}

/// do_complete_second_flight: the client's Finished, application traffic keys in both directions, and the
/// resumption master secret over the transcript through the client's Finished.
fn do_complete_second_flight(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let finished = tls13_finished_message(hs);
    hs.transcript.update(&finished);
    s3.add_message(&finished)?;
    let cipher = hs.new_cipher.expect("chosen at ServerHello");
    tls13_set_traffic_key(s3, Direction::Seal, cipher, &hs.client_traffic_secret_0)?;
    tls13_set_traffic_key(s3, Direction::Open, cipher, &hs.server_traffic_secret_0)?;
    let hash = hs.transcript.get_hash();
    let secret = hs
        .key_schedule
        .as_ref()
        .expect("started at ServerHello")
        .derive_secret(RESUMPTION_MASTER, &hash);
    hs.new_session().secret = secret;
    hs.tls13_state = Tls13State::Done;
    Ok(Wait::Flush)
}

/// tls13_client_handshake: runs states until one waits; Ok(Wait::Ok) once the handshake is done.
pub fn tls13_client_handshake(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    loop {
        let wait = match hs.tls13_state {
            Tls13State::ReadHelloRetryRequest => do_read_hello_retry_request(s3, hs)?,
            Tls13State::SendSecondClientHello => do_send_second_client_hello(s3, hs)?,
            Tls13State::ReadServerHello => do_read_server_hello(s3, hs)?,
            Tls13State::ReadEncryptedExtensions => do_read_encrypted_extensions(s3, hs)?,
            Tls13State::ReadCertificateRequest => do_read_certificate_request(s3, hs)?,
            Tls13State::ReadServerCertificate => do_read_server_certificate(s3, hs)?,
            Tls13State::ReadServerCertificateVerify => do_read_server_certificate_verify(s3, hs)?,
            Tls13State::ReadServerFinished => do_read_server_finished(s3, hs)?,
            Tls13State::SendClientEncryptedExtensions => {
                do_send_client_encrypted_extensions(s3, hs)?
            }
            Tls13State::SendClientCertificate => do_send_client_certificate(s3, hs)?,
            Tls13State::CompleteSecondFlight => do_complete_second_flight(s3, hs)?,
            Tls13State::Done => return Ok(Wait::Ok),
        };
        if wait != Wait::Ok {
            return Ok(wait);
        }
    }
}

/// tls13_create_session_with_ticket (RFC 8446 §4.6.1 New Session Ticket Message): the established session with
/// the ticket's fields, its lifetime capped by the server's, and its PSK derived from the resumption master
/// secret and the ticket's nonce. early_data's max size and tls_flags' resumption across names are read; other
/// extensions are ignored, as a NewSessionTicket's may be.
pub fn tls13_create_session_with_ticket(
    s3: &Ssl3State,
    msg: &SslMessage,
) -> Result<SslSession, SslError> {
    let mut session = s3
        .established_session
        .clone()
        .expect("a ticket follows the handshake");
    let mut body = Cbs::new(msg.body());
    let (Some(server_timeout), Some(ticket_age_add), Some(nonce), Some(ticket), Some(extensions)) = (
        body.get_u32(),
        body.get_u32(),
        body.get_u8_length_prefixed(),
        body.get_u16_length_prefixed(),
        body.get_u16_length_prefixed(),
    ) else {
        return Err(decode_error());
    };
    if ticket.is_empty() || !body.is_empty() {
        return Err(decode_error());
    }
    session.timeout = session.timeout.min(server_timeout);
    session.ticket_age_add = ticket_age_add;
    session.ticket = ticket.data().to_vec();
    session.secret = session_psk(tls13_digest(session.cipher), &session.secret, nonce.data());

    let [early_data, flags] = ssl_parse_extensions(
        extensions,
        [
            SslExtension::new(EXT_EARLY_DATA),
            SslExtension::new(EXT_TLS_FLAGS),
        ],
        true,
    )?;
    if let Some(mut data) = early_data {
        session.ticket_max_early_data = data.get_u32().ok_or_else(decode_error)?;
        if !data.is_empty() {
            return Err(decode_error());
        }
    }
    if let Some(data) = flags {
        // ssl_parse_flags_extension_request: a non-empty little-endian bit string with no trailing zero byte;
        // flags this client does not know are ignored in a request.
        let mut copy = data;
        let bits = copy.get_u8_length_prefixed().ok_or_else(decode_error)?;
        if !copy.is_empty() || bits.is_empty() {
            return Err(decode_error());
        }
        if bits.data().last() == Some(&0) {
            return Err(SslError::alert(
                Reason::DECODE_ERROR,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        let mut padded = [0u8; 4];
        let n = bits.len().min(4);
        padded[..n].copy_from_slice(&bits.data()[..n]);
        session.is_resumable_across_names =
            u32::from_le_bytes(padded) & K_SSL_FLAG_RESUMPTION_ACROSS_NAMES != 0;
    }
    session.session_id = sha2::Sha256::digest(&session.ticket).to_vec();
    Ok(session)
}

/// The early_data and tls_flags (draft-ietf-tls-tlsflags) codepoints, and the flag bit that marks a ticket
/// resumable on other names (kSSLFlagResumptionAcrossNames).
const EXT_EARLY_DATA: u16 = 42;
const EXT_TLS_FLAGS: u16 = 62;
const K_SSL_FLAG_RESUMPTION_ACROSS_NAMES: u32 = 1 << 8;

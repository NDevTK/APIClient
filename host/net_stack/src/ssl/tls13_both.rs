//! The TLS 1.3 messages BoringSSL's ssl/tls13_both.cc reads and writes for either side, as a client uses them:
//! the server's Certificate (RFC 8446 §4.4.2, or RFC 8879's CompressedCertificate), its CertificateVerify
//! (§4.4.3), the Finished messages (§4.4.4), and the client's own empty Certificate.

use subtle::ConstantTimeEq;

use super::bytestring::{Cbb, CbbBody, Cbs};
use super::client_hello::ext;
use super::extensions::ssl_is_sct_list_valid;
use super::handshake::{SslExtension, SslHandshake, ssl_parse_extensions};
use super::s3_both::SslMessage;
use super::ssl_cert::{KeyUsage, KeyUsageError, ssl_cert_check_key_usage, ssl_cert_parse_pubkey};
use super::ssl_config::TLS1_3_VERSION;
use super::ssl_privkey::{VERIFY_PREFS, ssl_pkey_supports_algorithm, ssl_public_key_verify};
use super::ssl_session::SslSession;
use super::tls_record::{
    Reason, SSL_AD_CERTIFICATE_REQUIRED, SSL_AD_DECODE_ERROR, SSL_AD_DECRYPT_ERROR,
    SSL_AD_ILLEGAL_PARAMETER, SSL_AD_UNEXPECTED_MESSAGE, Shutdown, Ssl3State, SslError,
};
use super::tls13_client::tls13_create_session_with_ticket;
use super::tls13_enc::{Direction, tls13_rotate_traffic_key, verify_data};

/// RFC 8446 §4 HandshakeType values.
pub const SSL3_MT_NEW_SESSION_TICKET: u8 = 4;
pub const SSL3_MT_ENCRYPTED_EXTENSIONS: u8 = 8;
pub const SSL3_MT_CERTIFICATE: u8 = 11;
pub const SSL3_MT_CERTIFICATE_REQUEST: u8 = 13;
pub const SSL3_MT_CERTIFICATE_VERIFY: u8 = 15;
pub const SSL3_MT_FINISHED: u8 = 20;
pub const SSL3_MT_COMPRESSED_CERTIFICATE: u8 = 25;

/// RFC 8879 §3 brotli, the one algorithm net/ssl/cert_compression.cc registers, and the limit on a
/// certificate message's uncompressed length (max_cert_list, SSL_MAX_CERT_LIST_DEFAULT).
const TLSEXT_CERT_COMPRESSION_BROTLI: u16 = 2;
const SSL_MAX_CERT_LIST_DEFAULT: u32 = 1024 * 100;

fn decode_error() -> SslError {
    SslError::alert(Reason::DECODE_ERROR, SSL_AD_DECODE_ERROR)
}

/// A handshake message of `msg_type` with `body` (type, 24-bit length, body). Every message the client sends
/// carries values this codebase sized (its own shares, keys, MACs and configuration), so one too long for its
/// prefix is a broken invariant.
pub fn handshake_message<B: CbbBody>(msg_type: u8, body: impl FnOnce(&mut Cbb) -> B) -> Vec<u8> {
    let mut c = Cbb::new();
    c.add_u8(msg_type);
    c.add_u24_length_prefixed(body)
        .expect("a client's own handshake message fits its u24 prefix");
    c.into_bytes()
}

/// DecompressBrotliCert (net/ssl/cert_compression.cc): BrotliDecoderDecompress into exactly
/// `uncompressed_len` bytes. A stream that ends short, needs more room, or does not decode fails; bytes after
/// the stream's end are ignored, as the one-shot decoder ignores them.
fn decompress_brotli_cert(compressed: &[u8], uncompressed_len: usize) -> Option<Vec<u8>> {
    use brotli_decompressor::{BrotliDecompressStream, BrotliResult, BrotliState, StandardAlloc};
    let mut state = BrotliState::new(
        StandardAlloc::default(),
        StandardAlloc::default(),
        StandardAlloc::default(),
    );
    let mut out = vec![0u8; uncompressed_len];
    let (mut available_in, mut input_offset) = (compressed.len(), 0);
    let (mut available_out, mut output_offset, mut total_out) = (uncompressed_len, 0, 0);
    let result = BrotliDecompressStream(
        &mut available_in,
        &mut input_offset,
        compressed,
        &mut available_out,
        &mut output_offset,
        &mut out,
        &mut total_out,
        &mut state,
    );
    (matches!(result, BrotliResult::ResultSuccess) && total_out == uncompressed_len).then_some(out)
}

/// tls13_process_certificate for a server's Certificate or CompressedCertificate, which must carry a chain:
/// an empty request context; each entry a non-empty certificate and its extensions (status_request and
/// signed_certificate_timestamp, kept for the leaf; trust_anchors, empty and on the leaf only, when trust
/// anchors were requested); the leaf's key, whose KeyUsage must allow signing.
pub fn tls13_process_certificate(hs: &mut SslHandshake, msg: &SslMessage) -> Result<(), SslError> {
    let decompressed;
    let mut body = Cbs::new(msg.body());
    if msg.msg_type == SSL3_MT_COMPRESSED_CERTIFICATE {
        let (Some(alg_id), Some(uncompressed_len), Some(compressed)) = (
            body.get_u16(),
            body.get_u24(),
            body.get_u24_length_prefixed(),
        ) else {
            return Err(decode_error());
        };
        if !body.is_empty() {
            return Err(decode_error());
        }
        if uncompressed_len > SSL_MAX_CERT_LIST_DEFAULT {
            return Err(SslError::alert(
                Reason::UNCOMPRESSED_CERT_TOO_LARGE,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        if alg_id != TLSEXT_CERT_COMPRESSION_BROTLI {
            return Err(SslError::alert(
                Reason::UNKNOWN_CERT_COMPRESSION_ALG,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        decompressed = decompress_brotli_cert(compressed.data(), uncompressed_len as usize).ok_or(
            SslError::alert(Reason::CERT_DECOMPRESSION_FAILED, SSL_AD_DECODE_ERROR),
        )?;
        body = Cbs::new(&decompressed);
    } else {
        debug_assert_eq!(msg.msg_type, super::tls13_both::SSL3_MT_CERTIFICATE);
    }

    let (Some(context), Some(mut certificate_list)) = (
        body.get_u8_length_prefixed(),
        body.get_u24_length_prefixed(),
    ) else {
        return Err(decode_error());
    };
    if !context.is_empty() || !body.is_empty() {
        return Err(decode_error());
    }

    let mut certs: Vec<Vec<u8>> = Vec::new();
    let mut pkey = None;
    let session = hs
        .new_session
        .as_mut()
        .expect("the new session is made at ServerHello");
    let trust_anchors_requested = !hs.context.trust_anchor_ids.is_empty();
    while !certificate_list.is_empty() {
        let (Some(certificate), Some(extensions)) = (
            certificate_list.get_u24_length_prefixed(),
            certificate_list.get_u16_length_prefixed(),
        ) else {
            return Err(SslError::alert(
                Reason::CERT_LENGTH_MISMATCH,
                SSL_AD_DECODE_ERROR,
            ));
        };
        if certificate.is_empty() {
            return Err(SslError::alert(
                Reason::CERT_LENGTH_MISMATCH,
                SSL_AD_DECODE_ERROR,
            ));
        }
        let is_first_entry = pkey.is_none();
        if is_first_entry {
            // ssl_cert_parse_pubkey's reason, then DECODE_ERROR.
            pkey = Some(
                ssl_cert_parse_pubkey(certificate.data()).map_err(|r| decode_error().after(r))?,
            );
            // TLS 1.3 signs with every certificate key, so its KeyUsage must allow digitalSignature.
            ssl_cert_check_key_usage(certificate.data(), KeyUsage::DigitalSignature).map_err(
                |e| {
                    SslError::alert(
                        match e {
                            KeyUsageError::CannotParseLeafCert => Reason::CANNOT_PARSE_LEAF_CERT,
                            KeyUsageError::KeyUsageBitIncorrect => Reason::KEY_USAGE_BIT_INCORRECT,
                        },
                        SSL_AD_ILLEGAL_PARAMETER,
                    )
                },
            )?;
        }
        certs.push(certificate.data().to_vec());

        // SSL_enable_ocsp_stapling and SSL_enable_signed_cert_timestamps are always set by Chrome.
        let [status_request, sct, trust_anchors] = ssl_parse_extensions(
            extensions,
            [
                SslExtension::new(ext::STATUS_REQUEST),
                SslExtension::new(ext::CERTIFICATE_TIMESTAMP),
                SslExtension {
                    ext_type: ext::TRUST_ANCHORS,
                    allowed: is_first_entry && trust_anchors_requested,
                },
            ],
            false,
        )?;
        if let Some(mut data) = status_request {
            // RFC 8446 §4.4.2.1: a CertificateStatus of type ocsp with a non-empty response.
            let (Some(1), Some(response)) = (data.get_u8(), data.get_u24_length_prefixed()) else {
                return Err(decode_error());
            };
            if response.is_empty() || !data.is_empty() {
                return Err(decode_error());
            }
            if certs.len() == 1 {
                session.ocsp_response = Some(response.data().to_vec());
            }
        }
        if let Some(data) = sct {
            if !ssl_is_sct_list_valid(data.data()) {
                return Err(SslError::alert(
                    Reason::ERROR_PARSING_EXTENSION,
                    SSL_AD_DECODE_ERROR,
                ));
            }
            if certs.len() == 1 {
                session.signed_cert_timestamp_list = Some(data.data().to_vec());
            }
        }
        if let Some(data) = trust_anchors {
            if !data.is_empty() {
                return Err(SslError::alert(
                    Reason::ERROR_PARSING_EXTENSION,
                    SSL_AD_DECODE_ERROR,
                ));
            }
            hs.peer_matched_trust_anchor = true;
        }
    }

    let Some(pkey) = pkey else {
        return Err(SslError::alert(
            Reason::PEER_DID_NOT_RETURN_A_CERTIFICATE,
            SSL_AD_CERTIFICATE_REQUIRED,
        ));
    };
    hs.peer_pubkey = Some(pkey);
    hs.new_session().certs = certs;
    Ok(())
}

/// tls13_get_cert_verify_signature_input for the server's signature (RFC 8446 §4.4.3): 64 spaces, the context
/// string with its zero separator, and the transcript hash through Certificate.
pub fn server_cert_verify_signature_input(transcript_hash: &[u8]) -> Vec<u8> {
    let mut input = vec![0x20; 64];
    input.extend_from_slice(b"TLS 1.3, server CertificateVerify\0");
    input.extend_from_slice(transcript_hash);
    input
}

/// tls12_check_peer_sigalg: an algorithm this client lists that fits the key at `version`.
pub fn tls12_check_peer_sigalg(
    hs: &SslHandshake,
    version: u16,
    sigalg: u16,
) -> Result<(), SslError> {
    let key = hs
        .peer_pubkey
        .as_ref()
        .expect("the signature follows the leaf's key");
    if !VERIFY_PREFS.contains(&sigalg) || !ssl_pkey_supports_algorithm(key, sigalg, version) {
        return Err(SslError::alert(
            Reason::WRONG_SIGNATURE_TYPE,
            SSL_AD_ILLEGAL_PARAMETER,
        ));
    }
    Ok(())
}

/// tls13_process_certificate_verify: the server's signature over the transcript by the leaf's key.
pub fn tls13_process_certificate_verify(
    hs: &mut SslHandshake,
    msg: &SslMessage,
) -> Result<(), SslError> {
    let mut body = Cbs::new(msg.body());
    let (Some(sigalg), Some(signature)) = (body.get_u16(), body.get_u16_length_prefixed()) else {
        return Err(decode_error());
    };
    if !body.is_empty() {
        return Err(decode_error());
    }
    tls12_check_peer_sigalg(hs, TLS1_3_VERSION, sigalg)?;
    hs.new_session().peer_signature_algorithm = sigalg;
    let input = server_cert_verify_signature_input(&hs.transcript.get_hash());
    let key = hs
        .peer_pubkey
        .as_ref()
        .expect("checked by tls12_check_peer_sigalg");
    if !ssl_public_key_verify(key, sigalg, TLS1_3_VERSION, signature.data(), &input) {
        return Err(SslError::alert(Reason::BAD_SIGNATURE, SSL_AD_DECRYPT_ERROR));
    }
    Ok(())
}

/// tls13_process_finished for the server's Finished: its verify_data from the server handshake traffic secret
/// over the transcript before it, compared in constant time (CBS_mem_equal).
pub fn tls13_process_finished(hs: &SslHandshake, msg: &SslMessage) -> Result<(), SslError> {
    let digest = hs
        .transcript
        .digest()
        .expect("the hash is chosen at ServerHello");
    let expected = verify_data(
        digest,
        &hs.server_handshake_secret,
        &hs.transcript.get_hash(),
    );
    let ok = msg.body().len() == expected.len() && bool::from(msg.body().ct_eq(&expected));
    if !ok {
        return Err(SslError::alert(
            Reason::DIGEST_CHECK_FAILED,
            SSL_AD_DECRYPT_ERROR,
        ));
    }
    Ok(())
}

/// tls13_add_finished's message for the client: verify_data from the client handshake traffic secret over the
/// transcript through the server's Finished and any client Certificate.
pub fn tls13_finished_message(hs: &SslHandshake) -> Vec<u8> {
    let digest = hs
        .transcript
        .digest()
        .expect("the hash is chosen at ServerHello");
    let data = verify_data(
        digest,
        &hs.client_handshake_secret,
        &hs.transcript.get_hash(),
    );
    handshake_message(SSL3_MT_FINISHED, |c| c.add_bytes(&data))
}

/// tls13_add_certificate with no credential: an empty request context and an empty certificate_list.
pub fn tls13_empty_certificate_message() -> Vec<u8> {
    handshake_message(SSL3_MT_CERTIFICATE, |c| {
        c.add_u8(0);
        c.add_u24_length_prefixed(|_| {})
    })
}

/// RFC 8446 §4 HandshakeType key_update and §4.6.3's KeyUpdateRequest values, and the consecutive KeyUpdates
/// read before the connection ends (kMaxKeyUpdates), so a peer cannot keep the reader busy without data.
pub const SSL3_MT_KEY_UPDATE: u8 = 24;
const SSL_KEY_UPDATE_NOT_REQUESTED: u8 = 0;
const SSL_KEY_UPDATE_REQUESTED: u8 = 1;
const K_MAX_KEY_UPDATES: u8 = 32;

/// tls13_add_key_update: a KeyUpdate sealed under the current write key, then the write key advances. One
/// unacknowledged update at a time: a write clears key_update_pending.
pub fn tls13_add_key_update(s3: &mut Ssl3State, request_type: u8) -> Result<(), SslError> {
    if s3.key_update_pending {
        return Ok(());
    }
    s3.add_message(&handshake_message(SSL3_MT_KEY_UPDATE, |c| {
        c.add_u8(request_type)
    }))?;
    tls13_rotate_traffic_key(s3, Direction::Seal)?;
    s3.key_update_pending = true;
    Ok(())
}

/// tls13_receive_key_update: the read key advances; an update that requests one is answered with an update
/// that does not.
fn tls13_receive_key_update(s3: &mut Ssl3State, msg: &SslMessage) -> Result<(), SslError> {
    let request = match msg.body() {
        &[r @ (SSL_KEY_UPDATE_NOT_REQUESTED | SSL_KEY_UPDATE_REQUESTED)] => r,
        _ => return Err(decode_error()),
    };
    tls13_rotate_traffic_key(s3, Direction::Open)?;
    if request == SSL_KEY_UPDATE_REQUESTED {
        tls13_add_key_update(s3, SSL_KEY_UPDATE_NOT_REQUESTED)?;
    }
    Ok(())
}

/// tls13_post_handshake for a client: a NewSessionTicket becomes a session for the zone, unless this side
/// has begun closing; a KeyUpdate advances keys; any other message is unexpected.
pub fn tls13_post_handshake(
    s3: &mut Ssl3State,
    msg: &SslMessage,
    new_sessions: &mut Vec<SslSession>,
    current_time: &mut dyn FnMut() -> u64,
) -> Result<(), SslError> {
    if msg.msg_type == SSL3_MT_NEW_SESSION_TICKET {
        if s3.write_shutdown != Shutdown::None {
            return Ok(());
        }
        new_sessions.push(tls13_create_session_with_ticket(s3, msg, current_time())?);
        return Ok(());
    }
    if msg.msg_type == SSL3_MT_KEY_UPDATE {
        s3.key_update_count += 1;
        if s3.key_update_count > K_MAX_KEY_UPDATES {
            return Err(SslError::alert(
                Reason::TOO_MANY_KEY_UPDATES,
                SSL_AD_UNEXPECTED_MESSAGE,
            ));
        }
        return tls13_receive_key_update(s3, msg);
    }
    s3.key_update_count = 0;
    Err(SslError::alert(
        Reason::UNEXPECTED_MESSAGE,
        SSL_AD_UNEXPECTED_MESSAGE,
    ))
}

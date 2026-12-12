//! What BoringSSL's ssl/handshake.cc shares between handshake messages: SSL_HANDSHAKE, the state of one
//! handshake in progress; the extensions block parser (RFC 8446 §4.2 Extensions); and the message type check.

use rand_core::CryptoRng;

use super::bytestring::Cbs;
use super::client_hello::{ClientHello, Platform};
use super::s3_both::SslMessage;
use super::ssl_config::{SslConfig, SslContextConfig};
use super::ssl_privkey::PeerKey;
use super::ssl_session::SslSession;
use super::ssl_transcript::SslTranscript;
use super::tls_record::{
    Reason, SSL_AD_CERTIFICATE_UNKNOWN, SSL_AD_DECODE_ERROR, SSL_AD_ILLEGAL_PARAMETER,
    SSL_AD_UNEXPECTED_MESSAGE, SSL_AD_UNSUPPORTED_EXTENSION, Ssl3State, SslError,
};
use super::tls13_enc::KeySchedule;

/// ssl_hs_wait_t: what the handshake waits on before its state machine runs again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Run the next state.
    Ok,
    /// Hand the flight written so far to the socket.
    Flush,
    /// Read a handshake record into the message buffer.
    ReadMessage,
    /// ssl_hs_read_server_hello: ReadMessage for the first ServerHello, where a handshake_failure alert answers
    /// the ClientHello.
    ReadServerHello,
    /// ssl_hs_x509_lookup: the server asked for a client certificate and the configuration has made no choice.
    X509Lookup,
    /// ssl_hs_certificate_verify: the verifier has not answered for the server's chain yet.
    CertificateVerify,
    /// ssl_hs_read_change_cipher_spec: read TLS 1.2's ChangeCipherSpec record.
    ReadChangeCipherSpec,
    /// ssl_hs_early_return: the handshake reports completion before it ends (TLS 1.2 False Start); the
    /// connection may write, and the next read resumes the handshake.
    EarlyReturn,
}

/// handshake_client.cc's client_hs_state_t, for the states this client reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientState {
    StartConnect,
    ReadServerHello,
    Tls13,
    ReverifyServerCertificate,
    ReadServerCertificate,
    ReadCertificateStatus,
    VerifyServerCertificate,
    ReadServerKeyExchange,
    ReadCertificateRequest,
    ReadServerHelloDone,
    SendClientCertificate,
    SendClientKeyExchange,
    SendClientFinished,
    FinishFlight,
    ReadSessionTicket,
    ProcessChangeCipherSpec,
    ReadServerFinished,
    FinishClientHandshake,
    Done,
}

/// tls13_client.cc's client_hs_state_t. A client that offers no early data and holds no certificate never
/// reaches send_end_of_early_data or send_client_certificate_verify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tls13State {
    ReadHelloRetryRequest,
    SendSecondClientHello,
    ReadServerHello,
    ReadEncryptedExtensions,
    ReadCertificateRequest,
    ReadServerCertificate,
    ReadServerCertificateVerify,
    ServerCertificateReverify,
    ReadServerFinished,
    SendClientEncryptedExtensions,
    SendClientCertificate,
    CompleteSecondFlight,
    Done,
}

/// SSL_HANDSHAKE for a client: everything one handshake holds until it completes or fails.
pub struct SslHandshake {
    pub(super) host: String,
    pub(super) context: SslContextConfig,
    pub(super) config: SslConfig,
    pub(super) platform: Platform,
    /// The CSPRNG a second ClientHello's key share draws from, and the clock every session timestamp and
    /// ticket age reads.
    pub(super) rng: Box<dyn CryptoRng + Send>,
    pub(super) current_time: super::ssl_lib::CurrentTimeCb,
    pub(super) state: ClientState,
    pub(super) tls13_state: Tls13State,
    pub(super) wait: Wait,
    pub(super) transcript: SslTranscript,
    /// The ClientHello sent, its shares (hs->key_shares, cleared once one is used) and its randomness.
    pub(super) hello: ClientHello,
    /// The HelloRetryRequest's cookie, and the group it asked for (None when it carried only a cookie, so the
    /// second ClientHello keeps the first one's shares).
    pub(super) cookie: Vec<u8>,
    pub(super) retry_group: Option<u16>,
    /// The cipher suite the server chose (hs->new_cipher).
    pub(super) new_cipher: Option<u16>,
    pub(super) key_schedule: Option<KeySchedule>,
    pub(super) client_handshake_secret: Vec<u8>,
    pub(super) server_handshake_secret: Vec<u8>,
    pub(super) client_traffic_secret_0: Vec<u8>,
    pub(super) server_traffic_secret_0: Vec<u8>,
    pub(super) new_session: Option<SslSession>,
    /// The leaf certificate's key, which the server's CertificateVerify is checked against.
    pub(super) peer_pubkey: Option<PeerKey>,
    /// A CertificateRequest arrived, with its signature algorithms and certificate authorities.
    pub(super) cert_request: bool,
    pub(super) peer_sigalgs: Vec<u16>,
    pub(super) ca_names: Vec<Vec<u8>>,
    /// The leaf's empty trust_anchors extension, and the server's EncryptedExtensions list
    /// (draft-ietf-tls-trust-anchor-ids).
    pub(super) peer_matched_trust_anchor: bool,
    pub(super) peer_available_trust_anchors: Vec<u8>,
    /// TLS 1.2's negotiation results: extended_master_secret (RFC 7627), a NewSessionTicket to come (RFC 5077
    /// §3.2), and a CertificateStatus that may come (RFC 6066 §8).
    pub(super) extended_master_secret: bool,
    pub(super) ticket_expected: bool,
    pub(super) certificate_status_expected: bool,
    /// The server's ECDHE public value from its ServerKeyExchange (hs->peer_key), dropped once encapsulated to.
    pub(super) peer_key: Vec<u8>,
    /// TLS 1.2's key block, derived once and cut for each direction (hs->key_block).
    pub(super) key_block: Vec<u8>,
    /// The handshake returned early for False Start (in_false_start), and application data may be written
    /// before it ends (can_early_write).
    pub(super) in_false_start: bool,
    pub(super) can_early_write: bool,
    /// The zone's session this handshake offered (ssl->session), kept until the server's ServerHello shows it
    /// resumed in TLS 1.2; a TLS 1.3 resumption moves it into new_session.
    pub(super) session: Option<SslSession>,
    /// The handshake made a session for the zone's cache (do_finish_client_handshake's has_new_session): a full
    /// handshake's, or a resumption's with a renewed ticket.
    pub(super) has_new_session: bool,
    /// The verifier's answer for this handshake's chain, handed in while it waits on CertificateVerify and
    /// taken by the state that asked.
    pub(super) cert_verify_result: Option<CertVerifyResult>,
}

impl SslHandshake {
    pub(super) fn new(
        host: &str,
        context: SslContextConfig,
        config: SslConfig,
        platform: Platform,
        hello: ClientHello,
        rng: Box<dyn CryptoRng + Send>,
        current_time: super::ssl_lib::CurrentTimeCb,
    ) -> Self {
        Self {
            host: host.to_owned(),
            context,
            config,
            platform,
            rng,
            current_time,
            state: ClientState::StartConnect,
            tls13_state: Tls13State::ReadHelloRetryRequest,
            wait: Wait::Ok,
            transcript: SslTranscript::new(),
            hello,
            cookie: Vec::new(),
            retry_group: None,
            new_cipher: None,
            key_schedule: None,
            client_handshake_secret: Vec::new(),
            server_handshake_secret: Vec::new(),
            client_traffic_secret_0: Vec::new(),
            server_traffic_secret_0: Vec::new(),
            new_session: None,
            peer_pubkey: None,
            cert_request: false,
            peer_sigalgs: Vec::new(),
            ca_names: Vec::new(),
            peer_matched_trust_anchor: false,
            peer_available_trust_anchors: Vec::new(),
            extended_master_secret: false,
            ticket_expected: false,
            certificate_status_expected: false,
            peer_key: Vec::new(),
            key_block: Vec::new(),
            in_false_start: false,
            can_early_write: false,
            session: None,
            has_new_session: false,
            cert_verify_result: None,
        }
    }

    /// ssl_handshake_session: the resumed session when the server resumed one, else the session being
    /// negotiated; the one TLS 1.2's keys and Finished derive from.
    pub(super) fn handshake_session(&self) -> &SslSession {
        self.session
            .as_ref()
            .or(self.new_session.as_ref())
            .expect("a session exists from ServerHello on")
    }

    /// The session being negotiated, which exists from ServerHello on.
    pub(super) fn new_session(&mut self) -> &mut SslSession {
        self.new_session
            .as_mut()
            .expect("the new session is made at ServerHello")
    }
}

/// The certificate verifier's answer for the server's chain (Chrome's HandleVerifyResult once no longer
/// pending): valid, or invalid with the //net error it queues, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertVerifyResult {
    Ok,
    Invalid { net_error: Option<i32> },
}

/// Whether ssl_verify_peer_cert finished (ssl_verify_ok) or waits on the verifier (ssl_verify_retry); its
/// ssl_verify_invalid is the Err.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verify {
    Ok,
    Retry,
}

/// ssl_verify_peer_cert under Chrome's configuration, SSL_VERIFY_PEER with a custom verify callback that
/// answers once its CertVerifier has. In a renegotiation the server may not change its certificate (the
/// triple handshake attack, mitls.org/pages/attacks/3SHAKE) and the established session's OCSP response and
/// SCTs stand for the identical chain, which is not verified again.
///
/// Named residual. Not covered: the verifier that answers, CertVerifyProcBuiltin over the Chrome Root Store;
/// today's callers are test drivers answering for themselves. Next diff: gate G2's verifier, which the
/// network process asks. Its absence shows as a handshake completing with a chain Chrome refuses.
pub(super) fn ssl_verify_peer_cert(
    s3: &Ssl3State,
    hs: &mut SslHandshake,
) -> Result<Verify, SslError> {
    if let Some(previous) = &s3.established_session {
        if hs.new_session().certs != previous.certs {
            return Err(SslError::alert(
                Reason::SERVER_CERT_CHANGED,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        let (ocsp, sct) = (
            previous.ocsp_response.clone(),
            previous.signed_cert_timestamp_list.clone(),
        );
        let session = hs.new_session();
        session.ocsp_response = ocsp;
        session.signed_cert_timestamp_list = sct;
        return Ok(Verify::Ok);
    }
    ssl_reverify_peer_cert(hs)
}

/// ssl_reverify_peer_cert, and ssl_verify_peer_cert's callback half: the verifier's answer, or a wait for it.
/// Chrome's callback sets no alert, so an invalid chain is certificate_unknown after the verifier's error.
pub(super) fn ssl_reverify_peer_cert(hs: &mut SslHandshake) -> Result<Verify, SslError> {
    match hs.cert_verify_result.take() {
        None => Ok(Verify::Retry),
        Some(CertVerifyResult::Ok) => Ok(Verify::Ok),
        Some(CertVerifyResult::Invalid { net_error }) => {
            let e = SslError::alert(
                Reason::CERTIFICATE_VERIFY_FAILED,
                SSL_AD_CERTIFICATE_UNKNOWN,
            );
            Err(match net_error {
                Some(n) => e.after(Reason::NetError(n)),
                None => e,
            })
        }
    }
}

/// ssl_check_message_type: a message of another type than the state expects is unexpected_message.
pub fn ssl_check_message_type(msg: &SslMessage, msg_type: u8) -> Result<(), SslError> {
    if msg.msg_type != msg_type {
        return Err(SslError::alert(
            Reason::UNEXPECTED_MESSAGE,
            SSL_AD_UNEXPECTED_MESSAGE,
        ));
    }
    Ok(())
}

/// An extension a message may carry: its type, and whether this message allows it (SSLExtension). A type
/// listed but not allowed is refused as unsolicited, as one not listed is unless unknown types are ignored.
#[derive(Clone, Copy, Debug)]
pub struct SslExtension {
    pub ext_type: u16,
    pub allowed: bool,
}

impl SslExtension {
    pub const fn new(ext_type: u16) -> Self {
        Self {
            ext_type,
            allowed: true,
        }
    }
}

/// ssl_parse_extensions: each of `wanted`'s bodies in `extensions`, or None where it is absent. A block that
/// does not parse is decode_error, a repeated type illegal_parameter, and an unexpected one
/// unsupported_extension (RFC 8446 §4.2: a client must refuse an extension it did not offer).
pub fn ssl_parse_extensions<'a, const N: usize>(
    extensions: Cbs<'a>,
    wanted: [SslExtension; N],
    ignore_unknown: bool,
) -> Result<[Option<Cbs<'a>>; N], SslError> {
    debug_assert!(
        !ignore_unknown || wanted.iter().all(|e| e.allowed),
        "a disallowed extension is only refused when unknown extensions are"
    );
    let mut found = [None; N];
    let mut c = extensions;
    while !c.is_empty() {
        let (Some(ext_type), Some(data)) = (c.get_u16(), c.get_u16_length_prefixed()) else {
            return Err(SslError::alert(Reason::PARSE_TLSEXT, SSL_AD_DECODE_ERROR));
        };
        let Some(i) = wanted
            .iter()
            .position(|e| e.ext_type == ext_type && e.allowed)
        else {
            if ignore_unknown {
                continue;
            }
            return Err(SslError::alert(
                Reason::UNEXPECTED_EXTENSION,
                SSL_AD_UNSUPPORTED_EXTENSION,
            ));
        };
        if found[i].is_some() {
            return Err(SslError::alert(
                Reason::DUPLICATE_EXTENSION,
                SSL_AD_ILLEGAL_PARAMETER,
            ));
        }
        found[i] = Some(data);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: SslExtension = SslExtension::new(1);
    const B: SslExtension = SslExtension::new(2);

    fn parse(block: &[u8], ignore_unknown: bool) -> Result<[Option<&[u8]>; 2], SslError> {
        ssl_parse_extensions(Cbs::new(block), [A, B], ignore_unknown)
            .map(|r| r.map(|e| e.map(|c| c.data())))
    }

    #[test]
    fn blocks() {
        assert_eq!(
            parse(&[0, 2, 0, 1, 7, 0, 9, 0, 0], true),
            Ok([None, Some(&[7][..])])
        );
        assert_eq!(parse(&[], false), Ok([None, None]));
        assert_eq!(
            parse(&[0, 9, 0, 0], false),
            Err(SslError::alert(
                Reason::UNEXPECTED_EXTENSION,
                SSL_AD_UNSUPPORTED_EXTENSION
            ))
        );
        assert_eq!(
            parse(&[0, 1, 0, 0, 0, 1, 0, 0], true),
            Err(SslError::alert(
                Reason::DUPLICATE_EXTENSION,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        assert_eq!(
            parse(&[0, 1, 0, 2, 0], true),
            Err(SslError::alert(Reason::PARSE_TLSEXT, SSL_AD_DECODE_ERROR))
        );
        let unsolicited = SslExtension {
            ext_type: 2,
            allowed: false,
        };
        assert_eq!(
            ssl_parse_extensions(Cbs::new(&[0, 2, 0, 0]), [A, unsolicited], false).map(|_| ()),
            Err(SslError::alert(
                Reason::UNEXPECTED_EXTENSION,
                SSL_AD_UNSUPPORTED_EXTENSION
            ))
        );
    }
}

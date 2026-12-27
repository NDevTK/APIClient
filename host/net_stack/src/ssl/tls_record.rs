//! The TLS record layer (RFC 8446 §5 Record Protocol) as BoringSSL's ssl/tls_record.cc and tls_method.cc run it
//! for a TLS client: Ssl3State, the connection's record-level state, opening one record of server bytes at a time
//! and sealing the records it writes. s3_pkt.rs and s3_both.rs add the per-content-type readers and writers.
//!
//! Every byte a server sends is input: a record this layer refuses yields an SslError naming the alert BoringSSL
//! sends for it, and nothing here asserts on those bytes.

use super::ssl_aead_ctx::{OpenError, SslAeadContext, TAG_LEN};
use super::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
use crypto::bytestring::CbbError;

/// RFC 8446 §5.1 ContentType values (BoringSSL's SSL3_RT_*).
pub const SSL3_RT_CHANGE_CIPHER_SPEC: u8 = 20;
pub const SSL3_RT_ALERT: u8 = 21;
pub const SSL3_RT_HANDSHAKE: u8 = 22;
pub const SSL3_RT_APPLICATION_DATA: u8 = 23;

pub const SSL3_RT_HEADER_LENGTH: usize = 5;

/// RFC 8446 §5.1: a record's fragment is at most 2^14 bytes.
pub const SSL3_RT_MAX_PLAIN_LENGTH: usize = 1 << 14;

/// include/openssl/ssl3.h's SSL3_RT_MAX_ENCRYPTED_LENGTH: the plaintext limit plus 256 bytes of padding and a
/// 64-byte MAC, the largest ciphertext a record may declare.
pub const SSL3_RT_MAX_ENCRYPTED_LENGTH: usize = 256 + 64 + SSL3_RT_MAX_PLAIN_LENGTH;

/// The only ChangeCipherSpec body (SSL3_MT_CCS).
pub const SSL3_MT_CCS: u8 = 1;

/// RFC 8446 §6 AlertLevel.
pub const SSL3_AL_WARNING: u8 = 1;
pub const SSL3_AL_FATAL: u8 = 2;

/// RFC 8446 §6 AlertDescription values, by BoringSSL's SSL_AD_* names (include/openssl/ssl.h).
pub const SSL_AD_CLOSE_NOTIFY: u8 = 0;
pub const SSL_AD_UNEXPECTED_MESSAGE: u8 = 10;
pub const SSL_AD_BAD_RECORD_MAC: u8 = 20;
pub const SSL_AD_DECRYPTION_FAILED: u8 = 21;
pub const SSL_AD_RECORD_OVERFLOW: u8 = 22;
pub const SSL_AD_DECOMPRESSION_FAILURE: u8 = 30;
pub const SSL_AD_HANDSHAKE_FAILURE: u8 = 40;
pub const SSL_AD_NO_CERTIFICATE: u8 = 41;
pub const SSL_AD_BAD_CERTIFICATE: u8 = 42;
pub const SSL_AD_UNSUPPORTED_CERTIFICATE: u8 = 43;
pub const SSL_AD_CERTIFICATE_REVOKED: u8 = 44;
pub const SSL_AD_CERTIFICATE_EXPIRED: u8 = 45;
pub const SSL_AD_CERTIFICATE_UNKNOWN: u8 = 46;
pub const SSL_AD_ILLEGAL_PARAMETER: u8 = 47;
pub const SSL_AD_UNKNOWN_CA: u8 = 48;
pub const SSL_AD_ACCESS_DENIED: u8 = 49;
pub const SSL_AD_DECODE_ERROR: u8 = 50;
pub const SSL_AD_DECRYPT_ERROR: u8 = 51;
pub const SSL_AD_EXPORT_RESTRICTION: u8 = 60;
pub const SSL_AD_PROTOCOL_VERSION: u8 = 70;
pub const SSL_AD_INSUFFICIENT_SECURITY: u8 = 71;
pub const SSL_AD_INTERNAL_ERROR: u8 = 80;
pub const SSL_AD_INAPPROPRIATE_FALLBACK: u8 = 86;
pub const SSL_AD_USER_CANCELLED: u8 = 90;
pub const SSL_AD_NO_RENEGOTIATION: u8 = 100;
pub const SSL_AD_MISSING_EXTENSION: u8 = 109;
pub const SSL_AD_UNSUPPORTED_EXTENSION: u8 = 110;
pub const SSL_AD_CERTIFICATE_UNOBTAINABLE: u8 = 111;
pub const SSL_AD_UNRECOGNIZED_NAME: u8 = 112;
pub const SSL_AD_BAD_CERTIFICATE_STATUS_RESPONSE: u8 = 113;
pub const SSL_AD_BAD_CERTIFICATE_HASH_VALUE: u8 = 114;
pub const SSL_AD_UNKNOWN_PSK_IDENTITY: u8 = 115;
pub const SSL_AD_CERTIFICATE_REQUIRED: u8 = 116;
pub const SSL_AD_NO_APPLICATION_PROTOCOL: u8 = 120;
pub const SSL_AD_ECH_REQUIRED: u8 = 121;

/// The consecutive empty records (kMaxEmptyRecords) and warning alerts (kMaxWarningAlerts) a peer may send
/// before the connection ends, so a peer cannot keep the reader looping without making progress.
const K_MAX_EMPTY_RECORDS: u8 = 32;
const K_MAX_WARNING_ALERTS: u8 = 4;

/// BoringSSL's error reason for each refusal (its OPENSSL_PUT_ERROR reason, by its SSL_R_ or ERR_R_ name), so
/// a refusal is read as BoringSSL reports it. A name with a CIPHER_ or EVP_ prefix is that library's reason,
/// which Chrome's MapOpenSSLErrorWithDetails passes over looking for an SSL one.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    ATTEMPT_TO_REUSE_SESSION_IN_DIFFERENT_CONTEXT,
    BAD_ALERT,
    BAD_CHANGE_CIPHER_SPEC,
    BAD_ECC_CERT,
    BAD_ECPOINT,
    BAD_HELLO_REQUEST,
    BAD_PACKET_LENGTH,
    BAD_SIGNATURE,
    CANNOT_PARSE_LEAF_CERT,
    CA_DN_TOO_LONG,
    CERT_DECOMPRESSION_FAILED,
    CERT_LENGTH_MISMATCH,
    CERTIFICATE_VERIFY_FAILED,
    /// CIPHER_R_BAD_DECRYPT: a record's AEAD (or TLS 1.2 CBC MAC and padding) did not verify.
    CIPHER_BAD_DECRYPT,
    DATA_LENGTH_TOO_LONG,
    DECODE_ERROR,
    DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
    DIGEST_CHECK_FAILED,
    DUPLICATE_EXTENSION,
    EMPTY_HELLO_RETRY_REQUEST,
    ENCRYPTED_LENGTH_TOO_LONG,
    ERROR_PARSING_EXTENSION,
    /// EVP_R_DECODE_ERROR: a SubjectPublicKeyInfo of a known algorithm that does not decode.
    EVP_DECODE_ERROR,
    /// EVP_R_UNSUPPORTED_ALGORITHM: a SubjectPublicKeyInfo of an algorithm or curve this client does not take.
    EVP_UNSUPPORTED_ALGORITHM,
    EXCESSIVE_MESSAGE_SIZE,
    EXCESS_HANDSHAKE_DATA,
    /// The peer's handshake_failure alert while the client waits for ServerHello, queued after that alert's
    /// reason (handshake.cc, crbug.com/446505); Chrome maps the pair to ERR_SSL_VERSION_OR_CIPHER_MISMATCH.
    HANDSHAKE_FAILURE_ON_CLIENT_HELLO,
    INTERNAL_ERROR,
    INVALID_ALPN_PROTOCOL,
    INVALID_OUTER_RECORD_TYPE,
    KEY_USAGE_BIT_INCORRECT,
    LENGTH_MISMATCH,
    MISSING_EXTENSION,
    MISSING_KEY_SHARE,
    NEGOTIATED_ALPS_WITHOUT_ALPN,
    NO_RENEGOTIATION,
    OLD_SESSION_CIPHER_NOT_RETURNED,
    OLD_SESSION_PRF_HASH_MISMATCH,
    OLD_SESSION_VERSION_NOT_RETURNED,
    OVERFLOW,
    PARSE_TLSEXT,
    PEER_DID_NOT_RETURN_A_CERTIFICATE,
    PROTOCOL_IS_SHUTDOWN,
    PSK_IDENTITY_NOT_FOUND,
    RENEGOTIATION_EMS_MISMATCH,
    RENEGOTIATION_ENCODING_ERR,
    RENEGOTIATION_MISMATCH,
    RESUMED_EMS_SESSION_WITHOUT_EMS_EXTENSION,
    RESUMED_NON_EMS_SESSION_WITH_EMS_EXTENSION,
    SECOND_SERVERHELLO_VERSION_MISMATCH,
    SERVER_CERT_CHANGED,
    SERVER_ECHOED_INVALID_SESSION_ID,
    /// SSL_set_tlsext_host_name's refusal of an empty server name or one over 255 bytes.
    SSL3_EXT_INVALID_SERVERNAME,
    TLS13_DOWNGRADE,
    TOO_MANY_EMPTY_FRAGMENTS,
    TOO_MANY_KEY_UPDATES,
    TOO_MANY_WARNING_ALERTS,
    UNCOMPRESSED_CERT_TOO_LARGE,
    UNEXPECTED_EXTENSION,
    UNEXPECTED_MESSAGE,
    UNEXPECTED_RECORD,
    UNKNOWN_ALERT_TYPE,
    UNKNOWN_CERT_COMPRESSION_ALG,
    UNSUPPORTED_COMPRESSION_ALGORITHM,
    UNSUPPORTED_PROTOCOL,
    WRONG_CERTIFICATE_TYPE,
    WRONG_CIPHER_RETURNED,
    WRONG_CURVE,
    WRONG_SIGNATURE_TYPE,
    WRONG_SSL_VERSION,
    WRONG_VERSION_NUMBER,
    /// The peer's fatal alert with this description (SSL_AD_REASON_OFFSET + description).
    PeerAlert(u8),
    /// A //net error the certificate verifier queued (OpenSSLPutNetError), by its negative value.
    NetError(i32),
    /// The peer's close_notify during the handshake (SSL_ERROR_ZERO_RETURN).
    ZeroReturn,
}

/// A refused record or write: why, and the fatal alert to send the peer, if any (none after the peer's own
/// fatal alert or a failed write). `cause` is the reason BoringSSL's error queue holds before `reason`, where
/// a callee pushed one first, so the queue reads [cause, reason] as Chrome's error mapping walks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SslError {
    pub reason: Reason,
    pub alert: Option<u8>,
    pub cause: Option<Reason>,
}

/// A message too long for a length prefix (CBB_flush's ERR_R_OVERFLOW): the write fails with no alert, as
/// ssl_write_client_hello's failure does.
impl From<CbbError> for SslError {
    fn from(_: CbbError) -> Self {
        Self::no_alert(Reason::OVERFLOW)
    }
}

impl SslError {
    pub fn alert(reason: Reason, alert: u8) -> Self {
        Self {
            reason,
            alert: Some(alert),
            cause: None,
        }
    }

    /// A refusal that sends no alert: the peer's own alert, or a write that cannot be made.
    pub fn no_alert(reason: Reason) -> Self {
        Self {
            reason,
            alert: None,
            cause: None,
        }
    }

    /// This refusal with `cause` queued before its reason.
    pub fn after(self, cause: Reason) -> Self {
        debug_assert!(self.cause.is_none(), "{self:?} already has a cause");
        Self {
            cause: Some(cause),
            ..self
        }
    }
}

/// tls_open_record's refusal for a record SSLAEADContext::Open did not open: bad_record_mac after the reason
/// Open queued, or internal_error where the sequence number would wrap.
fn open_error(e: OpenError) -> SslError {
    let bad_record_mac = SslError::alert(
        Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
        SSL_AD_BAD_RECORD_MAC,
    );
    match e {
        OpenError::BadPacketLength => bad_record_mac.after(Reason::BAD_PACKET_LENGTH),
        OpenError::BadDecrypt => bad_record_mac.after(Reason::CIPHER_BAD_DECRYPT),
        OpenError::SequenceExhausted(_) => SslError::alert(Reason::OVERFLOW, SSL_AD_INTERNAL_ERROR),
    }
}

/// ssl_open_record_t: what opening the next record of `input` did. Every arm but `Partial` and `Error` names
/// the bytes of `input` the record took, which the caller drops from its read buffer.
#[derive(Debug, PartialEq, Eq)]
pub enum Open<T> {
    /// The record is not whole yet: read until the buffer holds this many bytes, then call again.
    Partial(usize),
    /// The record was consumed and returns nothing (a skipped ChangeCipherSpec, a warning alert).
    Discard(usize),
    Success(usize, T),
    /// The peer's close_notify; every later read answers the same.
    CloseNotify(usize),
    Error(SslError),
}

/// What a well-formed alert record did to the read side.
enum ReadAlert {
    Skipped,
    CloseNotify,
}

/// One direction's record protection: none before keys are installed (the null cipher), TLS 1.3's AEAD, or a
/// TLS 1.2 suite's.
pub enum RecordCipher {
    Null,
    Tls13(SslAeadContext),
    Tls12(SslAeadContext),
}

/// ssl_shutdown_t for one direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shutdown {
    None,
    CloseNotify,
    Error,
}

/// SSL3_STATE's record-layer fields for a client connection.
pub struct Ssl3State {
    /// The negotiated wire version, once ServerHello (or HelloRetryRequest) fixed it. A client that offers no
    /// early data never holds an early version, so a set version is final (ssl_has_final_version).
    pub(super) version: Option<u16>,
    /// SSL_in_init: the handshake has not completed. False Start ends it before the server's Finished.
    pub(super) in_init: bool,
    pub(super) read_cipher: RecordCipher,
    pub(super) write_cipher: RecordCipher,
    pub(super) read_shutdown: Shutdown,
    pub(super) write_shutdown: Shutdown,
    pub(super) empty_record_count: u8,
    pub(super) warning_alert_count: u8,
    /// Handshake bytes read and not yet consumed as messages (hs_buf), and whether the first of them is a
    /// message the handshake holds (has_message).
    pub(super) hs_buf: Vec<u8>,
    pub(super) has_message: bool,
    /// Handshake messages waiting to be packed into encrypted records (pending_hs_data), and the sealed bytes
    /// waiting for the socket (pending_flight and write_buffer, which a stream transport need not tell apart).
    pub(super) pending_hs_data: Vec<u8>,
    pub(super) write_buffer: Vec<u8>,
    /// What the handshake fixed for the connection: the server's random, the ALPN protocol (empty when none),
    /// whether a HelloRetryRequest came, TLS 1.3's exporter_master_secret, and the established session.
    pub(super) server_random: [u8; 32],
    pub(super) alpn_selected: Vec<u8>,
    pub(super) used_hello_retry_request: bool,
    pub(super) exporter_secret: Vec<u8>,
    pub(super) established_session: Option<super::ssl_session::SslSession>,
    /// TLS 1.3's current traffic secret in each direction, which a KeyUpdate advances.
    pub(super) read_traffic_secret: Vec<u8>,
    pub(super) write_traffic_secret: Vec<u8>,
    /// Consecutive KeyUpdates read without application data between them (kMaxKeyUpdates bounds them), and
    /// whether a KeyUpdate this side sent awaits the next write, which suppresses another acknowledgment.
    pub(super) key_update_count: u8,
    pub(super) key_update_pending: bool,
    /// TLS 1.2's Finished verify_data of each side in the latest handshake (previous_client_finished and
    /// previous_server_finished), empty before the first, which renegotiation_info binds (RFC 5746 §3.2).
    pub(super) previous_client_finished: Vec<u8>,
    pub(super) previous_server_finished: Vec<u8>,
    /// The server resumed the offered session (session_reused).
    pub(super) session_reused: bool,
    /// The first handshake completed, so any later one is a renegotiation (initial_handshake_complete), and
    /// whether the server sent renegotiation_info in it, which every renegotiation must repeat
    /// (send_connection_binding).
    pub(super) initial_handshake_complete: bool,
    pub(super) send_connection_binding: bool,
    /// Renegotiations begun on this connection (total_renegotiations).
    pub(super) total_renegotiations: u32,
    /// A handshake of this connection reached its client certificate with the server having asked for one,
    /// where BoringSSL calls the certificate callback (cert_cb), which sets SSLClientSocketImpl's
    /// certificate_requested_.
    pub(super) certificate_requested: bool,
}

impl Default for Ssl3State {
    fn default() -> Self {
        Self::new()
    }
}

impl Ssl3State {
    pub fn new() -> Self {
        Self {
            version: None,
            in_init: true,
            read_cipher: RecordCipher::Null,
            write_cipher: RecordCipher::Null,
            read_shutdown: Shutdown::None,
            write_shutdown: Shutdown::None,
            empty_record_count: 0,
            warning_alert_count: 0,
            hs_buf: Vec::new(),
            has_message: false,
            pending_hs_data: Vec::new(),
            write_buffer: Vec::new(),
            server_random: [0; 32],
            alpn_selected: Vec::new(),
            used_hello_retry_request: false,
            exporter_secret: Vec::new(),
            established_session: None,
            read_traffic_secret: Vec::new(),
            write_traffic_secret: Vec::new(),
            key_update_count: 0,
            key_update_pending: false,
            previous_client_finished: Vec::new(),
            previous_server_finished: Vec::new(),
            session_reused: false,
            initial_handshake_complete: false,
            send_connection_binding: false,
            total_renegotiations: 0,
            certificate_requested: false,
        }
    }

    /// Fixes the wire version the server selected; the handshake calls it once, with a version it offered.
    pub fn set_version(&mut self, version: u16) {
        debug_assert!(
            version == TLS1_2_VERSION || version == TLS1_3_VERSION,
            "{version:#06x} is not a version this client offers"
        );
        debug_assert!(
            self.version.is_none_or(|v| v == version),
            "the version is fixed once"
        );
        self.version = Some(version);
    }

    pub fn version(&self) -> Option<u16> {
        self.version
    }

    pub fn in_init(&self) -> bool {
        self.in_init
    }

    fn is_tls13(&self) -> bool {
        self.version == Some(TLS1_3_VERSION)
    }

    /// A renegotiation's handshake begins over the established connection: the record layer is in a handshake
    /// again, and nothing is resumed yet.
    pub fn begin_renegotiation(&mut self) {
        debug_assert!(
            self.initial_handshake_complete && !self.in_init,
            "a renegotiation follows a completed handshake"
        );
        self.in_init = true;
        self.session_reused = false;
        self.total_renegotiations += 1;
    }

    /// tls_on_handshake_complete: the handshake consumed its last message and left nothing unread.
    pub fn on_handshake_complete(&mut self) {
        debug_assert!(
            !self.has_message && self.hs_buf.is_empty(),
            "the handshake rejects unprocessed data after Finished"
        );
        self.in_init = false;
        self.hs_buf = Vec::new();
    }

    /// Keys are installed for the negotiated version only.
    fn check_cipher_version(&self, cipher: &RecordCipher) {
        debug_assert!(
            match cipher {
                RecordCipher::Null => true,
                RecordCipher::Tls13(_) => self.is_tls13(),
                RecordCipher::Tls12(_) => self.version == Some(TLS1_2_VERSION),
            },
            "keys for one version installed under {:?}",
            self.version
        );
    }

    /// tls_set_read_state: installs the next read keys. A cipher change with handshake bytes left over from the
    /// current epoch is the peer's error.
    pub fn set_read_state(&mut self, cipher: RecordCipher) -> Result<(), SslError> {
        self.check_cipher_version(&cipher);
        if self.has_unprocessed_handshake_data() {
            return Err(SslError::alert(
                Reason::EXCESS_HANDSHAKE_DATA,
                SSL_AD_UNEXPECTED_MESSAGE,
            ));
        }
        self.read_cipher = cipher;
        Ok(())
    }

    /// tls_set_write_state: seals what is queued under the current keys, then installs the next.
    pub fn set_write_state(&mut self, cipher: RecordCipher) -> Result<(), SslError> {
        self.check_cipher_version(&cipher);
        self.flush_pending_hs_data()?;
        self.write_cipher = cipher;
        Ok(())
    }

    /// tls_record_version: TLS 1.0 before the version is known, for historical compatibility; TLS 1.2 from TLS
    /// 1.3 on, whose records keep that version (RFC 8446 §5.1 legacy_record_version).
    fn record_version(&self) -> u16 {
        match self.version {
            None => 0x0301,
            Some(TLS1_3_VERSION) => TLS1_2_VERSION,
            Some(v) => v,
        }
    }

    /// tls_open_record: opens the first record of `input` and returns its content type and plaintext. In TLS
    /// 1.3 the type is the inner one, found past the zero padding (RFC 8446 §5.4 Record Padding).
    pub fn open_record(&mut self, input: &[u8]) -> Open<(u8, Vec<u8>)> {
        if self.read_shutdown == Shutdown::CloseNotify {
            return Open::CloseNotify(0);
        }
        if let Err(e) = self.can_accept_handshake_data() {
            return Open::Error(e);
        }
        if input.len() < SSL3_RT_HEADER_LENGTH {
            return Open::Partial(SSL3_RT_HEADER_LENGTH);
        }
        let header: [u8; SSL3_RT_HEADER_LENGTH] = input[..SSL3_RT_HEADER_LENGTH]
            .try_into()
            .expect("the header is whole");
        let mut content_type = header[0];
        let version = u16::from_be_bytes([header[1], header[2]]);
        let ciphertext_len = usize::from(u16::from_be_bytes([header[3], header[4]]));

        // Under the null cipher only the major byte is checked, so a version negotiation failure's alert
        // still decodes.
        let version_ok = match self.read_cipher {
            RecordCipher::Null => version >> 8 == 3,
            _ => version == self.record_version(),
        };
        if !version_ok {
            return Open::Error(SslError::alert(
                Reason::WRONG_VERSION_NUMBER,
                SSL_AD_PROTOCOL_VERSION,
            ));
        }
        if ciphertext_len > SSL3_RT_MAX_ENCRYPTED_LENGTH {
            return Open::Error(SslError::alert(
                Reason::ENCRYPTED_LENGTH_TOO_LONG,
                SSL_AD_RECORD_OVERFLOW,
            ));
        }
        let consumed = SSL3_RT_HEADER_LENGTH + ciphertext_len;
        if input.len() < consumed {
            return Open::Partial(consumed);
        }
        let body = &input[SSL3_RT_HEADER_LENGTH..consumed];

        // RFC 8446 §D.4 Middlebox Compatibility Mode: a TLS 1.3 peer may send ChangeCipherSpec during the
        // handshake, and the reader drops it unprotected.
        if self.is_tls13()
            && self.in_init
            && content_type == SSL3_RT_CHANGE_CIPHER_SPEC
            && body == [SSL3_MT_CCS]
        {
            return match self.count_empty_record() {
                Ok(()) => Open::Discard(consumed),
                Err(e) => Open::Error(e),
            };
        }

        let mut out = match &mut self.read_cipher {
            RecordCipher::Null => body.to_vec(),
            RecordCipher::Tls13(aead) => match aead.open(&header, body) {
                Ok(plaintext) => plaintext,
                Err(e) => return Open::Error(open_error(e)),
            },
            RecordCipher::Tls12(aead) => match aead.open_tls12(content_type, version, body) {
                Ok(plaintext) => plaintext,
                Err(e) => return Open::Error(open_error(e)),
            },
        };

        // The plaintext limit counts TLS 1.3's padding and leaves room for its inner content type.
        let has_padding = matches!(self.read_cipher, RecordCipher::Tls13(_));
        let plaintext_limit = SSL3_RT_MAX_PLAIN_LENGTH + usize::from(has_padding);
        if out.len() > plaintext_limit {
            return Open::Error(SslError::alert(
                Reason::DATA_LENGTH_TOO_LONG,
                SSL_AD_RECORD_OVERFLOW,
            ));
        }
        if has_padding {
            if content_type != SSL3_RT_APPLICATION_DATA {
                return Open::Error(SslError::alert(
                    Reason::INVALID_OUTER_RECORD_TYPE,
                    SSL_AD_DECODE_ERROR,
                ));
            }
            // RFC 8446 §5.4: the inner type is the last non-zero byte; a record of only zeros has none.
            loop {
                match out.pop() {
                    None => {
                        return Open::Error(SslError::alert(
                            Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
                            SSL_AD_DECRYPT_ERROR,
                        ));
                    }
                    Some(0) => {}
                    Some(t) => {
                        content_type = t;
                        break;
                    }
                }
            }
        }

        // Empty records are counted, and otherwise returned so the caller can refuse one of the wrong type.
        if out.is_empty()
            && let Err(e) = self.count_empty_record()
        {
            return Open::Error(e);
        }
        if content_type == SSL3_RT_ALERT {
            return match self.process_alert(&out) {
                Ok(ReadAlert::Skipped) => Open::Discard(consumed),
                Ok(ReadAlert::CloseNotify) => Open::CloseNotify(consumed),
                Err(e) => Open::Error(e),
            };
        }
        // Handshake messages may not interleave with any other record type.
        if content_type != SSL3_RT_HANDSHAKE && self.has_unprocessed_handshake_data() {
            return Open::Error(SslError::alert(
                Reason::UNEXPECTED_RECORD,
                SSL_AD_UNEXPECTED_MESSAGE,
            ));
        }
        if !out.is_empty() {
            self.empty_record_count = 0;
            self.warning_alert_count = 0;
        }
        Open::Success(consumed, (content_type, out))
    }

    fn count_empty_record(&mut self) -> Result<(), SslError> {
        self.empty_record_count += 1;
        if self.empty_record_count > K_MAX_EMPTY_RECORDS {
            return Err(SslError::alert(
                Reason::TOO_MANY_EMPTY_FRAGMENTS,
                SSL_AD_UNEXPECTED_MESSAGE,
            ));
        }
        Ok(())
    }

    /// ssl_process_alert (RFC 8446 §6 Alert Protocol): one whole alert per record. A warning close_notify ends
    /// the read side; any other warning is skipped up to a limit, and TLS 1.3 has no warnings but
    /// user_canceled, which is skipped as in TLS 1.2. The peer's fatal alert ends the connection with no alert
    /// sent back.
    fn process_alert(&mut self, alert: &[u8]) -> Result<ReadAlert, SslError> {
        let &[level, description] = alert else {
            return Err(SslError::alert(Reason::BAD_ALERT, SSL_AD_DECODE_ERROR));
        };
        match level {
            SSL3_AL_WARNING => {
                if description == SSL_AD_CLOSE_NOTIFY {
                    self.read_shutdown = Shutdown::CloseNotify;
                    return Ok(ReadAlert::CloseNotify);
                }
                if self.is_tls13() && description != SSL_AD_USER_CANCELLED {
                    return Err(SslError::alert(Reason::BAD_ALERT, SSL_AD_DECODE_ERROR));
                }
                self.warning_alert_count += 1;
                if self.warning_alert_count > K_MAX_WARNING_ALERTS {
                    return Err(SslError::alert(
                        Reason::TOO_MANY_WARNING_ALERTS,
                        SSL_AD_UNEXPECTED_MESSAGE,
                    ));
                }
                Ok(ReadAlert::Skipped)
            }
            SSL3_AL_FATAL => Err(SslError::no_alert(Reason::PeerAlert(description))),
            _ => Err(SslError::alert(
                Reason::UNKNOWN_ALERT_TYPE,
                SSL_AD_ILLEGAL_PARAMETER,
            )),
        }
    }

    /// tls_seal_record: `input` (at most one fragment) as one record of `content_type` under the write keys,
    /// appended to the bytes waiting for the socket. TLS 1.3 hides the type inside the encryption and sends
    /// application_data outside, with no padding (RFC 8446 §5.2 Record Payload Protection).
    pub(super) fn seal_record(&mut self, content_type: u8, input: &[u8]) -> Result<(), SslError> {
        debug_assert!(
            input.len() <= SSL3_RT_MAX_PLAIN_LENGTH,
            "a {}-byte write exceeds one fragment",
            input.len()
        );
        let record_version = self.record_version().to_be_bytes();
        match &mut self.write_cipher {
            RecordCipher::Null => {
                let len = u16::try_from(input.len()).expect("a fragment's length fits the header");
                self.write_buffer.push(content_type);
                self.write_buffer.extend_from_slice(&record_version);
                self.write_buffer.extend_from_slice(&len.to_be_bytes());
                self.write_buffer.extend_from_slice(input);
            }
            RecordCipher::Tls13(aead) => {
                let len = u16::try_from(input.len() + 1 + TAG_LEN)
                    .expect("a fragment's ciphertext length fits the header");
                let mut header = [SSL3_RT_APPLICATION_DATA, 0, 0, 0, 0];
                header[1..3].copy_from_slice(&record_version);
                header[3..].copy_from_slice(&len.to_be_bytes());
                let mut inner = Vec::with_capacity(input.len() + 1);
                inner.extend_from_slice(input);
                inner.push(content_type);
                let sealed = aead
                    .seal(&header, &inner)
                    .map_err(|_| SslError::no_alert(Reason::OVERFLOW))?;
                self.write_buffer.extend_from_slice(&header);
                self.write_buffer.extend_from_slice(&sealed);
            }
            RecordCipher::Tls12(aead) => {
                let body = aead
                    .seal_tls12(content_type, u16::from_be_bytes(record_version), input)
                    .map_err(|_| SslError::no_alert(Reason::OVERFLOW))?;
                let len =
                    u16::try_from(body.len()).expect("a sealed fragment's length fits the header");
                self.write_buffer.push(content_type);
                self.write_buffer.extend_from_slice(&record_version);
                self.write_buffer.extend_from_slice(&len.to_be_bytes());
                self.write_buffer.extend_from_slice(&body);
            }
        }
        Ok(())
    }

    /// The sealed bytes waiting for the socket, which the caller writes in order (ssl_write_buffer_flush).
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.write_buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::ssl_aead_ctx::TLS1_3_AES_128_GCM_SHA256;

    fn aead() -> SslAeadContext {
        SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &[7; 16], &[9; 12])
    }

    /// A TLS 1.3 reader in the handshake, with `peer` sealing what it reads.
    fn tls13_pair() -> (Ssl3State, Ssl3State) {
        let (mut reader, mut peer) = (Ssl3State::new(), Ssl3State::new());
        for s in [&mut reader, &mut peer] {
            s.set_version(TLS1_3_VERSION);
        }
        reader.set_read_state(RecordCipher::Tls13(aead())).unwrap();
        peer.set_write_state(RecordCipher::Tls13(aead())).unwrap();
        (reader, peer)
    }

    /// `inner` (content, type, padding) sealed by `peer` as one record with outer type `outer`.
    fn seal_inner(peer: &mut Ssl3State, outer: u8, inner: &[u8]) -> Vec<u8> {
        let RecordCipher::Tls13(aead) = &mut peer.write_cipher else {
            unreachable!()
        };
        let len = (inner.len() + TAG_LEN) as u16;
        let header = [outer, 3, 3, (len >> 8) as u8, len as u8];
        let mut out = header.to_vec();
        out.extend(aead.seal(&header, inner).unwrap());
        out
    }

    fn err(reason: Reason, alert: u8) -> Open<(u8, Vec<u8>)> {
        Open::Error(SslError::alert(reason, alert))
    }

    #[test]
    fn plaintext_framing() {
        let mut s = Ssl3State::new();
        assert_eq!(s.open_record(&[22, 3]), Open::Partial(5));
        assert_eq!(s.open_record(&[22, 3, 1, 0, 3, 1]), Open::Partial(8));
        assert_eq!(
            s.open_record(&[22, 3, 7, 0, 2, 1, 2, 99]),
            Open::Success(7, (22, vec![1, 2])),
            "before keys only the major version is read"
        );
        assert_eq!(
            s.open_record(&[22, 4, 1, 0, 0]),
            err(Reason::WRONG_VERSION_NUMBER, SSL_AD_PROTOCOL_VERSION)
        );
        let n = SSL3_RT_MAX_ENCRYPTED_LENGTH as u16 + 1;
        assert_eq!(
            s.open_record(&[22, 3, 3, (n >> 8) as u8, n as u8]),
            err(Reason::ENCRYPTED_LENGTH_TOO_LONG, SSL_AD_RECORD_OVERFLOW),
            "the length is refused before the body arrives"
        );
        let n = SSL3_RT_MAX_ENCRYPTED_LENGTH as u16;
        assert_eq!(
            s.open_record(&[22, 3, 3, (n >> 8) as u8, n as u8]),
            Open::Partial(5 + SSL3_RT_MAX_ENCRYPTED_LENGTH)
        );
        let mut big = vec![23, 3, 3, 0x40, 0];
        big.resize(5 + SSL3_RT_MAX_PLAIN_LENGTH, 0);
        assert!(matches!(s.open_record(&big), Open::Success(..)));
        big[4] = 1;
        big.push(0);
        assert_eq!(
            s.open_record(&big),
            err(Reason::DATA_LENGTH_TOO_LONG, SSL_AD_RECORD_OVERFLOW)
        );
    }

    #[test]
    fn alerts() {
        let mut s = Ssl3State::new();
        for _ in 0..K_MAX_WARNING_ALERTS {
            assert_eq!(s.open_record(&[21, 3, 3, 0, 2, 1, 112]), Open::Discard(7));
        }
        assert_eq!(
            s.open_record(&[21, 3, 3, 0, 2, 1, 112]),
            err(Reason::TOO_MANY_WARNING_ALERTS, SSL_AD_UNEXPECTED_MESSAGE)
        );
        let mut s = Ssl3State::new();
        assert_eq!(
            s.open_record(&[21, 3, 3, 0, 3, 1, 0, 0]),
            err(Reason::BAD_ALERT, SSL_AD_DECODE_ERROR)
        );
        assert_eq!(
            s.open_record(&[21, 3, 3, 0, 2, 3, 0]),
            err(Reason::UNKNOWN_ALERT_TYPE, SSL_AD_ILLEGAL_PARAMETER)
        );
        assert_eq!(
            s.open_record(&[21, 3, 3, 0, 2, 2, 40]),
            Open::Error(SslError::no_alert(Reason::PeerAlert(40)))
        );
        assert_eq!(s.open_record(&[21, 3, 3, 0, 2, 1, 0]), Open::CloseNotify(7));
        assert_eq!(
            s.open_record(&[22, 3, 3, 0, 0]),
            Open::CloseNotify(0),
            "every read after close_notify answers it"
        );
    }

    #[test]
    fn tls13_inner_type_and_padding() {
        let (mut r, mut p) = tls13_pair();
        let rec = seal_inner(&mut p, 23, &[b'h', b'i', 22, 0, 0, 0]);
        assert_eq!(
            r.open_record(&rec),
            Open::Success(rec.len(), (22, b"hi".to_vec()))
        );
        let rec = seal_inner(&mut p, 23, &[0, 0, 0]);
        assert_eq!(
            r.open_record(&rec),
            err(
                Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
                SSL_AD_DECRYPT_ERROR
            ),
            "a record of only padding has no type"
        );
        let rec = seal_inner(&mut p, 22, &[1, 22]);
        assert_eq!(
            r.open_record(&rec),
            err(Reason::INVALID_OUTER_RECORD_TYPE, SSL_AD_DECODE_ERROR)
        );
        let mut rec = seal_inner(&mut p, 23, &[1, 23]);
        rec[2] = 1;
        assert_eq!(
            r.open_record(&rec),
            err(Reason::WRONG_VERSION_NUMBER, SSL_AD_PROTOCOL_VERSION),
            "under keys the whole version is checked"
        );
        rec[2] = 3;
        *rec.last_mut().unwrap() ^= 1;
        assert_eq!(
            r.open_record(&rec),
            Open::Error(
                SslError::alert(
                    Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
                    SSL_AD_BAD_RECORD_MAC
                )
                .after(Reason::CIPHER_BAD_DECRYPT)
            )
        );
        // The plaintext limit is 2^14 plus the inner type; padding counts against it.
        let (mut r, mut p) = tls13_pair();
        let mut inner = vec![b'x'; SSL3_RT_MAX_PLAIN_LENGTH];
        inner.push(23);
        let rec = seal_inner(&mut p, 23, &inner);
        assert_eq!(
            r.open_record(&rec),
            Open::Success(rec.len(), (23, vec![b'x'; SSL3_RT_MAX_PLAIN_LENGTH]))
        );
        let mut inner = vec![0u8; SSL3_RT_MAX_PLAIN_LENGTH + 2];
        inner[0] = 23;
        let rec = seal_inner(&mut p, 23, &inner);
        assert_eq!(
            r.open_record(&rec),
            err(Reason::DATA_LENGTH_TOO_LONG, SSL_AD_RECORD_OVERFLOW)
        );
    }

    #[test]
    fn tls13_warnings_and_ccs() {
        let (mut r, mut p) = tls13_pair();
        let rec = seal_inner(&mut p, 23, &[1, 90, 21]);
        assert_eq!(
            r.open_record(&rec),
            Open::Discard(rec.len()),
            "user_canceled is skipped"
        );
        let rec = seal_inner(&mut p, 23, &[1, 112, 21]);
        assert_eq!(
            r.open_record(&rec),
            err(Reason::BAD_ALERT, SSL_AD_DECODE_ERROR)
        );

        let (mut r, _) = tls13_pair();
        for _ in 0..K_MAX_EMPTY_RECORDS {
            assert_eq!(r.open_record(&[20, 3, 3, 0, 1, 1]), Open::Discard(6));
        }
        assert_eq!(
            r.open_record(&[20, 3, 3, 0, 1, 1]),
            err(Reason::TOO_MANY_EMPTY_FRAGMENTS, SSL_AD_UNEXPECTED_MESSAGE)
        );
        r.in_init = false;
        assert_eq!(
            r.open_record(&[20, 3, 3, 0, 1, 1]),
            Open::Error(
                SslError::alert(
                    Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
                    SSL_AD_BAD_RECORD_MAC
                )
                .after(Reason::BAD_PACKET_LENGTH)
            ),
            "after the handshake a ChangeCipherSpec is an unauthenticated record"
        );
    }

    #[test]
    fn empty_records_are_limited() {
        let (mut r, mut p) = tls13_pair();
        for _ in 0..K_MAX_EMPTY_RECORDS {
            let rec = seal_inner(&mut p, 23, &[23]);
            assert_eq!(r.open_record(&rec), Open::Success(rec.len(), (23, vec![])));
        }
        let rec = seal_inner(&mut p, 23, &[23]);
        assert_eq!(
            r.open_record(&rec),
            err(Reason::TOO_MANY_EMPTY_FRAGMENTS, SSL_AD_UNEXPECTED_MESSAGE)
        );
        let (mut r, mut p) = tls13_pair();
        for _ in 0..K_MAX_EMPTY_RECORDS {
            let rec = seal_inner(&mut p, 23, &[23]);
            assert!(matches!(r.open_record(&rec), Open::Success(..)));
        }
        let rec = seal_inner(&mut p, 23, &[b'x', 23]);
        assert!(
            matches!(r.open_record(&rec), Open::Success(..)),
            "data resets the count"
        );
        let rec = seal_inner(&mut p, 23, &[23]);
        assert!(matches!(r.open_record(&rec), Open::Success(..)));
    }

    #[test]
    fn seal_round_trips() {
        let mut w = Ssl3State::new();
        w.seal_record(SSL3_RT_HANDSHAKE, b"abc").unwrap();
        assert_eq!(w.take_output(), [22, 3, 1, 0, 3, b'a', b'b', b'c']);
        let (mut r, mut p) = tls13_pair();
        p.seal_record(SSL3_RT_HANDSHAKE, b"abc").unwrap();
        let out = p.take_output();
        assert_eq!(out[..5], [23, 3, 3, 0, 3 + 1 + TAG_LEN as u8]);
        assert_eq!(
            r.open_record(&out),
            Open::Success(out.len(), (22, b"abc".to_vec()))
        );
    }

    /// TLS 1.2 records carry their type outside (no inner type or padding) and authenticate it: a CBC and a
    /// GCM suite round-trip through the record layer, and a record re-labelled with another type fails.
    #[test]
    fn tls12_records() {
        for suite in [0xc013, 0xc02f] {
            let (k, m, f) = SslAeadContext::tls12_key_lengths(suite);
            let make = || SslAeadContext::tls12(suite, &vec![1; k], &vec![2; m], &vec![3; f]);
            let (mut w, mut r) = (Ssl3State::new(), Ssl3State::new());
            for s in [&mut w, &mut r] {
                s.set_version(TLS1_2_VERSION);
            }
            w.set_write_state(RecordCipher::Tls12(make())).unwrap();
            r.set_read_state(RecordCipher::Tls12(make())).unwrap();
            w.seal_record(SSL3_RT_HANDSHAKE, b"abc").unwrap();
            w.seal_record(SSL3_RT_HANDSHAKE, b"def").unwrap();
            let out = w.take_output();
            assert_eq!(out[..3], [22, 3, 3]);
            let n = 5 + usize::from(u16::from_be_bytes([out[3], out[4]]));
            assert_eq!(r.open_record(&out), Open::Success(n, (22, b"abc".to_vec())));
            let mut relabelled = out[n..].to_vec();
            relabelled[0] = SSL3_RT_APPLICATION_DATA;
            assert_eq!(
                r.open_record(&relabelled),
                Open::Error(
                    SslError::alert(
                        Reason::DECRYPTION_FAILED_OR_BAD_RECORD_MAC,
                        SSL_AD_BAD_RECORD_MAC
                    )
                    .after(Reason::CIPHER_BAD_DECRYPT)
                )
            );
        }
    }
}

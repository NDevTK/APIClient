//! The first ClientHello of a TLS connection (RFC 8446 §4.1.2 Client Hello) as Chrome 155 sends it: BoringSSL's
//! do_start_connect and ssl_add_client_hello (ssl/handshake_client.cc) and ssl_add_clienthello_tlsext
//! (ssl/extensions.cc) over the configuration SSLClientSocketImpl::Init sets (ssl_config.rs).
//!
//! Named residual. Not covered: real ECH from a server's ECHConfigList. Next diff: the zone's HTTPS-record lookup
//! supplies the ECHConfigList. Its absence shows as a connection whose Chrome hello encrypts its inner hello while
//! this one is greased.

use rand_core::CryptoRng;
use x25519_dalek::{EphemeralSecret, PublicKey};

use crate::ssl::bytestring::{Cbb, CbbBody, CbbError, CbbResult};
use crate::ssl::cipher_suites::{tls12_cipher_suites, tls13_cipher_suites};
use crate::ssl::extensions::{Extension, K_EXTENSIONS, K_NUM_EXTENSIONS};
use crate::ssl::key_share::SslKeyShare;
use crate::ssl::ssl_config::{
    SslConfig, SslContextConfig, TLS1_2_VERSION, TLS1_3_VERSION, is_post_quantum_group,
};
use crate::ssl::ssl_privkey::VERIFY_PREFS;
use crate::ssl::ssl_session::{SslSession, SslSessionType, ssl_session_is_time_valid};
use crate::ssl::ssl_transcript::SslTranscript;
use crate::ssl::tls13_enc::{tls13_digest, tls13_psk_binder};

/// RFC 8446 §4 HandshakeType client_hello.
pub(crate) const SSL3_MT_CLIENT_HELLO: u8 = 1;

/// Extension codepoints (BoringSSL include/openssl/tls1.h).
pub mod ext {
    pub const SERVER_NAME: u16 = 0;
    pub const STATUS_REQUEST: u16 = 5;
    pub const SUPPORTED_GROUPS: u16 = 10;
    pub const EC_POINT_FORMATS: u16 = 11;
    pub const SIGNATURE_ALGORITHMS: u16 = 13;
    pub const ALPN: u16 = 16;
    pub const CERTIFICATE_TIMESTAMP: u16 = 18;
    pub const EXTENDED_MASTER_SECRET: u16 = 23;
    pub const CERT_COMPRESSION: u16 = 27;
    pub const SESSION_TICKET: u16 = 35;
    pub const PRE_SHARED_KEY: u16 = 41;
    pub const SUPPORTED_VERSIONS: u16 = 43;
    pub const PSK_KEY_EXCHANGE_MODES: u16 = 45;
    pub const COOKIE: u16 = 44;
    pub const KEY_SHARE: u16 = 51;
    pub const CERTIFICATE_AUTHORITIES: u16 = 47;
    pub const PAKE: u16 = 0x8a3b;
    pub const APPLICATION_SETTINGS: u16 = 17613;
    pub const TRUST_ANCHORS: u16 = 0xca34;
    pub const ENCRYPTED_CLIENT_HELLO: u16 = 0xfe0d;
    pub const RENEGOTIATE: u16 = 0xff01;
}

/// ssl_grease_index_t: which GREASE value a seed byte draws (RFC 8701 §3 Client-Initiated Extension Points).
#[derive(Clone, Copy)]
enum GreaseIndex {
    Cipher = 0,
    Group,
    Extension1,
    Extension2,
    Version,
    // ssl_grease_ticket_extension (index 5) greases a server's NewSessionTicket; a client never draws it.
    EchConfigId = 6,
    SignatureAlgorithm,
}

/// RFC 8879 §3 CertificateCompressionAlgorithm brotli: the one decompressor net/ssl/cert_compression.cc adds.
const TLSEXT_CERT_COMPRESSION_BROTLI: u16 = 2;

/// RFC 9849 §5 ECHClientHello type outer, and the HPKE suite ECH GREASE names (RFC 9180 §7 HKDF-SHA256, then
/// AES-128-GCM or ChaCha20Poly1305).
const ECH_CLIENT_OUTER: u8 = 0;
const EVP_HPKE_HKDF_SHA256: u16 = 1;
const EVP_HPKE_AES_128_GCM: u16 = 1;
const EVP_HPKE_CHACHA20_POLY1305: u16 = 3;

/// The machine facts a ClientHello depends on.
#[derive(Clone, Copy, Debug)]
pub struct Platform {
    /// cipher_suites::has_aes_hardware.
    pub aes_hardware: bool,
}

/// What every ClientHello of a connection is written for: the host and the configuration (hs->config).
#[derive(Clone, Copy)]
pub struct HelloInputs<'a> {
    pub host: &'a str,
    pub context: &'a SslContextConfig,
    pub config: &'a SslConfig,
    pub platform: Platform,
}

/// What a connection's handshake keeps of its first ClientHello: the bytes that enter the transcript, the private
/// keys of its shares, and the per-handshake randomness a second ClientHello reuses.
pub struct ClientHello {
    /// The handshake message: type, 24-bit length and body.
    pub message: Vec<u8>,
    pub client_random: [u8; 32],
    /// The legacy_session_id sent: 32 random bytes in TLS 1.3 compatibility mode (RFC 8446 Appendix D.4).
    pub session_id: Vec<u8>,
    pub key_shares: Vec<SslKeyShare>,
    /// The key_share extension's client_shares list for those shares (hs->key_share_bytes).
    pub key_share_bytes: Vec<u8>,
    /// SSL_HANDSHAKE's grease_seed and extension_permutation.
    pub grease_seed: [u8; 8],
    pub extension_permutation: [u8; K_NUM_EXTENSIONS],
    /// The ECH GREASE extension's body after its type byte (hs->ech_client_outer), which a second ClientHello
    /// repeats; None when ECH is off.
    pub ech_outer: Option<Vec<u8>>,
    /// The kExtensions entries the latest ClientHello carries, one bit per index (hs->extensions.sent): what a
    /// server may answer.
    pub extensions_sent: u32,
    /// A renegotiation's previous client verify_data (s3->previous_client_finished), which renegotiation_info
    /// carries; empty in an initial handshake.
    pub previous_client_finished: Vec<u8>,
    /// The zone's session do_start_connect kept for this connection's hellos (ssl->session as it offers it).
    pub session: Option<SslSession>,
    /// hs->pre_shared_keys: that session when it is offered as a TLS 1.3 PSK (ssl_setup_pre_shared_keys), until
    /// a HelloRetryRequest names a suite of another hash. Chrome configures no external PSK.
    pub pre_shared_keys: Vec<SslSession>,
}

/// ssl_get_grease_value: 0x?A?A from the seed's high nibble, the two extension values kept distinct.
fn grease_value(seed: &[u8; 8], index: GreaseIndex) -> u16 {
    let value = |i: GreaseIndex| {
        let v = (u16::from(seed[i as usize]) & 0xf0) | 0x0a;
        v | (v << 8)
    };
    let v = value(index);
    if matches!(index, GreaseIndex::Extension2) && v == value(GreaseIndex::Extension1) {
        v ^ 0x1010
    } else {
        v
    }
}

/// ssl_setup_extension_permutation: a Fisher-Yates shuffle of the table's indices, one 32-bit seed per swap.
fn extension_permutation<R: CryptoRng + ?Sized>(rng: &mut R) -> [u8; K_NUM_EXTENSIONS] {
    let mut permutation = [0u8; K_NUM_EXTENSIONS];
    for (i, p) in permutation.iter_mut().enumerate() {
        *p = i as u8;
    }
    for i in (1..K_NUM_EXTENSIONS).rev() {
        let j = rng.next_u32() as usize % (i + 1);
        permutation.swap(i, j);
    }
    permutation
}

/// setup_ech_grease (ssl/encrypted_client_hello.cc): an outer ECH extension with a random config ID, a fresh
/// X25519 `enc`, and a random payload whose length estimates an EncodedClientHelloInner without resumption
/// (32 times 4 to 7, the RFC 9849 §6.1.3 rounding) plus the AEAD's 16-byte tag.
fn ech_grease_body<R: CryptoRng + ?Sized>(
    seed: &[u8; 8],
    platform: Platform,
    rng: &mut R,
) -> Vec<u8> {
    let aead = if platform.aes_hardware {
        EVP_HPKE_AES_128_GCM
    } else {
        EVP_HPKE_CHACHA20_POLY1305
    };
    let enc = PublicKey::from(&EphemeralSecret::random_from_rng(rng));
    let payload_len = 32 * (rng.next_u64() % 4 + 4) as usize + 16;
    let mut payload = vec![0u8; payload_len];
    rng.fill_bytes(&mut payload);
    let mut c = Cbb::new();
    c.add_u16(EVP_HPKE_HKDF_SHA256);
    c.add_u16(aead);
    c.add_u8(seed[GreaseIndex::EchConfigId as usize]);
    c.add_u16_length_prefixed(|c| c.add_bytes(enc.as_bytes()))
        .expect("an X25519 share fits a u16 prefix");
    c.add_u16_length_prefixed(|c| c.add_bytes(&payload))
        .expect("a payload of at most 240 bytes fits a u16 prefix");
    c.into_bytes()
}

/// Everything ssl_add_clienthello_tlsext's per-extension writers read.
struct Hello<'a> {
    host: &'a str,
    context: &'a SslContextConfig,
    config: &'a SslConfig,
    grease_seed: &'a [u8; 8],
    key_share_bytes: &'a [u8],
    ech_outer: Option<&'a [u8]>,
    /// The HelloRetryRequest's cookie, echoed in the second ClientHello; empty otherwise.
    cookie: &'a [u8],
    previous_client_finished: &'a [u8],
    session: Option<&'a SslSession>,
}

impl Hello<'_> {
    fn min_version(&self) -> u16 {
        self.context.version_min
    }

    fn max_version(&self) -> u16 {
        self.context.version_max
    }

    /// One extension's ClientHello writer (the `add_clienthello` of its kExtensions entry), writing nothing
    /// where the extension does not apply. It fails where an input it carries (the host, a server's cookie)
    /// is too long for its length prefix.
    fn add(&self, e: Extension, out: &mut Cbb) -> CbbResult {
        use Extension::*;
        let pre_tls13 = self.min_version() < TLS1_3_VERSION;
        let tls13 = self.max_version() >= TLS1_3_VERSION;
        match e {
            // RFC 6066 §3: SNI carries a DNS name, never an IP literal (SSLClientSocketImpl::Init).
            ServerName if self.host.parse::<std::net::IpAddr>().is_err() => {
                extension(out, ext::SERVER_NAME, |c| {
                    c.add_u16_length_prefixed(|c| {
                        c.add_u8(0); // host_name
                        c.add_u16_length_prefixed(|c| c.add_bytes(self.host.as_bytes()))
                    })
                })
            }
            EncryptedClientHello => match self.ech_outer {
                Some(body) => extension(out, ext::ENCRYPTED_CLIENT_HELLO, |c| {
                    c.add_u8(ECH_CLIENT_OUTER);
                    c.add_bytes(body);
                }),
                None => Ok(()),
            },
            ExtendedMasterSecret if pre_tls13 => {
                extension(out, ext::EXTENDED_MASTER_SECRET, |_| {})
            }
            // RFC 5746 §3.4 and §3.5: renegotiated_connection is the previous client verify_data, empty in an
            // initial handshake.
            Renegotiate if pre_tls13 => extension(out, ext::RENEGOTIATE, |c| {
                c.add_u8_length_prefixed(|c| c.add_bytes(self.previous_client_finished))
            }),
            SupportedGroups => extension(out, ext::SUPPORTED_GROUPS, |c| {
                c.add_u16_length_prefixed(|c| {
                    c.add_u16(grease_value(self.grease_seed, GreaseIndex::Group));
                    for g in self.context.supported_groups(false) {
                        if !(is_post_quantum_group(g) && self.max_version() < TLS1_3_VERSION) {
                            c.add_u16(g);
                        }
                    }
                })
            }),
            // RFC 8422 §5.1.2: uncompressed only.
            EcPointFormats if pre_tls13 => extension(out, ext::EC_POINT_FORMATS, |c| {
                c.add_u8_length_prefixed(|c| c.add_u8(0))
            }),
            SessionTicket if pre_tls13 => extension(out, ext::SESSION_TICKET, |c| {
                if let Some(s) = self
                    .session
                    .filter(|s| s.session_type() == SslSessionType::Ticket)
                {
                    c.add_bytes(&s.ticket);
                }
            }),
            // A renegotiation keeps the connection's protocol, so neither ALPN nor ALPS is offered again.
            Alpn if !self.config.alpn_protos.is_empty()
                && self.previous_client_finished.is_empty() =>
            {
                extension(out, ext::ALPN, |c| {
                    c.add_u16_length_prefixed(|c| {
                        for p in &self.config.alpn_protos {
                            c.add_u8_length_prefixed(|c| c.add_bytes(p.wire()))?;
                        }
                        Ok(())
                    })
                })
            }
            // SSL_enable_ocsp_stapling: RFC 6066 §8 ocsp, no responder IDs, no request extensions.
            StatusRequest => extension(out, ext::STATUS_REQUEST, |c| {
                c.add_u8(1);
                c.add_u16(0);
                c.add_u16(0);
            }),
            // SSL_CTX_set_grease_sigalgs_enabled under kTlsGreaseSigalgs (enabled by default).
            SignatureAlgorithms if self.max_version() >= TLS1_2_VERSION => {
                extension(out, ext::SIGNATURE_ALGORITHMS, |c| {
                    c.add_u16_length_prefixed(|c| {
                        c.add_u16(grease_value(
                            self.grease_seed,
                            GreaseIndex::SignatureAlgorithm,
                        ));
                        for s in VERIFY_PREFS {
                            c.add_u16(s);
                        }
                    })
                })
            }
            // SSL_enable_signed_cert_timestamps.
            CertificateTimestamp => extension(out, ext::CERTIFICATE_TIMESTAMP, |_| {}),
            KeyShare if tls13 => extension(out, ext::KEY_SHARE, |c| {
                c.add_u16_length_prefixed(|c| c.add_bytes(self.key_share_bytes))
            }),
            // RFC 8446 §4.2.9: psk_dhe_ke only.
            PskKeyExchangeModes if tls13 => extension(out, ext::PSK_KEY_EXCHANGE_MODES, |c| {
                c.add_u8_length_prefixed(|c| c.add_u8(1))
            }),
            SupportedVersions if self.max_version() > TLS1_2_VERSION => {
                extension(out, ext::SUPPORTED_VERSIONS, |c| {
                    c.add_u8_length_prefixed(|c| {
                        c.add_u16(grease_value(self.grease_seed, GreaseIndex::Version));
                        for v in [TLS1_3_VERSION, TLS1_2_VERSION] {
                            if (self.min_version()..=self.max_version()).contains(&v) {
                                c.add_u16(v);
                            }
                        }
                    })
                })
            }
            CertCompression => extension(out, ext::CERT_COMPRESSION, |c| {
                c.add_u8_length_prefixed(|c| c.add_u16(TLSEXT_CERT_COMPRESSION_BROTLI))
            }),
            // SSL_set_alps_use_new_codepoint under kUseNewAlpsCodepointHttp2 (enabled by default): the new
            // codepoint, in ALPN's order.
            ApplicationSettings
                if tls13
                    && !self.config.alpn_protos.is_empty()
                    && self.previous_client_finished.is_empty() =>
            {
                let alps: Vec<_> = self
                    .config
                    .alpn_protos
                    .iter()
                    .filter(|p| {
                        self.config
                            .application_settings
                            .iter()
                            .any(|(q, _)| q == *p)
                    })
                    .collect();
                if alps.is_empty() {
                    return Ok(());
                }
                extension(out, ext::APPLICATION_SETTINGS, |c| {
                    c.add_u16_length_prefixed(|c| {
                        for p in alps {
                            c.add_u8_length_prefixed(|c| c.add_bytes(p.wire()))?;
                        }
                        Ok(())
                    })
                })
            }
            // RFC 8446 §4.2.2: the HelloRetryRequest's cookie, unchanged.
            Cookie if !self.cookie.is_empty() => extension(out, ext::COOKIE, |c| {
                c.add_u16_length_prefixed(|c| c.add_bytes(self.cookie))
            }),
            // ShouldAdvertiseTrustAnchorIDs: only a non-empty list is sent.
            TrustAnchors if !self.context.trust_anchor_ids.is_empty() => {
                extension(out, ext::TRUST_ANCHORS, |c| {
                    c.add_u16_length_prefixed(|c| c.add_bytes(&self.context.trust_anchor_ids))
                })
            }
            // Chrome configures none of these on a TCP connection's first hello: NPN, Channel ID, SRTP, delegated
            // credentials, certificate_authorities, PAKEs and raw-key certificate types are never set; early data
            // is off (kEnableTLS13EarlyData is disabled by default); a cookie exists only after a
            // HelloRetryRequest that carries one; QUIC transport parameters belong to QUIC; the old ALPS codepoint is replaced by
            // the new; server_padding is requested only under kAddTLSServerHandshakePadding, disabled by default.
            ServerName
            | ExtendedMasterSecret
            | Renegotiate
            | EcPointFormats
            | SessionTicket
            | Alpn
            | SignatureAlgorithms
            | KeyShare
            | PskKeyExchangeModes
            | SupportedVersions
            | ApplicationSettings
            | TrustAnchors
            | NextProtoNeg
            | ChannelId
            | Srtp
            | EarlyData
            | Cookie
            | QuicTransportParameters
            | QuicTransportParametersLegacy
            | DelegatedCredential
            | ApplicationSettingsOld
            | CertificateAuthorities
            | Pake
            | ClientCertType
            | ServerCertType
            | ServerPadding => Ok(()),
        }
    }
}

/// An extension: its type and its u16-length-prefixed body. A body too long writes nothing and fails.
fn extension<B: CbbBody>(out: &mut Cbb, ty: u16, body: impl FnOnce(&mut Cbb) -> B) -> CbbResult {
    let mut child = Cbb::new();
    child.add_u16(ty);
    child.add_u16_length_prefixed(body)?;
    out.add_bytes(&child.into_bytes());
    Ok(())
}

/// The first ClientHello for a connection to `host` (the URL's host, an IP literal without brackets or a DNS
/// name), drawing every random value from `rng` and reading the clock (ssl_ctx_get_current_time) through
/// `current_time` where BoringSSL does: to judge the offered session, and for its ticket's age.
pub fn client_hello<R: CryptoRng + ?Sized>(
    host: &str,
    context: &SslContextConfig,
    config: &SslConfig,
    platform: Platform,
    rng: &mut R,
    current_time: &mut dyn FnMut() -> u64,
) -> Result<ClientHello, CbbError> {
    build_client_hello(
        host,
        context,
        config,
        platform,
        Vec::new(),
        rng,
        current_time,
    )
}

/// A TLS 1.2 renegotiation's ClientHello, sealed under the connection's keys: the full version range still,
/// renegotiation_info binding `previous_client_finished`, no session ID and no session (no session is
/// offered on renegotiation), and no ALPN or ALPS.
pub fn client_hello_for_renegotiation<R: CryptoRng + ?Sized>(
    host: &str,
    context: &SslContextConfig,
    config: &SslConfig,
    platform: Platform,
    previous_client_finished: &[u8],
    rng: &mut R,
) -> Result<ClientHello, CbbError> {
    assert!(
        !previous_client_finished.is_empty() && config.session.is_none(),
        "a renegotiation follows a handshake and offers no session"
    );
    build_client_hello(
        host,
        context,
        config,
        platform,
        previous_client_finished.to_vec(),
        rng,
        &mut || unreachable!("a renegotiation offers no session, so reads no clock"),
    )
}

fn build_client_hello<R: CryptoRng + ?Sized>(
    host: &str,
    context: &SslContextConfig,
    config: &SslConfig,
    platform: Platform,
    previous_client_finished: Vec<u8>,
    rng: &mut R,
    current_time: &mut dyn FnMut() -> u64,
) -> Result<ClientHello, CbbError> {
    assert!(
        context.version_min >= TLS1_2_VERSION && context.version_min <= context.version_max,
        "SSLClientSocketImpl::Init refuses a version range below TLS 1.2 or inverted: {:#06x}..{:#06x}",
        context.version_min,
        context.version_max
    );
    // ssl_handshake.cc: the GREASE seed is drawn when the handshake object is made.
    let mut grease_seed = [0u8; 8];
    rng.fill_bytes(&mut grease_seed);
    let mut client_random = [0u8; 32];
    rng.fill_bytes(&mut client_random);
    let tls13 = context.version_max >= TLS1_3_VERSION;
    let session = ssl_offered_session(context, config, current_time);
    // A session offered by ID sends its ID; a ticket needs a placeholder ID to signal resumption, and TLS 1.3's
    // compatibility mode sends a random one.
    let offered = session.as_ref().map(SslSession::session_type);
    let mut session_id = Vec::new();
    if !previous_client_finished.is_empty() {
        // ssl_write_client_hello_without_extensions sends no session ID on renegotiation.
    } else if offered == Some(SslSessionType::Id) {
        session_id = session.as_ref().expect("offered").session_id.clone();
    } else if offered == Some(SslSessionType::Ticket) || tls13 {
        session_id.resize(32, 0);
        rng.fill_bytes(&mut session_id);
    }

    // ssl_setup_pre_shared_keys.
    let pre_shared_keys = session
        .iter()
        .filter(|s| tls13 && s.session_type() == SslSessionType::PreSharedKey)
        .cloned()
        .collect();
    let (key_shares, key_share_bytes) = ssl_setup_key_shares(context, &grease_seed, None, rng);
    let extension_permutation = extension_permutation(rng);
    let ech_outer =
        (config.ech_enabled && tls13).then(|| ech_grease_body(&grease_seed, platform, rng));

    let mut hello = ClientHello {
        message: Vec::new(),
        client_random,
        session_id,
        key_shares,
        key_share_bytes,
        grease_seed,
        extension_permutation,
        ech_outer,
        extensions_sent: 0,
        previous_client_finished,
        session,
        pre_shared_keys,
    };
    let inputs = HelloInputs {
        host,
        context,
        config,
        platform,
    };
    hello.write(&inputs, &[], &SslTranscript::new(), current_time)?;
    Ok(hello)
}

/// ssl_setup_key_shares: the shares a ClientHello carries and their key_share list. The first hello shares
/// Chrome's named groups (SSL_set1_client_key_shares, a subsequence of its groups) after a GREASE share of one
/// zero byte; after a HelloRetryRequest only `override_group` is shared, with no GREASE share.
fn ssl_setup_key_shares<R: CryptoRng + ?Sized>(
    context: &SslContextConfig,
    grease_seed: &[u8; 8],
    override_group: Option<u16>,
    rng: &mut R,
) -> (Vec<SslKeyShare>, Vec<u8>) {
    let mut key_shares = Vec::new();
    let mut key_share_bytes = Cbb::new();
    if context.version_max < TLS1_3_VERSION {
        return (key_shares, key_share_bytes.into_bytes());
    }
    let groups = context.supported_groups(false);
    let shares = match override_group {
        Some(g) => {
            debug_assert!(groups.contains(&g), "a retry names a supported group");
            vec![g]
        }
        None => {
            key_share_bytes.add_u16(grease_value(grease_seed, GreaseIndex::Group));
            key_share_bytes
                .add_u16_length_prefixed(|c| c.add_u8(0))
                .expect("one byte fits a u16 prefix");
            context.supported_groups(true)
        }
    };
    debug_assert!(
        !shares.is_empty() && shares.iter().all(|s| groups.contains(s)),
        "the key share groups {shares:?} are not among the supported groups {groups:?}"
    );
    for group in shares {
        let (share, public) = SslKeyShare::generate(group, rng);
        key_share_bytes.add_u16(group);
        key_share_bytes
            .add_u16_length_prefixed(|c| c.add_bytes(&public))
            .expect("a supported group's share fits a u16 prefix");
        key_shares.push(share);
    }
    (key_shares, key_share_bytes.into_bytes())
}

/// do_start_connect's choice of the zone's session to offer: one of a version this connection supports that can
/// be resumed and has not expired at the clock's reading, which is taken only for such a session. A server's
/// session or one from another QUIC mode never reaches a client's TLS connection, Chrome sets no PAKE and no
/// SSL_OP_NO_TICKET, and a renegotiation is handed no session.
fn ssl_offered_session(
    context: &SslContextConfig,
    config: &SslConfig,
    current_time: &mut dyn FnMut() -> u64,
) -> Option<SslSession> {
    let s = config.session.as_ref()?;
    let usable = (context.version_min..=context.version_max).contains(&s.ssl_version)
        && s.session_type() != SslSessionType::NotResumable
        && ssl_session_is_time_valid(s, current_time());
    usable.then(|| s.clone())
}

impl ClientHello {
    /// The second ClientHello after a HelloRetryRequest (RFC 8446 §4.1.2): the same random, session ID, GREASE
    /// values, extension order and ECH GREASE, one fresh share in the requested `group` (which replaces the
    /// old shares) or, for a retry that asked only for its cookie, the same shares, and the cookie if any. A PSK
    /// still offered gets a new ticket age and its binder over `transcript`, which ends at the retry request.
    pub fn retry<R: CryptoRng + ?Sized>(
        &mut self,
        inputs: &HelloInputs,
        group: Option<u16>,
        cookie: &[u8],
        transcript: &SslTranscript,
        rng: &mut R,
        current_time: &mut dyn FnMut() -> u64,
    ) -> CbbResult {
        if let Some(group) = group {
            let (key_shares, key_share_bytes) =
                ssl_setup_key_shares(inputs.context, &self.grease_seed, Some(group), rng);
            self.key_shares = key_shares;
            self.key_share_bytes = key_share_bytes;
        }
        self.write(inputs, cookie, transcript, current_time)
    }

    /// ssl_add_client_hello's message (ssl_write_client_hello_without_extensions and
    /// ssl_add_clienthello_tlsext) from this handshake's randomness, recording which entries it carries; the
    /// binders of an offered PSK are computed over `transcript` and the hello up to them. It fails, leaving
    /// this hello as it was, where the host, a server's cookie or a server's ticket is too long to carry.
    fn write(
        &mut self,
        inputs: &HelloInputs,
        cookie: &[u8],
        transcript: &SslTranscript,
        current_time: &mut dyn FnMut() -> u64,
    ) -> CbbResult {
        let HelloInputs {
            host,
            context,
            config,
            platform,
        } = *inputs;
        let tls13 = context.version_max >= TLS1_3_VERSION;
        let hello = Hello {
            host,
            context,
            config,
            grease_seed: &self.grease_seed,
            key_share_bytes: &self.key_share_bytes,
            ech_outer: self.ech_outer.as_deref(),
            cookie,
            previous_client_finished: &self.previous_client_finished,
            session: self.session.as_ref(),
        };
        // should_offer_psk: ECH GREASE's hello is not an outer one, so it offers the PSK in the clear.
        let offering_psk = tls13 && !self.pre_shared_keys.is_empty();
        let mut sent = 0u32;
        let mut binders_len = 0;
        let mut body = Cbb::new();
        {
            let body = &mut body;
            // ssl_write_client_hello_without_extensions: legacy_version is TLS 1.2 whenever TLS 1.2 is offered.
            body.add_u16(TLS1_2_VERSION);
            body.add_bytes(&self.client_random);
            body.add_u8_length_prefixed(|c| c.add_bytes(&self.session_id))?;
            body.add_u16_length_prefixed(|c| {
                c.add_u16(grease_value(&self.grease_seed, GreaseIndex::Cipher));
                if tls13 {
                    for s in tls13_cipher_suites(platform.aes_hardware) {
                        c.add_u16(s);
                    }
                }
                if context.version_min < TLS1_3_VERSION {
                    for s in tls12_cipher_suites(platform.aes_hardware) {
                        c.add_u16(s);
                    }
                }
            })?;
            body.add_u8_length_prefixed(|c| c.add_u8(0))?; // null compression
            // ssl_add_clienthello_tlsext: an empty GREASE extension, the table in permuted order, a one-byte
            // GREASE extension. BoringSSL's padding extension (crbug.com/363583) is added only after an empty
            // last extension, so it never follows the non-empty GREASE one.
            body.add_u16_length_prefixed(|exts| {
                extension(
                    exts,
                    grease_value(&self.grease_seed, GreaseIndex::Extension1),
                    |_| {},
                )?;
                for &i in &self.extension_permutation {
                    let before = exts.len();
                    hello.add(K_EXTENSIONS[usize::from(i)], exts)?;
                    if exts.len() > before {
                        sent |= 1 << i;
                    }
                }
                extension(
                    exts,
                    grease_value(&self.grease_seed, GreaseIndex::Extension2),
                    |c| c.add_u8(0),
                )?;
                // ext_pre_shared_key_add_clienthello, last of all (RFC 8446 §4.2.11): each identity with its
                // obfuscated_ticket_age (§4.2.11.1, the age in milliseconds plus the ticket's addend, modulo
                // 2^32), then zero binders of each PSK's hash length, filled in below.
                if offering_psk {
                    extension(exts, ext::PRE_SHARED_KEY, |c| {
                        c.add_u16_length_prefixed(|c| {
                            for s in &self.pre_shared_keys {
                                let ticket_age = 1000u64
                                    .wrapping_mul(current_time().wrapping_sub(s.time))
                                    as u32;
                                c.add_u16_length_prefixed(|c| c.add_bytes(&s.ticket))?;
                                c.add_u32(ticket_age.wrapping_add(s.ticket_age_add));
                            }
                            Ok(())
                        })?;
                        c.add_u16_length_prefixed(|c| {
                            for s in &self.pre_shared_keys {
                                let len = tls13_digest(s.cipher).output_len();
                                c.add_u8_length_prefixed(|c| c.add_zeros(len))?;
                                binders_len += 1 + len;
                            }
                            Ok(())
                        })
                    })?;
                }
                Ok(())
            })?;
        }
        let mut body = body.into_bytes();
        // Each binder is over the transcript and the hello truncated before the binders list (RFC 8446
        // §4.2.11.2), whose 2-byte length the truncation also removes.
        let mut at = body.len() - binders_len;
        for s in &self.pre_shared_keys {
            let binder = tls13_psk_binder(s, transcript, &body, 2 + binders_len);
            debug_assert_eq!(
                usize::from(body[at]),
                binder.len(),
                "a placeholder of the hash's length"
            );
            body[at + 1..at + 1 + binder.len()].copy_from_slice(&binder);
            at += 1 + binder.len();
        }
        debug_assert_eq!(at, body.len(), "every placeholder binder was filled");
        let mut message = Cbb::new();
        message.add_u8(SSL3_MT_CLIENT_HELLO);
        message.add_u24_length_prefixed(|c| c.add_bytes(&body))?;
        self.message = message.into_bytes();
        self.extensions_sent = sent;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssl::ssl_config::NextProto;

    fn rng() -> rand_core::UnwrapErr<getrandom::SysRng> {
        rand_core::UnwrapErr(getrandom::SysRng)
    }

    /// Extension (type, body) pairs in order, read back from `message` under RFC 8446 §4.1.2's layout.
    fn extensions(message: &[u8]) -> (Vec<u16>, Vec<(u16, Vec<u8>)>) {
        let be = |b: &[u8]| u16::from_be_bytes([b[0], b[1]]);
        assert_eq!(message[0], 1);
        let len = (usize::from(message[1]) << 16)
            | (usize::from(message[2]) << 8)
            | usize::from(message[3]);
        let body = &message[4..];
        assert_eq!(body.len(), len);
        let mut o = 2 + 32;
        o += 1 + usize::from(body[o]);
        let n = usize::from(be(&body[o..]));
        let suites = body[o + 2..o + 2 + n].chunks(2).map(be).collect();
        o += 2 + n;
        assert_eq!(&body[o..o + 2], [1, 0]);
        o += 2;
        let total = usize::from(be(&body[o..]));
        o += 2;
        assert_eq!(o + total, body.len());
        let mut out = Vec::new();
        while o < body.len() {
            let (t, l) = (be(&body[o..]), usize::from(be(&body[o + 2..])));
            out.push((t, body[o + 4..o + 4 + l].to_vec()));
            o += 4 + l;
        }
        (suites, out)
    }

    fn is_grease(v: u16) -> bool {
        v & 0x0f0f == 0x0a0a && v >> 8 == v & 0xff
    }

    /// The extension set of Chrome 155's ClientHello (testing/wire_capture.mjs's capture on the host-matrix
    /// Linux runner, at default features): GREASE first and last around a permutation of these.
    #[test]
    fn chrome_extension_set() {
        let h = client_hello(
            "wire.test",
            &SslContextConfig::chrome(),
            &SslConfig::https(),
            Platform { aes_hardware: true },
            &mut rng(),
            &mut || crate::ssl::TEST_NOW,
        )
        .expect("the test's hello fits");
        let (suites, exts) = extensions(&h.message);
        assert!(is_grease(suites[0]));
        assert_eq!(suites.len(), 16);
        assert!(is_grease(exts[0].0) && exts[0].1.is_empty());
        let last = exts.last().unwrap();
        assert!(is_grease(last.0) && last.1 == [0]);
        let mut types: Vec<u16> = exts[1..exts.len() - 1].iter().map(|e| e.0).collect();
        types.sort();
        assert_eq!(
            types,
            [
                0x0000, 0x0005, 0x000a, 0x000b, 0x000d, 0x0010, 0x0012, 0x0017, 0x001b, 0x0023,
                0x002b, 0x002d, 0x0033, 0x44cd, 0xca34, 0xfe0d, 0xff01
            ]
        );
        let body = |t: u16| exts.iter().find(|e| e.0 == t).unwrap().1.clone();
        assert_eq!(body(ext::ALPN), b"\x00\x0c\x02h2\x08http/1.1");
        assert_eq!(body(ext::APPLICATION_SETTINGS), b"\x00\x03\x02h2");
        assert_eq!(body(ext::SERVER_NAME), b"\x00\x0c\x00\x00\x09wire.test");
        assert_eq!(body(ext::STATUS_REQUEST), [1, 0, 0, 0, 0]);
        assert_eq!(body(ext::CERT_COMPRESSION), [2, 0, 2]);
        assert_eq!(body(ext::RENEGOTIATE), [0]);
        assert_eq!(body(ext::EC_POINT_FORMATS), [1, 0]);
        assert_eq!(body(ext::PSK_KEY_EXCHANGE_MODES), [1, 1]);
        assert_eq!(body(ext::TRUST_ANCHORS).len(), 186);
        let v = body(ext::SUPPORTED_VERSIONS);
        assert!(v[0] == 6 && is_grease(u16::from_be_bytes([v[1], v[2]])) && v[3..] == [3, 4, 3, 3]);
        let g = body(ext::SUPPORTED_GROUPS);
        assert_eq!(g[4..], [0x11, 0xec, 0, 29, 0, 23, 0, 24]);
        let ks = body(ext::KEY_SHARE);
        assert_eq!(u16::from_be_bytes([ks[0], ks[1]]) as usize, ks.len() - 2);
        assert_eq!(ks[4..7], [0, 1, 0]);
        assert_eq!(ks[7..11], [0x11, 0xec, 0x04, 0xc0]);
        assert_eq!(ks[11 + 1216..11 + 1216 + 4], [0, 29, 0, 32]);
        let ech = body(ext::ENCRYPTED_CLIENT_HELLO);
        assert_eq!(ech[..5], [0, 0, 1, 0, 1]);
        assert_eq!(ech[6..8], [0, 32]);
        let payload = usize::from(u16::from_be_bytes([ech[40], ech[41]]));
        assert!([144, 176, 208, 240].contains(&payload) && ech.len() == 42 + payload);
        let sig = body(ext::SIGNATURE_ALGORITHMS);
        assert!(is_grease(u16::from_be_bytes([sig[2], sig[3]])));
        assert_eq!(
            sig[4..]
                .chunks(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
            VERIFY_PREFS
        );
        assert!(h.ech_outer.is_some() && h.key_shares.len() == 2 && h.session_id.len() == 32);
    }

    /// The two GREASE extensions never share a value (ssl_get_grease_value), whatever the seed.
    #[test]
    fn grease_extensions_differ() {
        for b in 0..=255u8 {
            let seed = [b; 8];
            let (a, c) = (
                grease_value(&seed, GreaseIndex::Extension1),
                grease_value(&seed, GreaseIndex::Extension2),
            );
            assert!(is_grease(a) && is_grease(c) && a != c);
        }
    }

    /// Each connection draws its own order; every order is a permutation of the table.
    #[test]
    fn permutation_varies() {
        let mut r = rng();
        let orders: std::collections::HashSet<_> =
            (0..8).map(|_| extension_permutation(&mut r)).collect();
        assert!(orders.len() > 1);
        for o in orders {
            let mut s = o;
            s.sort();
            assert!(s.iter().enumerate().all(|(i, &v)| usize::from(v) == i));
        }
    }

    /// A TLS 1.3 session from the zone: pre_shared_key is the last extension, its one identity the ticket with
    /// the age since the session's time in milliseconds plus the ticket's addend, modulo 2^32, and its binder
    /// the session's over the hello before the binders list. psk_key_exchange_modes stays psk_dhe_ke. An
    /// expired session, or one whose version this connection does not offer, is not offered at all.
    #[test]
    fn psk_offer() {
        let session = SslSession {
            ssl_version: TLS1_3_VERSION,
            cipher: 0x1302,
            secret: vec![7; 48],
            time: 1000,
            timeout: 600,
            ticket: b"a ticket".to_vec(),
            ticket_age_add: 0xffff_fff0,
            ..SslSession::default()
        };
        let hello_at = |session: &SslSession, context: &SslContextConfig, now: u64| {
            let mut config = SslConfig::https();
            config.session = Some(session.clone());
            let mut reads = 0;
            let h = client_hello(
                "psk.test",
                context,
                &config,
                Platform { aes_hardware: true },
                &mut rng(),
                &mut || {
                    reads += 1;
                    now
                },
            )
            .expect("the test's hello fits");
            (h, reads)
        };
        let (h, reads) = hello_at(&session, &SslContextConfig::chrome(), 1010);
        assert_eq!(reads, 2, "the session's validity, then its ticket's age");
        assert_eq!(h.pre_shared_keys, std::slice::from_ref(&session));
        let (_, exts) = extensions(&h.message);
        let (ty, body) = exts.last().unwrap();
        assert_eq!(*ty, ext::PRE_SHARED_KEY);
        let mut c = Cbb::new();
        c.add_u16_length_prefixed(|c| {
            c.add_u16_length_prefixed(|c| c.add_bytes(b"a ticket"))
                .unwrap();
            c.add_u32(10_000u32.wrapping_add(0xffff_fff0));
        })
        .unwrap();
        let identities = c.into_bytes();
        assert_eq!(body[..identities.len()], identities);
        assert_eq!(body[identities.len()..identities.len() + 3], [0, 49, 48]);
        let body_start = 4;
        let binders_len = 2 + 1 + 48;
        let binder = tls13_psk_binder(
            &session,
            &SslTranscript::new(),
            &h.message[body_start..],
            binders_len,
        );
        assert_eq!(h.message[h.message.len() - 48..], binder);
        assert!(exts.contains(&(ext::PSK_KEY_EXCHANGE_MODES, vec![1, 1])));

        let (h, reads) = hello_at(&session, &SslContextConfig::chrome(), 1600);
        assert_eq!(
            (h.session.is_none(), reads),
            (true, 1),
            "expired at its timeout"
        );
        let mut tls12_only = SslContextConfig::chrome();
        tls12_only.version_max = TLS1_2_VERSION;
        let (h, reads) = hello_at(&session, &tls12_only, 1010);
        assert_eq!(
            (h.session.is_none(), reads),
            (true, 0),
            "a version not offered"
        );
    }

    /// An IP literal gets no SNI; ECH off sends no ECH GREASE; no AES hardware greases ECH with ChaCha20Poly1305.
    /// Inputs too long for their length prefixes fail the write, as CBB_flush's ERR_R_OVERFLOW fails
    /// ssl_write_client_hello: a host that fills server_name's u16 list, and a retry's cookie that fills the
    /// extensions block, beside the same hello at the largest lengths that fit.
    #[test]
    fn inputs_too_long_fail_the_write() {
        let mut config = SslConfig::https();
        config.ech_enabled = false;
        let context = SslContextConfig::chrome();
        let platform = Platform {
            aes_hardware: false,
        };
        let hello =
            |host: &str| client_hello(host, &context, &config, platform, &mut rng(), &mut || 0);
        // server_name's list holds a one-byte type and a u16-prefixed name, so a name of 65532 bytes fills
        // it; the extensions block's own u16 prefix then overflows long before.
        assert_eq!(hello(&"a".repeat(65536)).err(), Some(CbbError));
        assert_eq!(hello(&"a".repeat(65533)).err(), Some(CbbError));
        let mut h = hello("a.test").expect("a short host fits");
        let before = h.message.clone();
        let inputs = HelloInputs {
            host: "a.test",
            context: &context,
            config: &config,
            platform,
        };
        let transcript = SslTranscript::new();
        let cookie = vec![0; 65535];
        assert_eq!(
            h.retry(&inputs, None, &cookie, &transcript, &mut rng(), &mut || 0),
            Err(CbbError)
        );
        assert_eq!(
            h.message, before,
            "a failed write leaves the hello as it was"
        );
        h.retry(&inputs, None, &[1; 100], &transcript, &mut rng(), &mut || 0)
            .expect("a short cookie fits");
        assert_ne!(h.message, before);
    }

    #[test]
    fn configuration_arms() {
        let mut config = SslConfig::https();
        config.ech_enabled = false;
        let h = client_hello(
            "127.0.0.1",
            &SslContextConfig::chrome(),
            &config,
            Platform {
                aes_hardware: false,
            },
            &mut rng(),
            &mut || crate::ssl::TEST_NOW,
        )
        .expect("the test's hello fits");
        let (suites, exts) = extensions(&h.message);
        assert!(
            !exts
                .iter()
                .any(|e| e.0 == ext::SERVER_NAME || e.0 == ext::ENCRYPTED_CLIENT_HELLO)
        );
        assert_eq!(suites[1], 0x1303);
        let mut config = SslConfig::https();
        config.alpn_protos = vec![NextProto::Http11];
        let h = client_hello(
            "a.test",
            &SslContextConfig::chrome(),
            &config,
            Platform {
                aes_hardware: false,
            },
            &mut rng(),
            &mut || crate::ssl::TEST_NOW,
        )
        .expect("the test's hello fits");
        let (_, exts) = extensions(&h.message);
        assert!(!exts.iter().any(|e| e.0 == ext::APPLICATION_SETTINGS));
        let ech = &exts
            .iter()
            .find(|e| e.0 == ext::ENCRYPTED_CLIENT_HELLO)
            .unwrap()
            .1;
        assert_eq!(ech[3..5], [0, 3]);
    }
}

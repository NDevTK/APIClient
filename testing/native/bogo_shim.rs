//! The BoGo shim (BoringSSL ssl/test/runner's PORTING.md contract, runner at b780f192) over apiclient-net-stack's
//! TLS client, for gate G1: `-resume-count` + 1 connections to the runner on loopback `-port`, each sending the
//! 64-bit little-endian `-shim-id` first, then the handshake and bssl_shim.cc's exchange, in which every byte
//! read is written back XORed with 0xff until the peer closes; each later connection offers the session the one
//! before made. A failure prints BoringSSL's error queue on stderr and exits 1; a flag outside the set below
//! exits 89, which the runner counts as unimplemented (the server role, DTLS, QUIC, client certificates, and
//! every configuration this Chrome client cannot take). A flag prefixed -on-initial or -on-resume applies to
//! that connection only, as test_config.cc's ParseConfig reads it.
//!
//! The configuration is BoringSSL's default client's where Chrome's allows it: no ALPN, no ECH GREASE and no
//! renegotiation unless asked, versions within TLS 1.2 and 1.3, key shares from -curves as ssl_setup_key_shares
//! picks them by default, "no certificate" for a CertificateRequest, and the custom verify callback
//! bssl_shim.cc installs, under SSL_VERIFY_NONE unless -verify-peer.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::exit;
use std::sync::atomic::{AtomicU64, Ordering};

use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::Platform;
use apiclient_net_stack::ssl::handshake::CertVerifyResult;
use apiclient_net_stack::ssl::ssl_config::{
    NamedGroup, NextProto, SslConfig, SslContextConfig, is_post_quantum_group,
};
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, ReadStatus, Ssl, WriteStatus};
use apiclient_net_stack::ssl::ssl_session::SslSession;
use apiclient_net_stack::ssl::tls_record::{Reason, SslError};

/// test_state.cc's clock, which the client reads through its current-time callback: it starts at 1234 seconds,
/// since some code treats zero specially, and -resumption-delay advances it after a connection.
static CLOCK: AtomicU64 = AtomicU64::new(1234);

/// PORTING.md's exit code for a test the shim cannot run.
const UNIMPLEMENTED: i32 = 89;

/// Exits 89 for `why`, also appended as a line to the file BOGO_UNIMPLEMENTED_LOG names, if set, so a run can
/// count which flags its unimplemented tests need.
fn unimplemented(why: &str) -> ! {
    eprintln!("unimplemented: {why}");
    if let Some(path) = std::env::var_os("BOGO_UNIMPLEMENTED_LOG") {
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .expect("the unimplemented log opens");
        writeln!(log, "{why}").expect("the unimplemented log is written");
    }
    exit(UNIMPLEMENTED)
}

/// BoringSSL's error name for `reason`: the SSL_R_ name, or for the peer's alert SSL_R_SSLV3_ALERT_* or
/// SSL_R_TLSV1_ALERT_* by its description.
fn error_name(reason: Reason) -> String {
    match reason {
        Reason::PeerAlert(d) => match d {
            0 => "SSLV3_ALERT_CLOSE_NOTIFY",
            10 => "SSLV3_ALERT_UNEXPECTED_MESSAGE",
            20 => "SSLV3_ALERT_BAD_RECORD_MAC",
            22 => "TLSV1_ALERT_RECORD_OVERFLOW",
            40 => "SSLV3_ALERT_HANDSHAKE_FAILURE",
            42 => "SSLV3_ALERT_BAD_CERTIFICATE",
            43 => "SSLV3_ALERT_UNSUPPORTED_CERTIFICATE",
            46 => "SSLV3_ALERT_CERTIFICATE_UNKNOWN",
            47 => "SSLV3_ALERT_ILLEGAL_PARAMETER",
            48 => "TLSV1_ALERT_UNKNOWN_CA",
            50 => "TLSV1_ALERT_DECODE_ERROR",
            51 => "TLSV1_ALERT_DECRYPT_ERROR",
            70 => "TLSV1_ALERT_PROTOCOL_VERSION",
            71 => "TLSV1_ALERT_INSUFFICIENT_SECURITY",
            80 => "TLSV1_ALERT_INTERNAL_ERROR",
            86 => "TLSV1_ALERT_INAPPROPRIATE_FALLBACK",
            90 => "TLSV1_ALERT_USER_CANCELLED",
            100 => "TLSV1_ALERT_NO_RENEGOTIATION",
            110 => "TLSV1_ALERT_UNSUPPORTED_EXTENSION",
            112 => "TLSV1_ALERT_UNRECOGNIZED_NAME",
            116 => "TLSV1_ALERT_CERTIFICATE_REQUIRED",
            120 => "TLSV1_ALERT_NO_APPLICATION_PROTOCOL",
            121 => "TLSV1_ALERT_ECH_REQUIRED",
            _ => "UNKNOWN_ALERT_TYPE",
        }
        .to_owned(),
        Reason::ZeroReturn => "ZERO_RETURN".to_owned(),
        Reason::NotBuilt(what) => format!("NOT_BUILT {what}"),
        // A CIPHER_ or EVP_ reason is printed without its library, as ERR_print_errors names it.
        r => {
            let name = format!("{r:?}");
            match name.split_once('_') {
                Some(("CIPHER" | "EVP", reason)) => reason.to_owned(),
                _ => name,
            }
        }
    }
}

/// The error queue as bssl_shim.cc's ERR_print_errors_fp prints it, one `:REASON:` per line, oldest first.
fn error_queue(e: SslError) -> String {
    e.cause
        .into_iter()
        .chain([e.reason])
        .map(|r| format!(":{}:\n", error_name(r)))
        .collect()
}

/// One connection's configuration and what it checks once its handshake completes.
#[derive(Clone)]
struct Config {
    host: String,
    context: SslContextConfig,
    config: SslConfig,
    curves: Vec<u16>,
    expect_alpn: Option<Vec<u8>>,
    expect_version: Option<u16>,
    expect_curve: Option<u16>,
    expect_peer_signature_algorithm: Option<u16>,
    expect_ocsp_response: Option<Vec<u8>>,
    expect_signed_cert_timestamps: Option<Vec<u8>>,
    expect_session_miss: bool,
    /// SSL_VERIFY_PEER rather than SSL_VERIFY_NONE, and the custom verify callback's answer.
    verify_peer: bool,
    verify_fail: bool,
    /// SSL_set_custom_verify rather than the X509 verify callback, whose refusal's alert
    /// ssl_verify_alarm_type chooses; Chrome installs a custom one.
    custom_verify: bool,
    expect_verify_result: bool,
    reverify_on_resume: bool,
    /// AsyncBio: the client is handed the runner's bytes one at a time.
    async_io: bool,
    /// Seconds the clock advances after this connection.
    resumption_delay: u64,
}

/// The command line: what every connection shares, and the initial and resumption configurations.
struct Flags {
    port: u16,
    shim_id: u64,
    ipv6: bool,
    resume_count: usize,
    initial: Config,
    resume: Config,
}

fn version(v: &str) -> u16 {
    let v: u16 = v
        .parse()
        .unwrap_or_else(|_| unimplemented("a version that is not a number"));
    if !(0x0303..=0x0304).contains(&v) {
        unimplemented("a version outside TLS 1.2 and TLS 1.3, which Chrome never negotiates");
    }
    v
}

/// base64FlagValue's standard encoding with padding.
fn base64(v: &str) -> Vec<u8> {
    let sextet = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("{v:?} is not base64"),
    };
    let mut out = Vec::new();
    for chunk in v.trim_end_matches('=').as_bytes().chunks(4) {
        let bits = chunk.iter().enumerate().fold(0u32, |acc, (i, &c)| {
            acc | u32::from(sextet(c)) << (18 - 6 * i)
        });
        out.extend(&bits.to_be_bytes()[1..chunk.len()]);
    }
    out
}

/// The flags this shim takes and whether each has a value.
const FLAGS: &[(&str, bool)] = &[
    ("-port", true),
    ("-shim-id", true),
    ("-ipv6", false),
    ("-resume-count", true),
    ("-host-name", true),
    ("-min-version", true),
    ("-max-version", true),
    ("-expect-version", true),
    ("-advertise-alpn", true),
    ("-expect-alpn", true),
    ("-enable-ech-grease", false),
    ("-trust-cert", true),
    ("-curves", true),
    ("-expect-curve-id", true),
    ("-renegotiate-freely", false),
    ("-verify-peer", false),
    ("-verify-fail", false),
    ("-use-custom-verify-callback", false),
    ("-expect-verify-result", false),
    ("-reverify-on-resume", false),
    ("-enable-ocsp-stapling", false),
    ("-enable-signed-cert-timestamps", false),
    ("-expect-ocsp-response", true),
    ("-expect-signed-cert-timestamps", true),
    ("-expect-peer-signature-algorithm", true),
    ("-expect-session-miss", false),
    ("-async", false),
    ("-resumption-delay", true),
];

/// Applies one flag to a connection's configuration.
fn apply(c: &mut Config, flag: &str, value: &str) {
    match flag {
        "-host-name" => c.host = value.to_owned(),
        "-min-version" => c.context.version_min = version(value),
        "-max-version" => c.context.version_max = version(value),
        "-expect-version" => c.expect_version = Some(value.parse().expect("a version")),
        "-advertise-alpn" => {
            let mut rest = value.as_bytes();
            while let [len, tail @ ..] = rest {
                let (name, tail) = tail.split_at(usize::from(*len).min(tail.len()));
                c.config.alpn_protos.push(match name {
                    b"h2" => NextProto::Http2,
                    b"http/1.1" => NextProto::Http11,
                    _ => unimplemented("an ALPN protocol other than h2 and http/1.1"),
                });
                rest = tail;
            }
        }
        "-expect-alpn" => c.expect_alpn = Some(value.as_bytes().to_vec()),
        "-enable-ech-grease" => c.config.ech_enabled = true,
        // The verify callback answers without reading the anchor, as bssl_shim.cc's does.
        "-trust-cert" => {}
        // Repeated, one group each, in preference order.
        "-curves" => {
            let group: u16 = value.parse().expect("a group");
            if !c.context.supported_groups(false).contains(&group) {
                unimplemented("a group this client does not implement");
            }
            c.curves.push(group);
        }
        "-expect-curve-id" => c.expect_curve = Some(value.parse().expect("a group")),
        "-renegotiate-freely" => c.config.renego_allowed_default = true,
        "-verify-peer" => c.verify_peer = true,
        "-verify-fail" => c.verify_fail = true,
        "-use-custom-verify-callback" => c.custom_verify = true,
        "-expect-verify-result" => c.expect_verify_result = true,
        "-reverify-on-resume" => c.reverify_on_resume = true,
        // Chrome always offers both (SSLClientSocketImpl::Init).
        "-enable-ocsp-stapling" | "-enable-signed-cert-timestamps" => {}
        "-expect-ocsp-response" => c.expect_ocsp_response = Some(base64(value)),
        "-expect-signed-cert-timestamps" => {
            c.expect_signed_cert_timestamps = Some(base64(value));
        }
        "-expect-peer-signature-algorithm" => {
            c.expect_peer_signature_algorithm = Some(value.parse().expect("a signature algorithm"));
        }
        "-expect-session-miss" => c.expect_session_miss = true,
        "-async" => c.async_io = true,
        "-resumption-delay" => c.resumption_delay = value.parse().expect("a number of seconds"),
        _ => unreachable!("{flag} is in FLAGS"),
    }
}

fn parse() -> Flags {
    // The runner's probe for split handshakes (handshaker.cc), which this client does not have.
    if std::env::args().any(|a| a == "-is-handshaker-supported") {
        println!("No");
        exit(0);
    }
    let mut config = SslConfig::https();
    config.alpn_protos.clear();
    config.application_settings.clear();
    config.ech_enabled = false;
    config.send_client_cert = true;
    // BoringSSL's default, ssl_renegotiate_never, until -renegotiate-freely.
    config.renego_allowed_default = false;
    config.renego_allowed_for_protos.clear();
    let mut context = SslContextConfig::chrome();
    // BoringSSL's default client advertises no trust anchor IDs.
    context.trust_anchor_ids.clear();
    let base = Config {
        host: String::new(),
        context,
        config,
        curves: Vec::new(),
        expect_alpn: None,
        expect_version: None,
        expect_curve: None,
        expect_peer_signature_algorithm: None,
        expect_ocsp_response: None,
        expect_signed_cert_timestamps: None,
        expect_session_miss: false,
        verify_peer: false,
        verify_fail: false,
        custom_verify: false,
        expect_verify_result: false,
        reverify_on_resume: false,
        async_io: false,
        resumption_delay: 0,
    };
    let mut f = Flags {
        port: 0,
        shim_id: 0,
        ipv6: false,
        resume_count: 0,
        initial: base.clone(),
        resume: base,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let (only, name) = if let Some(n) = arg.strip_prefix("-on-initial") {
            (Some(true), n)
        } else if let Some(n) = arg.strip_prefix("-on-resume") {
            (Some(false), n)
        } else {
            (None, arg.strip_prefix("-on-shim").unwrap_or(&arg))
        };
        let Some(&(_, has_value)) = FLAGS.iter().find(|(f, _)| *f == name) else {
            unimplemented(name)
        };
        let value = if has_value {
            args.next()
                .unwrap_or_else(|| unimplemented("a flag without its value"))
        } else {
            String::new()
        };
        match name {
            "-port" => f.port = value.parse().expect("a port"),
            "-shim-id" => f.shim_id = value.parse().expect("a shim ID"),
            "-ipv6" => f.ipv6 = true,
            "-resume-count" => f.resume_count = value.parse().expect("a count"),
            _ => {
                if only != Some(false) {
                    apply(&mut f.initial, name, &value);
                }
                if only != Some(true) {
                    apply(&mut f.resume, name, &value);
                }
            }
        }
    }
    for (c, is_resume) in [(&mut f.initial, false), (&mut f.resume, true)] {
        if !c.curves.is_empty() {
            c.context.supported_named_groups = default_key_shares(&c.curves);
        }
        if c.context.version_min > c.context.version_max {
            unimplemented("an empty version range");
        }
        // A resumption consults the X509 callback only where the server declines to resume.
        let full_handshake = !is_resume || c.expect_session_miss;
        if full_handshake && c.verify_peer && c.verify_fail && !c.custom_verify {
            unimplemented("a refusal by the X509 verify callback, which Chrome does not install");
        }
        // Without a name, the hello names the loopback address and so carries no server_name, as BoringSSL's
        // shim sends none.
        if c.host.is_empty() {
            c.host = "127.0.0.1".to_owned();
        }
    }
    f
}

/// ssl_setup_key_shares' default selection, for a client that configured no key shares: the first group,
/// and the first later group on the other side of the post-quantum line.
fn default_key_shares(groups: &[u16]) -> Vec<NamedGroup> {
    let other = groups
        .iter()
        .position(|&g| is_post_quantum_group(g) != is_post_quantum_group(groups[0]));
    groups
        .iter()
        .enumerate()
        .map(|(i, &group_id)| NamedGroup {
            group_id,
            send_key_share: i == 0 || Some(i) == other,
        })
        .collect()
}

/// X509_V_OK and X509_V_ERR_APPLICATION_VERIFICATION, the verify results -expect-verify-result reads.
const X509_V_OK: i32 = 0;
const X509_V_ERR_APPLICATION_VERIFICATION: i32 = 50;

/// One connection to the runner, and the client over it.
struct Shim<'a> {
    sock: TcpStream,
    ssl: Ssl,
    config: &'a Config,
    is_resume: bool,
    /// The session's verify result (SSL_get_verify_result), carried into a resumption that does not verify.
    verify_result: i32,
    /// Bytes read from the runner that an -async client has not been handed yet.
    pending: Vec<u8>,
}

impl Shim<'_> {
    /// Writes what the client flushed; when `want_read`, hands it more of the runner's bytes, one at a time
    /// under -async. False when the runner closed.
    fn pump(&mut self, want_read: bool) -> bool {
        let out = self.ssl.take_output();
        if !out.is_empty() && self.sock.write_all(&out).is_err() {
            return false;
        }
        if !want_read {
            return true;
        }
        if self.pending.is_empty() {
            let mut buf = [0u8; 16384];
            match self.sock.read(&mut buf) {
                Ok(0) | Err(_) => return false,
                Ok(n) => self.pending.extend_from_slice(&buf[..n]),
            }
        }
        let n = if self.config.async_io {
            1
        } else {
            self.pending.len()
        };
        self.ssl.provide_input(&self.pending[..n]);
        self.pending.drain(..n);
        true
    }

    /// bssl_shim.cc's CustomVerifyCallback, under SSL_VERIFY_PEER or SSL_VERIFY_NONE. BoringSSL asks again on
    /// a resumption only with -reverify-on-resume; this client always asks, as Chrome sets it, so without the
    /// flag a resumption is answered valid, as not asking keeps the session's result.
    fn verify(&mut self) -> Result<CertVerifyResult, String> {
        let c = self.config;
        let resumed = self.ssl.session_reused();
        if resumed && !c.reverify_on_resume {
            return Ok(CertVerifyResult::Ok);
        }
        // ssl_reverify_peer_cert calls only a custom callback, and refuses without one.
        if resumed && !c.custom_verify {
            return Ok(CertVerifyResult::Invalid { net_error: None });
        }
        let session = self.ssl.certificate_verify_session();
        if c.expect_ocsp_response.is_some() && session.ocsp_response.is_none() {
            return Err("OCSP response not available in verify callback.".into());
        }
        self.verify_result = if c.verify_fail {
            X509_V_ERR_APPLICATION_VERIFICATION
        } else {
            X509_V_OK
        };
        Ok(if c.verify_fail && c.verify_peer {
            CertVerifyResult::Invalid { net_error: None }
        } else {
            CertVerifyResult::Ok
        })
    }

    /// The handshake, the checks bssl_shim.cc's CheckHandshakeProperties makes, then DoExchange: every byte
    /// read goes back XORed with 0xff until the runner closes, then a close_notify. Returns the last session the
    /// connection made for the cache.
    fn run(&mut self) -> Result<Option<SslSession>, String> {
        loop {
            let status = self.ssl.do_handshake();
            let want_read = matches!(status, Ok(HandshakeStatus::WantRead));
            if !self.pump(want_read) && want_read {
                return Err(":UNEXPECTED_EOF:".into());
            }
            match status.map_err(fail)? {
                HandshakeStatus::WantRead => {}
                HandshakeStatus::WantCertificateVerify => {
                    let result = self.verify()?;
                    self.ssl.set_certificate_verify_result(result);
                }
                HandshakeStatus::WantClientCertificate => {
                    unreachable!("the shim answers a CertificateRequest with no certificate")
                }
                HandshakeStatus::Complete => break,
            }
        }
        self.check_handshake()?;
        let mut new_session = None;
        loop {
            let status = self.ssl.read();
            new_session = self.ssl.take_new_sessions().pop().or(new_session);
            let want_read = matches!(status, Ok(ReadStatus::WantRead));
            if !self.pump(want_read) {
                break;
            }
            match status.map_err(fail)? {
                ReadStatus::WantRead => {}
                ReadStatus::CloseNotify => break,
                ReadStatus::WantClientCertificate => {
                    unreachable!("the shim answers a CertificateRequest with no certificate")
                }
                ReadStatus::Data(mut data) => {
                    data.iter_mut().for_each(|b| *b ^= 0xff);
                    loop {
                        match self.ssl.write(&data).map_err(fail)? {
                            WriteStatus::Written => break,
                            WriteStatus::WantRead => {
                                if !self.pump(true) {
                                    return Err(":UNEXPECTED_EOF:".into());
                                }
                            }
                            WriteStatus::WantClientCertificate => {
                                unreachable!(
                                    "the shim answers a CertificateRequest with no certificate"
                                )
                            }
                        }
                    }
                    self.pump(false);
                }
            }
        }
        self.ssl.shutdown();
        self.pump(false);
        Ok(new_session.or_else(|| self.ssl.take_new_sessions().pop()))
    }

    /// The handshake's results against the connection's -expect flags.
    fn check_handshake(&self) -> Result<(), String> {
        let c = self.config;
        let session = self.ssl.session().ok_or("no session after the handshake")?;
        if let Some(alpn) = &c.expect_alpn
            && self.ssl.alpn_selected() != alpn.as_slice()
        {
            return Err("unexpected ALPN protocol".into());
        }
        let expect = |what: &str, got: u16, want: Option<u16>| match want {
            Some(w) if w != got => Err(format!("{what} {got:#06x}, expected {w:#06x}")),
            _ => Ok(()),
        };
        expect("negotiated group", session.group_id, c.expect_curve)?;
        expect("negotiated version", session.ssl_version, c.expect_version)?;
        expect(
            "peer signature algorithm",
            session.peer_signature_algorithm,
            c.expect_peer_signature_algorithm,
        )?;
        if c.expect_ocsp_response
            .as_ref()
            .is_some_and(|r| session.ocsp_response.as_ref() != Some(r))
        {
            return Err("OCSP response mismatch".into());
        }
        if c.expect_signed_cert_timestamps
            .as_ref()
            .is_some_and(|r| session.signed_cert_timestamp_list.as_ref() != Some(r))
        {
            return Err("SCT list mismatch".into());
        }
        if c.expect_verify_result {
            let want = if c.verify_fail {
                X509_V_ERR_APPLICATION_VERIFICATION
            } else {
                X509_V_OK
            };
            if self.verify_result != want {
                return Err("Wrong certificate verification result".into());
            }
        }
        let expect_resume = self.is_resume && !c.expect_session_miss;
        if self.ssl.session_reused() != expect_resume {
            return Err(format!(
                "session unexpectedly was{} reused",
                if expect_resume { " not" } else { "" }
            ));
        }
        Ok(())
    }

    /// bssl_shim.cc's OwnedSocket drain: half-close, then read until the runner closes, so the runner reads
    /// a failure's alert before any write of its own meets a closed socket.
    fn drain_on_close(&mut self) {
        let _ = self.sock.shutdown(std::net::Shutdown::Write);
        let mut buf = [0u8; 1024];
        while matches!(self.sock.read(&mut buf), Ok(n) if n > 0) {}
    }
}

fn fail(e: SslError) -> String {
    error_queue(e)
}

/// One connection with `config`, offering `session`: its result, the session it made, and its verify result.
fn connect(
    flags: &Flags,
    config: &Config,
    session: Option<SslSession>,
    verify_result: i32,
) -> (Result<Option<SslSession>, String>, i32) {
    let addr: std::net::SocketAddr = if flags.ipv6 {
        (std::net::Ipv6Addr::LOCALHOST, flags.port).into()
    } else {
        (std::net::Ipv4Addr::LOCALHOST, flags.port).into()
    };
    let mut sock = TcpStream::connect(addr).expect("the runner listens");
    sock.write_all(&flags.shim_id.to_le_bytes())
        .expect("the shim ID is written");
    let is_resume = session.is_some();
    let mut ssl_config = config.config.clone();
    ssl_config.session = session;
    let ssl = match Ssl::connect(
        &config.host,
        config.context.clone(),
        ssl_config,
        Platform {
            aes_hardware: has_aes_hardware(),
        },
        Box::new(rand_core::UnwrapErr(getrandom::SysRng)),
        Box::new(|| CLOCK.load(Ordering::Relaxed)),
    ) {
        Ok(ssl) => ssl,
        // SSL_do_handshake's failure to write the first ClientHello: nothing was sent.
        Err(e) => return (Err(fail(e)), verify_result),
    };
    let mut shim = Shim {
        sock,
        ssl,
        config,
        is_resume,
        verify_result,
        pending: Vec::new(),
    };
    let result = shim.run();
    if result.is_err() {
        // The failure's alert, if any, was the last record the client flushed.
        shim.pump(false);
    }
    shim.drain_on_close();
    (result, shim.verify_result)
}

fn main() {
    let flags = parse();
    let (mut session, mut verify_result): (Option<SslSession>, i32) = (None, X509_V_OK);
    for i in 0..=flags.resume_count {
        let config = if i == 0 {
            &flags.initial
        } else {
            &flags.resume
        };
        if i > 0 && session.is_none() {
            eprintln!("No session to offer.");
            exit(1);
        }
        let (result, v) = connect(&flags, config, session.take(), verify_result);
        verify_result = v;
        match result {
            Ok(made) => session = made,
            Err(e) => {
                eprintln!("{e}");
                eprintln!("Connection {} failed.", i + 1);
                exit(1);
            }
        }
        CLOCK.fetch_add(config.resumption_delay, Ordering::Relaxed);
    }
}

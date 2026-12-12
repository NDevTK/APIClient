//! The BoGo shim (BoringSSL ssl/test/runner's PORTING.md contract, runner at b780f192) over apiclient-net-stack's
//! TLS client, for gate G1: one connection to the runner on loopback `-port`, the 64-bit little-endian
//! `-shim-id` first, then the handshake and bssl_shim.cc's exchange, in which every byte read is written back
//! XORed with 0xff until the peer closes. A failure prints BoringSSL's error queue on stderr and exits 1; a
//! flag outside the set below exits 89, which the runner counts as unimplemented (the server role, DTLS, QUIC,
//! resumption, client certificates, and every configuration this Chrome client cannot take).
//!
//! The configuration is BoringSSL's default client's where Chrome's allows it: no ALPN, no ECH GREASE and no
//! renegotiation unless asked, the version range from -min-version and -max-version within TLS 1.2 and 1.3,
//! key shares chosen from -curves as ssl_setup_key_shares does by default, and "no certificate" as the answer
//! to a CertificateRequest.
//!
//!   bogo_shim -port <n> -shim-id <n> [-ipv6] [-host-name <name>] [-min-version <n>] [-max-version <n>]
//!             [-advertise-alpn <wire list>] [-expect-alpn <name>] [-expect-version <n>] [-enable-ech-grease]
//!             [-trust-cert <file>] [-curves <id>]... [-expect-curve-id <id>] [-renegotiate-freely]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::exit;

use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::Platform;
use apiclient_net_stack::ssl::ssl_config::{
    NamedGroup, NextProto, SSL_GROUP_X25519_MLKEM768, SslConfig, SslContextConfig,
};
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, ReadStatus, Ssl, WriteStatus};
use apiclient_net_stack::ssl::tls_record::{Reason, SslError};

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

/// The parsed command line, or exit 89 for a flag this shim does not take.
struct Flags {
    port: u16,
    shim_id: u64,
    ipv6: bool,
    host: String,
    context: SslContextConfig,
    config: SslConfig,
    expect_alpn: Option<Vec<u8>>,
    expect_version: Option<u16>,
    expect_curve: Option<u16>,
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
    let mut f = Flags {
        port: 0,
        shim_id: 0,
        ipv6: false,
        host: String::new(),
        context: SslContextConfig::chrome(),
        config,
        expect_alpn: None,
        expect_version: None,
        expect_curve: None,
    };
    let supported = f.context.supported_groups(false);
    let mut curves: Vec<u16> = Vec::new();
    // BoringSSL's default client advertises no trust anchor IDs.
    f.context.trust_anchor_ids.clear();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .unwrap_or_else(|| unimplemented("a flag without its value"))
        };
        match flag.as_str() {
            "-port" => f.port = value().parse().expect("a port"),
            "-shim-id" => f.shim_id = value().parse().expect("a shim ID"),
            "-ipv6" => f.ipv6 = true,
            "-host-name" => f.host = value(),
            "-min-version" => f.context.version_min = version(&value()),
            "-max-version" => f.context.version_max = version(&value()),
            "-expect-version" => {
                f.expect_version = Some(value().parse().expect("a version"));
            }
            "-advertise-alpn" => {
                let list = value().into_bytes();
                let mut rest = list.as_slice();
                while let [len, tail @ ..] = rest {
                    let (name, tail) = tail.split_at(usize::from(*len).min(tail.len()));
                    f.config.alpn_protos.push(match name {
                        b"h2" => NextProto::Http2,
                        b"http/1.1" => NextProto::Http11,
                        _ => unimplemented("an ALPN protocol other than h2 and http/1.1"),
                    });
                    rest = tail;
                }
            }
            "-expect-alpn" => f.expect_alpn = Some(value().into_bytes()),
            "-enable-ech-grease" => f.config.ech_enabled = true,
            // The anchor -verify-peer would verify against; without it BoringSSL's shim verifies nothing.
            "-trust-cert" => {
                value();
            }
            // Repeated, one group each, in preference order.
            "-curves" => {
                let group: u16 = value().parse().expect("a group");
                if !supported.contains(&group) {
                    unimplemented("a group this client does not implement");
                }
                curves.push(group);
            }
            "-renegotiate-freely" => f.config.renego_allowed_default = true,
            "-expect-curve-id" => f.expect_curve = Some(value().parse().expect("a group")),
            other => unimplemented(other),
        }
    }
    if !curves.is_empty() {
        f.context.supported_named_groups = default_key_shares(&curves);
    }
    if f.context.version_min > f.context.version_max {
        unimplemented("an empty version range");
    }
    // Without a name, the hello names the loopback address and so carries no server_name, as BoringSSL's shim
    // sends none.
    if f.host.is_empty() {
        f.host = "127.0.0.1".to_owned();
    }
    f
}

/// ssl_setup_key_shares' default selection, for a client that configured no key shares: the first group,
/// and the first later group on the other side of the post-quantum line.
fn default_key_shares(groups: &[u16]) -> Vec<NamedGroup> {
    let post_quantum = |g: u16| g == SSL_GROUP_X25519_MLKEM768;
    let other = groups
        .iter()
        .position(|&g| post_quantum(g) != post_quantum(groups[0]));
    groups
        .iter()
        .enumerate()
        .map(|(i, &group_id)| NamedGroup {
            group_id,
            send_key_share: i == 0 || Some(i) == other,
        })
        .collect()
}

/// The connection to the runner, and the client over it.
struct Shim {
    sock: TcpStream,
    ssl: Ssl,
}

impl Shim {
    /// Writes what the client flushed; reads more when `want_read`. False when the runner closed.
    fn pump(&mut self, want_read: bool) -> bool {
        let out = self.ssl.take_output();
        if !out.is_empty() && self.sock.write_all(&out).is_err() {
            return false;
        }
        if !want_read {
            return true;
        }
        let mut buf = [0u8; 16384];
        match self.sock.read(&mut buf) {
            Ok(0) | Err(_) => false,
            Ok(n) => {
                self.ssl.provide_input(&buf[..n]);
                true
            }
        }
    }

    /// The handshake, then bssl_shim.cc's DoExchange: every byte read goes back XORed with 0xff until the
    /// runner closes, then a close_notify.
    fn run(&mut self, flags: &Flags) -> Result<(), String> {
        loop {
            let status = self.ssl.do_handshake();
            let want_read = matches!(status, Ok(HandshakeStatus::WantRead));
            if !self.pump(want_read) && want_read {
                return Err(":UNEXPECTED_EOF:".into());
            }
            match status.map_err(fail)? {
                HandshakeStatus::WantRead => {}
                HandshakeStatus::WantClientCertificate => {
                    unreachable!("the shim answers a CertificateRequest with no certificate")
                }
                HandshakeStatus::Complete => break,
            }
        }
        if let Some(alpn) = &flags.expect_alpn
            && self.ssl.alpn_selected() != alpn.as_slice()
        {
            return Err("unexpected ALPN protocol".into());
        }
        if let Some(g) = flags.expect_curve {
            let got = self.ssl.session().map(|s| s.group_id);
            if got != Some(g) {
                return Err(format!("negotiated group {got:?}, expected {g}"));
            }
        }
        if let Some(v) = flags.expect_version {
            let got = self.ssl_version();
            if got != Some(v) {
                return Err(format!("negotiated version {got:?}, expected {v}"));
            }
        }
        loop {
            let status = self.ssl.read();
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
        Ok(())
    }

    /// bssl_shim.cc's OwnedSocket drain: half-close, then read until the runner closes, so the runner reads
    /// a failure's alert before any write of its own meets a closed socket.
    fn drain_on_close(&mut self) {
        let _ = self.sock.shutdown(std::net::Shutdown::Write);
        let mut buf = [0u8; 1024];
        while matches!(self.sock.read(&mut buf), Ok(n) if n > 0) {}
    }

    fn ssl_version(&self) -> Option<u16> {
        self.ssl.session().map(|s| s.ssl_version)
    }
}

fn fail(e: SslError) -> String {
    error_queue(e)
}

fn main() {
    let flags = parse();
    let addr: std::net::SocketAddr = if flags.ipv6 {
        (std::net::Ipv6Addr::LOCALHOST, flags.port).into()
    } else {
        (std::net::Ipv4Addr::LOCALHOST, flags.port).into()
    };
    let mut sock = TcpStream::connect(addr).expect("the runner listens");
    sock.write_all(&flags.shim_id.to_le_bytes())
        .expect("the shim ID is written");
    let platform = Platform {
        aes_hardware: has_aes_hardware(),
    };
    let ssl = Ssl::connect(
        &flags.host,
        flags.context.clone(),
        flags.config.clone(),
        platform,
        Box::new(rand_core::UnwrapErr(getrandom::SysRng)),
    );
    let mut shim = Shim { sock, ssl };
    let result = shim.run(&flags);
    if result.is_err() {
        // The failure's alert, if any, was the last record the client flushed.
        shim.pump(false);
    }
    shim.drain_on_close();
    if let Err(e) = result {
        eprintln!("{e}");
        exit(1);
    }
}

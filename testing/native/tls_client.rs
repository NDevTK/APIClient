//! Runs apiclient-net-stack's Ssl over a TCP connection to a local TLS server for testing/tls_server_oracle.mjs:
//! Chrome's ClientHello for `host`, the handshake, one HTTP/1.1 request written as soon as the connection may
//! write (before the server's Finished under False Start), and the reply read to the peer's close. It prints one
//! JSON line: what the handshake negotiated, the session the zone would keep, the NSS key log line of the
//! master secret (TLS 1.2) for the server's own to be compared with, and the reply's first line; or the error.
//! With `resume`, a second connection offers the first one's last session for the zone's cache, and prints its
//! own line. The oracle's chains are test chains no root trusts, so the driver answers the verifier's question
//! itself, valid, and prints how often it was asked ("verifies"; a resumption asks again).
//!
//!   tls_client <port> <host> [resume]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use apiclient_net_stack::ssl::cipher_suites::has_aes_hardware;
use apiclient_net_stack::ssl::client_hello::{Platform, client_hello};
use apiclient_net_stack::ssl::handshake::CertVerifyResult;
use apiclient_net_stack::ssl::ssl_config::{SslConfig, SslContextConfig};
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, ReadStatus, Ssl};
use apiclient_net_stack::ssl::ssl_session::SslSession;
use apiclient_net_stack::ssl::tls_record::SslError;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Hands the socket's bytes to `ssl` until `step` answers something other than a want-read.
fn pump<T>(
    sock: &mut TcpStream,
    ssl: &mut Ssl,
    mut step: impl FnMut(&mut Ssl) -> Result<Option<T>, SslError>,
) -> Result<T, SslError> {
    loop {
        let r = step(ssl);
        sock.write_all(&ssl.take_output())
            .expect("the socket writes");
        if let Some(v) = r? {
            return Ok(v);
        }
        let mut buf = [0u8; 16384];
        let n = sock.read(&mut buf).expect("the socket reads");
        assert!(n > 0, "the server closed the connection without an alert");
        ssl.provide_input(&buf[..n]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(
        args.len() == 2 || (args.len() == 3 && args[2] == "resume"),
        "usage: tls_client <port> <host> [resume]"
    );
    let port: u16 = args[0].parse().expect("a port");
    let mut sessions = connect(port, &args[1], None);
    if args.len() == 3 {
        connect(port, &args[1], sessions.pop());
    }
}

/// One connection offering `session`; prints its line and returns the sessions it made for the cache.
fn connect(port: u16, host: &str, session: Option<SslSession>) -> Vec<SslSession> {
    let context = SslContextConfig::chrome();
    let mut config = SslConfig::https();
    config.session = session;
    let platform = Platform {
        aes_hardware: has_aes_hardware(),
    };
    let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
    // This driver answers the stack's clock reads from the system clock, as the zone answers them in the host.
    let mut clock = Box::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970")
            .as_secs()
    });
    let hello = client_hello(host, &context, &config, platform, &mut rng, &mut *clock)
        .expect("the host's hello fits its prefixes");
    let client_random = hello.client_random;
    let mut ssl =
        Ssl::connect_with_hello(host, context, config, platform, hello, Box::new(rng), clock);
    let mut sock = TcpStream::connect(("127.0.0.1", port)).expect("the server accepts");
    sock.set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a timeout is set");

    let mut new_sessions = Vec::new();
    let mut verifies = 0;
    let mut result = || -> Result<String, SslError> {
        pump(&mut sock, &mut ssl, |ssl| {
            loop {
                match ssl.do_handshake()? {
                    HandshakeStatus::WantRead => return Ok(None),
                    HandshakeStatus::WantCertificateVerify => {
                        ssl.set_certificate_verify_result(CertVerifyResult::Ok);
                        verifies += 1;
                    }
                    status => return Ok(Some(status)),
                }
            }
        })?;
        let false_start = ssl.in_false_start();
        ssl.write(
            format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes(),
        )?;
        let mut reply = Vec::new();
        loop {
            match pump(&mut sock, &mut ssl, |ssl| {
                Ok(match ssl.read()? {
                    ReadStatus::WantRead => None,
                    status => Some(status),
                })
            })? {
                ReadStatus::Data(d) => reply.extend(d),
                ReadStatus::CloseNotify => break,
                ReadStatus::WantClientCertificate => {
                    return Ok("{\"result\":\"client certificate requested\"}".into());
                }
                ReadStatus::WantRead => unreachable!("pump reads until data"),
            }
        }
        new_sessions = ssl.take_new_sessions();
        let session = ssl.session().expect("the handshake established a session");
        let first_line = String::from_utf8_lossy(&reply)
            .lines()
            .next()
            .unwrap_or("")
            .to_owned();
        Ok(format!(
            concat!(
                "{{\"result\":\"ok\",\"version\":\"{:#06x}\",\"cipher\":\"{:#06x}\",\"group\":{},",
                "\"sigalg\":\"{:#06x}\",\"alpn\":\"{}\",\"ems\":{},\"false_start\":{},",
                "\"session_id_len\":{},\"ticket_len\":{},\"ocsp_len\":{},\"sct\":{},",
                "\"new_sessions\":{},\"reused\":{},\"verifies\":{},\"renegotiations\":{},\"certs\":{},\"keylog\":\"CLIENT_RANDOM {} {}\",",
                "\"reply\":{:?}}}"
            ),
            session.ssl_version,
            session.cipher,
            session.group_id,
            session.peer_signature_algorithm,
            String::from_utf8_lossy(ssl.alpn_selected()),
            session.extended_master_secret,
            false_start,
            session.session_id.len(),
            session.ticket.len(),
            session.ocsp_response.as_ref().map_or(0, Vec::len),
            session.signed_cert_timestamp_list.is_some(),
            new_sessions.len(),
            ssl.session_reused(),
            verifies,
            ssl.total_renegotiations(),
            session.certs.len(),
            hex(&client_random),
            hex(&session.secret),
            first_line,
        ))
    };
    let result = result();
    match result {
        Ok(line) => println!("{line}"),
        Err(e) => {
            sock.write_all(&ssl.take_output()).ok();
            println!(
                "{{\"result\":\"error\",\"reason\":\"{:?}\",\"alert\":{}}}",
                e.reason,
                e.alert.map_or("null".into(), |a| a.to_string())
            );
        }
    }
    new_sessions
}

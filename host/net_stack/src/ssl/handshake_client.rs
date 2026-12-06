//! The client handshake's version-independent start, as BoringSSL's ssl/handshake_client.cc runs it: the
//! ClientHello is sent, the ServerHello (RFC 8446 §4.1.3 Server Hello) picks the protocol version, and the
//! version's handshake runs to the established session; and tls13_client.cc's checks of a TLS 1.3
//! ServerHello's legacy fields.
//!
//! Named residual. Not covered: the TLS 1.2 handshake (handshake_client.cc's states from
//! read_server_certificate on, with the ECDHE and static RSA key exchanges, the CBC suites and False Start).
//! Next diff: those states. Absence shows as a server that chooses TLS 1.2 failing here with internal_error
//! where Chrome completes.

use super::bytestring::Cbs;
use super::client_hello::ext;
use super::handshake::{ClientState, SslExtension, SslHandshake, Wait, ssl_parse_extensions};
use super::s3_both::SslMessage;
use super::ssl_config::{SslContextConfig, TLS1_2_VERSION, TLS1_3_VERSION};
use super::tls_record::{
    Reason, SSL_AD_DECODE_ERROR, SSL_AD_INTERNAL_ERROR, SSL_AD_PROTOCOL_VERSION,
    SSL_AD_UNEXPECTED_MESSAGE, Ssl3State, SslError,
};
use super::tls13_client::tls13_client_handshake;

/// RFC 8446 §4 HandshakeType server_hello.
pub const SSL3_MT_SERVER_HELLO: u8 = 2;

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

/// do_read_server_hello: the server's version choice fixes the record version and the handshake to run. The
/// message stays held for the version's own first state.
fn do_read_server_hello(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    let Some(msg) = s3.get_message() else {
        return Ok(Wait::ReadMessage);
    };
    let server_hello = ssl_parse_server_hello(&msg)?;
    let version = parse_server_version(&server_hello, &hs.context)?;
    s3.set_version(version);
    if version >= TLS1_3_VERSION {
        hs.state = ClientState::Tls13;
        return Ok(Wait::Ok);
    }
    Err(SslError::alert(
        Reason::NotBuilt("the TLS 1.2 client handshake, the module's named residual"),
        SSL_AD_INTERNAL_ERROR,
    ))
}

/// do_finish_client_handshake: the record layer leaves the handshake and the new session is established.
fn do_finish_client_handshake(s3: &mut Ssl3State, hs: &mut SslHandshake) -> Result<Wait, SslError> {
    s3.on_handshake_complete();
    s3.established_session = Some(
        hs.new_session
            .take()
            .expect("a completed handshake made a session"),
    );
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

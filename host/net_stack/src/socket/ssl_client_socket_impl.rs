//! Chromium net/socket/ssl_client_socket_impl.cc at 155.0.8059.84: the certificate verification of Chrome's TLS
//! client socket. VerifyCertCallback is BoringSSL's custom verify callback, which here is the handshake's
//! WantCertificateVerify; VerifyCert asks the verifier about the chain and HandleVerifyResult answers BoringSSL.
//!
//! Named residual. Not covered: the rest of SSLClientSocketImpl (its reads, writes and connect), and in
//! VerifyCert and HandleVerifyResult the TransportSecurityState's static key pins (CheckPublicKeyPins) and
//! ShouldSSLErrorsBeFatal, allowed_bad_certs (a certificate the person accepted at an interstitial), the SCT
//! auditing report, and the CertVerifier's cache in front of the verifier. Next diff: the network process's TLS
//! socket over this stack, which replaces curl's, with the zone's TransportSecurityState. Absence shows as a
//! chain with no key of its host's static pin set completing where Chrome refuses it with
//! ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN.

use std::rc::Rc;
use std::sync::Arc;

use crate::base::net_errors::{ERR_SSL_SERVER_CERT_BAD_FORMAT, NetError, OK};
use crate::base::time::Time;
use crate::cert::cert_verify_proc::{CertVerifyProc, VerifyFlags};
use crate::cert::cert_verify_result::CertVerifyResult;
use crate::cert::x509_certificate::X509Certificate;
use crate::ssl::handshake::CertVerifyResult as SslVerifyResult;
use crate::ssl::ssl_lib::{HandshakeStatus, Ssl};
use crate::ssl::tls_record::SslError;

/// SSLClientSocketImpl's verification state for one connection: the host it connects to, the flags its
/// SSLConfig gives (GetCertVerifyFlags), and the verifier its context holds. The Ssl it drives is handed to each
/// call.
pub struct SslClientSocketImpl {
    host: String,
    verify_flags: VerifyFlags,
    cert_verifier: Rc<dyn CertVerifyProc>,
    /// server_cert_: the chain the server sent, once VerifyCert has read it.
    server_cert: Option<Arc<X509Certificate>>,
    server_cert_verify_result: CertVerifyResult,
}

impl SslClientSocketImpl {
    /// `host` is host_and_port_.host(), the name the Ssl was connected to (an IPv6 literal without brackets).
    pub fn new(
        host: &str,
        verify_flags: VerifyFlags,
        cert_verifier: Rc<dyn CertVerifyProc>,
    ) -> Self {
        Self {
            host: host.to_owned(),
            verify_flags,
            cert_verifier,
            server_cert: None,
            server_cert_verify_result: CertVerifyResult::default(),
        }
    }

    /// DoHandshake: SSL_do_handshake, with each verify wait answered by VerifyCert. `now` is the system clock
    /// and `network_time` the time tracker's answer, both stamped and recorded by the zone.
    pub fn do_handshake(
        &mut self,
        ssl: &mut Ssl,
        now: Time,
        network_time: Option<Time>,
    ) -> Result<HandshakeStatus, SslError> {
        loop {
            match ssl.do_handshake()? {
                HandshakeStatus::WantCertificateVerify => {
                    let answer = self.verify_cert(ssl, now, network_time);
                    ssl.set_certificate_verify_result(answer);
                }
                status => return Ok(status),
            }
        }
    }

    /// The verifier's result for the server's chain, once asked.
    pub fn server_cert_verify_result(&self) -> &CertVerifyResult {
        &self.server_cert_verify_result
    }

    /// VerifyCert: the chain SSL_get0_peer_certificates gives, verified for the host with the stapled OCSP
    /// response and the SCT list. A chain X509Certificate cannot hold is a protocol error,
    /// ERR_SSL_SERVER_CERT_BAD_FORMAT, not a certificate error. The verifier answers at once, so the verify is
    /// never pending (ERR_IO_PENDING). The ECH name override is always empty: this stack offers only ECH
    /// GREASE (client_hello.rs's residual), and BoringSSL asks for the public name only after a rejected ECH.
    fn verify_cert(&mut self, ssl: &Ssl, now: Time, network_time: Option<Time>) -> SslVerifyResult {
        // BoringSSL makes exactly one verification per connection: renegotiation compares chains instead.
        assert!(
            self.server_cert.is_none(),
            "a connection's chain is verified once"
        );
        let session = ssl.certificate_verify_session();
        let mut buffers = session
            .certs
            .iter()
            .map(|c| Arc::<[u8]>::from(c.as_slice()));
        let server_cert = buffers
            .next()
            .and_then(|leaf| X509Certificate::create_from_buffer(leaf, buffers.collect()));
        let Some(server_cert) = server_cert else {
            return SslVerifyResult::Invalid {
                net_error: Some(ERR_SSL_SERVER_CERT_BAD_FORMAT),
            };
        };
        let result = self.cert_verifier.verify(
            &server_cert,
            &self.host,
            session.ocsp_response.as_deref().unwrap_or_default(),
            session
                .signed_cert_timestamp_list
                .as_deref()
                .unwrap_or_default(),
            self.verify_flags,
            now,
            network_time,
            &mut self.server_cert_verify_result,
        );
        self.server_cert = Some(server_cert);
        Self::handle_verify_result(result)
    }

    /// HandleVerifyResult: OK is ssl_verify_ok; anything else is ssl_verify_invalid with the error put on the
    /// error queue (OpenSSLPutNetError). ignore_certificate_errors is false, as in Chrome without its switch.
    fn handle_verify_result(result: NetError) -> SslVerifyResult {
        if result == OK {
            return SslVerifyResult::Ok;
        }
        SslVerifyResult::Invalid {
            net_error: Some(result),
        }
    }
}

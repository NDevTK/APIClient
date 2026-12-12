//! The fuzz targets' certificate verifier: every chain the handshake asks about is answered valid, so server
//! bytes past the Certificate reach the states after verification.

use apiclient_net_stack::ssl::handshake::CertVerifyResult;
use apiclient_net_stack::ssl::ssl_lib::{HandshakeStatus, Ssl};
use apiclient_net_stack::ssl::tls_record::SslError;

/// SSL_do_handshake, answering each WantCertificateVerify valid.
pub fn do_handshake_trusting(ssl: &mut Ssl) -> Result<HandshakeStatus, SslError> {
    loop {
        match ssl.do_handshake() {
            Ok(HandshakeStatus::WantCertificateVerify) => {
                ssl.set_certificate_verify_result(CertVerifyResult::Ok);
            }
            r => return r,
        }
    }
}

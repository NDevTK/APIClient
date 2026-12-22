//! Chromium net/test/cert_test_util.cc at 159.0.8154.112: the readers of net/data/ssl/certificates, which the
//! tests find checked in, as fetched, under src/cert/testdata/certificates (GetTestCertsDirectory).

use std::sync::Arc;

use crate::cert::x509_certificate::X509Certificate;
use crate::pki::pem::PemTokenizer;

/// The DER of each CERTIFICATE block of the PEM file `name`, in order.
fn certificate_buffers_from_file(name: &str) -> Vec<Arc<[u8]>> {
    let path = format!(
        "{}/src/cert/testdata/certificates/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut tokenizer = PemTokenizer::new(&text, &["CERTIFICATE"]);
    let mut buffers = Vec::new();
    while tokenizer.get_next() {
        buffers.push(tokenizer.data().into());
    }
    buffers
}

/// CreateCertificateListFromFile for a PEM file: each certificate on its own.
pub fn create_certificate_list_from_file(name: &str) -> Vec<Arc<X509Certificate>> {
    certificate_buffers_from_file(name)
        .into_iter()
        .map(|der| X509Certificate::create_from_buffer(der, Vec::new()).expect(name))
        .collect()
}

/// CreateCertificateChainFromFile for a PEM file: the first certificate, the rest its intermediates.
pub fn create_certificate_chain_from_file(name: &str) -> Arc<X509Certificate> {
    let mut buffers = certificate_buffers_from_file(name);
    assert!(!buffers.is_empty(), "{name} holds no certificate");
    let leaf = buffers.remove(0);
    X509Certificate::create_from_buffer(leaf, buffers).expect(name)
}

//! TLS: net/ssl and net/socket's SSL client, over a port of BoringSSL's client handshake.

pub mod bytestring;
pub mod cipher_suites;
pub mod client_hello;
pub mod extensions;
pub mod handshake;
pub mod handshake_client;
pub mod key_share;
pub mod openssl_ssl_util;
pub mod s3_both;
pub mod s3_pkt;
pub mod ssl_aead_ctx;
pub mod ssl_cert;
pub mod ssl_config;
pub mod ssl_connection_status_flags;
pub mod ssl_info;
pub mod ssl_lib;
pub mod ssl_privkey;
pub mod ssl_session;
pub mod ssl_transcript;
pub mod t1_enc;
pub mod tls13_both;
pub mod tls13_client;
pub mod tls13_enc;
pub mod tls_cbc;
pub mod tls_record;

/// The clock tests read: BoGo's shim starts its clock at 1234 seconds, since some code treats zero specially.
#[cfg(test)]
pub(crate) const TEST_NOW: u64 = 1234;

#[cfg(test)]
pub(crate) fn test_clock() -> ssl_lib::CurrentTimeCb {
    Box::new(|| TEST_NOW)
}

/// Named vectors in a testdata file: one `name hex` pair per line, `#` lines commenting.
#[cfg(test)]
pub(crate) fn test_vector(file: &str, name: &str) -> Vec<u8> {
    let line = file
        .lines()
        .find(|l| l.split(' ').next() == Some(name))
        .unwrap_or_else(|| panic!("{name} is not in the file"));
    let hex = line.split(' ').nth(1).expect("a vector has bytes");
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

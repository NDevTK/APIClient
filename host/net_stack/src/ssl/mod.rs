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
pub mod ssl_cipher_suite_names;
pub mod ssl_client_session_cache;
pub mod ssl_config;
pub mod ssl_connection_status_flags;
pub mod ssl_info;
pub mod ssl_lib;
pub mod ssl_privkey;
pub mod ssl_session;
pub mod ssl_session_asn1;
pub mod ssl_stat;
pub mod ssl_transcript;
pub mod t1_enc;
pub mod tls13_both;
pub mod tls13_client;
pub mod tls13_enc;
pub mod tls_cbc;
pub mod tls_record;

#[cfg(test)]
mod ssl_client_session_cache_unittest;
#[cfg(test)]
mod ssl_session_asn1_unittest;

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

/// A ClientHello handshake message read back field by field, for tests of what the client sent: RFC 8446
/// §4 Handshake Protocol's header, §4.1.2 Client Hello's fields and §4.2 Extensions' list. Panics unless the
/// message parses whole.
#[cfg(any(test, feature = "test-util"))]
pub struct ParsedClientHello {
    pub session_id: Vec<u8>,
    pub cipher_suites: Vec<u16>,
    /// (extension_type, extension_data) pairs in the order sent.
    pub extensions: Vec<(u16, Vec<u8>)>,
}

#[cfg(any(test, feature = "test-util"))]
impl ParsedClientHello {
    pub fn new(message: &[u8]) -> Self {
        let mut m = bytestring::Cbs::new(message);
        assert_eq!(m.get_u8(), Some(1), "msg_type is client_hello");
        let mut body = m.get_u24_length_prefixed().expect("the length");
        assert!(m.is_empty(), "one handshake message");
        assert_eq!(body.get_u16(), Some(0x0303), "legacy_version");
        body.get_bytes(32).expect("random");
        let session_id = body.get_u8_length_prefixed().expect("legacy_session_id");
        let mut suites = body.get_u16_length_prefixed().expect("cipher_suites");
        let mut cipher_suites = vec![];
        while let Some(suite) = suites.get_u16() {
            cipher_suites.push(suite);
        }
        assert!(suites.is_empty(), "cipher_suites holds whole suites");
        let compression = body.get_u8_length_prefixed().map(|c| c.data());
        assert_eq!(compression, Some(&[0u8][..]), "legacy_compression_methods");
        let mut list = body.get_u16_length_prefixed().expect("extensions");
        assert!(body.is_empty(), "nothing follows the extensions");
        let mut extensions = vec![];
        while !list.is_empty() {
            let t = list.get_u16().expect("extension_type");
            let data = list.get_u16_length_prefixed().expect("extension_data");
            extensions.push((t, data.data().to_vec()));
        }
        Self {
            session_id: session_id.data().to_vec(),
            cipher_suites,
            extensions,
        }
    }

    /// The data of the extension of type `t`, or None when the hello does not carry one. An extension
    /// block holds at most one of each type.
    pub fn extension(&self, t: u16) -> Option<&[u8]> {
        let mut found = self.extensions.iter().filter(|(e, _)| *e == t);
        let first = found.next();
        assert!(found.next().is_none(), "extension {t:#06x} is sent once");
        first.map(|(_, data)| data.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An extension is found through the list's structure: renegotiation_info's type planted in the random,
    /// the session ID and another extension's data is not an extension, so the hello without it reads None.
    #[test]
    fn parsed_client_hello_reads_the_list() {
        let hello = |extensions: &[u8]| {
            let mut body = vec![3, 3, 0xff, 0x01, 0, 4];
            body.extend([0; 28]);
            body.extend([2, 0xff, 0x01, 0, 2, 0x13, 0x01, 1, 0]);
            body.extend((extensions.len() as u16).to_be_bytes());
            body.extend(extensions);
            let mut message = vec![1, 0];
            message.extend((body.len() as u16).to_be_bytes());
            message.extend(body);
            ParsedClientHello::new(&message)
        };
        let without = hello(&[0, 23, 0, 2, 0xff, 0x01]);
        assert_eq!(
            (
                without.session_id.as_slice(),
                without.cipher_suites.as_slice()
            ),
            (&[0xff, 0x01][..], &[0x1301][..])
        );
        assert_eq!(without.extension(0xff01), None);
        assert_eq!(without.extension(23), Some(&[0xff, 0x01][..]));
        let with = hello(&[0, 23, 0, 2, 0xff, 0x01, 0xff, 0x01, 0, 1, 0]);
        assert_eq!(with.extension(0xff01), Some(&[0][..]));
    }
}

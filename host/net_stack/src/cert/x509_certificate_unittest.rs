//! net/cert/x509_certificate_unittest.cc at 159.0.8154.112: X509CertificateNameVerifyTest.VerifyHostname over
//! kNameVerifyTestData case for case, ParseSubjectAltNames, and WebkitCertParsing's subjectAltName half. The
//! certificates are checked in under src/cert/testdata as fetched: net/data/ssl/certificates'
//! subjectAltName_sanity_check.pem and salesforce_com_test.pem, and net/test/test_certificate_data.h's
//! webkit_der as webkit.der.

use std::sync::Arc;

use super::x509_certificate::X509Certificate;
use crate::base::string_number_conversions::{hex_string_to_span, string_to_int64};
use crate::base::string_split::{SplitResult, WhitespaceHandling, split_string_piece};
use crate::pki::pem::PemTokenizer;

/// CertificateNameVerifyTestData: expected, hostname, the comma-separated dNSNames (`#` stands for NUL), and
/// the comma-separated iPAddresses (`x` and 32 hex digits for IPv6, dotted decimal for IPv4).
type NameVerifyCase = (
    bool,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
);

#[rustfmt::skip]
const NAME_VERIFY_TEST_DATA: &[NameVerifyCase] = &[
    (true, "foo.com", Some("foo.com"), None),
    (true, "f", Some("f"), None),
    (false, "h", Some("i"), None),
    (true, "bar.foo.com", Some("*.foo.com"), None),
    (true, "www.test.fr", Some("*.test.com,*.test.co.uk,*.test.de,*.test.fr"), None),
    (true, "wwW.tESt.fr", Some(",*.*,*.test.de,*.test.FR,www"), None),
    (false, "f.uk", Some(".uk"), None),
    (false, "w.bar.foo.com", Some("?.bar.foo.com"), None),
    (false, "www.foo.com", Some("(www|ftp).foo.com"), None),
    (false, "www.foo.com", Some("www.foo.com#"), None),
    (false, "www.foo.com", Some("www.foo.com#*.foo.com,#,#"), None),
    (false, "www.house.example", Some("ww.house.example"), None),
    (false, "test.org", Some("www.test.org,*.test.org,*.org"), None),
    (false, "w.bar.foo.com", Some("w*.bar.foo.com"), None),
    (false, "www.bar.foo.com", Some("ww*ww.bar.foo.com"), None),
    (false, "wwww.bar.foo.com", Some("ww*ww.bar.foo.com"), None),
    (false, "wwww.bar.foo.com", Some("w*w.bar.foo.com"), None),
    (false, "wwww.bar.foo.com", Some("w*w.bar.foo.c0m"), None),
    (false, "WALLY.bar.foo.com", Some("wa*.bar.foo.com"), None),
    (false, "wally.bar.foo.com", Some("*Ly.bar.foo.com"), None),
    (true, "ww%57.foo.com", Some("www.foo.com"), None),
    (true, "www%2Efoo.com", Some("www.foo.com"), None),
    (false, "www%00.foo.com", Some("www,foo.com,www.foo.com"), None),
    (false, "www%0D.foo.com", Some("www.foo.com,www\r.foo.com"), None),
    (false, "www%40foo.com", Some("www@foo.com"), None),
    (false, "www%2E%2Efoo.com", Some("www.foo.com,www..foo.com"), None),
    (false, "www%252Efoo.com", Some("www.foo.com"), None),
    (true, "xn--poema-9qae5a.com.br", Some("xn--poema-9qae5a.com.br"), None),
    (true, "www.xn--poema-9qae5a.com.br", Some("*.xn--poema-9qae5a.com.br"), None),
    (false, "xn--poema-9qae5a.com.br", Some("*.xn--poema-9qae5a.com.br,xn--poema-*.com.br,xn--*-9qae5a.com.br,*--poema-9qae5a.com.br"), None),
    (true, "foo.example.com", Some("*.example.com"), None),
    (false, "bar.foo.example.com", Some("*.example.com"), None),
    (false, "example.com", Some("*.example.com"), None),
    (false, "baz1.example.net", Some("baz*.example.net"), None),
    (false, "foobaz.example.net", Some("*baz.example.net"), None),
    (false, "buzz.example.net", Some("b*z.example.net"), None),
    (false, "www.test.example.net", Some("www.*.example.net"), None),
    (true, "www.test.example", Some("*.test.example"), None),
    (true, "test.example.co.uk", Some("*.example.co.uk"), None),
    (false, "test.example", Some("*.example"), None),
    (false, "example.co.uk", Some("*.co.uk"), None),
    (false, "foo.com", Some("*.com"), None),
    (false, "foo.us", Some("*.us"), None),
    (false, "foo", Some("*"), None),
    (true, "www.xn--poema-9qae5a.com.br", Some("*.xn--poema-9qae5a.com.br"), None),
    (true, "test.example.xn--mgbaam7a8h", Some("*.example.xn--mgbaam7a8h"), None),
    (false, "xn--poema-9qae5a.com.br", Some("*.com.br"), None),
    (false, "example.xn--mgbaam7a8h", Some("*.xn--mgbaam7a8h"), None),
    (true, "www.appspot.com", Some("*.appspot.com"), None),
    (true, "foo.s3.amazonaws.com", Some("*.s3.amazonaws.com"), None),
    (false, "foo.example.com", Some("*.*.com"), None),
    (false, "foo.bar.example.com", Some("*.bar.*.com"), None),
    (true, "foo.com", Some("foo.com."), None),
    (true, "foo.com.", Some("foo.com"), None),
    (true, "foo.com.", Some("foo.com."), None),
    (true, "f", Some("f."), None),
    (true, "f.", Some("f"), None),
    (true, "f.", Some("f."), None),
    (true, "www-3.bar.foo.com", Some("*.bar.foo.com."), None),
    (true, "www-3.bar.foo.com.", Some("*.bar.foo.com"), None),
    (true, "www-3.bar.foo.com.", Some("*.bar.foo.com."), None),
    (false, ".", Some("."), None),
    (false, "example.com", Some("*.com."), None),
    (false, "example.com.", Some("*.com"), None),
    (false, "example.com.", Some("*.com."), None),
    (false, "foo.", Some("*."), None),
    (false, "foo", Some("*."), None),
    (false, "foo.co.uk", Some("*.co.uk."), None),
    (false, "foo.co.uk.", Some("*.co.uk."), None),
    (true, "10.1.2.3", Some(""), Some("10.1.2.3")),
    (true, "14.15", Some(""), Some("14.0.0.15")),
    (false, "10.1.2.7", Some(""), Some("10.1.2.6,10.1.2.8")),
    (false, "10.1.2.8", Some("foo"), None),
    (true, "::4.5.6.7", Some(""), Some("x00000000000000000000000004050607")),
    (false, "::6.7.8.9", Some("::6.7.8.9"), Some("x00000000000000000000000006070808,x0000000000000000000000000607080a,xff000000000000000000000006070809,6.7.8.9")),
    (true, "FE80::200:f8ff:fe21:67cf", Some(""), Some("x00000000000000000000000006070808,xfe800000000000000200f8fffe2167cf,xff0000000000000000000000060708ff,10.0.0.1")),
    (false, "121.2.3.512", Some("1*1.2.3.512,*1.2.3.512,1*.2.3.512,*.2.3.512"), Some("121.2.3.0")),
    (false, "1.2.3.4.5.6", Some("*.2.3.4.5.6"), None),
    (false, "1.2.3.4.5", Some("1.2.3.4.5"), None),
    (false, "a.0.0.1", Some("*.0.0.1"), None),
    (false, "127.0.0.1", Some("127.0.0.1"), None),
    (false, "127.0.0.1", Some("*.0.0.1"), None),
    (false, ".", Some(""), None),
    (false, ".", Some("."), None),
    (false, "1.2.3.4..", Some(""), Some("1.2.3.4")),
    (false, "www..domain.example", Some("www.domain.example"), None),
    (false, "www^domain.example", Some("www^domain.example"), None),
    (false, "www%20.domain.example", Some("www .domain.example"), None),
    (false, "www%2520.domain.example", Some("www .domain.example"), None),
    (false, "www%5E.domain.example", Some("www^domain.example"), None),
    (false, "www,domain.example", Some("www,domain.example"), None),
    (false, "0x000000002200037955161..", Some("0x000000002200037955161"), None),
    (false, "junk)(£)$*!@~#", Some("junk)(£)$*!@~#"), None),
    (false, "www.*.com", Some("www.*.com"), None),
    (false, "w$w.f.com", Some("w$w.f.com"), None),
    (false, "nocolonallowed:example", Some("nocolonallowed:example"), None),
    (false, "www-1.[::FFFF:129.144.52.38]", Some("*.[::FFFF:129.144.52.38]"), None),
    (false, "[::4.5.6.9]", Some(""), Some("x00000000000000000000000004050609")),
];

fn split_all(line: &str) -> Vec<&str> {
    split_string_piece(
        line,
        ",",
        WhitespaceHandling::TrimWhitespace,
        SplitResult::WantAll,
    )
}

/// The test's DNS name and IP address lists, built as VerifyHostname's test body builds them.
fn san_lists(dns_names: Option<&str>, ip_addrs: Option<&str>) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let dns = dns_names.map_or(Vec::new(), |line| {
        let line = line.replace('#', "\0");
        split_all(&line)
            .into_iter()
            .map(|name| name.as_bytes().to_vec())
            .collect()
    });
    let ips = ip_addrs.map_or(Vec::new(), |line| {
        split_all(line)
            .into_iter()
            .map(|addr| {
                assert!(!addr.is_empty());
                if let Some(hex) = addr.strip_prefix('x') {
                    let mut bytes = vec![0u8; hex.len() / 2];
                    assert!(hex_string_to_span(hex, &mut bytes), "{hex}");
                    assert_eq!(bytes.len(), 16, "{hex}");
                    bytes
                } else {
                    let decimals = split_string_piece(
                        addr,
                        ".",
                        WhitespaceHandling::TrimWhitespace,
                        SplitResult::WantAll,
                    );
                    assert_eq!(decimals.len(), 4, "{addr}");
                    decimals
                        .into_iter()
                        .map(|d| {
                            let (value, ok) = string_to_int64(d);
                            assert!(ok && (0..=255).contains(&value), "{addr}");
                            value as u8
                        })
                        .collect()
                }
            })
            .collect()
    });
    (dns, ips)
}

#[test]
fn verify_hostname() {
    for &(expected, hostname, dns_names, ip_addrs) in NAME_VERIFY_TEST_DATA {
        assert!(dns_names.is_some() || ip_addrs.is_some());
        let (dns, ips) = san_lists(dns_names, ip_addrs);
        assert_eq!(
            X509Certificate::verify_hostname(hostname.as_bytes(), &dns, &ips),
            expected,
            "{hostname} {dns_names:?} {ip_addrs:?}"
        );
    }
}

fn read_cert(file_name: &str) -> Vec<u8> {
    let path = format!(
        "{}/src/cert/testdata/{file_name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// ImportCertFromFile: the first CERTIFICATE block of a PEM file.
fn import_cert_from_file(file_name: &str) -> Arc<X509Certificate> {
    let text = String::from_utf8(read_cert(file_name)).expect("a PEM file is text");
    let mut tokenizer = PemTokenizer::new(&text, &["CERTIFICATE"]);
    assert!(tokenizer.get_next(), "{file_name}");
    X509Certificate::create_from_buffer(tokenizer.data().into(), Vec::new()).expect(file_name)
}

#[test]
fn parse_subject_alt_names() {
    let san_cert = import_cert_from_file("subjectAltName_sanity_check.pem");
    let (mut dns_names, mut ip_addresses) = (Vec::new(), Vec::new());
    assert!(san_cert.get_subject_alt_name(&mut dns_names, &mut ip_addresses));
    assert_eq!(dns_names, ["test.example"]);
    assert_eq!(
        ip_addresses,
        [
            vec![0x7F, 0x00, 0x00, 0x02],
            vec![0xFE, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01],
        ]
    );
    // The subjectAltName dirName has not influenced the subject commonName.
    assert_eq!(san_cert.subject().common_name, b"127.0.0.1");

    let no_san_cert = import_cert_from_file("salesforce_com_test.pem");
    assert!(!dns_names.is_empty() && !ip_addresses.is_empty());
    assert!(!no_san_cert.get_subject_alt_name(&mut dns_names, &mut ip_addresses));
    assert!(dns_names.is_empty() && ip_addresses.is_empty());
}

#[test]
fn webkit_cert_subject_alt_names() {
    let webkit_cert =
        X509Certificate::create_from_buffer(read_cert("webkit.der").into(), Vec::new())
            .expect("webkit_der parses");
    let (mut dns_names, mut ip_addresses) = (Vec::new(), Vec::new());
    assert!(webkit_cert.get_subject_alt_name(&mut dns_names, &mut ip_addresses));
    assert_eq!(dns_names, ["*.webkit.org", "webkit.org"]);
    assert!(webkit_cert.verify_name_match(b"www.webkit.org"));
    assert!(webkit_cert.verify_name_match(b"foo.webkit.org"));
    assert!(webkit_cert.verify_name_match(b"webkit.org"));
    assert!(!webkit_cert.verify_name_match(b"www.webkit.com"));
    assert!(!webkit_cert.verify_name_match(b"www.foo.webkit.com"));
}

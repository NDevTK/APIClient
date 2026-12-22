//! net/dns/dns_names_util_unittest.cc at 159.0.8154.112, case for case. NetworkToDottedNameShouldRejectCharMinLabels
//! is the length byte 0x80 here, CHAR_MIN as a byte. A reader's position is the slice left.

use super::dns_names_util::*;
use super::public::dns_protocol::{MAX_LABEL_LENGTH, MAX_NAME_LENGTH};

/// ToBytes: `s` with its terminating NUL.
fn to_bytes(s: &[u8]) -> Vec<u8> {
    [s, b"\0"].concat()
}

fn net(name: &str, require_valid_internet_hostname: bool) -> Option<Vec<u8>> {
    dotted_name_to_network(name.as_bytes(), require_valid_internet_hostname)
}

const LABEL_63: &str = "z23456789a123456789a123456789a123456789a123456789a123456789a123";
const WIRE_63: &[u8] = b"\x3fz23456789a123456789a123456789a123456789a123456789a123456789a123";
const LABEL_64: &str = "123456789a123456789a123456789a123456789a123456789a123456789a1234";

/// `abcdefghi.` 25 times, then `tail`: 253 characters with tail `abc`.
fn long_abc(tail: &str) -> String {
    "abcdefghi.".repeat(25) + tail
}

fn long_abc_wire() -> Vec<u8> {
    let mut w = b"\x09abcdefghi".repeat(25);
    w.extend_from_slice(b"\x03abc");
    to_bytes(&w)
}

/// `123456789.` 25 times, then `tail`.
fn long_digits(tail: &str) -> String {
    "123456789.".repeat(25) + tail
}

#[test]
fn dotted_name_to_network_with_validation_and_without() {
    for validate in [true, false] {
        assert_eq!(net("com", validate), Some(to_bytes(b"\x03com")));
        assert_eq!(
            net("google.com", validate),
            Some(to_bytes(b"\x06google\x03com"))
        );
        assert_eq!(
            net("www.google.com", validate),
            Some(to_bytes(b"\x03www\x06google\x03com"))
        );
    }
}

#[test]
fn dotted_name_to_network_rejects_empty_labels() {
    for validate in [true, false] {
        for name in ["", ".", "..", ".google.com", "www..google.com"] {
            assert_eq!(net(name, validate), None, "{name} {validate}");
        }
    }
}

#[test]
fn dotted_name_to_network_accepts_empty_label_at_end() {
    for validate in [true, false] {
        assert_eq!(
            net("www.google.com.", validate),
            Some(to_bytes(b"\x03www\x06google\x03com"))
        );
    }
}

#[test]
fn dotted_name_to_network_allows_long_names() {
    for validate in [true, false] {
        assert_eq!(net(LABEL_63, validate), Some(to_bytes(WIRE_63)));
        assert_eq!(
            net(&format!("{LABEL_63}."), validate),
            Some(to_bytes(WIRE_63))
        );
        assert_eq!(net(&long_abc("abc"), validate), Some(long_abc_wire()));
        assert_eq!(net(&long_abc("abc."), validate), Some(long_abc_wire()));
    }
}

#[test]
fn dotted_name_to_network_rejects_too_long_names() {
    for validate in [true, false] {
        assert_eq!(net(LABEL_64, validate), None);
        assert_eq!(net(&format!("{LABEL_64}."), validate), None);
        for tail in ["1234", "1234.", "12345", "12345."] {
            assert_eq!(net(&long_digits(tail), validate), None, "{tail} {validate}");
        }
    }
}

#[test]
fn dotted_name_to_network_restricted_characters() {
    assert_eq!(net("foo,bar.com", true), None);
    assert_eq!(net("_ipp._tcp.local.foo printer (bar)", true), None);
    assert_eq!(
        net("foo,bar.com", false),
        Some(to_bytes(b"\x07foo,bar\x03com"))
    );
    assert_eq!(
        net("_ipp._tcp.local.foo printer (bar)", false),
        Some(to_bytes(b"\x04_ipp\x04_tcp\x05local\x11foo printer (bar)"))
    );
}

#[test]
fn network_to_dotted_name_advances_reader() {
    let mut reader: &[u8] = b"\x03com";
    assert_eq!(
        network_to_dotted_name_from(&mut reader, false),
        Some(b"com".to_vec())
    );
    assert_eq!(reader.len(), 0);
    let mut reader: &[u8] = b"\x03com\0ZZZ";
    assert_eq!(
        network_to_dotted_name_from(&mut reader, false),
        Some(b"com".to_vec())
    );
    assert_eq!(reader.len(), 3);
}

fn dotted(name: &[u8]) -> Option<Vec<u8>> {
    network_to_dotted_name(name, false)
}

fn complete(name: &[u8]) -> Option<Vec<u8>> {
    network_to_dotted_name(name, true)
}

#[test]
fn network_to_dotted_name_should_handle_simple_names() {
    assert_eq!(dotted(b"\x03foo"), Some(b"foo".to_vec()));
    assert_eq!(dotted(b"\x03foo\x03bar"), Some(b"foo.bar".to_vec()));
    assert_eq!(
        dotted(b"\x03foo\x03bar\x02uk"),
        Some(b"foo.bar.uk".to_vec())
    );
    assert_eq!(
        dotted(b"\x03foo\x03bar\x02uk\0"),
        Some(b"foo.bar.uk".to_vec())
    );
}

#[test]
fn network_to_dotted_name_should_handle_empty() {
    assert_eq!(dotted(b""), Some(vec![]));
    assert_eq!(dotted(b"\0"), Some(vec![]));
}

#[test]
fn network_to_dotted_name_should_reject_empty_incomplete() {
    assert_eq!(dotted(b""), Some(vec![]));
    assert_eq!(complete(b""), None);
}

#[test]
fn network_to_dotted_name_complete() {
    assert_eq!(dotted(b"\x03foo\x04test\0"), Some(b"foo.test".to_vec()));
    assert_eq!(complete(b"\x03foo\x04test\0"), Some(b"foo.test".to_vec()));
}

#[test]
fn network_to_dotted_name_not_complete() {
    assert_eq!(dotted(b"\x03boo\x04test"), Some(b"boo.test".to_vec()));
    assert_eq!(complete(b"\x03boo\x04test"), None);
}

#[test]
fn network_to_dotted_name_should_reject_empty_when_requiring_complete() {
    assert_eq!(dotted(b""), Some(vec![]));
    assert_eq!(complete(b""), None);
    assert_eq!(complete(b"\0"), Some(vec![]));
}

#[test]
fn network_to_dotted_name_should_reject_compression() {
    // CreateNamePointer(152).
    assert_eq!(dotted(&[0xc0, 152]), None);
    assert_eq!(dotted(b"\x05hello\xc0\x98"), None);
}

#[test]
fn network_to_dotted_name_should_handle_excess_input() {
    assert_eq!(
        dotted(b"\x04cool\x04name\x04test\0blargh!"),
        Some(b"cool.name.test".to_vec())
    );
    assert_eq!(dotted(b"\x02hi\0goodbye"), Some(b"hi".to_vec()));
}

#[test]
fn network_to_dotted_name_should_reject_truncated_names() {
    assert_eq!(dotted(b"\x07cheese"), None);
    assert_eq!(dotted(b"\x06cheesy\x05test"), None);
}

/// A label of `len` octets, after its length byte.
fn label(len: usize) -> Vec<u8> {
    let mut l = vec![u8::try_from(len).expect("a label length fits a byte")];
    l.resize(len + 1, b'a');
    l
}

#[test]
fn network_to_dotted_name_label_limits() {
    let label_of =
        |n: usize| [vec![u8::try_from(MAX_LABEL_LENGTH).unwrap()], vec![b'a'; n]].concat();
    assert!(dotted(&label(MAX_LABEL_LENGTH)).is_some());
    assert!(dotted(&[b"\x03foo".as_slice(), &label(MAX_LABEL_LENGTH)].concat()).is_some());
    assert!(dotted(&label_of(MAX_LABEL_LENGTH + 1)).is_none());
    assert!(dotted(&[b"\x03foo".as_slice(), &label_of(MAX_LABEL_LENGTH + 1)].concat()).is_none());
}

#[test]
fn network_to_dotted_name_should_reject_char_min_labels() {
    let mut name = vec![0x80];
    name.resize(1 + 0x80, b'a');
    assert_eq!(dotted(&name), None);
}

/// The cases' loop: labels of up to 63 octets, each bounded by `room` less the bytes before it, until `total`.
fn long_name(total: usize, room: usize) -> Vec<u8> {
    let mut name = Vec::new();
    let mut i = 0;
    while i < total {
        name.extend_from_slice(&label((room - i).min(MAX_LABEL_LENGTH)));
        i += MAX_LABEL_LENGTH + 1;
    }
    name
}

#[test]
fn network_to_dotted_name_name_limits() {
    let name = long_name(MAX_NAME_LENGTH, MAX_NAME_LENGTH - 1);
    assert_eq!(name.len(), MAX_NAME_LENGTH);
    assert!(dotted(&name).is_some());
    let name = long_name(MAX_NAME_LENGTH + 1, MAX_NAME_LENGTH);
    assert_eq!(name.len(), MAX_NAME_LENGTH + 1);
    assert!(dotted(&name).is_none());
    let name = to_bytes(&long_name(MAX_NAME_LENGTH, MAX_NAME_LENGTH - 1));
    assert_eq!(name.len(), MAX_NAME_LENGTH + 1);
    assert!(dotted(&name).is_some());
    let name = to_bytes(&long_name(MAX_NAME_LENGTH + 1, MAX_NAME_LENGTH));
    assert_eq!(name.len(), MAX_NAME_LENGTH + 2);
    assert!(dotted(&name).is_none());
}

#[test]
fn valid_dns_names() {
    for good in [
        "www.noodles.blorg",
        "1www.noodles.blorg",
        "www.2noodles.blorg",
        "www.n--oodles.blorg",
        "www.noodl_es.blorg",
        "www.no-_odles.blorg",
        "www_.noodles.blorg",
        "www.noodles.blorg.",
        "_privet._tcp.local",
        "%20%20noodles.blorg",
        "noo dles.blorg ",
        "noo dles_ipp._tcp.local",
        "www.nood(les).blorg",
        "noo dl(es)._tcp.local",
    ] {
        assert!(is_valid_dns_name(good.as_bytes()), "{good}");
        assert!(is_valid_dns_record_name(good.as_bytes()), "{good}");
    }
}

#[test]
fn empty_and_empty_label_not_valid() {
    for bad in ["", "www..test", ".foo.test"] {
        assert!(!is_valid_dns_name(bad.as_bytes()), "{bad}");
        assert!(!is_valid_dns_record_name(bad.as_bytes()), "{bad}");
    }
}

#[test]
fn label_and_name_lengths_in_validity() {
    let long_label_dot = format!("{LABEL_63}.");
    for good in [
        LABEL_63,
        long_label_dot.as_str(),
        &long_abc("abc"),
        &long_abc("abc."),
    ] {
        assert!(is_valid_dns_name(good.as_bytes()), "{good}");
        assert!(is_valid_dns_record_name(good.as_bytes()), "{good}");
    }
    assert!(!is_valid_dns_name(LABEL_64.as_bytes()));
    let z64 = format!("{LABEL_63}4");
    let z64_dot = format!("{z64}.");
    assert!(!is_valid_dns_name(z64_dot.as_bytes()));
    assert!(!is_valid_dns_record_name(z64.as_bytes()));
    assert!(!is_valid_dns_record_name(z64_dot.as_bytes()));
    for bad in [long_abc("abcd"), long_abc("abcd.")] {
        assert!(!is_valid_dns_name(bad.as_bytes()), "{bad}");
        assert!(!is_valid_dns_record_name(bad.as_bytes()), "{bad}");
    }
}

#[test]
fn localhost_and_ip_addresses_not_valid_record_names() {
    for name in [
        "localhost",
        "1.2.3.4",
        "[2001:4860:4860::8888]",
        "2001:4860:4860::8888",
    ] {
        assert!(is_valid_dns_name(name.as_bytes()), "{name}");
        assert!(!is_valid_dns_record_name(name.as_bytes()), "{name}");
    }
}

#[test]
fn canonicalize_names() {
    for (name, canonical) in [
        ("GOOGLE.test", "google.test"),
        ("g{oo}gle.test", "g{oo}gle.test"),
        ("G{OO}GLE.test", "g{oo}gle.test"),
        ("g\u{FC}gle.test", "xn--ggle-0ra.test"),
        ("G\u{fc}GLE.test", "xn--ggle-0ra.test"),
    ] {
        assert_eq!(
            url_canonicalize_name_if_able(name.as_bytes()),
            canonical.as_bytes(),
            "{name}"
        );
    }
}

#[test]
fn ignore_uncanonicalizeable_names() {
    for name in [
        &b""[..],
        b"g<oo>gle.test",
        b"G<OO>GLE.test",
        b"g\xfcgle.test",
        b"G\xfcGLE.test",
        b"google\n.test",
        b"GOOGLE\n.test",
    ] {
        assert_eq!(url_canonicalize_name_if_able(name), name, "{name:?}");
    }
}

#[test]
fn read_u8_length_prefixed_case() {
    let array = [b'b', b'4', 3, b'a', b'b', b'c', b'd'];
    let mut reader = &array[2..];
    assert_eq!(read_u8_length_prefixed(&mut reader), Some(&array[3..6]));
    assert_eq!(reader.len(), 1);
}

#[test]
fn read_u16_length_prefixed_case() {
    let array = [b'b', b'4', 0, 3, b'a', b'b', b'c', b'd'];
    let mut reader = &array[2..];
    assert_eq!(read_u16_length_prefixed(&mut reader), Some(&array[4..7]));
    assert_eq!(reader.len(), 1);
}

//! quiche/quic/core/quic_tag_test.cc at ac027f30, case for case.

use super::quic_tag::{
    QuicTag, QuicTagVector, make_quic_tag, parse_quic_tag, parse_quic_tag_vector,
    quic_tag_to_string,
};

// crypto_protocol.h's kSCFG, kServerNonceTag and kCertificateTag.
const SCFG: QuicTag = make_quic_tag(b'S', b'C', b'F', b'G');
const SERVER_NONCE_TAG: QuicTag = make_quic_tag(b'S', b'N', b'O', 0);
const CERTIFICATE_TAG: QuicTag = make_quic_tag(b'C', b'R', b'T', 0xff);

#[test]
fn tag_to_string() {
    assert_eq!("SCFG", quic_tag_to_string(SCFG));
    assert_eq!("SNO ", quic_tag_to_string(SERVER_NONCE_TAG));
    assert_eq!("CRT ", quic_tag_to_string(CERTIFICATE_TAG));
    assert_eq!(
        "CHLO",
        quic_tag_to_string(make_quic_tag(b'C', b'H', b'L', b'O'))
    );
    // A tag with a non-printing character prints as hex.
    assert_eq!(
        "43484c1f",
        quic_tag_to_string(make_quic_tag(b'C', b'H', b'L', 0x1f))
    );
}

#[test]
fn make_quic_tag_bytes() {
    let tag = make_quic_tag(b'A', b'B', b'C', b'D');
    assert_eq!(*b"ABCD", tag.to_le_bytes());
}

#[test]
fn parse_quic_tag_cases() {
    let tag_abcd = make_quic_tag(b'A', b'B', b'C', b'D');
    assert_eq!(parse_quic_tag(b"ABCD"), tag_abcd);
    assert_eq!(parse_quic_tag(b" ABCD "), tag_abcd);
    assert_eq!(parse_quic_tag(b"ABCDE"), tag_abcd);
    assert_eq!(parse_quic_tag(b"ABCDEFGH"), tag_abcd);
    let tag_efgh = make_quic_tag(b'E', b'F', b'G', b'H');
    assert_eq!(parse_quic_tag(b"EFGH"), tag_efgh);
    let tag_ijk = make_quic_tag(b'I', b'J', b'K', 0);
    assert_eq!(parse_quic_tag(b"IJK"), tag_ijk);
    let tag_l = make_quic_tag(b'L', 0, 0, 0);
    assert_eq!(parse_quic_tag(b"L"), tag_l);
    assert_eq!(parse_quic_tag(b" L"), tag_l);
    assert_eq!(parse_quic_tag(b"L "), tag_l);
    let tag_hex = make_quic_tag(b'M', b'N', b'O', 255);
    assert_eq!(parse_quic_tag(b"4d4e4fff"), tag_hex);
    assert_eq!(parse_quic_tag(b"4D4E4FFF"), tag_hex);
    let tag_with_numbers = make_quic_tag(b'P', b'Q', b'1', b'2');
    assert_eq!(parse_quic_tag(b"PQ12"), tag_with_numbers);
    let tag_with_custom_chars = make_quic_tag(b'r', b'$', b'_', b'7');
    assert_eq!(parse_quic_tag(b"r$_7"), tag_with_custom_chars);
    let tag_zero: QuicTag = 0;
    assert_eq!(parse_quic_tag(b""), tag_zero);
    assert_eq!(parse_quic_tag(b" "), tag_zero);
    let mut tag_vector = QuicTagVector::new();
    assert_eq!(parse_quic_tag_vector(b""), tag_vector);
    assert_eq!(parse_quic_tag_vector(b" "), tag_vector);
    tag_vector.push(tag_abcd);
    assert_eq!(parse_quic_tag_vector(b"ABCD"), tag_vector);
    tag_vector.push(tag_efgh);
    assert_eq!(parse_quic_tag_vector(b"ABCD,EFGH"), tag_vector);
    tag_vector.push(tag_ijk);
    assert_eq!(parse_quic_tag_vector(b"ABCD,EFGH,IJK"), tag_vector);
    tag_vector.push(tag_l);
    assert_eq!(parse_quic_tag_vector(b"ABCD,EFGH,IJK,L"), tag_vector);
    tag_vector.push(tag_hex);
    assert_eq!(
        parse_quic_tag_vector(b"ABCD,EFGH,IJK,L,4d4e4fff"),
        tag_vector
    );
    tag_vector.push(tag_with_numbers);
    assert_eq!(
        parse_quic_tag_vector(b"ABCD,EFGH,IJK,L,4d4e4fff,PQ12"),
        tag_vector
    );
    tag_vector.push(tag_with_custom_chars);
    assert_eq!(
        parse_quic_tag_vector(b"ABCD,EFGH,IJK,L,4d4e4fff,PQ12,r$_7"),
        tag_vector
    );
    tag_vector.push(tag_zero);
    assert_eq!(
        parse_quic_tag_vector(b"ABCD,EFGH,IJK,L,4d4e4fff,PQ12,r$_7,"),
        tag_vector
    );
}

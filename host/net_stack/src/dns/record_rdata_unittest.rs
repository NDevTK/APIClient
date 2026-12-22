//! net/dns/record_rdata_unittest.cc at 159.0.8154.112, case for case. Each RDATA is read alone, its parser over
//! just those octets.

use super::dns_response::DnsRecordParser;
use super::record_rdata::{
    ARecordRdata, AaaaRecordRdata, CnameRecordRdata, NsecRecordRdata, PtrRecordRdata, RecordRdata,
    SrvRecordRdata, TxtRecordRdata,
};

const WWW_GOOGLE_COM: &[u8] = b"\x03www\x06google\x03com\x00";

#[test]
fn parse_srv_record() {
    let record: &[u8] = &[
        0x00, 0x01, 0x00, 0x02, 0x00, 0x50, 0x03, b'w', b'w', b'w', 0x06, b'g', b'o', b'o', b'g',
        b'l', b'e', 0x03, b'c', b'o', b'm', 0x00, 0x01, 0x01, 0x01, 0x02, 0x01, 0x03, 0x04, b'w',
        b'w', b'w', b'2', 0xc0, 0x0a, // A pointer to "google.com".
    ];
    let parser = DnsRecordParser::new(record, 0, 0);
    let (record1_span, record2_span) = record.split_at(22);
    let record1_obj = SrvRecordRdata::create(record1_span, &parser).expect("parses");
    assert_eq!(record1_obj.priority(), 1);
    assert_eq!(record1_obj.weight(), 2);
    assert_eq!(record1_obj.port(), 80);
    assert_eq!(record1_obj.target(), b"www.google.com");

    let record2_obj = SrvRecordRdata::create(record2_span, &parser).expect("parses");
    assert_eq!(record2_obj.priority(), 257);
    assert_eq!(record2_obj.weight(), 258);
    assert_eq!(record2_obj.port(), 259);
    assert_eq!(record2_obj.target(), b"www2.google.com");

    assert!(record1_obj.is_equal(&record1_obj));
    assert!(!record1_obj.is_equal(&record2_obj));
}

#[test]
fn parse_a_record() {
    let record = [0x7F, 0x00, 0x00, 0x01];
    let parser = DnsRecordParser::new(&record, 0, 0);
    let record_obj = ARecordRdata::create(&record, &parser).expect("parses");
    assert_eq!(record_obj.address().to_string(), "127.0.0.1");
    assert!(record_obj.is_equal(&record_obj));
}

#[test]
fn parse_aaaa_record() {
    let record = [
        0x12, 0x34, 0x56, 0x78, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x09,
    ];
    let parser = DnsRecordParser::new(&record, 0, 0);
    let record_obj = AaaaRecordRdata::create(&record, &parser).expect("parses");
    assert_eq!(record_obj.address().to_string(), "1234:5678::9");
    assert!(record_obj.is_equal(&record_obj));
}

#[test]
fn parse_cname_record() {
    let parser = DnsRecordParser::new(WWW_GOOGLE_COM, 0, 0);
    let record_obj = CnameRecordRdata::create(WWW_GOOGLE_COM, &parser).expect("parses");
    assert_eq!(record_obj.cname(), b"www.google.com");
    assert!(record_obj.is_equal(&record_obj));
}

#[test]
fn parse_ptr_record() {
    let parser = DnsRecordParser::new(WWW_GOOGLE_COM, 0, 0);
    let record_obj = PtrRecordRdata::create(WWW_GOOGLE_COM, &parser).expect("parses");
    assert_eq!(record_obj.ptrdomain(), b"www.google.com");
    assert!(record_obj.is_equal(&record_obj));
}

#[test]
fn parse_txt_record() {
    let record = b"\x03www\x06google\x03com";
    let parser = DnsRecordParser::new(record, 0, 0);
    let record_obj = TxtRecordRdata::create(record, &parser).expect("parses");
    assert_eq!(
        record_obj.texts(),
        [b"www".to_vec(), b"google".to_vec(), b"com".to_vec()]
    );
    assert!(record_obj.is_equal(&record_obj));
}

/// A parser over an empty packet will do: TXT reads no name.
#[test]
fn empty_txt_record_is_invalid() {
    let parser = DnsRecordParser::new(&[], 0, 0);
    assert!(TxtRecordRdata::create(&[], &parser).is_none());
}

#[test]
fn parse_nsec_record() {
    let mut record = WWW_GOOGLE_COM.to_vec();
    record.extend_from_slice(&[0x00, 0x02, 0x40, 0x01]);
    let parser = DnsRecordParser::new(&record, 0, 0);
    let record_obj = NsecRecordRdata::create(&record, &parser).expect("parses");
    assert_eq!(record_obj.bitmap_length(), 16);
    assert!(!record_obj.get_bit(0));
    assert!(record_obj.get_bit(1));
    for i in 2..15 {
        assert!(!record_obj.get_bit(i), "{i}");
    }
    assert!(record_obj.get_bit(15));
    assert!(record_obj.is_equal(&record_obj));
}

/// A bitmap of no octets.
#[test]
fn create_nsec_record_with_empty_bitmap_returns_null() {
    let mut record = WWW_GOOGLE_COM.to_vec();
    record.extend_from_slice(&[0x00, 0x00]);
    let parser = DnsRecordParser::new(&record, 0, 0);
    assert!(NsecRecordRdata::create(&record, &parser).is_none());
}

/// A bitmap of 33 octets, past the 32 of RFC 3845 §2.1.2 The List of Type Bit Map(s) Field.
#[test]
fn create_nsec_record_with_oversized_bitmap_returns_null() {
    let mut record = WWW_GOOGLE_COM.to_vec();
    record.extend_from_slice(&[0x00, 0x21]);
    record.extend_from_slice(&[0; 33]);
    let parser = DnsRecordParser::new(&record, 0, 0);
    assert!(NsecRecordRdata::create(&record, &parser).is_none());
}

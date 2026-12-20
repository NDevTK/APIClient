//! net/dns/https_record_rdata_fuzzer.cc's checks over HttpsRecordRdata::Parse, the reader of an HTTPS record's
//! RDATA, which feeds ECH configs and the h3 upgrade. The input is a big-endian two-byte length, that many octets
//! of RDATA (fewer if the input ends), then a second RDATA; Chrome's FuzzedDataProvider split is not ported, as
//! the split is the harness's and not the parser's.
//!
//! Nothing panics. Parsing is deterministic; equality is reflexive and symmetric; a ServiceMode record has a
//! priority above 0, no mandatory key naming mandatory, and hints of their own family.

#![no_main]

use apiclient_net_stack::dns::https_record_rdata::HttpsRecordRdata;
use apiclient_net_stack::dns::public::dns_protocol;
use apiclient_net_stack::dns::record_rdata::RecordRdata;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((length, rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let (data1, data2) = rest.split_at(usize::from(u16::from_be_bytes(*length)).min(rest.len()));
    let parsed = HttpsRecordRdata::parse(data1);
    let parsed2 = HttpsRecordRdata::parse(data1);
    let parsed3 = HttpsRecordRdata::parse(data2);
    assert_eq!(parsed.is_some(), parsed2.is_some());
    let (Some(parsed), Some(parsed2)) = (parsed, parsed2) else {
        return;
    };
    assert!(parsed.is_equal(&parsed));
    assert!(parsed.is_equal(&parsed2));
    assert!(parsed2.is_equal(&parsed));
    if let Some(parsed3) = parsed3 {
        assert_eq!(parsed.is_equal(&parsed3), parsed3.is_equal(&parsed));
    }
    assert_eq!(parsed.type_(), dns_protocol::TYPE_HTTPS);
    if parsed.is_alias() {
        let _ = parsed.as_alias_form().alias_name();
        return;
    }
    let service = parsed.as_service_form();
    assert!(service.priority() > 0);
    let _ = (
        service.service_name(),
        service.alpn_ids(),
        service.default_alpn(),
        service.port(),
        service.ech_config(),
        service.trust_anchor_ids(),
        service.is_compatible(),
    );
    assert!(
        !service
            .mandatory_keys()
            .contains(&dns_protocol::HTTPS_SERVICE_PARAM_KEY_MANDATORY)
    );
    assert!(service.ipv4_hint().iter().all(|address| address.is_ipv4()));
    assert!(service.ipv6_hint().iter().all(|address| address.is_ipv6()));
});

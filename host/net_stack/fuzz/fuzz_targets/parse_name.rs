//! BoringSSL pki/parse_name.rs over server bytes: the input as a Name TLV and as a Name's contents, each
//! attribute value through every string conversion, and the whole Name in RFC 2253 form. A parsed Name has no
//! empty RDN, and its RFC 2253 string, when there is one, is printable ASCII.

#![no_main]

use apiclient_net_stack::pki::parse_name::{
    PrintableStringHandling, RdnSequence, convert_to_rfc2253, parse_name, parse_name_value,
};

use libfuzzer_sys::fuzz_target;

fn check(name: &RdnSequence<'_>) {
    for rdn in name {
        assert!(!rdn.is_empty());
        for atv in rdn {
            let unsafe_value = atv.value_as_string_unsafe();
            let _ = atv.value_as_string();
            let hack = atv.value_as_string_with_unsafe_options(PrintableStringHandling::AsUtf8Hack);
            if let Some(hack) = hack {
                assert!(unsafe_value.is_some() || atv.value_as_string().is_some());
                assert!(!hack.is_empty() || atv.value.is_empty());
            }
            if let Some(s) = atv.as_rfc2253_string() {
                assert!(s.contains('='));
            }
        }
    }
    if let Some(s) = convert_to_rfc2253(name) {
        assert!(s.bytes().all(|b| (32..=126).contains(&b)), "{s:?}");
    }
}

fuzz_target!(|input: &[u8]| {
    if let Some(name) = parse_name(input) {
        check(&name);
    }
    if let Some(name) = parse_name_value(input) {
        check(&name);
    }
});

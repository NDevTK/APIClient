//! res_ninit against glibc's own: each row of testdata/res_ninit_glibc.jsonl is a case
//! testing/resolv_conf_oracle ran through glibc's res_ninit, with what glibc set. The oracle's only
//! interface is lo, index 1.

use super::res_state::{Nameserver, ResInitInput, ResNinit, ResState, ResolvConf, res_ninit};
use crate::base::json::json_reader::{JSON_PARSE_RFC, read_dict};
use crate::base::values::DictValue;
use crate::test::ct_test_util::hex_decode;

const TABLE: &str = include_str!("testdata/res_ninit_glibc.jsonl");

fn if_nametoindex(name: &[u8]) -> u32 {
    if name == b"lo" { 1 } else { 0 }
}

fn optional_hex(row: &DictValue, key: &str) -> Option<Vec<u8>> {
    let value = row.find(key).expect("the oracle writes every key");
    if value.is_none() {
        None
    } else {
        Some(hex_decode(value.get_string()))
    }
}

fn expected_state(expect: &DictValue) -> ResState {
    let int = |key| expect.find_int(key).expect("an integer field");
    let nameservers = expect
        .find_list("nameservers")
        .expect("a nameserver list")
        .iter()
        .map(|nameserver| {
            let nameserver = nameserver.get_dict();
            let port = u16::try_from(nameserver.find_int("port").expect("a port")).expect("a port");
            if let Some(v4) = nameserver.find_string("v4") {
                Nameserver::V4 {
                    address: hex_decode(v4).try_into().expect("four bytes"),
                    port,
                }
            } else {
                Nameserver::V6 {
                    address: hex_decode(nameserver.find_string("v6").expect("an address"))
                        .try_into()
                        .expect("sixteen bytes"),
                    port,
                    scope_id: u32::from_str_radix(
                        nameserver.find_string("scope_id").expect("a scope"),
                        16,
                    )
                    .expect("a hexadecimal scope"),
                }
            }
        })
        .collect();
    ResState {
        options: u64::try_from(int("options")).expect("non-negative options"),
        nameservers,
        dnsrch: expect
            .find_list("dnsrch")
            .expect("a search list")
            .iter()
            .map(|name| hex_decode(name.get_string()))
            .collect(),
        ndots: u8::try_from(int("ndots")).expect("a four-bit ndots"),
        retrans: int("retrans"),
        retry: int("retry"),
    }
}

#[test]
fn table_is_glibc_2_39() {
    let header = read_dict(
        TABLE.lines().next().expect("a header").as_bytes(),
        JSON_PARSE_RFC,
        4,
    )
    .expect("a JSON header");
    assert_eq!(header.find_string("glibc"), Some("2.39"));
}

#[test]
fn matches_glibc_res_ninit() {
    let mut rows = 0;
    let mut mismatches = Vec::new();
    for line in TABLE.lines().skip(1) {
        let row = read_dict(line.as_bytes(), JSON_PARSE_RFC, 8).expect("a JSON row");
        let name = row.find_string("name").expect("a name");
        let contents;
        let resolv_conf = match row.find_string("resolv_conf").expect("a file") {
            "missing" | "dangling_link" | "link_loop" | "through_file" | "no_permission" => {
                ResolvConf::OpenFailed
            }
            "read_failed" => ResolvConf::ReadFailed,
            hex => {
                contents = hex_decode(hex);
                ResolvConf::Contents(&contents)
            }
        };
        let hostname = hex_decode(row.find_string("hostname").expect("a host name"));
        let localdomain = optional_hex(&row, "localdomain");
        let res_options = optional_hex(&row, "res_options");
        let input = ResInitInput {
            resolv_conf,
            localdomain: localdomain.as_deref(),
            res_options: res_options.as_deref(),
            hostname: &hostname,
            if_nametoindex: &if_nametoindex,
        };
        let expect = row.find("expect").expect("an outcome");
        let expected = if expect.is_none() {
            ResNinit::Failed
        } else if expect.get_if_string() == Some("never_returns") {
            ResNinit::NeverReturns
        } else {
            ResNinit::Initialized(expected_state(expect.get_dict()))
        };
        let actual = res_ninit(&input);
        if actual != expected {
            mismatches.push(format!("{name}: expected {expected:?}, got {actual:?}"));
        }
        rows += 1;
    }
    assert_eq!(rows, 380);
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

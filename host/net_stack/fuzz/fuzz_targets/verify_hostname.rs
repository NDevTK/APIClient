//! net/cert/x509_certificate.cc's X509Certificate::VerifyHostname over server bytes: the input's first byte is
//! the reference hostname's length, and the rest is the presented names, split at `\n`, a name starting with
//! `@` being an iPAddress and any other a dNSName. A host of at most 255 bytes never holds a label long
//! enough to reach url_idna.rs's dfail!. The verdict is independent of the names' order, and adding names
//! never withdraws a match.

#![no_main]

use apiclient_net_stack::cert::x509_certificate::X509Certificate;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let Some((&hostname_len, rest)) = input.split_first() else {
        return;
    };
    let (hostname, names) = rest.split_at(usize::from(hostname_len).min(rest.len()));
    if hostname.is_empty() {
        return;
    }
    let (mut dns_names, mut ip_addrs): (Vec<&[u8]>, Vec<&[u8]>) = (Vec::new(), Vec::new());
    if !names.is_empty() {
        for name in names.split(|&b| b == b'\n') {
            match name.strip_prefix(b"@") {
                Some(addr) => ip_addrs.push(addr),
                None => dns_names.push(name),
            }
        }
    }
    let verdict = X509Certificate::verify_hostname(hostname, &dns_names, &ip_addrs);
    let (mut reversed_dns, mut reversed_ip) = (dns_names.clone(), ip_addrs.clone());
    reversed_dns.reverse();
    reversed_ip.reverse();
    assert_eq!(
        verdict,
        X509Certificate::verify_hostname(hostname, &reversed_dns, &reversed_ip)
    );
    let (head_dns, head_ip) = (
        &dns_names[..dns_names.len() / 2],
        &ip_addrs[..ip_addrs.len() / 2],
    );
    assert!(verdict || !X509Certificate::verify_hostname(hostname, head_dns, head_ip));
});

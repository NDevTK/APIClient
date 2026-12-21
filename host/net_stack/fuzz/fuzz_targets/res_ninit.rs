//! res_ninit, this crate's reproduction of glibc's resolv.conf reader. The input is three two-byte lengths, for
//! the host name, LOCALDOMAIN and RES_OPTIONS (0xffff where the variable is unset), those values, then the file;
//! an input too short for its lengths reads as a file that could not be opened with no host name.
//!
//! Nothing panics. An initialized state holds one to MAXNS nameservers on port 53, at most MAXDNSRCH search names
//! that fit dnsrch's 256-byte buffer, and ndots, retrans and retry within their caps, with RES_INIT and
//! RES_DEFAULT's bits set.

#![no_main]

use apiclient_net_stack::dns::public::res_state::{
    MAXDNSRCH, MAXNS, NAMESERVER_PORT, Nameserver, RES_DEFAULT, RES_INIT, ResInitInput, ResNinit,
    ResolvConf, res_ninit,
};

use libfuzzer_sys::fuzz_target;

fn if_nametoindex(name: &[u8]) -> u32 {
    if name == b"lo" { 1 } else { 0 }
}

/// The next field of `rest`: a length in its first two bytes, then that many bytes; None for 0xffff.
fn field<'a>(rest: &mut &'a [u8], length: u16) -> Option<Option<&'a [u8]>> {
    if length == 0xffff {
        return Some(None);
    }
    let length = usize::from(length);
    if rest.len() < length {
        return None;
    }
    let (value, tail) = rest.split_at(length);
    *rest = tail;
    Some(Some(value))
}

/// The host name, LOCALDOMAIN and RES_OPTIONS where set, and the file.
type Fields<'a> = (&'a [u8], Option<&'a [u8]>, Option<&'a [u8]>, &'a [u8]);

fn split(data: &[u8]) -> Option<Fields<'_>> {
    let (lengths, mut rest) = data.split_at_checked(6)?;
    let length = |i: usize| u16::from_be_bytes([lengths[2 * i], lengths[2 * i + 1]]);
    let hostname = field(&mut rest, length(0))?.unwrap_or_default();
    let localdomain = field(&mut rest, length(1))?;
    let res_options = field(&mut rest, length(2))?;
    Some((hostname, localdomain, res_options, rest))
}

fuzz_target!(|data: &[u8]| {
    let (hostname, localdomain, res_options, resolv_conf) = match split(data) {
        Some((hostname, localdomain, res_options, file)) => (
            hostname,
            localdomain,
            res_options,
            ResolvConf::Contents(file),
        ),
        None => (&[][..], None, None, ResolvConf::OpenFailed),
    };
    let input = ResInitInput {
        resolv_conf,
        localdomain,
        res_options,
        hostname,
        if_nametoindex: &if_nametoindex,
    };
    let ResNinit::Initialized(state) = res_ninit(&input) else {
        return;
    };
    assert!((1..=MAXNS).contains(&state.nameservers.len()));
    for nameserver in &state.nameservers {
        let (Nameserver::V4 { port, .. } | Nameserver::V6 { port, .. }) = nameserver;
        assert_eq!(*port, NAMESERVER_PORT);
    }
    assert!(state.dnsrch.len() <= MAXDNSRCH);
    assert!(
        state
            .dnsrch
            .iter()
            .map(|name| name.len() + 1)
            .sum::<usize>()
            <= 256
    );
    assert!(state.ndots <= 15);
    assert!(state.retrans <= 30);
    assert!(state.retry <= 5);
    assert_eq!(
        state.options & (RES_INIT | RES_DEFAULT),
        RES_INIT | RES_DEFAULT
    );
});

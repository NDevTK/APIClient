//! The resolver state Chrome on Linux reads from glibc's res_ninit (net/dns/public/scoped_res_state.cc), built
//! by this crate's own reader of resolv.conf rather than by glibc.
//!
//! What it reproduces is glibc 2.39's res_ninit, from resolv.conf(5) (man-pages 6.20) and glibc's observed
//! behaviour: every expectation in res_state_unittest.rs was read from glibc 2.39 (Ubuntu 2.39-0ubuntu8.12,
//! x86_64) by testing/resolv_conf_oracle. Only the fields Chrome's ConvertResStateToDnsConfig and
//! GetNameservers read are kept. Reading the file, the environment, the host name and the interface table is
//! the caller's: this crate does no I/O.

use crate::quiche::common::quiche_ip_address::inet_pton6;

/// MAXNS: the most nameservers kept.
pub const MAXNS: usize = 3;
/// MAXDNSRCH: the most search domains the legacy dnsrch array holds.
pub const MAXDNSRCH: usize = 6;
/// The size of the buffer dnsrch's names are copied into (defdname), each with its terminating NUL.
const DNSRCH_BUFFER_SIZE: usize = 256;
/// NAMESERVER_PORT.
pub const NAMESERVER_PORT: u16 = 53;
/// RES_TIMEOUT, retrans's default, and RES_MAXRETRANS, its cap.
const RES_TIMEOUT: i32 = 5;
const RES_MAXRETRANS: i32 = 30;
/// RES_DFLRETRY, retry's default, and RES_MAXRETRY, its cap.
const RES_DFLRETRY: i32 = 2;
const RES_MAXRETRY: i32 = 5;
/// RES_MAXNDOTS: the largest ndots its four-bit field holds.
const RES_MAXNDOTS: i32 = 15;

pub const RES_INIT: u64 = 0x0000_0001;
pub const RES_USEVC: u64 = 0x0000_0008;
pub const RES_IGNTC: u64 = 0x0000_0020;
pub const RES_RECURSE: u64 = 0x0000_0040;
pub const RES_DEFNAMES: u64 = 0x0000_0080;
pub const RES_DNSRCH: u64 = 0x0000_0200;
pub const RES_ROTATE: u64 = 0x0000_4000;
pub const RES_USE_EDNS0: u64 = 0x0010_0000;
pub const RES_SNGLKUP: u64 = 0x0020_0000;
pub const RES_SNGLKUPREOP: u64 = 0x0040_0000;
pub const RES_USE_DNSSEC: u64 = 0x0080_0000;
pub const RES_NOTLDQUERY: u64 = 0x0100_0000;
pub const RES_NORELOAD: u64 = 0x0200_0000;
pub const RES_TRUSTAD: u64 = 0x0400_0000;
pub const RES_NOAAAA: u64 = 0x0800_0000;
/// RES_DEFAULT.
pub const RES_DEFAULT: u64 = RES_RECURSE | RES_DEFNAMES | RES_DNSRCH;

/// The options a resolv.conf `options` line or RES_OPTIONS sets, each matched as a prefix of the option's
/// word, the first match winning; so single-request-reopen precedes single-request. No option clears a bit,
/// and debug and inet6 set none in this glibc.
const OPTIONS: [(&[u8], u64); 10] = [
    (b"rotate", RES_ROTATE),
    (b"edns0", RES_USE_EDNS0),
    (b"single-request-reopen", RES_SNGLKUPREOP),
    (b"single-request", RES_SNGLKUP),
    (b"no_tld_query", RES_NOTLDQUERY),
    (b"no-tld-query", RES_NOTLDQUERY),
    (b"no-reload", RES_NORELOAD),
    (b"use-vc", RES_USEVC),
    (b"trust-ad", RES_TRUSTAD),
    (b"no-aaaa", RES_NOAAAA),
];

/// What reading /etc/resolv.conf gave. A file that could not be opened, for any reason the oracle measured
/// (missing, a dangling or looping link, a path through a file, no permission), configures the defaults; one
/// opened whose read then failed (a directory) fails res_ninit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvConf<'a> {
    Contents(&'a [u8]),
    OpenFailed,
    ReadFailed,
}

/// What res_ninit does: initializes the state, fails (returning -1), or never returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResNinit {
    Initialized(ResState),
    Failed,
    NeverReturns,
}

/// res_ninit's inputs besides the file.
pub struct ResInitInput<'a> {
    pub resolv_conf: ResolvConf<'a>,
    /// The LOCALDOMAIN environment variable, which replaces the file's search list where set.
    pub localdomain: Option<&'a [u8]>,
    /// The RES_OPTIONS environment variable, applied after the file's options.
    pub res_options: Option<&'a [u8]>,
    /// gethostname's answer, whose part after its first dot is the search list where nothing else sets one.
    pub hostname: &'a [u8],
    /// if_nametoindex: an interface's index, or 0 where no interface has the name.
    pub if_nametoindex: &'a dyn Fn(&[u8]) -> u32,
}

/// One nameserver, as the sockaddr res_ninit stores for it: an IPv4 one in nsaddr_list, an IPv6 one in
/// _u._ext.nsaddrs at the same index. The port is in host order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nameserver {
    V4 {
        address: [u8; 4],
        port: u16,
    },
    V6 {
        address: [u8; 16],
        port: u16,
        scope_id: u32,
    },
}

/// struct __res_state's fields Chrome reads. `nameservers` holds nscount entries, 1 to MAXNS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResState {
    pub options: u64,
    pub nameservers: Vec<Nameserver>,
    /// dnsrch, up to its terminating null.
    pub dnsrch: Vec<Vec<u8>>,
    pub ndots: u8,
    pub retrans: i32,
    pub retry: i32,
}

fn is_blank(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

fn skip_blanks(text: &[u8]) -> &[u8] {
    let begin = text
        .iter()
        .position(|&c| !is_blank(c))
        .unwrap_or(text.len());
    &text[begin..]
}

/// The text up to its first NUL, as C reads it.
fn c_string(text: &[u8]) -> &[u8] {
    match text.iter().position(|&c| c == 0) {
        Some(end) => &text[..end],
        None => text,
    }
}

/// `line`'s value for `keyword`: what follows the keyword where the line starts with it and a blank.
fn keyword_value<'a>(line: &'a [u8], keyword: &[u8]) -> Option<&'a [u8]> {
    let rest = line.strip_prefix(keyword)?;
    is_blank(*rest.first()?).then_some(rest)
}

/// atoi: strtol's base-10 reading of `text`, after C whitespace and an optional sign, saturated to a long and
/// then narrowed to an int.
fn atoi(text: &[u8]) -> i32 {
    let mut rest = text;
    while let Some((&c, tail)) = rest.split_first() {
        if !matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            break;
        }
        rest = tail;
    }
    let negative = match rest.first() {
        Some(b'-') => {
            rest = &rest[1..];
            true
        }
        Some(b'+') => {
            rest = &rest[1..];
            false
        }
        _ => false,
    };
    let mut value: i64 = 0;
    for &c in rest.iter().take_while(|c| c.is_ascii_digit()) {
        let digit = i64::from(c - b'0');
        value = if negative {
            value.saturating_mul(10).saturating_sub(digit)
        } else {
            value.saturating_mul(10).saturating_add(digit)
        };
    }
    value as i32
}

/// One part of a dotted IPv4 address in C's notation: 0x-prefixed hexadecimal with at least one digit,
/// 0-prefixed octal, or decimal; None past 32 bits or on any other byte.
fn inet_aton_part(part: &[u8]) -> Option<u32> {
    let (digits, radix) = if let Some(hex) = part
        .strip_prefix(b"0x")
        .or_else(|| part.strip_prefix(b"0X"))
    {
        (hex, 16)
    } else if part.len() > 1 && part[0] == b'0' {
        (&part[1..], 8)
    } else {
        (part, 10)
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: u64 = 0;
    for &c in digits {
        value = value * u64::from(radix) + u64::from(char::from(c).to_digit(radix)?);
        if value > u64::from(u32::MAX) {
            return None;
        }
    }
    u32::try_from(value).ok()
}

/// inet_aton, exact: the whole of `text` is one to four parts, the last filling the bytes the others leave.
fn inet_aton_exact(text: &[u8]) -> Option<[u8; 4]> {
    let parts: Vec<&[u8]> = text.split(|&c| c == b'.').collect();
    if parts.len() > 4 {
        return None;
    }
    let values = parts
        .iter()
        .map(|part| inet_aton_part(part))
        .collect::<Option<Vec<u32>>>()?;
    let (leading, last) = values
        .split_last()
        .map(|(last, leading)| (leading, *last))?;
    if leading.iter().any(|&value| value > 0xff) {
        return None;
    }
    let last_bits = 32 - 8 * leading.len();
    if last_bits < 32 && last >> last_bits != 0 {
        return None;
    }
    let mut address = 0u32;
    for (i, &value) in leading.iter().enumerate() {
        address |= value << (24 - 8 * i);
    }
    Some((address | last).to_be_bytes())
}

/// Whether a scope written as an interface name applies to `address`: a link-local unicast address
/// (fe80::/10), or a multicast one of interface-local or link-local scope.
fn scope_takes_interface_name(address: &[u8; 16]) -> bool {
    let link_local_unicast = address[0] == 0xfe && address[1] & 0xc0 == 0x80;
    let small_multicast = address[0] == 0xff && matches!(address[1] & 0x0f, 1 | 2);
    link_local_unicast || small_multicast
}

/// The scope after `%`: an interface's index where the address takes a name and one has it, else a decimal
/// index of up to 32 bits, else 0. A scope that is neither leaves the address valid.
fn parse_scope(address: &[u8; 16], scope: &[u8], if_nametoindex: &dyn Fn(&[u8]) -> u32) -> u32 {
    if scope_takes_interface_name(address) {
        let index = if_nametoindex(scope);
        if index != 0 {
            return index;
        }
    }
    if scope.is_empty() || !scope.iter().all(u8::is_ascii_digit) {
        return 0;
    }
    let mut value: u64 = 0;
    for &c in scope {
        value = value * 10 + u64::from(c - b'0');
        if value > u64::from(u32::MAX) {
            return 0;
        }
    }
    value as u32
}

/// A nameserver line's address: an IPv4 address in inet_aton's notation, or an IPv6 address with an optional
/// `%scope`.
fn parse_nameserver(text: &[u8], if_nametoindex: &dyn Fn(&[u8]) -> u32) -> Option<Nameserver> {
    if let Some(address) = inet_aton_exact(text) {
        return Some(Nameserver::V4 {
            address,
            port: NAMESERVER_PORT,
        });
    }
    let (address_text, scope) = match text.iter().position(|&c| c == b'%') {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let address = inet_pton6(address_text)?;
    let scope_id = scope.map_or(0, |scope| parse_scope(&address, scope, if_nametoindex));
    Some(Nameserver::V6 {
        address,
        port: NAMESERVER_PORT,
        scope_id,
    })
}

/// A search list's names: the text up to its first line feed, split at each run of blanks. A name starts at
/// the text's first byte, so leading blanks give an empty first name; trailing blanks give none.
fn split_search_list(text: &[u8]) -> Vec<Vec<u8>> {
    let text = match text.iter().position(|&c| c == b'\n') {
        Some(end) => &text[..end],
        None => text,
    };
    let mut names = vec![Vec::new()];
    let mut rest = text;
    while let Some((&c, tail)) = rest.split_first() {
        if is_blank(c) {
            rest = skip_blanks(tail);
            if !rest.is_empty() {
                names.push(Vec::new());
            }
        } else {
            names.last_mut().expect("names starts non-empty").push(c);
            rest = tail;
        }
    }
    names
}

/// res_ninit's option parse over one `options` value or RES_OPTIONS: blank-separated words, each matched by
/// prefix.
fn apply_options(text: &[u8], state: &mut ResState) {
    let mut rest = text;
    loop {
        rest = skip_blanks(rest);
        if rest.is_empty() {
            return;
        }
        if let Some(value) = rest.strip_prefix(b"ndots:") {
            let ndots = atoi(value);
            state.ndots = if ndots <= RES_MAXNDOTS {
                (ndots & 0x0f) as u8
            } else {
                RES_MAXNDOTS as u8
            };
        } else if let Some(value) = rest.strip_prefix(b"timeout:") {
            state.retrans = atoi(value).min(RES_MAXRETRANS);
        } else if let Some(value) = rest.strip_prefix(b"attempts:") {
            state.retry = atoi(value).min(RES_MAXRETRY);
        } else if let Some(&(_, bits)) = OPTIONS.iter().find(|(name, _)| rest.starts_with(name)) {
            state.options |= bits;
        }
        let word_end = rest.iter().position(|&c| is_blank(c)).unwrap_or(rest.len());
        rest = &rest[word_end..];
    }
}

/// Whether glibc's sortlist parse spins on this `sortlist` value: before the value's first `;` it skips only
/// spaces and tabs and takes into an address only ASCII bytes that are not whitespace, so a line feed's
/// siblings (line tabulation, form feed, carriage return) or a byte from 0x80 up stops its cursor for good.
fn sortlist_never_returns(value: &[u8]) -> bool {
    let scanned = value.split(|&c| c == b';').next().unwrap_or_default();
    scanned
        .iter()
        .any(|&c| matches!(c, 0x0b | 0x0c | b'\r') || c >= 0x80)
}

/// res_ninit: the state glibc builds from resolv.conf, LOCALDOMAIN, RES_OPTIONS and the host name.
pub fn res_ninit(input: &ResInitInput) -> ResNinit {
    let contents: &[u8] = match input.resolv_conf {
        ResolvConf::Contents(contents) => contents,
        ResolvConf::OpenFailed => &[],
        ResolvConf::ReadFailed => return ResNinit::Failed,
    };

    let mut state = ResState {
        options: RES_INIT | RES_DEFAULT,
        nameservers: Vec::new(),
        dnsrch: Vec::new(),
        ndots: 1,
        retrans: RES_TIMEOUT,
        retry: RES_DFLRETRY,
    };
    let mut search: Option<Vec<Vec<u8>>> = None;

    // A line that does not start with a keyword and a blank, a comment's `;` or `#` among them, sets nothing.
    for line in contents.split(|&c| c == b'\n') {
        let line = c_string(line);
        if let Some(value) = keyword_value(line, b"domain") {
            let value = skip_blanks(value);
            if !value.is_empty() {
                let end = value
                    .iter()
                    .position(|&c| is_blank(c))
                    .unwrap_or(value.len());
                search = Some(vec![value[..end].to_vec()]);
            }
        } else if let Some(value) = keyword_value(line, b"search") {
            let value = skip_blanks(value);
            if !value.is_empty() {
                search = Some(split_search_list(value));
            }
        } else if let Some(value) = keyword_value(line, b"nameserver") {
            let value = skip_blanks(value);
            let end = value
                .iter()
                .position(|&c| is_blank(c))
                .unwrap_or(value.len());
            if state.nameservers.len() < MAXNS
                && let Some(nameserver) = parse_nameserver(&value[..end], input.if_nametoindex)
            {
                state.nameservers.push(nameserver);
            }
        } else if let Some(value) = keyword_value(line, b"options") {
            apply_options(value, &mut state);
        } else if let Some(value) = keyword_value(line, b"sortlist")
            && sortlist_never_returns(value)
        {
            return ResNinit::NeverReturns;
        }
    }

    if state.nameservers.is_empty() {
        state.nameservers.push(Nameserver::V4 {
            address: [127, 0, 0, 1],
            port: NAMESERVER_PORT,
        });
    }

    if let Some(localdomain) = input.localdomain {
        search = Some(split_search_list(c_string(localdomain)));
    }
    let search = search.unwrap_or_else(|| {
        let hostname = c_string(input.hostname);
        match hostname.iter().position(|&c| c == b'.') {
            Some(dot) => vec![hostname[dot + 1..].to_vec()],
            None => Vec::new(),
        }
    });
    let mut used = 0;
    for name in search {
        if state.dnsrch.len() == MAXDNSRCH || used + name.len() + 1 > DNSRCH_BUFFER_SIZE {
            break;
        }
        used += name.len() + 1;
        state.dnsrch.push(name);
    }

    if let Some(res_options) = input.res_options {
        apply_options(c_string(res_options), &mut state);
    }

    debug_assert!((1..=MAXNS).contains(&state.nameservers.len()));
    debug_assert!(state.dnsrch.len() <= MAXDNSRCH);
    debug_assert!(i32::from(state.ndots) <= RES_MAXNDOTS);
    ResNinit::Initialized(state)
}

//! Mixed Content §4: what a document that came by `https:`, or that has one such around it, may not have by plain HTTP. A picture, a sound and a
//! video are asked for by `https:` in place of that, and all else is a network error before anything of it leaves.
//!
//! As in Chrome 159 a document of this machine's own names, which plain HTTP brought, prohibits nothing, though §4.3 has it do so, and a server whose
//! address says that it is of the network around this machine is asked as it is.
//!
//! Residual. Not covered: a form that leads the tab itself to plain HTTP and a file that it brings (§5.2, §7.1), which Chrome asks the person about. The
//! next diff builds: a box about them, as `page_dialog` has others. Absence shows as: a form on an `https:` page whose fields leave in the clear.

use url::Url;

/// What becomes of a request for such an address, by a client that §4.3 has prohibit it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mixed {
    Goes,
    Upgraded,
    Blocked,
}

/// §4.1 "Upgrade a mixed content request" and §4.4 "Should fetching request be blocked". `is_upgradeable`: it is for a picture, a sound or a video,
/// but for none of a source set.
pub fn becomes(url: &Url, is_upgradeable: bool) -> Mixed {
    let host = url.host_str().unwrap_or_default();
    if !matches!(url.scheme(), "http" | "ws") || is_own(host) || is_around(host) {
        return Mixed::Goes;
    }
    match is_upgradeable && !is_number(host) {
        true => Mixed::Upgraded,
        false => Mixed::Blocked,
    }
}

/// Secure Contexts §3.1 "Is origin potentially trustworthy?" of a host by plain HTTP: this machine.
fn is_own(host: &str) -> bool {
    let is_name = host == "localhost" || host.ends_with(".localhost");
    is_name || host == "[::1]" || parts(host).is_some_and(|of| of[0] == 127)
}

fn is_number(host: &str) -> bool {
    host.starts_with('[') || parts(host).is_some()
}

/// The parts of an IPv4 address, as the URL parser writes one.
fn parts(host: &str) -> Option<[u8; 4]> {
    let all: Option<Vec<u8>> = host.split('.').map(|part| part.parse().ok()).collect();
    all?.try_into().ok()
}

/// Private Network Access "local network" by the address alone: a name below `local`, or a number that no server of the internet has.
fn is_around(host: &str) -> bool {
    if let Some([a, b, ..]) = parts(host) {
        return matches!((a, b), (10, _) | (172, 16..32) | (192, 168) | (169, 254));
    }
    let v6 = host.strip_prefix('[').and_then(|of| of.split(':').next());
    let first = v6.and_then(|of| u16::from_str_radix(of, 16).ok());
    // RFC 4193 §3.1 and RFC 4291 §2.5.6.
    first.is_some_and(|of| of & 0xfe00 == 0xfc00 || of & 0xffc0 == 0xfe80)
        || host.ends_with(".local")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_goes_by_its_host() {
        let is = |host: &str, is_upgradeable| {
            let url = Url::parse(&format!("http://{host}/"), None).expect("an address");
            becomes(&url, is_upgradeable)
        };
        for host in [
            "localhost",
            "a.localhost",
            "127.8.0.1",
            "[::1]",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "[fd00::1]",
            "[fe80::1]",
            "printer.local",
        ] {
            assert_eq!(is(host, false), Mixed::Goes, "{host}");
        }
        for host in ["8.7.6.5", "172.32.0.1", "[2001:db8::1]"] {
            assert_eq!(is(host, true), Mixed::Blocked, "{host}");
        }
        for host in ["a.test", "local.test"] {
            assert_eq!(
                [true, false].map(|of| is(host, of)),
                [Mixed::Upgraded, Mixed::Blocked]
            );
        }
    }
}

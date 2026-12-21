//! The zone's proxy decision for each send, as the followed Chromium makes it from the environment on Linux
//! (net/proxy_resolution/proxy_config_service_linux.cc, ProxyConfigServiceLinux::Delegate::GetConfigFromEnv),
//! with its bypass list (proxy_host_matching_rules.cc over scheme_host_port_matcher_rule.cc). The network
//! process is handed the decision per send and reads no proxy configuration of its own, so which peer a send's
//! connection reaches is the zone's to decide.
//!
//! Named residual. Not covered: the system proxy settings Chrome reads in place of the environment on Windows
//! (WinHTTP's per-user settings) and macOS (SystemConfiguration), and on Linux the desktop's own settings (GNOME,
//! KDE) and a PAC script (`auto_proxy`). Next diff: the platform layer's proxy settings per OS, refused PAC
//! replaced by the PAC evaluation Chrome runs. Its absence shows as a Windows or macOS host connecting directly
//! where the person's Chrome on that machine goes through the proxy their system names.

use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::proxy_chain::ProxyChain;
use apiclient_net_stack::base::proxy_server::{ProxyServer, Scheme};
use std::net::IpAddr;

/// Where a send's connection goes: straight to the URL's host, or through a proxy, named as the Send states it
/// (`http://host:port`, or `socks5h://host:port`, whose proxy resolves the name as Chrome's SOCKS5 client asks it
/// to).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Direct,
    Proxy(String),
}

/// One proxy server: its scheme as a Send spells it, host (bracketed when IPv6) and port.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Server {
    scheme: &'static str,
    host: String,
    port: u16,
}

/// ProxyConfig::ProxyRules as the environment sets it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProxyConfig {
    /// `all_proxy` or `SOCKS_SERVER`: one proxy for every scheme.
    single: Option<Server>,
    http: Option<Server>,
    https: Option<Server>,
    bypass: Vec<Rule>,
}

/// SchemeHostPortMatcherRule and the two special rules ProxyHostMatchingRules adds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Rule {
    /// A hostname pattern (`*` and `?` wildcards, lower-cased), with an optional scheme and port.
    Hostname {
        scheme: Option<String>,
        pattern: String,
        port: Option<u16>,
    },
    /// An IP literal host as the URL serializes it (bracketed IPv6), with an optional scheme and port.
    IpHost {
        scheme: Option<String>,
        host: String,
        port: Option<u16>,
    },
    /// An address prefix, which matches IP literal hosts only.
    IpBlock {
        scheme: Option<String>,
        prefix: IpAddr,
        bits: u8,
    },
    /// `<local>`: a hostname with no dot that is not an IP literal.
    Local,
    /// `<-loopback>`: the implicit bypasses are proxied.
    SubtractImplicit,
}

/// A rule's verdict on a URL (SchemeHostPortMatcherResult).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Include,
    Exclude,
    NoMatch,
}

/// The parts of a URL the zone serialized that the decision reads: its scheme, its host as the URL Standard
/// serializes it (lower case, IPv6 bracketed), and its port with the scheme's default filled in.
#[derive(Debug, PartialEq, Eq)]
struct Target<'a> {
    scheme: &'a str,
    host: &'a str,
    port: u16,
}

fn target(url: &str) -> Target<'_> {
    let (scheme, rest) = url.split_once("://").unwrap_or_else(|| {
        panic!("the zone sends only URLs with an authority, and composed {url:?}")
    });
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let hostport = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = match hostport.rfind(':') {
        Some(i) if !hostport[i..].contains(']') => (
            &hostport[..i],
            Some(hostport[i + 1..].parse::<u16>().unwrap_or_else(|e| {
                panic!("the zone serialized the port of {url:?} as no port number: {e}")
            })),
        ),
        _ => (hostport, None),
    };
    let default = match scheme {
        "http" | "ws" => 80,
        "https" | "wss" => 443,
        "socks5h" => 1080,
        s => panic!("the zone sends only HTTP(S), and composed a {s} URL"),
    };
    Target {
        scheme,
        host,
        port: port.unwrap_or(default),
    }
}

/// The host (IPv6 bracketed) and port, its scheme's default filled in, of a URL the zone serialized or of a
/// proxy as `Route::Proxy` names it.
pub(crate) fn host_port(url: &str) -> (&str, u16) {
    let t = target(url);
    (t.host, t.port)
}

/// The ProxyChain of a send's proxy as `Route::Proxy` spells it (`http://host:port` or `socks5h://host:port`),
/// or the direct chain for none.
pub fn proxy_chain(proxy: Option<&str>) -> ProxyChain {
    let Some(proxy) = proxy else {
        return ProxyChain::direct();
    };
    let (scheme, authority) = proxy
        .split_once("://")
        .unwrap_or_else(|| panic!("the zone named the proxy {proxy:?}, which has no scheme"));
    let scheme = match scheme {
        "http" => Scheme::Http,
        "socks5h" => Scheme::Socks5,
        s => panic!("the zone named a {s} proxy, where it names http and socks5h only"),
    };
    let (host, port) = authority
        .rsplit_once(':')
        .unwrap_or_else(|| panic!("the zone named the proxy {proxy:?} without its port"));
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let port = port
        .parse()
        .unwrap_or_else(|e| panic!("the zone named the proxy {proxy:?} with no port number: {e}"));
    ProxyChain::single(ProxyServer::new(scheme, HostPortPair::new(host, port)))
}

/// base::MatchPattern: `*` matches any run of characters, `?` any one.
fn match_pattern(s: &[u8], p: &[u8]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) => (0..=s.len()).any(|i| match_pattern(&s[i..], rest)),
        Some((&c, rest)) => s
            .split_first()
            .is_some_and(|(&h, tail)| (c == b'?' || c == h) && match_pattern(tail, rest)),
    }
}

/// The host as an address, where it is an IP literal (brackets removed).
fn ip_of(host: &str) -> Option<IpAddr> {
    host.strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host)
        .parse()
        .ok()
}

/// IPAddressMatchesPrefix: an address of the other family is compared as its IPv4-mapped IPv6 form.
fn in_prefix(a: IpAddr, prefix: IpAddr, bits: u8) -> bool {
    let six = |a: IpAddr| match a {
        IpAddr::V4(v) => v.to_ipv6_mapped(),
        IpAddr::V6(v) => v,
    };
    let (a, p, bits) = match (a, prefix) {
        (IpAddr::V4(a), IpAddr::V4(p)) => (
            u128::from(u32::from(a)) << 96,
            u128::from(u32::from(p)) << 96,
            u32::from(bits),
        ),
        _ => (
            u128::from(six(a)),
            u128::from(six(prefix)),
            u32::from(bits) + if prefix.is_ipv4() { 96 } else { 0 },
        ),
    };
    let mask = if bits == 0 {
        0
    } else {
        u128::MAX << (128 - bits)
    };
    a & mask == p & mask
}

/// ProxyHostMatchingRules::MatchesImplicitRules: localhost and its subdomains, loopback, unspecified and
/// link-local addresses, their IPv4-mapped forms included, and on Windows the name `loopback`.
fn implicit(t: &Target<'_>) -> bool {
    let h = t.host;
    let localhost = h == "localhost"
        || h == "localhost."
        || h.ends_with(".localhost")
        || h.ends_with(".localhost.");
    let windows = cfg!(windows) && (h == "loopback" || h == "loopback.");
    localhost
        || windows
        || ip_of(h).is_some_and(|a| match a.to_canonical() {
            IpAddr::V4(v) => v.is_loopback() || v.is_unspecified() || v.is_link_local(),
            IpAddr::V6(v) => v.is_loopback() || v.is_unspecified() || v.is_unicast_link_local(),
        })
}

impl Rule {
    /// ProxyHostMatchingRules' ParseRule over SchemeHostPortMatcherRule::FromUntrimmedRawString; None for a rule
    /// Chrome drops.
    fn parse(raw: &str) -> Option<Rule> {
        let raw = raw.trim_ascii();
        if raw.eq_ignore_ascii_case("<local>") {
            return Some(Rule::Local);
        }
        if raw.eq_ignore_ascii_case("<-loopback>") {
            return Some(Rule::SubtractImplicit);
        }
        let (scheme, raw) = match raw.split_once("://") {
            Some(("", _)) => return None,
            Some((s, r)) => (Some(s.to_ascii_lowercase()), r),
            None => (None, raw),
        };
        if raw.is_empty() {
            return None;
        }
        if let Some((ip, bits)) = raw.split_once('/') {
            let prefix: IpAddr = ip.parse().ok()?;
            let bits: u8 = bits.parse().ok()?;
            let max = if prefix.is_ipv4() { 32 } else { 128 };
            return (bits <= max).then_some(Rule::IpBlock {
                scheme,
                prefix,
                bits,
            });
        }
        // <ip-literal>[:port], an IPv6 literal bracketed when a port follows.
        let (host, port) = match raw.rsplit_once(':') {
            Some((h, p)) if h.starts_with('[') || !h.contains(':') => (h, Some(p)),
            _ => (raw, None),
        };
        if let Some(ip) = ip_of(host) {
            let port = match port {
                Some(p) => Some(p.parse::<u16>().ok()?),
                None => None,
            };
            let host = match ip {
                IpAddr::V4(v) => v.to_string(),
                IpAddr::V6(v) => format!("[{v}]"),
            };
            return Some(Rule::IpHost {
                scheme,
                host,
                port: port.filter(|&p| p != 0),
            });
        }
        // <hostname-pattern>[:port]; ".suffix" is "*.suffix". The environment's list is suffix-matched
        // (RewriteRulesForSuffixMatching), so every pattern gains a leading "*".
        let (raw, port) = match raw.rfind(':') {
            Some(i) => (&raw[..i], Some(raw[i + 1..].parse::<u16>().ok()?)),
            None => (raw, None),
        };
        let pattern = raw.to_ascii_lowercase();
        let pattern = if pattern.starts_with('*') {
            pattern
        } else {
            format!("*{pattern}")
        };
        Some(Rule::Hostname {
            scheme,
            pattern,
            port,
        })
    }

    fn evaluate(&self, t: &Target<'_>) -> Verdict {
        let scheme_ok = |s: &Option<String>| s.as_deref().is_none_or(|s| s == t.scheme);
        let port_ok = |p: &Option<u16>| p.is_none_or(|p| p == t.port);
        let include = |b: bool| {
            if b {
                Verdict::Include
            } else {
                Verdict::NoMatch
            }
        };
        match self {
            Rule::Hostname {
                scheme,
                pattern,
                port,
            } => include(
                port_ok(port)
                    && scheme_ok(scheme)
                    && match_pattern(t.host.as_bytes(), pattern.as_bytes()),
            ),
            Rule::IpHost { scheme, host, port } => {
                include(port_ok(port) && scheme_ok(scheme) && t.host == host)
            }
            Rule::IpBlock {
                scheme,
                prefix,
                bits,
            } => include(
                scheme_ok(scheme) && ip_of(t.host).is_some_and(|a| in_prefix(a, *prefix, *bits)),
            ),
            Rule::Local => include(!t.host.contains('.') && ip_of(t.host).is_none()),
            Rule::SubtractImplicit => {
                if implicit(t) {
                    Verdict::Exclude
                } else {
                    Verdict::NoMatch
                }
            }
        }
    }
}

/// GetProxyFromEnvVarForScheme over FixupProxyHostScheme: any scheme the value spells is dropped, userinfo is
/// disregarded, and a trailing slash removed; the rest is `<host>[:<port>]` of a proxy of `scheme`. None for an
/// empty or unparsable value, which Chrome logs and ignores.
fn server(value: &str, scheme: &'static str, default_port: u16) -> Option<Server> {
    let v = value.trim_ascii();
    let v = v.split_once("://").map_or(v, |(_, r)| r);
    let v = v.rsplit_once('@').map_or(v, |(_, h)| h);
    let v = v.strip_suffix('/').unwrap_or(v);
    let (host, port) = match v.rfind(':') {
        Some(i) if !v[i..].contains(']') => (&v[..i], v[i + 1..].parse::<u16>().ok()?),
        _ => (v, default_port),
    };
    if host.is_empty() || host.contains(['/', '?', '#', '@', ' ']) {
        return None;
    }
    let host = match ip_of(host) {
        Some(IpAddr::V6(a)) => format!("[{a}]"),
        Some(IpAddr::V4(a)) => a.to_string(),
        None if host.contains(':') => return None,
        None => host.to_ascii_lowercase(),
    };
    Some(Server { scheme, host, port })
}

impl ProxyConfig {
    /// GetConfigFromEnv over `get`, which answers a variable as base::Environment::GetVar does (the name, else
    /// the name in the other case). Err names a setting the followed Chrome would honour that the zone does not
    /// carry; nothing is sent under a configuration the zone cannot follow.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<ProxyConfig, String> {
        let var = |name: &str| {
            get(name).or_else(|| {
                let other = if name.starts_with(|c: char| c.is_ascii_lowercase()) {
                    name.to_ascii_uppercase()
                } else {
                    name.to_ascii_lowercase()
                };
                get(&other)
            })
        };
        if let Some(pac) = var("auto_proxy") {
            return Err(format!(
                "auto_proxy={pac:?} asks for a PAC script or proxy auto-detection, which the zone does not run"
            ));
        }
        let http = |name| var(name).and_then(|v| server(&v, "http", 80));
        let mut c = ProxyConfig::default();
        if let Some(s) = http("all_proxy") {
            c.single = Some(s);
        } else {
            c.http = http("http_proxy");
            c.https = http("https_proxy");
        }
        if c.single.is_none() && c.http.is_none() && c.https.is_none() {
            let four = var("SOCKS_VERSION").as_deref() == Some("4");
            if let Some(v) = var("SOCKS_SERVER").filter(|v| !v.is_empty()) {
                if four || v.trim_ascii().to_ascii_lowercase().starts_with("socks4://") {
                    return Err(format!(
                        "SOCKS_SERVER={v:?} names a SOCKS4 proxy, whose client resolves names itself, which \
                         the zone does not carry"
                    ));
                }
                c.single = server(&v, "socks5h", 1080);
            }
        }
        if c.single.is_some() || c.http.is_some() || c.https.is_some() {
            let no_proxy = var("no_proxy").unwrap_or_default();
            c.bypass = no_proxy.split([',', ';']).filter_map(Rule::parse).collect();
        }
        Ok(c)
    }

    /// ProxyConfig::ProxyRules::Apply for `url`: a bypassed URL goes direct, else the single proxy, else the
    /// URL's scheme's proxy (WebSocket schemes falling back to their HTTP scheme's), else direct.
    pub fn route(&self, url: &str) -> Route {
        let t = target(url);
        let proxy = match (&self.single, t.scheme) {
            (Some(s), _) => Some(s),
            (None, "http" | "ws") => self.http.as_ref(),
            (None, _) => self.https.as_ref(),
        };
        let Some(p) = proxy else {
            return Route::Direct;
        };
        // Later rules override earlier ones; with no explicit verdict the implicit bypasses apply.
        let verdict = self
            .bypass
            .iter()
            .rev()
            .map(|r| r.evaluate(&t))
            .find(|&v| v != Verdict::NoMatch)
            .unwrap_or(Verdict::NoMatch);
        let bypassed = match verdict {
            Verdict::Include => true,
            Verdict::Exclude => false,
            Verdict::NoMatch => implicit(&t),
        };
        if bypassed {
            Route::Direct
        } else {
            Route::Proxy(format!("{}://{}:{}", p.scheme, p.host, p.port))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(vars: &[(&str, &str)]) -> Result<ProxyConfig, String> {
        ProxyConfig::from_env(|n| {
            vars.iter()
                .find(|(k, _)| *k == n)
                .map(|(_, v)| v.to_string())
        })
    }

    fn proxied(c: &ProxyConfig, url: &str) -> Option<String> {
        match c.route(url) {
            Route::Direct => None,
            Route::Proxy(p) => Some(p),
        }
    }

    #[test]
    fn per_scheme_and_case_fallback() {
        let c = config(&[("HTTPS_PROXY", "http://u:p@127.0.0.1:33631/")]).unwrap();
        assert_eq!(
            proxied(&c, "https://example.com/"),
            Some("http://127.0.0.1:33631".into())
        );
        assert_eq!(
            proxied(&c, "http://example.com/"),
            None,
            "http_proxy is not borrowed for https"
        );
        // The scheme a value spells is dropped: an environment proxy is an HTTP proxy.
        let c = config(&[("all_proxy", "socks5://p.test")]).unwrap();
        assert_eq!(
            proxied(&c, "http://a.test/"),
            Some("http://p.test:80".into())
        );
        assert_eq!(config(&[]).unwrap(), ProxyConfig::default());
    }

    #[test]
    fn bypass_rules() {
        let c = config(&[
            ("https_proxy", "proxy.test:3128"),
            (
                "no_proxy",
                "example.org, .svc.cluster.local;10.0.0.0/8,[::2]:443,api.test:8443,<local>",
            ),
        ])
        .unwrap();
        let direct = [
            "https://example.org/",
            "https://www.example.org/",
            "https://notexample.org/", // suffix matching, as Chrome rewrites the environment's list
            "https://a.svc.cluster.local/",
            "https://10.1.2.3/",
            "https://[::2]/",
            "https://api.test:8443/",
            "https://intranet/",
            "https://localhost:9/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://169.254.1.1/",
            "https://[fe80::1]/",
            "https://[fe91::1]/",
            "https://[::ffff:169.254.3.2]/",
            "https://0.0.0.0/",
            "https://[::]/",
            "https://[::ffff:0.0.0.0]/",
            "https://[::ffff:0:0]/",
        ];
        for u in direct {
            assert_eq!(proxied(&c, u), None, "{u} is bypassed");
        }
        let via = [
            "https://example.com/",
            "https://11.0.0.1/",
            "https://api.test/",
            "https://[::3]/",
            "https://0.0.0.1/",
            "https://[::ffff:0.0.0.1]/",
            "https://[::ffff:0:0.0.0.0]/",
        ];
        for u in via {
            assert_eq!(
                proxied(&c, u),
                Some("http://proxy.test:3128".into()),
                "{u} is proxied"
            );
        }
        let c = config(&[("https_proxy", "p.test:1"), ("no_proxy", "<-loopback>")]).unwrap();
        for u in ["https://127.0.0.1/", "https://0.0.0.0/", "https://[::]/"] {
            assert!(proxied(&c, u).is_some(), "<-loopback> proxies {u}");
        }
    }

    #[test]
    fn socks_and_refusals() {
        let c = config(&[("SOCKS_SERVER", "s.test")]).unwrap();
        assert_eq!(
            proxied(&c, "https://a.test/"),
            Some("socks5h://s.test:1080".into())
        );
        assert!(config(&[("SOCKS_SERVER", "s.test"), ("SOCKS_VERSION", "4")]).is_err());
        assert!(config(&[("auto_proxy", "")]).is_err());
        // An unparsable value is ignored, as Chrome logs and ignores it.
        assert_eq!(
            config(&[("https_proxy", "h:notaport")]).unwrap(),
            ProxyConfig::default()
        );
    }

    #[test]
    fn targets_and_patterns() {
        assert_eq!(
            target("https://u@[::1]:8443/a?b"),
            Target {
                scheme: "https",
                host: "[::1]",
                port: 8443
            }
        );
        assert_eq!(target("http://a.test").port, 80);
        assert!(match_pattern(b"a.b.test", b"*.test") && !match_pattern(b"test", b"*.test"));
        assert!(match_pattern(b"ab", b"a?") && !match_pattern(b"a", b"a?"));
        let v4 = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(in_prefix(v4("10.9.8.7"), v4("10.0.0.0"), 8));
        assert!(in_prefix(v4("::ffff:10.9.8.7"), v4("10.0.0.0"), 8));
        assert!(!in_prefix(v4("11.0.0.0"), v4("10.0.0.0"), 8));
    }
}

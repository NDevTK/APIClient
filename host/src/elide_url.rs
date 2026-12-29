//! An address as short as a place for it asks: `url_formatter::ElideUrl` of Chromium's components/url_formatter/elide_url.cc. First the query goes,
//! then the scheme, then parts of the path, and of the host all but its registrable domain at last.
//!
//! Residual. Not covered: a host that is no ASCII, which is shown as the punycode that it has in the address. The next diff builds: the checks of
//! `idn_spoof_checker.cc` behind which it may be shown as it reads. Absence shows as: `xn--1lq90i.cn` where Chrome has two Chinese characters.

use public_suffix::registrable_domain;
use url::Url;

const MORE: &str = "\u{2026}";

/// How a text is measured.
pub trait Widths: Fn(&str) -> f32 {}
impl<F: Fn(&str) -> f32> Widths for F {}

/// The parts of an address as they are shown.
struct Parts {
    scheme: String,
    host: String,
    /// The host's registrable domain, with the port, and what is before it but for a `www.`.
    domain: String,
    subdomain: String,
    path: String,
    /// The query and the fragment, each with its sign, and whether there is a query.
    rest: String,
    has_query: bool,
}

/// Whether a character that is escaped in an address may be shown as itself: `ShouldUnescapeCodePoint` of base/strings/escape.cc with its rule
/// `SPACES`. The others would change what the address says, or how the text around them reads.
fn may_be_shown(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || " \"-<>_~".contains(c);
    }
    let hidden: &[std::ops::RangeInclusive<u32>] = &[
        // Marks, embeddings and isolates of a direction, and spaces.
        0x061C..=0x061C,
        0x0085..=0x0085,
        0x00A0..=0x00A0,
        0x1680..=0x1680,
        0x2000..=0x200F,
        0x2028..=0x202F,
        0x205F..=0x206F,
        0x2800..=0x2800,
        0x3000..=0x3000,
        // Locks, as the browser itself shows them.
        0x1_F50F..=0x1_F510,
        0x1_F512..=0x1_F513,
        // What is ignored by default, and formats.
        0x00AD..=0x00AD,
        0x034F..=0x034F,
        0x0600..=0x0605,
        0x06DD..=0x06DD,
        0x070F..=0x070F,
        0x08E2..=0x08E2,
        0x115F..=0x1160,
        0x17B4..=0x17B5,
        0x180B..=0x180E,
        0x3164..=0x3164,
        0xFE00..=0xFE0F,
        0xFEFF..=0xFEFF,
        0xFFA0..=0xFFA0,
        0xFFF0..=0xFFFB,
        0x1_10BD..=0x1_10BD,
        0x1_10CD..=0x1_10CD,
        0x1_3430..=0x1_3438,
        0x1_BCA0..=0x1_BCA3,
        0x1_D173..=0x1_D17A,
        0xE_0000..=0xE_0FFF,
    ];
    !hidden.iter().any(|of| of.contains(&u32::from(c)))
}

/// A part of an address without the escapes of what may be shown. One that would be no text stays as it is.
fn unescaped(text: &str) -> String {
    let bytes = text.as_bytes();
    let byte = |at: usize| {
        let digits = bytes.get(at..at + 3).filter(|of| of[0] == b'%')?;
        let digit = |of: u8| char::from(of).to_digit(16);
        Some((digit(digits[1])? * 16 + digit(digits[2])?) as u8)
    };
    let (mut to, mut at) = (String::with_capacity(text.len()), 0);
    while at < bytes.len() {
        let Some(first) = byte(at) else {
            let c = text[at..].chars().next().expect("there is more");
            to.push(c);
            at += c.len_utf8();
            continue;
        };
        let count = match first {
            0..0x80 => 1,
            0xC2..0xE0 => 2,
            0xE0..0xF0 => 3,
            0xF0..0xF5 => 4,
            _ => return text.to_owned(),
        };
        let all: Option<Vec<u8>> = (0..count).map(|i| byte(at + 3 * i)).collect();
        let c = all.and_then(|all| String::from_utf8(all).ok()?.chars().next());
        let Some(c) = c else {
            return text.to_owned();
        };
        let escaped = &text[at..at + 3 * count];
        match may_be_shown(c) {
            true => to.push(c),
            false => to.push_str(escaped),
        }
        at += 3 * count;
    }
    to
}

impl Parts {
    /// `reads`: whether what is escaped is shown as it reads.
    fn of(url: &Url, reads: bool) -> Parts {
        let read = |text: &str| {
            if reads {
                unescaped(text)
            } else {
                text.to_owned()
            }
        };
        let name = url.host_str().unwrap_or_default();
        let is_name = matches!(url.host(), Some(url::Host::Domain(_)));
        let domain = is_name.then(|| registrable_domain(name)).flatten();
        let domain = domain.unwrap_or(name);
        let port = url.port().map_or(String::new(), |port| format!(":{port}"));
        let subdomain = name.strip_suffix(domain).unwrap_or_default();
        let part = |sign: &str, of: Option<&str>| {
            of.map_or(String::new(), |of| format!("{sign}{}", read(of)))
        };
        let rest = part("?", url.query()) + &part("#", url.fragment());
        let is_bare = url.path() == "/" && rest.is_empty();
        Parts {
            scheme: match url.scheme() {
                "http" => String::new(),
                scheme => format!("{scheme}://"),
            },
            host: format!("{name}{port}"),
            domain: format!("{domain}{port}"),
            subdomain: if subdomain == "www." { "" } else { subdomain }.to_owned(),
            path: if is_bare {
                String::new()
            } else {
                read(url.path())
            },
            rest,
            has_query: url.query().is_some_and(|query| !query.is_empty()),
        }
    }
}

/// As much of a text as fits, with a sign for the rest.
fn cut(text: &str, width: &impl Widths, room: f32) -> String {
    if width(text) <= room {
        return text.to_owned();
    }
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let with = |end: usize| format!("{}{MORE}", text[..end].trim_end());
    let fits = ends.partition_point(|end| width(&with(*end)) <= room);
    match fits.checked_sub(1) {
        Some(last) => with(ends[last]),
        None => String::new(),
    }
}

/// A path with so many of its first elements, and the last.
fn with_first(before: &str, elements: &[&str], last: &str, count: usize) -> String {
    let mut path = before.to_owned();
    for element in &elements[..count] {
        path += element;
        path.push('/');
    }
    if count + 1 != elements.len() {
        path += MORE;
        path.push('/');
    }
    path + last
}

/// The same with as many as fit, and what is behind the path as far as that does. None where not even the first does.
fn with_fewer(
    (before, elements, last, rest): (&str, &[&str], &str, &str),
    width: &impl Widths,
    room: f32,
) -> Option<String> {
    let (mut least, mut most) = (0, elements.len());
    let mut best = None;
    while least + 1 < most {
        let middle = usize::midpoint(least, most);
        let path = with_first(before, elements, last, middle);
        if width(&path) <= room {
            (least, best) = (middle, Some(path));
        } else {
            most = middle;
        }
    }
    best.map(|path| cut(&(path + rest), width, room))
}

/// The address in so much room. `reads`: whether what is escaped in it is shown as it reads.
pub fn elided(url: &Url, reads: bool, width: impl Widths, room: f32) -> String {
    if !url.is_special() {
        return cut(url.as_str(), &width, room);
    }
    let Parts {
        scheme,
        host,
        domain,
        subdomain,
        path,
        rest,
        has_query,
    } = Parts::of(url, reads);
    let all = format!("{scheme}{host}{path}{rest}");
    if width(&all) <= room || width(&format!("{scheme}{host}{path}")) <= room {
        return cut(&all, &width, room);
    }
    let behind = width(&path) + width(&rest);
    if width(&host) + behind <= room {
        return host + &path + &rest;
    }
    let near = format!("{subdomain}{domain}");
    let own = width(&subdomain) + width(&domain);
    if own + behind <= room || has_query && own + width(&path) <= room {
        return cut(&format!("{near}{path}{rest}"), &width, room);
    }
    let query = if has_query { &rest } else { "" };
    let mut elements: Vec<&str> = path.split('/').collect();
    let mut last = elements.last().copied().unwrap_or_default().to_owned();
    if last.is_empty() && elements.len() > 1 {
        elements.pop();
        last = format!("{}/", elements.last().expect("there is one"));
    }
    if path.is_empty() {
        elements.clear();
    }
    let fewer = |before: &str| {
        let has_some = !elements.is_empty();
        let own = || with_fewer((before, &elements, &last, query), &width, room);
        has_some.then(own).flatten()
    };
    if let Some(all) = fewer(&near) {
        return all;
    }
    let mut short = near;
    if width(&subdomain) > width(MORE) {
        short = format!("{MORE}{domain}");
        if let Some(all) = fewer(&short) {
            return all;
        }
    }
    // It ends with no two signs for something that is left out.
    let least = width(&short) + width("\u{2026}/") + width(MORE) + width("UV");
    let end = match !elements.is_empty() && least < room {
        true => with_first("", &elements, &last, 1.min(elements.len())),
        false => path,
    };
    cut(&(short + &end), &width, room)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters are so wide here that each row of Chromium's is found: narrow ones as narrow as they are in most faces.
    fn width(text: &str) -> f32 {
        let of = |c: char| match c {
            'i' | 'l' | '.' | '/' | ':' | '\'' => 3.0,
            'f' | 't' | 'r' => 4.0,
            'm' | 'w' | '\u{2026}' => 12.0,
            _ => 7.0,
        };
        text.chars().map(of).sum()
    }

    /// Chromium's elide_url_unittest.cc, TestGeneralEliding and TestElisionSpecialCases: each is what there is room for.
    #[test]
    fn an_address_gets_shorter_as_in_chrome() {
        let cases = [
            ("http://xyz.google.com/foo?bar", "xyz.google.com/foo?bar"),
            (
                "http://xyz.google.com/foo?bar",
                "xyz.google.com/foo?\u{2026}",
            ),
            (
                "http://xyz.google.com/foo?bar",
                "xyz.google.com/foo\u{2026}",
            ),
            (
                "http://xyz.google.com/foo?bar",
                "\u{2026}google.com/f\u{2026}",
            ),
            ("http://xyz.google.com/foo?bar", "\u{2026}google\u{2026}"),
            (
                "http://www.google.com/intl/en/ads/",
                "www.google.com/intl/en/ads/",
            ),
            (
                "http://www.google.com/intl/en/ads/",
                "google.com/intl/en/ads/",
            ),
            (
                "http://www.google.com/intl/en/ads/",
                "google.com/intl/\u{2026}/ads/",
            ),
            (
                "http://www.google.com/intl/en/ads/",
                "google.com/\u{2026}/ads/",
            ),
            ("http://www.google.com/intl/en/ads/", "google.com/i\u{2026}"),
            (
                "https://subdomain.foo.com/bar/filename.html",
                "https://subdomain.foo.com/bar/filename.html",
            ),
            (
                "https://subdomain.foo.com/bar/filename.html",
                "subdomain.foo.com/bar/filename.html",
            ),
            (
                "https://subdomain.foo.com/bar/filename.html",
                "subdomain.foo.com/\u{2026}/filename.html",
            ),
            (
                "https://subdomain.foo.com/bar/filename.html",
                "\u{2026}foo.com/bar/filename.html",
            ),
            (
                "https://subdomain.foo.com/bar/filename.html",
                "\u{2026}foo.com/\u{2026}/filename.html",
            ),
            (
                "http://www.g.com/subdir/ads/?query",
                "www.g.com/subdir/ads/?qu\u{2026}",
            ),
            ("http://www.google.com/foo?bar", "google.com/foo?bar"),
            ("http://xyz.google.com", "\u{2026}google.com"),
            ("https://xyz.google.com", "\u{2026}google.com"),
            ("http://a.b.com/pathname/c?d", "a.b.com/\u{2026}/c?d"),
            (
                "http://me:mypass@secrethost.com:99/foo?bar#baz",
                "secrethost.com:99/foo?bar#baz",
            ),
            ("mailto:elgoato@elgoato.com", "mailto:elgoato@elgoato.com"),
            (
                "https://chess.eecs.berkeley.edu:4430/login/arbitfilename",
                "chess.eecs.berkeley.edu:4430/login/arbitfilename",
            ),
            (
                "https://chess.eecs.berkeley.edu:4430/login/arbitfilename",
                "\u{2026}berkeley.edu:4430/\u{2026}/arbitfilename",
            ),
            (
                "http://www/%E4%A0%E5%A5%BD?q=%E4%BD%A0%E5%A5%BD#\u{4F60}",
                "www/%E4%A0%E5%A5%BD?q=\u{4F60}\u{597D}#\u{4F60}",
            ),
            (
                "http://battersbox.com/directory/foo/peter_paul_and_mary.html",
                "battersbox.com/\u{2026}/peter\u{2026}",
            ),
        ];
        for (address, wanted) in cases {
            let url = Url::parse(address, None).expect("an address");
            assert_eq!(
                elided(&url, true, width, width(wanted)),
                wanted,
                "{address}"
            );
        }
    }

    #[test]
    fn what_would_deceive_stays_escaped() {
        let read = "a%2Fb%3Fc%20d%23%E2%80%AEe%F0%9F%94%92f%FF";
        assert_eq!(unescaped(read), read);
        assert_eq!(
            unescaped(&read[..read.len() - 3]),
            "a%2Fb%3Fc d%23%E2%80%AEe%F0%9F%94%92f"
        );
    }
}

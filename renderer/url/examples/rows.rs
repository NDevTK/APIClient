//! Answers rows of addresses for ../wpt.mjs. A row's fields stand between tabs, each a text as the numbers of its units in
//! hexadecimal, four digits each, or `-` for none: `url <input> <base>`, `set <member> <href> <value>`, `form <text>`.

use renderer_base::Text;
use renderer_url::{Url, form};
use std::io::{BufRead as _, stdin};

fn text(field: &str) -> Option<Text> {
    let units = field.as_bytes().chunks(4);
    let unit = |digits: &[u8]| u16::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok();
    let units: Option<Vec<u16>> = units.map(unit).collect();
    units.map(|units| Text::from_units(&units))
}

fn hex(text: &str) -> String {
    text.encode_utf16()
        .map(|unit| format!("{unit:04x}"))
        .collect()
}

/// The members of a URL object, in the order that wpt.mjs names them in.
fn members(url: &Url) -> String {
    let host = url.host().map_or(String::new(), |host| host.to_string());
    let port = url.port().map_or(String::new(), |port| port.to_string());
    let both = if port.is_empty() {
        host.clone()
    } else {
        format!("{host}:{port}")
    };
    let marked = |mark: char, part: Option<&str>| match part {
        None | Some("") => String::new(),
        Some(part) => format!("{mark}{part}"),
    };
    let all = [
        url.href(),
        url.origin(),
        format!("{}:", url.scheme()),
        url.username().to_owned(),
        url.password().to_owned(),
        both,
        host,
        port,
        url.path(),
        marked('?', url.query()),
        marked('#', url.fragment()),
    ];
    all.map(|part| hex(&part)).join("\t")
}

fn set(url: &mut Url, member: &str, value: &Text) {
    match member {
        "href" => {
            if let Some(new) = Url::parse(value, None) {
                *url = new;
            }
        }
        "protocol" => url.set_protocol(value),
        "username" => url.set_username(value),
        "password" => url.set_password(value),
        "host" => url.set_host(value),
        "hostname" => url.set_hostname(value),
        "port" => url.set_port(value),
        "pathname" => url.set_pathname(value),
        "search" => url.set_search(value),
        "hash" => url.set_hash(value),
        _ => panic!("no member is called {member}"),
    }
}

fn answer(row: &str) -> Option<String> {
    let fields: Vec<&str> = row.split('\t').collect();
    match fields[..] {
        ["url", input, base] => {
            let input = text(input).expect("an input");
            let base = match text(base) {
                Some(base) => Some(Url::parse(&base, None)?),
                None => None,
            };
            Some(members(&Url::parse(&input, base.as_ref())?))
        }
        ["set", member, href, value] => {
            let mut url = Url::parse(&text(href).expect("an address"), None)?;
            set(&mut url, member, &text(value).expect("a value"));
            Some(members(&url))
        }
        ["form", input] => {
            let input = text(input).expect("an input").to_string();
            let mut out = String::new();
            for (name, value) in form::parsed(&input) {
                form::write(&name, &value, &mut out);
            }
            Some(hex(&out))
        }
        _ => panic!("no such row: {row}"),
    }
}

fn main() {
    for row in stdin().lock().lines() {
        let row = row.expect("a line");
        println!("{}", answer(&row).unwrap_or_else(|| "failure".to_owned()));
    }
}

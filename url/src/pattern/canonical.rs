//! URL Pattern §3.1 Encoding callbacks: how the parser of addresses writes each part of one.

use super::Wrong;
use crate::Url;
use crate::host::Host;
use crate::parser::{Parser, State};
use crate::percent::{self, USERINFO};
use crate::record::{Path, Record};

fn wrong(what: &str, value: &str) -> Wrong {
    Wrong(format!("Invalid {what} '{value}'."))
}

/// "Create a dummy URL".
fn dummy() -> Record {
    Record {
        scheme: "https".to_owned(),
        host: Host::of_name(b"dummy.invalid"),
        path: Path::List(vec![String::new()]),
        ..Record::default()
    }
}

/// The dummy as the parser leaves it that begins in this state with the value, or none where that fails.
fn parsed(value: &str, url: Record, state: State) -> Option<Record> {
    let mut parser = Parser::over(value, url, state);
    parser.ends().then(|| parser.url())
}

pub fn protocol(value: &str) -> Result<String, Wrong> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let url = Url::parse(&format!("{value}://dummy.invalid/"), None);
    url.map(|url| url.scheme().to_owned())
        .ok_or_else(|| wrong("protocol", value))
}

/// Of a username and of a password.
pub fn credential(value: &str) -> Result<String, Wrong> {
    let mut all = String::new();
    percent::encode_all(value, USERINFO, &mut all);
    Ok(all)
}

pub fn hostname(value: &str) -> Result<String, Wrong> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let url = parsed(value, dummy(), State::Hostname);
    let host = url.map(|url| url.host.map(|host| host.to_string()).unwrap_or_default());
    // Chrome 159 has a space be one of an address, and of no pattern.
    host.filter(|host| !host.contains('%'))
        .ok_or_else(|| wrong("hostname", value))
}

pub fn ipv6_hostname(value: &str) -> Result<String, Wrong> {
    let is_its = |c: char| c.is_ascii_hexdigit() || "[]:".contains(c);
    match value.chars().find(|c| !is_its(*c)) {
        None => Ok(value.to_ascii_lowercase()),
        Some(c) => Err(Wrong(format!(
            "Invalid IPv6 hostname character '{c}' in '{value}'."
        ))),
    }
}

/// `scheme`: the one whose default port is none, or empty.
pub fn port(value: &str, scheme: &str) -> Result<String, Wrong> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let url = Record {
        scheme: scheme.to_owned(),
        ..dummy()
    };
    let url = parsed(value, url, State::Port).ok_or_else(|| wrong("port", value))?;
    Ok(url.port.map(|port| port.to_string()).unwrap_or_default())
}

pub fn pathname(value: &str) -> Result<String, Wrong> {
    if value.is_empty() {
        return Ok(String::new());
    }
    // The parser puts a slash before a path that has none, and takes a first segment of one or two dots away.
    let is_whole = value.starts_with('/');
    let given = if is_whole {
        value.to_owned()
    } else {
        format!("/-{value}")
    };
    let url = Record {
        path: Path::default(),
        ..dummy()
    };
    let url = parsed(&given, url, State::PathStart).ok_or_else(|| wrong("pathname", value))?;
    let path = url.path_text();
    Ok(if is_whole {
        path
    } else {
        path.chars().skip(2).collect()
    })
}

pub fn opaque_pathname(value: &str) -> Result<String, Wrong> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let url = Record {
        path: Path::Opaque(String::new()),
        ..dummy()
    };
    let url = parsed(value, url, State::OpaquePath).ok_or_else(|| wrong("pathname", value))?;
    Ok(url.path_text())
}

pub fn search(value: &str) -> Result<String, Wrong> {
    let url = Record {
        query: Some(String::new()),
        ..dummy()
    };
    let url = parsed(value, url, State::Query).ok_or_else(|| wrong("search", value))?;
    Ok(url.query.unwrap_or_default())
}

pub fn hash(value: &str) -> Result<String, Wrong> {
    let url = Record {
        fragment: Some(String::new()),
        ..dummy()
    };
    let url = parsed(value, url, State::Fragment).ok_or_else(|| wrong("hash", value))?;
    Ok(url.fragment.unwrap_or_default())
}

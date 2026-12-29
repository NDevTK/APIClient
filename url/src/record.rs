//! URL §4.1 URL representation: the record that the parser fills and the setters of §6.1 change.

use crate::host::Host;
use crate::parser::{Parser, State};
use crate::percent::{self, USERINFO};

/// All that it holds is ASCII.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Record {
    pub scheme: String,
    pub username: String,
    pub password: String,
    pub host: Option<Host>,
    pub port: Option<u16>,
    pub path: Path,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Path {
    Opaque(String),
    List(Vec<String>),
}

impl Default for Path {
    fn default() -> Path {
        Path::List(Vec::new())
    }
}

impl Record {
    pub fn has_credentials(&self) -> bool {
        !self.username.is_empty() || !self.password.is_empty()
    }

    /// Cannot have a username/password/port.
    fn has_no_authority(&self) -> bool {
        matches!(self.host, None | Some(Host::Empty)) || self.scheme == "file"
    }

    pub(crate) fn has_opaque_path(&self) -> bool {
        matches!(self.path, Path::Opaque(_))
    }

    /// §4.5 "URL path serializing".
    pub fn path_text(&self) -> String {
        match &self.path {
            Path::Opaque(path) => path.clone(),
            Path::List(list) => list.iter().flat_map(|segment| ["/", segment]).collect(),
        }
    }

    /// Shorten a url's path.
    pub fn shorten(&mut self) {
        let is_file = self.scheme == "file";
        let path = self.segments();
        let is_drive = |segment: &String| matches!(segment.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic());
        if !(is_file && path.len() == 1 && is_drive(&path[0])) {
            path.pop();
        }
    }

    pub fn segments(&mut self) -> &mut Vec<String> {
        match &mut self.path {
            Path::List(path) => path,
            Path::Opaque(_) => unreachable!("only asked of an address with a list"),
        }
    }

    pub fn opaque_path(&mut self) -> &mut String {
        match &mut self.path {
            Path::Opaque(path) => path,
            Path::List(_) => unreachable!("only asked of an address with an opaque path"),
        }
    }

    /// The standard strips tabs and newlines from the value. Chrome 159 leaves the address as it is where the value has one.
    pub fn set_protocol(&mut self, value: &str) {
        if !value.contains(['\t', '\n', '\r']) {
            self.reparse(&format!("{value}:"), State::SchemeStart);
        }
    }

    pub fn set_username(&mut self, value: &str) {
        if !self.has_no_authority() {
            self.username.clear();
            percent::encode_all(value, USERINFO, &mut self.username);
        }
    }

    pub fn set_password(&mut self, value: &str) {
        if !self.has_no_authority() {
            self.password.clear();
            percent::encode_all(value, USERINFO, &mut self.password);
        }
    }

    pub fn set_host(&mut self, value: &str) {
        if !self.has_opaque_path() {
            self.reparse(value, State::Host);
        }
    }

    pub fn set_hostname(&mut self, value: &str) {
        if !self.has_opaque_path() {
            self.reparse(value, State::Hostname);
        }
    }

    pub fn set_port(&mut self, value: &str) {
        if self.has_no_authority() {
            return;
        }
        if value.is_empty() {
            self.port = None;
        } else {
            self.reparse(value, State::Port);
        }
    }

    pub fn set_pathname(&mut self, value: &str) {
        if !self.has_opaque_path() {
            self.path = Path::default();
            self.reparse(value, State::PathStart);
        }
    }

    pub fn set_search(&mut self, value: &str) {
        // The standard leaves an empty query for a lone `?`, and Chrome 159 none.
        let part = part(value, '?').filter(|part| !part.is_empty());
        self.query = part.map(|_| String::new());
        if let Some(part) = part {
            self.reparse(part, State::Query);
        }
    }

    pub fn set_hash(&mut self, value: &str) {
        let part = part(value, '#');
        self.fragment = part.map(|_| String::new());
        if let Some(part) = part {
            self.reparse(part, State::Fragment);
        }
    }

    /// The basic URL parser with this as `url` and a state override.
    fn reparse(&mut self, text: &str, state: State) {
        let mut parser = Parser::over(text, std::mem::take(self), state);
        parser.ends();
        *self = parser.url();
    }
}

/// A value without the mark it may begin with; none where it is empty.
fn part(value: &str, mark: char) -> Option<&str> {
    (!value.is_empty()).then(|| value.strip_prefix(mark).unwrap_or(value))
}

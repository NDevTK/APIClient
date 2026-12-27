//! URL §4.4 URL parsing: the basic URL parser, a code point at a time, so that it rests wherever the work is done.

use crate::host::{Host, Kind};
use crate::percent::{self, C0_CONTROL, EncodeSet, FRAGMENT, PATH, SPECIAL_QUERY, USERINFO};
use crate::record::{Path, Record};
use crate::{default_port, is_special};
use encoding::{Encoder, Encoding};

/// The states, each named as in the standard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    SchemeStart,
    Scheme,
    NoScheme,
    SpecialRelativeOrAuthority,
    PathOrAuthority,
    Relative,
    RelativeSlash,
    SpecialAuthoritySlashes,
    SpecialAuthorityIgnoreSlashes,
    Authority,
    Host,
    Hostname,
    Port,
    File,
    FileSlash,
    FileHost,
    PathStart,
    Path,
    OpaquePath,
    Query,
    Fragment,
}

/// What a turn of the state machine came to.
enum Turn {
    /// The pointer stands where the next turn reads.
    On,
    Return,
    Failure,
}

/// The parsing of one address.
#[derive(Clone, Debug)]
pub(crate) struct Parser<'a> {
    input: String,
    /// The pointer, as a place in the bytes of `input`.
    at: usize,
    base: Option<&'a Record>,
    url: Record,
    state: State,
    state_override: Option<State>,
    /// Where the part begins that the standard's buffer holds: the scheme, the authority, the host or the port.
    from: usize,
    /// The buffer of the path state, whose code points were encoded.
    segment: String,
    /// Behind the last `]` of the authority, before which no `:` begins a port.
    closes: usize,
    /// Whether a `\` is a slash in the path though the scheme is not special: see `beside`.
    has_backslashes: bool,
    /// Whether the scheme stands in the text, which was no value of a setter.
    has_scheme: bool,
    /// What writes the query where that is not UTF-8.
    encoder: Option<Encoder>,
}

/// What removing what the parser does not look at leaves of a text, each character with its place there in UTF-16 units.
pub(crate) fn cleaned(text: &str, trims: bool) -> impl Iterator<Item = (u32, char)> {
    // In a data address Chrome 159 keeps what the standard drops, if none but such stands before it.
    let begin = text.trim_start_matches(is_dropped).get(..5);
    let is_data = trims && begin.is_some_and(|begin| begin.eq_ignore_ascii_case("data:"));
    let is_trimmed = |c: char| trims && c <= ' ';
    let behind = text.trim_start_matches(is_trimmed);
    let from = text[..text.len() - behind.len()].encode_utf16().count() as u32;
    let kept = behind.trim_end_matches(is_trimmed).chars();
    let placed = kept.scan(from, |at, c| {
        let from = *at;
        *at += c.len_utf16() as u32;
        Some((from, c))
    });
    placed.filter(move |(_, c)| is_data || !is_dropped(*c))
}

/// An ASCII tab or newline.
fn is_dropped(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r')
}

/// §4.2 URL miscellaneous: a Windows drive letter.
fn is_drive_letter(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':' | b'|'] if letter.is_ascii_alphabetic())
}

fn starts_with_drive_letter(text: &str) -> bool {
    match text.as_bytes() {
        [_, _] => is_drive_letter(text),
        [letter, b':' | b'|', b'/' | b'\\' | b'?' | b'#', ..] => letter.is_ascii_alphabetic(),
        _ => false,
    }
}

/// §4.1 URL representation: a single-dot and a double-dot URL path segment, and how many dots each has.
pub(crate) fn dots(segment: &str) -> usize {
    let mut rest = segment;
    let mut count = 0;
    while !rest.is_empty() {
        let dot = ["%2e", "%2E", "."]
            .iter()
            .find_map(|dot| rest.strip_prefix(dot));
        match dot.filter(|_| count < 2) {
            Some(behind) => rest = behind,
            None => return 0,
        }
        count += 1;
    }
    count
}

impl<'a> Parser<'a> {
    pub fn new(text: &str, base: Option<&'a Record>) -> Parser<'a> {
        Parser::with(
            cleaned(text, true).map(|(_, c)| c).collect(),
            base,
            Record::default(),
            None,
        )
    }

    /// With a url and a state override.
    pub(crate) fn over(text: &str, url: Record, state: State) -> Parser<'static> {
        Parser::with(
            cleaned(text, false).map(|(_, c)| c).collect(),
            None,
            url,
            Some(state),
        )
    }

    fn with(
        input: String,
        base: Option<&Record>,
        url: Record,
        state_override: Option<State>,
    ) -> Parser<'_> {
        Parser {
            input,
            at: 0,
            base,
            url,
            state: state_override.unwrap_or(State::SchemeStart),
            state_override,
            from: 0,
            segment: String::new(),
            closes: 0,
            has_backslashes: false,
            has_scheme: false,
            encoder: None,
        }
    }

    /// Has the query written in this encoding, as the document that asks for the address was read. Chrome 159 does so with each address that
    /// has a host or a path to go through, where the standard leaves out those that are not special and those of sockets.
    pub fn asks_in(&mut self, encoding: Encoding) {
        self.encoder = Some(encoding.output())
            .filter(|encoding| *encoding != Encoding::UTF_8)
            .map(Encoder::new);
    }

    /// Goes on for so many turns or until the address is parsed: then whether it is one. A turn reads a bounded piece of the text.
    pub fn run(&mut self, turns: u32) -> Option<bool> {
        for _ in 0..turns {
            let is_end = self.at == self.input.len();
            let turn = self.turn();
            match turn {
                Turn::Failure => return Some(false),
                Turn::Return => return Some(true),
                // The end was read, and the state did not ask to be run again on it.
                Turn::On if is_end && self.at > self.input.len() => return Some(true),
                Turn::On => {}
            }
        }
        None
    }

    /// `run` to the end.
    pub fn ends(&mut self) -> bool {
        loop {
            if let Some(is_one) = self.run(u32::MAX) {
                return is_one;
            }
        }
    }

    /// The address as far as it was parsed.
    pub fn url(self) -> Record {
        self.url
    }

    fn remaining(&self) -> &str {
        &self.input[self.at..]
    }

    /// One turn of the state machine: the state reads `c` and says where the pointer goes.
    fn turn(&mut self) -> Turn {
        let c = self.remaining().chars().next();
        let behind = self.at + c.map_or(1, char::len_utf8);
        let special = is_special(&self.url.scheme);
        let is_slash = c == Some('/') || self.takes_backslashes() && c == Some('\\');
        let ends = is_slash || matches!(c, None | Some('?' | '#'));
        let overridden = self.state_override.is_some();
        // The pointer stays, so that the next state reads the same.
        macro_rules! stay {
            ($state:expr) => {{
                self.state = $state;
                return Turn::On;
            }};
        }
        match self.state {
            State::SchemeStart => match c {
                Some(c) if c.is_ascii_alphabetic() => self.state = State::Scheme,
                _ if !overridden => stay!(State::NoScheme),
                _ => return Turn::Failure,
            },
            State::Scheme => match c {
                Some(c) if c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.') => {}
                Some(':') => {
                    let scheme = self.input[..self.at].to_ascii_lowercase();
                    if overridden {
                        self.set_scheme(scheme);
                        return Turn::Return;
                    }
                    self.url.scheme = scheme;
                    self.at = behind;
                    return self.behind_scheme();
                }
                _ if !overridden => {
                    self.at = 0;
                    stay!(State::NoScheme);
                }
                _ => return Turn::Failure,
            },
            State::NoScheme => {
                let Some(base) = self.base else {
                    return Turn::Failure;
                };
                if let Path::Opaque(_) = base.path {
                    if c != Some('#') {
                        return Turn::Failure;
                    }
                    self.url = base.clone();
                    self.url.fragment = Some(String::new());
                    self.state = State::Fragment;
                } else if base.scheme != "file" {
                    self.state = State::Relative;
                    if !is_special(&base.scheme) {
                        self.beside(base);
                    }
                    return Turn::On;
                } else {
                    stay!(State::File);
                }
            }
            State::SpecialRelativeOrAuthority => {
                if !self.remaining().starts_with("//") {
                    stay!(State::Relative);
                }
                self.at += 2;
                stay!(State::SpecialAuthorityIgnoreSlashes);
            }
            State::PathOrAuthority => {
                if c != Some('/') {
                    stay!(State::Path);
                }
                self.begin(State::Authority, behind);
            }
            State::Relative => {
                let base = self.base.expect("a relative address has a base");
                debug_assert!(base.scheme != "file", "that is the file state's");
                self.url.scheme.clone_from(&base.scheme);
                if c == Some('/') || self.takes_backslashes() && c == Some('\\') {
                    self.state = State::RelativeSlash;
                } else {
                    self.url = Record {
                        fragment: None,
                        ..base.clone()
                    };
                    return self.behind_base(c, behind);
                }
            }
            State::RelativeSlash => {
                if special && is_slash {
                    self.state = State::SpecialAuthorityIgnoreSlashes;
                } else if c == Some('/') {
                    self.begin(State::Authority, behind);
                } else {
                    let base = self.base.expect("a relative address has a base");
                    self.url = Record {
                        path: Path::List(Vec::new()),
                        query: None,
                        fragment: None,
                        ..base.clone()
                    };
                    stay!(State::Path);
                }
            }
            State::SpecialAuthoritySlashes => {
                if self.remaining().starts_with("//") {
                    self.at += 2;
                }
                stay!(State::SpecialAuthorityIgnoreSlashes);
            }
            State::SpecialAuthorityIgnoreSlashes => {
                if !matches!(c, Some('/' | '\\')) {
                    self.begin(State::Authority, self.at);
                    return Turn::On;
                }
            }
            State::Authority => {
                if ends {
                    return self.authority();
                }
            }
            State::Host | State::Hostname => return self.host(c, behind, ends),
            State::Port => {
                if c.is_some_and(|c| c.is_ascii_digit()) {
                    self.at = behind;
                    return Turn::On;
                }
                return match self.port(ends || overridden) {
                    Some(()) if overridden => Turn::Return,
                    Some(()) => stay!(State::PathStart),
                    None => Turn::Failure,
                };
            }
            State::File => {
                self.url.scheme = "file".to_owned();
                self.url.host = Some(Host::Empty);
                if matches!(c, Some('/' | '\\')) {
                    self.state = State::FileSlash;
                } else if let Some(base) = self.base.filter(|base| base.scheme == "file") {
                    self.url.host.clone_from(&base.host);
                    self.url.path = base.path.clone();
                    self.url.query.clone_from(&base.query);
                    if c.is_some_and(|c| !matches!(c, '?' | '#'))
                        && starts_with_drive_letter(self.remaining())
                    {
                        self.url.query = None;
                        self.url.path = Path::List(Vec::new());
                        stay!(State::Path);
                    }
                    return self.behind_base(c, behind);
                } else {
                    stay!(State::Path);
                }
            }
            State::FileSlash => {
                if matches!(c, Some('/' | '\\')) {
                    self.begin(State::FileHost, behind);
                } else {
                    if let Some(base) = self.base.filter(|base| base.scheme == "file") {
                        self.url.host.clone_from(&base.host);
                        if !starts_with_drive_letter(self.remaining())
                            && let Path::List(path) = &base.path
                            && let Some(first) = path.first()
                            && is_drive_letter(first)
                            && first.ends_with(':')
                        {
                            self.url.path = Path::List(vec![first.clone()]);
                        }
                    }
                    stay!(State::Path);
                }
            }
            State::FileHost => {
                if !matches!(c, None | Some('/' | '\\' | '?' | '#')) {
                    self.at = behind;
                    return Turn::On;
                }
                let host = &self.input[self.from..self.at];
                if !overridden && is_drive_letter(host) {
                    // The path state goes on with the buffer.
                    self.segment = host.to_owned();
                    stay!(State::Path);
                }
                if host.is_empty() {
                    self.url.host = Some(Host::Empty);
                } else {
                    let Some(host) = Host::parse(host, Kind::Domain) else {
                        return Turn::Failure;
                    };
                    let is_local = host == Host::Domain("localhost".to_owned());
                    self.url.host = Some(if is_local { Host::Empty } else { host });
                }
                if overridden {
                    return Turn::Return;
                }
                stay!(State::PathStart);
            }
            State::PathStart => {
                self.state = State::Path;
                if special {
                    if !is_slash {
                        return Turn::On;
                    }
                } else if !overridden && matches!(c, Some('?' | '#')) {
                    self.query_or_fragment(c);
                } else if c.is_none() {
                    if overridden && self.url.host.is_none() {
                        self.url.segments().push(String::new());
                    }
                    return Turn::Return;
                } else if c != Some('/') {
                    return Turn::On;
                }
            }
            State::Path => {
                // Of a scheme that is not special Chrome 159 takes a `\` for a slash behind a dot or two.
                let is_slash = is_slash || c == Some('\\') && dots(&self.segment) > 0;
                let ends = is_slash || c.is_none() || !overridden && matches!(c, Some('?' | '#'));
                if !ends {
                    return self.encode(PATH);
                }
                self.end_segment(is_slash);
                self.query_or_fragment(c);
            }
            // The standard escapes a space before a `?` or a `#`, and Chrome 159 none.
            State::OpaquePath => match c {
                Some('?' | '#') => self.query_or_fragment(c),
                Some(_) => return self.encode(C0_CONTROL),
                None => {}
            },
            State::Query => {
                if c.is_some() && (overridden || c != Some('#')) {
                    return self.encode(SPECIAL_QUERY);
                }
                self.query_or_fragment(c);
            }
            State::Fragment => {
                if c.is_some() {
                    return self.encode(FRAGMENT);
                }
            }
        }
        self.at = behind;
        Turn::On
    }

    fn takes_backslashes(&self) -> bool {
        self.has_backslashes || is_special(&self.url.scheme)
    }

    /// The no scheme state with a base whose scheme is not special. Chrome 159 takes a `\` for a slash here, where the standard has
    /// none, but where two slashes begin the text and are not both `/`: they stand in a path of the scheme's alone.
    fn beside(&mut self, base: &Record) {
        let is_slash = |c: &u8| matches!(c, b'/' | b'\\');
        let begins = self.remaining().as_bytes();
        if begins.starts_with(b"//") {
            return;
        }
        if begins.iter().take_while(|c| is_slash(c)).count() < 2 {
            self.has_backslashes = true;
            return;
        }
        self.at += usize::from(begins[0] == b'/');
        self.url.scheme.clone_from(&base.scheme);
        self.state = State::Path;
    }

    /// The buffer holds what stands from here on.
    fn begin(&mut self, state: State, from: usize) {
        (self.state, self.from) = (state, from);
    }

    /// The scheme state with a state override.
    fn set_scheme(&mut self, scheme: String) {
        let url = &mut self.url;
        let has_more = url.has_credentials() || url.port.is_some();
        if is_special(&url.scheme) != is_special(&scheme)
            || has_more && scheme == "file"
            || url.scheme == "file" && url.host == Some(Host::Empty)
        {
            return;
        }
        url.scheme = scheme;
        url.port = url
            .port
            .filter(|port| Some(*port) != default_port(&url.scheme));
    }

    /// The scheme state behind the `:`.
    fn behind_scheme(&mut self) -> Turn {
        self.has_scheme = true;
        let special = is_special(&self.url.scheme);
        self.state = if self.url.scheme == "file" {
            State::File
        } else if special && self.base.is_some_and(|base| base.scheme == self.url.scheme) {
            State::SpecialRelativeOrAuthority
        } else if special {
            State::SpecialAuthoritySlashes
        } else if self.remaining().starts_with('/') {
            self.at += 1;
            State::PathOrAuthority
        } else {
            self.url.path = Path::Opaque(String::new());
            State::OpaquePath
        };
        Turn::On
    }

    /// The relative state and the file state behind what they take of the base.
    fn behind_base(&mut self, c: Option<char>, behind: usize) -> Turn {
        match c {
            Some('?' | '#') => {
                self.query_or_fragment(c);
                self.at = behind;
            }
            None => self.at = behind,
            Some(_) => {
                self.url.query = None;
                self.url.shorten();
                self.state = State::Path;
            }
        }
        Turn::On
    }

    fn query_or_fragment(&mut self, c: Option<char>) {
        match c {
            Some('?') => {
                self.url.query = Some(String::new());
                self.state = State::Query;
            }
            Some('#') => {
                self.url.fragment = Some(String::new());
                self.state = State::Fragment;
            }
            _ => {}
        }
    }

    /// The authority state at the authority's end: what stands before the last `@` are the credentials.
    fn authority(&mut self) -> Turn {
        self.state = State::Host;
        let authority = &self.input[self.from..self.at];
        let Some((credentials, host)) = authority.rsplit_once('@') else {
            self.at = self.from;
            return Turn::On;
        };
        if host.is_empty() {
            return Turn::Failure;
        }
        let (username, password) = credentials.split_once(':').unwrap_or((credentials, ""));
        percent::encode_all(username, USERINFO, &mut self.url.username);
        percent::encode_all(password, USERINFO, &mut self.url.password);
        self.from = self.at - host.len();
        self.at = self.from;
        Turn::On
    }

    /// The host state and the hostname state.
    fn host(&mut self, c: Option<char>, behind: usize, ends: bool) -> Turn {
        let state_override = self.state_override;
        if state_override.is_some() && self.url.scheme == "file" {
            self.state = State::FileHost;
            return Turn::On;
        }
        if self.at == self.from {
            let rest = self.remaining();
            let to = rest
                .find(|c| matches!(c, '/' | '?' | '#') || self.takes_backslashes() && c == '\\');
            let last = rest[..to.unwrap_or(rest.len())].rfind(']');
            self.closes = match last {
                Some(at) => self.at + at + 1,
                None if c == Some('[') => usize::MAX,
                None => 0,
            };
        }
        let port = c == Some(':') && self.at >= self.closes;
        if !port && !ends {
            self.at = behind;
            return Turn::On;
        }
        let special = is_special(&self.url.scheme);
        let host = &self.input[self.from..self.at];
        let has_more = self.url.has_credentials() || self.url.port.is_some();
        if host.is_empty() && (port || special || state_override.is_some() && has_more)
            || port && state_override == Some(State::Hostname)
        {
            return Turn::Failure;
        }
        let kind = match special {
            true => Kind::Domain,
            false if self.has_scheme => Kind::OpaqueOfUnits,
            false => Kind::Opaque,
        };
        let Some(host) = Host::parse(host, kind) else {
            return Turn::Failure;
        };
        self.url.host = Some(host);
        if port {
            self.begin(State::Port, behind);
            self.at = behind;
            return Turn::On;
        }
        if state_override.is_some() {
            return Turn::Return;
        }
        self.state = State::PathStart;
        Turn::On
    }

    /// The port state at the port's end, which `ends` says is one.
    fn port(&mut self, ends: bool) -> Option<()> {
        let digits = &self.input[self.from..self.at];
        if !ends || digits.is_empty() && self.state_override.is_some() {
            return None;
        }
        if !digits.is_empty() {
            let digits = digits.trim_start_matches('0');
            let port = if digits.is_empty() {
                0
            } else {
                digits.parse::<u16>().ok()?
            };
            let default = default_port(&self.url.scheme);
            self.url.port = Some(port).filter(|port| Some(*port) != default);
        }
        Some(())
    }

    /// The path state at the end of a segment.
    fn end_segment(&mut self, is_slash: bool) {
        let mut segment = std::mem::take(&mut self.segment);
        let dots = dots(&segment);
        if dots == 2 {
            self.url.shorten();
        }
        if dots > 0 {
            if !is_slash {
                self.url.segments().push(String::new());
            }
            return;
        }
        let is_file = self.url.scheme == "file";
        let path = self.url.segments();
        if is_file && path.is_empty() && is_drive_letter(&segment) {
            segment.replace_range(1..2, ":");
        }
        path.push(segment);
    }

    /// The query, percent-encoded after encoding: a character that the encoding lacks is HTML's reference to it.
    fn encodes_query(&mut self, mut encoder: Encoder, set: EncodeSet) -> Turn {
        let rest = &self.input[self.at..];
        let query = &rest[..rest.find('#').unwrap_or(rest.len())];
        let out = self.url.query.as_mut().expect("begun before");
        self.at += query.len();
        percent::encode_in(&mut encoder, query, set, out);
        Turn::On
    }

    /// Percent-encodes the code points up to the next one that the state looks at.
    fn encode(&mut self, set: EncodeSet) -> Turn {
        /// So many that a turn is short.
        const MANY: usize = 1 << 12;
        let overridden = self.state_override.is_some();
        let out = match self.state {
            State::Path => &mut self.segment,
            State::OpaquePath => self.url.opaque_path(),
            State::Query => {
                if let Some(encoder) = self.encoder.filter(|_| !self.url.has_opaque_path()) {
                    return self.encodes_query(encoder, set);
                }
                self.url.query.as_mut().expect("begun before")
            }
            _ => self.url.fragment.as_mut().expect("begun before"),
        };
        let stops = |c: char| match self.state {
            State::Path => matches!(c, '/' | '\\') || !overridden && matches!(c, '?' | '#'),
            State::OpaquePath => matches!(c, '?' | '#'),
            State::Query => !overridden && c == '#',
            _ => false,
        };
        let mut end = self.at;
        for c in self.input[self.at..].chars().take(MANY) {
            if stops(c) && end > self.at {
                break;
            }
            percent::encode(c, set, out);
            end += c.len_utf8();
        }
        debug_assert!(end > self.at, "a turn reads one at least");
        self.at = end;
        Turn::On
    }
}

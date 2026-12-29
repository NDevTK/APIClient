//! The URL Pattern standard (https://urlpattern.spec.whatwg.org/): what a pattern for addresses says of each of their parts. Whether a text matches is
//! asked of the regular expression that a part has, which who runs scripts has a machine for.

mod canonical;
mod constructor;
mod parts;
pub mod plain;
mod tokens;

use crate::{Url, default_port, is_special};
use parts::{Kind, Options, escape_pattern};

/// The parts of an address in the order in which the standard names them.
pub const COMPONENTS: [&str; 8] = [
    "protocol", "username", "password", "hostname", "port", "pathname", "search", "hash",
];
const PROTOCOL: usize = 0;
const USERNAME: usize = 1;
const PASSWORD: usize = 2;
const HOSTNAME: usize = 3;
const PORT: usize = 4;
const PATHNAME: usize = 5;
const SEARCH: usize = 6;
const HASH: usize = 7;

/// URL §4.2 "special scheme".
pub const SPECIAL: [&str; 6] = ["ftp", "file", "http", "https", "ws", "wss"];

/// What the TypeError says of a pattern that is none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wrong(pub String);

/// Why there is no pattern yet, or none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Stop {
    /// Whoever asks has to say first whether this one, which a protocol is to match, matches a special scheme.
    Asks(Box<Component>),
    Wrong(Wrong),
}

impl From<Wrong> for Stop {
    fn from(wrong: Wrong) -> Stop {
        Stop::Wrong(wrong)
    }
}

type Asks<'a> = &'a dyn Fn(&Component) -> Result<bool, Stop>;

/// §1.2 URLPatternInit.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Init {
    /// By the places of `COMPONENTS`.
    pub parts: [Option<String>; 8],
    pub base: Option<String>,
}

/// §1.2 URLPatternInput.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Input {
    Text(String),
    Init(Init),
}

/// §1.3 "component".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Component {
    /// "Pattern string".
    pub pattern: String,
    /// The source of its regular expression, whose flags are those of its pattern.
    pub regexp: String,
    /// "Group name list".
    pub names: Vec<String>,
    /// The regular expressions that whoever wrote the pattern gave its groups.
    pub own: Vec<String>,
    /// What a TypeError says of one before it says what is wrong with it.
    pub refusal: String,
}

impl Component {
    /// "Compile a component", but for the regular expression.
    fn compile(
        part: usize,
        input: &str,
        options: Options,
        encodes: parts::Encodes<'_>,
    ) -> Result<Component, Wrong> {
        let refusal = format!("Invalid {} pattern '{input}'. ", COMPONENTS[part]);
        let parts = parts::parse(input, options, encodes);
        let parts = parts.map_err(|wrong| Wrong(refusal.clone() + &wrong.0))?;
        let own = parts.iter().filter(|part| part.kind == Kind::Regexp);
        let names = parts.iter().filter(|part| part.kind != Kind::FixedText);
        Ok(Component {
            pattern: parts::pattern(&parts, options),
            regexp: parts::regexp(&parts, options),
            names: names.map(|part| part.name.clone()).collect(),
            own: own.map(|part| part.value.clone()).collect(),
            refusal,
        })
    }
}

/// §1.3 The URL pattern struct.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pattern {
    /// By the places of `COMPONENTS`.
    pub parts: [Component; 8],
    /// Whether the path, the query and the fragment are matched whatever the case of their letters is.
    pub ignores_case: bool,
}

const PLAIN: Options = Options {
    delimiter: None,
    prefix: None,
};
const OF_HOSTNAME: Options = Options {
    delimiter: Some('.'),
    prefix: None,
};
const OF_PATHNAME: Options = Options {
    delimiter: Some('/'),
    prefix: Some('/'),
};

/// §1.4 "create a URL pattern". `is_of_special`: what whoever asks said to `Stop::Asks`, which comes once for one pattern at the most.
pub fn create(
    input: &Input,
    base: Option<&str>,
    ignores_case: bool,
    is_of_special: Option<bool>,
) -> Result<Pattern, Stop> {
    let asks = |component: &Component| match is_of_special {
        Some(is_of_special) => Ok(is_of_special),
        None => Err(Stop::Asks(Box::new(component.clone()))),
    };
    let init = match (input, base) {
        (Input::Text(text), base) => {
            let mut init = constructor::parse(text, &asks)?;
            if base.is_none() && init.parts[PROTOCOL].is_none() {
                return Err(Wrong(format!(
                    "Relative constructor string '{text}' must have a base URL passed as the second argument."
                ))
                .into());
            }
            init.base = base.map(str::to_owned);
            init
        }
        (Input::Init(_), Some(base)) => return Err(has_base(base).into()),
        (Input::Init(init), None) => init.clone(),
    };
    let mut given = process(&init, true, Default::default())?;
    for part in &mut given {
        part.get_or_insert_with(|| "*".to_owned());
    }
    let mut given = given.map(|part| part.expect("each has one"));
    let default = default_port(&given[PROTOCOL]).filter(|_| is_special(&given[PROTOCOL]));
    if default.is_some_and(|port| given[PORT] == port.to_string()) {
        given[PORT].clear();
    }
    let protocol = Component::compile(PROTOCOL, &given[PROTOCOL], PLAIN, &canonical::protocol)?;
    let is_of_special = asks(&protocol)?;
    let username = Component::compile(USERNAME, &given[USERNAME], PLAIN, &canonical::credential)?;
    let password = Component::compile(PASSWORD, &given[PASSWORD], PLAIN, &canonical::credential)?;
    let hostname = match is_ipv6(&given[HOSTNAME]) {
        true => Component::compile(
            HOSTNAME,
            &given[HOSTNAME],
            OF_HOSTNAME,
            &canonical::ipv6_hostname,
        )?,
        false => Component::compile(
            HOSTNAME,
            &given[HOSTNAME],
            OF_HOSTNAME,
            &canonical::hostname,
        )?,
    };
    let port = Component::compile(PORT, &given[PORT], PLAIN, &|port| canonical::port(port, ""))?;
    let pathname = match is_of_special {
        true => Component::compile(
            PATHNAME,
            &given[PATHNAME],
            OF_PATHNAME,
            &canonical::pathname,
        )?,
        false => Component::compile(
            PATHNAME,
            &given[PATHNAME],
            PLAIN,
            &canonical::opaque_pathname,
        )?,
    };
    let search = Component::compile(SEARCH, &given[SEARCH], PLAIN, &canonical::search)?;
    let hash = Component::compile(HASH, &given[HASH], PLAIN, &canonical::hash)?;
    Ok(Pattern {
        parts: [
            protocol, username, password, hostname, port, pathname, search, hash,
        ],
        ignores_case,
    })
}

/// Whether the pattern string of this part, of an address with a host, has a regular expression of its writer's.
pub fn has_groups(part: usize, pattern: &str) -> bool {
    let as_is = |text: &str| Ok(text.to_owned());
    let options = match part {
        HOSTNAME => OF_HOSTNAME,
        PATHNAME => OF_PATHNAME,
        _ => PLAIN,
    };
    let parts = parts::parse(pattern, options, &as_is).unwrap_or_default();
    parts.iter().any(|part| part.kind == Kind::Regexp)
}

/// Why a URLPatternInit goes with no other base than its own.
pub fn has_base(base: &str) -> Wrong {
    Wrong(format!(
        "Invalid second argument baseURL '{base}' provided with a URLPatternInit input. Use the URLPatternInit.baseURL property instead."
    ))
}

/// "Hostname pattern is an IPv6 address".
fn is_ipv6(input: &str) -> bool {
    input.chars().nth(1).is_some() && ["[", "{[", "\\["].iter().any(|of| input.starts_with(of))
}

/// §1.4 "match" as far as the texts that each part of the pattern is to match, or none where the input is no address.
pub fn texts(input: &Input, base: Option<&str>) -> Option<[String; 8]> {
    let text = match input {
        Input::Init(init) => {
            let parts = process(init, false, std::array::from_fn(|_| Some(String::new()))).ok()?;
            return Some(parts.map(Option::unwrap_or_default));
        }
        Input::Text(text) => text,
    };
    let base = match base {
        Some(base) => Some(Url::parse(base, None)?),
        None => None,
    };
    Some(texts_of(&Url::parse(text, base.as_ref())?))
}

/// The same of an address.
pub fn texts_of(url: &Url) -> [String; 8] {
    [
        url.scheme().to_owned(),
        url.username().to_owned(),
        url.password().to_owned(),
        url.host_str().unwrap_or_default().to_owned(),
        url.port().map(|port| port.to_string()).unwrap_or_default(),
        url.path().to_owned(),
        url.query().unwrap_or_default().to_owned(),
        url.fragment().unwrap_or_default().to_owned(),
    ]
}

/// §3.2 "process a URLPatternInit". `is_pattern`: its type.
fn process(
    init: &Init,
    is_pattern: bool,
    mut result: [Option<String>; 8],
) -> Result<[Option<String>; 8], Wrong> {
    let of_base = |text: &str| match is_pattern {
        true => escape_pattern(text),
        false => text.to_owned(),
    };
    let has = |parts: &[usize]| parts.iter().any(|part| init.parts[*part].is_some());
    let base = match &init.base {
        Some(base) => Some(
            Url::parse(base, None).ok_or_else(|| Wrong(format!("Invalid baseURL '{base}'.")))?,
        ),
        None => None,
    };
    if let Some(base) = &base {
        let of = texts_of(base);
        // Each, where none is given of those that say as much as it does.
        const SAYS: [&[usize]; 8] = [
            &[PROTOCOL],
            &[PROTOCOL, HOSTNAME, PORT, USERNAME],
            &[PROTOCOL, HOSTNAME, PORT, USERNAME, PASSWORD],
            &[PROTOCOL, HOSTNAME],
            &[PROTOCOL, HOSTNAME, PORT],
            &[PROTOCOL, HOSTNAME, PORT, PATHNAME],
            &[PROTOCOL, HOSTNAME, PORT, PATHNAME, SEARCH],
            &[PROTOCOL, HOSTNAME, PORT, PATHNAME, SEARCH, HASH],
        ];
        for (part, says) in SAYS.iter().enumerate() {
            let is_credential = [USERNAME, PASSWORD].contains(&part);
            if !(has(says) || is_pattern && is_credential) {
                result[part] = Some(of_base(&of[part]));
            }
        }
    }
    let given = |part: usize| init.parts[part].as_deref();
    if let Some(protocol) = given(PROTOCOL) {
        let protocol = protocol.strip_suffix(':').unwrap_or(protocol);
        result[PROTOCOL] = Some(match is_pattern {
            true => protocol.to_owned(),
            false => canonical::protocol(protocol)?,
        });
    }
    for (part, encodes) in [
        (USERNAME, canonical::credential as fn(&str) -> _),
        (PASSWORD, canonical::credential),
        (HOSTNAME, canonical::hostname),
    ] {
        if let Some(value) = given(part) {
            result[part] = Some(match is_pattern {
                true => value.to_owned(),
                false => encodes(value)?,
            });
        }
    }
    let protocol = result[PROTOCOL].clone().unwrap_or_default();
    if let Some(port) = given(PORT) {
        result[PORT] = Some(match is_pattern {
            true => port.to_owned(),
            false => canonical::port(port, &protocol)?,
        });
    }
    if let Some(pathname) = given(PATHNAME) {
        let mut pathname = pathname.to_owned();
        if let Some(base) = &base
            && !base.has_opaque_path()
            && !is_absolute(&pathname, is_pattern)
        {
            let path = of_base(base.path());
            if let Some(slash) = path.rfind('/') {
                pathname.insert_str(0, &path[..=slash]);
            }
        }
        result[PATHNAME] = Some(match is_pattern {
            true => pathname,
            false if protocol.is_empty() || is_special(&protocol) => {
                canonical::pathname(&pathname)?
            }
            false => canonical::opaque_pathname(&pathname)?,
        });
    }
    for (part, before, encodes) in [
        (SEARCH, '?', canonical::search as fn(&str) -> _),
        (HASH, '#', canonical::hash),
    ] {
        if let Some(value) = given(part) {
            let value = value.strip_prefix(before).unwrap_or(value);
            result[part] = Some(match is_pattern {
                true => value.to_owned(),
                false => encodes(value)?,
            });
        }
    }
    Ok(result)
}

/// "Is an absolute pathname".
fn is_absolute(input: &str, is_pattern: bool) -> bool {
    input.starts_with('/') || is_pattern && (input.starts_with("\\/") || input.starts_with("{/"))
}

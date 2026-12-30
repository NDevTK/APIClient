//! What a script reads from outside of its page: who says what it holds, and which texts it can hold.

use renderer_base::Text;
use renderer_js::pattern;
pub use renderer_web::auxiliary::OPENER;
pub use renderer_web::filling::{CHOSEN, TYPED};
use renderer_web::{address, media, notification, push};

/// Whether a cross-origin page sets it (docs/spec/attacker-sources.md).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// It holds what the attacker's page chose, with nothing but the browser's own spelling between.
    Attacker,
    /// The same, by an address that the server was not asked for: it may answer another document there.
    Address,
    /// The person gives it to the page, as a step of their own: what they type or choose.
    Person,
    /// Anything else, of which no attack may rest on a text that the visit did not have.
    Other,
}

impl Class {
    pub fn is_attackers(self) -> bool {
        matches!(self, Class::Attacker | Class::Address)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub class: Class,
    /// A pattern that all its texts match and no other text does, or `None` for any text.
    pub texts: Option<&'static str>,
}

const PATH: &str = "^(?:\\/(?:\\.{3,}|\\.*(?:[!$&-,\\-0-;=@A-\\[\\]_a-z~]|%(?:[013-9a-fA-F][\\da-fA-F]|2[\\da-dfA-DF]))\
(?:[!$&-.0-;=@A-\\[\\]_a-z~]|%(?:[013-9a-fA-F][\\da-fA-F]|2[\\da-dfA-DF]))*)?)+$";

/// A path behind the slash of a scope, but for one with a segment that begins with a dot.
const BELOW: &str = "^(?:(?:[!$&-\\-0-;=@A-\\[\\]_a-z~]|%[\\da-fA-F]{2})(?:[!$&-;=@A-\\[\\]_a-z~]|%[\\da-fA-F]{2})*)?$";

/// The origins that an attacker may have: a host whose name before the last dot begins as one that is theirs, so that it is no other's to
/// register, whatever stands before and behind that.
const ORIGIN: &str = "^https?:\\/\\/(?:[a-z0-9_\\-]+\\.)*attacker[a-z0-9\\-]*\\.[a-z]{2,}$";

/// What `document.referrer` holds where an attacker's page opened this one: nothing, or its own address, whole where its policy is
/// `unsafe-url` (Referrer Policy §3.8), as URL §4.5 writes it. A path with a segment that begins with a dot is left out.
const REFERRER: &str = "^(?:https?:\\/\\/(?:[a-z0-9_\\-]+\\.)*attacker[a-z0-9\\-]*\\.[a-z]{2,}\\/\
(?:(?:[!$&-\\-0-;=@A-\\[\\]_a-z~]|%[\\da-fA-F]{2})(?:[!$&-;=@A-\\[\\]_a-z~]|%[\\da-fA-F]{2})*)?(?:\\?[!$-&(-;=?-~]*)?)?$";

/// What `OPENER` holds: nothing, or the origin of the page that opened this one, which says no more of it.
const OPENED: &str = "^(?:https:\\/\\/attacker\\.test)?$";

/// Whoever repeats an attack has a site of one name, which `ATTACKER` stands for: another is taken only where the page asks for a host that
/// ends as that does not, and `http` where it asks for that.
const ORIGINS: [&str; 2] = [
    "^https:\\/\\/(?:[a-z0-9_\\-]+\\.)*attacker\\.test$",
    "^http:\\/\\/(?:[a-z0-9_\\-]+\\.)*attacker\\.test$",
];
const REFERRERS: [&str; 2] = [
    "^https:\\/\\/(?:[a-z0-9_\\-]+\\.)*attacker\\.test\\/",
    "^http:\\/\\/(?:[a-z0-9_\\-]+\\.)*attacker\\.test\\/",
];

/// Where an attacker's server answers. The name is of those that RFC 6761 §6.2 keeps for tests, so that no request of an attack that
/// left by mistake would reach anybody.
pub const ATTACKER: &str = "attacker.test";

/// Whether the address is one of the attacker's server.
pub fn is_attackers(address: &str) -> bool {
    let url = url::Url::parse(address, None);
    let host = url.as_ref().and_then(|url| url.host_str());
    let before = host.and_then(|host| host.strip_suffix(ATTACKER));
    before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
}

/// The method and the address of the request that a source of this name is the reply to.
pub fn replied(name: &str) -> Option<(&str, &str)> {
    let (_, request) = name.strip_prefix("reply ")?.split_once(" to ")?;
    request.split_once(' ')
}

/// The number of that request in its page, and what it was. Also of its status and of its headers, which are sources of their own.
pub fn replied_to(name: &str) -> Option<(u32, &str)> {
    let of_header = || header(name).map(|(_, reply)| reply);
    let name = name.strip_prefix(STATUS).or_else(of_header).unwrap_or(name);
    let (number, request) = name.strip_prefix("reply ")?.split_once(" to ")?;
    Some((number.parse().ok()?, request))
}

/// The name of what a page or a service worker hears one after another, without its number: a message, a request that is made up, what a
/// server pushes or a notification.
pub fn unnumbered(name: &str) -> Option<String> {
    ["message", "posted", "request", "pushed", "shown"]
        .iter()
        .find_map(|kind| {
            let rest = name.strip_prefix(kind)?.strip_prefix(' ')?;
            let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
            Some(format!("{kind}{rest}"))
        })
}

pub use renderer_js::spot::is_item;

/// What the name of the status of a reply has before that of its text.
pub const STATUS: &str = "status of ";

/// Of a source that is a header of a reply, the name of that header and the source that the text of the reply is: see `Headers::read`.
pub fn header(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("header ")?.split_once(" of ")
}

/// Whether the source is the path of an address. Of another query a server mostly has the same page, of another path mostly not.
pub fn is_path(name: &str) -> bool {
    name == "location.pathname" || name.starts_with("request ") && !name.ends_with(" query")
}

/// Whether the source is what a server says beside the text of its reply.
pub fn is_beside(name: &str) -> bool {
    name.starts_with(STATUS) || header(name).is_some()
}

/// The source of this name, as `Rest::Source` says it.
pub fn source(name: &str) -> Source {
    let (class, texts) = match name {
        // HTML §7.3.1 a navigable's target name: any text, set by who opens the window.
        "window.name" => (Class::Attacker, None),
        // §7.2.2.2 `opener`: an attacker's page opens this one by `window.open()`, or by a link that leaves it none.
        OPENER => (Class::Attacker, Some(OPENED)),
        // URL §1.3 "fragment percent-encode set", §4.4 "fragment state": what a person or a link writes there comes back with
        // these units and all beyond ASCII as `%XX`, and an empty fragment is no text at all. Asked of Chrome 159.
        "location.hash" => (Class::Attacker, Some("^(?:#[!#-;=?-_a-~]+)?$")),
        // URL §1.3 "special-query percent-encode set": the same for a query, but for `'` and the backtick.
        "location.search" => (Class::Address, Some("^(?:\\?[!$-&(-;=?-~]+)?$")),
        // URL §1.3 "path percent-encode set", and §4.4 "path state", which leaves no segment of one dot or two.
        //
        // Residual: a `%` that is no escape and one that spells a dot are left out, though the parser keeps some of them. The diff
        // that gives a pattern what must not follow says which; until then no text with one is proposed.
        "location.pathname" => (Class::Address, Some(PATH)),
        "document.referrer" => (Class::Attacker, Some(REFERRER)),
        // HTML §9.3.3 Posting messages: any data, of whoever has the window.
        name if name.starts_with("message ") => match name.ends_with(" origin") {
            true => (Class::Attacker, Some(ORIGIN)),
            false => (Class::Attacker, None),
        },
        // Service Workers §3.1.5 postMessage(): any data, of a document of the worker's own site, which no other site's page has it post.
        name if name.starts_with("posted ") => (Class::Other, None),
        // What a link below the scope of a worker says.
        name if name.starts_with("request ") => match name.ends_with(" query") {
            true => (Class::Address, Some("^(?:\\?[!$-&(-;=?-~]+)?$")),
            false => (Class::Address, Some(BELOW)),
        },
        // Notifications §3.4 NotificationPermission. An answer is what the person says, or that they say nothing.
        notification::PERMISSION | notification::ANSWER => {
            (Class::Other, Some("^(?:default|granted|denied)$"))
        }
        // mediaqueries-5 §11.5 "prefers-color-scheme".
        media::SCHEME => (Class::Other, Some("^(?:light|dark)$")),
        push::HAS => (Class::Other, Some("^(?:true|false)$")),
        // Push API §8.1: 65 bytes and 16, in the alphabet of RFC 4648 §5.
        name if name == push::PARTS[1] => (Class::Other, Some("^B[\\w\\-]{86}$")),
        name if name == push::PARTS[2] => (Class::Other, Some("^[\\w\\-]{22}$")),
        // HTML §8.9.1 Simple dialogs: whether a person says OK, and what they write is any text.
        name if name.starts_with("answer ") => (Class::Other, Some("^(?:true|false)$")),
        // The read says which texts pass the field's own validation.
        name if name.starts_with(TYPED) || name.starts_with(CHOSEN) => (Class::Person, None),
        // RFC 9110 §15 Status Codes, and none below 200, which end no exchange.
        name if name.starts_with(STATUS) => (Class::Other, Some("^[2-5][0-9][0-9]$")),
        // Fetch §2.2.2 Headers, "header value": any bytes but some, and no space at either end.
        name if header(name).is_some() => (Class::Other, Some("^(?:[!-~]+(?: [!-~]+)*)?$")),
        // What a server answers is the attacker's where the server is.
        name => match replied(name) {
            Some((_, address)) if is_attackers(address) => (Class::Attacker, None),
            _ => (Class::Other, None),
        },
    };
    Source { class, texts }
}

/// Patterns of the texts of the source that are taken where one of them does, the first before the next, on the page of this address.
///
/// Of paths those are the ones below the page's own, and then those beside it: the nearer an address is to the page's, the more likely it is that a
/// server which has one document for many has this one there.
pub fn wishes(name: &str, address: &str) -> Vec<String> {
    let all: &[&str] = match source(name).texts {
        Some(ORIGIN) => &ORIGINS,
        Some(REFERRER) => &REFERRERS,
        _ => &[],
    };
    let mut parts = address::parts(address).into_iter();
    let own = parts.find(|(part, _)| name == "location.pathname" && *part == name);
    let near = own.iter().flat_map(|(_, path)| {
        let beside = path.rfind('/').map_or("", |at| &path[..=at]);
        [path, beside].map(|of| format!("^{}", pattern::literal(&Text::from(of))))
    });
    all.iter().map(|of| (*of).to_owned()).chain(near).collect()
}
